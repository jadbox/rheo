//! One append-only, content-addressed learning ledger shared by the shape
//! and domain models. Events are text-free; both models and reports are
//! projections over this chain.

use crate::domain::{ConflictReceipt, Retraction};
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
    Retract { retraction: Retraction },
    Projection {
        model: String,
        model_id: String,
        projection: serde_json::Value,
    },
    Unresolved {
        query_key: String,
        tokens: Vec<String>,
        reason: String,
        model_id: String,
    },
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
                LearningEvent::Retract { .. } => "retract",
                LearningEvent::Projection { .. } => "projection",
                LearningEvent::Unresolved { .. } => "unresolved",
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
        if let Some(folded) = self.fold_domain_model()?
            && folded.model_id != model.model_id
        {
            return Err(format!(
                "learning ledger: domain model `{}` disagrees with folded projection `{}`",
                model.model_id, folded.model_id
            ));
        }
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
        let retractions = self.retractions();
        for retraction in &model.retracted {
            if !retractions.contains(retraction) {
                return Err(format!(
                    "learning ledger: domain retraction `{}` is absent from ledger",
                    retraction.domain_id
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

    pub fn fold_domain_model(
        &self,
    ) -> Result<Option<crate::domain::DomainModel>, String> {
        let Some((model_id, projection)) = self.latest_projection("domain-model") else {
            return Ok(None);
        };
        let model: crate::domain::DomainModel = serde_json::from_value(projection.clone())
            .map_err(|error| format!("learning ledger: domain projection decode: {error}"))?;
        model.verify()?;
        if model.model_id != model_id {
            return Err("learning ledger: domain projection model_id mismatch".to_string());
        }
        Ok(Some(model))
    }

    pub fn fold_shape_model(
        &self,
    ) -> Result<Option<crate::model::ShapeModel>, String> {
        let Some((model_id, projection)) = self.latest_projection("shape-model") else {
            return Ok(None);
        };
        let model: crate::model::ShapeModel = serde_json::from_value(projection.clone())
            .map_err(|error| format!("learning ledger: shape projection decode: {error}"))?;
        model.verify()?;
        if model.model_id != model_id {
            return Err("learning ledger: shape projection model_id mismatch".to_string());
        }
        Ok(Some(model))
    }

    fn latest_projection(&self, model_name: &str) -> Option<(String, &serde_json::Value)> {
        self.events.iter().rev().find_map(|record| match &record.event {
            LearningEvent::Projection {
                model,
                model_id,
                projection,
            } if model == model_name => Some((model_id.clone(), projection)),
            _ => None,
        })
    }

    pub fn verify_shape_model_projection(
        &self,
        model: &crate::model::ShapeModel,
    ) -> Result<(), String> {
        if let Some(folded) = self.fold_shape_model()?
            && folded.model_id != model.model_id
        {
            return Err(format!(
                "learning ledger: shape model `{}` disagrees with folded projection `{}`",
                model.model_id, folded.model_id
            ));
        }
        Ok(())
    }

    pub fn retractions(&self) -> Vec<Retraction> {
        let mut out: Vec<Retraction> = self
            .events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Retract { retraction } => Some(retraction.clone()),
                _ => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    pub fn shape_hint_ablations_for(&self, key: &str, hash: &str) -> Vec<Ablation> {
        let prefix = format!("{key}:");
        let hash = format!("hash={hash};");
        let mut out: Vec<Ablation> = self
            .events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Ablation { ablation } => Some(ablation.clone()),
                _ => None,
            })
            .filter(|ablation| {
                matches!(
                    ablation.kind.as_str(),
                    "domain_claim_extraction" | "schema_routing"
                ) && ablation.target.starts_with(&prefix)
                    && ablation.witness.contains(&hash)
            })
            .collect();
        out.sort_by(|left, right| {
            (&left.kind, &left.target, &left.metric).cmp(&(
                &right.kind,
                &right.target,
                &right.metric,
            ))
        });
        out.dedup();
        out
    }

    pub fn unresolved_questions(&self) -> Vec<(String, Vec<String>, String, String)> {
        let mut out: Vec<(String, Vec<String>, String, String)> = self
            .events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Unresolved {
                    query_key,
                    tokens,
                    reason,
                    model_id,
                } => Some((
                    query_key.clone(),
                    tokens.clone(),
                    reason.clone(),
                    model_id.clone(),
                )),
                _ => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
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

pub fn record_unresolved(
    dir: &Path,
    query: &str,
    reason_code: &str,
    model_id: &str,
) -> Result<Option<String>, String> {
    let query_key = crate::finding::question_key(query);
    if query_key.is_empty() {
        return Ok(None);
    }
    let mut tokens: Vec<String> = query_key
        .split_whitespace()
        .filter(|token| token.len() >= 2)
        .map(str::to_string)
        .collect();
    tokens.sort();
    tokens.dedup();
    let mut ledger = load(dir)?.unwrap_or_default();
    let (event_id, added) = ledger.append_once(LearningEvent::Unresolved {
        query_key,
        tokens,
        reason: reason_code.to_string(),
        model_id: model_id.to_string(),
    });
    if added {
        save(dir, &ledger)?;
    }
    Ok(Some(event_id))
}

pub fn append_domain_projection(
    ledger: &mut LearningLedger,
    model: &crate::domain::DomainModel,
) -> Result<bool, String> {
    let projection = serde_json::to_value(model).map_err(|error| error.to_string())?;
    let (_, added) = ledger.append_once(LearningEvent::Projection {
        model: "domain-model".to_string(),
        model_id: model.model_id.clone(),
        projection,
    });
    Ok(added)
}

pub fn append_shape_projection(
    ledger: &mut LearningLedger,
    model: &crate::model::ShapeModel,
) -> Result<bool, String> {
    let projection = serde_json::to_value(model).map_err(|error| error.to_string())?;
    let (_, added) = ledger.append_once(LearningEvent::Projection {
        model: "shape-model".to_string(),
        model_id: model.model_id.clone(),
        projection,
    });
    Ok(added)
}

/// Repair a stale shape manifest after a ledger rebuild: migrate exchanges,
/// emit observations from manifest rows when their event ids are missing, and
/// project exchanges back from the chain.
pub fn repair_shape_manifest(
    dir: &Path,
    ledger: &mut LearningLedger,
) -> Result<bool, String> {
    let Some(mut manifest) = crate::model::load_manifest(dir)? else {
        return Ok(false);
    };
    let mut changed = false;
    for record in &manifest.exchanges {
        ledger.append_once(LearningEvent::Exchange {
            record: record.clone(),
        });
    }
    for (key, row) in &mut manifest.sources {
        let valid = row.ledger_event.as_deref().is_some_and(|event_id| {
            ledger.events.iter().any(|record| {
                record.id == event_id
                    && matches!(
                        &record.event,
                        LearningEvent::Observe { observe }
                            if observe.model == "shape-model"
                                && observe.source == *key
                                && observe.source_hash == row.hash
                    )
            })
        });
        if valid {
            continue;
        }
        let observe = ObserveEvent {
            model: "shape-model".to_string(),
            schema: "shape".to_string(),
            source: key.clone(),
            source_hash: row.hash.clone(),
            evidence: format!("shape_source:{}", row.hash),
            units: row.shapes,
            claims: 0,
            references: 0,
            held_out_blocks: 0,
            held_out_matched: 0,
            admitted: true,
        };
        let (event_id, _) = ledger.append_once(LearningEvent::Observe { observe });
        row.ledger_event = Some(event_id);
        changed = true;
    }
    let exchanges = ledger.exchanges(Some("shape-model"));
    if manifest.exchanges != exchanges {
        manifest.exchanges = exchanges;
        changed = true;
    }
    if let Some(model) = crate::model::load(dir)? {
        append_shape_projection(ledger, &model)?;
    }
    if changed {
        manifest.verify()?;
        let body = json_body(&manifest)?;
        learn::atomic_save(dir, crate::model::MANIFEST_FILE, &body)?;
    }
    Ok(changed)
}

/// Repair stale domain projections after a ledger rebuild: migrate exchanges,
/// clear stale source event ids so the next domain training re-observes them,
/// re-project exchanges, and ensure current conflict receipts are in the chain.
pub fn repair_domain_projection(
    dir: &Path,
    ledger: &mut LearningLedger,
) -> Result<bool, String> {
    let mut changed = false;
    if let Some(mut manifest) = crate::domain::load_domain_manifest(dir)? {
        for record in &manifest.exchanges {
            ledger.append_once(LearningEvent::Exchange {
                record: record.clone(),
            });
        }
        for (key, row) in &mut manifest.sources {
            if let Some(event_id) = row.ledger_event.as_deref() {
                let valid = ledger.events.iter().any(|record| {
                    record.id == event_id
                        && matches!(
                            &record.event,
                            LearningEvent::Observe { observe }
                                if observe.model == "domain-model"
                                    && observe.source == *key
                                    && observe.source_hash == row.hash
                        )
                });
                if !valid {
                    row.ledger_event = None;
                    changed = true;
                }
            }
        }
        let exchanges = ledger.exchanges(Some("domain-model"));
        if manifest.exchanges != exchanges {
            manifest.exchanges = exchanges;
            changed = true;
        }
        if changed {
            manifest.verify()?;
            let body = json_body(&manifest)?;
            learn::atomic_save(dir, crate::domain::DOMAIN_MANIFEST_FILE, &body)?;
        }
    }
    if let Some(model) = crate::domain::load_domain_model(dir)? {
        for receipt in &model.conflict_receipts {
            ledger.append_once(LearningEvent::Conflict {
                receipt: receipt.clone(),
            });
        }
        append_domain_projection(ledger, &model)?;
    }
    Ok(changed)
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
        LearningEvent::Retract { retraction } => {
            if retraction.domain_id.trim().is_empty()
                || retraction.reason.trim().is_empty()
                || retraction.receipt_id.trim().is_empty()
            {
                return Err("learning ledger: malformed retract event".to_string());
            }
        }
        LearningEvent::Projection {
            model,
            model_id,
            projection,
        } => {
            if model.trim().is_empty()
                || model_id.trim().is_empty()
                || !projection.is_object()
            {
                return Err("learning ledger: malformed projection event".to_string());
            }
        }
        LearningEvent::Unresolved {
            query_key,
            tokens,
            reason,
            model_id,
        } => {
            if query_key.trim().is_empty()
                || tokens.is_empty()
                || reason.trim().is_empty()
                || model_id.trim().is_empty()
            {
                return Err("learning ledger: malformed unresolved event".to_string());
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
    #[test]
    fn repair_rebuilds_shape_observation_and_clears_stale_domain_rows() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-ledger-repair-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let model = crate::model::ShapeModel::empty();
        let mut manifest = crate::model::ShapeManifest::default();
        manifest.sources.insert(
            "doc:one".to_string(),
            crate::model::TrainedSource {
                path: "one.md".to_string(),
                hash: "hash-one".to_string(),
                kind: "doc".to_string(),
                extractor: crate::model::MODEL_EXTRACTOR.to_string(),
                shapes: 2,
                ledger_event: Some("event_missing".to_string()),
            },
        );
        crate::model::save(&dir, &model, &manifest).unwrap();
        let mut domain_manifest = crate::domain::DomainManifest::default();
        domain_manifest.sources.insert(
            "doc:domain".to_string(),
            crate::domain::DomainTrainedSource {
                path: "domain.md".to_string(),
                hash: "hash-domain".to_string(),
                kind: "library".to_string(),
                extractor: crate::domain::DOMAIN_EXTRACTOR.to_string(),
                candidates: 1,
                promoted: 1,
                quarantined: 0,
                refused: 0,
                refused_causes: Default::default(),
                auto_admitted: 1,
                auto_quarantined: 0,
                auto_retracted: 0,
                covered_by: 0,
                quarantine_causes: Default::default(),
                status: "admitted".to_string(),
                held_out_checked: 1,
                held_out_matched: 1,
                ledger_event: Some("event_missing".to_string()),
            },
        );
        let body = json_body(&domain_manifest).unwrap();
        learn::atomic_save(&dir, crate::domain::DOMAIN_MANIFEST_FILE, &body).unwrap();
        let mut ledger = LearningLedger::default();
        repair_shape_manifest(&dir, &mut ledger).unwrap();
        repair_domain_projection(&dir, &mut ledger).unwrap();
        ledger.verify().unwrap();
        let repaired_shape = crate::model::load_manifest(&dir).unwrap().unwrap();
        repaired_shape.verify().unwrap();
        ledger.verify_shape_projection(&repaired_shape).unwrap();
        assert!(repaired_shape.sources["doc:one"].ledger_event.is_some());
        assert_eq!(
            ledger
                .observations(Some("shape-model"))
                .iter()
                .filter(|observe| observe.source == "doc:one")
                .count(),
            1
        );
        let repaired_domain = crate::domain::load_domain_manifest(&dir).unwrap().unwrap();
        repaired_domain.verify().unwrap();
        assert!(repaired_domain.sources["doc:domain"].ledger_event.is_none());
        ledger
            .verify_domain_projection(&crate::domain::DomainModel::empty(), &repaired_domain)
            .unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

}
