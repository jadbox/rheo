//! A minimal proof-producing relational e-graph over `CoreIR`.
//!
//! One congruence closure, one Horn-guarded axiom, one checkable proof:
//!
//! - `add` hash-conses a `CoreIR` term into an e-class;
//! - `rebuild` canonicalizes every `App`'s arguments and unions congruent
//!   applications (`Step::Congruence`);
//! - `apply_argmin` fires `first(sort_by(xs, k)) = argmin(xs, k)` only when
//!   the stable-sort, pure-key, and order-unobserved obligations hold
//!   (`Step::Rewrite`);
//! - `verify` replays the proof list against the nodes and checks every shape
//!   and obligation without re-running saturation.
//!
//! This is the S1.1 slice: deterministic union-find and congruence over
//! `CoreIR`, with one axiom. AC-canonicalization and the full axiom library
//! are later slices.

use crate::core_ir::{Atom, CoreIR, Node as CoreNode};
use crate::refine::{Cost, RealizationForm, ResourceProfile, profile};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum ENode {
    Leaf(String),
    App { op: String, args: Vec<usize> },
}

/// The obligations a Horn-guarded rewrite must discharge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Guards {
    pub stable_sort: bool,
    pub pure_key: bool,
    pub order_unobserved: bool,
    /// The map's source is pure, so an identity map copies nothing.
    pub pure_source: bool,
}

impl Guards {
    pub fn all(self) -> bool {
        self.stable_sort && self.pure_key && self.order_unobserved
    }
}

/// One recorded equality. `a` and `b` are the node ids the step joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Congruence { op: String, args: Vec<usize> },
    Rewrite { rule: String, guards: Guards },
    IdentityMap { pure_source: bool },
}

#[derive(Debug, Clone)]
struct Proof {
    a: usize,
    b: usize,
    step: Step,
}

/// A deterministic e-graph. Ids are allocation order; unions always attach the
/// larger root to the smaller, so the closure is order-independent.
pub struct EGraph {
    nodes: Vec<ENode>,
    profiles: Vec<ResourceProfile>,
    parent: Vec<usize>,
    hashcons: BTreeMap<ENode, usize>,
    proofs: Vec<Proof>,
    /// The original term for a non-App leaf, so extraction preserves its node
    /// kind instead of collapsing it to a literal key.
    origins: Vec<Option<CoreIR>>,
}

impl Default for EGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl EGraph {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            profiles: Vec::new(),
            parent: Vec::new(),
            hashcons: BTreeMap::new(),
            proofs: Vec::new(),
            origins: Vec::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The e-class id of a term.
    pub fn add(&mut self, term: &CoreIR) -> usize {
        match &term.node {
            CoreNode::App { op, args } => {
                let args: Vec<usize> = args.iter().map(|arg| self.add(arg)).collect();
                self.intern(
                    ENode::App {
                        op: op.clone(),
                        args,
                    },
                    None,
                )
            }
            CoreNode::Atom(Atom::Place(name)) => {
                self.intern(ENode::Leaf(format!("${name}")), None)
            }
            CoreNode::Atom(Atom::Var(name)) => {
                self.intern(ENode::Leaf(format!("?{name}")), None)
            }
            CoreNode::Atom(Atom::Lit(text)) => self.intern(ENode::Leaf(text.clone()), None),
            // A non-App node is opaque to the congruence; its key is its
            // canonical identity, and its original term is the reconstruction.
            _ => self.intern(ENode::Leaf(term.key()), Some(term.clone())),
        }
    }

    fn intern(&mut self, node: ENode, origin: Option<CoreIR>) -> usize {
        if let Some(&id) = self.hashcons.get(&node) {
            return id;
        }
        let id = self.nodes.len();
        let profile = self.node_profile(&node);
        self.nodes.push(node.clone());
        self.profiles.push(profile);
        self.parent.push(id);
        self.origins.push(origin);
        self.hashcons.insert(node, id);
        id
    }

    pub fn find(&mut self, mut id: usize) -> usize {
        while self.parent[id] != id {
            self.parent[id] = self.parent[self.parent[id]];
            id = self.parent[id];
        }
        id
    }

    fn union(&mut self, a: usize, b: usize, step: Step) -> bool {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return false;
        }
        let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
        self.parent[hi] = lo;
        self.proofs.push(Proof { a, b, step });
        true
    }

    /// Canonicalize every application's arguments; a duplicate canonical
    /// application is a congruence union. Returns whether anything changed.
    pub fn rebuild(&mut self) -> bool {
        let mut changed = false;
        let mut seen: BTreeMap<ENode, usize> = BTreeMap::new();
        for id in 0..self.nodes.len() {
            if self.find(id) != id {
                continue;
            }
            let node = match self.nodes[id].clone() {
                ENode::App { op, args } => {
                    let args: Vec<usize> = args.iter().map(|arg| self.find(*arg)).collect();
                    ENode::App { op, args }
                }
                other => other,
            };
            if let Some(&other) = seen.get(&node) {
                let (op, args) = match &node {
                    ENode::App { op, args } => (op.clone(), args.clone()),
                    _ => (String::new(), Vec::new()),
                };
                if self.union(id, other, Step::Congruence { op, args }) {
                    changed = true;
                }
            } else {
                seen.insert(node.clone(), id);
            }
            let profile = self.node_profile(&node);
            self.profiles[id] = profile;
            self.nodes[id] = node;
        }
        changed
    }

    /// Fire `first(sort_by(xs, k)) = argmin(xs, k)` under its obligations.
    pub fn apply_argmin(&mut self, guards: Guards) -> usize {
        if !guards.all() {
            return 0;
        }
        let ids: Vec<usize> = (0..self.nodes.len())
            .filter(|id| self.find(*id) == *id)
            .collect();
        let mut applications = 0;
        for id in ids {
            let ENode::App { op, args } = self.nodes[id].clone() else {
                continue;
            };
            if op != "first" || args.len() != 1 {
                continue;
            }
            let sort = self.find(args[0]);
            let ENode::App {
                op: sort_op,
                args: sort_args,
            } = self.nodes[sort].clone()
            else {
                continue;
            };
            if sort_op != "sort_by" || sort_args.len() != 2 {
                continue;
            }
            let argmin = self.intern(
                ENode::App {
                    op: "argmin".to_string(),
                    args: sort_args,
                },
                None,
            );
            if self.union(
                id,
                argmin,
                Step::Rewrite {
                    rule: "sort_then_first".to_string(),
                    guards,
                },
            ) {
                applications += 1;
            }
        }
        applications
    }

    /// Fire map(xs, x, x) = xs: the map value is exactly its parameter, so
    /// the map is a pure identity. A different value, or an impure source,
    /// refuses.
    pub fn apply_identity_map(&mut self, pure_source: bool) -> usize {
        if !pure_source {
            return 0;
        }
        let ids: Vec<usize> = (0..self.nodes.len())
            .filter(|id| self.find(*id) == *id)
            .collect();
        let mut applications = 0;
        for id in ids {
            let ENode::App { op, args } = self.nodes[id].clone() else {
                continue;
            };
            if op != "map" || args.len() != 3 {
                continue;
            }
            let (ENode::Leaf(param), ENode::Leaf(value)) =
                (&self.nodes[args[1]], &self.nodes[args[2]])
            else {
                continue;
            };
            let Some(name) = param.strip_prefix('?') else {
                continue;
            };
            if name != value {
                continue;
            }
            let source = args[0];
            if self.union(id, source, Step::IdentityMap { pure_source: true }) {
                applications += 1;
            }
        }
        applications
    }

    /// Rebuild and rewrite until a fixpoint (or the fuel cap).
    pub fn saturate(&mut self, guards: Guards, max_iters: usize) -> usize {
        let mut rewrites = 0;
        for _ in 0..max_iters {
            let mut changed = self.rebuild();
            let applied = self.apply_argmin(guards);
            let identities = self.apply_identity_map(guards.pure_source);
            rewrites += applied + identities;
            changed |= applied + identities > 0;
            if !changed {
                break;
            }
        }
        rewrites
    }

    /// Replay the proof without re-running saturation. Every step's shape and
    /// obligation is checked; the final classes must agree.
    pub fn verify(&self, a: usize, b: usize) -> Result<(), String> {
        let mut union = UnionFind::new(self.nodes.len());
        for proof in &self.proofs {
            match &proof.step {
                Step::Rewrite { rule, guards } => {
                    if rule != "sort_then_first" {
                        return Err(format!("unknown rule `{rule}`"));
                    }
                    if !guards.all() {
                        return Err("a rewrite fired without its obligations".to_string());
                    }
                    let (
                        ENode::App { op, args },
                        ENode::App {
                            op: right_op,
                            args: right_args,
                        },
                    ) = (&self.nodes[proof.a], &self.nodes[proof.b])
                    else {
                        return Err("a rewrite joins a non-application".to_string());
                    };
                    if op != "first"
                        || args.len() != 1
                        || right_op != "argmin"
                        || right_args.len() != 2
                    {
                        return Err("a rewrite's shapes are wrong".to_string());
                    }
                    let sort = &self.nodes[args[0]];
                    let ENode::App {
                        op: sort_op,
                        args: sort_args,
                    } = sort
                    else {
                        return Err("the first's argument is not a sort".to_string());
                    };
                    if sort_op != "sort_by" || sort_args != right_args {
                        return Err("the rewrite's key or collection differs".to_string());
                    }
                }
                Step::IdentityMap { pure_source } => {
                    if !pure_source {
                        return Err("an identity map fired without a pure source".to_string());
                    }
                    let (ENode::App { op, args }, ENode::Leaf(_source)) =
                        (&self.nodes[proof.a], &self.nodes[proof.b])
                    else {
                        return Err("an identity map's shapes are wrong".to_string());
                    };
                    if op != "map" || args.len() != 3 {
                        return Err("an identity map is not a map".to_string());
                    }
                    let (ENode::Leaf(param), ENode::Leaf(value)) =
                        (&self.nodes[args[1]], &self.nodes[args[2]])
                    else {
                        return Err("an identity map's closure is not a binder".to_string());
                    };
                    let Some(name) = param.strip_prefix('?') else {
                        return Err("an identity map's parameter is not a binder".to_string());
                    };
                    if name != value {
                        return Err("an identity map's value is not its parameter".to_string());
                    }
                    if self.nodes[args[0]] != self.nodes[proof.b] {
                        return Err("an identity map's source differs".to_string());
                    }
                }
                Step::Congruence { op, args } => {
                    let (
                        ENode::App {
                            op: left_op,
                            args: left_args,
                        },
                        ENode::App {
                            op: right_op,
                            args: right_args,
                        },
                    ) = (&self.nodes[proof.a], &self.nodes[proof.b])
                    else {
                        return Err("a congruence joins a non-application".to_string());
                    };
                    if left_op != op
                        || right_op != op
                        || left_args.len() != args.len()
                        || right_args.len() != args.len()
                    {
                        return Err("a congruence's operator or arity is wrong".to_string());
                    }
                    for (left, right) in left_args.iter().zip(right_args) {
                        if union.find(*left) != union.find(*right) {
                            return Err("a congruence's arguments are not congruent".to_string());
                        }
                    }
                }
            }
            union.union(proof.a, proof.b);
        }
        if union.find(a) == union.find(b) {
            Ok(())
        } else {
            Err("the terms are not congruent".to_string())
        }
    }

    /// The recorded proof, for a receipt.
    pub fn proof_len(&self) -> usize {
        self.proofs.len()
    }

    /// The Pareto-minimal realization of an e-class, deterministic by
    /// profile rank and then allocation id. The class is the set of members
    /// with the same root; a dominated member never wins.
    pub fn extract(&mut self, root: usize) -> Option<CoreIR> {
        self.best_member_of(root).map(|best| self.reconstruct(best))
    }

    fn best_member_of(&mut self, root: usize) -> Option<usize> {
        let root = self.find(root);
        let mut members = Vec::new();
        for id in 0..self.nodes.len() {
            if self.find(id) == root {
                members.push(id);
            }
        }
        let mut winners = Vec::new();
        for id in &members {
            let dominated = members.iter().any(|other| {
                other != id && self.profiles[*other].dominates(&self.profiles[*id]) == Some(true)
            });
            if !dominated {
                winners.push(*id);
            }
        }
        winners
            .into_iter()
            .min_by_key(|id| (self.profiles[*id], *id))
    }

    fn reconstruct(&mut self, id: usize) -> CoreIR {
        if let Some(origin) = &self.origins[id] {
            return origin.clone();
        }
        match self.nodes[id].clone() {
            ENode::Leaf(key) => leaf_core(&key),
            ENode::App { op, args } => {
                let args = args
                    .into_iter()
                    .map(|arg| {
                        let best = self.best_member_of(arg).unwrap_or(arg);
                        self.reconstruct(best)
                    })
                    .collect();
                CoreIR::app(op, args)
            }
        }
    }

    fn node_profile(&self, node: &ENode) -> ResourceProfile {
        let zero = ResourceProfile {
            passes: Cost::Zero,
            comparisons: Cost::Zero,
            allocs: Cost::Zero,
            extra_space: Cost::Zero,
        };
        let ENode::App { op, args } = node else {
            return zero;
        };
        let mut result = op_profile(op);
        for arg in args {
            let arg = self.profiles.get(*arg).copied().unwrap_or(zero);
            result = ResourceProfile {
                passes: result.passes.max(arg.passes),
                comparisons: result.comparisons.max(arg.comparisons),
                allocs: result.allocs.max(arg.allocs),
                extra_space: result.extra_space.max(arg.extra_space),
            };
        }
        result
    }
}

/// The certificate a text rewrite carries: the proof it checked, the oracle
/// grid it passed, and the realization it extracted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    pub proof_steps: usize,
    pub checked: usize,
    pub realization: String,
}

impl Certificate {
    pub fn receipt(&self) -> String {
        format!(
            "sort_then_first: proof={} oracle={} realization={}",
            self.proof_steps, self.checked, self.realization
        )
    }
}

fn guards_all() -> Guards {
    Guards {
        stable_sort: true,
        pure_key: true,
        order_unobserved: true,
        pure_source: true,
    }
}

fn first_sort_term() -> CoreIR {
    CoreIR::app(
        "first",
        vec![CoreIR::app(
            "sort_by",
            vec![
                CoreIR::place("candidates"),
                CoreIR::lit("|(_, length)| *length"),
            ],
        )],
    )
}

fn argmin_term() -> CoreIR {
    CoreIR::app(
        "argmin",
        vec![
            CoreIR::place("candidates"),
            CoreIR::lit("|(_, length)| *length"),
        ],
    )
}

/// The certificate for the real sort_then_first law: the proof checks, the
/// Pareto extraction is the argmin, and the live oracle accepts it.
pub fn sort_then_first_certificate() -> Option<Certificate> {
    let mut graph = EGraph::new();
    let left = graph.add(&first_sort_term());
    let right = graph.add(&argmin_term());
    graph.saturate(guards_all(), 8);
    graph.verify(left, right).ok()?;
    let realization = graph.extract(left)?;
    let checked = match crate::oracle::oracle(crate::oracle::argmin) {
        crate::oracle::OracleVerdict::Live { checked } => checked,
        _ => return None,
    };
    Some(Certificate {
        proof_steps: graph.proof_len(),
        checked,
        realization: realization.key(),
    })
}

/// The site proof: this collection and key, under this site's obligations.
/// The two terms join only when the obligations hold, and the extraction says
/// which form the writer emits. A site that does not join has no certificate.
pub fn sort_then_first_site(collection: &str, key: &str, guards: Guards) -> Option<Certificate> {
    let mut graph = EGraph::new();
    let first = CoreIR::app(
        "first",
        vec![CoreIR::app(
            "sort_by",
            vec![CoreIR::place(collection), CoreIR::lit(key)],
        )],
    );
    let argmin = CoreIR::app("argmin", vec![CoreIR::place(collection), CoreIR::lit(key)]);
    let left = graph.add(&first);
    let right = graph.add(&argmin);
    graph.saturate(guards, 8);
    graph.verify(left, right).ok()?;
    let realization = graph.extract(left)?;
    // The extraction chooses the form: this law's target is the argmin.
    if !matches!(&realization.node, CoreNode::App { op, .. } if op == "argmin") {
        return None;
    }
    let checked = match crate::oracle::oracle(crate::oracle::argmin) {
        crate::oracle::OracleVerdict::Live { checked } => checked,
        _ => return None,
    };
    Some(Certificate {
        proof_steps: graph.proof_len(),
        checked,
        realization: realization.key(),
    })
}

/// The Pareto-minimal realization from a set of (profile, name) pairs. A
/// dominated term is never chosen; among the non-dominated, the profile rank
/// then the name decide.
pub fn pareto_best<'a>(terms: &[(ResourceProfile, &'a str)]) -> Option<&'a str> {
    if terms.is_empty() {
        return None;
    }
    let winners: Vec<&(ResourceProfile, &str)> = terms
        .iter()
        .filter(|(profile, _)| {
            !terms
                .iter()
                .any(|(other, _)| other.dominates(profile) == Some(true))
        })
        .collect();
    winners
        .into_iter()
        .min_by_key(|(profile, name)| (*profile, *name))
        .map(|(_, name)| *name)
}

fn op_profile(op: &str) -> ResourceProfile {
    match op {
        "sort_by" => profile(RealizationForm::SortThenFirst),
        "argmin" => profile(RealizationForm::SingleScanMin),
        "first" => ResourceProfile {
            passes: Cost::Const,
            comparisons: Cost::Linear,
            allocs: Cost::Const,
            extra_space: Cost::Const,
        },
        "map" => ResourceProfile {
            passes: Cost::Const,
            comparisons: Cost::Zero,
            allocs: Cost::Const,
            extra_space: Cost::Const,
        },
        _ => ResourceProfile {
            passes: Cost::Zero,
            comparisons: Cost::Zero,
            allocs: Cost::Zero,
            extra_space: Cost::Zero,
        },
    }
}

fn leaf_core(key: &str) -> CoreIR {
    if let Some(name) = key.strip_prefix('$') {
        CoreIR::place(name)
    } else if let Some(name) = key.strip_prefix('?') {
        CoreIR::var(name)
    } else {
        CoreIR::lit(key)
    }
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut id: usize) -> usize {
        while self.parent[id] != id {
            self.parent[id] = self.parent[self.parent[id]];
            id = self.parent[id];
        }
        id
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
            self.parent[hi] = lo;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_sort() -> CoreIR {
        first_sort_term()
    }

    fn argmin() -> CoreIR {
        argmin_term()
    }

    fn guards() -> Guards {
        Guards {
            stable_sort: true,
            pure_key: true,
            order_unobserved: true,
            pure_source: true,
        }
    }

    #[test]
    fn the_argmin_axiom_proves_the_two_shapes() {
        let mut graph = EGraph::new();
        let left = graph.add(&first_sort());
        let right = graph.add(&argmin());
        let applied = graph.saturate(guards(), 8);
        assert_eq!(applied, 1);
        assert_eq!(graph.find(left), graph.find(right));
        graph.verify(left, right).expect("the proof checks");
        assert!(graph.proof_len() >= 1);
        assert_eq!(
            crate::oracle::oracle(crate::oracle::argmin),
            crate::oracle::OracleVerdict::Live {
                checked: crate::oracle::grid().len()
            }
        );
    }

    #[test]
    fn a_failed_obligation_does_not_fire() {
        let mut graph = EGraph::new();
        let left = graph.add(&first_sort());
        let right = graph.add(&argmin());
        let refused = Guards {
            stable_sort: false,
            ..guards()
        };
        assert_eq!(graph.saturate(refused, 8), 0);
        assert_ne!(graph.find(left), graph.find(right));
        assert!(graph.verify(left, right).is_err());
    }

    #[test]
    fn congruence_carries_the_equality_into_a_wrapper() {
        let mut graph = EGraph::new();
        let left = graph.add(&CoreIR::app("map", vec![first_sort(), CoreIR::lit("f")]));
        let right = graph.add(&CoreIR::app("map", vec![argmin(), CoreIR::lit("f")]));
        graph.saturate(guards(), 8);
        assert_eq!(graph.find(left), graph.find(right));
        graph
            .verify(left, right)
            .expect("the congruence proof checks");
    }

    #[test]
    fn extraction_returns_the_argmin() {
        let mut graph = EGraph::new();
        let left = graph.add(&first_sort());
        let right = graph.add(&argmin());
        graph.saturate(guards(), 8);
        let extracted = graph.extract(left).expect("an e-class member");
        assert_eq!(
            extracted.key(),
            argmin().key(),
            "the argmin is the Pareto minimum"
        );
        assert_eq!(
            extracted.key(),
            graph.extract(right).expect("same class").key()
        );
    }

    #[test]
    fn a_worse_realization_never_wins() {
        let sort = profile(RealizationForm::SortThenFirst);
        let argmin = profile(RealizationForm::SingleScanMin);
        let bubble = ResourceProfile {
            comparisons: Cost::Quad,
            ..argmin
        };
        let linear = ResourceProfile {
            comparisons: Cost::Const,
            ..argmin
        };
        let terms = [(sort, "sort_first"), (argmin, "argmin"), (bubble, "bubble")];
        assert_eq!(pareto_best(&terms), Some("argmin"));
        let better = [
            (sort, "sort_first"),
            (argmin, "argmin"),
            (linear, "linear_min"),
        ];
        assert_eq!(pareto_best(&better), Some("linear_min"));
        let worse = [
            (sort, "sort_first"),
            (argmin, "argmin"),
            (bubble, "bubble"),
            (
                ResourceProfile {
                    comparisons: Cost::Quad,
                    ..bubble
                },
                "worse",
            ),
        ];
        assert_eq!(pareto_best(&worse), Some("argmin"));
    }

    #[test]
    fn extraction_is_deterministic() {
        let build = || {
            let mut graph = EGraph::new();
            let left = graph.add(&first_sort());
            graph.add(&argmin());
            graph.saturate(guards(), 8);
            graph.extract(left).expect("extract").key()
        };
        assert_eq!(build(), build());
    }

    fn identity_map() -> CoreIR {
        CoreIR::app(
            "map",
            vec![CoreIR::place("xs"), CoreIR::var("x"), CoreIR::lit("x")],
        )
    }

    #[test]
    fn the_identity_map_axiom_removes_a_no_op() {
        let mut graph = EGraph::new();
        let source = graph.add(&CoreIR::place("xs"));
        let mapped = graph.add(&identity_map());
        let applied = graph.saturate(guards(), 8);
        assert_eq!(applied, 1);
        assert_eq!(graph.find(source), graph.find(mapped));
        graph
            .verify(source, mapped)
            .expect("the identity proof checks");
        assert_eq!(
            graph.extract(mapped).expect("extract").key(),
            CoreIR::place("xs").key(),
            "the no-pass source wins"
        );
    }

    #[test]
    fn a_real_map_is_not_removed() {
        let mut graph = EGraph::new();
        let source = graph.add(&CoreIR::place("xs"));
        let mapped = graph.add(&CoreIR::app(
            "map",
            vec![CoreIR::place("xs"), CoreIR::var("x"), CoreIR::lit("x + 1")],
        ));
        assert_eq!(graph.saturate(guards(), 8), 0);
        assert_ne!(graph.find(source), graph.find(mapped));
    }

    #[test]
    fn an_impure_source_refuses_the_identity_map() {
        let mut graph = EGraph::new();
        let source = graph.add(&CoreIR::place("xs"));
        let mapped = graph.add(&identity_map());
        let impure = Guards {
            pure_source: false,
            ..guards()
        };
        assert_eq!(graph.saturate(impure, 8), 0);
        assert_ne!(graph.find(source), graph.find(mapped));
    }

    #[test]
    fn the_certificate_carries_the_proof_and_oracle() {
        let certificate = sort_then_first_certificate().expect("a live certificate");
        assert!(certificate.proof_steps >= 1);
        assert_eq!(certificate.checked, 121);
        assert_eq!(certificate.realization, argmin_term().key());
        assert!(certificate.receipt().contains("proof="));
    }

    #[test]
    fn a_tampered_proof_fails() {
        let mut graph = EGraph::new();
        let left = graph.add(&first_sort());
        let right = graph.add(&argmin());
        graph.saturate(guards(), 8);
        graph.proofs[0].b = 0;
        assert!(
            graph.verify(left, right).is_err(),
            "a tampered union must fail"
        );
    }

    #[test]
    fn the_real_sort_fixture_is_the_same_law() {
        let source = "        candidates.sort_by_key(|(_, length)| *length);\n        if let Some((action, _)) = candidates.first() {\n            return Some(*action);\n        }";
        let (out, n) = crate::optimize::sort_then_first(source);
        assert_eq!(n, 1, "{out}");
        assert!(out.contains("min_by_key"), "{out}");
        let mut graph = EGraph::new();
        let left = graph.add(&first_sort());
        let right = graph.add(&argmin());
        graph.saturate(guards(), 8);
        assert_eq!(graph.find(left), graph.find(right));
        graph
            .verify(left, right)
            .expect("the fixture's algebraic law");
    }
}
