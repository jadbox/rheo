//! S2.4: abductive counterfactual inquiry over `BranchView`.
//!
//! When deduction returns `Unknown`, the inquiry tries each candidate premise
//! in a shared `BranchView`. The base `Knowledge` is never mutated, and the
//! branch is discarded. A candidate that contradicts the base is skipped; a
//! candidate that answers the query returns `Found` with the consequence tier
//! (`Hypothetical` under a `Hypothesized` assumption). Nothing is admitted.

use crate::canonical::GroundAtom;
use crate::complex::Tier;
use crate::reason::{Answer, BranchDelta, BranchView, Knowledge};

/// The outcome of one abductive inquiry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Abduction {
    /// The query already deducts; there is nothing to assume.
    AlreadyProven { tier: Tier },
    /// The query is already a contradiction; an assumption cannot repair it.
    Refused { reason: String },
    /// One missing premise makes the query proven in the branch.
    Found {
        missing: GroundAtom,
        consequence: Tier,
        /// True when the branch is a shared overlay, not a full snapshot.
        shared: bool,
    },
    /// No single candidate answers the query consistently.
    NoSinglePremise { tried: usize },
}

/// Try each candidate premise as a one-atom `Δ` and return the first that makes
/// `query` proven in a consistent branch. The base is immutable.
pub fn abduce(
    knowledge: &Knowledge,
    query: &GroundAtom,
    candidates: &[GroundAtom],
) -> Result<Abduction, String> {
    match knowledge.answer(query) {
        Answer::Proven { tier, .. } => return Ok(Abduction::AlreadyProven { tier }),
        Answer::Contradiction { .. } => {
            return Ok(Abduction::Refused {
                reason: "the query is already a contradiction".to_string(),
            });
        }
        Answer::Unknown { .. } => {}
    }
    let span = knowledge.fresh_span("abduce");
    let mut tried = 0usize;
    for candidate in candidates {
        if candidate == query || matches!(knowledge.answer(candidate), Answer::Proven { .. }) {
            continue;
        }
        tried += 1;
        let view = BranchView::new(
            knowledge,
            BranchDelta::new().assume(candidate.clone(), span.clone()),
        );
        // A premise that contradicts the base is not a consistent Δ.
        if !matches!(
            view.answer(candidate).map_err(|error| error.to_string())?,
            Answer::Proven { .. }
        ) {
            continue;
        }
        match view.answer(query).map_err(|error| error.to_string())? {
            Answer::Proven { tier, .. } => {
                return Ok(Abduction::Found {
                    missing: candidate.clone(),
                    consequence: tier,
                    shared: view.is_shared(),
                });
            }
            Answer::Contradiction { .. } | Answer::Unknown { .. } => continue,
        }
    }
    Ok(Abduction::NoSinglePremise { tried })
}
