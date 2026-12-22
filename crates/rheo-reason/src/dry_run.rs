//! V26.6: Suspended-action dry-run and minimum resolution cutoff.
//!
//! Bohm & Hiley (§15.12): action may be suspended while active information
//! reorganizes internally; only a coherent, causal plan commits. Below a
//! fixed span/evidence/fuel grain the engine refuses by name (`Horizon` /
//! `FuelExhausted`) rather than inventing precision.

use crate::field::CounterfactualReceipt;
use crate::field::{Field, FieldEvent};
use crate::generator::Transform;
use crate::interference::InterferenceField;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolutionGrain {
    pub min_spans: usize,
    pub max_fuel: usize,
}

impl Default for ResolutionGrain {
    fn default() -> Self {
        Self {
            min_spans: 1,
            max_fuel: 1024,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DryRunRefusal {
    Horizon { cause: String },
    FuelExhausted { needed: usize, cap: usize },
    Interfering { paths: Vec<String> },
    NoActivePath,
    Advisory { receipt: Box<CounterfactualReceipt> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DryRunOutcome {
    pub receipt: CounterfactualReceipt,
    pub active_paths: Vec<String>,
    pub preview_events: Vec<FieldEvent>,
}

impl DryRunOutcome {
    pub fn is_committable(&self) -> bool {
        self.receipt.causal && !self.active_paths.is_empty()
    }
}

pub fn dry_run(
    candidate: &Transform,
    field: &Field,
    paths: &InterferenceField,
    facts: &BTreeMap<String, String>,
    context_digest: &str,
    grain: ResolutionGrain,
) -> Result<DryRunOutcome, DryRunRefusal> {
    if field.is_empty() {
        return Err(DryRunRefusal::Horizon {
            cause: "empty field is below the evidential grain".to_string(),
        });
    }
    let spans: usize = field
        .cells()
        .map(|(_, cell)| cell.support.spans.len())
        .sum();
    if spans < grain.min_spans {
        return Err(DryRunRefusal::Horizon {
            cause: format!("{spans} span(s) below minimum grain {}", grain.min_spans),
        });
    }
    let fuel = field.events().len().max(field.len());
    if fuel > grain.max_fuel {
        return Err(DryRunRefusal::FuelExhausted {
            needed: fuel,
            cap: grain.max_fuel,
        });
    }
    let resolution = paths.resolve(facts, context_digest);
    if !resolution.interfering.is_empty() {
        return Err(DryRunRefusal::Interfering {
            paths: resolution.interfering,
        });
    }
    if resolution.active.is_empty() {
        return Err(DryRunRefusal::NoActivePath);
    }
    let preview_events = candidate.apply_events(field.events());
    let baseline = field.digest();
    let preview = Field::replay(&preview_events);
    let counterfactual = preview.digest();
    let receipt = CounterfactualReceipt::measure(
        format!("transform:{}", candidate.id),
        baseline.clone(),
        counterfactual.clone(),
        vec![format!("field:{}", candidate.id)],
        |causal, baseline, counterfactual| {
            if causal {
                format!(
                    "transform `{}` changed the field ({baseline} -> {counterfactual})",
                    candidate.id
                )
            } else {
                format!(
                    "transform `{}` left the field unchanged ({baseline})",
                    candidate.id
                )
            }
        },
    );
    Ok(DryRunOutcome {
        receipt,
        active_paths: resolution.active,
        preview_events,
    })
}

/// Commit a dry-run outcome only when it is causal and coherent; an advisory
/// or non-coherent outcome refuses without touching the field.
pub fn commit_dry_run(outcome: &DryRunOutcome, field: &mut Field) -> Result<(), DryRunRefusal> {
    if !outcome.receipt.causal {
        return Err(DryRunRefusal::Advisory {
            receipt: Box::new(outcome.receipt.clone()),
        });
    }
    if outcome.active_paths.is_empty() {
        return Err(DryRunRefusal::NoActivePath);
    }
    *field = Field::replay(&outcome.preview_events);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::Cell;
    use crate::generator::TransformOp;
    use crate::interference::CandidatePath;

    fn field_with(label: &str) -> Field {
        let mut field = Field::new();
        field.observe(Cell::new(vec!["rust".to_string()], label).with_span("src/a.rs", 1));
        field
    }

    fn transform() -> Transform {
        Transform::new(
            "renumber",
            TransformOp::IncrementMarker {
                marker: "#".to_string(),
                delta: 1,
            },
            ["src/a.rs".to_string()],
        )
    }

    fn paths() -> InterferenceField {
        let mut paths = InterferenceField::new();
        paths.add(CandidatePath::new("p", BTreeMap::new()));
        paths
    }

    #[test]
    fn suspended_dry_run_leaves_field_unchanged_until_causal_commit() {
        let mut field = field_with("step#1");
        let original = field.digest();
        let outcome = dry_run(
            &transform(),
            &field,
            &paths(),
            &BTreeMap::new(),
            "ctx-1",
            ResolutionGrain::default(),
        )
        .unwrap();
        assert!(outcome.receipt.causal);
        assert!(outcome.is_committable());
        assert_eq!(field.digest(), original, "suspended action did not mutate");
        commit_dry_run(&outcome, &mut field).unwrap();
        assert_ne!(field.digest(), original);
        let label = field.cells().next().unwrap().1.label.clone();
        assert_eq!(label, "step#2");
    }

    #[test]
    fn advisory_transform_refuses_commit_without_mutation() {
        let mut field = field_with("plain");
        let original = field.digest();
        let outcome = dry_run(
            &transform(),
            &field,
            &paths(),
            &BTreeMap::new(),
            "ctx-1",
            ResolutionGrain::default(),
        )
        .unwrap();
        assert!(!outcome.receipt.causal);
        assert!(!outcome.is_committable());
        assert!(matches!(
            commit_dry_run(&outcome, &mut field),
            Err(DryRunRefusal::Advisory { .. })
        ));
        assert_eq!(field.digest(), original);
    }

    #[test]
    fn sub_grain_and_over_fuel_inputs_refuse_by_name() {
        let empty = Field::new();
        assert!(matches!(
            dry_run(
                &transform(),
                &empty,
                &paths(),
                &BTreeMap::new(),
                "ctx-1",
                ResolutionGrain::default()
            ),
            Err(DryRunRefusal::Horizon { .. })
        ));
        let mut unspanned = Field::new();
        unspanned.observe(Cell::new(vec!["rust".to_string()], "step#1"));
        assert!(matches!(
            dry_run(
                &transform(),
                &unspanned,
                &paths(),
                &BTreeMap::new(),
                "ctx-1",
                ResolutionGrain::default()
            ),
            Err(DryRunRefusal::Horizon { .. })
        ));
        let field = field_with("step#1");
        assert!(matches!(
            dry_run(
                &transform(),
                &field,
                &paths(),
                &BTreeMap::new(),
                "ctx-1",
                ResolutionGrain {
                    min_spans: 1,
                    max_fuel: 0
                }
            ),
            Err(DryRunRefusal::FuelExhausted { .. })
        ));
    }

    #[test]
    fn interfering_paths_refuse_before_any_unfold() {
        let mut paths = InterferenceField::new();
        paths.add(CandidatePath::new(
            "a",
            BTreeMap::from([("x".to_string(), "1".to_string())]),
        ));
        paths.add(CandidatePath::new(
            "b",
            BTreeMap::from([("x".to_string(), "2".to_string())]),
        ));
        let field = field_with("step#1");
        assert!(matches!(
            dry_run(
                &transform(),
                &field,
                &paths,
                &BTreeMap::new(),
                "ctx-1",
                ResolutionGrain::default()
            ),
            Err(DryRunRefusal::Interfering { .. })
        ));
    }
}
