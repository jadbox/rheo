//! Fold/unfold projection over the ground proof DAG.
//!
//! A **fold** is a canonical rule schema plus its ground instances. The ground
//! proof DAG is the explicate view; the fold is the implicate schema. A **cut**
//! selects roots by predicate or query and includes the full premise closure.
//! The fold is a view only: it never changes the closure or the proof hash.

use crate::canonical::GroundAtom;
use crate::proof::{NodeId, Support};
use crate::reason::{Answer, Knowledge};
use crate::syntax::{Atom, Term};
use crate::trace::Law;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fold {
    pub rule: usize,
    pub schema: String,
    pub head_pred: String,
    pub instances: Vec<NodeId>,
    pub substitutions: Vec<BTreeMap<String, String>>,
    pub spans: BTreeSet<String>,
    pub partial: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionFold {
    pub action: String,
    pub command_template: String,
    pub requires: Vec<String>,
    pub effects: Vec<String>,
    pub instances: Vec<String>,
    pub support: usize,
    pub spans: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldView {
    pub folds: Vec<Fold>,
    pub actions: Vec<ActionFold>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutView {
    pub roots: BTreeSet<NodeId>,
    pub nodes: BTreeSet<NodeId>,
    pub folds: Vec<Fold>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FoldError {
    MissingRule(usize),
    HeadMismatch(NodeId),
    NoRoots,
    NoProof,
    MissingPremise(NodeId),
    Unreachable(NodeId),
}

impl fmt::Display for FoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingRule(rule) => write!(f, "proof references missing rule {rule}"),
            Self::HeadMismatch(node) => write!(f, "proof node {node} does not match its rule head"),
            Self::NoRoots => write!(f, "cut has no roots"),
            Self::NoProof => write!(f, "query has no proof"),
            Self::MissingPremise(node) => write!(f, "node {node} is missing a premise"),
            Self::Unreachable(node) => write!(f, "node {node} is not reachable from the cut roots"),
        }
    }
}

fn render_term(term: &Term) -> String {
    match term {
        Term::Const(value) => value.clone(),
        Term::Var(name) => format!("?{name}"),
    }
}

fn render_atom(atom: &Atom) -> String {
    format!(
        "{}({})",
        atom.pred,
        atom.args
            .iter()
            .map(render_term)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

fn render_rule(rule: &crate::compaction::CanonicalRule) -> String {
    let body = rule
        .body
        .iter()
        .map(render_atom)
        .collect::<Vec<_>>()
        .join(", ");
    format!("{} :- {}", render_atom(&rule.head), body)
}

fn unify_head(head: &Atom, atom: &GroundAtom) -> Option<BTreeMap<String, String>> {
    if head.pred != atom.pred || head.args.len() != atom.args.len() {
        return None;
    }
    let mut substitutions = BTreeMap::new();
    for (term, value) in head.args.iter().zip(&atom.args) {
        match term {
            Term::Const(constant) => {
                if constant != value {
                    return None;
                }
            }
            Term::Var(name) => {
                if let Some(previous) = substitutions.insert(name.clone(), value.clone())
                    && previous != *value
                {
                    return None;
                }
            }
        }
    }
    Some(substitutions)
}

impl FoldView {
    pub fn build(knowledge: &Knowledge) -> Result<Self, FoldError> {
        let mut groups: BTreeMap<usize, Vec<NodeId>> = BTreeMap::new();
        for (node_id, node) in knowledge.proofs.nodes.iter().enumerate() {
            if let Support::Rule { rule, .. } = node.support {
                groups.entry(rule).or_default().push(node_id);
            }
        }
        let mut folds = Vec::with_capacity(groups.len());
        for (rule_index, instances) in groups {
            let rule = knowledge
                .canonical_rules()
                .get(rule_index)
                .ok_or(FoldError::MissingRule(rule_index))?;
            let mut substitutions = Vec::with_capacity(instances.len());
            for node_id in &instances {
                let atom = &knowledge.proofs.nodes[*node_id].atom;
                let substitution =
                    unify_head(&rule.head, atom).ok_or(FoldError::HeadMismatch(*node_id))?;
                substitutions.push(substitution);
            }
            folds.push(Fold {
                rule: rule_index,
                schema: render_rule(rule),
                head_pred: rule.head.pred.clone(),
                instances,
                substitutions,
                spans: rule
                    .spans
                    .iter()
                    .map(|span| span.source.to_string())
                    .collect(),
                partial: false,
            });
        }
        Ok(Self {
            folds,
            actions: Vec::new(),
        })
    }

    /// Admit a learned action law alongside the proof folds. The action fold
    /// records the trace instances, support, and spans.
    pub fn admit(mut self, law: &Law) -> Self {
        self.actions.push(ActionFold {
            action: law.action.clone(),
            command_template: law.command_template.clone(),
            requires: law.requires_template.clone(),
            effects: law
                .effects_template
                .iter()
                .map(|effect| format!("{}:{}:{}", effect.condition, effect.kind, effect.value))
                .collect(),
            instances: law.instances.clone(),
            support: law.support,
            spans: law.spans.clone(),
        });
        self
    }

    pub fn rule_nodes(&self) -> BTreeSet<NodeId> {
        self.folds
            .iter()
            .flat_map(|fold| fold.instances.iter().copied())
            .collect()
    }

    pub fn render(&self) -> String {
        let mut text = String::new();
        for fold in &self.folds {
            text.push_str(&format!(
                "rule {}: {}  instances={} spans={}\n",
                fold.rule,
                fold.schema,
                fold.instances.len(),
                fold.spans.iter().cloned().collect::<Vec<_>>().join(",")
            ));
            for (node, substitution) in fold.instances.iter().zip(&fold.substitutions) {
                let values = substitution
                    .iter()
                    .map(|(variable, value)| format!("{variable}={value}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                text.push_str(&format!("  node {node}: {values}\n"));
            }
        }
        for action in &self.actions {
            text.push_str(&format!(
                "action {}: {} -> {}  support={} instances={} spans={}\n",
                action.action,
                action.command_template,
                action.effects.join(", "),
                action.support,
                action.instances.join(","),
                action.spans.iter().cloned().collect::<Vec<_>>().join(",")
            ));
        }
        text
    }

    pub fn cut_by_predicate(
        &self,
        knowledge: &Knowledge,
        predicate: &str,
    ) -> Result<CutView, FoldError> {
        let roots: BTreeSet<NodeId> = self
            .folds
            .iter()
            .filter(|fold| fold.head_pred == predicate)
            .flat_map(|fold| fold.instances.iter().copied())
            .collect();
        if roots.is_empty() {
            return Err(FoldError::NoRoots);
        }
        CutView::from_roots(knowledge, self, roots)
    }

    pub fn cut_by_query(
        &self,
        knowledge: &Knowledge,
        query: &GroundAtom,
        as_of: usize,
    ) -> Result<CutView, FoldError> {
        match knowledge.answer_at(query, as_of) {
            Answer::Proven { root, .. } => {
                CutView::from_roots(knowledge, self, std::iter::once(root).collect())
            }
            _ => Err(FoldError::NoProof),
        }
    }
}

impl CutView {
    fn from_roots(
        knowledge: &Knowledge,
        view: &FoldView,
        roots: BTreeSet<NodeId>,
    ) -> Result<Self, FoldError> {
        let mut nodes = BTreeSet::new();
        let mut stack: Vec<NodeId> = roots.iter().copied().collect();
        while let Some(node_id) = stack.pop() {
            if !nodes.insert(node_id) {
                continue;
            }
            if let Support::Rule { premises, .. } = &knowledge.proofs.nodes[node_id].support {
                stack.extend(premises.iter().copied());
            }
        }
        let mut folds = Vec::new();
        for fold in &view.folds {
            let instances: Vec<NodeId> = fold
                .instances
                .iter()
                .copied()
                .filter(|node| nodes.contains(node))
                .collect();
            if instances.is_empty() {
                continue;
            }
            let substitutions = instances
                .iter()
                .map(|node| {
                    fold.instances
                        .iter()
                        .position(|candidate| candidate == node)
                        .map(|index| fold.substitutions[index].clone())
                        .expect("instance belongs to fold")
                })
                .collect();
            folds.push(Fold {
                rule: fold.rule,
                schema: fold.schema.clone(),
                head_pred: fold.head_pred.clone(),
                instances,
                substitutions,
                spans: fold.spans.clone(),
                partial: true,
            });
        }
        let cut = Self {
            roots,
            nodes,
            folds,
        };
        cut.verify(knowledge)?;
        Ok(cut)
    }

    pub fn verify(&self, knowledge: &Knowledge) -> Result<(), FoldError> {
        for root in &self.roots {
            if !self.nodes.contains(root) {
                return Err(FoldError::Unreachable(*root));
            }
        }
        for node_id in &self.nodes {
            let node = &knowledge.proofs.nodes[*node_id];
            if let Support::Rule { premises, .. } = &node.support {
                for premise in premises {
                    if !self.nodes.contains(premise) {
                        return Err(FoldError::MissingPremise(*node_id));
                    }
                }
            }
        }
        let mut reached = BTreeSet::new();
        let mut stack: Vec<NodeId> = self.roots.iter().copied().collect();
        while let Some(node_id) = stack.pop() {
            if !reached.insert(node_id) {
                continue;
            }
            if let Support::Rule { premises, .. } = &knowledge.proofs.nodes[node_id].support {
                stack.extend(premises.iter().copied());
            }
        }
        if reached != self.nodes {
            let extra = self.nodes.difference(&reached).next().copied();
            return Err(FoldError::Unreachable(extra.unwrap_or(0)));
        }
        Ok(())
    }

    pub fn render(&self) -> String {
        let mut text = format!(
            "cut roots={} nodes={} folds={}\n",
            self.roots.len(),
            self.nodes.len(),
            self.folds.len()
        );
        for fold in &self.folds {
            text.push_str(&format!(
                "rule {}: {}  instances={}{}\n",
                fold.rule,
                fold.schema,
                fold.instances.len(),
                if fold.partial { " (partial)" } else { "" }
            ));
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canonical::GroundAtom;
    use crate::trace::Law;

    const PROGRAM: &str = "sort thing.\npred p(thing).\npred q(thing).\nfact @src(\"p1\") p(a).\nrule @src(\"r1\") q(?x) :- p(?x).\n";

    #[test]
    fn a_fold_view_builds_admits_and_cuts() {
        let program = crate::parse_program(PROGRAM).expect("program");
        let knowledge = crate::evaluate(&program).expect("knowledge");
        let view = FoldView::build(&knowledge).expect("fold view");
        assert!(!view.folds.is_empty());
        let law = Law {
            action: "open".to_string(),
            command_template: "open {name}".to_string(),
            requires_template: Vec::new(),
            effects_template: Vec::new(),
            support: 0,
            spans: ["p1".to_string()].into_iter().collect(),
            instances: Vec::new(),
        };
        let view = view.admit(&law);
        assert_eq!(view.actions.len(), 1);
        let text = view.render();
        assert!(text.contains("action open"), "{text}");
        let query = GroundAtom::new("q", vec!["a".to_string()]);
        let cut = view
            .cut_by_query(&knowledge, &query, usize::MAX)
            .expect("cut");
        let rendered = cut.render();
        assert!(rendered.contains("cut roots="), "{rendered}");
    }
}
