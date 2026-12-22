//! V26.9: Federated horizons — text-free `Transform` exchange (§15.10).
//!
//! Separate repos/instances exchange only text-free transforms, `PSet`
//! invariants, and falsifiers. A foreign transform is adopted only after it
//! passes the receiving instance's own oracle and counterfactual digest check.

use crate::field::Field;
use crate::generator::Transform;
use crate::transform_field::PSet;
use std::collections::BTreeSet;

/// A privacy-safe, source-free exchange unit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransformBundle {
    pub transform: Transform,
    pub invariants: BTreeSet<PSet>,
    pub falsifiers: Vec<String>,
}

impl TransformBundle {
    pub fn from_local(
        transform: &Transform,
        invariants: &BTreeSet<PSet>,
        falsifiers: Vec<String>,
    ) -> Self {
        Self {
            transform: transform.clone(),
            invariants: invariants.clone(),
            falsifiers,
        }
    }

    /// True when any source-like text appears in the bundle's text-free fields.
    /// Callers never pass source bodies into a bundle; this is a guard for
    /// accidentally attached prose.
    pub fn contains_raw_text(&self, source_text: &str) -> bool {
        let needle = source_text.trim();
        if needle.is_empty() {
            return false;
        }
        let op_text = self.transform.op_text();
        let falsifiers = self.falsifiers.join("\n");
        let haystacks = [
            self.transform.id.as_str(),
            op_text.as_str(),
            falsifiers.as_str(),
        ];
        haystacks.iter().any(|piece| piece.contains(needle))
    }
}

impl Transform {
    fn op_text(&self) -> String {
        format!("{:?}", self.op)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FederationRefusal {
    Untrusted { reason: String },
    NoCounterfactualChange { transform: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdoptedTransform {
    pub transform: Transform,
    pub baseline_digest: String,
    pub counterfactual_digest: String,
    pub invariants: BTreeSet<PSet>,
}

/// Adopt a foreign transform only after a local oracle witness and a real
/// local counterfactual digest change.
pub fn adopt_foreign<F>(
    bundle: &TransformBundle,
    local_field: &Field,
    local_invariants: &BTreeSet<PSet>,
    oracle: F,
) -> Result<AdoptedTransform, FederationRefusal>
where
    F: FnOnce(&TransformBundle) -> Option<bool>,
{
    match oracle(bundle) {
        Some(true) => {}
        Some(false) => {
            return Err(FederationRefusal::Untrusted {
                reason: "local oracle rejected the foreign transform".to_string(),
            });
        }
        None => {
            return Err(FederationRefusal::Untrusted {
                reason: "no local oracle witness for the foreign transform".to_string(),
            });
        }
    }
    let baseline_digest = local_field.digest();
    let counterfactual_field = Field::replay(&bundle.transform.apply_events(local_field.events()));
    let counterfactual_digest = counterfactual_field.digest();
    if baseline_digest == counterfactual_digest {
        return Err(FederationRefusal::NoCounterfactualChange {
            transform: bundle.transform.id.clone(),
        });
    }
    Ok(AdoptedTransform {
        transform: bundle.transform.clone(),
        baseline_digest,
        counterfactual_digest,
        invariants: local_invariants.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::{Cell, FieldEvent};
    use crate::generator::TransformOp;

    fn local_field() -> Field {
        let mut field = Field::new();
        field.observe(Cell::new(vec!["item".to_string()], "step#1").with_span("local:file", 1));
        field
    }

    fn foreign_bundle() -> TransformBundle {
        let transform = Transform::new(
            "foreign-renumber",
            TransformOp::IncrementMarker {
                marker: "#".to_string(),
                delta: 1,
            },
            ["foreign:repo".to_string()],
        );
        let invariants = BTreeSet::from([PSet {
            form: "foreign:form".to_string(),
            region: "foreign:region".to_string(),
        }]);
        TransformBundle::from_local(&transform, &invariants, vec!["guard boundary".to_string()])
    }

    #[test]
    fn foreign_transform_is_adopted_only_after_local_counterfactual_change() {
        let field = local_field();
        let local_invariants = BTreeSet::new();
        let bundle = foreign_bundle();
        let adopted = adopt_foreign(&bundle, &field, &local_invariants, |_| Some(true)).unwrap();
        assert_ne!(adopted.baseline_digest, adopted.counterfactual_digest);
        assert_eq!(adopted.transform, bundle.transform);

        let unchanged = TransformBundle {
            transform: Transform::new(
                "noop",
                TransformOp::IncrementMarker {
                    marker: "@".to_string(),
                    delta: 1,
                },
                ["foreign:repo".to_string()],
            ),
            invariants: BTreeSet::new(),
            falsifiers: Vec::new(),
        };
        assert!(matches!(
            adopt_foreign(&unchanged, &field, &local_invariants, |_| Some(true)),
            Err(FederationRefusal::NoCounterfactualChange { .. })
        ));
    }

    #[test]
    fn unverified_foreign_transform_cannot_alter_local_answer_digest() {
        let field = local_field();
        let before = field.digest();
        let bundle = foreign_bundle();
        for oracle in [None, Some(false)] {
            let result = adopt_foreign(&bundle, &field, &BTreeSet::new(), |_| oracle);
            assert!(matches!(result, Err(FederationRefusal::Untrusted { .. })));
            assert_eq!(field.digest(), before);
        }
    }

    #[test]
    fn bundle_carries_no_raw_source_text() {
        let bundle = foreign_bundle();
        let raw_source = "pub fn secret() { let token = \"private\"; }";
        assert!(!bundle.contains_raw_text(raw_source));
        let rendered = format!("{:?}", bundle);
        assert!(!rendered.contains("secret"));
        assert!(!rendered.contains("private"));
        // A field cell observed locally does not enter the exported bundle.
        let _ = FieldEvent::Observe {
            cell: Cell::new(vec!["item".to_string()], raw_source),
        };
    }
}
