//! V26.7: Dynamic subtlety refinement (`Sub-texere`, §15.12).
//!
//! When a coarse net leaves excess residual or hits a horizon, the engine emits
//! a typed bounded `SubtletyRequest` naming the missing distinction and refines
//! one level deeper within `MAX_ORDER_LEVEL`. It never guesses; an oracle
//! replay gate must admit the refinement, and exhaustion refuses by name.

use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubtletyCause {
    Residual { count: usize },
    Horizon { obstruction: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtletyRequest {
    pub from_level: usize,
    pub to_level: usize,
    pub missing: BTreeSet<String>,
    pub cause: SubtletyCause,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubtletyRefusal {
    FuelExhausted {
        level: usize,
        cap: usize,
    },
    OracleRejected {
        level: usize,
        missing: BTreeSet<String>,
    },
    NoWitness {
        level: usize,
        missing: BTreeSet<String>,
    },
}

/// Refine from residual labels: none -> coarse sufficient; non-empty -> named
/// request at the next level; at the cap -> `FuelExhausted` (never truncate).
pub fn refine_from_residual(
    level: usize,
    residual_labels: &[String],
    cap: usize,
) -> Result<Option<SubtletyRequest>, SubtletyRefusal> {
    if residual_labels.is_empty() {
        return Ok(None);
    }
    let to_level = level + 1;
    if to_level > cap {
        return Err(SubtletyRefusal::FuelExhausted {
            level: to_level,
            cap,
        });
    }
    let mut missing: BTreeSet<String> = residual_labels.iter().cloned().collect();
    missing.retain(|label| !label.trim().is_empty());
    if missing.is_empty() {
        return Ok(None);
    }
    Ok(Some(SubtletyRequest {
        from_level: level,
        to_level,
        missing,
        cause: SubtletyCause::Residual {
            count: residual_labels.len(),
        },
    }))
}

/// Refine after a curvature/horizon obstruction, naming the obstruction as the
/// missing distinction.
pub fn refine_from_horizon(
    level: usize,
    obstruction: &str,
    cap: usize,
) -> Result<SubtletyRequest, SubtletyRefusal> {
    let to_level = level + 1;
    if to_level > cap {
        return Err(SubtletyRefusal::FuelExhausted {
            level: to_level,
            cap,
        });
    }
    let mut missing = BTreeSet::new();
    if !obstruction.trim().is_empty() {
        missing.insert(obstruction.to_string());
    }
    Ok(SubtletyRequest {
        from_level: level,
        to_level,
        missing,
        cause: SubtletyCause::Horizon {
            obstruction: obstruction.to_string(),
        },
    })
}

/// Oracle replay gate: only an explicit positive witness admits the refinement.
/// `None` refuses as `NoWitness`; `Some(false)` refuses as `OracleRejected`.
pub fn admit_refinement<F>(
    request: &SubtletyRequest,
    oracle: F,
) -> Result<SubtletyRequest, SubtletyRefusal>
where
    F: FnOnce(&SubtletyRequest) -> Option<bool>,
{
    match oracle(request) {
        Some(true) => Ok(request.clone()),
        Some(false) => Err(SubtletyRefusal::OracleRejected {
            level: request.to_level,
            missing: request.missing.clone(),
        }),
        None => Err(SubtletyRefusal::NoWitness {
            level: request.to_level,
            missing: request.missing.clone(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::higher_form::MAX_ORDER_LEVEL;

    #[test]
    fn residual_emits_named_subtlety_request_instead_of_guessing() {
        let request = refine_from_residual(
            0,
            &[
                "missing guard".to_string(),
                "missing guard".to_string(),
                "missing span".to_string(),
            ],
            MAX_ORDER_LEVEL,
        )
        .unwrap()
        .expect("refinement requested");
        assert_eq!(request.from_level, 0);
        assert_eq!(request.to_level, 1);
        assert_eq!(request.missing.len(), 2);
        assert!(request.missing.contains("missing guard"));
        assert_eq!(request.cause, SubtletyCause::Residual { count: 3 });
        assert!(
            refine_from_residual(0, &[], MAX_ORDER_LEVEL)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn exceeding_max_order_level_refuses_fuel_exhausted() {
        let residual = vec!["unresolved distinction".to_string()];
        assert!(matches!(
            refine_from_residual(MAX_ORDER_LEVEL, &residual, MAX_ORDER_LEVEL),
            Err(SubtletyRefusal::FuelExhausted { cap, .. }) if cap == MAX_ORDER_LEVEL
        ));
        assert!(matches!(
            refine_from_horizon(MAX_ORDER_LEVEL, "cycle A-B-C-A", MAX_ORDER_LEVEL),
            Err(SubtletyRefusal::FuelExhausted { .. })
        ));
    }

    #[test]
    fn horizon_obstruction_names_the_missing_distinction() {
        let request = refine_from_horizon(1, "cycle A-B-C-A", MAX_ORDER_LEVEL).unwrap();
        assert_eq!(request.to_level, 2);
        assert!(request.missing.contains("cycle A-B-C-A"));
        assert!(matches!(request.cause, SubtletyCause::Horizon { .. }));
    }

    #[test]
    fn refinement_requires_positive_oracle_witness() {
        let request = refine_from_horizon(0, "horizon", MAX_ORDER_LEVEL).unwrap();
        assert!(admit_refinement(&request, |_| Some(true)).is_ok());
        assert!(matches!(
            admit_refinement(&request, |_| Some(false)),
            Err(SubtletyRefusal::OracleRejected { .. })
        ));
        assert!(matches!(
            admit_refinement(&request, |_| None),
            Err(SubtletyRefusal::NoWitness { .. })
        ));
    }
}
