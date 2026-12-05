//! S2.4: abductive counterfactual inquiry over `BranchView`.
//!
//! When deduction returns `Unknown`, the inquiry tries candidate premises in a
//! shared `BranchView`. The base `Knowledge` is never mutated, and the branch
//! is discarded. A premise that contradicts the base is skipped; a premise set
//! that answers the query returns `Found` with the consequence tier
//! (`Hypothetical` under a `Hypothesized` assumption). Nothing is admitted.

use crate::canonical::GroundAtom;
use crate::compaction::CanonicalRule;
use crate::complex::Tier;
use crate::reason::{Answer, BranchDelta, BranchView, Knowledge};
use crate::syntax::{Span, Term};
use std::collections::BTreeMap;

/// The outcome of one abductive inquiry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Abduction {
    /// The query already deducts; there is nothing to assume.
    AlreadyProven { tier: Tier },
    /// The query is already a contradiction; an assumption cannot repair it.
    Refused { reason: String },
    /// A minimal missing-premise set makes the query proven in the branch.
    Found {
        missing: Vec<GroundAtom>,
        consequence: Tier,
        /// True when the branch is a shared overlay, not a full snapshot.
        shared: bool,
    },
    /// No set of up to `depth` candidates answers the query consistently.
    NoPremiseSet { tried: usize, depth: usize },
}

/// The typed next step an inquiry owes. A `Found` premise is not a request to
/// guess: it is a lookup in a document or manifest, a deterministic property
/// probe, or an exact question about a distinction the text does not state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// The premise is a ground fact: look it up in the cited source.
    Lookup { missing: Vec<GroundAtom> },
    /// The premise is an algebraic obligation: run the numeric probe.
    Probe { property: String },
    /// The premise is not ground or not a known obligation: ask exactly.
    Question { missing: Vec<GroundAtom> },
}

impl Action {
    pub fn kind(&self) -> &'static str {
        match self {
            Action::Lookup { .. } => "lookup",
            Action::Probe { .. } => "probe",
            Action::Question { .. } => "question",
        }
    }
}

/// The predicates a deterministic numeric probe can discharge. `pure` is a
/// code fact, but the probe table names the obligations the engine can test
/// without a process; a lookup is the fallback for a fact.
const PROBE_PREDICATES: [&str; 4] = ["associative", "commutative", "idempotent", "pure"];

/// The typed action for an inquiry, or `None` when there is nothing to ask.
pub fn typed_action(abduction: &Abduction) -> Option<Action> {
    match abduction {
        Abduction::Found { missing, .. } => Some(classify(missing)),
        _ => None,
    }
}

/// Classify a missing-premise set: an algebraic predicate is a probe, a
/// ground fact is a lookup, and a premise that still carries a variable is a
/// question. The order is the engine's: probe, lookup, question.
pub fn classify(missing: &[GroundAtom]) -> Action {
    if let Some(property) = missing.iter().find_map(|atom| {
        PROBE_PREDICATES
            .iter()
            .find(|predicate| **predicate == atom.pred)
            .copied()
    }) {
        return Action::Probe {
            property: property.to_string(),
        };
    }
    if missing
        .iter()
        .all(|atom| atom.args.iter().all(|arg| !arg.starts_with('?')))
    {
        Action::Lookup {
            missing: missing.to_vec(),
        }
    } else {
        Action::Question {
            missing: missing.to_vec(),
        }
    }
}

/// The fixed sample grid for the associativity probe. It includes the
/// magnitudes where `f64` addition loses a small addend, so the probe has a
/// real counterexample rather than a tautology.
pub const PROBE_SAMPLES: [f64; 5] = [0.0, 1.0, 1e16, -1e16, 0.1];

/// A deterministic property-probe verdict.
#[derive(Clone, Debug, PartialEq)]
pub enum Probe {
    Holds { cases: usize },
    Falsified { left: f64, right: f64, third: f64 },
}

/// Test `op(op(a, b), c) == op(a, op(b, c))` over the sample grid.
///
/// This is the numeric half of S2.4's "sandboxed property probe" without an
/// external sandbox: a deterministic function over `f64`, so the verdict is
/// reproducible. `f64` addition and subtraction are falsified; an associative
/// operation holds.
pub fn probe_associativity(op: fn(f64, f64) -> f64, samples: &[f64]) -> Probe {
    let mut cases = 0usize;
    for &a in samples {
        for &b in samples {
            for &c in samples {
                cases += 1;
                let left = op(op(a, b), c);
                let right = op(a, op(b, c));
                if left != right && !(left.is_nan() && right.is_nan()) {
                    return Probe::Falsified { left: a, right: b, third: c };
                }
            }
        }
    }
    Probe::Holds { cases }
}

/// One missing premise (the single-premise slice).
pub fn abduce(
    knowledge: &Knowledge,
    query: &GroundAtom,
    candidates: &[GroundAtom],
) -> Result<Abduction, String> {
    knowledge.abduce(query, candidates)
}

/// A minimal missing-premise set of up to `depth` candidates.
pub fn abduce_set(
    knowledge: &Knowledge,
    query: &GroundAtom,
    candidates: &[GroundAtom],
    depth: usize,
) -> Result<Abduction, String> {
    knowledge.abduce_set(query, candidates, depth)
}

impl Knowledge {
    /// One missing premise (the single-premise slice).
    pub fn abduce(
        &self,
        query: &GroundAtom,
        candidates: &[GroundAtom],
    ) -> Result<Abduction, String> {
        self.abduce_set(query, candidates, 1)
    }

    /// A minimal missing-premise set of up to `depth` candidates. The search
    /// is smallest-first, so a one-premise repair never returns a pair. The base
    /// is immutable and the assumption is never admitted.
    pub fn abduce_set(
        &self,
        query: &GroundAtom,
        candidates: &[GroundAtom],
        depth: usize,
    ) -> Result<Abduction, String> {
        if depth == 0 {
            return Err("depth must be at least one".to_string());
        }
        match self.answer(query) {
            Answer::Proven { tier, .. } => return Ok(Abduction::AlreadyProven { tier }),
            Answer::Contradiction { .. } => {
                return Ok(Abduction::Refused {
                    reason: "the query is already a contradiction".to_string(),
                });
            }
            Answer::Unknown { .. } => {}
        }
        let span = self.fresh_span("abduce");
        let usable: Vec<GroundAtom> = candidates
            .iter()
            .filter(|candidate| **candidate != *query && consistent(self, candidate))
            .cloned()
            .collect();
        let tried = usable.len();
        for size in 1..=depth {
            for combo in combinations(&usable, size) {
                let view = BranchView::new(self, delta(&combo, &span));
                let all_hold = combo.iter().all(|assumed| {
                    matches!(view.answer(assumed), Ok(Answer::Proven { .. }))
                });
                if !all_hold {
                    continue;
                }
                if let Ok(Answer::Proven { tier, .. }) = view.answer(query) {
                    return Ok(Abduction::Found {
                        missing: combo,
                        consequence: tier,
                        shared: view.is_shared(),
                    });
                }
            }
        }
        Ok(Abduction::NoPremiseSet { tried, depth })
    }
}

/// A candidate is usable when it is neither already proven nor contradicted by
/// the base, so the branch stays consistent.
fn consistent(knowledge: &Knowledge, candidate: &GroundAtom) -> bool {
    let mut negative = candidate.clone();
    negative.negated = !negative.negated;
    !matches!(
        knowledge.answer(candidate),
        Answer::Proven { .. } | Answer::Contradiction { .. }
    ) && !matches!(knowledge.answer(&negative), Answer::Proven { .. })
}

fn delta(combo: &[GroundAtom], span: &Span) -> BranchDelta {
    let mut delta = BranchDelta::new();
    for atom in combo {
        delta = delta.assume(atom.clone(), span.clone());
    }
    delta
}


impl Knowledge {
    /// What would make an unknown query provable, derived from the rules whose
    /// head it instantiates. The candidates are the body atoms grounded by the
    /// head binding; a rule with an unbound body variable is skipped (a named
    /// gap, not a guess). The base is immutable.
    pub fn abduce_unknown(
        &self,
        query: &GroundAtom,
        depth: usize,
    ) -> Result<Abduction, String> {
        let mut candidates = Vec::new();
        for rule in self.canonical_rules() {
            if let Some(mut body) = grounded_body(rule, query) {
                candidates.append(&mut body);
            }
        }
        candidates.sort_by_key(GroundAtom::key);
        candidates.dedup();
        self.abduce_set(query, &candidates, depth)
    }

    /// The same inquiry with the typed next step it owes. The action is a
    /// classification of the premise, never a promotion: the consequence stays
    /// `Hypothetical`.
    pub fn abduce_action(
        &self,
        query: &GroundAtom,
        depth: usize,
    ) -> Result<Option<Action>, String> {
        Ok(typed_action(&self.abduce_unknown(query, depth)?))
    }
}

/// The rule body grounded by the query: the head unifies with the query, and
/// every body variable is bound. An unbound body variable refuses the rule, so
/// a join that needs an existential is a gap, not an invented premise.
fn grounded_body(rule: &CanonicalRule, query: &GroundAtom) -> Option<Vec<GroundAtom>> {
    if rule.head.pred != query.pred || rule.head.args.len() != query.args.len() {
        return None;
    }
    let mut binding: BTreeMap<&str, &str> = BTreeMap::new();
    for (term, value) in rule.head.args.iter().zip(&query.args) {
        match term {
            Term::Const(constant) if constant != value => return None,
            Term::Const(_) => {}
            Term::Var(name) => {
                if let Some(existing) = binding.get(name.as_str()) {
                    if *existing != value.as_str() {
                        return None;
                    }
                } else {
                    binding.insert(name.as_str(), value.as_str());
                }
            }
        }
    }
    let mut out = Vec::new();
    for atom in &rule.body {
        if atom.negated {
            continue;
        }
        let mut args = Vec::with_capacity(atom.args.len());
        for term in &atom.args {
            match term {
                Term::Const(constant) => args.push(constant.clone()),
                Term::Var(name) => args.push(binding.get(name.as_str())?.to_string()),
            }
        }
        out.push(GroundAtom::new(atom.pred.clone(), args));
    }
    Some(out)
}

fn combinations(items: &[GroundAtom], size: usize) -> Vec<Vec<GroundAtom>> {
    fn walk(
        items: &[GroundAtom],
        size: usize,
        start: usize,
        current: &mut Vec<GroundAtom>,
        out: &mut Vec<Vec<GroundAtom>>,
    ) {
        if current.len() == size {
            out.push(current.clone());
            return;
        }
        for index in start..items.len() {
            current.push(items[index].clone());
            walk(items, size, index + 1, current, out);
            current.pop();
        }
    }
    let mut out = Vec::new();
    walk(items, size, 0, &mut Vec::new(), &mut out);
    out
}
