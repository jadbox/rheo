//! The shared rule matcher.
//!
//! The base closure (`reason`) and the shared branch overlay (`overlay`) use
//! the same partial-binding shape, unification, interval intersection, guard
//! expansion, and negation check. A `MatchView` supplies the facts and proof
//! entries; this module supplies the join.

use crate::canonical::GroundAtom;
use crate::complex::Tier;
use crate::error::EngineError;
use crate::proof::NodeId;
use crate::syntax::{Atom, Interval, Term};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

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

/// A read-only fact/proof view over a base complex or a base+delta overlay.
pub(crate) trait MatchView {
    type Candidates<'a>: Iterator<Item = Arc<GroundAtom>>
    where
        Self: 'a;
    type Entries<'a>: Iterator<Item = (Interval, NodeId, Tier)>
    where
        Self: 'a;

    fn candidates<'a>(
        &'a self,
        atom: &Atom,
        binding: &BTreeMap<String, String>,
    ) -> Self::Candidates<'a>;

    fn entries<'a>(&'a self, fact: &'a GroundAtom) -> Self::Entries<'a>;

    /// The proof root and premise tier for one `(fact, interval)`.
    fn entry(&self, fact: &GroundAtom, interval: &Interval) -> Option<(NodeId, Tier)>;

    fn contains(&self, atom: &GroundAtom) -> bool;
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

/// Join one rule body. The delta atom, when present, drives the join first.
pub(crate) fn match_body<V: MatchView>(
    body: &[Atom],
    view: &V,
    delta: Option<(&[(GroundAtom, Interval)], usize)>,
    guards: &[Guard],
    nodes: &mut usize,
) -> Result<Vec<Match>, EngineError> {
    *nodes += 1;
    let mut matches = vec![Match::default()];
    let guard_positions: BTreeSet<usize> = guards.iter().map(|guard| guard.position).collect();
    let mut order: Vec<usize> = (0..body.len())
        .filter(|position| !body[*position].negated)
        .filter(|position| !guard_positions.contains(position))
        .collect();
    if let Some((_, delta_position)) = delta {
        if body[delta_position].negated || guard_positions.contains(&delta_position) {
            return Ok(Vec::new());
        }
        order.retain(|&position| position != delta_position);
        order.insert(0, delta_position);
    }

    for position in order {
        let atom = &body[position];
        let delta_here = match delta {
            Some((delta_facts, delta_position)) if delta_position == position => Some(delta_facts),
            _ => None,
        };
        let mut next = Vec::new();
        for current in &matches {
            if let Some(delta_facts) = delta_here {
                for (fact, interval) in delta_facts {
                    if fact.negated || fact.pred != atom.pred || fact.args.len() != atom.args.len()
                    {
                        continue;
                    }
                    let Some(binding) = unify(atom, fact, &current.binding) else {
                        continue;
                    };
                    let Some((node, premise_tier)) = view.entry(fact, interval) else {
                        return Err(EngineError::NoProofRoot(format!(
                            "no proof root for `{}` at {interval}",
                            fact.key()
                        )));
                    };
                    if let Some(matched) =
                        extend_match(current, binding, interval, node, premise_tier)
                    {
                        next.push(matched);
                        *nodes += 1;
                    }
                }
            } else {
                for fact in view.candidates(atom, &current.binding) {
                    if fact.negated {
                        continue;
                    }
                    let Some(binding) = unify(atom, &fact, &current.binding) else {
                        continue;
                    };
                    for (interval, node, premise_tier) in view.entries(&fact) {
                        if let Some(matched) =
                            extend_match(current, binding.clone(), &interval, node, premise_tier)
                        {
                            next.push(matched);
                            *nodes += 1;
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
    let matches = expand_guards(matches, guards, nodes);
    apply_negatives(matches, body, view)
}

/// Lift a guard into every partial match, narrowing the interval and adding the
/// fixed premise. A multi-interval guard forks one state per support interval.
fn expand_guards(mut matches: Vec<Match>, guards: &[Guard], nodes: &mut usize) -> Vec<Match> {
    for guard in guards {
        if let [(interval, node)] = guard.intervals.as_slice() {
            matches.retain_mut(|state| {
                let merged = match &state.interval {
                    None => Some(interval.clone()),
                    Some(existing) => existing.intersect(interval),
                };
                let Some(merged) = merged else {
                    return false;
                };
                state.interval = Some(merged);
                state.premises.push(*node);
                true
            });
            continue;
        }
        let mut next = Vec::with_capacity(matches.len());
        for state in &matches {
            for (interval, node) in &guard.intervals {
                let merged = match &state.interval {
                    None => Some(interval.clone()),
                    Some(existing) => existing.intersect(interval),
                };
                let Some(merged) = merged else {
                    continue;
                };
                let mut premises = state.premises.clone();
                premises.push(*node);
                next.push(Match {
                    binding: state.binding.clone(),
                    premises,
                    interval: Some(merged),
                    predicted: state.predicted,
                    hypothetical: state.hypothetical,
                });
                *nodes += 1;
            }
        }
        matches = next;
    }
    matches
}

/// Stratified negation-as-failure. A negative literal holds only when its
/// positive atom has no support. The absence is global to the view, not a
/// per-interval complement.
fn apply_negatives<V: MatchView>(
    matches: Vec<Match>,
    body: &[Atom],
    view: &V,
) -> Result<Vec<Match>, EngineError> {
    let negatives: Vec<&Atom> = body.iter().filter(|atom| atom.negated).collect();
    if negatives.is_empty() {
        return Ok(matches);
    }
    let mut out = Vec::with_capacity(matches.len());
    for matched in matches {
        let mut keep = true;
        for atom in negatives.iter().copied() {
            let grounded = crate::canonical::ground(atom, &matched.binding).ok_or_else(|| {
                EngineError::NotGround(format!("negative literal `{}` is not ground", atom.pred))
            })?;
            let positive = grounded.negated();
            if view.contains(&positive) {
                keep = false;
                break;
            }
        }
        if keep {
            out.push(matched);
        }
    }
    Ok(out)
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
