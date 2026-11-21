//! Shared branch pages: a monotone assumption branch is a small delta over an
//! immutable base, not a second full closure.
//!
//! The base `Knowledge` owns the fact and proof pages. A shared branch stores
//! only the facts and proofs its assumptions add. Reads resolve the delta first
//! and fall back to the base; hashes merge the two without copying the base.
//!
//! The shared path is deliberately narrow: positive assumptions over positive
//! rules. Retractions, negative assumptions, and stratified negation need
//! removal or absence repair and stay on the full snapshot path.

use crate::canonical::{GroundAtom, fnv1a64, ground};
use crate::compaction::CanonicalRule;
use crate::complex::{Complex, FactSupport, Tier};
use crate::proof::{NodeId, ProofGraph, ProofNode, RootEntry, Support, combine_hashes, hash_node};
use crate::reason::{Answer, BranchDelta, Knowledge, QueryMatch, unify};
use crate::syntax::{Atom, Interval, Span, Term};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Arc;

/// A monotone branch computed as a delta over an immutable base.
#[derive(Debug, Clone)]
pub(crate) struct Overlay {
    facts: Complex,
    proofs: OverlayProofs,
    /// Intervals introduced by the branch assumptions, in insertion order.
    assumptions: BTreeMap<Arc<GroundAtom>, Vec<Interval>>,
}

#[derive(Debug, Clone, Default)]
struct OverlayMatch {
    binding: BTreeMap<String, String>,
    premises: Vec<NodeId>,
    interval: Option<Interval>,
    predicted: bool,
}

impl Overlay {
    pub(crate) fn build(base: &Knowledge, delta: &BranchDelta) -> Result<Self, String> {
        let mut facts = Complex::new();
        let mut proofs = OverlayProofs::new(base.proofs.len());
        let mut assumptions: BTreeMap<Arc<GroundAtom>, Vec<Interval>> = BTreeMap::new();
        let mut work: Vec<(GroundAtom, Interval)> = Vec::new();
        for (atom, span) in delta.assumptions() {
            let atom = base.aliases.canonical_ground_atom(atom);
            if atom.negated {
                return Err("a shared branch requires positive assumptions".to_string());
            }
            if base.complex.get(&atom).is_some() {
                return Err(
                    "a shared branch requires assumption atoms that are new to the base"
                        .to_string(),
                );
            }
            let interval = Interval::open(span.clone());
            assumptions
                .entry(Arc::new(atom.clone()))
                .or_default()
                .push(interval.clone());
            facts.insert(
                atom.clone(),
                Tier::Predicted,
                span.clone(),
                interval.clone(),
            );
            if base.proofs.root(&atom, &interval).is_none() {
                proofs.add_fact(
                    Arc::new(atom.clone()),
                    span.clone(),
                    interval.clone(),
                    Tier::Predicted,
                );
            }
            work.push((atom, interval));
        }

        let mut iterations = 0usize;
        while !work.is_empty() {
            let mut next: Vec<(GroundAtom, Interval)> = Vec::new();
            for (rule_index, rule) in base.rules().iter().enumerate() {
                if rule.body.iter().any(|atom| atom.negated) || rule.spans.is_empty() {
                    return Err("a shared branch requires positive rules with spans".to_string());
                }
                for position in 0..rule.body.len() {
                    if rule.body[position].negated {
                        continue;
                    }
                    let matches = match_rule(base, &facts, &proofs, rule, &work, position)?;
                    for matched in matches {
                        if let Some(item) =
                            apply_match(base, rule, rule_index, matched, &mut facts, &mut proofs)?
                        {
                            next.push(item);
                        }
                    }
                }
            }
            iterations += 1;
            if iterations > 10_000 {
                return Err("shared branch did not converge after 10000 iterations".to_string());
            }
            work = next;
        }
        proofs.normalize_tiers(base, &facts);
        proofs.canonicalize_roots(base);
        Ok(Self {
            facts,
            proofs,
            assumptions,
        })
    }

    pub(crate) fn fact_count(&self, base: &Knowledge) -> usize {
        let mut count = base.complex.len();
        for (atom, _) in self.facts.iter() {
            if base.complex.get(atom).is_none() {
                count += 1;
            }
        }
        count
    }

    pub(crate) fn proof_count(&self, base: &Knowledge) -> usize {
        base.proofs.len() + self.proofs.nodes.len()
    }

    pub(crate) fn answer_at(&self, base: &Knowledge, query: &GroundAtom, as_of: usize) -> Answer {
        let query = base.aliases.canonical_ground_atom(query);
        let positive = if query.negated {
            query.negated()
        } else {
            query.clone()
        };
        let negative = positive.negated();
        let positive_interval = merged_interval_at(base, self, &positive, as_of);
        let negative_interval = merged_interval_at(base, self, &negative, as_of);
        if let (Some(positive_interval), Some(negative_interval)) =
            (positive_interval, negative_interval)
        {
            let positive_root = merged_root(base, &self.proofs, &positive, positive_interval)
                .expect("contradiction has a positive proof");
            let negative_root = merged_root(base, &self.proofs, &negative, negative_interval)
                .expect("contradiction has a negative proof");
            return Answer::Contradiction {
                positive: positive_root,
                negative: negative_root,
            };
        }
        if let Some(interval) = merged_interval_at(base, self, &query, as_of) {
            let root = merged_root(base, &self.proofs, &query, interval)
                .expect("present fact has a proof");
            return Answer::Proven {
                tier: merged_tier(base, &self.facts, &query),
                root,
            };
        }
        Answer::Unknown { missing: query }
    }

    pub(crate) fn query_at(
        &self,
        base: &Knowledge,
        atom: &Atom,
        as_of: usize,
    ) -> Result<Vec<QueryMatch>, String> {
        let empty = BTreeMap::new();
        let mut out = Vec::new();
        for fact in candidates(base, &self.facts, atom, &empty) {
            let Some(binding) = unify(atom, &fact, &empty) else {
                continue;
            };
            let Some(interval) = merged_interval_at(base, self, &fact, as_of) else {
                continue;
            };
            let root = merged_root(base, &self.proofs, &fact, interval)
                .ok_or_else(|| format!("no proof root for `{}`", fact.key()))?;
            out.push(QueryMatch {
                atom: fact.as_ref().clone(),
                binding,
                tier: merged_tier(base, &self.facts, &fact),
                root,
            });
        }
        Ok(out)
    }

    pub(crate) fn state_hash(&self, base: &Knowledge) -> u64 {
        let atoms = self.union_atoms(base);
        let mut bytes = Vec::new();
        for atom in atoms {
            let (tier, mut spans, mut intervals) = self.merged_support(base, atom);
            bytes.extend_from_slice(atom.key().as_bytes());
            bytes.push(tier as u8);
            spans.sort_unstable_by(|left, right| left.source.cmp(&right.source));
            for span in spans {
                bytes.extend_from_slice(span.source.as_bytes());
                bytes.push(0);
            }
            intervals.sort_unstable_by(|left, right| {
                (
                    left.start.source.as_ref(),
                    left.end.as_ref().map(|end| end.source.as_ref()),
                )
                    .cmp(&(
                        right.start.source.as_ref(),
                        right.end.as_ref().map(|end| end.source.as_ref()),
                    ))
            });
            for interval in intervals {
                bytes.extend_from_slice(interval.start.source.as_bytes());
                bytes.push(0);
                match interval.end {
                    Some(end) => {
                        bytes.extend_from_slice(end.source.as_bytes());
                        bytes.push(0);
                    }
                    None => bytes.push(1),
                }
            }
        }
        fnv1a64(&bytes)
    }

    pub(crate) fn pointwise_hash(&self, base: &Knowledge) -> u64 {
        let mut merged = Complex::new();
        for atom in self.union_atoms(base) {
            let (tier, spans, intervals) = self.merged_support(base, atom);
            merged.insert_support(
                atom.as_ref().clone(),
                FactSupport {
                    tier,
                    spans,
                    intervals,
                },
            );
        }
        merged.pointwise_hash()
    }

    pub(crate) fn proof_hash(&self, base: &Knowledge) -> u64 {
        let base_hashes = base.proofs.node_hashes();
        self.proofs
            .proof_hash(&base_hashes)
            .unwrap_or_else(|| combine_hashes(base_hashes))
    }

    pub(crate) fn verify(&self, base: &Knowledge) -> Result<(), String> {
        self.proofs.verify(&base.proofs)
    }

    pub(crate) fn render(&self, base: &Knowledge, root: NodeId) -> String {
        self.proofs.render(&base.proofs, root)
    }

    fn union_atoms<'a>(&'a self, base: &'a Knowledge) -> BTreeSet<&'a Arc<GroundAtom>> {
        let mut atoms: BTreeSet<&Arc<GroundAtom>> = base.complex.atom_keys().collect();
        atoms.extend(self.facts.atom_keys());
        atoms
    }

    fn merged_support(
        &self,
        base: &Knowledge,
        atom: &GroundAtom,
    ) -> (Tier, Vec<Span>, Vec<Interval>) {
        let mut tier = None;
        let mut spans = Vec::new();
        let mut intervals = Vec::new();
        if let Some(support) = base.complex.get(atom) {
            tier = Some(support.tier);
            spans.extend(support.spans.iter().cloned());
            intervals.extend(support.intervals.iter().cloned());
        }
        if let Some(support) = self.facts.get(atom) {
            tier = Some(tier.map_or(support.tier, |current: Tier| current.join(support.tier)));
            for span in &support.spans {
                if !spans.contains(span) {
                    spans.push(span.clone());
                }
            }
            for interval in &support.intervals {
                if !intervals.contains(interval) {
                    intervals.push(interval.clone());
                }
            }
        }
        (tier.unwrap_or(Tier::Predicted), spans, intervals)
    }
}

fn merged_interval_at<'a>(
    base: &'a Knowledge,
    overlay: &'a Overlay,
    atom: &GroundAtom,
    as_of: usize,
) -> Option<&'a Interval> {
    if base.complex.get(atom).is_none() {
        // A new atom has no base seed order to preserve; the delta is the
        // whole support and the common shared-branch path.
        return overlay
            .assumption_interval_at(atom, as_of)
            .or_else(|| overlay.facts.interval_at(atom, as_of));
    }
    base.seed_interval_at(atom, as_of)
        .or_else(|| overlay.assumption_interval_at(atom, as_of))
        .or_else(|| base.complex.interval_at(atom, as_of))
        .or_else(|| overlay.facts.interval_at(atom, as_of))
}

impl Overlay {
    fn assumption_interval_at(&self, atom: &GroundAtom, as_of: usize) -> Option<&Interval> {
        self.assumptions
            .get(atom)?
            .iter()
            .find(|interval| interval.contains(as_of))
    }
}

fn merged_root(
    base: &Knowledge,
    proofs: &OverlayProofs,
    atom: &GroundAtom,
    interval: &Interval,
) -> Option<NodeId> {
    base.proofs
        .root(atom, interval)
        .or_else(|| proofs.root(atom, interval))
}

fn merged_tier(base: &Knowledge, facts: &Complex, atom: &GroundAtom) -> Tier {
    let mut tier = Tier::Predicted;
    if let Some(support) = base.complex.get(atom) {
        tier = tier.join(support.tier);
    }
    if let Some(support) = facts.get(atom) {
        tier = tier.join(support.tier);
    }
    tier
}

fn predicted_atom(base: &Knowledge, facts: &Complex, atom: &GroundAtom) -> bool {
    merged_tier(base, facts, atom) == Tier::Predicted
}

fn candidates(
    base: &Knowledge,
    facts: &Complex,
    atom: &Atom,
    binding: &BTreeMap<String, String>,
) -> Vec<Arc<GroundAtom>> {
    let mut best: Option<Vec<Arc<GroundAtom>>> = None;
    for (index, term) in atom.args.iter().enumerate() {
        let value = match term {
            Term::Const(value) => Some(value.as_str()),
            Term::Var(name) => binding.get(name).map(String::as_str),
        };
        let Some(value) = value else {
            continue;
        };
        let mut bucket = Vec::new();
        for fact in base
            .complex
            .candidates_arg(&atom.pred, atom.args.len(), index, value)
        {
            if facts.get(fact).is_none() {
                bucket.push(Arc::clone(fact));
            }
        }
        for fact in facts.candidates_arg(&atom.pred, atom.args.len(), index, value) {
            bucket.push(Arc::clone(fact));
        }
        if bucket.is_empty() {
            return bucket;
        }
        if best
            .as_ref()
            .is_none_or(|current| bucket.len() < current.len())
        {
            best = Some(bucket);
        }
    }
    best.unwrap_or_else(|| {
        let mut bucket = Vec::new();
        for fact in base.complex.candidates(&atom.pred, atom.args.len()) {
            if facts.get(fact).is_none() {
                bucket.push(Arc::clone(fact));
            }
        }
        for fact in facts.candidates(&atom.pred, atom.args.len()) {
            bucket.push(Arc::clone(fact));
        }
        bucket
    })
}

fn entries(
    base: &Knowledge,
    facts: &Complex,
    proofs: &OverlayProofs,
    atom: &GroundAtom,
) -> Vec<(Interval, NodeId, bool)> {
    let mut out = Vec::new();
    let base_support = base.complex.get(atom);
    if let Some(support) = base_support {
        for interval in &support.intervals {
            if let Some(root) = base.proofs.root(atom, interval) {
                out.push((interval.clone(), root, support.tier == Tier::Predicted));
            }
        }
    }
    if let Some(support) = facts.get(atom) {
        for interval in &support.intervals {
            if base_support.is_some_and(|base| base.intervals.contains(interval)) {
                continue;
            }
            if let Some(root) = proofs.root(atom, interval) {
                let predicted = merged_tier(base, facts, atom) == Tier::Predicted;
                out.push((interval.clone(), root, predicted));
            }
        }
    }
    out
}

fn match_rule(
    base: &Knowledge,
    facts: &Complex,
    proofs: &OverlayProofs,
    rule: &CanonicalRule,
    delta: &[(GroundAtom, Interval)],
    delta_position: usize,
) -> Result<Vec<OverlayMatch>, String> {
    let mut matches = vec![OverlayMatch::default()];
    let mut order: Vec<usize> = (0..rule.body.len())
        .filter(|position| !rule.body[*position].negated)
        .collect();
    order.retain(|position| *position != delta_position);
    order.insert(0, delta_position);

    for position in order {
        let atom = &rule.body[position];
        let mut next = Vec::new();
        for current in &matches {
            if position == delta_position {
                for (fact, interval) in delta {
                    if fact.negated || fact.pred != atom.pred || fact.args.len() != atom.args.len()
                    {
                        continue;
                    }
                    let Some(binding) = unify(atom, fact, &current.binding) else {
                        continue;
                    };
                    let root = merged_root(base, proofs, fact, interval).ok_or_else(|| {
                        format!("no proof root for `{}` at {interval}", fact.key())
                    })?;
                    if let Some(matched) = extend(
                        current,
                        binding,
                        interval,
                        root,
                        predicted_atom(base, facts, fact),
                    ) {
                        next.push(matched);
                    }
                }
            } else {
                for fact in candidates(base, facts, atom, &current.binding) {
                    if fact.negated {
                        continue;
                    }
                    let Some(binding) = unify(atom, &fact, &current.binding) else {
                        continue;
                    };
                    for (interval, root, predicted) in entries(base, facts, proofs, &fact) {
                        if let Some(matched) =
                            extend(current, binding.clone(), &interval, root, predicted)
                        {
                            next.push(matched);
                        }
                    }
                }
            }
        }
        matches = next;
        if matches.is_empty() {
            break;
        }
    }
    Ok(matches)
}

fn extend(
    current: &OverlayMatch,
    binding: BTreeMap<String, String>,
    interval: &Interval,
    node: NodeId,
    premise_predicted: bool,
) -> Option<OverlayMatch> {
    let candidate = match &current.interval {
        None => interval.clone(),
        Some(existing) => existing.intersect(interval)?,
    };
    let mut premises = current.premises.clone();
    premises.push(node);
    Some(OverlayMatch {
        binding,
        premises,
        interval: Some(candidate),
        predicted: current.predicted || premise_predicted,
    })
}

fn apply_match(
    base: &Knowledge,
    rule: &CanonicalRule,
    rule_index: usize,
    matched: OverlayMatch,
    facts: &mut Complex,
    proofs: &mut OverlayProofs,
) -> Result<Option<(GroundAtom, Interval)>, String> {
    let head = ground(&rule.head, &matched.binding)
        .ok_or_else(|| format!("rule #{rule_index} head is not ground"))?;
    let Some(interval) = matched.interval else {
        return Ok(None);
    };
    let tier = if matched.predicted {
        Tier::Predicted
    } else {
        Tier::Inferred
    };
    if base.complex.get(&head).is_some() {
        return Err(format!(
            "a shared branch would add support to existing atom `{}`",
            head.key()
        ));
    }
    if facts
        .get(&head)
        .is_some_and(|support| support.intervals.contains(&interval))
    {
        return Err(format!(
            "a shared branch has two derivations for `{}` at {interval}",
            head.key()
        ));
    }
    let Some(display_span) = rule.spans.first().cloned() else {
        return Ok(None);
    };
    let mut inserted = false;
    let mut head_atom = None;
    for rule_span in &rule.spans {
        let (changed, atom) = facts.insert_shared(
            Arc::new(head.clone()),
            tier,
            rule_span.clone(),
            interval.clone(),
        );
        inserted |= changed;
        if head_atom.is_none() {
            head_atom = Some(atom);
        }
    }
    let Some(atom) = head_atom else {
        return Ok(None);
    };
    proofs.add_rule(
        atom,
        rule_index,
        matched.premises,
        display_span,
        interval.clone(),
        tier,
    );
    Ok(if inserted {
        Some((head, interval))
    } else {
        None
    })
}

/// Proof nodes appended by a shared branch. Node ids are virtual: base ids are
/// `0..offset`, local ids are `offset..offset+len`.
#[derive(Debug, Clone)]
struct OverlayProofs {
    offset: usize,
    nodes: Vec<ProofNode>,
    roots: BTreeMap<Arc<GroundAtom>, RootEntry>,
}

impl OverlayProofs {
    fn new(offset: usize) -> Self {
        Self {
            offset,
            nodes: Vec::new(),
            roots: BTreeMap::new(),
        }
    }

    fn root(&self, atom: &GroundAtom, interval: &Interval) -> Option<NodeId> {
        self.roots.get(atom)?.find(interval)
    }

    fn add_fact(
        &mut self,
        atom: Arc<GroundAtom>,
        span: Span,
        interval: Interval,
        tier: Tier,
    ) -> NodeId {
        if let Some(id) = self.root(&atom, &interval) {
            if tier > self.nodes[id - self.offset].tier {
                self.nodes[id - self.offset].tier = tier;
            }
            return id;
        }
        let id = self.offset + self.nodes.len();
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

    fn add_rule(
        &mut self,
        atom: Arc<GroundAtom>,
        rule: usize,
        premises: Vec<NodeId>,
        span: Span,
        interval: Interval,
        tier: Tier,
    ) -> NodeId {
        if let Some(id) = self.root(&atom, &interval) {
            if tier <= self.nodes[id - self.offset].tier {
                return id;
            }
            let new_id = self.offset + self.nodes.len();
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
            self.roots
                .get_mut(atom.as_ref())
                .expect("upgraded local root exists")
                .push_alt(interval, new_id);
            return new_id;
        }
        let id = self.offset + self.nodes.len();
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
                entry.get_mut().push(interval, id);
            }
        }
        id
    }

    fn normalize_tiers(&mut self, base: &Knowledge, facts: &Complex) {
        let tiers: Vec<Tier> = self
            .nodes
            .iter()
            .map(|node| match &node.support {
                Support::Fact(_) => node.tier,
                Support::Rule { premises, .. } => {
                    let predicted = premises.iter().any(|&premise| {
                        let atom = if premise < self.offset {
                            base.proofs.get(premise).map(|node| node.atom.as_ref())
                        } else {
                            self.nodes
                                .get(premise - self.offset)
                                .map(|node| node.atom.as_ref())
                        };
                        atom.is_some_and(|atom| merged_tier(base, facts, atom) == Tier::Predicted)
                    });
                    if predicted {
                        Tier::Predicted
                    } else {
                        Tier::Inferred
                    }
                }
            })
            .collect();
        for (node, tier) in self.nodes.iter_mut().zip(tiers) {
            if matches!(node.support, Support::Rule { .. }) {
                node.tier = tier;
            }
        }
    }

    fn canonicalize_roots(&mut self, base: &Knowledge) {
        if !self.roots.values().any(RootEntry::needs_canonical_order) {
            return;
        }
        let base_hashes = base.proofs.node_hashes();
        let offset = self.offset;
        let mut local = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let hash = hash_node(node, |premise| {
                if premise < offset {
                    base_hashes[premise]
                } else {
                    local[premise - offset]
                }
            });
            local.push(hash);
        }
        let nodes = &self.nodes;
        for entry in self.roots.values_mut() {
            entry.canonicalize(|id| (nodes[id - offset].tier, local[id - offset]));
        }
    }

    fn proof_hash(&self, base_hashes: &[u64]) -> Option<u64> {
        let mut local = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let offset = self.offset;
            let hash = hash_node(node, |premise| {
                if premise < offset {
                    base_hashes[premise]
                } else {
                    local[premise - offset]
                }
            });
            local.push(hash);
        }
        if local.is_empty() {
            return None;
        }
        let hashes = base_hashes.iter().copied().chain(local).collect();
        Some(combine_hashes(hashes))
    }

    fn verify(&self, base: &ProofGraph) -> Result<(), String> {
        for (index, node) in self.nodes.iter().enumerate() {
            let id = self.offset + index;
            if let Support::Rule { premises, .. } = &node.support {
                for &premise in premises {
                    if premise < id {
                        if premise < self.offset {
                            let premise_node = base.get(premise).ok_or_else(|| {
                                format!("node {id} references missing base premise {premise}")
                            })?;
                            if !premise_node.interval.contains_interval(&node.interval) {
                                return Err(format!(
                                    "node {id} interval {} escapes premise {premise} interval {}",
                                    node.interval, premise_node.interval
                                ));
                            }
                        } else {
                            let premise_node = &self.nodes[premise - self.offset];
                            if !premise_node.interval.contains_interval(&node.interval) {
                                return Err(format!(
                                    "node {id} interval {} escapes premise {premise} interval {}",
                                    node.interval, premise_node.interval
                                ));
                            }
                        }
                    } else {
                        return Err(format!("node {id} has a non-topological premise {premise}"));
                    }
                }
            }
        }
        for (atom, entry) in &self.roots {
            for (interval, id) in entry.pairs() {
                let Some(node) = self.nodes.get(id - self.offset) else {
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
                    return Err(format!("root `{}` interval mismatch", atom.key()));
                }
            }
        }
        Ok(())
    }

    fn render(&self, base: &ProofGraph, root: NodeId) -> String {
        let mut out = String::new();
        let mut path = Vec::new();
        self.render_into(base, root, 0, &mut path, &mut out);
        out
    }

    fn render_into(
        &self,
        base: &ProofGraph,
        id: NodeId,
        depth: usize,
        path: &mut Vec<NodeId>,
        out: &mut String,
    ) {
        let node = if id < self.offset {
            base.get(id)
        } else {
            self.nodes.get(id - self.offset)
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
}
