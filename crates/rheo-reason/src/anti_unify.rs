//! Generalization: the dual of unification, over `CoreIR`.
//!
//! `generalize(a, b)` computes the least general generalization (Plotkin LGG)
//! of two terms and the two substitutions that specialize it back. The law is
//! the pair:
//!
//! ```text
//! apply(generalize(a, b).term, .left)  == a
//! apply(generalize(a, b).term, .right) == b
//! ```
//!
//! A term without a shared atom is not a generalization: `generalize` refuses
//! it (`None`) rather than returning a bare variable, because a vacuous
//! abstraction is a distinction destroyed, not a law found (rule 131).
//!
//! This is the `CoreIR` slice of S2.1. E-class-aware LGG and the
//! distinction-reduction scorer wait on the e-graph (`S1.1`).

use crate::core_ir::{Atom, CoreIR, Fold, Law, Loop, Node};
use crate::order::{Distinction, DistinctionGrid};
use std::collections::{BTreeMap, BTreeSet};

/// A specialization: a metavariable (`?0`, `?1`, ...) to the term it stands
/// for. Source variables (`_0`) are not metavariables and are never bound
/// here unless a generalization names them, which it does not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Subst(pub BTreeMap<String, CoreIR>);

/// A least general generalization with its two specializations.
#[derive(Debug, Clone)]
pub struct Generalization {
    pub term: CoreIR,
    pub left: Subst,
    pub right: Subst,
}

/// The least general generalization of two terms, or the named refusal when
/// the only common structure is a bare variable.
pub fn generalize(left: &CoreIR, right: &CoreIR) -> Option<Generalization> {
    let mut context = Context::default();
    let term = lgg(left, right, &mut context);
    if matches!(term.node, Node::Atom(Atom::Var(_))) {
        return None;
    }
    let left_subst = Subst(
        context
            .terms
            .iter()
            .map(|(name, (left, _))| (name.clone(), left.clone()))
            .collect(),
    );
    let right_subst = Subst(
        context
            .terms
            .iter()
            .map(|(name, (_, right))| (name.clone(), right.clone()))
            .collect(),
    );
    Some(Generalization {
        term,
        left: left_subst,
        right: right_subst,
    })
}

/// Canonicalize both terms through the caller's e-class representative, then
/// take the LGG. `anti_unify` stays dependency-free: the e-graph is the
/// caller's hook, and a term the canonicalizer cannot place stays itself.
pub fn generalize_with(
    left: &CoreIR,
    right: &CoreIR,
    canonicalize: &dyn Fn(&CoreIR) -> CoreIR,
) -> Option<Generalization> {
    generalize(&canonicalize(left), &canonicalize(right))
}

/// Specialize a generalized term. An unbound metavariable stays itself; every
/// metavariable the LGG introduced is bound by construction.
pub fn apply(term: &CoreIR, subst: &Subst) -> CoreIR {
    if let Node::Atom(Atom::Var(name)) = &term.node
        && let Some(bound) = subst.0.get(name)
    {
        return bound.clone();
    }
    let node = match &term.node {
        Node::Atom(atom) => Node::Atom(atom.clone()),
        Node::App { op, args } => Node::App {
            op: op.clone(),
            args: args.iter().map(|arg| apply(arg, subst)).collect(),
        },
        Node::Let { name, value, body } => Node::Let {
            name: name.clone(),
            value: Box::new(apply(value, subst)),
            body: Box::new(apply(body, subst)),
        },
        Node::Branch { guard, then, other } => Node::Branch {
            guard: Box::new(apply(guard, subst)),
            then: Box::new(apply(then, subst)),
            other: Box::new(apply(other, subst)),
        },
        Node::Fold(fold) => Node::Fold(Fold {
            init: fold.init.as_ref().map(|init| Box::new(apply(init, subst))),
            source: Box::new(apply(&fold.source, subst)),
            // A generalized fold step is a metavariable bound to the source's
            // operation literal; a concrete step is kept.
            step: match subst.0.get(&fold.step).map(|term| &term.node) {
                Some(Node::Atom(Atom::Lit(text))) => text.clone(),
                _ => fold.step.clone(),
            },
            params: fold
                .params
                .iter()
                .map(|param| apply(param, subst))
                .collect(),
            guard: fold
                .guard
                .as_ref()
                .map(|guard| Box::new(apply(guard, subst))),
        }),
        Node::Loop(loop_) => Node::Loop(Loop {
            header: Box::new(apply(&loop_.header, subst)),
            body: Box::new(apply(&loop_.body, subst)),
            completion: loop_
                .completion
                .as_ref()
                .map(|completion| Box::new(apply(completion, subst))),
        }),
        Node::Seq(items) => Node::Seq(items.iter().map(|item| apply(item, subst)).collect()),
        Node::Law(law) => Node::Law(Law {
            quantifiers: law.quantifiers.clone(),
            guard: law
                .guard
                .as_ref()
                .map(|guard| Box::new(apply(guard, subst))),
            body: Box::new(apply(&law.body, subst)),
            modality: law.modality.clone(),
            interval: law.interval,
            span: law.span.clone(),
        }),
    };
    CoreIR {
        node,
        span: term.span.clone(),
    }
}

#[derive(Default)]
struct Context {
    /// A metavariable is shared by every occurrence of the same differing pair.
    names: BTreeMap<(String, String), String>,
    terms: BTreeMap<String, (CoreIR, CoreIR)>,
    next: usize,
}

impl Context {
    fn var(&mut self, left: &CoreIR, right: &CoreIR) -> CoreIR {
        let key = (left.key(), right.key());
        let name = if let Some(name) = self.names.get(&key) {
            name.clone()
        } else {
            let name = format!("?{}", self.next);
            self.next += 1;
            self.names.insert(key, name.clone());
            self.terms
                .insert(name.clone(), (left.clone(), right.clone()));
            name
        };
        CoreIR::var(name)
    }
}

fn lgg(left: &CoreIR, right: &CoreIR, context: &mut Context) -> CoreIR {
    if left.key() == right.key() {
        return left.clone();
    }
    match (&left.node, &right.node) {
        (Node::Atom(_), Node::Atom(_)) => context.var(left, right),
        (
            Node::App {
                op: left_op,
                args: left_args,
            },
            Node::App {
                op: right_op,
                args: right_args,
            },
        ) if left_op == right_op && left_args.len() == right_args.len() => CoreIR {
            node: Node::App {
                op: left_op.clone(),
                args: left_args
                    .iter()
                    .zip(right_args)
                    .map(|(left, right)| lgg(left, right, context))
                    .collect(),
            },
            span: None,
        },
        (
            Node::Let {
                name: left_name,
                value: left_value,
                body: left_body,
            },
            Node::Let {
                name: right_name,
                value: right_value,
                body: right_body,
            },
        ) if left_name == right_name => CoreIR {
            node: Node::Let {
                name: left_name.clone(),
                value: Box::new(lgg(left_value, right_value, context)),
                body: Box::new(lgg(left_body, right_body, context)),
            },
            span: None,
        },
        (
            Node::Branch {
                guard: left_guard,
                then: left_then,
                other: left_other,
            },
            Node::Branch {
                guard: right_guard,
                then: right_then,
                other: right_other,
            },
        ) => CoreIR {
            node: Node::Branch {
                guard: Box::new(lgg(left_guard, right_guard, context)),
                then: Box::new(lgg(left_then, right_then, context)),
                other: Box::new(lgg(left_other, right_other, context)),
            },
            span: None,
        },
        (Node::Fold(left_fold), Node::Fold(right_fold)) => {
            fold_lgg(left_fold, right_fold, left, right, context)
        }
        (Node::Loop(left_loop), Node::Loop(right_loop)) => loop_lgg(left_loop, right_loop, context),
        (Node::Seq(left_items), Node::Seq(right_items))
            if left_items.len() == right_items.len() =>
        {
            CoreIR::seq(
                left_items
                    .iter()
                    .zip(right_items)
                    .map(|(left, right)| lgg(left, right, context))
                    .collect(),
            )
        }
        (Node::Law(left_law), Node::Law(right_law))
            if left_law.quantifiers == right_law.quantifiers
                && left_law.modality == right_law.modality
                && left_law.interval == right_law.interval =>
        {
            let guard = match (&left_law.guard, &right_law.guard) {
                (Some(left), Some(right)) => Some(Box::new(lgg(left, right, context))),
                (None, None) => None,
                _ => return context.var(left, right),
            };
            CoreIR {
                node: Node::Law(Law {
                    quantifiers: left_law.quantifiers.clone(),
                    guard,
                    body: Box::new(lgg(&left_law.body, &right_law.body, context)),
                    modality: left_law.modality.clone(),
                    interval: left_law.interval,
                    span: left_law.span.clone(),
                }),
                span: None,
            }
        }
        _ => context.var(left, right),
    }
}

fn fold_lgg(
    left: &Fold,
    right: &Fold,
    left_node: &CoreIR,
    right_node: &CoreIR,
    context: &mut Context,
) -> CoreIR {
    if left.params.len() != right.params.len() {
        return context.var(left_node, right_node);
    }
    // The fold operation is a parameter, not a shape: a sum and a count share
    // one fold and differ in this step. A step metavariable is bound to the
    // operation literal and `apply` restores it.
    let step = if left.step == right.step {
        left.step.clone()
    } else {
        let left_atom = CoreIR {
            node: Node::Atom(Atom::Lit(left.step.clone())),
            span: None,
        };
        let right_atom = CoreIR {
            node: Node::Atom(Atom::Lit(right.step.clone())),
            span: None,
        };
        match context.var(&left_atom, &right_atom).node {
            Node::Atom(Atom::Var(name)) => name,
            _ => return context.var(left_node, right_node),
        }
    };
    let init = match (&left.init, &right.init) {
        (Some(left), Some(right)) => Some(Box::new(lgg(left, right, context))),
        (None, None) => None,
        _ => return context.var(left_node, right_node),
    };
    let guard = match (&left.guard, &right.guard) {
        (Some(left), Some(right)) => Some(Box::new(lgg(left, right, context))),
        (None, None) => None,
        _ => return context.var(left_node, right_node),
    };
    CoreIR {
        node: Node::Fold(Fold {
            init,
            source: Box::new(lgg(&left.source, &right.source, context)),
            step,
            params: left
                .params
                .iter()
                .zip(&right.params)
                .map(|(left, right)| lgg(left, right, context))
                .collect(),
            guard,
        }),
        span: None,
    }
}

fn loop_lgg(left: &Loop, right: &Loop, context: &mut Context) -> CoreIR {
    let completion = match (&left.completion, &right.completion) {
        (Some(left), Some(right)) => Some(Box::new(lgg(left, right, context))),
        (None, None) => None,
        _ => {
            return context.var(
                &CoreIR {
                    node: Node::Loop(left.clone()),
                    span: None,
                },
                &CoreIR {
                    node: Node::Loop(right.clone()),
                    span: None,
                },
            );
        }
    };
    CoreIR {
        node: Node::Loop(Loop {
            header: Box::new(lgg(&left.header, &right.header, context)),
            body: Box::new(lgg(&left.body, &right.body, context)),
            completion,
        }),
        span: None,
    }
}

/// Enfold any set of terms: one template and the finite table of substitutions
/// that reconstruct each member. One term that does not share the template
/// makes the set heterogeneous, and it refuses (`None`); a vacuous abstraction
/// is a distinction destroyed, not a law found (rule 131).
pub fn generalize_all(terms: &[CoreIR]) -> Option<ArmCluster> {
    let (first, rest) = terms.split_first()?;
    if rest.is_empty() {
        return Some(ArmCluster {
            template: first.clone(),
            rows: vec![Subst::default()],
        });
    }
    let mut template = first.clone();
    for term in rest {
        template = generalize(&template, term)?.term;
    }
    let mut rows = Vec::new();
    for term in terms {
        let mut subst = Subst::default();
        if !bind_term(&template, term, &mut subst) {
            return None;
        }
        if apply(&template, &subst).key() != term.key() {
            return None;
        }
        rows.push(subst);
    }
    Some(ArmCluster { template, rows })
}

/// A cluster of sibling arms: one parametric law and the finite table of rows
/// that recovers each arm. The bound fragment is an `App` of differing
/// arguments (a dispatch row); a `Let`/`Branch`/`Fold`/`Loop`/`Law` body is a
/// named gap, never a guessed table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmCluster {
    pub template: CoreIR,
    pub rows: Vec<Subst>,
}

/// Enfold sibling arms: the least general generalization of the whole set,
/// with a table that recovers every arm. One arm that does not share the
/// template makes the set heterogeneous, and it refuses (rule 131: a vacuous
/// abstraction is a distinction destroyed, not a law found).
pub fn cluster_arms(terms: &[CoreIR]) -> Option<ArmCluster> {
    if terms.len() < 2 {
        return None;
    }
    let cluster = generalize_all(terms)?;
    if !matches!(cluster.template.node, Node::App { .. } | Node::Atom(_)) {
        return None;
    }
    Some(cluster)
}

/// Match a template against one term, binding each metavariable by name. The
/// template must cover every node shape of the term exactly; any mismatch
/// refuses.
fn bind_term(template: &CoreIR, term: &CoreIR, subst: &mut Subst) -> bool {
    if let Node::Atom(Atom::Var(name)) = &template.node
        && name.starts_with('?')
    {
        if let Some(existing) = subst.0.get(name) {
            return existing.key() == term.key();
        }
        subst.0.insert(name.clone(), term.clone());
        return true;
    }
    match (&template.node, &term.node) {
        (Node::Atom(left), Node::Atom(right)) => left == right,
        (
            Node::App {
                op: left_op,
                args: left_args,
            },
            Node::App {
                op: right_op,
                args: right_args,
            },
        ) => {
            left_op == right_op
                && left_args.len() == right_args.len()
                && left_args
                    .iter()
                    .zip(right_args)
                    .all(|(left, right)| bind_term(left, right, subst))
        }
        (
            Node::Let {
                name: left_name,
                value: left_value,
                body: left_body,
            },
            Node::Let {
                name: right_name,
                value: right_value,
                body: right_body,
            },
        ) => {
            left_name == right_name
                && bind_term(left_value, right_value, subst)
                && bind_term(left_body, right_body, subst)
        }
        (
            Node::Branch {
                guard: left_guard,
                then: left_then,
                other: left_other,
            },
            Node::Branch {
                guard: right_guard,
                then: right_then,
                other: right_other,
            },
        ) => {
            bind_term(left_guard, right_guard, subst)
                && bind_term(left_then, right_then, subst)
                && bind_term(left_other, right_other, subst)
        }
        (Node::Fold(left), Node::Fold(right)) => bind_fold(left, right, subst),
        (Node::Loop(left), Node::Loop(right)) => {
            bind_opt(&left.completion, &right.completion, subst)
                && bind_term(&left.header, &right.header, subst)
                && bind_term(&left.body, &right.body, subst)
        }
        (Node::Seq(left_items), Node::Seq(right_items)) => {
            left_items.len() == right_items.len()
                && left_items
                    .iter()
                    .zip(right_items)
                    .all(|(left, right)| bind_term(left, right, subst))
        }
        (Node::Law(left), Node::Law(right)) => {
            left.quantifiers == right.quantifiers
                && left.modality == right.modality
                && left.interval == right.interval
                && bind_opt(&left.guard, &right.guard, subst)
                && bind_term(&left.body, &right.body, subst)
        }
        _ => false,
    }
}

fn bind_opt(left: &Option<Box<CoreIR>>, right: &Option<Box<CoreIR>>, subst: &mut Subst) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => bind_term(left, right, subst),
        (None, None) => true,
        _ => false,
    }
}

fn bind_fold(left: &Fold, right: &Fold, subst: &mut Subst) -> bool {
    if left.params.len() != right.params.len() {
        return false;
    }
    let step_ok = if left.step == right.step {
        true
    } else if left.step.starts_with('?') {
        let atom = CoreIR::lit(right.step.clone());
        match subst.0.get(&left.step) {
            Some(existing) => existing.key() == atom.key(),
            None => {
                subst.0.insert(left.step.clone(), atom);
                true
            }
        }
    } else {
        false
    };
    step_ok
        && bind_opt(&left.init, &right.init, subst)
        && bind_term(&left.source, &right.source, subst)
        && left
            .params
            .iter()
            .zip(&right.params)
            .all(|(left, right)| bind_term(left, right, subst))
        && bind_opt(&left.guard, &right.guard, subst)
}

/// Rooted structural atoms of a term: a node's path from the root plus the
/// constructor constraints needed to reach it. Two terms share an atom only
/// when the LGG keeps common structure at that path, so atoms are sound
/// points of contact for the order law.
pub fn distinction_atoms(term: &CoreIR) -> BTreeSet<String> {
    core_grid(term).atoms()
}

/// Lower a term to the one distinction grid: every node is a contact at its
/// rooted edge path.
pub fn core_grid(term: &CoreIR) -> DistinctionGrid {
    let mut grid = DistinctionGrid::new();
    insert_node(term, Vec::new(), &mut grid);
    grid
}

fn insert_node(term: &CoreIR, path: Vec<String>, grid: &mut DistinctionGrid) {
    grid.insert_owned(path.clone(), node_label(&term.node), true);
    let child = |segment: &str| {
        let mut child = path.clone();
        child.push(segment.to_string());
        child
    };
    match &term.node {
        Node::Atom(_) => {}
        Node::App { args, .. } => {
            for (index, arg) in args.iter().enumerate() {
                insert_node(arg, child(&index.to_string()), grid);
            }
        }
        Node::Let { value, body, .. } => {
            insert_node(value, child("value"), grid);
            insert_node(body, child("body"), grid);
        }
        Node::Branch { guard, then, other } => {
            insert_node(guard, child("guard"), grid);
            insert_node(then, child("then"), grid);
            insert_node(other, child("other"), grid);
        }
        Node::Fold(fold) => {
            if let Some(init) = &fold.init {
                insert_node(init, child("init"), grid);
            }
            insert_node(&fold.source, child("source"), grid);
            for (index, param) in fold.params.iter().enumerate() {
                insert_node(param, child(&format!("param{index}")), grid);
            }
            if let Some(guard) = &fold.guard {
                insert_node(guard, child("guard"), grid);
            }
        }
        Node::Loop(loop_) => {
            insert_node(&loop_.header, child("header"), grid);
            insert_node(&loop_.body, child("body"), grid);
            if let Some(completion) = &loop_.completion {
                insert_node(completion, child("completion"), grid);
            }
        }
        Node::Seq(items) => {
            for (index, item) in items.iter().enumerate() {
                insert_node(item, child(&index.to_string()), grid);
            }
        }
        Node::Law(law) => {
            if let Some(guard) = &law.guard {
                insert_node(guard, child("guard"), grid);
            }
            insert_node(&law.body, child("body"), grid);
        }
    }
}

fn node_label(node: &Node) -> String {
    match node {
        Node::Atom(Atom::Lit(text)) => format!("lit({text})"),
        Node::Atom(Atom::Var(name)) => format!("var({name})"),
        Node::Atom(Atom::Place(name)) => format!("place({name})"),
        Node::App { op, args } => format!("app({op})/{}", args.len()),
        Node::Let { name, .. } => format!("let({name})"),
        Node::Branch { .. } => "branch".to_string(),
        Node::Fold(fold) => format!(
            "fold(init={},guard={},params={})",
            fold.init.is_some(),
            fold.guard.is_some(),
            fold.params.len()
        ),
        Node::Loop(loop_) => format!("loop(completion={})", loop_.completion.is_some()),
        Node::Seq(items) => format!("seq({})", items.len()),
        Node::Law(law) => format!(
            "law(q={:?},mod={},guard={},interval={:?})",
            law.quantifiers,
            law.modality,
            law.guard.is_some(),
            law.interval
        ),
    }
}

impl Distinction for CoreIR {
    type Form = ArmCluster;
    type Key = String;

    fn key(&self) -> String {
        CoreIR::key(self)
    }

    fn grid(&self) -> DistinctionGrid {
        core_grid(self)
    }

    fn form_grid(cluster: &ArmCluster) -> DistinctionGrid {
        core_grid(&cluster.template)
    }

    fn enfold(members: &[CoreIR]) -> Option<ArmCluster> {
        if members.len() < 2 {
            return None;
        }
        let cluster = generalize_all(members)?;
        if matches!(cluster.template.node, Node::Atom(Atom::Var(_))) {
            return None;
        }
        Some(cluster)
    }

    fn unfold(cluster: &ArmCluster, member: &CoreIR) -> Option<CoreIR> {
        let want = member.key();
        cluster.rows.iter().find_map(|row| {
            let term = apply(&cluster.template, row);
            (term.key() == want).then_some(term)
        })
    }

    fn is_vacuous(cluster: &ArmCluster) -> bool {
        matches!(cluster.template.node, Node::Atom(Atom::Var(_)))
    }

    fn differences(cluster: &ArmCluster) -> usize {
        cluster.rows.first().map(|row| row.0.len()).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth_body::{Body, Reduction, Transform};

    fn reduce(collection: &str, value: &str) -> CoreIR {
        let transform = Transform {
            collection: collection.to_string(),
            filter: None,
            map: Some(("item".to_string(), value.to_string())),
            map_ref: false,
            fallible: false,
            copied: false,
            cloned: false,
            prefix: Vec::new(),
            binders: None,
        };
        Body::Reduce {
            collection: collection.to_string(),
            reduction: Reduction::Sum,
            transform,
            identity: Some("0".to_string()),
        }
        .lower()
    }

    #[test]
    fn the_lgg_specializes_back_to_both_bodies() {
        let left = reduce("items", "item.cents");
        let right = reduce("entries", "entry.cents");
        let generalization = generalize(&left, &right).expect("a shared reduction");
        assert_eq!(
            apply(&generalization.term, &generalization.left).key(),
            left.key()
        );
        assert_eq!(
            apply(&generalization.term, &generalization.right).key(),
            right.key()
        );
        assert!(
            generalization.term.key().contains("fold"),
            "the shared structure is the fold: {}",
            generalization.term.key()
        );
    }

    #[test]
    fn identical_terms_generalize_to_themselves() {
        let term = reduce("items", "item.cents");
        let generalization = generalize(&term, &term).expect("identity");
        assert!(generalization.left.0.is_empty(), "no metavariable");
        assert_eq!(generalization.term.key(), term.key());
    }

    #[test]
    fn an_unrelated_pair_is_refused() {
        let fold = reduce("items", "item.cents");
        let quote = Body::Quote {
            value: "a + b".to_string(),
        }
        .lower();
        assert!(
            generalize(&fold, &quote).is_none(),
            "a bare variable is not a law"
        );
    }

    #[test]
    fn a_law_generalizes_its_body() {
        let left = CoreIR {
            node: Node::Law(Law {
                quantifiers: vec!["x".to_string()],
                guard: Some(Box::new(CoreIR::lit("x is empty"))),
                body: Box::new(CoreIR::lit("None")),
                modality: "must".to_string(),
                interval: None,
                span: None,
            }),
            span: None,
        };
        let right = CoreIR {
            node: Node::Law(Law {
                quantifiers: vec!["x".to_string()],
                guard: Some(Box::new(CoreIR::lit("x is empty"))),
                body: Box::new(CoreIR::lit("Some(x)")),
                modality: "must".to_string(),
                interval: None,
                span: None,
            }),
            span: None,
        };
        let generalization = generalize(&left, &right).expect("shared guard");
        assert_eq!(
            apply(&generalization.term, &generalization.left).key(),
            left.key()
        );
        assert_eq!(
            apply(&generalization.term, &generalization.right).key(),
            right.key()
        );
        assert_eq!(generalization.left.0.len(), 1, "one distinction: the body");
    }

    #[test]
    fn a_cluster_of_arms_is_one_law_and_a_table() {
        let arms = vec![
            CoreIR::app("value", vec![CoreIR::lit("--text"), CoreIR::lit("a path")]),
            CoreIR::app("value", vec![CoreIR::lit("--gold"), CoreIR::lit("a TSV")]),
            CoreIR::app("value", vec![CoreIR::lit("--out"), CoreIR::lit("a path")]),
        ];
        let cluster = cluster_arms(&arms).expect("one template");
        assert_eq!(cluster.rows.len(), arms.len());
        for (term, row) in arms.iter().zip(&cluster.rows) {
            assert_eq!(apply(&cluster.template, row).key(), term.key());
        }
        assert!(matches!(cluster.template.node, Node::App { .. }));
        // A heterogeneous arm refuses: there is no one template.
        let mixed = vec![
            CoreIR::app("value", vec![CoreIR::lit("--text")]),
            CoreIR::app("count", vec![CoreIR::lit("xs")]),
        ];
        assert!(cluster_arms(&mixed).is_none());
    }

    #[test]
    fn three_terms_fold_to_one_pattern_and_the_order_finds_it() {
        let terms = vec![
            reduce("items", "item.cents"),
            reduce("entries", "entry.cents"),
            reduce("rows", "row.cents"),
        ];
        let cluster = generalize_all(&terms).expect("one fold skeleton");
        assert_eq!(cluster.rows.len(), terms.len());
        for term in &terms {
            let rebuilt = <CoreIR as Distinction>::unfold(&cluster, term).expect("unfold");
            assert_eq!(rebuilt.key(), term.key());
        }
        match crate::order::highest(&terms) {
            crate::order::Highest::Found(found) => {
                assert_eq!(found.members.len(), 3);
                assert_eq!(found.differences(), cluster.rows[0].0.len());
            }
            other => panic!("expected one shared fold, got {other:?}"),
        }
    }

    #[test]
    fn a_shared_child_is_not_a_shared_root_shape() {
        let left = CoreIR::app("f", vec![CoreIR::lit("a")]);
        let right = CoreIR::app("g", vec![CoreIR::lit("a")]);
        assert!(
            distinction_atoms(&left).is_disjoint(&distinction_atoms(&right)),
            "different root operations share no rooted atom"
        );
        assert!(generalize(&left, &right).is_none());
        match crate::order::highest(&[left, right]) {
            crate::order::Highest::Refused(crate::order::Refusal::NoCommonForm { .. }) => {}
            other => panic!("expected a named refusal, got {other:?}"),
        }
    }

    #[test]
    fn unrelated_terms_refuse_the_order() {
        let fold = reduce("items", "item.cents");
        let quote = Body::Quote {
            value: "a + b".to_string(),
        }
        .lower();
        match crate::order::highest(&[fold, quote]) {
            crate::order::Highest::Refused(crate::order::Refusal::NoCommonForm { .. }) => {}
            other => panic!("expected a named refusal, got {other:?}"),
        }
    }
}
