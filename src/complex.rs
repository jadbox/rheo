//! The discourse complex: one canonical set of facts with a provenance tier,
//! a support set, and a term-co-occurrence graph.
//!
//! The graph is a real use of `rheo-algebra::Adjacency`: the reasoner and the
//! renderer share the same adjacency primitive without sharing a runtime.

use crate::canonical::{GroundAtom, fnv1a64};
use crate::syntax::Span;
use rheo_algebra::Adjacency;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Tier {
    /// A counterfactual branch.
    Predicted = 0,
    /// Derived by a rule.
    Inferred = 1,
    /// Stated in the source.
    Observed = 2,
}

impl Tier {
    pub fn join(self, other: Self) -> Self {
        self.max(other)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Predicted => "predicted",
            Self::Inferred => "inferred",
            Self::Observed => "observed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactSupport {
    pub tier: Tier,
    pub spans: Vec<Span>,
}

#[derive(Debug, Clone, Default)]
pub struct Complex {
    facts: BTreeMap<GroundAtom, FactSupport>,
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
        self.facts.iter()
    }

    /// Insert a fact. Returns true when the atom is new. An existing atom
    /// joins its tier and appends the span; it never creates a duplicate.
    pub fn insert(&mut self, atom: GroundAtom, tier: Tier, span: Span) -> bool {
        match self.facts.get_mut(&atom) {
            Some(support) => {
                support.tier = support.tier.join(tier);
                if !support.spans.contains(&span) {
                    support.spans.push(span);
                }
                false
            }
            None => {
                self.facts.insert(
                    atom,
                    FactSupport {
                        tier,
                        spans: vec![span],
                    },
                );
                true
            }
        }
    }

    /// The atom and its negation, if both are present. This is the engine's
    /// only contradiction primitive: same interval, both orientations.
    pub fn contradiction(&self, atom: &GroundAtom) -> Option<(&FactSupport, &FactSupport)> {
        let positive = if atom.negated {
            atom.negated()
        } else {
            atom.clone()
        };
        let negative = positive.negated();
        let positive_support = self.facts.get(&positive)?;
        let negative_support = self.facts.get(&negative)?;
        Some((positive_support, negative_support))
    }

    pub fn observed_count(&self) -> usize {
        self.facts
            .values()
            .filter(|support| support.tier == Tier::Observed)
            .count()
    }

    pub fn inferred_count(&self) -> usize {
        self.facts.len() - self.observed_count()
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

    /// Stable hash over canonical atoms, tiers, and spans.
    pub fn state_hash(&self) -> u64 {
        let mut bytes = Vec::new();
        for (atom, support) in &self.facts {
            bytes.extend_from_slice(atom.key().as_bytes());
            bytes.push(support.tier as u8);
            for span in &support.spans {
                bytes.extend_from_slice(span.source.as_bytes());
                bytes.push(0);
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
    }

    #[test]
    fn duplicate_facts_join_spans() {
        let atom = GroundAtom::new("p", vec!["bob".to_string()]);
        let mut complex = Complex::new();
        assert!(complex.insert(atom.clone(), Tier::Inferred, Span::new("a")));
        assert!(!complex.insert(atom.clone(), Tier::Observed, Span::new("b")));
        let support = complex.get(&atom).unwrap();
        assert_eq!(support.tier, Tier::Observed);
        assert_eq!(support.spans.len(), 2);
    }

    #[test]
    fn contradiction_needs_both_orientations() {
        let atom = GroundAtom::new("p", vec!["bob".to_string()]);
        let mut complex = Complex::new();
        complex.insert(atom.clone(), Tier::Observed, Span::new("a"));
        assert!(complex.contradiction(&atom).is_none());
        complex.insert(atom.negated(), Tier::Observed, Span::new("b"));
        assert!(complex.contradiction(&atom).is_some());
    }

    #[test]
    fn term_graph_is_shared_algebra() {
        let mut complex = Complex::new();
        complex.insert(
            GroundAtom::new("p", vec!["bob".to_string(), "seal".to_string()]),
            Tier::Observed,
            Span::new("a"),
        );
        complex.insert(
            GroundAtom::new("q", vec!["seal".to_string(), "treaty".to_string()]),
            Tier::Observed,
            Span::new("b"),
        );
        let graph = complex.term_graph().unwrap();
        assert_eq!(graph.len(), 3);
        assert_eq!(graph.component_count(), 1);
    }
}
