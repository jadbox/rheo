//! The discourse complex: one canonical set of facts with a provenance tier,
//! a support set, and a term-co-occurrence graph.
//!
//! The graph is a real use of `rheo-algebra::Adjacency`: the reasoner and the
//! renderer share the same adjacency primitive without sharing a runtime.

use crate::canonical::{GroundAtom, fnv1a64};
use crate::syntax::{Interval, Span};
use rheo_algebra::Adjacency;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Tier {
    /// A forecast about the actual world.
    Predicted = 0,
    /// Derived by a rule.
    Inferred = 1,
    /// Stated in the source.
    Observed = 2,
    /// A branch assumption.
    Hypothesized = 3,
    /// A consequence derived under a hypothesis.
    Hypothetical = 4,
}

impl Tier {
    /// Strength order for provenance joins. Hypothesis labels are below
    /// predictions, which are below inference and observation.
    fn rank(self) -> u8 {
        match self {
            Self::Hypothesized => 0,
            Self::Hypothetical => 1,
            Self::Predicted => 2,
            Self::Inferred => 3,
            Self::Observed => 4,
        }
    }

    pub fn join(self, other: Self) -> Self {
        self.max(other)
    }

    /// The label a rule consequence receives from its premise tiers.
    pub fn consequence(premises: impl IntoIterator<Item = Tier>) -> Self {
        let mut predicted = false;
        for premise in premises {
            match premise {
                Self::Hypothesized | Self::Hypothetical => return Self::Hypothetical,
                Self::Predicted => predicted = true,
                Self::Inferred | Self::Observed => {}
            }
        }
        if predicted {
            Self::Predicted
        } else {
            Self::Inferred
        }
    }

    pub fn is_hypothesis(self) -> bool {
        matches!(self, Self::Hypothesized | Self::Hypothetical)
    }

    pub fn canonical(self) -> plugin_api::Tier {
        match self {
            Self::Predicted => plugin_api::Tier::Predicted,
            Self::Inferred => plugin_api::Tier::Inferred,
            Self::Observed => plugin_api::Tier::Observed,
            Self::Hypothesized => plugin_api::Tier::Hypothesized,
            Self::Hypothetical => plugin_api::Tier::Hypothetical,
        }
    }

    pub fn from_canonical(tier: plugin_api::Tier) -> Option<Self> {
        match tier {
            plugin_api::Tier::Predicted => Some(Self::Predicted),
            plugin_api::Tier::Inferred => Some(Self::Inferred),
            plugin_api::Tier::Observed => Some(Self::Observed),
            plugin_api::Tier::Hypothesized => Some(Self::Hypothesized),
            plugin_api::Tier::Hypothetical => Some(Self::Hypothetical),
            _ => None,
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        Self::from_canonical(plugin_api::Tier::from_label(label)?)
    }

    pub fn label(self) -> &'static str {
        self.canonical().label()
    }
}

impl PartialOrd for Tier {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Tier {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.rank().cmp(&other.rank())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactSupport {
    pub tier: Tier,
    pub spans: Vec<Span>,
    pub intervals: Vec<Interval>,
}

/// An overlapping positive/negative interval pair. A point query is a single
/// contradiction check; this scan is the audit's whole-model view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contradiction {
    pub atom: GroundAtom,
    pub positive: Interval,
    pub negative: Interval,
}

type ArgIndex = BTreeMap<usize, BTreeMap<usize, BTreeMap<String, Vec<Arc<GroundAtom>>>>>;

#[derive(Debug, Clone, Default)]
pub struct Complex {
    facts: BTreeMap<Arc<GroundAtom>, FactSupport>,
    /// Predicate/arity index for the semi-naive join. Insertion order is
    /// deterministic; the map's canonical order remains `facts`. Index entries
    /// share the atom allocation with the canonical key.
    by_pred: BTreeMap<String, BTreeMap<usize, Vec<Arc<GroundAtom>>>>,
    /// Predicate -> arity -> argument position -> value -> facts. This is the
    /// bound-variable index that turns dense joins into lookups; entries share
    /// the canonical atom.
    by_arg: BTreeMap<String, ArgIndex>,
}

impl Complex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.facts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.facts.is_empty()
    }

    pub fn get(&self, atom: &GroundAtom) -> Option<&FactSupport> {
        self.facts.get(atom)
    }

    pub fn contains(&self, atom: &GroundAtom) -> bool {
        self.facts.contains_key(atom)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&GroundAtom, &FactSupport)> {
        self.facts
            .iter()
            .map(|(atom, support)| (atom.as_ref(), support))
    }

    pub(crate) fn atom_keys(&self) -> impl Iterator<Item = &Arc<GroundAtom>> {
        self.facts.keys()
    }

    /// Facts with this predicate and arity, in insertion order. Negative atoms
    /// are included; the matcher skips them for positive body literals.
    pub fn candidates(&self, pred: &str, arity: usize) -> &[Arc<GroundAtom>] {
        self.by_pred
            .get(pred)
            .and_then(|by_arity| by_arity.get(&arity))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Facts with `pred/arity` whose argument `index` equals `value`.
    pub fn candidates_arg(
        &self,
        pred: &str,
        arity: usize,
        index: usize,
        value: &str,
    ) -> &[Arc<GroundAtom>] {
        self.by_arg
            .get(pred)
            .and_then(|by_arity| by_arity.get(&arity))
            .and_then(|by_index| by_index.get(&index))
            .and_then(|by_value| by_value.get(value))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    fn index_atom(&mut self, atom: &Arc<GroundAtom>) {
        self.by_pred
            .entry(atom.pred.clone())
            .or_default()
            .entry(atom.args.len())
            .or_default()
            .push(Arc::clone(atom));
        for (index, value) in atom.args.iter().enumerate() {
            self.by_arg
                .entry(atom.pred.clone())
                .or_default()
                .entry(atom.args.len())
                .or_default()
                .entry(index)
                .or_default()
                .entry(value.clone())
                .or_default()
                .push(Arc::clone(atom));
        }
    }

    /// Insert a fact with a validity interval. Returns true when the complex
    /// changed: a new atom or a new interval on an existing atom. An existing
    /// atom joins its tier and appends the span/interval; it never creates a
    /// duplicate.
    pub fn insert(&mut self, atom: GroundAtom, tier: Tier, span: Span, interval: Interval) -> bool {
        self.insert_shared(Arc::new(atom), tier, span, interval).0
    }

    /// Insert an already-shared atom and return the canonical allocation.
    /// `derive` uses this to give the proof graph and seeds the same atom as
    /// the fact map instead of cloning it.
    pub(crate) fn insert_shared(
        &mut self,
        atom: Arc<GroundAtom>,
        tier: Tier,
        span: Span,
        interval: Interval,
    ) -> (bool, Arc<GroundAtom>) {
        if let Some((key, _)) = self.facts.get_key_value(atom.as_ref()) {
            let key = Arc::clone(key);
            let support = self
                .facts
                .get_mut(atom.as_ref())
                .expect("fact key exists while mutating support");
            support.tier = support.tier.join(tier);
            if !support.spans.contains(&span) {
                support.spans.push(span);
            }
            if support.intervals.contains(&interval) {
                return (false, key);
            }
            support.intervals.push(interval);
            return (true, key);
        }
        self.index_atom(&atom);
        self.facts.insert(
            Arc::clone(&atom),
            FactSupport {
                tier,
                spans: vec![span],
                intervals: vec![interval],
            },
        );
        (true, atom)
    }

    /// Replace a fact's support as a unit. Used by the `.rheom` reader; the
    /// caller has already validated the support vectors.
    pub(crate) fn insert_support(
        &mut self,
        atom: GroundAtom,
        support: FactSupport,
    ) -> Option<FactSupport> {
        let atom = Arc::new(atom);
        self.index_atom(&atom);
        self.facts.insert(atom, support)
    }

    /// The interval on which `atom` is valid at `as_of`, if any.
    pub fn interval_at(&self, atom: &GroundAtom, as_of: usize) -> Option<&Interval> {
        self.facts
            .get(atom)?
            .intervals
            .iter()
            .find(|interval| interval.contains(as_of))
    }

    pub fn contains_at(&self, atom: &GroundAtom, as_of: usize) -> bool {
        self.interval_at(atom, as_of).is_some()
    }

    /// The positive and negative intervals that overlap at `as_of`. This is the
    /// engine's only contradiction primitive: same atom, same point, both
    /// orientations.
    pub fn contradiction_at(
        &self,
        atom: &GroundAtom,
        as_of: usize,
    ) -> Option<(&Interval, &Interval)> {
        let positive = if atom.negated {
            atom.negated()
        } else {
            atom.clone()
        };
        let negative = positive.negated();
        let positive_interval = self.interval_at(&positive, as_of)?;
        let negative_interval = self.interval_at(&negative, as_of)?;
        Some((positive_interval, negative_interval))
    }

    /// Every positive/negative interval pair that overlaps. The scan is
    /// independent of a query point, so the audit can report contradictions
    /// that no single `--as-of` query would hit.
    pub fn contradictions(&self) -> Vec<Contradiction> {
        let mut out = Vec::new();
        for (atom, support) in &self.facts {
            if atom.negated {
                continue;
            }
            let Some(negative_support) = self.facts.get(&atom.negated()) else {
                continue;
            };
            for positive in &support.intervals {
                for negative in &negative_support.intervals {
                    if positive.start_order() < negative.end_order()
                        && negative.start_order() < positive.end_order()
                    {
                        out.push(Contradiction {
                            atom: atom.as_ref().clone(),
                            positive: positive.clone(),
                            negative: negative.clone(),
                        });
                    }
                }
            }
        }
        out
    }

    /// Over-delete every inferred atom in the given predicates. Observed atoms
    /// survive even when their predicate is in the slice; the rederive restores
    /// anything still supported.
    pub fn remove_inferred_predicates(&mut self, predicates: &BTreeSet<String>) -> usize {
        let before = self.facts.len();
        self.facts.retain(|atom, support| {
            !(support.tier == Tier::Inferred && predicates.contains(&atom.pred))
        });
        self.rebuild_index();
        before - self.facts.len()
    }

    fn rebuild_index(&mut self) {
        self.by_pred.clear();
        self.by_arg.clear();
        let atoms: Vec<Arc<GroundAtom>> = self.facts.keys().cloned().collect();
        for atom in &atoms {
            self.index_atom(atom);
        }
    }

    pub fn observed_count(&self) -> usize {
        self.facts
            .values()
            .filter(|support| support.tier == Tier::Observed)
            .count()
    }

    pub fn inferred_count(&self) -> usize {
        self.facts
            .values()
            .filter(|support| support.tier == Tier::Inferred)
            .count()
    }

    pub fn predicted_count(&self) -> usize {
        self.facts
            .values()
            .filter(|support| support.tier == Tier::Predicted)
            .count()
    }

    pub fn hypothesized_count(&self) -> usize {
        self.facts
            .values()
            .filter(|support| support.tier == Tier::Hypothesized)
            .count()
    }

    pub fn hypothetical_count(&self) -> usize {
        self.facts
            .values()
            .filter(|support| support.tier == Tier::Hypothetical)
            .count()
    }

    /// Build the term-co-occurrence graph with the shared algebra primitive.
    pub fn term_graph(&self) -> Result<Adjacency, String> {
        let mut index: BTreeMap<&str, usize> = BTreeMap::new();
        for atom in self.facts.keys() {
            for arg in &atom.args {
                let next = index.len();
                index.entry(arg.as_str()).or_insert(next);
            }
        }
        let mut graph = Adjacency::new(index.len());
        for atom in self.facts.keys() {
            let ids: Vec<usize> = atom
                .args
                .iter()
                .filter_map(|arg| index.get(arg.as_str()).copied())
                .collect();
            for i in 0..ids.len() {
                for j in (i + 1)..ids.len() {
                    graph.add_edge(ids[i], ids[j])?;
                }
            }
        }
        Ok(graph)
    }

    /// Pointwise truth closure: the set of valid atoms at every interval
    /// boundary. Regions are identified by their source span label, not the
    /// runtime ordinal, so a retraction and a fresh rebuild with renumbered
    /// spans compare equal. This is the correct gate for rule subsumption,
    /// which may widen an interval (a superset) while changing the exact
    /// interval set.
    pub fn pointwise_hash(&self) -> u64 {
        let mut points = BTreeSet::new();
        let mut labels: BTreeMap<usize, String> = BTreeMap::new();
        let mut starts: BTreeMap<usize, Vec<(String, u64, u64)>> = BTreeMap::new();
        let mut ends: BTreeMap<usize, Vec<(String, u64, u64)>> = BTreeMap::new();
        for (atom, support) in &self.facts {
            let key = atom.key();
            let mut salted = Vec::with_capacity(key.len() + 1);
            salted.extend_from_slice(key.as_bytes());
            salted.push(0xA5);
            let digest = (fnv1a64(key.as_bytes()), fnv1a64(&salted));
            for interval in &support.intervals {
                points.insert(interval.start_order());
                labels.insert(interval.start.order, interval.start.source.to_string());
                starts.entry(interval.start_order()).or_default().push((
                    key.clone(),
                    digest.0,
                    digest.1,
                ));
                if let Some(end) = &interval.end {
                    points.insert(end.order);
                    labels.insert(end.order, end.source.to_string());
                    ends.entry(end.order)
                        .or_default()
                        .push((key.clone(), digest.0, digest.1));
                }
            }
        }

        // The active set is a commutative multiset digest: add/remove an atom
        // once per active interval. This keeps the pointwise projection exact
        // for set equality changes without re-scanning every fact at every
        // boundary.
        let mut active: BTreeMap<String, (u64, u64, u64)> = BTreeMap::new();
        let (mut sum, mut salt, mut count) = (0u64, 0u64, 0u64);
        let mut previous: Option<(u64, u64, u64)> = None;
        let mut bytes = Vec::new();
        for point in points {
            if let Some(removed) = ends.get(&point) {
                for (key, one, two) in removed {
                    if let Some(entry) = active.get_mut(key) {
                        entry.0 -= 1;
                        if entry.0 == 0 {
                            sum = sum.wrapping_sub(*one);
                            salt = salt.wrapping_sub(*two);
                            count -= 1;
                            active.remove(key);
                        }
                    }
                }
            }
            if let Some(added) = starts.get(&point) {
                for (key, one, two) in added {
                    let entry = active.entry(key.clone()).or_insert((0, *one, *two));
                    if entry.0 == 0 {
                        sum = sum.wrapping_add(*one);
                        salt = salt.wrapping_add(*two);
                        count += 1;
                    }
                    entry.0 += 1;
                }
            }
            let region = (sum, salt, count);
            if previous == Some(region) {
                continue;
            }
            let label = labels.get(&point).map(String::as_str).unwrap_or("<start>");
            bytes.extend_from_slice(label.as_bytes());
            bytes.push(0);
            bytes.extend_from_slice(&sum.to_le_bytes());
            bytes.extend_from_slice(&salt.to_le_bytes());
            bytes.extend_from_slice(&count.to_le_bytes());
            previous = Some(region);
        }
        fnv1a64(&bytes)
    }

    /// Stable hash over canonical atoms, tiers, spans, and intervals. Spans and
    /// intervals are sorted so the hash is independent of insertion order.
    pub fn state_hash(&self) -> u64 {
        let mut bytes = Vec::new();
        for (atom, support) in &self.facts {
            bytes.extend_from_slice(atom.key().as_bytes());
            bytes.push(support.tier as u8);
            let mut spans: Vec<&str> = support
                .spans
                .iter()
                .map(|span| span.source.as_ref())
                .collect();
            spans.sort_unstable();
            for span in spans {
                bytes.extend_from_slice(span.as_bytes());
                bytes.push(0);
            }
            let mut intervals: Vec<(&str, Option<&str>)> = support
                .intervals
                .iter()
                .map(|interval| {
                    (
                        interval.start.source.as_ref(),
                        interval.end.as_ref().map(|end| end.source.as_ref()),
                    )
                })
                .collect();
            intervals.sort_unstable();
            for (start, end) in intervals {
                bytes.extend_from_slice(start.as_bytes());
                bytes.push(0);
                match end {
                    Some(end) => {
                        bytes.extend_from_slice(end.as_bytes());
                        bytes.push(0);
                    }
                    None => bytes.push(1),
                }
            }
        }
        fnv1a64(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_join_keeps_the_strongest_label() {
        assert_eq!(Tier::Predicted.join(Tier::Inferred), Tier::Inferred);
        assert_eq!(Tier::Inferred.join(Tier::Observed), Tier::Observed);
        assert_eq!(Tier::Observed.join(Tier::Predicted), Tier::Observed);
        assert_eq!(
            Tier::Hypothesized.join(Tier::Hypothetical),
            Tier::Hypothetical
        );
        assert_eq!(Tier::Hypothetical.join(Tier::Predicted), Tier::Predicted);
        assert_eq!(
            Tier::consequence([Tier::Observed, Tier::Hypothesized]),
            Tier::Hypothetical
        );
        assert_eq!(
            Tier::consequence([Tier::Observed, Tier::Predicted]),
            Tier::Predicted
        );
        assert_eq!(Tier::consequence([Tier::Observed]), Tier::Inferred);
    }

    #[test]
    fn duplicate_facts_join_spans() {
        let atom = GroundAtom::new("p", vec!["bob".to_string()]);
        let interval = Interval::open(Span::new("a"));
        let mut complex = Complex::new();
        assert!(complex.insert(
            atom.clone(),
            Tier::Inferred,
            Span::new("a"),
            interval.clone()
        ));
        assert!(!complex.insert(atom.clone(), Tier::Observed, Span::new("b"), interval));
        let support = complex.get(&atom).unwrap();
        assert_eq!(support.tier, Tier::Observed);
        assert_eq!(support.spans.len(), 2);
    }

    #[test]
    fn contradiction_needs_both_orientations() {
        let atom = GroundAtom::new("p", vec!["bob".to_string()]);
        let mut complex = Complex::new();
        complex.insert(
            atom.clone(),
            Tier::Observed,
            Span::new("a"),
            Interval::open(Span::new("a")),
        );
        assert!(complex.contradiction_at(&atom, usize::MAX).is_none());
        complex.insert(
            atom.negated(),
            Tier::Observed,
            Span::new("b"),
            Interval::open(Span::new("b")),
        );
        assert!(complex.contradiction_at(&atom, usize::MAX).is_some());
    }

    #[test]
    fn intervals_are_checked_at_the_query_point() {
        let atom = GroundAtom::new("p", vec!["bob".to_string()]);
        let mut complex = Complex::new();
        complex.insert(
            atom.clone(),
            Tier::Observed,
            Span::at("a", 0),
            Interval::new(Span::at("a", 0), Span::at("b", 1)),
        );
        complex.insert(
            atom.clone(),
            Tier::Observed,
            Span::at("c", 2),
            Interval::new(Span::at("c", 2), Span::at("d", 3)),
        );
        assert!(complex.contains_at(&atom, 0));
        assert!(!complex.contains_at(&atom, 1));
        assert!(complex.contains_at(&atom, 2));
        assert!(!complex.contains_at(&atom, 3));
    }

    #[test]
    fn contradiction_scan_finds_overlaps_only() {
        let atom = GroundAtom::new("p", vec!["bob".to_string()]);
        let mut complex = Complex::new();
        complex.insert(
            atom.clone(),
            Tier::Observed,
            Span::at("a", 0),
            Interval::new(Span::at("a", 0), Span::at("c", 2)),
        );
        complex.insert(
            atom.negated(),
            Tier::Observed,
            Span::at("b", 1),
            Interval::new(Span::at("b", 1), Span::at("d", 3)),
        );
        assert_eq!(complex.contradictions().len(), 1);
        complex.insert(
            atom.negated(),
            Tier::Observed,
            Span::at("e", 2),
            Interval::new(Span::at("e", 2), Span::at("f", 3)),
        );
        assert_eq!(complex.contradictions().len(), 1);
    }

    #[test]
    fn over_delete_removes_inferred_predicates_and_rebuilds_the_index() {
        let mut complex = Complex::new();
        let inferred = GroundAtom::new("p", vec!["bob".to_string()]);
        let observed = GroundAtom::new("q", vec!["bob".to_string()]);
        complex.insert(
            inferred.clone(),
            Tier::Inferred,
            Span::new("a"),
            Interval::open(Span::new("a")),
        );
        complex.insert(
            observed.clone(),
            Tier::Observed,
            Span::new("a"),
            Interval::open(Span::new("a")),
        );
        let mut predicates = BTreeSet::new();
        predicates.insert("p".to_string());
        assert_eq!(complex.remove_inferred_predicates(&predicates), 1);
        assert!(!complex.contains(&inferred));
        assert!(complex.contains(&observed));
        assert!(complex.candidates("p", 1).is_empty());
        assert_eq!(complex.candidates("q", 1).len(), 1);
    }

    #[test]
    fn pointwise_hash_changes_when_a_region_changes() {
        let p = GroundAtom::new("p", vec!["a".to_string()]);
        let q = GroundAtom::new("q", vec!["a".to_string()]);
        let mut left = Complex::new();
        left.insert(
            p.clone(),
            Tier::Observed,
            Span::at("a", 0),
            Interval::new(Span::at("a", 0), Span::at("c", 2)),
        );
        left.insert(
            q.clone(),
            Tier::Observed,
            Span::at("a", 0),
            Interval::new(Span::at("a", 0), Span::at("c", 2)),
        );
        let mut right = Complex::new();
        right.insert(
            p,
            Tier::Observed,
            Span::at("a", 0),
            Interval::new(Span::at("a", 0), Span::at("c", 2)),
        );
        right.insert(
            q,
            Tier::Observed,
            Span::at("b", 1),
            Interval::new(Span::at("b", 1), Span::at("c", 2)),
        );
        assert_ne!(left.pointwise_hash(), right.pointwise_hash());
    }

    #[test]
    fn pointwise_hash_ignores_redundant_interval_refinement() {
        let atom = GroundAtom::new("p", vec!["bob".to_string()]);
        let mut coarse = Complex::new();
        coarse.insert(
            atom.clone(),
            Tier::Observed,
            Span::at("a", 0),
            Interval::new(Span::at("a", 0), Span::at("c", 2)),
        );
        let mut refined = Complex::new();
        refined.insert(
            atom.clone(),
            Tier::Observed,
            Span::at("a", 0),
            Interval::new(Span::at("a", 0), Span::at("c", 2)),
        );
        refined.insert(
            atom,
            Tier::Observed,
            Span::at("b", 1),
            Interval::new(Span::at("b", 1), Span::at("c", 2)),
        );
        assert_ne!(coarse.state_hash(), refined.state_hash());
        assert_eq!(coarse.pointwise_hash(), refined.pointwise_hash());
    }

    #[test]
    fn term_graph_is_shared_algebra() {
        let mut complex = Complex::new();
        complex.insert(
            GroundAtom::new("p", vec!["bob".to_string(), "seal".to_string()]),
            Tier::Observed,
            Span::new("a"),
            Interval::open(Span::new("a")),
        );
        complex.insert(
            GroundAtom::new("q", vec!["seal".to_string(), "treaty".to_string()]),
            Tier::Observed,
            Span::new("b"),
            Interval::open(Span::new("b")),
        );
        let graph = complex.term_graph().unwrap();
        assert_eq!(graph.len(), 3);
        assert_eq!(graph.component_count(), 1);
    }

    #[test]
    fn tier_labels_and_the_empty_index_are_stable() {
        assert!(Tier::Hypothesized.is_hypothesis());
        assert!(Tier::Hypothetical.is_hypothesis());
        assert!(!Tier::Observed.is_hypothesis());
        assert_eq!(Tier::Observed.label(), "observed");
        let complex = Complex::default();
        assert!(complex.candidates_arg("p", 1, 0, "a").is_empty());
    }
}
