//! Proof DAG and renderable certificates.
//!
//! A proof node is either an observed fact or a rule application. Rule nodes
//! reference their premise nodes; nodes are appended in topological order, so
//! verification is a single pass. The renderer is a tree view of the DAG.

use crate::canonical::{GroundAtom, fnv1a64};
use crate::complex::Tier;
use crate::syntax::{Interval, Span};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::sync::Arc;

pub type NodeId = usize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Support {
    Fact(Span),
    Rule {
        rule: usize,
        premises: Vec<NodeId>,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofNode {
    pub atom: Arc<GroundAtom>,
    pub support: Support,
    pub interval: Interval,
    pub tier: Tier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RootEntry {
    One(Interval, NodeId),
    Many(Vec<(Interval, NodeId)>),
}

impl RootEntry {
    pub fn find(&self, interval: &Interval) -> Option<NodeId> {
        match self {
            Self::One(candidate, id) if candidate == interval => Some(*id),
            Self::One(_, _) => None,
            Self::Many(roots) => roots
                .iter()
                .find(|(candidate, _)| candidate == interval)
                .map(|(_, id)| *id),
        }
    }

    pub fn push(&mut self, interval: Interval, id: NodeId) {
        match self {
            Self::One(existing, existing_id) => {
                if *existing == interval {
                    *existing_id = id;
                    return;
                }
                let first = (existing.clone(), *existing_id);
                *self = Self::Many(vec![first, (interval, id)]);
            }
            Self::Many(roots) => {
                if let Some((_, existing)) = roots
                    .iter_mut()
                    .find(|(candidate, _)| candidate == &interval)
                {
                    *existing = id;
                } else {
                    roots.push((interval, id));
                }
            }
        }
    }

    /// Add an upgraded support. The previous root for the same interval stays
    /// present as an alternate; [`Self::find`] returns the newest one.
    pub(crate) fn push_alt(&mut self, interval: Interval, id: NodeId) {
        match self {
            Self::One(existing, existing_id) => {
                let first = (existing.clone(), *existing_id);
                *self = Self::Many(vec![first, (interval, id)]);
            }
            Self::Many(roots) => roots.push((interval, id)),
        }
    }

    pub(crate) fn needs_canonical_order(&self) -> bool {
        let Self::Many(roots) = self else {
            return false;
        };
        for (index, (interval, _)) in roots.iter().enumerate() {
            if roots[..index].iter().any(|(other, _)| other == interval) {
                return true;
            }
        }
        false
    }

    /// Sort alternate roots into the canonical display order for each
    /// interval: highest tier, then lowest structural hash, then node id.
    pub(crate) fn canonicalize(&mut self, key: impl Fn(NodeId) -> (Tier, u64)) {
        if let Self::Many(roots) = self {
            roots.sort_by(|(left_interval, left_id), (right_interval, right_id)| {
                left_interval
                    .cmp(right_interval)
                    .then_with(|| key(*right_id).0.cmp(&key(*left_id).0))
                    .then_with(|| key(*left_id).1.cmp(&key(*right_id).1))
                    .then_with(|| left_id.cmp(right_id))
            });
        }
    }

    pub fn pairs(&self) -> Vec<(&Interval, NodeId)> {
        match self {
            Self::One(interval, id) => vec![(interval, *id)],
            Self::Many(roots) => roots.iter().map(|(interval, id)| (interval, *id)).collect(),
        }
    }

    pub fn len(&self) -> usize {
        match self {
            Self::One(_, _) => 1,
            Self::Many(roots) => roots.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        false
    }
}

#[derive(Debug, Clone)]
pub struct MinimalProof {
    pub graph: ProofGraph,
    pub root: NodeId,
    pub root_signature: u64,
    pub supports_before: usize,
    pub supports_after: usize,
}

#[derive(Debug, Clone, Default)]
pub struct ProofGraph {
    pub nodes: Vec<ProofNode>,
    /// Root index by canonical atom. One root is the common case, so the
    /// entry avoids a Vec allocation until a second interval appears.
    pub roots: BTreeMap<Arc<GroundAtom>, RootEntry>,
    /// Virtual ids of this graph start here. A branch overlay sets it to the
    /// base graph's node count; `nodes` still holds only the local nodes.
    pub(crate) base: usize,
}

impl ProofGraph {
    pub fn new() -> Self {
        Self::default()
    }

    /// A graph whose node ids continue a base graph's id space.
    pub fn with_base(base: usize) -> Self {
        Self {
            base,
            ..Self::default()
        }
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn get(&self, id: NodeId) -> Option<&ProofNode> {
        self.nodes.get(id.checked_sub(self.base)?)
    }

    pub fn root(&self, atom: &GroundAtom, interval: &Interval) -> Option<NodeId> {
        self.roots.get(atom)?.find(interval)
    }

    /// Add an observed fact. If the `(atom, interval)` pair already has a root,
    /// return it.
    pub fn add_fact(
        &mut self,
        atom: impl Into<Arc<GroundAtom>>,
        span: Span,
        interval: Interval,
        tier: Tier,
    ) -> NodeId {
        let atom = atom.into();
        if let Some(entry) = self.roots.get(atom.as_ref())
            && let Some(id) = entry.find(&interval)
        {
            let node = &mut self.nodes[id - self.base];
            if tier > node.tier {
                node.tier = tier;
            }
            return id;
        }
        let id = self.base + self.nodes.len();
        self.nodes.push(ProofNode {
            atom: Arc::clone(&atom),
            support: Support::Fact(span),
            interval: interval.clone(),
            tier,
        });
        match self.roots.entry(atom) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(RootEntry::One(interval, id));
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                entry.get_mut().push(interval, id);
            }
        }
        id
    }

    /// Add a rule application. Every distinct derivation is retained as an
    /// alternate support; an exact duplicate returns the existing node.
    /// Premises must already exist and have smaller ids.
    pub fn add_rule(
        &mut self,
        atom: impl Into<Arc<GroundAtom>>,
        rule: usize,
        premises: Vec<NodeId>,
        span: Span,
        interval: Interval,
        tier: Tier,
    ) -> NodeId {
        let atom = atom.into();
        let mut sorted_premises = premises.clone();
        sorted_premises.sort_unstable();
        if let Some(entry) = self.roots.get(atom.as_ref()) {
            for (candidate_interval, id) in entry.pairs() {
                if candidate_interval != &interval {
                    continue;
                }
                let node = &self.nodes[id - self.base];
                if node.tier == tier
                    && let Support::Rule {
                        rule: existing_rule,
                        premises: existing_premises,
                        span: existing_span,
                    } = &node.support
                {
                    let mut existing = existing_premises.clone();
                    existing.sort_unstable();
                    if *existing_rule == rule
                        && *existing_span == span
                        && existing == sorted_premises
                    {
                        return id;
                    }
                }
            }
        }
        let id = self.base + self.nodes.len();
        self.nodes.push(ProofNode {
            atom: Arc::clone(&atom),
            support: Support::Rule {
                rule,
                premises,
                span,
            },
            interval: interval.clone(),
            tier,
        });
        match self.roots.entry(atom) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(RootEntry::One(interval, id));
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                entry.get_mut().push_alt(interval, id);
            }
        }
        id
    }

    /// Render one proof as an indented tree.
    pub fn render(&self, id: NodeId) -> String {
        self.render_with_base(None, id)
    }

    /// Render a base-offset graph, resolving ids below `base` in `base`.
    pub(crate) fn render_with_base(&self, base: Option<&ProofGraph>, id: NodeId) -> String {
        let mut out = String::new();
        let mut path = Vec::new();
        self.render_into(base, id, 0, &mut path, &mut out);
        out
    }

    fn render_into(
        &self,
        base: Option<&ProofGraph>,
        id: NodeId,
        depth: usize,
        path: &mut Vec<NodeId>,
        out: &mut String,
    ) {
        let node = if id < self.base {
            base.and_then(|base| base.get(id))
        } else {
            self.get(id)
        };
        let Some(node) = node else {
            let _ = writeln!(out, "  [missing proof node {id}]");
            return;
        };
        let indent = "  ".repeat(depth);
        let span = match &node.support {
            Support::Fact(span) => span,
            Support::Rule { span, .. } => span,
        };
        let interval_note = if node.interval.is_open_from(span) {
            String::new()
        } else {
            format!(" valid {}", node.interval)
        };
        match &node.support {
            Support::Fact(span) => {
                let _ = writeln!(
                    out,
                    "{indent}{}  [{} {span}{interval_note}]",
                    node.atom.key(),
                    node.tier.label()
                );
            }
            Support::Rule {
                rule,
                premises,
                span,
            } => {
                let _ = writeln!(
                    out,
                    "{indent}{}  [{} by rule #{rule} {span}{interval_note}]",
                    node.atom.key(),
                    node.tier.label()
                );
                if path.contains(&id) {
                    let _ = writeln!(out, "{indent}  ...");
                    return;
                }
                path.push(id);
                for &premise in premises {
                    self.render_into(base, premise, depth + 1, path, out);
                }
                path.pop();
            }
        }
    }

    /// Structural verification: every premise exists, every edge points
    /// backwards (acyclic), and every root names its own atom.
    pub fn verify(&self) -> Result<(), String> {
        self.verify_against(None)
    }

    /// Verify a base-offset graph, resolving premises below `base` in the
    /// graph they came from.
    pub(crate) fn verify_against(&self, base: Option<&ProofGraph>) -> Result<(), String> {
        for (index, node) in self.nodes.iter().enumerate() {
            let id = self.base + index;
            if let Support::Rule { premises, .. } = &node.support {
                for &premise in premises {
                    match premise.checked_sub(self.base) {
                        Some(local) if local < self.nodes.len() => {
                            if premise >= id {
                                return Err(format!(
                                    "node {id} has a non-topological premise {premise}"
                                ));
                            }
                            let premise_node = &self.nodes[local];
                            if !premise_node.interval.contains_interval(&node.interval) {
                                return Err(format!(
                                    "node {id} interval {} escapes premise {premise} interval {} (node {:?}, premise `{}`)",
                                    node.interval,
                                    premise_node.interval,
                                    node.support,
                                    premise_node.atom.key()
                                ));
                            }
                        }
                        Some(_) => {
                            return Err(format!("node {id} references missing premise {premise}"));
                        }
                        None => {
                            let base = base.ok_or_else(|| {
                                format!("node {id} references missing premise {premise}")
                            })?;
                            let premise_node = base.get(premise).ok_or_else(|| {
                                format!("node {id} references missing base premise {premise}")
                            })?;
                            if !premise_node.interval.contains_interval(&node.interval) {
                                return Err(format!(
                                    "node {id} interval {} escapes premise {premise} interval {} (node {:?}, premise `{}`)",
                                    node.interval,
                                    premise_node.interval,
                                    node.support,
                                    premise_node.atom.key()
                                ));
                            }
                        }
                    }
                }
            }
        }
        for (atom, entry) in &self.roots {
            for (interval, id) in entry.pairs() {
                let Some(node) = id
                    .checked_sub(self.base)
                    .and_then(|local| self.nodes.get(local))
                else {
                    return Err(format!(
                        "root `{}` references missing node {id}",
                        atom.key()
                    ));
                };
                if &node.atom != atom {
                    return Err(format!(
                        "root `{}` points at `{}`",
                        atom.key(),
                        node.atom.key()
                    ));
                }
                if &node.interval != interval {
                    return Err(format!(
                        "root `{}` interval {} points at {}",
                        atom.key(),
                        interval,
                        node.interval
                    ));
                }
            }
        }
        Ok(())
    }

    /// Sort every alternate-root set into canonical display order. The proof
    /// hash is unchanged; only which valid root `root()` returns changes.
    pub(crate) fn canonicalize_roots(&mut self) {
        self.canonicalize_roots_against(&[]);
    }

    /// Canonicalize a base-offset graph, reusing the base node hashes.
    pub(crate) fn canonicalize_roots_against(&mut self, base_hashes: &[u64]) {
        if !self.roots.values().any(RootEntry::needs_canonical_order) {
            return;
        }
        let hashes = self.local_hashes(base_hashes);
        let base = self.base;
        let nodes = &self.nodes;
        for entry in self.roots.values_mut() {
            entry.canonicalize(|id| (nodes[id - base].tier, hashes[id - base]));
        }
    }

    /// Structural hash of a proof node, for comparing roots across rebuilds.
    pub fn root_signature(&self, id: NodeId) -> Option<u64> {
        self.node_hashes().get(id).copied()
    }

    /// Minimize the proof graph for `root` by deleting one support at a time,
    /// re-verifying, and keeping a deletion only when `verify()` succeeds and
    /// `root_signature` is unchanged.
    pub fn minimal(&self, root: NodeId) -> Result<MinimalProof, String> {
        self.verify()?;
        let orig_sig = self
            .root_signature(root)
            .ok_or_else(|| format!("missing proof node {root}"))?;
        let supports_before = self.nodes.len();
        let root_node = &self.nodes[root];
        let mut current = ProofGraph {
            nodes: self.nodes.clone(),
            roots: BTreeMap::from([(
                Arc::clone(&root_node.atom),
                RootEntry::One(root_node.interval.clone(), root),
            )]),
            base: 0,
        };
        let mut current_root = root;
        loop {
            let mut changed = false;
            let mut index = 0usize;
            while index < current.nodes.len() {
                if index != current_root
                    && let Some((candidate, next_root)) = current.without_node(index, current_root)
                    && candidate.verify().is_ok()
                    && candidate.root_signature(next_root) == Some(orig_sig)
                {
                    current = candidate;
                    current_root = next_root;
                    changed = true;
                    continue;
                }
                index += 1;
            }
            if !changed {
                break;
            }
        }
        current.verify()?;
        if current.root_signature(current_root) != Some(orig_sig) {
            return Err("minimal proof changed root signature".to_string());
        }
        Ok(MinimalProof {
            supports_after: current.nodes.len(),
            supports_before,
            root: current_root,
            root_signature: orig_sig,
            graph: current,
        })
    }

    /// True when the graph verifies and no node other than `root` can be
    /// deleted without breaking verification or changing `root_signature`.
    /// Returns `true` when `!(self.verify().is_err()) && !(self.root_signature(root).is_some()) && !(index == root)`.
    pub fn is_irreducible(&self, root: NodeId) -> bool {
        if self.verify().is_err() {
            return false;
        }
        let Some(orig_sig) = self.root_signature(root) else {
            return false;
        };
        for index in 0..self.nodes.len() {
            if index == root {
                continue;
            }
            if let Some((candidate, next_root)) = self.without_node(index, root)
                && candidate.verify().is_ok()
                && candidate.root_signature(next_root) == Some(orig_sig)
            {
                return false;
            }
        }
        true
    }

    fn without_node(&self, drop_id: NodeId, root: NodeId) -> Option<(ProofGraph, NodeId)> {
        if drop_id == root || drop_id >= self.nodes.len() || root >= self.nodes.len() {
            return None;
        }
        let remap = |id: NodeId| if id < drop_id { id } else { id - 1 };
        let mut nodes = Vec::with_capacity(self.nodes.len() - 1);
        for (id, node) in self.nodes.iter().enumerate() {
            if id == drop_id {
                continue;
            }
            let support = match &node.support {
                Support::Fact(span) => Support::Fact(span.clone()),
                Support::Rule {
                    rule,
                    premises,
                    span,
                } => {
                    if premises.contains(&drop_id) {
                        return None;
                    }
                    Support::Rule {
                        rule: *rule,
                        premises: premises.iter().map(|&p| remap(p)).collect(),
                        span: span.clone(),
                    }
                }
            };
            nodes.push(ProofNode {
                atom: Arc::clone(&node.atom),
                support,
                interval: node.interval.clone(),
                tier: node.tier,
            });
        }
        let next_root = remap(root);
        let root_node = &nodes[next_root];
        let roots = BTreeMap::from([(
            Arc::clone(&root_node.atom),
            RootEntry::One(root_node.interval.clone(), next_root),
        )]);
        Some((
            ProofGraph {
                nodes,
                roots,
                ..Self::default()
            },
            next_root,
        ))
    }

    /// Recompute rule-node tiers from the final support tiers. An alternate
    /// proof kept from before a premise upgrade must not claim a weaker tier
    /// than the same rule match would have now.
    pub(crate) fn normalize_tiers(&mut self, complex: &crate::complex::Complex) {
        self.normalize_tiers_with(|premise| complex.get(&premise.atom).map(|support| support.tier));
    }

    /// Normalize rule-node tiers, resolving each premise node to its current
    /// tier. A base-offset graph supplies the overlay's merged tiers here.
    pub(crate) fn normalize_tiers_with(
        &mut self,
        premise_tier: impl Fn(&ProofNode) -> Option<Tier>,
    ) {
        let tiers: Vec<Tier> = self
            .nodes
            .iter()
            .map(|node| match &node.support {
                Support::Fact(_) => node.tier,
                Support::Rule { premises, .. } => {
                    let premise_tiers = premises
                        .iter()
                        .filter_map(|&premise| self.get(premise).and_then(&premise_tier));
                    Tier::consequence(premise_tiers)
                }
            })
            .collect();
        for (node, tier) in self.nodes.iter_mut().zip(tiers) {
            if matches!(node.support, Support::Rule { .. }) {
                node.tier = tier;
            }
        }
    }

    /// Stable proof hash independent of insertion order and node ids.
    ///
    /// Each node is hashed with its atom, tier, interval labels, span, rule, and
    /// the sorted hashes of its premises; the node hashes are sorted before the
    /// final hash. A local rederive and a full rebuild compare equal when they
    /// carry the same proof structure.
    pub fn proof_hash(&self) -> u64 {
        self.proof_hash_with_base(&[])
    }

    /// Proof hash of a base-offset graph: the base hashes plus the local ones.
    pub(crate) fn proof_hash_with_base(&self, base_hashes: &[u64]) -> u64 {
        let hashes = base_hashes
            .iter()
            .copied()
            .chain(self.local_hashes(base_hashes))
            .collect();
        combine_hashes(hashes)
    }

    /// Per-node structural hashes in topological order. A branch overlay can
    /// reuse the base hashes and hash only its appended nodes.
    pub(crate) fn node_hashes(&self) -> Vec<u64> {
        self.local_hashes(&[])
    }

    /// Local node hashes, resolving premises below `base` from `base_hashes`.
    fn local_hashes(&self, base_hashes: &[u64]) -> Vec<u64> {
        let base = self.base;
        let mut hashes = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            hashes.push(hash_node(node, |premise| {
                if premise < base {
                    base_hashes[premise]
                } else {
                    hashes[premise - base]
                }
            }));
        }
        hashes
    }
}

/// Hash one proof node. `premise_hash` resolves a premise id, which lets a
/// branch overlay address base nodes and local nodes in one id space.
pub(crate) fn hash_node(node: &ProofNode, premise_hash: impl Fn(NodeId) -> u64) -> u64 {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(node.atom.key().as_bytes());
    bytes.push(0);
    bytes.push(node.tier as u8);
    bytes.extend_from_slice(node.interval.start.source.as_bytes());
    bytes.push(0);
    match &node.interval.end {
        Some(end) => {
            bytes.extend_from_slice(end.source.as_bytes());
            bytes.push(0);
        }
        None => bytes.push(1),
    }
    match &node.support {
        Support::Fact(span) => {
            bytes.push(b'F');
            bytes.extend_from_slice(span.source.as_bytes());
        }
        Support::Rule {
            rule,
            premises,
            span,
        } => {
            bytes.push(b'R');
            bytes.extend_from_slice(&rule.to_le_bytes());
            let mut premise_hashes: Vec<u64> = premises
                .iter()
                .map(|&premise| premise_hash(premise))
                .collect();
            premise_hashes.sort_unstable();
            for hash in premise_hashes {
                bytes.extend_from_slice(&hash.to_le_bytes());
            }
            bytes.extend_from_slice(span.source.as_bytes());
        }
    }
    bytes.push(0);
    fnv1a64(&bytes)
}

/// Combine per-node hashes exactly as a standalone proof graph does.
pub(crate) fn combine_hashes(mut hashes: Vec<u64>) -> u64 {
    hashes.sort_unstable();
    let mut bytes = Vec::with_capacity(hashes.len() * 8);
    for hash in hashes {
        bytes.extend_from_slice(&hash.to_le_bytes());
    }
    fnv1a64(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atom(name: &str) -> GroundAtom {
        GroundAtom::new(name, vec!["bob".to_string()])
    }

    #[test]
    fn proof_dag_renders_and_verifies() {
        let mut graph = ProofGraph::new();
        let fact = graph.add_fact(
            atom("p"),
            Span::new("a"),
            Interval::open(Span::new("a")),
            Tier::Observed,
        );
        let derived = graph.add_rule(
            atom("q"),
            0,
            vec![fact],
            Span::new("r"),
            Interval::open(Span::new("r")),
            Tier::Inferred,
        );
        assert!(graph.verify().is_ok());
        let text = graph.render(derived);
        assert!(text.contains("q(bob)"));
        assert!(text.contains("p(bob)"));
        assert!(text.contains("observed"));
        assert!(text.contains("inferred"));
    }

    #[test]
    fn missing_premise_is_refused() {
        let mut graph = ProofGraph::new();
        graph.add_rule(
            atom("q"),
            0,
            vec![99],
            Span::new("r"),
            Interval::open(Span::new("r")),
            Tier::Inferred,
        );
        assert!(graph.verify().is_err());
    }

    #[test]
    fn interval_containment_is_verified() {
        let mut graph = ProofGraph::new();
        let fact = graph.add_fact(
            atom("p"),
            Span::at("a", 0),
            Interval::new(Span::at("a", 0), Span::at("b", 1)),
            Tier::Observed,
        );
        graph.add_rule(
            atom("q"),
            0,
            vec![fact],
            Span::at("r", 2),
            Interval::new(Span::at("a", 0), Span::at("c", 3)),
            Tier::Inferred,
        );
        assert!(graph.verify().is_err());
    }

    #[test]
    fn minimal_proof_prunes_dead_supports_and_is_irreducible() {
        let mut graph = ProofGraph::new();
        let span = Span::new("test");
        let iv = Interval::open(span.clone());
        let p = graph.add_fact(atom("p"), span.clone(), iv.clone(), Tier::Observed);
        let _dead1 = graph.add_fact(atom("dead1"), span.clone(), iv.clone(), Tier::Observed);
        let _dead2 = graph.add_rule(
            atom("dead2"),
            1,
            vec![_dead1],
            span.clone(),
            iv.clone(),
            Tier::Inferred,
        );
        let q = graph.add_rule(atom("q"), 0, vec![p], span, iv, Tier::Inferred);

        let minimal = graph.minimal(q).unwrap();
        assert_eq!(minimal.supports_before, 4);
        assert_eq!(minimal.supports_after, 2);
        assert_eq!(
            minimal.graph.root_signature(minimal.root),
            graph.root_signature(q)
        );
        assert!(minimal.graph.verify().is_ok());
        assert!(minimal.graph.is_irreducible(minimal.root));
        assert!(!graph.is_irreducible(q));
    }

    #[test]
    fn an_empty_proof_graph_has_a_stable_hash() {
        let graph = ProofGraph::new();
        assert_eq!(graph.len(), 0);
        assert!(graph.is_empty());
        assert!(
            graph
                .root(
                    &GroundAtom::new("p", vec!["a".to_string()]),
                    &Interval::open(Span::new("p1"))
                )
                .is_none()
        );
        assert_eq!(graph.proof_hash(), ProofGraph::new().proof_hash());
        let entry = RootEntry::Many(Vec::new());
        assert_eq!(entry.len(), 0);
        assert!(!entry.is_empty());
    }
}
