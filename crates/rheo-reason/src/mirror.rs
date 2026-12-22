//! V26.8: Self-revising mirror (§15.13).
//!
//! Rheo's own `Transform` catalog, clause patterns, and admission rules are
//! revisable `Field` cells with explicit scope, omissions, horizon, and at most
//! `Inferred` tier (never `Observed`). Verified public/dogfood counterexamples
//! retract and re-enfold failing rules through one gate; self-generated output
//! is refused as self-echo and unverified witnesses cannot retract or promote.

use crate::complex::Tier;
use crate::field::{Cell, Field, Scope};
use crate::generator::Transform;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuleKind {
    Transform,
    ClausePattern,
    AdmissionRule,
}

impl RuleKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Transform => "transform",
            Self::ClausePattern => "clause_pattern",
            Self::AdmissionRule => "admission_rule",
        }
    }
}

/// One engine rule projected into the field mirror.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorRule {
    pub id: String,
    pub kind: RuleKind,
    pub transform: Option<Transform>,
    pub scope: Scope,
    pub omissions: Vec<String>,
    pub horizon: Option<String>,
    pub tier: Tier,
}

impl MirrorRule {
    pub fn transform_rule(id: impl Into<String>, transform: Transform) -> Self {
        Self {
            id: id.into(),
            kind: RuleKind::Transform,
            transform: Some(transform),
            scope: Scope {
                context: vec!["engine:mirror".to_string()],
                ..Scope::default()
            },
            omissions: Vec::new(),
            horizon: None,
            tier: Tier::Inferred,
        }
    }

    pub fn with_omissions(mut self, omissions: impl IntoIterator<Item = String>) -> Self {
        self.omissions = omissions.into_iter().collect();
        self
    }

    pub fn with_horizon(mut self, horizon: impl Into<String>) -> Self {
        self.horizon = Some(horizon.into());
        self
    }

    pub fn with_scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }

    pub fn cell(&self) -> Result<Cell, MirrorRefusal> {
        if self.tier != Tier::Inferred
            && self.tier != Tier::Hypothetical
            && self.tier != Tier::Hypothesized
        {
            return Err(MirrorRefusal::TierTooStrong {
                rule: self.id.clone(),
                tier: self.tier.label().to_string(),
            });
        }
        if self.id.trim().is_empty() {
            return Err(MirrorRefusal::MalformedRule {
                reason: "empty rule id".to_string(),
            });
        }
        let mut scope = self.scope.clone();
        if scope.context.is_empty() {
            scope.context.push("engine:mirror".to_string());
        }
        for omission in &self.omissions {
            let entry = format!("omission:{omission}");
            if !scope.exclusions.contains(&entry) {
                scope.exclusions.push(entry);
            }
        }
        if let Some(horizon) = &self.horizon {
            let entry = format!("horizon:{horizon}");
            if !scope.exclusions.contains(&entry) {
                scope.exclusions.push(entry);
            }
        }
        if scope.falsifier.is_none() {
            scope.falsifier = Some("verified counterexample".to_string());
        }
        let label = match &self.transform {
            Some(transform) => format!("{}:{}:{}", self.id, self.kind.label(), transform.id),
            None => format!("{}:{}", self.id, self.kind.label()),
        };
        Ok(Cell::new(
            vec![
                "engine".to_string(),
                "rule".to_string(),
                self.kind.label().to_string(),
                self.id.clone(),
            ],
            label,
        )
        .with_tier(self.tier)
        .with_scope(scope))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterexampleOrigin {
    Public,
    Dogfood,
    SelfGenerated,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedCounterexample {
    pub rule_id: String,
    pub origin: CounterexampleOrigin,
    pub witness: String,
    pub oracle_passed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MirrorRefusal {
    TierTooStrong { rule: String, tier: String },
    MalformedRule { reason: String },
    UnknownRule { rule: String },
    Unverified { rule: String },
    NoWitness { rule: String },
    SelfEcho { rule: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetractOutcome {
    pub rule: String,
    pub removed: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelfRevisingMirror {
    field: Field,
    rule_cells: BTreeMap<String, String>,
    retracted: BTreeSet<String>,
}

impl SelfRevisingMirror {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn field(&self) -> &Field {
        &self.field
    }

    pub fn retracted(&self) -> &BTreeSet<String> {
        &self.retracted
    }

    pub fn add_rule(&mut self, rule: MirrorRule) -> Result<String, MirrorRefusal> {
        let cell = rule.cell()?;
        let key = self.field.observe(cell);
        self.rule_cells.insert(rule.id.clone(), key.clone());
        self.retracted.remove(&rule.id);
        Ok(key)
    }

    fn verified_witness(&self, witness: &VerifiedCounterexample) -> Result<(), MirrorRefusal> {
        if witness.origin == CounterexampleOrigin::SelfGenerated {
            return Err(MirrorRefusal::SelfEcho {
                rule: witness.rule_id.clone(),
            });
        }
        if witness.witness.trim().is_empty() {
            return Err(MirrorRefusal::NoWitness {
                rule: witness.rule_id.clone(),
            });
        }
        if !witness.oracle_passed {
            return Err(MirrorRefusal::Unverified {
                rule: witness.rule_id.clone(),
            });
        }
        Ok(())
    }

    /// Retract the targeted rule and its dependents after one verified public
    /// or dogfood counterexample. Self-generated or unverified witnesses leave
    /// the rule untouched.
    pub fn retract_by_counterexample(
        &mut self,
        witness: &VerifiedCounterexample,
    ) -> Result<RetractOutcome, MirrorRefusal> {
        self.verified_witness(witness)?;
        let Some(key) = self.rule_cells.get(&witness.rule_id).cloned() else {
            return Err(MirrorRefusal::UnknownRule {
                rule: witness.rule_id.clone(),
            });
        };
        if self.field.get(&key).is_none() {
            return Err(MirrorRefusal::UnknownRule {
                rule: witness.rule_id.clone(),
            });
        }
        let removed = self
            .field
            .retract_cascade(&key, format!("counterexample:{}", witness.witness));
        self.retracted.insert(witness.rule_id.clone());
        Ok(RetractOutcome {
            rule: witness.rule_id.clone(),
            removed,
        })
    }

    /// Re-enfold a revised version of a rule through the same verified witness
    /// gate. Self-generated output cannot drive the revision.
    pub fn re_enfolds(
        &mut self,
        revision: MirrorRule,
        witness: &VerifiedCounterexample,
    ) -> Result<String, MirrorRefusal> {
        if revision.id != witness.rule_id {
            return Err(MirrorRefusal::NoWitness {
                rule: revision.id.clone(),
            });
        }
        self.verified_witness(witness)?;
        if !self.retracted.contains(&revision.id) && !self.rule_cells.contains_key(&revision.id) {
            return Err(MirrorRefusal::UnknownRule {
                rule: revision.id.clone(),
            });
        }
        self.add_rule(revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::{Transform, TransformOp};

    fn rule() -> MirrorRule {
        let transform = Transform::new(
            "renumber",
            TransformOp::IncrementMarker {
                marker: "#".to_string(),
                delta: 1,
            },
            ["engine".to_string()],
        );
        MirrorRule::transform_rule("engine.renumber", transform)
            .with_omissions(["prose wording".to_string()])
            .with_horizon("nested scopes")
    }

    fn witness(
        rule_id: &str,
        origin: CounterexampleOrigin,
        oracle_passed: bool,
    ) -> VerifiedCounterexample {
        VerifiedCounterexample {
            rule_id: rule_id.to_string(),
            origin,
            witness: "replay:public-case-42".to_string(),
            oracle_passed,
        }
    }

    #[test]
    fn engine_rules_project_with_scope_omissions_horizon_and_inferred_tier() {
        let mut mirror = SelfRevisingMirror::new();
        mirror.add_rule(rule()).unwrap();
        let (_, cell) = mirror.field().cells().next().unwrap();
        assert_eq!(cell.tier, Tier::Inferred);
        assert!(cell.scope.context.contains(&"engine:mirror".to_string()));
        assert!(
            cell.scope
                .exclusions
                .contains(&"omission:prose wording".to_string())
        );
        assert!(
            cell.scope
                .exclusions
                .contains(&"horizon:nested scopes".to_string())
        );
        assert!(cell.scope.falsifier.is_some());
        let mut too_strong = rule();
        too_strong.tier = Tier::Observed;
        assert!(matches!(
            mirror.add_rule(too_strong),
            Err(MirrorRefusal::TierTooStrong { .. })
        ));
    }

    #[test]
    fn verified_public_counterexample_retracts_and_re_enfolds_rule() {
        let mut mirror = SelfRevisingMirror::new();
        mirror.add_rule(rule()).unwrap();
        let before = mirror.field().len();
        let outcome = mirror
            .retract_by_counterexample(&witness(
                "engine.renumber",
                CounterexampleOrigin::Public,
                true,
            ))
            .unwrap();
        assert_eq!(outcome.rule, "engine.renumber");
        assert!(!outcome.removed.is_empty());
        assert!(mirror.field().len() < before);
        assert!(mirror.retracted().contains("engine.renumber"));

        let mut revised = rule().with_omissions(["nested scope".to_string()]);
        revised.tier = Tier::Inferred;
        let key = mirror
            .re_enfolds(
                revised,
                &witness("engine.renumber", CounterexampleOrigin::Dogfood, true),
            )
            .unwrap();
        assert!(mirror.field().get(&key).is_some());
    }

    #[test]
    fn unverified_or_self_generated_counterexamples_cannot_change_the_mirror() {
        let mut mirror = SelfRevisingMirror::new();
        mirror.add_rule(rule()).unwrap();
        let before = mirror.field().digest();
        for (origin, oracle) in [
            (CounterexampleOrigin::Public, false),
            (CounterexampleOrigin::SelfGenerated, true),
        ] {
            let result =
                mirror.retract_by_counterexample(&witness("engine.renumber", origin, oracle));
            assert!(result.is_err());
            assert_eq!(mirror.field().digest(), before);
        }
        let self_redo = mirror.re_enfolds(
            rule(),
            &witness("engine.renumber", CounterexampleOrigin::SelfGenerated, true),
        );
        assert!(matches!(self_redo, Err(MirrorRefusal::SelfEcho { .. })));
    }
}
