//! One append-only, content-addressed learning ledger shared by the shape
//! and domain models. Events are text-free; both models and reports are
//! projections over this chain.

use crate::domain::{ConflictReceipt, Retraction};
use crate::explore::{Ablation, ExchangeRecord, Hypothesis, HypothesisDecision};
use crate::learn::{self, canonical_json, json_body, load_json, short_digest};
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

impl LearningEvent {
    /// Scope of one ledger event. A party-tagged query is session-scoped and
    /// is refused by the shared ledger gate.
    pub fn scope(&self) -> crate::privacy::Scope {
        match self {
            Self::Query { participation } => participation
                .party
                .as_deref()
                .map(crate::privacy::Scope::session)
                .unwrap_or(crate::privacy::Scope::Shared),
            Self::Observe { .. } | Self::Distinction { .. } => crate::privacy::Scope::Public,
            _ => crate::privacy::Scope::Shared,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LearningEvent {
    Observe {
        observe: ObserveEvent,
    },
    Propose {
        hypothesis: Hypothesis,
    },
    Judge {
        decision: HypothesisDecision,
    },
    Conflict {
        receipt: ConflictReceipt,
    },
    Exchange {
        record: ExchangeRecord,
    },
    Ablation {
        ablation: Ablation,
    },
    Retract {
        retraction: Retraction,
    },
    Projection {
        model: String,
        model_id: String,
        projection: serde_json::Value,
    },
    Field {
        event: serde_json::Value,
    },
    Unresolved {
        query_key: String,
        tokens: Vec<String>,
        reason: String,
        model_id: String,
    },
    Query {
        participation: QueryParticipation,
    },
    Feedback {
        feedback: FeedbackRecord,
    },
    Outcome {
        outcome: OutcomeRecord,
    },
    Distinction {
        distinction: DistinctionRecord,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryLatent {
    pub id: String,
    pub cause: String,
}

/// One observed query/participation event in the same holomovement ledger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueryParticipation {
    pub query_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party: Option<String>,
    pub demand_slots: Vec<String>,
    pub demand_effects: Vec<String>,
    pub demand_phases: Vec<String>,
    pub active: Vec<String>,
    #[serde(default)]
    pub active_keys: Vec<(String, String)>,
    pub latent: Vec<QueryLatent>,
    pub rejected_conflicts: Vec<String>,
    pub falsifiers: Vec<(String, String)>,
    pub refusal: Option<String>,
}

impl QueryParticipation {
    pub fn from_participation(
        query_key: impl Into<String>,
        participation: &rheo_reason::form_spec::FormParticipation,
        refusal: Option<String>,
    ) -> Self {
        Self {
            query_key: query_key.into(),
            party: None,
            demand_slots: participation.demand_slots.clone(),
            demand_effects: participation.demand_effects.clone(),
            demand_phases: participation.demand_phases.clone(),
            active: participation.active.clone(),
            active_keys: participation.active_keys.clone(),
            latent: participation
                .latent
                .iter()
                .map(|form| QueryLatent {
                    id: form.id.clone(),
                    cause: form.cause.clone(),
                })
                .collect(),
            rejected_conflicts: participation.rejected_conflicts.clone(),
            falsifiers: participation.falsifiers.clone(),
            refusal,
        }
    }
}

/// One canonical enfolded distinction event: source span, transformation,
/// revision falsifier and tier travel together with the form key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistinctionRecord {
    pub key: String,
    pub form: String,
    pub source: String,
    pub span: String,
    pub transformation: String,
    pub falsifier: String,
    pub tier: String,
}

/// A lower-level verified outcome that revises/retracts higher forms or
/// domain insights in the same tiered ledger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackRecord {
    pub target: String,
    pub outcome: String,
    pub witness: String,
    pub removed: Vec<String>,
}

/// One observed act outcome in the same movement ledger: what act ran, under
/// which active forms/connectors, with which witness and changed artifacts.
/// Failed acts may name revision targets that are re-enfolded as feedback.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutcomeRecord {
    pub act: String,
    pub request_key: String,
    pub status: String,
    pub witness: String,
    #[serde(default)]
    pub snapshot_digest: Option<String>,
    #[serde(default)]
    pub holomovement_digest: Option<String>,
    #[serde(default)]
    pub active_forms: Vec<String>,
    #[serde(default)]
    pub active_keys: Vec<(String, String)>,
    #[serde(default)]
    pub connectors: Vec<String>,
    #[serde(default)]
    pub artifacts: Vec<String>,
    #[serde(default)]
    pub revision_targets: Vec<String>,
    #[serde(default)]
    pub plan_digest: Option<String>,
    #[serde(default)]
    pub steps: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormUtility {
    pub causal_hits: usize,
    pub no_effect_misses: usize,
    pub decayed: bool,
    pub latest_verdict: String,
}

pub const OUTCOME_ACTS: &[&str] = &["answer", "document", "code", "fix", "generate", "movement"];
pub const OUTCOME_STATUSES: &[&str] = &[
    "verified",
    "unknown",
    "refused",
    "contradiction",
    "restored",
];

/// A movement child runs inside an outer transaction; its provisional ledger
/// writes are suppressed and recorded once by the transaction owner.
pub(crate) fn movement_child() -> bool {
    std::env::var("RHEO_MOVEMENT_CHILD").ok().as_deref() == Some("1")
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

/// Save a ledger whose chain was verified on load and appended in-process.
/// Callers must pass only valid appended events; avoids re-hashing the full
/// chain on every hot-path append.
pub fn save_verified(dir: &Path, ledger: &LearningLedger) -> Result<(), String> {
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

/// Compact superseded `Projection` events in `learning-ledger.rheom`,
/// remapping shape/domain manifest `ledger_event` pointers onto the re-chained
/// `Observe` IDs so `verify()` stays green.
pub fn compact(dir: &Path) -> Result<(usize, u64, u64), String> {
    let path = ledger_path(dir);
    if !path.exists() {
        return Ok((0, 0, 0));
    }
    let before_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let Some(ledger) = load(dir)? else {
        return Ok((0, 0, 0));
    };
    let (compacted, dropped) = ledger.compact_projections()?;
    if dropped == 0 {
        return Ok((0, before_bytes, before_bytes));
    }
    save(dir, &compacted)?;
    let find_obs = |model: &str, source: &str, hash: &str| -> Option<String> {
        compacted
            .events
            .iter()
            .find_map(|record| match &record.event {
                LearningEvent::Observe { observe }
                    if observe.model == model
                        && observe.source == source
                        && observe.source_hash == hash =>
                {
                    Some(record.id.clone())
                }
                _ => None,
            })
    };
    if let Some(mut manifest) = crate::model::load_manifest(dir)? {
        for (key, row) in &mut manifest.sources {
            let source = crate::privacy::source_ref("observe", key);
            row.ledger_event = find_obs("shape-model", &source, &row.hash);
        }
        manifest.verify()?;
        let body = json_body(&manifest)?;
        learn::atomic_save(dir, crate::model::MANIFEST_FILE, &body)?;
    }
    if let Some(mut manifest) = crate::domain::load_domain_manifest(dir)? {
        for (key, row) in &mut manifest.sources {
            let source = crate::privacy::source_ref("observe", key);
            row.ledger_event = find_obs("domain-model", &source, &row.hash);
        }
        manifest.verify()?;
        let body = json_body(&manifest)?;
        learn::atomic_save(dir, crate::domain::DOMAIN_MANIFEST_FILE, &body)?;
    }
    let after_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    Ok((dropped, before_bytes, after_bytes))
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

    /// Rebuild the ledger keeping every non-projection event and only the
    /// latest `Projection` per layer. Reconstruction folds (`fold_shape_model`,
    /// `fold_domain_model`, `fold_holon_projection`) stay identical while
    /// discarding superseded multi-megabyte snapshots.
    pub fn compact_projections(&self) -> Result<(LearningLedger, usize), String> {
        let mut latest: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for (index, record) in self.events.iter().enumerate() {
            if let LearningEvent::Projection { model, .. } = &record.event {
                latest.insert(model.clone(), index);
            }
        }
        let mut kept = Vec::with_capacity(self.events.len());
        let mut dropped = 0usize;
        for (index, record) in self.events.iter().enumerate() {
            if let LearningEvent::Projection { model, .. } = &record.event
                && latest.get(model).copied() != Some(index)
            {
                dropped += 1;
                continue;
            }
            kept.push(record.event.clone());
        }
        if dropped == 0 {
            return Ok((self.clone(), 0));
        }
        let mut compacted = LearningLedger::default();
        compacted.append_many(kept)?;
        compacted.verify()?;
        Ok((compacted, dropped))
    }

    /// Append an event only when it is admissible to the shared ledger.
    pub fn append_checked(&mut self, event: LearningEvent) -> Result<String, String> {
        crate::privacy::verify_scope(&event.scope())?;
        Ok(self.append(event))
    }

    /// Append a batch of events while updating the ledger digest once at the
    /// end. Avoids O(n^2) canonicalization when rebuilding large ledgers.
    pub fn append_many(
        &mut self,
        events: impl IntoIterator<Item = LearningEvent>,
    ) -> Result<Vec<String>, String> {
        let mut ids = Vec::new();
        for event in events {
            let parent = self.tail().to_string();
            let id = Self::event_id(&parent, &event)?;
            self.events.push(LedgerRecord {
                id: id.clone(),
                parent,
                event,
            });
            ids.push(id);
        }
        self.ledger_id = self.compute_id();
        Ok(ids)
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

    pub fn verify_privacy(&self) -> Result<(), String> {
        for record in &self.events {
            crate::privacy::verify_scope(&record.event.scope())?;
            match &record.event {
                LearningEvent::Query { participation } => {
                    if !crate::privacy::is_hashed_query_key(&participation.query_key) {
                        return Err(format!(
                            "learning ledger privacy: query key `{}` must be hashed",
                            participation.query_key
                        ));
                    }
                }
                LearningEvent::Unresolved {
                    query_key, tokens, ..
                } => {
                    if !crate::privacy::is_hashed_query_key(query_key) {
                        return Err(format!(
                            "learning ledger privacy: unresolved key `{query_key}` must be hashed"
                        ));
                    }
                    if tokens.is_empty() || tokens.iter().any(|token| !token.starts_with("gap:")) {
                        return Err(
                            "learning ledger privacy: unresolved tokens must be abstract gap signatures"
                                .to_string(),
                        );
                    }
                }
                LearningEvent::Observe { observe } => {
                    crate::privacy::verify_source_privacy(&observe.source)?;
                }
                LearningEvent::Distinction { distinction } => {
                    crate::privacy::verify_source_privacy(&distinction.source)?;
                }
                _ => {}
            }
        }
        Ok(())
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
        self.verify_privacy()?;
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
                LearningEvent::Field { .. } => "field",
                LearningEvent::Unresolved { .. } => "unresolved",
                LearningEvent::Query { .. } => "query",
                LearningEvent::Feedback { .. } => "feedback",
                LearningEvent::Outcome { .. } => "outcome",
                LearningEvent::Distinction { .. } => "distinction",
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
            return Err(
                "learning ledger: domain manifest exchanges disagree with ledger".to_string(),
            );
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
            return Err(
                "learning ledger: shape manifest exchanges disagree with ledger".to_string(),
            );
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

    pub fn fold_domain_model(&self) -> Result<Option<crate::domain::DomainModel>, String> {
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

    pub fn fold_shape_model(&self) -> Result<Option<crate::model::ShapeModel>, String> {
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
        self.events
            .iter()
            .rev()
            .find_map(|record| match &record.event {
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

    /// Fold a named holon projection layer (for example `form-catalog`,
    /// `order-lattice`, `structural-model`, `form-guide` or `domain-model`).
    pub fn fold_holon_projection(&self, layer: &str) -> Option<(String, serde_json::Value)> {
        self.latest_projection(layer)
            .map(|(id, value)| (id.clone(), value.clone()))
    }

    /// One movement digest over the event chain and the latest projection per
    /// layer. Projection bodies are already content-addressed by their model_id;
    /// re-canonicalizing multi-megabyte projections here dominated snapshot loads.
    pub fn holomovement_digest(&self) -> String {
        let mut layers = std::collections::BTreeMap::new();
        for record in self.events.iter().rev() {
            if let LearningEvent::Projection {
                model, model_id, ..
            } = &record.event
                && !layers.contains_key(model)
            {
                layers.insert(model.clone(), model_id.clone());
            }
        }
        format!(
            "holon_{}",
            short_digest(&canonical_json(&json!({
                "ledger_id": &self.ledger_id,
                "layers": layers,
            })))
        )
    }

    pub fn verify_holon_projection(
        &self,
        layer: &str,
        model_id: &str,
        projection: &serde_json::Value,
    ) -> Result<(), String> {
        let Some((known_id, known)) = self.fold_holon_projection(layer) else {
            return Err(format!(
                "holomovement ledger: no projection event for layer `{layer}`"
            ));
        };
        if known_id != model_id || known != *projection {
            return Err(format!(
                "holomovement ledger: layer `{layer}` projection disagrees with the ledger"
            ));
        }
        Ok(())
    }

    pub fn queries(&self) -> Vec<QueryParticipation> {
        self.events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Query { participation } => Some(participation.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn distinctions(&self) -> Vec<DistinctionRecord> {
        self.events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Distinction { distinction } => Some(distinction.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn feedback(&self) -> Vec<FeedbackRecord> {
        self.events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Feedback { feedback } => Some(feedback.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn outcomes(&self) -> Vec<OutcomeRecord> {
        self.events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Outcome { outcome } => Some(outcome.clone()),
                _ => None,
            })
            .collect()
    }

    /// Targets retracted by any recorded lower-level feedback, including
    /// dependent higher forms and domain insights.
    pub fn feedback_removed(&self) -> BTreeSet<String> {
        self.feedback()
            .into_iter()
            .flat_map(|feedback| feedback.removed.into_iter())
            .collect()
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

    /// Causal form utility from recorded counterfactual ablations.
    pub fn form_utility(&self, form_id: &str) -> FormUtility {
        let mut utility = FormUtility::default();
        for ablation in self.ablate() {
            if ablation.kind != "form_utility" || ablation.target != form_id {
                continue;
            }
            if ablation.verdict == "keep" {
                utility.causal_hits += 1;
            } else if ablation.verdict == "decay" {
                utility.no_effect_misses += 1;
            }
            utility.latest_verdict = ablation.verdict;
        }
        utility.decayed = utility.no_effect_misses > utility.causal_hits
            || (utility.no_effect_misses > 0 && utility.causal_hits == 0);
        utility
    }

    pub fn decayed_forms(&self) -> BTreeSet<String> {
        let mut ids: BTreeSet<String> = self
            .ablate()
            .into_iter()
            .filter(|ablation| ablation.kind == "form_utility")
            .map(|ablation| ablation.target)
            .collect();
        ids.retain(|id| self.form_utility(id).decayed);
        ids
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
    if movement_child() {
        return Ok(None);
    }
    let normalized = crate::finding::question_key(query);
    if normalized.is_empty() {
        return Ok(None);
    }
    let query_key = format!("query:{}", short_digest(&normalized));
    let tokens = vec![format!(
        "gap:{}",
        crate::privacy::abstract_gap_signature(reason_code)
    )];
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

/// Append any named holon projection layer to the one ledger.
pub fn append_holon_projection(
    ledger: &mut LearningLedger,
    layer: &str,
    model_id: &str,
    projection: &serde_json::Value,
) -> Result<bool, String> {
    if layer.trim().is_empty() || model_id.trim().is_empty() || !projection.is_object() {
        return Err("holomovement projection needs layer, model_id and object payload".to_string());
    }
    let (_, added) = ledger.append_once(LearningEvent::Projection {
        model: layer.to_string(),
        model_id: model_id.to_string(),
        projection: projection.clone(),
    });
    Ok(added)
}

/// Append one canonical enfolded distinction event. Repeated distinctions
/// with the same key, source span, falsifier and tier are idempotent.
pub fn append_distinction(
    ledger: &mut LearningLedger,
    record: &DistinctionRecord,
) -> Result<(String, bool), String> {
    if record.key.trim().is_empty()
        || record.form.trim().is_empty()
        || record.source.trim().is_empty()
        || record.span.trim().is_empty()
        || record.transformation.trim().is_empty()
        || record.falsifier.trim().is_empty()
        || record.tier.trim().is_empty()
    {
        return Err(
            "distinction needs key, form, source, span, transformation, falsifier and tier"
                .to_string(),
        );
    }
    Ok(ledger.append_once(LearningEvent::Distinction {
        distinction: record.clone(),
    }))
}

/// Record one participatory query event; identical queries replay idempotently.
pub fn record_query_participation(
    dir: &Path,
    query_key: &str,
    participation: &rheo_reason::form_spec::FormParticipation,
    refusal: Option<String>,
) -> Result<Option<String>, String> {
    if query_key.trim().is_empty() || movement_child() {
        return Ok(None);
    }
    let query_key = crate::privacy::hash_existing_query_key(query_key);
    let mut ledger = load(dir)?.unwrap_or_default();
    let (event_id, added) = ledger.append_once(LearningEvent::Query {
        participation: QueryParticipation::from_participation(&query_key, participation, refusal),
    });
    if added {
        save(dir, &ledger)?;
    }
    Ok(Some(event_id))
}

/// Apply a verified lower-level outcome to a movement field and record the
/// retraction (of the target and its higher/domain dependents) in the same
/// ledger. Replaying the same feedback is idempotent.
pub fn record_movement_feedback(
    dir: &Path,
    field: &mut rheo_reason::holomovement::MovementField,
    target: &str,
    outcome: &str,
    witness: &str,
) -> Result<Option<String>, String> {
    if target.trim().is_empty() || outcome.trim().is_empty() || witness.trim().is_empty() {
        return Ok(None);
    }
    let removed = field.apply_feedback(target, outcome, witness)?;
    let mut ledger = load(dir)?.unwrap_or_default();
    let (event_id, added) = ledger.append_once(LearningEvent::Feedback {
        feedback: FeedbackRecord {
            target: target.to_string(),
            outcome: outcome.to_string(),
            witness: witness.to_string(),
            removed: removed.into_iter().collect(),
        },
    });
    if added {
        save(dir, &ledger)?;
    }
    Ok(Some(event_id))
}

/// Observe an arbitrary prompt as a participatory query: derive the demand
/// and active/latent forms from the catalog and append the query event when
/// the ledger directory is available. Identical replay returns the same event.
pub fn observe_prompt_participation(
    dir: &Path,
    prompt: &str,
    learned: &rheo_reason::learned::LearnedContext,
    refusal: Option<String>,
) -> Result<(rheo_reason::form_spec::FormParticipation, Option<String>), String> {
    let catalog = rheo_reason::form_spec::FormCatalog::from_context(learned);
    let decayed = load(dir)
        .ok()
        .flatten()
        .map(|ledger| ledger.decayed_forms())
        .unwrap_or_default();
    let demand = catalog.demand_from_prompt(prompt);
    let participation = catalog.participation_with_decayed(&demand, &decayed);
    let key = crate::privacy::query_key_for(prompt);
    let event = record_query_participation(dir, &key, &participation, refusal)?;
    Ok((participation, event))
}

/// Render one participation report as JSON for answer/refusal envelopes.
pub fn participation_json(
    participation: &rheo_reason::form_spec::FormParticipation,
    event_id: Option<&str>,
    refusal: Option<&str>,
) -> serde_json::Value {
    serde_json::json!({
        "demand_slots": participation.demand_slots,
        "demand_effects": participation.demand_effects,
        "demand_phases": participation.demand_phases,
        "active": participation.active,
        "active_keys": participation.active_keys,
        "latent": participation.latent.iter().map(|form| serde_json::json!({
            "id": form.id,
            "scheme": form.scheme,
            "cause": form.cause,
            "missing_slots": form.missing_slots,
            "missing_effects": form.missing_effects,
            "missing_phases": form.missing_phases,
            "missing_requires": form.missing_requires,
            "blocked_by_conflicts": form.blocked_by_conflicts,
            "out_of_scope": form.out_of_scope,
        })).collect::<Vec<_>>(),
        "rejected_conflicts": participation.rejected_conflicts,
        "falsifiers": participation.falsifiers,
        "refusal": refusal,
        "event_id": event_id,
    })
}

/// Repair a stale shape manifest after a ledger rebuild: migrate exchanges,
/// emit observations from manifest rows when their event ids are missing, and
/// project exchanges back from the chain.
pub fn repair_shape_manifest(dir: &Path, ledger: &mut LearningLedger) -> Result<bool, String> {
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
pub fn repair_domain_projection(dir: &Path, ledger: &mut LearningLedger) -> Result<bool, String> {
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
            if model.trim().is_empty() || model_id.trim().is_empty() || !projection.is_object() {
                return Err("learning ledger: malformed projection event".to_string());
            }
        }
        LearningEvent::Field { event } => {
            crate::holon_ledger::decode_holon_field_event(event)?;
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
        LearningEvent::Query { participation } => {
            if participation.query_key.trim().is_empty()
                || (participation.active.is_empty()
                    && participation.latent.is_empty()
                    && participation.refusal.is_none())
            {
                return Err("learning ledger: malformed query participation event".to_string());
            }
        }
        LearningEvent::Feedback { feedback } => {
            if feedback.target.trim().is_empty()
                || feedback.outcome.trim().is_empty()
                || feedback.witness.trim().is_empty()
                || feedback.removed.is_empty()
            {
                return Err("learning ledger: malformed feedback event".to_string());
            }
        }
        LearningEvent::Outcome { outcome } => {
            let malformed = || "learning ledger: malformed outcome event".to_string();
            if !OUTCOME_ACTS.contains(&outcome.act.as_str())
                || !OUTCOME_STATUSES.contains(&outcome.status.as_str())
                || outcome.request_key.trim().is_empty()
                || outcome.witness.trim().is_empty()
                || outcome
                    .plan_digest
                    .as_deref()
                    .is_some_and(|digest| digest.trim().is_empty())
                || outcome
                    .active_forms
                    .iter()
                    .chain(&outcome.connectors)
                    .chain(&outcome.artifacts)
                    .chain(&outcome.revision_targets)
                    .chain(&outcome.steps)
                    .any(|value| value.trim().is_empty())
                || outcome
                    .active_keys
                    .iter()
                    .any(|(form, key)| form.trim().is_empty() || key.trim().is_empty())
            {
                return Err(malformed());
            }
        }
        LearningEvent::Distinction { distinction } => {
            if distinction.key.trim().is_empty()
                || distinction.form.trim().is_empty()
                || distinction.source.trim().is_empty()
                || distinction.span.trim().is_empty()
                || distinction.transformation.trim().is_empty()
                || distinction.falsifier.trim().is_empty()
                || distinction.tier.trim().is_empty()
            {
                return Err("learning ledger: malformed distinction event".to_string());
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
    fn ledger_compaction_keeps_latest_projection_per_layer_and_remaps_chain() {
        let mut ledger = LearningLedger::default();
        ledger.append(LearningEvent::Projection {
            model: "shape-model".to_string(),
            model_id: "old".to_string(),
            projection: json!({"version": 1}),
        });
        ledger.append(observe("a"));
        ledger.append(LearningEvent::Projection {
            model: "shape-model".to_string(),
            model_id: "new".to_string(),
            projection: json!({"version": 2}),
        });
        let (compacted, dropped) = ledger.compact_projections().expect("compact");
        assert_eq!(dropped, 1);
        compacted.verify().expect("verify");
        assert_eq!(compacted.events.len(), 2);
        assert_eq!(
            compacted
                .fold_holon_projection("shape-model")
                .map(|(id, _)| id),
            Some("new".to_string())
        );
        assert_eq!(compacted.observations(Some("domain-model")).len(), 1);
        let (_, again) = compacted.compact_projections().expect("idempotent");
        assert_eq!(again, 0);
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
        ledger.append(LearningEvent::Conflict {
            receipt: receipt.clone(),
        });
        assert_eq!(ledger.conflict_receipts(), vec![receipt]);
    }

    #[test]
    fn ledger_round_trips_atomically() {
        let dir =
            std::env::temp_dir().join(format!("rheo-ledger-roundtrip-{}", std::process::id()));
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
        let dir = std::env::temp_dir().join(format!("rheo-ledger-repair-{}", std::process::id()));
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

    #[test]
    fn query_participation_replays_idempotently_and_keeps_latent_causes() {
        use rheo_reason::form_spec::{FormParticipation, LatentForm};
        let dir = std::env::temp_dir().join(format!(
            "rheo-ledger-query-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        let participation = FormParticipation {
            demand_slots: vec!["state".to_string()],
            demand_effects: vec!["bind".to_string()],
            active: vec!["game_loop".to_string()],
            latent: vec![LatentForm {
                id: "storage_form".to_string(),
                scheme: "operation".to_string(),
                cause: "missing effect(s): persist".to_string(),
                missing_slots: Vec::new(),
                missing_effects: vec!["persist".to_string()],
                missing_phases: Vec::new(),
                missing_requires: Vec::new(),
                blocked_by_conflicts: Vec::new(),
                out_of_scope: None,
            }],
            falsifiers: vec![(
                "game_loop".to_string(),
                "a failed contract test".to_string(),
            )],
            ..Default::default()
        };

        let first = record_query_participation(&dir, "query:a 12x12 maze", &participation, None)
            .expect("query")
            .expect("event id");
        let second = record_query_participation(&dir, "query:a 12x12 maze", &participation, None)
            .expect("replay")
            .expect("same id");
        assert_eq!(first, second);
        let ledger = load(&dir).unwrap().unwrap();
        ledger.verify().unwrap();
        let queries = ledger.queries();
        assert_eq!(queries.len(), 1);
        assert_eq!(queries[0].latent[0].cause, "missing effect(s): persist");
        assert_eq!(queries[0].falsifiers[0].0, "game_loop");
        let before = ledger.holomovement_digest();

        let refused = record_query_participation(
            &dir,
            "query:a 12x12 maze",
            &participation,
            Some("missing effect(s): persist".to_string()),
        )
        .expect("refusal query")
        .expect("refusal id");
        assert_ne!(first, refused);
        let after = load(&dir).unwrap().unwrap();
        assert_eq!(after.queries().len(), 2);
        assert_ne!(before, after.holomovement_digest());
        assert_eq!(after.event_kinds().get("query"), Some(&2));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prompt_query_and_unresolved_events_are_hashed_and_abstract() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-ledger-privacy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        let learned = rheo_reason::learned::LearnedContext::default();
        let sentinel = "PROJECT_ZEPHYR_SECRET_42";
        let (_, first) =
            observe_prompt_participation(&dir, sentinel, &learned, None).expect("observe prompt");
        let (_, again) =
            observe_prompt_participation(&dir, sentinel, &learned, None).expect("replay prompt");
        assert_eq!(first, again);
        record_unresolved(&dir, sentinel, "model_unmatched", "domain_test")
            .expect("record unresolved");
        let raw = fs::read_to_string(ledger_path(&dir)).expect("ledger file");
        assert!(!raw.contains("ZEPHYR"), "raw sentinel leaked: {raw}");
        assert!(!raw.contains("SECRET_42"), "raw sentinel leaked: {raw}");
        let ledger = load(&dir).unwrap().unwrap();
        ledger.verify().unwrap();
        assert!(
            ledger
                .queries()
                .iter()
                .all(|query| { crate::privacy::is_hashed_query_key(&query.query_key) })
        );
        assert!(
            ledger
                .unresolved_questions()
                .iter()
                .all(|(key, tokens, ..)| {
                    crate::privacy::is_hashed_query_key(key)
                        && tokens.iter().all(|token| token.starts_with("gap:"))
                })
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn feedback_retracts_higher_and_domain_insights_through_one_ledger() {
        use rheo_reason::form_spec::{FormBody, FormProvenance, FormScheme, FormSpec, FormTier};
        use rheo_reason::higher_form::anti_unify;
        use rheo_reason::holomovement::MovementField;
        let dir = std::env::temp_dir().join(format!(
            "rheo-ledger-feedback-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut parent = FormSpec::new(
            "parent_form",
            FormScheme::Composite,
            FormBody::Composite {
                members: Vec::new(),
            },
            FormTier::Observed,
        );
        parent.obligations = vec!["keeps state".to_string()];
        parent.provenance = FormProvenance {
            model_id: Some("test".to_string()),
            sources: vec!["library:parent.pdf".to_string()],
            locators: vec!["library:parent.pdf#1".to_string()],
        };
        let mut other = parent.clone();
        other.id = "other_form".to_string();
        let higher = anti_unify(&parent, &other, "higher_of_forms");
        let mut field = MovementField::default();
        field.insert_form(&parent);
        field.insert_form(&other);
        field.insert_higher(&higher);
        field.insert_domain(
            "domain_child",
            &[higher.id.as_str()],
            "a failed lower contract test revises it",
        );
        let ledger_before = LearningLedger::default().holomovement_digest();

        let first = record_movement_feedback(
            &dir,
            &mut field,
            "parent_form",
            "failed_test",
            "test:contract",
        )
        .expect("feedback")
        .expect("event");
        let second = record_movement_feedback(
            &dir,
            &mut field,
            "parent_form",
            "failed_test",
            "test:contract",
        )
        .expect("feedback replay")
        .expect("same event");
        assert_eq!(first, second);
        let ledger = load(&dir).unwrap().unwrap();
        ledger.verify().unwrap();
        assert_eq!(ledger.feedback().len(), 1);
        let removed = ledger.feedback_removed();
        assert!(removed.contains("parent_form"));
        assert!(removed.contains("higher_of_forms"));
        assert!(removed.contains("domain_child"));
        assert!(!field.active().contains("parent_form"));
        assert!(!field.active().contains("higher_of_forms"));
        assert!(!field.active().contains("domain_child"));
        assert!(field.active().contains("other_form"));
        assert_ne!(ledger_before, ledger.holomovement_digest());
        assert_eq!(ledger.event_kinds().get("feedback"), Some(&1));
        let _ = fs::remove_dir_all(&dir);
    }
}
