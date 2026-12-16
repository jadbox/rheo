//! One append-only, content-addressed learning ledger shared by the shape
//! and domain models. Events are text-free; both models and reports are
//! projections over this chain.

use crate::domain::ConflictReceipt;
use crate::explore::{
    Ablation, ExchangeRecord, Hypothesis, HypothesisDecision,
};
use crate::learn::{
    self, canonical_json, json_body, load_json, short_digest,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const LEDGER_FILE: &str = "learning-ledger.rheom";
pub const LEDGER_SEMANTICS: &str = "rheo-learning-ledger/v1";
pub const LEDGER_ROOT: &str = "ledger_root";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObserveEvent {
    pub model: String,
    pub schema: String,
    pub source: String,
    pub source_hash: String,
    pub evidence: String,
    pub units: usize,
    pub claims: usize,
    pub references: usize,
    pub held_out_blocks: usize,
    pub held_out_matched: usize,
    pub admitted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LearningEvent {
    Observe { observe: ObserveEvent },
    Propose { hypothesis: Hypothesis },
    Judge { decision: HypothesisDecision },
    Conflict { receipt: ConflictReceipt },
    Exchange { record: ExchangeRecord },
    Ablation { ablation: Ablation },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerRecord {
    pub id: String,
    pub parent: String,
    pub event: LearningEvent,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearningLedger {
    pub semantics: String,
    pub root: String,
    #[serde(default)]
    pub events: Vec<LedgerRecord>,
    pub ledger_id: String,
}

impl Default for LearningLedger {
    fn default() -> Self {
        let mut ledger = Self {
            semantics: LEDGER_SEMANTICS.to_string(),
            root: LEDGER_ROOT.to_string(),
            events: Vec::new(),
            ledger_id: String::new(),
        };
        ledger.ledger_id = ledger.compute_id();
        ledger
    }
}

pub fn ledger_path(dir: &Path) -> PathBuf {
    dir.join(LEDGER_FILE)
}

pub fn load(dir: &Path) -> Result<Option<LearningLedger>, String> {
    let Some(ledger) = load_json::<LearningLedger>(&ledger_path(dir))? else {
        return Ok(None);
    };
    ledger.verify()?;
    Ok(Some(ledger))
}

pub fn save(dir: &Path, ledger: &LearningLedger) -> Result<(), String> {
    ledger.verify()?;
    let body = json_body(ledger)?;
    learn::atomic_save(dir, LEDGER_FILE, &body)
}

pub fn remove(dir: &Path) -> Result<(), String> {
    let path = ledger_path(dir);
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

impl LearningLedger {
    pub fn event_id(parent: &str, event: &LearningEvent) -> Result<String, String> {
        let payload = serde_json::to_value(event).map_err(|error| error.to_string())?;
        Ok(format!(
            "event_{}",
            short_digest(&canonical_json(&json!({
                "parent": parent,
                "event": payload,
            })))
        ))
    }

    pub fn compute_id(&self) -> String {
        format!(
            "ledger_{}",
            short_digest(&canonical_json(&json!({
                "semantics": self.semantics,
                "root": self.root,
                "events": self.events,
            })))
        )
    }

    fn tail(&self) -> &str {
        self.events
            .last()
            .map(|record| record.id.as_str())
            .unwrap_or(self.root.as_str())
    }

    pub fn append(&mut self, event: LearningEvent) -> String {
        let parent = self.tail().to_string();
        let id = Self::event_id(&parent, &event).expect("event serializes");
        self.events.push(LedgerRecord {
            id: id.clone(),
            parent,
            event,
        });
        self.ledger_id = self.compute_id();
        id
    }

    /// Append only when the same event payload is not already in the chain.
    /// This keeps repeated or cached training runs idempotent while preserving
    /// the parent chain.
    pub fn append_once(&mut self, event: LearningEvent) -> (String, bool) {
        if let Some(existing) = self.events.iter().find(|record| record.event == event) {
            return (existing.id.clone(), false);
        }
        let id = self.append(event);
        (id, true)
    }

    pub fn verify(&self) -> Result<(), String> {
        if self.semantics != LEDGER_SEMANTICS {
            return Err(format!(
                "learning ledger: unsupported semantics `{}` (expected `{LEDGER_SEMANTICS}`)",
                self.semantics
            ));
        }
        if self.root != LEDGER_ROOT {
            return Err(format!(
                "learning ledger: unknown root `{}` (expected `{LEDGER_ROOT}`)",
                self.root
            ));
        }
        if self.ledger_id != self.compute_id() {
            return Err("learning ledger: ledger_id hash mismatch".to_string());
        }
        let mut parent = self.root.as_str();
        let mut seen = BTreeSet::new();
        for record in &self.events {
            if record.parent != parent {
                return Err(format!(
                    "learning ledger: event `{}` parent `{}` does not match chain tail `{parent}`",
                    record.id, record.parent
                ));
            }
            let expected = Self::event_id(&record.parent, &record.event)?;
            if record.id != expected {
                return Err(format!(
                    "learning ledger: event `{}` hash mismatch (expected `{expected}`)",
                    record.id
                ));
            }
            if !seen.insert(record.id.as_str()) {
                return Err(format!("learning ledger: duplicate event `{}`", record.id));
            }
            verify_event(&record.event)?;
            parent = record.id.as_str();
        }
        Ok(())
    }

    pub fn event_kinds(&self) -> std::collections::BTreeMap<String, usize> {
        let mut counts = std::collections::BTreeMap::new();
        for record in &self.events {
            let kind = match &record.event {
                LearningEvent::Observe { .. } => "observe",
                LearningEvent::Propose { .. } => "propose",
                LearningEvent::Judge { .. } => "judge",
                LearningEvent::Conflict { .. } => "conflict",
                LearningEvent::Exchange { .. } => "exchange",
                LearningEvent::Ablation { .. } => "ablation",
            };
            *counts.entry(kind.to_string()).or_default() += 1;
        }
        counts
    }

    pub fn exchanges(&self, student: Option<&str>) -> Vec<ExchangeRecord> {
        let mut out: Vec<ExchangeRecord> = self
            .events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Exchange { record } => Some(record.clone()),
                _ => None,
            })
            .filter(|record| student.is_none_or(|student| record.student == student))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    pub fn conflict_receipts(&self) -> Vec<ConflictReceipt> {
        let mut out: Vec<ConflictReceipt> = self
            .events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Conflict { receipt } => Some(receipt.clone()),
                _ => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    pub fn observations(&self, model: Option<&str>) -> Vec<ObserveEvent> {
        self.events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Observe { observe } => Some(observe.clone()),
                _ => None,
            })
            .filter(|observe| model.is_none_or(|model| observe.model == model))
            .collect()
    }

    pub fn verify_domain_projection(
        &self,
        model: &crate::domain::DomainModel,
        manifest: &crate::domain::DomainManifest,
    ) -> Result<(), String> {
        if manifest.exchanges != self.exchanges(Some("domain-model")) {
            return Err("learning ledger: domain manifest exchanges disagree with ledger".to_string());
        }
        for (key, row) in &manifest.sources {
            let Some(event_id) = row.ledger_event.as_deref() else {
                continue;
            };
            let record = self
                .events
                .iter()
                .find(|record| record.id == event_id)
                .ok_or_else(|| {
                    format!("learning ledger: domain source `{key}` names missing observation `{event_id}`")
                })?;
            match &record.event {
                LearningEvent::Observe { observe }
                    if observe.model == "domain-model"
                        && observe.source == *key
                        && observe.source_hash == row.hash => {}
                _ => {
                    return Err(format!(
                        "learning ledger: domain source `{key}` observation does not match its manifest row"
                    ));
                }
            }
        }
        let recorded = self.conflict_receipts();
        for receipt in &model.conflict_receipts {
            if !recorded.contains(receipt) {
                return Err(format!(
                    "learning ledger: domain model conflict `{}` is absent from ledger",
                    receipt.subject
                ));
            }
        }
        Ok(())
    }

    pub fn verify_shape_projection(
        &self,
        manifest: &crate::model::ShapeManifest,
    ) -> Result<(), String> {
        if manifest.exchanges != self.exchanges(Some("shape-model")) {
            return Err("learning ledger: shape manifest exchanges disagree with ledger".to_string());
        }
        for (key, row) in &manifest.sources {
            let Some(event_id) = row.ledger_event.as_deref() else {
                continue;
            };
            let record = self
                .events
                .iter()
                .find(|record| record.id == event_id)
                .ok_or_else(|| {
                    format!("learning ledger: shape source `{key}` names missing observation `{event_id}`")
                })?;
            match &record.event {
                LearningEvent::Observe { observe }
                    if observe.model == "shape-model"
                        && observe.source == *key
                        && observe.source_hash == row.hash => {}
                _ => {
                    return Err(format!(
                        "learning ledger: shape source `{key}` observation does not match its manifest row"
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn ablate(&self) -> Vec<Ablation> {
        self.events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Ablation { ablation } => Some(ablation.clone()),
                _ => None,
            })
            .collect()
    }
}

fn verify_event(event: &LearningEvent) -> Result<(), String> {
    match event {
        LearningEvent::Observe { observe } => {
            if observe.model.trim().is_empty()
                || observe.source.trim().is_empty()
                || observe.source_hash.trim().is_empty()
                || observe.evidence.trim().is_empty()
                || observe.schema.trim().is_empty()
            {
                return Err("learning ledger: malformed observe event".to_string());
            }
        }
        LearningEvent::Propose { hypothesis } => {
            if hypothesis.id.trim().is_empty()
                || hypothesis.source.trim().is_empty()
                || hypothesis.name.trim().is_empty()
                || hypothesis.kind.trim().is_empty()
                || hypothesis.role.trim().is_empty()
                || hypothesis.locator.trim().is_empty()
            {
                return Err("learning ledger: malformed propose event".to_string());
            }
        }
        LearningEvent::Judge { decision } => {
            if decision.id.trim().is_empty()
                || decision.source.trim().is_empty()
                || decision.name.trim().is_empty()
                || decision.kind.trim().is_empty()
                || decision.status.trim().is_empty()
            {
                return Err("learning ledger: malformed judge event".to_string());
            }
        }
        LearningEvent::Conflict { receipt } => {
            if receipt.id.trim().is_empty()
                || receipt.kind.trim().is_empty()
                || receipt.subject.trim().is_empty()
                || receipt.witness.trim().is_empty()
                || receipt.action.trim().is_empty()
            {
                return Err("learning ledger: malformed conflict event".to_string());
            }
        }
        LearningEvent::Exchange { record } => record.verify()?,
        LearningEvent::Ablation { ablation } => {
            if ablation.kind.trim().is_empty()
                || ablation.target.trim().is_empty()
                || ablation.metric.trim().is_empty()
                || ablation.verdict.trim().is_empty()
            {
                return Err("learning ledger: malformed ablation event".to_string());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observe(name: &str) -> LearningEvent {
        LearningEvent::Observe {
            observe: ObserveEvent {
                model: "domain-model".to_string(),
                schema: "logic".to_string(),
                source: name.to_string(),
                source_hash: format!("hash-{name}"),
                evidence: format!("evidence_{name}"),
                units: 1,
                claims: 1,
                references: 0,
                held_out_blocks: 1,
                held_out_matched: 1,
                admitted: true,
            },
        }
    }

    #[test]
    fn ledger_chain_is_content_addressed_and_tamper_evident() {
        let mut ledger = LearningLedger::default();
        let first = ledger.append(observe("a"));
        let second = ledger.append(observe("b"));
        ledger.verify().unwrap();
        assert!(first.starts_with("event_"));
        assert!(second.starts_with("event_"));
        assert_eq!(ledger.events[0].parent, LEDGER_ROOT);
        assert_eq!(ledger.events[1].parent, first);
        let mut reordered = ledger.clone();
        reordered.events.swap(0, 1);
        assert!(reordered.verify().is_err());
        let mut dropped = ledger.clone();
        dropped.events.remove(0);
        dropped.ledger_id = dropped.compute_id();
        assert!(dropped.verify().is_err());
        let mut tampered = ledger.clone();
        if let LearningEvent::Observe { observe } = &mut tampered.events[0].event {
            observe.source = "changed".to_string();
        }
        tampered.ledger_id = tampered.compute_id();
        assert!(tampered.verify().is_err());
        assert_eq!(ledger.event_kinds()["observe"], 2);
    }

    #[test]
    fn fresh_equal_ledgers_have_equal_ids_and_append_once_is_idempotent() {
        let mut first = LearningLedger::default();
        let mut second = LearningLedger::default();
        let (first_id, added) = first.append_once(observe("a"));
        assert!(added);
        let (again, added) = first.append_once(observe("a"));
        assert_eq!(again, first_id);
        assert!(!added);
        second.append_once(observe("a"));
        assert_eq!(first.ledger_id, second.ledger_id);
        assert_eq!(first.events.len(), 1);
    }

    #[test]
    fn ledger_projects_exchanges_and_conflicts() {
        let mut ledger = LearningLedger::default();
        let record = ExchangeRecord::new(
            "shape-model",
            "domain-model",
            "model_a",
            "shape_hints_to_domain",
            "schema_projections.shape_forms",
            2,
            "witness",
            vec!["doc:a".to_string()],
            true,
            true,
        );
        ledger.append(LearningEvent::Exchange {
            record: record.clone(),
        });
        assert_eq!(ledger.exchanges(Some("domain-model")), vec![record.clone()]);
        assert!(ledger.exchanges(Some("shape-model")).is_empty());
        let receipt = ConflictReceipt {
            id: "conflict_test".to_string(),
            kind: "term_kind_conflict".to_string(),
            subject: "function".to_string(),
            witness: "kinds".to_string(),
            action: "record".to_string(),
            domains: Vec::new(),
            candidates: Vec::new(),
            spans: Vec::new(),
        };
        ledger.append(LearningEvent::Conflict { receipt: receipt.clone() });
        assert_eq!(ledger.conflict_receipts(), vec![receipt]);
    }

    #[test]
    fn ledger_round_trips_atomically() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-ledger-roundtrip-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut ledger = LearningLedger::default();
        ledger.append(observe("a"));
        save(&dir, &ledger).unwrap();
        let loaded = load(&dir).unwrap().unwrap();
        assert_eq!(loaded, ledger);
        remove(&dir).unwrap();
        assert!(load(&dir).unwrap().is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
