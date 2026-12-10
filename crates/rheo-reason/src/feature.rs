//! The unit of selection: a **feature**, not a function.
//!
//! A realization claims a contract by passing the feature's witnesses, not by
//! matching a shape. The engine keeps only realizations whose witness passed,
//! drops the dominated ones, and extracts the minimum of the declared resource
//! order. A cheaper body that fails a witness is refused and named: no witness,
//! no selection.
//!
//! This is the half `simplify` lacks. A duplicate cut removes copies of one
//! operation; this chooses *which* operation the feature is. The order is the
//! e-graph's (`ResourceProfile::dominates`); a trade is resolved by the declared
//! lexicographic order `passes`, `comparisons`, `allocs`, `extra_space`, then
//! name, so the choice is deterministic and stated.

use crate::refine::ResourceProfile;

/// What the witness grid said about one realization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Witness {
    /// Every case agreed; `cases` is the grid width the proof ran.
    Passed { cases: usize },
    /// A case disagreed; `first` names it, so the receipt is citable.
    Failed { cases: usize, first: String },
    /// No proof was run (no oracle, or the law refused before the grid).
    Unproved,
}

/// One way to realize the feature, with its claim and its cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Realization {
    pub name: String,
    pub profile: ResourceProfile,
    pub witness: Witness,
}

/// The feature: a contract, the witnesses that define it, and the candidate
/// realizations. The contract is a citation in words; the witnesses are what
/// make it checkable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feature {
    pub name: String,
    pub contract: String,
    pub witnesses: Vec<String>,
    pub realizations: Vec<Realization>,
}

/// The verdict: a selected realization with its cost and grid, a refusal that
/// names every failed candidate, or `Unknown` when the question is not posed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Selected {
        name: String,
        profile: ResourceProfile,
        cases: usize,
    },
    Refused {
        tried: usize,
        reasons: Vec<String>,
    },
    Unknown(&'static str),
}

/// Choose the realization the feature's witnesses admit, minimum first.
///
/// The order, in words: a realization with no passed witness is not a
/// candidate; a dominated candidate is dropped; among the remainder the
/// declared lexicographic order decides (passes first), then the name breaks a
/// tie. A feature with no witnesses is `Unknown`, never a vacuous proof.
pub fn choose(feature: &Feature) -> Choice {
    if feature.realizations.is_empty() {
        return Choice::Unknown("no realization claims the feature");
    }
    if feature.witnesses.is_empty() {
        return Choice::Unknown("no witness names the contract");
    }
    let mut reasons = Vec::new();
    let mut eligible: Vec<&Realization> = Vec::new();
    for realization in &feature.realizations {
        match &realization.witness {
            Witness::Passed { .. } => eligible.push(realization),
            Witness::Failed { first, .. } => {
                reasons.push(format!("{}: failed `{first}`", realization.name));
            }
            Witness::Unproved => {
                reasons.push(format!("{}: no witness", realization.name));
            }
        }
    }
    if eligible.is_empty() {
        return Choice::Refused {
            tried: feature.realizations.len(),
            reasons,
        };
    }
    let winners: Vec<&Realization> = eligible
        .iter()
        .copied()
        .filter(|realization| {
            !eligible.iter().any(|other| {
                other.name != realization.name
                    && other.profile.dominates(&realization.profile) == Some(true)
            })
        })
        .collect();
    let best = winners
        .into_iter()
        .min_by(|a, b| (a.profile, &a.name).cmp(&(b.profile, &b.name)))
        .expect("an eligible realization is its own winner");
    let cases = match &best.witness {
        Witness::Passed { cases } => *cases,
        _ => 0,
    };
    Choice::Selected {
        name: best.name.clone(),
        profile: best.profile,
        cases,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refine::Cost;

    fn profile(passes: u32, comparisons: Cost) -> ResourceProfile {
        ResourceProfile {
            passes,
            comparisons,
            allocs: Cost::Zero,
            extra_space: Cost::Const,
        }
    }

    fn feature(realizations: Vec<Realization>) -> Feature {
        Feature {
            name: "a feature".to_string(),
            contract: "the contract".to_string(),
            witnesses: vec!["the grid".to_string()],
            realizations,
        }
    }

    #[test]
    fn the_dominated_passing_realization_is_not_selected() {
        let feature = feature(vec![
            Realization {
                name: "two passes".to_string(),
                profile: profile(2, Cost::Linear),
                witness: Witness::Passed { cases: 85 },
            },
            Realization {
                name: "one pass".to_string(),
                profile: profile(1, Cost::Linear),
                witness: Witness::Passed { cases: 85 },
            },
        ]);
        assert_eq!(
            choose(&feature),
            Choice::Selected {
                name: "one pass".to_string(),
                profile: profile(1, Cost::Linear),
                cases: 85
            }
        );
    }

    #[test]
    fn a_cheaper_realization_without_a_witness_is_refused_and_named() {
        let case = feature(vec![
            Realization {
                name: "two passes".to_string(),
                profile: profile(2, Cost::Linear),
                witness: Witness::Passed { cases: 85 },
            },
            Realization {
                name: "one pass".to_string(),
                profile: profile(1, Cost::Linear),
                witness: Witness::Unproved,
            },
        ]);
        assert_eq!(
            choose(&case),
            Choice::Selected {
                name: "two passes".to_string(),
                profile: profile(2, Cost::Linear),
                cases: 85
            }
        );
        let only_unproved = feature(vec![Realization {
            name: "one pass".to_string(),
            profile: profile(1, Cost::Linear),
            witness: Witness::Unproved,
        }]);
        assert_eq!(
            choose(&only_unproved),
            Choice::Refused {
                tried: 1,
                reasons: vec!["one pass: no witness".to_string()]
            }
        );
    }

    #[test]
    fn a_failed_witness_is_named_and_never_selected() {
        let feature = feature(vec![Realization {
            name: "histogram".to_string(),
            profile: profile(1, Cost::Linear),
            witness: Witness::Failed {
                cases: 4,
                first: "labels [2, 2]".to_string(),
            },
        }]);
        assert_eq!(
            choose(&feature),
            Choice::Refused {
                tried: 1,
                reasons: vec!["histogram: failed `labels [2, 2]`".to_string()]
            }
        );
    }

    #[test]
    fn an_unposed_feature_is_unknown() {
        let mut unposed = feature(vec![Realization {
            name: "one pass".to_string(),
            profile: profile(1, Cost::Linear),
            witness: Witness::Passed { cases: 1 },
        }]);
        unposed.witnesses.clear();
        assert_eq!(choose(&unposed), Choice::Unknown("no witness names the contract"));
        assert_eq!(
            choose(&feature(Vec::new())),
            Choice::Unknown("no realization claims the feature")
        );
    }

    /// A trade is decided by the declared order, not by insertion order.
    #[test]
    fn a_trade_is_decided_by_the_declared_order() {
        let mut slower_space = profile(2, Cost::Linear);
        slower_space.extra_space = Cost::Const;
        let mut faster_space = profile(1, Cost::Linear);
        faster_space.extra_space = Cost::Linear;
        let mut feature = feature(vec![
            Realization {
                name: "b: one pass, linear space".to_string(),
                profile: faster_space,
                witness: Witness::Passed { cases: 4 },
            },
            Realization {
                name: "a: two passes, const space".to_string(),
                profile: slower_space,
                witness: Witness::Passed { cases: 4 },
            },
        ]);
        assert_eq!(
            choose(&feature),
            Choice::Selected {
                name: "b: one pass, linear space".to_string(),
                profile: faster_space,
                cases: 4
            }
        );
        // The same profile set with the names swapped still picks passes first.
        feature.realizations.swap(0, 1);
        assert!(matches!(
            choose(&feature),
            Choice::Selected { name, .. } if name.starts_with("b:")
        ));
    }
}
