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

/// The n-ary fused fold: one traversal that owns every component. Its
/// arguments are the base place followed by the component folds.
const FUSED: &str = "fused";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum ENode {
    Leaf(String),
    App {
        op: String,
        args: Vec<usize>,
    },
    Let {
        name: String,
        value: usize,
        body: usize,
    },
    Fold {
        init: Option<usize>,
        source: usize,
        step: String,
        params: Vec<usize>,
        guard: Option<usize>,
    },
    Seq(Vec<usize>),
}

impl ENode {
    /// The node's congruence label: the non-child part of its identity.
    fn label(&self) -> String {
        match self {
            ENode::Leaf(key) => format!("leaf:{key}"),
            ENode::App { op, .. } => format!("app:{op}"),
            ENode::Let { name, .. } => format!("let:{name}"),
            ENode::Fold { step, .. } => format!("fold:{step}"),
            ENode::Seq(_) => "seq".to_string(),
        }
    }

    /// The child e-class ids, in shape order. Option children are absent, so
    /// the length distinguishes a fold with and without an init or a guard.
    fn children(&self) -> Vec<usize> {
        match self {
            ENode::Leaf(_) => Vec::new(),
            ENode::App { args, .. } => args.clone(),
            ENode::Let { value, body, .. } => vec![*value, *body],
            ENode::Fold {
                init,
                source,
                params,
                guard,
                ..
            } => {
                let mut out = Vec::new();
                out.extend(init);
                out.push(*source);
                out.extend(params);
                out.extend(guard);
                out
            }
            ENode::Seq(items) => items.clone(),
        }
    }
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

/// The obligations a fold fusion must discharge. The structural half (one
/// base place, one step, distinct folds) is checked by the matcher; this half
/// is minted by the site reader, which is the only layer that sees mutation
/// between the two folds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FusionGuards {
    /// No write to the collection or to a place a step reads between the
    /// folds and the last consumer read.
    pub same_source: bool,
    /// Each step is expression-only: no call, assignment, block, or capture.
    pub pure_steps: bool,
    /// The two folds are adjacent and no intervening statement mutates.
    pub no_mutation: bool,
    /// The merged loop visits elements in source order, so every accumulator
    /// sees the same sequence (counts and bit-identical `f64` sums).
    pub order_preserved: bool,
}

impl FusionGuards {
    pub fn all(self) -> bool {
        self.same_source && self.pure_steps && self.no_mutation && self.order_preserved
    }
}

/// One recorded equality. `a` and `b` are the node ids the step joined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Congruence {
        op: String,
        args: Vec<usize>,
    },
    Rewrite {
        rule: String,
        guards: Guards,
    },
    IdentityMap {
        pure_source: bool,
    },
    /// Two folds over one source are one fused traversal. The proof joins
    /// `pair(fold a, fold b)` with `fused(base, fold a, fold b)`.
    Fusion {
        guards: FusionGuards,
    },
    /// A count ignores its map: `count(map(xs, x, value))` is
    /// `count(xs)` when the map is pure.
    CountMap {
        pure_map: bool,
    },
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
            CoreNode::Atom(Atom::Place(name)) => self.intern(ENode::Leaf(format!("${name}")), None),
            CoreNode::Atom(Atom::Var(name)) => self.intern(ENode::Leaf(format!("?{name}")), None),
            CoreNode::Atom(Atom::Lit(text)) => self.intern(ENode::Leaf(text.clone()), None),
            CoreNode::Let { name, value, body } => {
                let value = self.add(value);
                let body = self.add(body);
                self.intern(
                    ENode::Let {
                        name: name.clone(),
                        value,
                        body,
                    },
                    None,
                )
            }
            CoreNode::Fold(fold) => {
                let init = fold.init.as_deref().map(|init| self.add(init));
                let source = self.add(&fold.source);
                let params = fold.params.iter().map(|param| self.add(param)).collect();
                let guard = fold.guard.as_deref().map(|guard| self.add(guard));
                self.intern(
                    ENode::Fold {
                        init,
                        source,
                        step: fold.step.clone(),
                        params,
                        guard,
                    },
                    None,
                )
            }
            CoreNode::Seq(items) => {
                let items = items.iter().map(|item| self.add(item)).collect();
                self.intern(ENode::Seq(items), None)
            }
            // A branch, loop, or law is opaque to the congruence; its key is
            // its canonical identity, and its original term is the
            // reconstruction. Promoting those is the next slice.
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

    /// Replace every child id by its class representative, so two nodes with
    /// equal non-child parts and congruent children are one node.
    fn canonical(&mut self, node: &ENode) -> ENode {
        match node.clone() {
            ENode::Leaf(key) => ENode::Leaf(key),
            ENode::App { op, args } => ENode::App {
                op,
                args: args.iter().map(|arg| self.find(*arg)).collect(),
            },
            ENode::Let { name, value, body } => ENode::Let {
                name,
                value: self.find(value),
                body: self.find(body),
            },
            ENode::Fold {
                init,
                source,
                step,
                params,
                guard,
            } => ENode::Fold {
                init: init.map(|init| self.find(init)),
                source: self.find(source),
                step,
                params: params.iter().map(|param| self.find(*param)).collect(),
                guard: guard.map(|guard| self.find(guard)),
            },
            ENode::Seq(items) => ENode::Seq(items.iter().map(|item| self.find(*item)).collect()),
        }
    }

    /// Canonicalize every child and union congruent nodes. Returns whether
    /// anything changed.
    pub fn rebuild(&mut self) -> bool {
        let mut changed = false;
        let mut seen: BTreeMap<ENode, usize> = BTreeMap::new();
        for id in 0..self.nodes.len() {
            if self.find(id) != id {
                continue;
            }
            let node = self.canonical(&self.nodes[id].clone());
            if let Some(&other) = seen.get(&node) {
                let step = Step::Congruence {
                    op: node.label(),
                    args: node.children(),
                };
                if self.union(id, other, step) {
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

    /// The base place of a fold's source, peeling `source`, `filter`, and
    /// `map` wrappers. Two folds over congruent bases fuse; two different
    /// collections do not.
    fn base_of(&self, fold: usize) -> Option<usize> {
        match &self.nodes[fold] {
            ENode::Fold { source, .. } => {
                let mut current = *source;
                loop {
                    match &self.nodes[current] {
                        ENode::App { op, args }
                            if (op == "source" || op == "filter" || op == "map")
                                && !args.is_empty() =>
                        {
                            current = args[0];
                        }
                        _ => return Some(current),
                    }
                }
            }
            ENode::App { op, args } if op == FUSED && !args.is_empty() => Some(args[0]),
            _ => None,
        }
    }

    /// The one step a component accumulates. A fused component owns several
    /// folds, all of the same step; a mixed fused component has no step.
    fn fold_step(&self, id: usize) -> Option<String> {
        match &self.nodes[id] {
            ENode::Fold { step, .. } => Some(step.clone()),
            ENode::App { op, args } if op == FUSED && args.len() >= 3 => {
                let mut steps = args[1..].iter().map(|arg| self.fold_step(*arg));
                let first = steps.next()??;
                steps
                    .all(|step| step.as_deref() == Some(first.as_str()))
                    .then_some(first)
            }
            _ => None,
        }
    }

    /// The folds a component contributes, in order. A fused component carries
    /// its own components; a single fold is itself.
    fn components(&self, id: usize) -> Option<Vec<usize>> {
        match &self.nodes[id] {
            ENode::Fold { .. } => Some(vec![id]),
            ENode::App { op, args } if op == FUSED && args.len() >= 3 => Some(args[1..].to_vec()),
            _ => None,
        }
    }

    /// The component of a class: a fused fold if one is in the class, else a
    /// single fold. An outer pair's argument is the inner pair's root, so the
    /// class must be searched, not just the representative.
    fn component(&mut self, id: usize) -> Option<usize> {
        let root = self.find(id);
        if matches!(&self.nodes[root], ENode::App { op, .. } if op == FUSED)
            || matches!(self.nodes[root], ENode::Fold { .. })
        {
            return Some(root);
        }
        let len = self.nodes.len();
        for candidate in 0..len {
            if self.find(candidate) == root
                && matches!(&self.nodes[candidate], ENode::App { op, .. } if op == FUSED)
            {
                return Some(candidate);
            }
        }
        None
    }

    /// Fire `pair(fold a, fold b) = fused(base, fold a, fold b)` when both
    /// folds share one base and one step. The pair costs two traversals; the
    /// fused term costs one.
    pub fn apply_banana_split(&mut self, guards: FusionGuards) -> usize {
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
            if op != "pair" || args.len() != 2 || args[0] == args[1] {
                continue;
            }
            let (Some(left), Some(right)) = (self.component(args[0]), self.component(args[1]))
            else {
                continue;
            };
            if left == right {
                continue;
            }
            let (Some(base_a), Some(base_b)) = (self.base_of(left), self.base_of(right)) else {
                continue;
            };
            if self.find(base_a) != self.find(base_b) {
                continue;
            }
            let (Some(a), Some(b)) = (self.fold_step(left), self.fold_step(right)) else {
                continue;
            };
            if a != b {
                continue;
            }
            let (Some(mut components), Some(tail)) =
                (self.components(left), self.components(right))
            else {
                continue;
            };
            components.extend(tail);
            let mut fused_args = vec![base_a];
            fused_args.extend(components);
            let fused = self.intern(
                ENode::App {
                    op: FUSED.to_string(),
                    args: fused_args,
                },
                None,
            );
            if self.union(id, fused, Step::Fusion { guards }) {
                applications += 1;
            }
        }
        applications
    }

    /// Fire `count(map(xs, x, v)) = count(xs)`: a count never reads the mapped
    /// value, so a pure map is a wasted traversal.
    pub fn apply_count_map(&mut self, pure_map: bool) -> usize {
        if !pure_map {
            return 0;
        }
        let ids: Vec<usize> = (0..self.nodes.len())
            .filter(|id| self.find(*id) == *id)
            .collect();
        let mut applied = 0;
        for id in ids {
            let ENode::Fold {
                init,
                source,
                step,
                params,
                guard,
            } = self.nodes[id].clone()
            else {
                continue;
            };
            if step != "count" {
                continue;
            }
            let ENode::App {
                op: source_op,
                args: source_args,
            } = self.nodes[source].clone()
            else {
                continue;
            };
            if source_op != "source" || source_args.len() != 2 {
                continue;
            }
            let (base, transform) = (source_args[0], source_args[1]);
            let ENode::App {
                op: map_op,
                args: map,
            } = self.nodes[transform].clone()
            else {
                continue;
            };
            if map_op != "map" || map.len() != 3 || self.find(map[0]) != self.find(base) {
                continue;
            }
            let bare_source = self.intern(
                ENode::App {
                    op: "source".to_string(),
                    args: vec![base, base],
                },
                None,
            );
            let reduced = self.intern(
                ENode::Fold {
                    init,
                    source: bare_source,
                    step: "count".to_string(),
                    params,
                    guard,
                },
                None,
            );
            if self.union(id, reduced, Step::CountMap { pure_map: true }) {
                applied += 1;
            }
        }
        applied
    }

    /// Rebuild and fuse until a fixpoint (or the fuel cap).
    pub fn saturate_fusion(&mut self, guards: FusionGuards, max_iters: usize) -> usize {
        let mut rewrites = 0;
        for _ in 0..max_iters {
            let mut changed = self.rebuild();
            let fused = self.apply_banana_split(guards);
            rewrites += fused;
            changed |= fused > 0;
            if !changed {
                break;
            }
        }
        rewrites
    }

    /// Rebuild and rewrite until a fixpoint (or the fuel cap).
    pub fn saturate(&mut self, guards: Guards, max_iters: usize) -> usize {
        let mut rewrites = 0;
        for _ in 0..max_iters {
            let mut changed = self.rebuild();
            let applied = self.apply_argmin(guards);
            let identities = self.apply_identity_map(guards.pure_source);
            let mapped_counts = self.apply_count_map(guards.pure_source);
            rewrites += applied + identities + mapped_counts;
            changed |= applied + identities + mapped_counts > 0;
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
                Step::Fusion { guards } => {
                    if !guards.all() {
                        return Err("a fusion fired without its obligations".to_string());
                    }
                    let (left, right) = (&self.nodes[proof.a], &self.nodes[proof.b]);
                    let (
                        ENode::App {
                            op: pair_op,
                            args: pair_args,
                        },
                        ENode::App {
                            op: fused_op,
                            args: fused_args,
                        },
                    ) = (left, right)
                    else {
                        return Err("a fusion joins a non-application".to_string());
                    };
                    if pair_op != "pair"
                        || pair_args.len() != 2
                        || fused_op != FUSED
                        || fused_args.len() < 3
                    {
                        return Err("a fusion's shapes are wrong".to_string());
                    }
                    let (Some(a), Some(b)) = (
                        proved_component(&self.nodes, &mut union, pair_args[0]),
                        proved_component(&self.nodes, &mut union, pair_args[1]),
                    ) else {
                        return Err("a fusion's pair has no component".to_string());
                    };
                    if self.fold_step(a) != self.fold_step(b) {
                        return Err("a fusion's steps differ".to_string());
                    }
                    let (Some(mut expected), Some(tail)) = (self.components(a), self.components(b))
                    else {
                        return Err("a fusion's component is shapeless".to_string());
                    };
                    expected.extend(tail);
                    if expected.len() != fused_args.len() - 1 {
                        return Err("a fusion's component count differs".to_string());
                    }
                    let (Some(base), Some(other)) = (self.base_of(a), self.base_of(b)) else {
                        return Err("a fusion's fold has no base".to_string());
                    };
                    if union.find(base) != union.find(fused_args[0])
                        || union.find(other) != union.find(fused_args[0])
                    {
                        return Err("a fusion's source differs from its base".to_string());
                    }
                    for (want, got) in expected.iter().zip(&fused_args[1..]) {
                        if union.find(*want) != union.find(*got) {
                            return Err("a fusion's components differ from its pair".to_string());
                        }
                    }
                }
                Step::CountMap { pure_map } => {
                    if !pure_map {
                        return Err("a count-map fired without a pure map".to_string());
                    }
                    let (
                        ENode::Fold {
                            source: left_source,
                            step: left_step,
                            ..
                        },
                        ENode::Fold {
                            source: right_source,
                            step: right_step,
                            ..
                        },
                    ) = (&self.nodes[proof.a], &self.nodes[proof.b])
                    else {
                        return Err("a count-map joins a non-fold".to_string());
                    };
                    if left_step != "count" || right_step != "count" {
                        return Err("a count-map is not a count".to_string());
                    }
                    let ENode::App {
                        op: source_op,
                        args: source_args,
                    } = &self.nodes[*left_source]
                    else {
                        return Err("a count-map's source is not a source".to_string());
                    };
                    if source_op != "source" || source_args.len() != 2 {
                        return Err("a count-map's source is not a source".to_string());
                    }
                    let ENode::App {
                        op: map_op,
                        args: map,
                    } = &self.nodes[source_args[1]]
                    else {
                        return Err("a count-map's transform is not a map".to_string());
                    };
                    if map_op != "map" || map.len() != 3 {
                        return Err("a count-map's transform is not a map".to_string());
                    }
                    if union.find(map[0]) != union.find(source_args[0]) {
                        return Err("a count-map's map is over another collection".to_string());
                    }
                    let ENode::App {
                        op: bare_op,
                        args: bare_args,
                    } = &self.nodes[*right_source]
                    else {
                        return Err("a count-map's target is not a source".to_string());
                    };
                    if bare_op != "source"
                        || bare_args.len() != 2
                        || union.find(bare_args[0]) != union.find(source_args[0])
                        || union.find(bare_args[1]) != union.find(source_args[0])
                    {
                        return Err("a count-map's target is not the bare source".to_string());
                    }
                }
                Step::Congruence { op, args } => {
                    let left = &self.nodes[proof.a];
                    let right = &self.nodes[proof.b];
                    if left.label().as_str() != op.as_str() || right.label().as_str() != op.as_str()
                    {
                        return Err("a congruence's operator is wrong".to_string());
                    }
                    let left_children = left.children();
                    let right_children = right.children();
                    if left_children.len() != args.len() || right_children.len() != args.len() {
                        return Err("a congruence's arity is wrong".to_string());
                    }
                    for (index, arg) in args.iter().enumerate() {
                        if left_children[index] != *arg || right_children[index] != *arg {
                            return Err("a congruence's child differs from its step".to_string());
                        }
                        if union.find(left_children[index]) != union.find(right_children[index]) {
                            return Err("a congruence's children are not congruent".to_string());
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

    /// The profile of the realization `extract` would choose. The certificate
    /// reports this, not the class's best-case member.
    pub fn extracted_profile(&mut self, root: usize) -> Option<ResourceProfile> {
        self.best_member_of(root).map(|best| self.profiles[best])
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
                    .map(|arg| self.reconstruct_child(arg))
                    .collect();
                CoreIR::app(op, args)
            }
            ENode::Let { name, value, body } => {
                let value = Box::new(self.reconstruct_child(value));
                let body = Box::new(self.reconstruct_child(body));
                CoreIR {
                    node: CoreNode::Let { name, value, body },
                    span: None,
                }
            }
            ENode::Fold {
                init,
                source,
                step,
                params,
                guard,
            } => {
                let init = init.map(|init| Box::new(self.reconstruct_child(init)));
                let source = Box::new(self.reconstruct_child(source));
                let params = params
                    .into_iter()
                    .map(|param| self.reconstruct_child(param))
                    .collect();
                let guard = guard.map(|guard| Box::new(self.reconstruct_child(guard)));
                CoreIR {
                    node: CoreNode::Fold(crate::core_ir::Fold {
                        init,
                        source,
                        step,
                        params,
                        guard,
                    }),
                    span: None,
                }
            }
            ENode::Seq(items) => {
                let mut terms = Vec::with_capacity(items.len());
                for item in items {
                    terms.push(self.reconstruct_child(item));
                }
                CoreIR::seq(terms)
            }
        }
    }

    fn reconstruct_child(&mut self, id: usize) -> CoreIR {
        let best = self.best_member_of(id).unwrap_or(id);
        self.reconstruct(best)
    }

    fn node_profile(&self, node: &ENode) -> ResourceProfile {
        let zero = ResourceProfile {
            passes: 0,
            comparisons: Cost::Zero,
            allocs: Cost::Zero,
            extra_space: Cost::Zero,
        };
        let own = match node {
            ENode::App { op, .. } => op_profile(op),
            ENode::Fold { step, .. } => op_profile(step),
            ENode::Leaf(_) | ENode::Let { .. } | ENode::Seq(_) => zero,
        };
        let mut result = own;
        let mut summed = 0u32;
        for child in node.children() {
            let child = self.profiles.get(child).copied().unwrap_or(zero);
            summed += child.passes;
            result.comparisons = result.comparisons.max(child.comparisons);
            result.allocs = result.allocs.max(child.allocs);
            result.extra_space = result.extra_space.max(child.extra_space);
            result.passes = result.passes.max(child.passes);
        }
        result.passes = match node {
            // A sequence of effects traverses once per effect; a binding's
            // value and its body both run; a pair evaluates both sides. An
            // application or a fold is one traversal of its source, so its
            // own count bounds its children.
            ENode::Seq(_) | ENode::Let { .. } => summed,
            ENode::App { op, .. } if op == "pair" => summed,
            _ => result.passes,
        };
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
    sort_then_first_terms("candidates", "|(_, length)| *length").0
}

fn argmin_term() -> CoreIR {
    sort_then_first_terms("candidates", "|(_, length)| *length").1
}

/// The site's two terms: the `first(sort_by(coll, key))` source and the
/// `argmin(coll, key)` realization. One constructor, so the proof and the
/// adapter writer cannot drift.
pub fn sort_then_first_terms(collection: &str, key: &str) -> (CoreIR, CoreIR) {
    let first = CoreIR::app(
        "first",
        vec![CoreIR::app(
            "sort_by",
            vec![CoreIR::place(collection), CoreIR::lit(key)],
        )],
    );
    let argmin = CoreIR::app("argmin", vec![CoreIR::place(collection), CoreIR::lit(key)]);
    (first, argmin)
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
    let (first, argmin) = sort_then_first_terms(collection, key);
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
            passes: 1,
            comparisons: Cost::Linear,
            allocs: Cost::Const,
            extra_space: Cost::Const,
        },
        "map" | "sum" | "product" | "count" | "filter" | "reduce" | "any" | "all" | "fused" => {
            ResourceProfile {
                passes: 1,
                comparisons: Cost::Linear,
                allocs: Cost::Const,
                extra_space: Cost::Const,
            }
        }
        _ => ResourceProfile {
            passes: 0,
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

/// The component of a class in a replayed proof: a fused node if one is in
/// the class, else a single fold.
fn proved_component(nodes: &[ENode], union: &mut UnionFind, id: usize) -> Option<usize> {
    let root = union.find(id);
    if matches!(&nodes[root], ENode::App { op, .. } if op == FUSED)
        || matches!(nodes[root], ENode::Fold { .. })
    {
        return Some(root);
    }
    (0..nodes.len())
        .filter(|candidate| union.find(*candidate) == root)
        .find(|candidate| matches!(&nodes[*candidate], ENode::App { op, .. } if op == FUSED))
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

    fn fold(step: &str, source: CoreIR) -> CoreIR {
        CoreIR {
            node: CoreNode::Fold(crate::core_ir::Fold {
                init: Some(Box::new(CoreIR::lit("0"))),
                source: Box::new(source),
                step: step.to_string(),
                params: vec![CoreIR::var("x")],
                guard: None,
            }),
            span: None,
        }
    }

    #[test]
    fn congruence_carries_through_a_fold_source() {
        let left = fold("sum", first_sort());
        let right = fold("sum", argmin());
        let mut graph = EGraph::new();
        let l = graph.add(&left);
        let r = graph.add(&right);
        graph.saturate(guards(), 8);
        assert_eq!(
            graph.find(l),
            graph.find(r),
            "the fold's source is an e-class, so the folds are congruent"
        );
        graph
            .verify(l, r)
            .expect("the fold congruence proof checks");
    }

    #[test]
    fn a_fold_step_is_part_of_its_identity() {
        let mut graph = EGraph::new();
        let sum = graph.add(&fold("sum", CoreIR::place("xs")));
        let count = graph.add(&fold("count", CoreIR::place("xs")));
        graph.saturate(guards(), 8);
        assert_ne!(graph.find(sum), graph.find(count));
    }

    #[test]
    fn a_fold_round_trips_its_structure() {
        let term = fold("sum", CoreIR::place("xs"));
        let mut graph = EGraph::new();
        let id = graph.add(&term);
        assert_eq!(graph.extract(id).expect("extract").key(), term.key());
        assert_eq!(graph.len(), 4, "init, source, param, fold");
    }

    #[test]
    fn a_sequence_is_structural() {
        let left = CoreIR::seq(vec![first_sort(), CoreIR::lit("done")]);
        let right = CoreIR::seq(vec![argmin(), CoreIR::lit("done")]);
        let mut graph = EGraph::new();
        let l = graph.add(&left);
        let r = graph.add(&right);
        graph.saturate(guards(), 8);
        assert_eq!(graph.find(l), graph.find(r));
        graph.verify(l, r).expect("the sequence congruence checks");
        assert_eq!(
            graph.extract(l).expect("extract").key(),
            right.key(),
            "the extracted sequence is the cheaper realization"
        );
    }

    #[test]
    fn a_let_is_structural() {
        let term = |value| CoreIR {
            node: CoreNode::Let {
                name: "a".to_string(),
                value: Box::new(value),
                body: Box::new(CoreIR::lit("a")),
            },
            span: None,
        };
        let mut graph = EGraph::new();
        let l = graph.add(&term(first_sort()));
        let r = graph.add(&term(argmin()));
        graph.saturate(guards(), 8);
        assert_eq!(graph.find(l), graph.find(r));
        graph.verify(l, r).expect("the let congruence checks");
    }

    #[test]
    fn a_sequence_of_two_folds_costs_two_passes() {
        let mut graph = EGraph::new();
        let sequence = CoreIR::seq(vec![
            fold("count", CoreIR::place("xs")),
            fold("sum", CoreIR::place("xs")),
        ]);
        let id = graph.add(&sequence);
        assert_eq!(
            graph.extracted_profile(id).expect("profile").passes,
            2,
            "two effects traverse twice"
        );
        let one = graph.add(&fold("count", CoreIR::place("xs")));
        assert_eq!(graph.extracted_profile(one).expect("profile").passes, 1);
    }

    fn filtered_count(collection: &str, predicate: &str) -> CoreIR {
        fold(
            "count",
            CoreIR::app(
                "source",
                vec![
                    CoreIR::place(collection),
                    CoreIR::app(
                        "filter",
                        vec![
                            CoreIR::place(collection),
                            CoreIR::app(
                                "filter_expr",
                                vec![CoreIR::lit(predicate), CoreIR::var("row")],
                            ),
                        ],
                    ),
                ],
            ),
        )
    }

    fn fusion() -> FusionGuards {
        FusionGuards {
            same_source: true,
            pure_steps: true,
            no_mutation: true,
            order_preserved: true,
        }
    }

    fn fused(collection: &str, a: &CoreIR, b: &CoreIR) -> CoreIR {
        CoreIR::app(
            "fused",
            vec![CoreIR::place(collection), a.clone(), b.clone()],
        )
    }

    #[test]
    fn a_pair_of_counts_over_one_source_fuses() {
        let a = filtered_count("rows", "row.status == \"accepted\"");
        let b = filtered_count("rows", "row.status == \"rejected\"");
        let mut graph = EGraph::new();
        let left = graph.add(&CoreIR::app("pair", vec![a.clone(), b.clone()]));
        let right = graph.add(&fused("rows", &a, &b));
        assert_eq!(graph.saturate_fusion(fusion(), 8), 1);
        assert_eq!(graph.find(left), graph.find(right));
        graph.verify(left, right).expect("the fusion proof checks");
        let extracted = graph.extract(left).expect("extract");
        assert!(
            matches!(&extracted.node, CoreNode::App { op, .. } if op == "fused"),
            "{extracted:?}"
        );
    }

    #[test]
    fn a_pair_over_different_collections_does_not_fuse() {
        let a = filtered_count("rows", "row.status == \"accepted\"");
        let b = filtered_count("other", "row.status == \"rejected\"");
        let mut graph = EGraph::new();
        let left = graph.add(&CoreIR::app("pair", vec![a.clone(), b.clone()]));
        let right = graph.add(&fused("rows", &a, &b));
        assert_eq!(graph.saturate_fusion(fusion(), 8), 0);
        assert_ne!(graph.find(left), graph.find(right));
    }

    #[test]
    fn a_pair_with_different_steps_does_not_fuse() {
        let a = filtered_count("rows", "row.status == \"accepted\"");
        let b = fold(
            "sum",
            CoreIR::app(
                "source",
                vec![
                    CoreIR::place("rows"),
                    CoreIR::app(
                        "map",
                        vec![
                            CoreIR::place("rows"),
                            CoreIR::var("row"),
                            CoreIR::lit("*row"),
                        ],
                    ),
                ],
            ),
        );
        let mut graph = EGraph::new();
        let left = graph.add(&CoreIR::app("pair", vec![a.clone(), b.clone()]));
        let right = graph.add(&fused("rows", &a, &b));
        assert_eq!(graph.saturate_fusion(fusion(), 8), 0);
        assert_ne!(graph.find(left), graph.find(right));
    }

    #[test]
    fn a_disabled_fusion_guard_refuses() {
        let a = filtered_count("rows", "row.status == \"accepted\"");
        let b = filtered_count("rows", "row.status == \"rejected\"");
        let mut graph = EGraph::new();
        let left = graph.add(&CoreIR::app("pair", vec![a.clone(), b.clone()]));
        let right = graph.add(&fused("rows", &a, &b));
        let refused = FusionGuards {
            no_mutation: false,
            ..fusion()
        };
        assert_eq!(graph.saturate_fusion(refused, 8), 0);
        assert_ne!(graph.find(left), graph.find(right));
    }

    #[test]
    fn a_fused_pair_accepts_the_next_fold() {
        let a = filtered_count("rows", "row.a");
        let b = filtered_count("rows", "row.b");
        let c = filtered_count("rows", "row.c");
        let inner = CoreIR::app("pair", vec![a.clone(), b.clone()]);
        let outer = CoreIR::app("pair", vec![inner, c.clone()]);
        let all = CoreIR::app(
            "fused",
            vec![CoreIR::place("rows"), a.clone(), b.clone(), c.clone()],
        );
        let mut graph = EGraph::new();
        let left = graph.add(&outer);
        let right = graph.add(&all);
        assert_eq!(graph.saturate_fusion(fusion(), 8), 2);
        assert_eq!(graph.find(left), graph.find(right));
        graph
            .verify(left, right)
            .expect("the chained fusion proof checks");
        let extracted = graph.extract(left).expect("extract");
        assert!(
            matches!(&extracted.node, CoreNode::App { op, args } if op == "fused" && args.len() == 4),
            "{extracted:?}"
        );
        assert_eq!(graph.extracted_profile(left).expect("profile").passes, 1);
    }

    #[test]
    fn a_fused_pair_over_a_different_base_is_not_chained() {
        let a = filtered_count("rows", "row.a");
        let b = filtered_count("rows", "row.b");
        let c = filtered_count("other", "row.c");
        let inner = CoreIR::app("pair", vec![a.clone(), b.clone()]);
        let outer = CoreIR::app("pair", vec![inner, c.clone()]);
        let mut graph = EGraph::new();
        let left = graph.add(&outer);
        let right = graph.add(&CoreIR::app("fused", vec![CoreIR::place("rows"), a, b, c]));
        assert_eq!(graph.saturate_fusion(fusion(), 8), 1);
        assert_ne!(graph.find(left), graph.find(right));
    }

    fn counted(source: CoreIR) -> CoreIR {
        CoreIR {
            node: CoreNode::Fold(crate::core_ir::Fold {
                init: Some(Box::new(CoreIR::lit("0"))),
                source: Box::new(source),
                step: "count".to_string(),
                params: Vec::new(),
                guard: None,
            }),
            span: None,
        }
    }

    #[test]
    fn a_count_ignores_its_map() {
        let mapped = counted(CoreIR::app(
            "source",
            vec![
                CoreIR::place("xs"),
                CoreIR::app(
                    "map",
                    vec![
                        CoreIR::place("xs"),
                        CoreIR::var("_0"),
                        CoreIR::lit("_0 + 1"),
                    ],
                ),
            ],
        ));
        let bare = counted(CoreIR::app(
            "source",
            vec![CoreIR::place("xs"), CoreIR::place("xs")],
        ));
        let mut graph = EGraph::new();
        let left = graph.add(&mapped);
        let right = graph.add(&bare);
        assert_eq!(graph.saturate(guards(), 8), 1);
        assert_eq!(graph.find(left), graph.find(right));
        graph
            .verify(left, right)
            .expect("the count-map proof checks");

        // An impure map refuses: the map may have a side effect.
        let mut impure = EGraph::new();
        let left = impure.add(&mapped);
        let right = impure.add(&bare);
        let refused = Guards {
            pure_source: false,
            ..guards()
        };
        assert_eq!(impure.saturate(refused, 8), 0);
        assert_ne!(impure.find(left), impure.find(right));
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
        let (out, n) = crate::optimize::sort_then_first(source, crate::optimize::rust_spell);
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
