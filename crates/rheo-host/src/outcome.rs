//! One outcome loop across answers, document edits, and code changes.
//!
//! Every act records an `OutcomeRecord` in the same append-only movement
//! ledger: its active forms/connectors, witness, changed artifacts, and any
//! revision targets. A failed outcome whose witness falsifies a named form
//! re-enfolds that failure as `Feedback`, so later snapshots retract the form
//! and its dependents without a second store or a manual sync hook.

use crate::form_model::CompiledModelSnapshot;
use crate::ledger::{self, LearningEvent, OutcomeRecord};
use rheo_reason::form_spec::FormParticipation;
use rheo_reason::higher_form::form_key;
use serde_json::{Value, json};
use std::path::Path;

pub const OUTCOME_SCHEMA: &str = "rheo-outcome/v1";

#[derive(Clone, Debug)]
pub struct OutcomeDraft {
    pub act: String,
    pub request: String,
    pub status: String,
    pub witness: String,
    pub active_forms: Vec<String>,
    pub active_keys: Vec<(String, String)>,
    pub connectors: Vec<String>,
    pub artifacts: Vec<String>,
    pub revision_targets: Vec<String>,
    pub plan_digest: Option<String>,
    pub steps: Vec<String>,
}

impl OutcomeDraft {
    pub fn new(
        act: impl Into<String>,
        request: impl Into<String>,
        status: impl Into<String>,
        witness: impl Into<String>,
    ) -> Self {
        Self {
            act: act.into(),
            request: request.into(),
            status: status.into(),
            witness: witness.into(),
            active_forms: Vec::new(),
            active_keys: Vec::new(),
            connectors: Vec::new(),
            artifacts: Vec::new(),
            revision_targets: Vec::new(),
            plan_digest: None,
            steps: Vec::new(),
        }
    }

    pub fn with_participation(mut self, participation: &FormParticipation) -> Self {
        self.active_forms = participation.active.clone();
        self.active_keys = participation.active_keys.clone();
        self
    }

    pub fn with_forms(mut self, forms: Vec<String>) -> Self {
        self.active_forms = forms;
        self
    }

    pub fn with_connectors(mut self, connectors: Vec<String>) -> Self {
        self.connectors = connectors;
        self
    }

    pub fn with_artifacts(mut self, artifacts: Vec<String>) -> Self {
        self.artifacts = artifacts;
        self
    }

    pub fn with_revision_targets(mut self, targets: Vec<String>) -> Self {
        self.revision_targets = targets;
        self
    }

    pub fn with_plan_digest(mut self, digest: impl Into<String>) -> Self {
        self.plan_digest = Some(digest.into());
        self
    }

    pub fn with_steps(mut self, steps: Vec<String>) -> Self {
        self.steps = steps;
        self
    }

    pub fn record(self, snapshot: Option<&CompiledModelSnapshot>) -> OutcomeRecord {
        let mut active_forms = sorted_unique(self.active_forms);
        let mut active_keys = sorted_unique_pairs(self.active_keys);
        if let Some(snapshot) = snapshot {
            if active_forms.is_empty() {
                active_forms = Vec::new();
            }
            let known: Vec<(String, String)> = active_forms
                .iter()
                .filter_map(|id| {
                    snapshot
                        .compiled
                        .catalog
                        .find(id)
                        .map(|form| (id.clone(), form_key(form).0))
                })
                .collect();
            if active_keys.is_empty() {
                active_keys = known;
            } else {
                active_keys.retain(|(id, _)| active_forms.contains(id));
            }
        }
        OutcomeRecord {
            act: self.act.trim().to_string(),
            request_key: request_key(&self.act, &self.request),
            status: self.status.trim().to_string(),
            witness: self.witness.trim().to_string(),
            snapshot_digest: snapshot.map(|snapshot| snapshot.snapshot_digest.clone()),
            holomovement_digest: snapshot.map(|snapshot| snapshot.holomovement_digest.clone()),
            active_forms,
            active_keys,
            connectors: sorted_unique(self.connectors),
            artifacts: sorted_unique(self.artifacts),
            revision_targets: sorted_unique(self.revision_targets),
            plan_digest: self
                .plan_digest
                .map(|digest| digest.trim().to_string())
                .filter(|digest| !digest.is_empty()),
            steps: sorted_unique(self.steps),
        }
    }
}

pub fn request_key(act: &str, request: &str) -> String {
    format!(
        "outcome:{}",
        crate::learn::short_digest(&format!("{}|{}", act.trim(), request.trim()))
    )
}

fn sorted_unique(items: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = items
        .into_iter()
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();
    out.sort();
    out.dedup();
    out
}

fn sorted_unique_pairs(items: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = items
        .into_iter()
        .map(|(form, key)| (form.trim().to_string(), key.trim().to_string()))
        .filter(|(form, key)| !form.is_empty() && !key.is_empty())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Append one outcome to the model ledger when that ledger exists. Nothing is
/// created for a model directory without a ledger. Revision targets are
/// re-enfolded as `Feedback` through the same ledger; repeated recording is
/// idempotent.
pub fn record_outcome(
    explicit_model: Option<&Path>,
    draft: OutcomeDraft,
) -> Result<Option<String>, String> {
    if ledger::movement_child() {
        return Ok(None);
    }
    let Ok(dir) = crate::model::model_dir(explicit_model) else {
        return Ok(None);
    };
    if !ledger::ledger_path(&dir).exists() {
        return Ok(None);
    }
    let mut ledger_model = ledger::load(&dir)?.unwrap_or_default();
    let needs_snapshot = !draft.active_forms.is_empty()
        || !draft.active_keys.is_empty()
        || !draft.connectors.is_empty()
        || !draft.revision_targets.is_empty();
    let snapshot = if needs_snapshot {
        crate::form_model::load_snapshot(Some(&dir)).ok()
    } else {
        None
    };
    let record = draft.record(snapshot.as_ref());
    if let Some(existing) = ledger_model.events.iter().find(|entry| {
        matches!(
            &entry.event,
            LearningEvent::Outcome { outcome }
                if outcome.act == record.act
                    && outcome.request_key == record.request_key
                    && outcome.status == record.status
                    && outcome.witness == record.witness
                    && outcome.plan_digest == record.plan_digest
                    && outcome.steps == record.steps
        )
    }) {
        return Ok(Some(existing.id.clone()));
    }
    let (event_id, mut dirty) = ledger_model.append_once(LearningEvent::Outcome {
        outcome: record.clone(),
    });
    if !record.revision_targets.is_empty()
        && let Some(snapshot) = &snapshot
    {
        let mut graph =
            rheo_reason::holomovement::FormGraph::from_catalog(&snapshot.compiled.catalog);
        for target in &record.revision_targets {
            let removed: Vec<String> = graph.retract(target).into_iter().collect();
            if removed.is_empty() {
                continue;
            }
            let (_, feedback_added) = ledger_model.append_once(LearningEvent::Feedback {
                feedback: ledger::FeedbackRecord {
                    target: target.clone(),
                    outcome: record.status.clone(),
                    witness: record.witness.clone(),
                    removed,
                },
            });
            let (_, ablation_added) = ledger_model.append_once(LearningEvent::Ablation {
                ablation: crate::explore::Ablation {
                    kind: "form_utility".to_string(),
                    target: target.clone(),
                    metric: "causal_ablation".to_string(),
                    on: 0,
                    off: 0,
                    delta: -1,
                    held_out_checked: 0,
                    held_out_matched: 0,
                    verdict: "decay".to_string(),
                    witness: record.witness.clone(),
                },
            });
            dirty |= feedback_added || ablation_added;
        }
    }
    if dirty {
        ledger::save_verified(&dir, &ledger_model)?;
    }
    Ok(Some(event_id))
}

/// JSON receipt for an outcome event, suitable for attaching to an answer,
/// change receipt, or movement report.
pub fn outcome_json(event_id: Option<&str>, record: &OutcomeRecord) -> Value {
    let mut value = serde_json::to_value(record).unwrap_or_else(|_| json!({}));
    if let Some(object) = value.as_object_mut() {
        object.insert("schema".to_string(), json!(OUTCOME_SCHEMA));
        object.insert("event_id".to_string(), json!(event_id));
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form_model;

    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo-outcome-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn outcomes_replay_idempotently_and_surface_in_movement() {
        let dir = scratch("idempotent");
        ledger::save(&dir, &ledger::LearningLedger::default()).unwrap();
        let draft = OutcomeDraft::new(
            "answer",
            "what is ownership in Rust?",
            "verified",
            "envelope:abc123",
        )
        .with_forms(vec!["game_loop".to_string()])
        .with_artifacts(vec!["row:answer".to_string()]);
        let first = record_outcome(Some(&dir), draft.clone()).unwrap().unwrap();
        let second = record_outcome(Some(&dir), draft).unwrap().unwrap();
        assert_eq!(first, second);
        let ledger_model = ledger::load(&dir).unwrap().unwrap();
        assert_eq!(ledger_model.outcomes().len(), 1);
        assert_eq!(ledger_model.event_kinds().get("outcome"), Some(&1));
        let outcome = &ledger_model.outcomes()[0];
        assert!(outcome.snapshot_digest.is_some());
        assert!(outcome.holomovement_digest.is_some());
        assert_eq!(outcome.active_forms, vec!["game_loop"]);
        assert!(
            outcome
                .active_keys
                .iter()
                .any(|(form, key)| form == "game_loop" && !key.is_empty()),
            "{:?}",
            outcome.active_keys
        );
        let snapshot = form_model::load_snapshot(Some(&dir)).unwrap();
        let report = crate::form_movement::movement_report(&snapshot).unwrap();
        assert_eq!(report.outcomes, 1);
        assert_eq!(report.outcomes_by_act.get("answer"), Some(&1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_outcome_re_envelops_feedback_and_retracts_dependents() {
        let dir = scratch("feedback");
        ledger::save(&dir, &ledger::LearningLedger::default()).unwrap();
        let before = form_model::load_snapshot(Some(&dir)).unwrap();
        let form = before
            .compiled
            .catalog
            .find("game_loop")
            .expect("builtin form")
            .id
            .clone();
        let draft = OutcomeDraft::new(
            "generate",
            "generate a maze",
            "restored",
            "oracle:test_plan_failed",
        )
        .with_forms(vec![form.clone()])
        .with_revision_targets(vec![form]);
        record_outcome(Some(&dir), draft).unwrap();
        let ledger_model = ledger::load(&dir).unwrap().unwrap();
        assert_eq!(ledger_model.outcomes().len(), 1);
        assert_eq!(ledger_model.feedback().len(), 1);
        assert!(
            ledger_model.feedback()[0]
                .removed
                .iter()
                .any(|id| id == "game_loop")
        );
        assert!(
            ledger_model.feedback()[0]
                .removed
                .iter()
                .any(|id| id == "maze")
        );
        let after = form_model::load_snapshot(Some(&dir)).unwrap();
        assert!(after.compiled.catalog.find("game_loop").is_none());
        assert!(after.compiled.catalog.find("maze").is_none());
        assert!(ledger_model.decayed_forms().contains("game_loop"));
        assert!(ledger_model.form_utility("game_loop").decayed);
        assert_ne!(before.snapshot_digest, after.snapshot_digest);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
