//! Shared join state.
//!
//! The base closure (`reason`) and the shared branch overlay (`overlay`) use
//! the same partial-binding shape, the same unification, and the same interval
//! intersection. Keeping those in one module prevents the two paths from
//! drifting on provenance and interval semantics.

use crate::canonical::GroundAtom;
use crate::complex::Tier;
use crate::proof::NodeId;
use crate::syntax::{Atom, Interval, Term};
use std::collections::BTreeMap;

/// One partial rule match.
#[derive(Debug, Clone, Default)]
pub(crate) struct Match {
    pub(crate) binding: BTreeMap<String, String>,
    pub(crate) premises: Vec<NodeId>,
    pub(crate) interval: Option<Interval>,
    pub(crate) predicted: bool,
    pub(crate) hypothetical: bool,
}

/// A ground body literal whose observed supports are fixed premises.
#[derive(Debug, Clone)]
pub(crate) struct Guard {
    pub(crate) position: usize,
    pub(crate) intervals: Vec<(Interval, NodeId)>,
}

/// Extend a partial match with one premise. The interval is the intersection;
/// a premise outside the current interval contributes nothing.
pub(crate) fn extend_match(
    current: &Match,
    binding: BTreeMap<String, String>,
    interval: &Interval,
    node: NodeId,
    premise_tier: Tier,
) -> Option<Match> {
    let candidate = match &current.interval {
        None => interval.clone(),
        Some(existing) => existing.intersect(interval)?,
    };
    let mut premises = current.premises.clone();
    premises.push(node);
    Some(Match {
        binding,
        premises,
        interval: Some(candidate),
        predicted: current.predicted || premise_tier == Tier::Predicted,
        hypothetical: current.hypothetical || premise_tier.is_hypothesis(),
    })
}

/// Syntactic unification of one body atom against one ground fact.
pub(crate) fn unify(
    pattern: &Atom,
    fact: &GroundAtom,
    binding: &BTreeMap<String, String>,
) -> Option<BTreeMap<String, String>> {
    if pattern.pred != fact.pred
        || pattern.args.len() != fact.args.len()
        || pattern.negated != fact.negated
    {
        return None;
    }
    let mut out = binding.clone();
    for (term, value) in pattern.args.iter().zip(&fact.args) {
        match term {
            Term::Const(name) => {
                if name != value {
                    return None;
                }
            }
            Term::Var(name) => match out.get(name) {
                Some(existing) if existing != value => return None,
                Some(_) => {}
                None => {
                    out.insert(name.clone(), value.clone());
                }
            },
        }
    }
    Some(out)
}
