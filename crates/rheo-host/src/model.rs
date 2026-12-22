//! Learned shape model: canonical, text-free logic shapes with a file-hash
//! cache manifest.
//!
//! The model lives outside git under `./models/` (or `$RHEO_MODEL_DIR`).
//! `shape-model.rheom` stores only normalized forms, typed slots, relations,
//! and provenance digests/locators — never source sentences or definitions.
//! `shape-model.manifest.json` caches which source files were trained at which
//! content hash so `rheo train` can skip already analyzed documents.

use crate::learn::{
    self, SectionRecord, canonical_json, is_code_path, is_doc_path, line_form_kind, section_index,
    short_digest,
};
use rheo_reason::core_ir::{Atom as CoreAtom, CoreIR, Node as CoreNode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

pub use crate::learn::{MODEL_DIR_DEFAULT, TrainInput};
pub const MODEL_FILE: &str = "shape-model.rheom";
pub const MANIFEST_FILE: &str = "shape-model.manifest.json";
pub const MANIFEST_VERSION: u32 = 1;
pub const MODEL_SEMANTICS: &str = "rheo-shape-model/v1";
pub const MODEL_VOCABULARY: &str = "rheo-shape/v1";
pub const MODEL_EXTRACTOR: &str = "shape-extractor/v11";
pub const SHAPE_TIER: &str = plugin_api::Tier::Inferred.title();

pub const RELATION_KINDS: [&str; 8] = [
    "generalizes",
    "specializes",
    "composes_with",
    "decomposes_into",
    "parameterizes",
    "contradicts",
    "revises",
    "binds_surface",
];

/// One normalized logic shape. Identity is the canonical payload; provenance
/// is separate so repeated evidence merges into one shape record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeRecord {
    pub id: String,
    pub scheme: String,
    #[serde(default)]
    pub slots: BTreeMap<String, String>,
    pub pattern: Value,
    #[serde(default)]
    pub premises: Vec<String>,
    #[serde(default)]
    pub conclusion: Option<String>,
    #[serde(default)]
    pub constraints: Vec<String>,
    #[serde(default)]
    pub provenance: Vec<ShapeProvenance>,
    pub tier: String,
    #[serde(default)]
    pub scope: crate::privacy::Scope,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ShapeProvenance {
    pub source: String,
    pub source_hash: String,
    pub kind: String,
    pub locator: String,
}

pub const SUPPORTED_SHAPE_SOURCES: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShapeSupport {
    SingleSource,
    Supported,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeModel {
    pub semantics: String,
    pub vocabulary: String,
    pub model_id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub shapes: Vec<ShapeRecord>,
    #[serde(default)]
    pub rules: Vec<Value>,
    #[serde(default)]
    pub relations: Vec<Value>,
    #[serde(default)]
    pub surface_bindings: Vec<Value>,
    #[serde(default)]
    pub sections: Vec<SectionRecord>,
}

impl ShapeModel {
    pub fn empty() -> Self {
        let mut model = Self {
            semantics: MODEL_SEMANTICS.to_string(),
            vocabulary: MODEL_VOCABULARY.to_string(),
            model_id: String::new(),
            parent_id: None,
            shapes: Vec::new(),
            rules: Vec::new(),
            relations: Vec::new(),
            surface_bindings: Vec::new(),
            sections: Vec::new(),
        };
        model.model_id = model.compute_id();
        model
    }

    pub fn compute_id(&self) -> String {
        let payload = json!({
            "semantics": self.semantics,
            "vocabulary": self.vocabulary,
            "shapes": self.shapes,
            "rules": self.rules,
            "relations": self.relations,
            "surface_bindings": self.surface_bindings,
            "sections": self.sections,
        });
        format!("model_{}", short_digest(&canonical_json(&payload)))
    }

    /// Insert a shape or merge its provenance into an existing identical shape.
    /// Returns `(added, merged_provenance)`.
    pub fn upsert(&mut self, mut shape: ShapeRecord) -> (bool, bool) {
        shape.tier = SHAPE_TIER.to_string();
        shape.provenance.sort();
        shape.provenance.dedup();
        shape.id = shape.compute_id();
        if let Some(existing) = self.shapes.iter_mut().find(|item| item.id == shape.id) {
            let before = existing.provenance.len();
            existing.provenance.extend(shape.provenance);
            existing.provenance.sort();
            existing.provenance.dedup();
            return (false, existing.provenance.len() != before);
        }
        let id = shape.id.clone();
        let scheme = shape.scheme.clone();
        self.shapes.push(shape);
        self.relations.push(json!({
            "from": id,
            "kind": "binds_surface",
            "to": format!("vocab:{scheme}"),
            "witness": format!("vocabulary:{scheme}"),
        }));
        if scheme == "construction"
            && let Some(phases) = self
                .shapes
                .last()
                .and_then(|shape| shape.pattern.get("phases"))
                .and_then(Value::as_array)
        {
            for phase in phases.iter().filter_map(Value::as_str) {
                let edge = json!({
                    "from": id,
                    "kind": "composes_with",
                    "to": format!("vocab:phase:{phase}"),
                    "witness": format!("construction_phase:{phase}"),
                });
                if !self.relations.contains(&edge) {
                    self.relations.push(edge);
                }
            }
        }
        (true, false)
    }

    pub fn add_surface_binding(
        &mut self,
        shape_id: &str,
        role: &str,
        surface: &str,
        source_hash: &str,
    ) {
        if role.trim().is_empty()
            || surface.trim().is_empty()
            || source_hash.trim().is_empty()
            || !crate::privacy::is_public_surface(surface)
        {
            return;
        }
        let row = json!({
            "shape": shape_id,
            "role": role,
            "surface": surface,
            "source_hash": source_hash,
        });
        if !self.surface_bindings.contains(&row) {
            self.surface_bindings.push(row);
        }
    }

    pub fn normalize(&mut self) {
        for shape in &mut self.shapes {
            shape.tier = SHAPE_TIER.to_string();
            shape.provenance.sort_by(|left, right| {
                (&left.source, &left.source_hash, &left.kind, &left.locator).cmp(&(
                    &right.source,
                    &right.source_hash,
                    &right.kind,
                    &right.locator,
                ))
            });
            shape.provenance.dedup_by(|left, right| {
                left.source == right.source
                    && left.source_hash == right.source_hash
                    && left.kind == right.kind
            });
            shape.id = shape.compute_id();
        }
        self.shapes.sort_by(|left, right| left.id.cmp(&right.id));
        self.rules.sort_by_key(canonical_json);
        self.relations.sort_by_key(canonical_json);
        self.surface_bindings.sort_by_key(canonical_json);
        self.sections.sort();
        self.sections.dedup();
    }

    pub fn scheme_counts(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for shape in &self.shapes {
            *counts.entry(shape.scheme.clone()).or_default() += 1;
        }
        counts
    }

    pub fn shape_sources(&self, shape: &ShapeRecord) -> usize {
        shape
            .provenance
            .iter()
            .map(|provenance| provenance.source.as_str())
            .collect::<BTreeSet<_>>()
            .len()
    }

    pub fn shape_support(&self, shape: &ShapeRecord) -> ShapeSupport {
        if self.shape_sources(shape) >= SUPPORTED_SHAPE_SOURCES {
            ShapeSupport::Supported
        } else {
            ShapeSupport::SingleSource
        }
    }

    /// Supported shapes (at least two distinct sources) rank before
    /// single-source witnesses; ties break deterministically by provenance
    /// count and shape id. All witnessed shapes remain in the model.
    pub fn ranked_shapes(&self) -> Vec<&ShapeRecord> {
        let mut shapes: Vec<&ShapeRecord> = self.shapes.iter().collect();
        shapes.sort_by(|left, right| {
            right
                .provenance
                .len()
                .cmp(&left.provenance.len())
                .then_with(|| self.shape_sources(right).cmp(&self.shape_sources(left)))
                .then_with(|| left.id.cmp(&right.id))
        });
        shapes
    }

    /// Per-scheme support summary: shapes, provenance witnesses, distinct
    /// sources, supported/single-source rankings, surface bindings, and
    /// section forms. Useful shapes have witnessed support, not just a scheme
    /// name.
    pub fn support_by_scheme(&self) -> BTreeMap<String, BTreeMap<String, usize>> {
        let mut out: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
        let mut add = |scheme: &str, key: &str, value: usize| {
            if value > 0 {
                *out.entry(scheme.to_string())
                    .or_default()
                    .entry(key.to_string())
                    .or_default() += value;
            }
        };
        for shape in &self.shapes {
            add(&shape.scheme, "shapes", 1);
            add(&shape.scheme, "provenance", shape.provenance.len());
            let sources: BTreeSet<&str> = shape
                .provenance
                .iter()
                .map(|provenance| provenance.source.as_str())
                .collect();
            add(&shape.scheme, "sources", sources.len());
            if sources.len() >= SUPPORTED_SHAPE_SOURCES {
                add(&shape.scheme, "supported_shapes", 1);
            } else {
                add(&shape.scheme, "single_source_shapes", 1);
            }
        }
        let scheme_of: BTreeMap<&str, &str> = self
            .shapes
            .iter()
            .map(|shape| (shape.id.as_str(), shape.scheme.as_str()))
            .collect();
        for binding in &self.surface_bindings {
            if let Some(scheme) = binding
                .get("shape")
                .and_then(Value::as_str)
                .and_then(|id| scheme_of.get(id).copied())
            {
                add(scheme, "surface_bindings", 1);
            }
        }
        for section in &self.sections {
            for (form, count) in &section.forms {
                add(form, "section_forms", *count);
            }
        }
        out
    }

    pub fn provenance_sources(&self) -> BTreeSet<String> {
        self.shapes
            .iter()
            .flat_map(|shape| shape.provenance.iter().map(|item| item.source.clone()))
            .collect()
    }

    pub fn verify_privacy(&self) -> Result<(), String> {
        for shape in &self.shapes {
            crate::privacy::verify_scope(&shape.scope)?;
            for provenance in &shape.provenance {
                crate::privacy::verify_source_privacy(&provenance.source)?;
            }
        }
        for section in &self.sections {
            crate::privacy::verify_source_privacy(&section.source)?;
        }
        for binding in &self.surface_bindings {
            let surface = binding
                .get("surface")
                .and_then(Value::as_str)
                .ok_or_else(|| "shape model privacy: surface binding has no surface".to_string())?;
            crate::privacy::verify_surface_privacy(surface)?;
        }
        Ok(())
    }

    pub fn verify(&self) -> Result<(), String> {
        if self.semantics != MODEL_SEMANTICS {
            return Err(format!(
                "shape model: unsupported semantics `{}` (expected `{MODEL_SEMANTICS}`)",
                self.semantics
            ));
        }
        if self.vocabulary != MODEL_VOCABULARY {
            return Err(format!(
                "shape model: unsupported vocabulary `{}` (expected `{MODEL_VOCABULARY}`)",
                self.vocabulary
            ));
        }
        self.verify_privacy()?;
        let mut seen = BTreeSet::new();
        for shape in &self.shapes {
            if !seen.insert(shape.id.as_str()) {
                return Err(format!("shape model: duplicate shape id `{}`", shape.id));
            }
            let expected = shape.compute_id();
            if shape.id != expected {
                return Err(format!(
                    "shape model: shape `{}` hash mismatch (expected `{expected}`)",
                    shape.id
                ));
            }
            if shape.tier != SHAPE_TIER {
                return Err(format!(
                    "shape model: shape `{}` has tier `{}` (expected `{SHAPE_TIER}`)",
                    shape.id, shape.tier
                ));
            }
            if shape.provenance.is_empty() {
                return Err(format!(
                    "shape model: shape `{}` has no provenance witness",
                    shape.id
                ));
            }
            if shape.scheme == "construction" {
                verify_construction_shape(shape)?;
            }
            if shape.scheme == crate::form_blocks::DOCUMENT_SCHEME {
                verify_document_form_shape(shape)?;
            }
        }
        for binding in &self.surface_bindings {
            let shape = binding
                .get("shape")
                .and_then(Value::as_str)
                .ok_or_else(|| "shape model: surface binding has no shape".to_string())?;
            if !seen.contains(shape) {
                return Err(format!(
                    "shape model: surface binding names missing shape `{shape}`"
                ));
            }
            for key in ["role", "surface", "source_hash"] {
                if binding
                    .get(key)
                    .and_then(Value::as_str)
                    .is_none_or(|value| value.trim().is_empty())
                {
                    return Err(format!(
                        "shape model: surface binding for `{shape}` has no `{key}`"
                    ));
                }
            }
        }
        let mut outgoing: BTreeSet<&str> = BTreeSet::new();
        for relation in &self.relations {
            let object = relation
                .as_object()
                .ok_or_else(|| "shape model: relation is not an object".to_string())?;
            let from = object
                .get("from")
                .and_then(Value::as_str)
                .ok_or_else(|| "shape model: relation has no `from`".to_string())?;
            let kind = object
                .get("kind")
                .and_then(Value::as_str)
                .ok_or_else(|| "shape model: relation has no `kind`".to_string())?;
            let to = object
                .get("to")
                .and_then(Value::as_str)
                .ok_or_else(|| "shape model: relation has no `to`".to_string())?;
            let witness = object
                .get("witness")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("shape model: relation `{from}` has no witness"))?;
            if witness.trim().is_empty() {
                return Err(format!(
                    "shape model: relation `{from}` has an empty witness"
                ));
            }
            if !RELATION_KINDS.contains(&kind) {
                return Err(format!("shape model: unknown relation kind `{kind}`"));
            }
            if !seen.contains(from) {
                return Err(format!(
                    "shape model: relation `{from}` -> `{to}` has missing source"
                ));
            }
            if !seen.contains(to) && !to.starts_with("vocab:") {
                return Err(format!(
                    "shape model: relation `{from}` -> `{to}` has missing target"
                ));
            }
            outgoing.insert(from);
        }
        for shape in &self.shapes {
            if !outgoing.contains(shape.id.as_str()) {
                return Err(format!(
                    "shape model: orphan shape `{}` has no relation",
                    shape.id
                ));
            }
        }
        for section in &self.sections {
            if section.source.trim().is_empty()
                || section.source_hash.trim().is_empty()
                || section.start_line == 0
                || section.end_line < section.start_line
                || section.forms.is_empty()
            {
                return Err(
                    "shape model: section index entry has invalid source or range".to_string(),
                );
            }
            for (form, count) in &section.forms {
                if !matches!(form.as_str(), "rule" | "law" | "equation" | "conditional")
                    || *count == 0
                {
                    return Err(format!(
                        "shape model: section index entry has unknown form `{form}`"
                    ));
                }
            }
        }
        let expected = self.compute_id();
        if self.model_id != expected {
            return Err(format!(
                "shape model: model_id `{}` does not match payload `{expected}`",
                self.model_id
            ));
        }
        if self.parent_id.as_deref() == Some(self.model_id.as_str()) {
            return Err("shape model: parent_id equals model_id".to_string());
        }
        Ok(())
    }
}

impl ShapeRecord {
    pub fn new(
        scheme: impl Into<String>,
        slots: BTreeMap<String, String>,
        pattern: Value,
        provenance: Vec<ShapeProvenance>,
    ) -> Self {
        let mut record = Self {
            id: String::new(),
            scheme: scheme.into(),
            slots,
            pattern,
            premises: Vec::new(),
            conclusion: None,
            constraints: Vec::new(),
            provenance,
            tier: SHAPE_TIER.to_string(),
            scope: crate::privacy::Scope::Shared,
        };
        record.provenance.sort();
        record.provenance.dedup();
        record.id = record.compute_id();
        record
    }

    pub fn compute_id(&self) -> String {
        let payload = json!({
            "scheme": self.scheme,
            "slots": self.slots,
            "pattern": self.pattern,
            "premises": self.premises,
            "conclusion": self.conclusion,
            "constraints": self.constraints,
        });
        format!("shape_{}", short_digest(&canonical_json(&payload)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainedSource {
    pub path: String,
    pub hash: String,
    pub kind: String,
    pub extractor: String,
    pub shapes: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledger_event: Option<String>,
}

impl learn::CachedSource for TrainedSource {
    fn source_hash(&self) -> &str {
        &self.hash
    }

    fn source_kind(&self) -> &str {
        &self.kind
    }

    fn source_extractor(&self) -> &str {
        &self.extractor
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelReceipt {
    pub parent_id: Option<String>,
    pub model_id: String,
    #[serde(default)]
    pub added_shapes: Vec<String>,
    #[serde(default)]
    pub merged_shapes: Vec<String>,
    #[serde(default)]
    pub witness_digests: Vec<String>,
    #[serde(default)]
    pub refused_causes: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShapeManifest {
    pub version: u32,
    pub extractor: String,
    pub model_id: String,
    #[serde(default)]
    pub sources: BTreeMap<String, TrainedSource>,
    #[serde(default)]
    pub last_receipt: Option<ModelReceipt>,
    #[serde(default)]
    pub exchanges: Vec<crate::explore::ExchangeRecord>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub form_admissions: Vec<crate::form_admission::AdmissionReceipt>,
}

impl Default for ShapeManifest {
    fn default() -> Self {
        Self {
            version: MANIFEST_VERSION,
            extractor: MODEL_EXTRACTOR.to_string(),
            model_id: String::new(),
            sources: BTreeMap::new(),
            last_receipt: None,
            exchanges: Vec::new(),
            form_admissions: Vec::new(),
        }
    }
}

impl ShapeManifest {
    pub fn verify(&self) -> Result<(), String> {
        if self.version != MANIFEST_VERSION {
            return Err(format!(
                "shape manifest: unsupported version {} (expected {MANIFEST_VERSION})",
                self.version
            ));
        }
        for exchange in &self.exchanges {
            exchange.verify()?;
        }
        for receipt in &self.form_admissions {
            receipt.verify()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
pub struct TrainReport {
    pub model_id: String,
    pub parent_id: Option<String>,
    pub analyzed: usize,
    pub skipped: usize,
    pub refused: usize,
    pub shapes_added: usize,
    pub shapes_merged: usize,
    pub shapes_generalized: usize,
    pub shapes_total: usize,
    pub document_forms: usize,
    pub domain_forms_absorbed: usize,
    pub refused_causes: BTreeMap<String, usize>,
    pub model_path: PathBuf,
    pub manifest_path: PathBuf,
}

impl TrainReport {
    pub fn to_json(&self, target: &str) -> Value {
        json!({
            "status": "ok",
            "target": target,
            "model_id": self.model_id,
            "parent_id": self.parent_id,
            "analyzed": self.analyzed,
            "skipped": self.skipped,
            "refused": self.refused,
            "shapes_added": self.shapes_added,
            "shapes_merged": self.shapes_merged,
            "shapes_generalized": self.shapes_generalized,
            "shapes_total": self.shapes_total,
            "document_forms": self.document_forms,
            "domain_forms_absorbed": self.domain_forms_absorbed,
            "refused_causes": self.refused_causes,
            "model": self.model_path.display().to_string(),
            "manifest": self.manifest_path.display().to_string(),
        })
    }
}

pub fn model_dir(explicit: Option<&Path>) -> Result<PathBuf, String> {
    learn::resolve_model_dir(explicit)
}

pub fn model_paths(dir: &Path) -> (PathBuf, PathBuf) {
    (dir.join(MODEL_FILE), dir.join(MANIFEST_FILE))
}

pub fn load(dir: &Path) -> Result<Option<ShapeModel>, String> {
    let (path, _) = model_paths(dir);
    let Some(model) = learn::load_json::<ShapeModel>(&path)? else {
        return Ok(None);
    };
    model.verify()?;
    Ok(Some(model))
}

pub fn load_manifest(dir: &Path) -> Result<Option<ShapeManifest>, String> {
    let (_, path) = model_paths(dir);
    let Some(manifest) = learn::load_json::<ShapeManifest>(&path)? else {
        return Ok(None);
    };
    manifest.verify()?;
    Ok(Some(manifest))
}

/// Save the model and companion manifest atomically. Both temp files are
/// written first, so a serialize/disk failure leaves the old pair intact.
/// Save only the manifest after verifying it. Used by form admission receipts.
pub fn save_manifest(dir: &Path, manifest: &ShapeManifest) -> Result<(), String> {
    manifest.verify()?;
    let body = learn::json_body(manifest)?;
    learn::atomic_save(dir, MANIFEST_FILE, &body)
}

pub fn save(dir: &Path, model: &ShapeModel, manifest: &ShapeManifest) -> Result<(), String> {
    model.verify()?;
    manifest.verify()?;
    let model_body = learn::json_body(model)?;
    let manifest_body = learn::json_body(manifest)?;
    learn::atomic_save_pair(dir, MODEL_FILE, &model_body, MANIFEST_FILE, &manifest_body)
}

/// Train the model from explicit inputs. Unchanged hashes in the manifest are
/// skipped; changed/new sources are extracted and merged append-only.
pub fn train_inputs(model_dir: &Path, mut inputs: Vec<TrainInput>) -> Result<TrainReport, String> {
    if inputs.is_empty() {
        return Err("no supported code or documents to train".to_string());
    }
    let existing = load(model_dir)?;
    let mut manifest = load_manifest(model_dir)?.unwrap_or_default();
    let mut ledger = crate::ledger::load(model_dir)?.unwrap_or_default();
    let mut ledger_dirty = false;
    for record in &manifest.exchanges {
        if ledger
            .append_once(crate::ledger::LearningEvent::Exchange {
                record: record.clone(),
            })
            .1
        {
            ledger_dirty = true;
        }
    }
    let cache = learn::TrainCache::new(
        existing.as_ref().map(|model| model.model_id.as_str()),
        &manifest.extractor,
        &manifest.model_id,
        MODEL_EXTRACTOR,
    );
    let cache_valid = cache.valid;
    cache.prepare(&mut manifest.sources, &mut manifest.extractor);
    let old_model = existing.clone();
    let old_id = existing.as_ref().map(|model| model.model_id.clone());
    let mut model = existing.unwrap_or_else(ShapeModel::empty);
    inputs.sort_by(|left, right| left.key.cmp(&right.key));

    let mut report = TrainReport {
        model_id: model.model_id.clone(),
        parent_id: model.parent_id.clone(),
        shapes_total: model.shapes.len(),
        model_path: model_paths(model_dir).0,
        manifest_path: model_paths(model_dir).1,
        ..TrainReport::default()
    };
    let mut dirty = !cache_valid;
    let mut added_ids = Vec::new();
    let mut merged_ids = Vec::new();
    let mut witness_digests = Vec::new();
    for input in inputs {
        let content = match input.content {
            Ok(text) => text,
            Err(reason) => {
                report.refused += 1;
                *report.refused_causes.entry(reason).or_default() += 1;
                continue;
            }
        };
        let hash = crate::session::content_digest(content.as_bytes());
        let source_key = crate::privacy::source_ref(&input.kind, &input.key);
        if cache.hit(&manifest.sources, &source_key, &hash, &input.kind)
            && manifest
                .sources
                .get(&source_key)
                .and_then(|row| row.ledger_event.as_deref())
                .is_some_and(|event_id| ledger.events.iter().any(|record| record.id == event_id))
        {
            report.skipped += 1;
            continue;
        }
        let extracted = match extract_text(&input.path, &input.kind, &content) {
            Ok(shapes) if !shapes.is_empty() => shapes,
            Ok(_) => {
                report.refused += 1;
                *report
                    .refused_causes
                    .entry("no_shapes".to_string())
                    .or_default() += 1;
                continue;
            }
            Err(reason) => {
                report.refused += 1;
                *report.refused_causes.entry(reason).or_default() += 1;
                continue;
            }
        };
        // One passage is one span, not one repeated admission: group equal
        // shapes first, then sort provenance once per source. A book with
        // thousands of definition sentences merges into one record without an
        // O(n^2) provenance rebuild on every sentence.
        let mut grouped: BTreeMap<String, (ShapeRecord, BTreeSet<(String, String)>)> =
            BTreeMap::new();
        for shape in extracted {
            let (prepared, bindings) = shape.into_provenance(&source_key, &hash, &input.kind);
            let id = prepared.id.clone();
            if let Some((_, known_bindings)) = grouped.get_mut(&id) {
                // One source contributes one representative witness per shape;
                // repeated sentences are evidence of frequency, not a reason
                // to store thousands of duplicate provenance rows.
                known_bindings.extend(bindings);
            } else {
                grouped.insert(id, (prepared, bindings.into_iter().collect()));
            }
        }
        let count = grouped.len();
        for (_, (shape, bindings)) in grouped {
            let id = shape.id.clone();
            if let Err(reason) = admit_shape(&model, &shape) {
                report.refused += 1;
                *report
                    .refused_causes
                    .entry(format!("rejected:{reason}"))
                    .or_default() += 1;
                continue;
            }
            let (added, merged) = model.upsert(shape);
            if added {
                report.shapes_added += 1;
                added_ids.push(id.clone());
            }
            if merged {
                report.shapes_merged += 1;
                merged_ids.push(id.clone());
            }
            for (role, surface) in bindings {
                model.add_surface_binding(&id, &role, &surface, &hash);
            }
        }
        let normalized = learn::normalize_document(&content);
        let sections = section_index(&source_key, &hash, &input.kind, &normalized);
        model
            .sections
            .retain(|section| section.source != source_key || section.source_hash == hash);
        for section in sections {
            if !model.sections.contains(&section) {
                model.sections.push(section);
            }
        }
        witness_digests.push(hash.clone());
        let observe = crate::ledger::ObserveEvent {
            model: "shape-model".to_string(),
            schema: "shape".to_string(),
            source: source_key.clone(),
            source_hash: hash.clone(),
            evidence: format!("shape_source:{hash}"),
            units: count,
            claims: 0,
            references: 0,
            held_out_blocks: 0,
            held_out_matched: 0,
            admitted: true,
        };
        let (observe_id, added) =
            ledger.append_once(crate::ledger::LearningEvent::Observe { observe });
        if added {
            ledger_dirty = true;
        }
        manifest.sources.insert(
            source_key.clone(),
            TrainedSource {
                path: if source_key == input.key {
                    input.path.display().to_string()
                } else {
                    source_key.clone()
                },
                hash,
                kind: input.kind,
                extractor: MODEL_EXTRACTOR.to_string(),
                shapes: count,
                ledger_event: Some(observe_id),
            },
        );
        report.analyzed += 1;
        dirty = true;
    }
    if dirty || ledger_dirty || !model_dir.join(MODEL_FILE).exists() {
        let generalized = generalize_usage_shapes(&mut model)?;
        let construction_generalized = generalize_construction_shapes(&mut model)?;
        let family_generalized = generalize_family_shapes(&mut model)?;
        report.shapes_generalized = generalized + construction_generalized + family_generalized;
        model.normalize();
        let new_id = model.compute_id();
        model.model_id = new_id.clone();
        if let Some(old) = &old_model {
            replay_model(old, &model)?;
        }
        if old_id.as_deref() != Some(new_id.as_str()) {
            model.parent_id = old_id.clone();
        }
        manifest.model_id = model.model_id.clone();
        added_ids.sort();
        added_ids.dedup();
        merged_ids.sort();
        merged_ids.dedup();
        witness_digests.sort();
        witness_digests.dedup();
        manifest.last_receipt = Some(ModelReceipt {
            parent_id: model.parent_id.clone(),
            model_id: model.model_id.clone(),
            added_shapes: added_ids,
            merged_shapes: merged_ids,
            witness_digests,
            refused_causes: report.refused_causes.clone(),
        });
        manifest.exchanges = ledger.exchanges(Some("shape-model"));
        crate::ledger::repair_domain_projection(model_dir, &mut ledger)?;
        crate::ledger::append_shape_projection(&mut ledger, &model)?;
        crate::ledger::save(model_dir, &ledger)?;
        save(model_dir, &model, &manifest)?;
    } else if crate::ledger::append_shape_projection(&mut ledger, &model)? {
        crate::ledger::save(model_dir, &ledger)?;
    }
    report.model_id = model.model_id;
    report.parent_id = model.parent_id;
    report.shapes_total = model.shapes.len();
    report.document_forms = model
        .shapes
        .iter()
        .filter(|shape| shape.scheme == crate::form_blocks::DOCUMENT_SCHEME)
        .count();
    Ok(report)
}

fn domain_unit_form(kind: &str) -> Option<&'static str> {
    match kind {
        "definition" | "theorem" | "lemma" | "proposition" | "corollary" | "axiom" | "rule"
        | "conditional" | "equation" | "proof" => Some(match kind {
            "definition" => "definition",
            "theorem" => "theorem",
            "lemma" => "lemma",
            "proposition" => "proposition",
            "corollary" => "corollary",
            "axiom" => "axiom",
            "rule" => "rule",
            "conditional" => "conditional",
            "equation" => "equation",
            "proof" => "proof",
            _ => return None,
        }),
        "section" | "article" | "chapter" | "part" => Some("claim"),
        "element" | "attribute" => Some("reference"),
        "signature" | "component" => Some("component"),
        "command" | "option" => Some("command"),
        _ => None,
    }
}

fn domain_form_slots(form: &str) -> BTreeMap<String, String> {
    crate::shape_schema::slots(form)
        .unwrap_or_else(|| BTreeMap::from([("claim".to_string(), "clause".to_string())]))
}

/// Flow domain-discovered document forms back into the domain-neutral shape
/// model. Only generic form names, slots, and provenance spans flow; domain
/// names, kinds, laws, and concepts never enter the shape model.
pub fn absorb_domain_forms(
    dir: &Path,
    domain: &crate::domain::DomainModel,
) -> Result<usize, String> {
    let Some(mut model) = load(dir)? else {
        return Ok(0);
    };
    let mut manifest = load_manifest(dir)?.unwrap_or_default();
    let mut ledger = crate::ledger::load(dir)?.unwrap_or_default();
    let mut ledger_dirty = false;
    for record in &manifest.exchanges {
        if ledger
            .append_once(crate::ledger::LearningEvent::Exchange {
                record: record.clone(),
            })
            .1
        {
            ledger_dirty = true;
        }
    }
    let old_id = model.model_id.clone();
    let mut seen: BTreeSet<(String, String, String)> = BTreeSet::new();
    let mut changed = 0usize;
    let mut absorbed_sources: BTreeSet<String> = BTreeSet::new();
    let mut form_sources: BTreeSet<String> = BTreeSet::new();
    for evidence in domain
        .evidence
        .values()
        .filter(|evidence| evidence.admitted)
    {
        for unit in &evidence.units {
            let Some(form) = domain_unit_form(&unit.kind) else {
                continue;
            };
            form_sources.insert(evidence.source.clone());
            if !seen.insert((
                form.to_string(),
                evidence.source.clone(),
                evidence.source_hash.clone(),
            )) {
                continue;
            }
            let mut shape = ShapeRecord::new(
                form,
                domain_form_slots(form),
                json!({"form": form}),
                vec![ShapeProvenance {
                    source: crate::privacy::source_ref("domain", &evidence.source),
                    source_hash: evidence.source_hash.clone(),
                    kind: "domain".to_string(),
                    locator: unit.locator.clone(),
                }],
            );
            shape.id = shape.compute_id();
            let (added, merged) = model.upsert(shape);
            if added || merged {
                changed += 1;
                absorbed_sources.insert(evidence.source.clone());
            }
        }
    }
    if changed == 0 {
        if form_sources.is_empty()
            || manifest.exchanges.iter().any(|exchange| {
                exchange.teacher == "domain-model"
                    && exchange.student == "shape-model"
                    && exchange.teacher_model_id == domain.model_id
                    && exchange.kind == "domain_forms_to_shape"
            })
        {
            if ledger_dirty {
                crate::ledger::save(dir, &ledger)?;
            }
            return Ok(0);
        }
        let record = crate::explore::ExchangeRecord::new(
            "domain-model",
            "shape-model",
            &domain.model_id,
            "domain_forms_to_shape",
            "shape_model.domain_forms",
            0,
            &format!("absorbed=0;sources={}", form_sources.len()),
            form_sources.into_iter().collect(),
            true,
            true,
        );
        ledger.append_once(crate::ledger::LearningEvent::Exchange { record });
        manifest.exchanges = ledger.exchanges(Some("shape-model"));
        crate::ledger::repair_domain_projection(dir, &mut ledger)?;
        crate::ledger::append_shape_projection(&mut ledger, &model)?;
        crate::ledger::save(dir, &ledger)?;
        save(dir, &model, &manifest)?;
        return Ok(0);
    }
    model.normalize();
    let new_id = model.compute_id();
    if new_id == old_id {
        return Ok(0);
    }
    model.parent_id = Some(old_id);
    model.model_id = new_id.clone();
    manifest.model_id = new_id;
    let record = crate::explore::ExchangeRecord::new(
        "domain-model",
        "shape-model",
        &domain.model_id,
        "domain_forms_to_shape",
        "shape_model.domain_forms",
        changed,
        &format!("absorbed={changed};sources={}", absorbed_sources.len()),
        absorbed_sources.into_iter().collect(),
        true,
        true,
    );
    ledger.append_once(crate::ledger::LearningEvent::Exchange { record });
    manifest.exchanges = ledger.exchanges(Some("shape-model"));
    crate::ledger::repair_domain_projection(dir, &mut ledger)?;
    crate::ledger::append_shape_projection(&mut ledger, &model)?;
    crate::ledger::save(dir, &ledger)?;
    save(dir, &model, &manifest)?;
    Ok(changed)
}

/// Reject a candidate shape that contradicts an already admitted shape with the
/// same scheme/pattern and a different conclusion, or has an explicit
/// contradiction edge pointing at it. The caller leaves the model untouched on
/// refusal.
fn admit_shape(model: &ShapeModel, candidate: &ShapeRecord) -> Result<(), String> {
    let candidate_pattern = canonical_json(&candidate.pattern);
    for existing in &model.shapes {
        if existing.scheme == candidate.scheme
            && canonical_json(&existing.pattern) == candidate_pattern
            && existing.conclusion.is_some()
            && candidate.conclusion.is_some()
            && existing.conclusion != candidate.conclusion
        {
            return Err(format!("counterexample:{}", existing.id));
        }
    }
    for relation in &model.relations {
        if relation.get("kind").and_then(Value::as_str) == Some("contradicts")
            && relation.get("to").and_then(Value::as_str) == Some(candidate.id.as_str())
        {
            return Err("counterexample:contradicts-edge".to_string());
        }
    }
    Ok(())
}

/// Replay the previous model against the new one: every old shape and relation
/// must still be present with at least its old provenance. A new version may
/// add shapes/relations, never silently drop or rewrite admitted knowledge.
pub fn replay_model(old: &ShapeModel, new: &ShapeModel) -> Result<(), String> {
    old.verify()?;
    new.verify()?;
    for old_shape in &old.shapes {
        let Some(new_shape) = new.shapes.iter().find(|shape| shape.id == old_shape.id) else {
            return Err(format!("replay: shape `{}` disappeared", old_shape.id));
        };
        if new_shape.scheme != old_shape.scheme
            || canonical_json(&new_shape.pattern) != canonical_json(&old_shape.pattern)
            || new_shape.constraints != old_shape.constraints
        {
            return Err(format!("replay: shape `{}` changed payload", old_shape.id));
        }
        for provenance in &old_shape.provenance {
            if !new_shape.provenance.iter().any(|current| {
                current.source == provenance.source
                    && current.source_hash == provenance.source_hash
                    && current.kind == provenance.kind
            }) {
                return Err(format!(
                    "replay: shape `{}` lost provenance `{}`",
                    old_shape.id, provenance.source
                ));
            }
        }
    }
    for relation in &old.relations {
        if !new.relations.contains(relation) {
            return Err(format!(
                "replay: relation `{}` disappeared",
                relation.get("from").and_then(Value::as_str).unwrap_or("?")
            ));
        }
    }
    for binding in &old.surface_bindings {
        if !new.surface_bindings.contains(binding) {
            return Err(format!(
                "replay: surface binding for `{}` disappeared",
                binding.get("shape").and_then(Value::as_str).unwrap_or("?")
            ));
        }
    }
    Ok(())
}

fn value_to_core(value: &Value) -> CoreIR {
    match value {
        Value::Null => CoreIR::app("null", Vec::new()),
        Value::Bool(value) => CoreIR::app("bool", vec![CoreIR::lit(value.to_string())]),
        Value::Number(value) => CoreIR::app("number", vec![CoreIR::lit(value.to_string())]),
        Value::String(value) => CoreIR::app("string", vec![CoreIR::lit(value.clone())]),
        Value::Array(values) => CoreIR::app("array", values.iter().map(value_to_core).collect()),
        Value::Object(map) => {
            let fields = map
                .iter()
                .map(|(key, value)| {
                    CoreIR::app(
                        "field",
                        vec![
                            CoreIR::app("key", vec![CoreIR::lit(key.clone())]),
                            value_to_core(value),
                        ],
                    )
                })
                .collect();
            CoreIR::app("object", fields)
        }
    }
}

fn core_lit(core: &CoreIR) -> Option<&str> {
    match &core.node {
        CoreNode::Atom(CoreAtom::Lit(text)) => Some(text),
        _ => None,
    }
}

fn core_to_value(core: &CoreIR) -> Option<Value> {
    match &core.node {
        CoreNode::Atom(CoreAtom::Var(name)) => Some(json!({"$slot": name})),
        CoreNode::Atom(CoreAtom::Lit(text)) => Some(Value::String(text.clone())),
        CoreNode::Atom(CoreAtom::Place(name)) => Some(json!({"$slot": name})),
        CoreNode::App { op, args } if op == "null" && args.is_empty() => Some(Value::Null),
        CoreNode::App { op, args } if op == "bool" && args.len() == 1 => match core_lit(&args[0]) {
            Some(text) => text.parse::<bool>().ok().map(Value::Bool),
            None => core_to_value(&args[0]),
        },
        CoreNode::App { op, args } if op == "number" && args.len() == 1 => {
            match core_lit(&args[0]) {
                Some(text) => serde_json::from_str::<Value>(text).ok(),
                None => core_to_value(&args[0]),
            }
        }
        CoreNode::App { op, args } if op == "string" && args.len() == 1 => core_to_value(&args[0]),
        CoreNode::App { op, args } if op == "array" => Some(Value::Array(
            args.iter().filter_map(core_to_value).collect(),
        )),
        CoreNode::App { op, args } if op == "object" => {
            let mut map = serde_json::Map::new();
            for field in args {
                let CoreNode::App { op, args } = &field.node else {
                    return None;
                };
                if op != "field" || args.len() != 2 {
                    return None;
                }
                let CoreNode::App { op, args: key_args } = &args[0].node else {
                    return None;
                };
                if op != "key" || key_args.len() != 1 {
                    return None;
                }
                let key = core_lit(&key_args[0])?.to_string();
                map.insert(key, core_to_value(&args[1])?);
            }
            Some(Value::Object(map))
        }
        _ => None,
    }
}

fn collect_slot_vars(value: &Value, out: &mut BTreeMap<String, String>) {
    match value {
        Value::Object(map) => {
            if map.len() == 1
                && let Some(Value::String(name)) = map.get("$slot")
            {
                out.entry(name.clone())
                    .or_insert_with(|| "term".to_string());
                return;
            }
            for value in map.values() {
                collect_slot_vars(value, out);
            }
        }
        Value::Array(values) => {
            for value in values {
                collect_slot_vars(value, out);
            }
        }
        _ => {}
    }
}

/// Generalize pairs of usage `change_plan` shapes through the shared LGG law.
/// The generalized shape gets provenance from both parents and explicit
/// `generalizes` edges; it is admitted only if no counterexample exists.
fn generalize_usage_shapes(model: &mut ShapeModel) -> Result<usize, String> {
    let parents: Vec<ShapeRecord> = model
        .shapes
        .iter()
        .filter(|shape| shape.scheme == "change_plan")
        .cloned()
        .collect();
    if parents.len() < 2 {
        return Ok(0);
    }
    let mut added = 0usize;
    for left_at in 0..parents.len() {
        for right_at in (left_at + 1)..parents.len() {
            let left = &parents[left_at];
            let right = &parents[right_at];
            if canonical_json(&left.pattern) == canonical_json(&right.pattern) {
                continue;
            }
            let Some(generalization) = rheo_reason::anti_unify::generalize(
                &value_to_core(&left.pattern),
                &value_to_core(&right.pattern),
            ) else {
                continue;
            };
            let Some(pattern) = core_to_value(&generalization.term) else {
                continue;
            };
            if canonical_json(&pattern) == canonical_json(&left.pattern)
                || canonical_json(&pattern) == canonical_json(&right.pattern)
            {
                continue;
            }
            let mut slots = BTreeMap::new();
            collect_slot_vars(&pattern, &mut slots);
            let mut provenance = left.provenance.clone();
            provenance.extend(right.provenance.clone());
            provenance.sort();
            provenance.dedup();
            let candidate = ShapeRecord::new("change_plan", slots, pattern, provenance);
            if model.shapes.iter().any(|shape| shape.id == candidate.id) {
                continue;
            }
            if admit_shape(model, &candidate).is_err() {
                continue;
            }
            let id = candidate.id.clone();
            model.upsert(candidate);
            for parent in [left, right] {
                let edge = json!({
                    "from": id,
                    "kind": "generalizes",
                    "to": parent.id,
                    "witness": format!("lgg:{}", parent.id),
                });
                if !model.relations.contains(&edge) {
                    model.relations.push(edge);
                }
            }
            added += 1;
        }
    }
    Ok(added)
}

/// Generalize pairs of construction loops through the shared LGG law. Every
/// candidate must specialize back to both witnesses before admission; the
/// generalized shape gets witnessed `generalizes` edges and keeps no source
/// identifiers or literals (the pattern is the role skeleton alone).
fn generalize_construction_shapes(model: &mut ShapeModel) -> Result<usize, String> {
    let parents: Vec<ShapeRecord> = model
        .shapes
        .iter()
        .filter(|shape| shape.scheme == "construction")
        .cloned()
        .collect();
    if parents.len() < 2 {
        return Ok(0);
    }
    let mut added = 0usize;
    for left_at in 0..parents.len() {
        for right_at in (left_at + 1)..parents.len() {
            let left = &parents[left_at];
            let right = &parents[right_at];
            let Some(left_core_value) = left.pattern.get("core") else {
                continue;
            };
            let Some(right_core_value) = right.pattern.get("core") else {
                continue;
            };
            if canonical_json(left_core_value) == canonical_json(right_core_value) {
                continue;
            }
            let left_core = value_to_core(left_core_value);
            let right_core = value_to_core(right_core_value);
            let Some(generalization) = rheo_reason::anti_unify::generalize(&left_core, &right_core)
            else {
                continue;
            };
            if rheo_reason::anti_unify::apply(&generalization.term, &generalization.left).key()
                != left_core.key()
                || rheo_reason::anti_unify::apply(&generalization.term, &generalization.right).key()
                    != right_core.key()
            {
                continue;
            }
            let Some(core) = core_to_value(&generalization.term) else {
                continue;
            };
            let mut slots = construction_slots();
            collect_slot_vars(&core, &mut slots);
            let common_constraints: Vec<String> = left
                .constraints
                .iter()
                .filter(|constraint| right.constraints.contains(constraint))
                .cloned()
                .collect();
            let mut constraints = if common_constraints.is_empty() {
                vec![
                    "loop_body_repeats".to_string(),
                    "phases_sequential".to_string(),
                    "state_shared".to_string(),
                ]
            } else {
                common_constraints
            };
            if !constraints.iter().any(|item| item == "phases_sequential") {
                constraints.push("phases_sequential".to_string());
            }
            let pattern = json!({
                "kind": "construction",
                "name": "generalized_loop",
                "generalized": true,
                "phases": [],
                "core": core,
            });
            let mut provenance = left.provenance.clone();
            provenance.extend(right.provenance.clone());
            provenance.sort();
            provenance.dedup();
            let mut candidate = ShapeRecord::new("construction", slots, pattern, provenance);
            candidate.constraints = constraints;
            candidate.id = candidate.compute_id();
            if verify_construction_shape(&candidate).is_err() {
                continue;
            }
            if model.shapes.iter().any(|shape| shape.id == candidate.id) {
                continue;
            }
            if admit_shape(model, &candidate).is_err() {
                continue;
            }
            let id = candidate.id.clone();
            model.upsert(candidate);
            for parent in [left, right] {
                let edge = json!({
                    "from": id,
                    "kind": "generalizes",
                    "to": parent.id,
                    "witness": format!("lgg:{}", parent.id),
                });
                if !model.relations.contains(&edge) {
                    model.relations.push(edge);
                }
            }
            added += 1;
        }
    }
    Ok(added)
}

const FAMILY_GENERALIZE_SCHEMES: &[&str] = &[
    "operation",
    "claim",
    "argument",
    "definition",
    "contrast",
    "example",
    "query",
    "conditional",
    "rule",
    "law",
    "equation",
];

/// Generalize pairs of same-scheme prose/form shapes with the shared LGG law.
/// Every generalized node keeps both parents' provenance and emits witnessed
/// `generalizes` (child -> parent) and `specializes` (parent -> child) edges.
fn generalize_family_shapes(model: &mut ShapeModel) -> Result<usize, String> {
    let mut added = 0usize;
    let generalized: BTreeSet<String> = model
        .relations
        .iter()
        .filter(|relation| relation.get("kind").and_then(Value::as_str) == Some("specializes"))
        .filter_map(|relation| relation.get("to").and_then(Value::as_str))
        .map(str::to_string)
        .collect();
    for scheme in FAMILY_GENERALIZE_SCHEMES {
        let parents: Vec<ShapeRecord> = model
            .shapes
            .iter()
            .filter(|shape| shape.scheme == *scheme && !generalized.contains(&shape.id))
            .filter(|shape| {
                *scheme != "operation"
                    || shape.pattern.get("listing_backed").and_then(Value::as_bool) == Some(true)
            })
            .cloned()
            .collect();
        for left_at in 0..parents.len() {
            for right_at in (left_at + 1)..parents.len() {
                let left = &parents[left_at];
                let right = &parents[right_at];
                if canonical_json(&left.pattern) == canonical_json(&right.pattern) {
                    continue;
                }
                let Some(generalization) = rheo_reason::anti_unify::generalize(
                    &value_to_core(&left.pattern),
                    &value_to_core(&right.pattern),
                ) else {
                    continue;
                };
                let Some(pattern) = core_to_value(&generalization.term) else {
                    continue;
                };
                if canonical_json(&pattern) == canonical_json(&left.pattern)
                    || canonical_json(&pattern) == canonical_json(&right.pattern)
                {
                    continue;
                }
                let mut slots = BTreeMap::new();
                collect_slot_vars(&pattern, &mut slots);
                let mut provenance = left.provenance.clone();
                provenance.extend(right.provenance.clone());
                provenance.sort();
                provenance.dedup();
                let mut candidate = ShapeRecord::new(*scheme, slots, pattern, provenance);
                candidate.id = candidate.compute_id();
                if model.shapes.iter().any(|shape| shape.id == candidate.id) {
                    continue;
                }
                if admit_shape(model, &candidate).is_err() {
                    continue;
                }
                let id = candidate.id.clone();
                model.upsert(candidate);
                for parent in [left, right] {
                    for (kind, from, to, witness) in [
                        (
                            "generalizes",
                            id.clone(),
                            parent.id.clone(),
                            format!("lgg:{}", parent.id),
                        ),
                        (
                            "specializes",
                            parent.id.clone(),
                            id.clone(),
                            format!("specialize:{}", parent.id),
                        ),
                    ] {
                        let edge =
                            json!({"from": from, "kind": kind, "to": to, "witness": witness});
                        if !model.relations.contains(&edge) {
                            model.relations.push(edge);
                        }
                    }
                }
                added += 1;
            }
        }
    }
    Ok(added)
}

/// Train recursively over a directory of code and docs.
pub fn train_dir(model_dir: &Path, dir: &Path) -> Result<TrainReport, String> {
    let root = dir
        .canonicalize()
        .map_err(|error| format!("{}: {error}", dir.display()))?;
    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }
    let inputs = collect_dir_inputs(&root)?;
    train_inputs(model_dir, inputs)
}

fn collect_dir_inputs(root: &Path) -> Result<Vec<TrainInput>, String> {
    learn::directory_inputs(root, "dir", true)
}

pub fn is_trainable_path(path: &Path) -> bool {
    learn::is_trainable_path(path)
}

/// Collect the global library's text documents as training inputs. One shared
/// collector resolves PDF text mirrors for both models.
pub fn library_inputs() -> Result<Vec<TrainInput>, String> {
    learn::library_inputs()
}

fn extract_text(path: &Path, kind: &str, text: &str) -> Result<Vec<ShapeDraft>, String> {
    if kind == "usage" {
        extract_usage(text)
    } else if is_code_path(path) {
        extract_code(path, text)
    } else if is_doc_path(path) {
        extract_doc(text)
    } else {
        Err("unsupported_source".to_string())
    }
}

/// Collect applied plan receipts under `.rheo/plans` as gated usage episodes.
/// Only receipts with an applied status and a passed witness are admitted; the
/// diff and shell/oracle command text are never stored.
pub fn usage_inputs(root: &Path) -> Result<Vec<TrainInput>, String> {
    let plans = root.join(".rheo/plans");
    if !plans.is_dir() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    collect_receipt_files(&plans, &mut files)?;
    files.sort();
    Ok(files
        .into_iter()
        .map(|path| {
            let key = format!("usage:{}", path.display());
            let content = fs::read_to_string(&path).map_err(|error| error.to_string());
            TrainInput {
                key,
                path,
                kind: "usage".to_string(),
                content,
            }
        })
        .collect())
}

fn collect_receipt_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_receipt_files(&path, out)?;
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext == "json")
        {
            out.push(path);
        }
    }
    Ok(())
}

fn extract_usage(text: &str) -> Result<Vec<ShapeDraft>, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|_| "malformed_usage_receipt".to_string())?;
    if value.get("semantics").and_then(Value::as_str) != Some("change-plan/v1") {
        return Err("not_change_plan_receipt".to_string());
    }
    if value.get("status").and_then(Value::as_str) != Some("applied") {
        return Err("usage_receipt_not_applied".to_string());
    }
    let Some(witness) = value.get("witness").and_then(Value::as_object) else {
        return Err("usage_receipt_without_witness".to_string());
    };
    if witness.get("outcome").and_then(Value::as_str) != Some("passed") {
        return Err("usage_receipt_witness_not_passed".to_string());
    }
    let rows = value
        .get("rows")
        .and_then(Value::as_array)
        .ok_or_else(|| "usage_receipt_without_rows".to_string())?;
    let mut kinds: BTreeSet<String> = BTreeSet::new();
    let mut bases: BTreeSet<String> = BTreeSet::new();
    let mut file_classes: BTreeSet<String> = BTreeSet::new();
    let mut effects: BTreeSet<String> = BTreeSet::new();
    let mut contract_statuses: BTreeSet<String> = BTreeSet::new();
    let mut file_count = 0usize;
    for row in rows {
        if let Some(kind) = row.get("kind").and_then(Value::as_str) {
            kinds.insert(kind.to_string());
        }
        if let Some(basis) = row.get("basis").and_then(Value::as_str) {
            bases.insert(basis.to_string());
        }
        if let Some(status) = row
            .get("contract")
            .and_then(|contract| contract.get("status"))
            .and_then(Value::as_str)
        {
            contract_statuses.insert(status.to_string());
        }
        if let Some(items) = row
            .get("contract")
            .and_then(|contract| contract.get("effects"))
            .and_then(Value::as_array)
        {
            for effect in items.iter().filter_map(Value::as_str) {
                effects.insert(effect.to_string());
            }
        }
        if let Some(files) = row.get("files").and_then(Value::as_array) {
            file_count += files.len();
            for file in files
                .iter()
                .filter_map(|item| item.get("path").and_then(Value::as_str))
            {
                let path = Path::new(file);
                file_classes.insert(if is_code_path(path) {
                    "code".to_string()
                } else if is_doc_path(path) {
                    "doc".to_string()
                } else {
                    "other".to_string()
                });
            }
        }
    }
    if kinds.is_empty() {
        return Err("usage_receipt_without_row_kinds".to_string());
    }
    let mut slots = BTreeMap::new();
    slots.insert("rows".to_string(), "change_rows".to_string());
    let pattern = json!({
        "kind": "plan",
        "row_kinds": kinds.into_iter().collect::<Vec<_>>(),
        "basis": bases.into_iter().collect::<Vec<_>>(),
        "file_classes": file_classes.into_iter().collect::<Vec<_>>(),
        "effects": effects.into_iter().collect::<Vec<_>>(),
        "contract_statuses": contract_statuses.into_iter().collect::<Vec<_>>(),
        "file_count": file_count,
        "oracle_scope": witness.get("scope").and_then(Value::as_str).unwrap_or("unknown"),
        "baseline": witness.get("baseline").and_then(Value::as_str).unwrap_or("unknown"),
        "red_before": witness.get("red_before").and_then(Value::as_str).unwrap_or("unknown"),
        "status": "applied",
    });
    let plan_id = value
        .get("plan_id")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    Ok(vec![ShapeDraft::simple(
        "change_plan",
        slots,
        pattern,
        format!("plan:{plan_id}"),
    )])
}

fn extract_doc(text: &str) -> Result<Vec<ShapeDraft>, String> {
    let normalized = learn::normalize_document(text);
    let graph = rheo_read::discourse::read("train", &normalized);
    let mut drafts = Vec::new();
    for passage in graph.passages {
        let scheme = match &passage.relation {
            rheo_read::discourse::Relation::Definition { .. } => "definition",
            rheo_read::discourse::Relation::Argument { .. } => "argument",
            rheo_read::discourse::Relation::Contrast { .. } => "contrast",
            rheo_read::discourse::Relation::Example { .. } => "example",
            rheo_read::discourse::Relation::Question { .. } => "query",
            rheo_read::discourse::Relation::Claim { .. } => "claim",
        };
        let (pattern, slots) = prose_pattern(&passage.text, &passage.relation);
        let mut draft = ShapeDraft::simple(
            scheme,
            slots,
            pattern,
            format!("line:{}", passage.cite.line),
        );
        attach_surface_cues(&mut draft, scheme, &passage.text);
        drafts.push(draft);
        if rheo_reason::spec::split_condition(&passage.text).is_some() {
            let mut draft = ShapeDraft::simple(
                "conditional",
                crate::shape_schema::slots("conditional").unwrap_or_default(),
                json!({"relation": "conditional"}),
                format!("line:{}", passage.cite.line),
            );
            attach_surface_cues(&mut draft, "conditional", &passage.text);
            drafts.push(draft);
        }
    }
    if let Some(construction) = construction_from_prose(&normalized) {
        drafts.push(construction);
    }
    for (index, line) in normalized.lines().enumerate() {
        let Some(form) = line_form_kind(line) else {
            continue;
        };
        let slots = crate::shape_schema::slots(form).unwrap_or_default();
        let mut draft = ShapeDraft::simple(
            form,
            slots,
            json!({"form": form}),
            format!("line:{}", index + 1),
        );
        attach_surface_cues(&mut draft, form, line);
        drafts.push(draft);
    }
    drafts.extend(program_drafts(&normalized));
    drafts.extend(document_form_drafts(&normalized));
    Ok(drafts)
}

/// Convert domain-neutral section block skeletons into shape drafts. Only
/// block roles, slots, generic vocabulary tokens and spans are stored.
fn document_form_drafts(text: &str) -> Vec<ShapeDraft> {
    crate::form_blocks::extract(text)
        .into_iter()
        .map(|draft| {
            let mut shape = ShapeDraft::simple(
                crate::form_blocks::DOCUMENT_SCHEME,
                draft.shape_slots(),
                draft.shape_pattern(),
                draft.locator.clone(),
            );
            shape.bindings = draft.token_bindings();
            shape.constraints = draft.constraints;
            shape
        })
        .collect()
}

fn verify_document_form_shape(shape: &ShapeRecord) -> Result<(), String> {
    let object = shape
        .pattern
        .as_object()
        .ok_or_else(|| format!("shape model: document form `{}` is not an object", shape.id))?;
    for key in object.keys() {
        if !matches!(key.as_str(), "scheme" | "name" | "blocks" | "expression") {
            return Err(format!(
                "shape model: document form `{}` has unexpected field `{key}`",
                shape.id
            ));
        }
    }
    let blocks: Vec<&str> = object
        .get("blocks")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("shape model: document form `{}` has no blocks", shape.id))?
        .iter()
        .map(|value| {
            value.as_str().ok_or_else(|| {
                format!(
                    "shape model: document form `{}` has a non-string block",
                    shape.id
                )
            })
        })
        .collect::<Result<_, _>>()?;
    if blocks.is_empty()
        || blocks
            .iter()
            .any(|role| !crate::form_blocks::is_block_role(role))
    {
        return Err(format!(
            "shape model: document form `{}` has an unknown block role",
            shape.id
        ));
    }
    let name = object
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("shape model: document form `{}` has no name", shape.id))?;
    if !name.starts_with("doc_") {
        return Err(format!(
            "shape model: document form `{}` has invalid name `{name}`",
            shape.id
        ));
    }
    for role in &blocks {
        if shape.slots.get(*role).map(String::as_str) != Some(*role) {
            return Err(format!(
                "shape model: document form `{}` is missing slot `{role}`",
                shape.id
            ));
        }
    }
    let expected_expression = format!("blocks: {}", blocks.join(" -> "));
    if object.get("expression").and_then(Value::as_str) != Some(expected_expression.as_str()) {
        return Err(format!(
            "shape model: document form `{}` expression does not match its blocks",
            shape.id
        ));
    }
    if shape
        .constraints
        .iter()
        .any(|constraint| !constraint.starts_with("order:") || !constraint.contains("_before_"))
    {
        return Err(format!(
            "shape model: document form `{}` has an invalid order constraint",
            shape.id
        ));
    }
    Ok(())
}

/// Learn listing-backed operation and construction shapes from a document.
///
/// The code listing itself goes through the same code adapter path as a `.rs`
/// file; its lines are re-anchored to the document's source line numbers.
/// Declared API/effect cues add operation shapes and a role-phase construction
/// shape with the actual API surface kept only as surface bindings.
fn program_drafts(text: &str) -> Vec<ShapeDraft> {
    let lines: Vec<&str> = text.lines().collect();
    let mut drafts = Vec::new();
    for listing in crate::program::code_listings(&lines) {
        let path = Path::new(&listing.path);
        if let Ok(mut extracted) = extract_code(path, &listing.code) {
            for draft in &mut extracted {
                if let Some(rest) = draft.locator.strip_prefix("line:")
                    && let Ok(line) = rest.parse::<usize>()
                    && let Some(actual) = listing.line_numbers.get(line.saturating_sub(1))
                {
                    draft.locator = format!("line:{actual}");
                }
            }
            drafts.extend(extracted);
        }
        let witnesses = crate::program::effect_witnesses(&lines, &listing);
        if witnesses.is_empty() {
            continue;
        }
        let mut seen_operations: BTreeSet<(&str, &str)> = BTreeSet::new();
        for witness in &witnesses {
            if !seen_operations.insert((witness.api, witness.effect)) {
                continue;
            }
            let slots = BTreeMap::from([
                ("operation".to_string(), "term".to_string()),
                ("effect".to_string(), "effect".to_string()),
            ]);
            let pattern = json!({
                "scheme": "effects",
                "listing_backed": true,
                "effects": [{
                    "kind": witness.role,
                    "declaration": witness.effect_kind,
                    "form": witness.effect,
                    "has_binders": false,
                    "arity": [],
                }],
            });
            let mut draft = ShapeDraft::simple(
                "operation",
                slots,
                pattern,
                format!("line:{}", witness.code_line),
            );
            draft
                .bindings
                .push(("role".to_string(), witness.surface.to_string()));
            drafts.push(draft);
        }
        let mut phases: Vec<String> = Vec::new();
        for witness in &witnesses {
            if !phases.iter().any(|phase| phase == witness.role) {
                phases.push(witness.role.to_string());
            }
        }
        if phases.is_empty() {
            continue;
        }
        let slots = BTreeMap::from([("state".to_string(), "ProgramState".to_string())]);
        let mut items = vec![json!({"node": "init", "slot": "state"})];
        for phase in &phases {
            items.push(json!({"node": "app", "role": phase, "arg": "state"}));
        }
        let pattern = json!({
            "kind": "construction",
            "name": format!("program_{}", phases.join("_")),
            "phases": phases,
            "core": {"node": "seq", "items": items},
        });
        let mut draft = ShapeDraft::simple(
            "construction",
            slots,
            pattern,
            format!("line:{}", listing.start_line),
        );
        draft.constraints = vec!["phases_sequential".to_string(), "state_shared".to_string()];
        for witness in &witnesses {
            draft
                .bindings
                .push((witness.role.to_string(), witness.surface.to_string()));
        }
        drafts.push(draft);
    }
    drafts
}

fn prose_pattern(
    sentence: &str,
    relation: &rheo_read::discourse::Relation,
) -> (Value, BTreeMap<String, String>) {
    if let Ok(spec) = rheo_reason::spec::project_prose("shape", sentence)
        && !spec.effects.is_empty()
    {
        return effect_pattern(&spec);
    }
    let mut slots = BTreeMap::new();
    let pattern = match relation {
        rheo_read::discourse::Relation::Definition { .. } => {
            slots.insert("term".to_string(), "entity".to_string());
            slots.insert("definiens".to_string(), "clause".to_string());
            json!({"relation": "definition"})
        }
        rheo_read::discourse::Relation::Argument { premise_cite, .. } => {
            slots.insert("premise".to_string(), "clause".to_string());
            slots.insert("conclusion".to_string(), "clause".to_string());
            json!({"relation": "argument", "separate_premise": premise_cite.is_some()})
        }
        rheo_read::discourse::Relation::Contrast { .. } => {
            slots.insert("left".to_string(), "clause".to_string());
            slots.insert("right".to_string(), "clause".to_string());
            json!({"relation": "contrast"})
        }
        rheo_read::discourse::Relation::Example { .. } => {
            slots.insert("concept".to_string(), "entity".to_string());
            slots.insert("instance".to_string(), "clause".to_string());
            json!({"relation": "example"})
        }
        rheo_read::discourse::Relation::Question { .. } => {
            slots.insert("question".to_string(), "clause".to_string());
            json!({"relation": "question"})
        }
        rheo_read::discourse::Relation::Claim { .. } => {
            slots.insert("claim".to_string(), "clause".to_string());
            json!({"relation": "claim"})
        }
    };
    (pattern, slots)
}

fn effect_pattern(spec: &rheo_reason::spec::Spec) -> (Value, BTreeMap<String, String>) {
    let mut slots = BTreeMap::new();
    let mut effects = Vec::new();
    for (index, effect) in spec.effects.iter().enumerate() {
        let mut kinds = Vec::new();
        if !effect.subject.is_empty() {
            slots.insert(format!("e{index}.subject"), "term".to_string());
            kinds.push("subject");
        }
        if !effect.relation.is_empty() {
            slots.insert(format!("e{index}.relation"), "relation".to_string());
            kinds.push("relation");
        }
        if !effect.object.is_empty() {
            slots.insert(format!("e{index}.object"), "value".to_string());
            kinds.push("object");
        }
        effects.push(json!({
            "kind": effect.kind,
            "declaration": effect.declaration,
            "form": effect.form,
            "has_binders": !effect.binders.is_empty(),
            "arity": kinds,
        }));
    }
    (json!({"scheme": "effects", "effects": effects}), slots)
}

fn role_of_call(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    if lower.contains("requestanimationframe")
        || lower.contains("addeventlistener")
        || lower.contains("setinterval")
    {
        return None;
    }
    let input = ["poll", "input", "controller", "read", "event"];
    let logic = ["resolve", "update", "logic", "tick", "step", "physics"];
    let render = ["render", "draw", "present", "frame", "flush"];
    if input.iter().any(|cue| lower.contains(cue)) {
        Some("input")
    } else if logic.iter().any(|cue| lower.contains(cue)) {
        Some("logic")
    } else if render.iter().any(|cue| lower.contains(cue)) {
        Some("render")
    } else {
        None
    }
}

fn call_names(body: &str) -> Vec<String> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if !(bytes[index].is_ascii_alphabetic() || bytes[index] == b'_') {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
        {
            index += 1;
        }
        let name = &body[start..index];
        let mut next = index;
        while next < bytes.len() && bytes[next].is_ascii_whitespace() {
            next += 1;
        }
        if next < bytes.len() && bytes[next] == b'(' {
            out.push(name.to_string());
        }
    }
    out
}

fn loop_body(slice: &str) -> Option<String> {
    let lines: Vec<&str> = slice.lines().collect();
    for (line_at, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let python_loop = (trimmed.starts_with("while ") || trimmed.starts_with("for "))
            && trimmed.ends_with(':');
        if python_loop {
            let indent = line.len() - trimmed.len();
            let mut body = String::new();
            for next in lines.iter().skip(line_at + 1) {
                let next_trimmed = next.trim_start();
                if !next_trimmed.is_empty() {
                    let next_indent = next.len() - next_trimmed.len();
                    if next_indent <= indent {
                        break;
                    }
                }
                body.push_str(next);
                body.push('\n');
            }
            return Some(body);
        }
        if trimmed.starts_with("loop")
            || trimmed.starts_with("while ")
            || trimmed.starts_with("while(")
            || trimmed.starts_with("for ")
            || trimmed.starts_with("for(")
        {
            let open = line.find('{')?;
            let offset = slice
                .lines()
                .take(line_at)
                .map(|line| line.len() + 1)
                .sum::<usize>()
                + open;
            let close = rheo_reason::adapter::matching_brace(slice, offset)?;
            return Some(slice[offset + 1..close].to_string());
        }
    }
    None
}

fn construction_pattern(phases: &[String]) -> Value {
    let name = if phases == ["input", "logic", "render"] {
        "game_loop".to_string()
    } else {
        format!("loop_{}", phases.join("_"))
    };
    let items: Vec<Value> = phases
        .iter()
        .map(|phase| {
            let arg = match phase.as_str() {
                "input" => "input",
                "logic" => "rules",
                "render" => "render",
                other => other,
            };
            json!({"node": "app", "role": phase, "arg": arg})
        })
        .collect();
    json!({
        "kind": "construction",
        "name": name,
        "phases": phases,
        "core": {
            "node": "seq",
            "items": [
                {"node": "init", "slot": "state"},
                {
                    "node": "loop",
                    "condition": {"node": "slot", "name": "running"},
                    "body": {"node": "seq", "items": items}
                }
            ]
        }
    })
}

fn construction_slots() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("state".to_string(), "GameState".to_string()),
        ("input".to_string(), "InputSource".to_string()),
        (
            "rules".to_string(),
            "(GameState, Input) -> GameState".to_string(),
        ),
        ("render".to_string(), "(GameState, Frame) -> ()".to_string()),
        ("running".to_string(), "() -> bool".to_string()),
    ])
}

fn construction_constraints(phases: &[String]) -> Vec<String> {
    let mut constraints = vec![
        "loop_body_repeats".to_string(),
        "phases_sequential".to_string(),
        "state_shared".to_string(),
    ];
    let position = |role: &str| phases.iter().position(|phase| phase == role);
    if position("input") < position("logic") && position("input").is_some() {
        constraints.push("input_before_logic".to_string());
    }
    if position("logic") < position("render") && position("logic").is_some() {
        constraints.push("logic_before_render".to_string());
    }
    constraints
}

fn construction_from_slice(
    slice: &str,
    function_line: usize,
    language: rheo_code::code_reader::Language,
) -> Option<ShapeDraft> {
    let event_callback = ["requestAnimationFrame", "addEventListener", "setInterval"]
        .iter()
        .any(|cue| slice.contains(cue));
    let body = match loop_body(slice) {
        Some(body) => body,
        None if event_callback => {
            let open = slice.find('{')?;
            slice[open + 1..].to_string()
        }
        None => return None,
    };
    let mut phases = Vec::new();
    for call in call_names(&body) {
        let Some(role) = role_of_call(&call) else {
            continue;
        };
        if phases.iter().any(|known| known == role) {
            continue;
        }
        phases.push(role.to_string());
    }
    if !phases.iter().any(|role| role == "input")
        || !phases.iter().any(|role| role == "logic")
        || !phases.iter().any(|role| role == "render")
    {
        return None;
    }
    let language = language.name().to_ascii_lowercase();
    let surface = if event_callback {
        format!("{language}:event_callback")
    } else {
        format!("{language}:manual_loop")
    };
    let bindings = phases
        .iter()
        .map(|role| (role.clone(), surface.clone()))
        .collect();
    Some(ShapeDraft {
        scheme: "construction".to_string(),
        slots: construction_slots(),
        pattern: construction_pattern(&phases),
        locator: format!("line:{function_line}"),
        constraints: construction_constraints(&phases),
        bindings,
    })
}

fn construction_from_prose(text: &str) -> Option<ShapeDraft> {
    let lower = text.to_ascii_lowercase();
    if [
        "movie",
        "film",
        "novel",
        "fiction",
        "fictional",
        "story",
        "plot",
        "character",
        "once upon",
        "no input",
        "no render",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
    {
        return None;
    }
    let loop_cue = [
        "game loop",
        "render loop",
        "each tick",
        "every tick",
        "each frame",
        "every frame",
        "per tick",
        "while running",
        "repeatedly",
    ]
    .iter()
    .any(|cue| lower.contains(cue));
    if !loop_cue {
        return None;
    }
    let input_at = text.find("input").or_else(|| text.find("poll"));
    let logic_at = text
        .find("logic")
        .or_else(|| text.find("update state"))
        .or_else(|| text.find("resolve"));
    let render_at = text.find("render").or_else(|| text.find("draw"));
    let (Some(input_at), Some(logic_at), Some(render_at)) = (input_at, logic_at, render_at) else {
        return None;
    };
    let mut ordered = [
        (input_at, "input".to_string()),
        (logic_at, "logic".to_string()),
        (render_at, "render".to_string()),
    ];
    ordered.sort_by_key(|(at, _)| *at);
    let phases: Vec<String> = ordered.into_iter().map(|(_, phase)| phase).collect();
    let line = text
        .lines()
        .position(|line| {
            let lower = line.to_ascii_lowercase();
            ["input", "logic", "render", "poll", "draw"]
                .iter()
                .filter(|cue| lower.contains(**cue))
                .count()
                >= 2
        })
        .map(|index| index + 1)
        .unwrap_or(1);
    Some(ShapeDraft {
        scheme: "construction".to_string(),
        slots: construction_slots(),
        pattern: construction_pattern(&phases),
        locator: format!("line:{line}"),
        constraints: construction_constraints(&phases),
        bindings: phases
            .iter()
            .map(|role| (role.clone(), "prose:role_sequence".to_string()))
            .collect(),
    })
}

fn verify_construction_node(node: &Value, slots: &BTreeMap<String, String>) -> Result<(), String> {
    let object = node
        .as_object()
        .ok_or_else(|| "shape model: construction core node is not an object".to_string())?;
    let kind = object
        .get("node")
        .and_then(Value::as_str)
        .ok_or_else(|| "shape model: construction core node has no kind".to_string())?;
    match kind {
        "seq" => {
            let items = object
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| "shape model: construction seq has no items".to_string())?;
            if items.is_empty() {
                return Err("shape model: construction seq is empty".to_string());
            }
            for item in items {
                verify_construction_node(item, slots)?;
            }
        }
        "init" => {
            let slot = object
                .get("slot")
                .and_then(Value::as_str)
                .ok_or_else(|| "shape model: construction init has no slot".to_string())?;
            if !slots.contains_key(slot) {
                return Err(format!(
                    "shape model: construction init names undeclared slot `{slot}`"
                ));
            }
        }
        "loop" => {
            let condition = object
                .get("condition")
                .ok_or_else(|| "shape model: construction loop has no condition".to_string())?;
            verify_construction_node(condition, slots)?;
            let body = object
                .get("body")
                .ok_or_else(|| "shape model: construction loop has no body".to_string())?;
            verify_construction_node(body, slots)?;
        }
        "slot" => {
            let name = object
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "shape model: construction slot has no name".to_string())?;
            if !slots.contains_key(name) {
                return Err(format!(
                    "shape model: construction core names undeclared slot `{name}`"
                ));
            }
        }
        "app" => {
            for key in ["role", "arg"] {
                let field = object
                    .get(key)
                    .ok_or_else(|| format!("shape model: construction app has no {key}"))?;
                if let Some(text) = field.as_str() {
                    if text.trim().is_empty() {
                        return Err(format!("shape model: construction app has empty {key}"));
                    }
                } else if let Some(slot) = field.get("$slot").and_then(Value::as_str) {
                    if !slots.contains_key(slot) {
                        return Err(format!(
                            "shape model: construction app names undeclared slot `{slot}`"
                        ));
                    }
                } else {
                    return Err(format!(
                        "shape model: construction app {key} is not a role or slot"
                    ));
                }
                if key == "arg"
                    && let Some(text) = field.as_str()
                    && !slots.contains_key(text)
                {
                    return Err(format!(
                        "shape model: construction app names undeclared slot `{text}`"
                    ));
                }
            }
        }
        "branch" => {
            for key in ["guard", "then", "other"] {
                let child = object
                    .get(key)
                    .ok_or_else(|| format!("shape model: construction branch has no `{key}`"))?;
                verify_construction_node(child, slots)?;
            }
        }
        other => {
            return Err(format!(
                "shape model: unknown construction core node `{other}`"
            ));
        }
    }
    Ok(())
}

fn verify_construction_shape(shape: &ShapeRecord) -> Result<(), String> {
    if shape.slots.is_empty() {
        return Err(format!(
            "shape model: construction shape `{}` has no typed slots",
            shape.id
        ));
    }
    if shape.constraints.is_empty() {
        return Err(format!(
            "shape model: construction shape `{}` has no constraints",
            shape.id
        ));
    }
    let object = shape.pattern.as_object().ok_or_else(|| {
        format!(
            "shape model: construction shape `{}` is not an object",
            shape.id
        )
    })?;
    if object.get("kind").and_then(Value::as_str) != Some("construction") {
        return Err(format!(
            "shape model: construction shape `{}` has wrong kind",
            shape.id
        ));
    }
    if object
        .get("name")
        .and_then(Value::as_str)
        .is_none_or(|name| name.trim().is_empty())
    {
        return Err(format!(
            "shape model: construction shape `{}` has no name",
            shape.id
        ));
    }
    let generalized = object
        .get("generalized")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let phases = object
        .get("phases")
        .and_then(Value::as_array)
        .ok_or_else(|| {
            format!(
                "shape model: construction shape `{}` has no phases",
                shape.id
            )
        })?;
    if !generalized
        && (phases.is_empty()
            || phases
                .iter()
                .any(|phase| phase.as_str().is_none_or(str::is_empty)))
    {
        return Err(format!(
            "shape model: construction shape `{}` has invalid phases",
            shape.id
        ));
    }
    let name = object.get("name").and_then(Value::as_str).unwrap_or("");
    if name == "game_loop" {
        let ordered: Vec<&str> = phases.iter().filter_map(Value::as_str).collect();
        if ordered != ["input", "logic", "render"] {
            return Err(format!(
                "shape model: game_loop shape `{}` must order input, logic, render",
                shape.id
            ));
        }
        for required in ["input_before_logic", "logic_before_render"] {
            if !shape
                .constraints
                .iter()
                .any(|constraint| constraint == required)
            {
                return Err(format!(
                    "shape model: game_loop shape `{}` lacks constraint `{required}`",
                    shape.id
                ));
            }
        }
    }
    let core = object
        .get("core")
        .ok_or_else(|| format!("shape model: construction shape `{}` has no core", shape.id))?;
    verify_construction_node(core, &shape.slots)
}

fn extract_code(path: &Path, text: &str) -> Result<Vec<ShapeDraft>, String> {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if extension == "go" {
        let bodies = rheo_go::core_ast::bodies(text);
        if bodies.is_empty() {
            return Err("no_operation_bodies".to_string());
        }
        let mut drafts = Vec::new();
        for (name, body) in bodies {
            let operation = body.operation().unwrap_or("go_body");
            let line = text
                .lines()
                .position(|line| line.contains("func ") && line.contains(&name))
                .map(|index| index + 1)
                .unwrap_or(1);
            drafts.push(ShapeDraft::simple(
                "operation",
                BTreeMap::new(),
                json!({"language": "go", "operation": operation}),
                format!("line:{line}"),
            ));
        }
        return Ok(drafts);
    }
    let Some(adapter) = rheo_code::code_reader::adapter_for(path) else {
        return Err("no_code_adapter".to_string());
    };
    let Some(language) = adapter.language else {
        return Err("no_code_adapter".to_string());
    };
    let names = rheo_code::code_reader::function_names(language, text);
    if names.is_empty() {
        return Err("no_functions".to_string());
    }
    let mut drafts = Vec::new();
    let mut refusals = 0usize;
    for name in names {
        let line = rheo_code::code_reader::function_line(language, text, &name).unwrap_or(1);
        if let Some(slice) = rheo_code::code_reader::function_source(language, text, &name)
            && let Some(construction) = construction_from_slice(slice, line, language)
        {
            drafts.push(construction);
        }
        match rheo_code::code_reader::explain(language, text, &name) {
            Ok(sentence) => match rheo_reason::spec::project_prose("shape", &sentence) {
                Ok(spec) if !spec.effects.is_empty() => {
                    let (pattern, slots) = effect_pattern(&spec);
                    let mut draft =
                        ShapeDraft::simple("operation", slots, pattern, format!("line:{line}"));
                    let declaration = text.lines().nth(line.saturating_sub(1)).unwrap_or("");
                    attach_surface_cues(&mut draft, "operation", declaration);
                    drafts.push(draft);
                }
                _ => refusals += 1,
            },
            Err(_) => refusals += 1,
        }
    }
    if drafts.is_empty() {
        return Err(if refusals > 0 {
            "unprojected_bodies".to_string()
        } else {
            "no_shapes".to_string()
        });
    }
    Ok(drafts)
}

/// One code/doc shape extracted from a source and checked against the model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SourceShapeMatch {
    pub scheme: String,
    pub shape_id: String,
    pub locator: String,
    pub known: bool,
    pub witnesses: usize,
    pub relations: Vec<String>,
    /// Typed slots of the matched known shape: proposal holes, never filled
    /// from the model alone.
    pub slots: BTreeMap<String, String>,
}

/// Extract source shapes and project whether the active model already knows
/// each one. This is a proposal/inspection surface: it does not change the
/// check verdict or admit new shapes.
pub fn match_source_shapes(
    path: &Path,
    text: &str,
    model: &ShapeModel,
) -> Result<Vec<SourceShapeMatch>, String> {
    let drafts = extract_text(path, "source", text)?;
    let mut out = Vec::new();
    for draft in drafts {
        let mut shape = ShapeRecord::new(
            draft.scheme.clone(),
            draft.slots.clone(),
            draft.pattern.clone(),
            Vec::new(),
        );
        shape.constraints = draft.constraints.clone();
        shape.id = shape.compute_id();
        let existing = model.shapes.iter().find(|item| item.id == shape.id);
        let relations = model
            .relations
            .iter()
            .filter(|relation| {
                relation.get("from").and_then(Value::as_str) == Some(shape.id.as_str())
            })
            .filter_map(|relation| {
                relation
                    .get("kind")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .collect();
        out.push(SourceShapeMatch {
            scheme: draft.scheme,
            shape_id: shape.id,
            locator: draft.locator,
            known: existing.is_some(),
            witnesses: existing.map_or(0, |item| item.provenance.len()),
            relations,
            slots: existing.map(|item| item.slots.clone()).unwrap_or_default(),
        });
    }
    Ok(out)
}

fn attach_surface_cues(draft: &mut ShapeDraft, scheme: &str, text: &str) {
    let lower = text.to_ascii_lowercase();
    for (role, surface) in crate::shape_schema::surface_cues(scheme) {
        let cue = surface.trim().to_ascii_lowercase();
        if !cue.is_empty()
            && lower.contains(&cue)
            && !draft.bindings.iter().any(|(_, seen)| *seen == *surface)
        {
            draft
                .bindings
                .push((role.to_string(), surface.trim().to_string()));
        }
    }
}

struct ShapeDraft {
    scheme: String,
    slots: BTreeMap<String, String>,
    pattern: Value,
    locator: String,
    constraints: Vec<String>,
    bindings: Vec<(String, String)>,
}

impl ShapeDraft {
    fn simple(
        scheme: impl Into<String>,
        slots: BTreeMap<String, String>,
        pattern: Value,
        locator: String,
    ) -> Self {
        Self {
            scheme: scheme.into(),
            slots,
            pattern,
            locator,
            constraints: Vec::new(),
            bindings: Vec::new(),
        }
    }

    fn into_provenance(
        self,
        source: &str,
        source_hash: &str,
        kind: &str,
    ) -> (ShapeRecord, Vec<(String, String)>) {
        let mut record = ShapeRecord::new(
            self.scheme,
            self.slots,
            self.pattern,
            vec![ShapeProvenance {
                source: source.to_string(),
                source_hash: source_hash.to_string(),
                kind: kind.to_string(),
                locator: self.locator,
            }],
        );
        record.constraints = self.constraints;
        record.id = record.compute_id();
        (record, self.bindings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SCRATCH_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rheo-model-{tag}-{}-{}",
            std::process::id(),
            SCRATCH_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn model_round_trip_is_deterministic_and_tamper_refusing() {
        let dir = scratch("store");
        let model_dir = dir.join("models");
        let source = dir.join("src/lib.rs");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(
            &source,
            "pub fn sum(xs: &[i64]) -> i64 {\n    let mut total = 0;\n    for x in xs {\n        total += x;\n    }\n    total\n}\n",
        )
        .unwrap();
        let first = train_dir(&model_dir, &dir).expect("first train");
        assert_eq!(first.analyzed, 1);
        assert!(first.shapes_added >= 1, "{first:?}");
        let (model_path, manifest_path) = model_paths(&model_dir);
        let model_text = fs::read_to_string(&model_path).unwrap();
        let manifest_text = fs::read_to_string(&manifest_path).unwrap();
        assert!(!model_text.contains("let mut total"), "source code leaked");
        assert!(manifest_text.contains("extractor"));
        let loaded = load(&model_dir).unwrap().expect("model");
        loaded.verify().unwrap();

        let second = train_dir(&model_dir, &dir).expect("second train");
        assert_eq!(second.analyzed, 0);
        assert_eq!(second.skipped, 1);
        assert_eq!(fs::read_to_string(&model_path).unwrap(), model_text);

        let mut tampered: Value = serde_json::from_str(&model_text).unwrap();
        tampered["shapes"][0]["scheme"] = json!("tampered");
        fs::write(
            &model_path,
            serde_json::to_string_pretty(&tampered).unwrap(),
        )
        .unwrap();
        assert!(load(&model_dir).unwrap_err().contains("hash mismatch"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn training_skips_unchanged_reanalyzes_changed_and_keeps_old_shapes() {
        let dir = scratch("incremental");
        let model_dir = dir.join("models");
        let doc = dir.join("notes.md");
        let doc_part = "A distinction is what differs.\nBecause the difference is real, therefore it matters.\n";
        fs::write(&doc, doc_part).unwrap();
        let first = train_dir(&model_dir, &dir).expect("first");
        assert_eq!(first.analyzed, 1);
        let first_model = load(&model_dir).unwrap().unwrap();
        let before_count = first_model.shapes.len();
        let before_provenance: usize = first_model
            .shapes
            .iter()
            .map(|shape| shape.provenance.len())
            .sum();

        let second = train_dir(&model_dir, &dir).expect("second");
        assert_eq!(second.analyzed, 0);
        assert_eq!(second.skipped, 1);
        assert_eq!(second.shapes_added, 0);

        fs::write(
            &doc,
            format!("{doc_part}However, another case contrasts with it.\n"),
        )
        .unwrap();
        let third = train_dir(&model_dir, &dir).expect("third");
        assert_eq!(third.analyzed, 1);
        assert_eq!(third.skipped, 0);
        let after = load(&model_dir).unwrap().unwrap();
        assert!(after.shapes.len() >= before_count);
        assert!(
            after
                .shapes
                .iter()
                .map(|shape| shape.provenance.len())
                .sum::<usize>()
                >= before_provenance
        );
        assert_eq!(
            after.parent_id.as_deref(),
            Some(first_model.model_id.as_str())
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_refuses_orphan_shapes_and_broken_relation_endpoints() {
        let mut model = ShapeModel::empty();
        let shape = ShapeRecord::new(
            "definition",
            BTreeMap::from([("term".to_string(), "entity".to_string())]),
            json!({"relation": "definition"}),
            vec![ShapeProvenance {
                source: "library:book.md".to_string(),
                source_hash: "abc".to_string(),
                kind: "library".to_string(),
                locator: "line:1".to_string(),
            }],
        );
        model.upsert(shape);
        model.normalize();
        model.model_id = model.compute_id();
        model.verify().unwrap();

        let mut orphan = model.clone();
        orphan.relations.clear();
        orphan.model_id = orphan.compute_id();
        assert!(orphan.verify().unwrap_err().contains("orphan"));

        let mut broken = model.clone();
        broken.relations.push(json!({
            "from": broken.shapes[0].id,
            "kind": "generalizes",
            "to": "shape_missing",
            "witness": "test",
        }));
        broken.model_id = broken.compute_id();
        assert!(broken.verify().unwrap_err().contains("missing target"));
    }

    #[test]
    fn usage_lgg_adds_a_general_shape_with_witnessed_relation_edges() {
        let dir = scratch("usage-lgg");
        let plans = dir.join(".rheo/plans/default");
        fs::create_dir_all(&plans).unwrap();
        for (name, kind) in [("one", "update"), ("two", "generate")] {
            fs::write(
                plans.join(format!("{name}.json")),
                serde_json::to_string(&json!({
                    "semantics": "change-plan/v1",
                    "plan_id": name,
                    "status": "applied",
                    "rows": [{"kind": kind}],
                    "witness": {
                        "scope": "crate",
                        "baseline": "new-failures-only",
                        "red_before": "not-failed",
                        "outcome": "passed"
                    }
                }))
                .unwrap(),
            )
            .unwrap();
        }
        let inputs = usage_inputs(&dir).unwrap();
        let model_dir = dir.join("models");
        let report = train_inputs(&model_dir, inputs).unwrap();
        assert_eq!(report.analyzed, 2, "{report:?}");
        assert!(report.shapes_generalized >= 1, "{report:?}");
        let model = load(&model_dir).unwrap().unwrap();
        let change_shapes: Vec<_> = model
            .shapes
            .iter()
            .filter(|shape| shape.scheme == "change_plan")
            .collect();
        assert_eq!(change_shapes.len(), 3, "{change_shapes:?}");
        let generalized = change_shapes
            .iter()
            .find(|shape| canonical_json(&shape.pattern).contains("$slot"))
            .unwrap_or_else(|| {
                panic!(
                    "generalized change_plan shape: {:?}",
                    change_shapes.iter().map(|s| &s.pattern).collect::<Vec<_>>()
                )
            });
        let edges: Vec<_> = model
            .relations
            .iter()
            .filter(|relation| {
                relation.get("from").and_then(Value::as_str) == Some(generalized.id.as_str())
                    && relation.get("kind").and_then(Value::as_str) == Some("generalizes")
            })
            .collect();
        assert_eq!(edges.len(), 2, "{edges:?}");
        assert!(edges.iter().all(|edge| {
            edge.get("witness")
                .and_then(Value::as_str)
                .is_some_and(|witness| witness.starts_with("lgg:"))
        }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn usage_extracts_delexicalized_structural_deltas_without_paths_or_types() {
        let receipt = json!({
            "semantics": "change-plan/v1",
            "plan_id": "plan_guard_one",
            "status": "applied",
            "rows": [{
                "kind": "update",
                "basis": "observed",
                "contract": {"status": "refused", "effects": ["guard_added", "return_checked"]},
                "files": [{"path": "/private/acme/AcmeVault.rs"}]
            }],
            "witness": {
                "scope": "crate",
                "baseline": "strict",
                "red_before": "confirmed",
                "outcome": "passed"
            }
        });
        let drafts = extract_usage(&receipt.to_string()).expect("usage drafts");
        assert_eq!(drafts.len(), 1);
        let pattern = &drafts[0].pattern;
        assert_eq!(
            pattern["file_classes"],
            json!(["code"]),
            "file path must collapse to class: {pattern}"
        );
        assert_eq!(
            pattern["effects"],
            json!(["guard_added", "return_checked"]),
            "{pattern}"
        );
        assert_eq!(pattern["row_kinds"], json!(["update"]), "{pattern}");
        let text = pattern.to_string();
        for leaked in ["AcmeVault", "acme", "/private", "plan_guard_one"] {
            assert!(
                !text.contains(leaked),
                "usage pattern leaked {leaked}: {text}"
            );
        }
    }

    #[test]
    fn counterexample_and_replay_gates_reject_conflicting_or_lost_knowledge() {
        let provenance = vec![ShapeProvenance {
            source: "usage:plan_one".to_string(),
            source_hash: "abc".to_string(),
            kind: "usage".to_string(),
            locator: "plan:one".to_string(),
        }];
        let mut left = ShapeRecord::new(
            "change_plan",
            BTreeMap::new(),
            json!({"kind": "plan", "status": "applied"}),
            provenance.clone(),
        );
        left.conclusion = Some("allowed".to_string());
        left.id = left.compute_id();
        let mut conflict = left.clone();
        conflict.conclusion = Some("forbidden".to_string());
        conflict.id = conflict.compute_id();
        let mut model = ShapeModel::empty();
        model.upsert(left.clone());
        assert!(
            admit_shape(&model, &conflict)
                .unwrap_err()
                .contains("counterexample")
        );
        assert!(!replay_model(&model, &ShapeModel::empty()).is_ok());

        model.normalize();
        model.model_id = model.compute_id();
        let mut next = model.clone();
        let only = model.shapes[0].clone();
        let mut missing = ShapeModel::empty();
        missing.upsert(ShapeRecord::new(
            other_scheme(),
            BTreeMap::new(),
            json!({"other": true}),
            provenance,
        ));
        missing.normalize();
        missing.model_id = missing.compute_id();
        assert!(
            replay_model(&model, &missing)
                .unwrap_err()
                .contains("disappeared")
        );
        next.normalize();
        next.model_id = next.compute_id();
        replay_model(&model, &next).unwrap();
        let _ = only;
    }

    fn other_scheme() -> &'static str {
        "definition"
    }

    #[test]
    fn source_shapes_project_known_and_unknown_against_the_model() {
        let dir = scratch("source-match");
        let model_dir = dir.join("models");
        let file = dir.join("lib.rs");
        fs::write(
            &file,
            "pub fn total(xs: &[i64]) -> i64 {\n    let mut sum = 0;\n    for x in xs {\n        sum += x;\n    }\n    sum\n}\n",
        )
        .unwrap();
        train_dir(&model_dir, &dir).unwrap();
        let model = load(&model_dir).unwrap().unwrap();
        let text = fs::read_to_string(&file).unwrap();
        let known = match_source_shapes(&file, &text, &model).unwrap();
        assert!(!known.is_empty(), "{known:?}");
        assert!(known.iter().all(|item| item.known), "{known:?}");
        assert!(known[0].witnesses >= 1);
        let other = dir.join("other.rs");
        let other_text = "pub fn pick(text: &str, fallback: &str) -> String {\n    if text.is_empty() { fallback.to_string() } else { text.to_string() }\n}\n";
        let unknown = match_source_shapes(&other, other_text, &model).unwrap();
        assert!(unknown.iter().any(|item| !item.known), "{unknown:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn construction_shapes_learn_game_loop_and_surface_bindings_without_leaking_code() {
        let dir = scratch("construction");
        let model_dir = dir.join("models");
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("web")).unwrap();
        fs::write(
            dir.join("src/game.rs"),
            "pub fn run_game_step(state: &mut GameState, input: &mut ControllerInput, renderer: &mut FrameRenderer) {\n    init(state);\n    loop {\n        let frame = input.poll();\n        resolve_game_logic(state, &frame);\n        renderer.render_frame(state);\n    }\n}\n",
        )
        .unwrap();
        fs::write(
            dir.join("web/game.ts"),
            "export function runGameStep(state: GameState, input: ControllerInput, renderer: FrameRenderer) {\n  requestAnimationFrame(runGameStep);\n  const frame = input.poll();\n  resolveGameLogic(state, frame);\n  renderer.renderFrame(state);\n}\n",
        )
        .unwrap();
        let report = train_dir(&model_dir, &dir).expect("train");
        assert_eq!(report.analyzed, 2, "{report:?}");
        let model = load(&model_dir).unwrap().expect("model");
        model.verify().unwrap();
        let construction = model
            .shapes
            .iter()
            .find(|shape| shape.scheme == "construction" && shape.pattern["name"] == "game_loop")
            .expect("game loop construction shape");
        assert_eq!(construction.slots.len(), 5);
        assert!(
            construction
                .constraints
                .contains(&"input_before_logic".to_string())
        );
        assert!(
            construction
                .constraints
                .contains(&"logic_before_render".to_string())
        );
        assert!(
            construction.provenance.len() >= 2,
            "{:?}",
            model
                .shapes
                .iter()
                .map(|shape| (&shape.scheme, &shape.pattern, &shape.provenance))
                .collect::<Vec<_>>()
        );
        assert!(model.relations.iter().any(|relation| {
            relation["from"] == construction.id
                && relation["kind"] == "composes_with"
                && relation["to"] == "vocab:phase:render"
        }));
        let surfaces: BTreeSet<&str> = model
            .surface_bindings
            .iter()
            .filter_map(|binding| binding.get("surface").and_then(Value::as_str))
            .collect();
        assert!(surfaces.contains("rust:manual_loop"), "{surfaces:?}");
        assert!(
            surfaces.contains("typescript:event_callback"),
            "{surfaces:?}"
        );
        let text = fs::read_to_string(model_paths(&model_dir).0).unwrap();
        assert!(!text.contains("run_game_step"), "{text}");
        assert!(!text.contains("resolve_game_logic"), "{text}");
        assert!(!text.contains("render_frame"), "{text}");
        assert!(!text.contains("input.poll"), "{text}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn construction_lgg_generalizes_loops_with_specialization_and_relations() {
        let dir = scratch("construction-lgg");
        let model_dir = dir.join("models");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("one.rs"),
            "pub fn first(state: &mut GameState, input: &mut Input, renderer: &mut Renderer) {\n    loop {\n        input.poll();\n        resolve_logic(state);\n        renderer.render(state);\n    }\n}\n",
        )
        .unwrap();
        fs::write(
            dir.join("two.rs"),
            "pub fn second(state: &mut GameState, input: &mut Input, renderer: &mut Renderer) {\n    loop {\n        resolve_logic(state);\n        renderer.render(state);\n        input.poll();\n    }\n}\n",
        )
        .unwrap();
        let report = train_dir(&model_dir, &dir).expect("train");
        assert!(report.shapes_generalized >= 1, "{report:?}");
        let model = load(&model_dir).unwrap().expect("model");
        model.verify().unwrap();
        let generalized = model
            .shapes
            .iter()
            .find(|shape| {
                shape.scheme == "construction"
                    && shape.pattern["generalized"].as_bool() == Some(true)
            })
            .expect("generalized construction shape");
        let edges: Vec<_> = model
            .relations
            .iter()
            .filter(|relation| {
                relation["from"] == generalized.id && relation["kind"] == "generalizes"
            })
            .collect();
        assert_eq!(edges.len(), 2, "{edges:?}");
        assert!(edges.iter().all(|edge| {
            edge["witness"]
                .as_str()
                .is_some_and(|w| w.starts_with("lgg:"))
        }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn book_listings_learn_operation_and_construction_shapes_with_lgg() {
        let dir = scratch("listing-shapes");
        let model_dir = dir.join("models");
        let program = "Program notes.\n\
=== page 1 ===\n\
The program reads command line arguments and prints to standard output.\n\
Filename: src/main.rs\n\
use std::env;\n\
fn main() {\n\
let args: Vec<String> = env::args().collect();\n\
println!(\"{:?}\", args);\n\
}\n\
Listing 1-1: Collecting the command line arguments.\n";
        let server = "Server notes.\n\
=== page 1 ===\n\
The program listens for TCP connections and spawns a new thread.\n\
Filename: src/main.rs\n\
use std::net::TcpListener;\n\
fn main() {\n\
let listener = TcpListener::bind(\"127.0.0.1:7878\").unwrap();\n\
thread::spawn(|| {});\n\
}\n\
Listing 1-2: Listening with a thread.\n";
        let input = |key: &str, path: PathBuf, text: &str| TrainInput {
            key: key.to_string(),
            path,
            kind: "library".to_string(),
            content: Ok(text.to_string()),
        };
        let report = train_inputs(
            &model_dir,
            vec![
                input("library:program.txt", dir.join("program.txt"), program),
                input("library:server.txt", dir.join("server.txt"), server),
            ],
        )
        .expect("train listings");
        assert!(report.shapes_added >= 2, "{report:?}");
        let model = load(&model_dir).expect("load").expect("model");
        model.verify().expect("model verifies");
        assert!(
            model
                .shapes
                .iter()
                .any(|shape| shape.scheme == "construction"),
            "{:?}",
            model
                .shapes
                .iter()
                .map(|shape| &shape.scheme)
                .collect::<Vec<_>>()
        );
        assert!(
            model
                .shapes
                .iter()
                .any(|shape| shape.scheme == "construction"
                    && shape.pattern["generalized"].as_bool() == Some(true)),
            "{:?}",
            model
                .shapes
                .iter()
                .filter(|shape| shape.scheme == "construction")
                .map(|shape| &shape.pattern)
                .collect::<Vec<_>>()
        );
        assert!(
            model.shapes.iter().any(|shape| shape.scheme == "operation"),
            "{:?}",
            model
                .shapes
                .iter()
                .map(|shape| &shape.scheme)
                .collect::<Vec<_>>()
        );
        assert!(
            model.surface_bindings.iter().any(|binding| {
                binding["surface"] == "env::args" && binding["shape"].is_string()
            }),
            "{:?}",
            model.surface_bindings
        );
        assert!(
            model.relations.iter().any(|relation| {
                relation["kind"] == "generalizes"
                    && relation["witness"]
                        .as_str()
                        .is_some_and(|witness| witness.starts_with("lgg:"))
            }),
            "{:?}",
            model.relations
        );
        // Every learned listing shape carries a source line witness.
        assert!(model.shapes.iter().any(|shape| {
            shape.provenance.iter().any(|provenance| {
                provenance.kind == "library" && provenance.locator.starts_with("line:")
            })
        }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn incomplete_and_fictional_loops_are_not_admitted_as_game_loops() {
        let dir = scratch("construction-negative");
        let model_dir = dir.join("models");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("incomplete.rs"),
            "pub fn bad(state: &mut GameState, input: &mut Input) {\n    loop {\n        input.poll();\n        resolve_logic(state);\n    }\n}\n",
        )
        .unwrap();
        fs::write(
            dir.join("movie.md"),
            "In this movie the story's plot loops back, and the characters debate input, logic, and a render loop.\n",
        )
        .unwrap();
        let report = train_dir(&model_dir, &dir).expect("train");
        assert_eq!(report.analyzed, 2, "{report:?}");
        let model = load(&model_dir).unwrap();
        if let Some(model) = model {
            model.verify().unwrap();
            assert!(
                !model
                    .shapes
                    .iter()
                    .any(|shape| shape.scheme == "construction"),
                "{:?}",
                model
                    .shapes
                    .iter()
                    .filter(|s| s.scheme == "construction")
                    .collect::<Vec<_>>()
            );
        }
        let mut draft = ShapeDraft::simple(
            "construction",
            construction_slots(),
            construction_pattern(&["input".to_string(), "logic".to_string()]),
            "line:1".to_string(),
        );
        draft.constraints = vec![
            "loop_body_repeats".to_string(),
            "phases_sequential".to_string(),
            "state_shared".to_string(),
        ];
        let candidate = ShapeRecord::new(
            "construction",
            draft.slots,
            draft.pattern,
            vec![ShapeProvenance {
                source: "test".to_string(),
                source_hash: "abc".to_string(),
                kind: "code".to_string(),
                locator: "line:1".to_string(),
            }],
        );
        assert!(verify_construction_shape(&candidate).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn form_shapes_and_sections_are_slotified_and_text_free() {
        let dir = scratch("forms");
        let model_dir = dir.join("models");
        let text = "Clifford algebra is an associative algebra.\nRule: valid(?x) :- kind(?x, associative_algebra).\nproduct(v, v) = q(v)\nIf the sky is dark, then the ground is wet.\n";
        let path = dir.join("book.md");
        fs::write(&path, text).unwrap();
        let report = train_inputs(
            &model_dir,
            vec![TrainInput {
                key: "library:book.md".to_string(),
                path,
                kind: "library".to_string(),
                content: Ok(text.to_string()),
            }],
        )
        .unwrap();
        assert_eq!(report.analyzed, 1, "{report:?}");
        let model = load(&model_dir).unwrap().unwrap();
        model.verify().unwrap();
        for scheme in ["rule", "equation", "definition", "conditional"] {
            assert!(
                model.shapes.iter().any(|shape| shape.scheme == scheme),
                "missing {scheme}: {:?}",
                model
                    .shapes
                    .iter()
                    .map(|shape| &shape.scheme)
                    .collect::<Vec<_>>()
            );
        }
        assert!(!model.sections.is_empty(), "{:?}", model.sections);
        assert_eq!(model.sections[0].forms.get("rule"), Some(&1));
        assert_eq!(model.sections[0].forms.get("equation"), Some(&1));
        assert_eq!(model.sections[0].forms.get("conditional"), Some(&1));
        let body = fs::read_to_string(model_paths(&model_dir).0).unwrap();
        assert!(!body.contains("Clifford algebra is an associative algebra"));
        assert!(!body.contains("valid(?x)"));
        let section_json = serde_json::to_string(&model.sections).unwrap();
        assert!(!section_json.contains("Clifford"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_model_file_never_contains_source_sentences() {
        let dir = scratch("ip");
        let model_dir = dir.join("models");
        let doc = dir.join("book.md");
        let secret = "Clifford algebra is defined as the algebra generated by a vector space with a quadratic form.";
        fs::write(&doc, format!("{secret}\n")).unwrap();
        let report = train_dir(&model_dir, &dir).expect("train");
        assert!(report.analyzed == 1, "{report:?}");
        let model_text = fs::read_to_string(model_paths(&model_dir).0).unwrap();
        assert!(!model_text.contains("generated by a vector space"));
        assert!(!model_text.contains(secret));
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn domain_forms_flow_back_into_shape_model_without_domain_semantics() {
        let dir = scratch("absorb");
        let model_dir = dir.join("models");
        let base = ShapeModel::empty();
        let manifest = ShapeManifest::default();
        save(&model_dir, &base, &manifest).unwrap();
        let evidence = crate::domain::AdmissionEvidence {
            schema: "logic".to_string(),
            schema_projections: Vec::new(),
            source: "library:book.txt".to_string(),
            source_hash: "hash-book".to_string(),
            normative_blocks: 2,
            sections: 1,
            relations: 1,
            rules: 1,
            signatures: 0,
            recipes: 0,
            claims: 2,
            references: 0,
            units_total: 3,
            replay_checked: 3,
            replay_matched: 3,
            held_out_blocks: 1,
            held_out_matched: 1,
            held_out_precision_bps: 10_000,
            held_out_recall_bps: 10_000,
            precision_bps: 10_000,
            consistency_ok: true,
            admitted: true,
            cause: None,
            units: vec![
                crate::domain::StructuredUnit {
                    kind: "definition".to_string(),
                    name: "alpha".to_string(),
                    role: "type".to_string(),
                    section: "one".to_string(),
                    locator: "line:10".to_string(),
                    source_hash: "hash-book".to_string(),
                },
                crate::domain::StructuredUnit {
                    kind: "proof".to_string(),
                    name: "beta".to_string(),
                    role: "support".to_string(),
                    section: "one".to_string(),
                    locator: "line:20".to_string(),
                    source_hash: "hash-book".to_string(),
                },
                crate::domain::StructuredUnit {
                    kind: "element".to_string(),
                    name: "gamma".to_string(),
                    role: "element".to_string(),
                    section: "one".to_string(),
                    locator: "line:30".to_string(),
                    source_hash: "hash-book".to_string(),
                },
            ],
        };
        let mut domain = crate::domain::DomainModel::empty();
        let id = evidence.compute_id();
        domain.evidence.insert(id, evidence);
        let absorbed = absorb_domain_forms(&model_dir, &domain).unwrap();
        assert!(absorbed >= 3, "{absorbed}");
        let updated = load(&model_dir).unwrap().unwrap();
        updated.verify().unwrap();
        for scheme in ["definition", "proof", "reference"] {
            assert!(
                updated.shapes.iter().any(|shape| shape.scheme == scheme),
                "missing {scheme}: {:?}",
                updated
                    .shapes
                    .iter()
                    .map(|shape| &shape.scheme)
                    .collect::<Vec<_>>()
            );
        }
        let text = fs::read_to_string(model_paths(&model_dir).0).unwrap();
        assert!(!text.contains("hash-book") || text.contains("book.txt"));
        assert!(!text.contains("logic"));
        assert!(!text.contains("DomainRecord"));
        let manifest = load_manifest(&model_dir).unwrap().unwrap();
        manifest.verify().unwrap();
        assert!(
            manifest.exchanges.iter().any(|exchange| {
                exchange.teacher == "domain-model"
                    && exchange.student == "shape-model"
                    && exchange.kind == "domain_forms_to_shape"
                    && exchange.domain_neutral
                    && exchange.evidence_gated
            }),
            "{:?}",
            manifest.exchanges
        );
        let ledger = crate::ledger::load(&model_dir).unwrap().unwrap();
        ledger.verify().unwrap();
        assert!(ledger.events.iter().any(|record| matches!(
            &record.event,
            crate::ledger::LearningEvent::Exchange { record }
                if record.kind == "domain_forms_to_shape"
        )));
        assert_eq!(manifest.exchanges, ledger.exchanges(Some("shape-model")));
        ledger.verify_shape_projection(&manifest).unwrap();
        let ledger_id = ledger.ledger_id.clone();
        assert_eq!(absorb_domain_forms(&model_dir, &domain).unwrap(), 0);
        assert_eq!(
            crate::ledger::load(&model_dir).unwrap().unwrap().ledger_id,
            ledger_id
        );
        assert_eq!(
            load(&model_dir).unwrap().unwrap().model_id,
            updated.model_id
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn code_operation_shapes_carry_declaration_surface_cues() {
        let dir = scratch("code-cues");
        let model_dir = dir.join("models");
        let doc = dir.join("sample.rs");
        let text = "/// Adds two numbers.\npub fn add(left: i32, right: i32) -> i32 {\n    left + right\n}\n\n/// Checks positivity.\npub fn positive(value: i32) -> bool {\n    value > 0\n}\n";
        fs::write(&doc, text).unwrap();
        train_inputs(
            &model_dir,
            vec![TrainInput {
                key: "dir:sample.rs".to_string(),
                path: doc,
                kind: "code".to_string(),
                content: Ok(text.to_string()),
            }],
        )
        .unwrap();
        let model = load(&model_dir).unwrap().unwrap();
        model.verify().unwrap();
        let operation_ids: BTreeSet<&str> = model
            .shapes
            .iter()
            .filter(|shape| shape.scheme == "operation")
            .map(|shape| shape.id.as_str())
            .collect();
        assert!(!operation_ids.is_empty());
        assert!(model.surface_bindings.iter().any(|binding| {
            binding
                .get("shape")
                .and_then(Value::as_str)
                .is_some_and(|id| operation_ids.contains(id))
                && binding.get("surface").and_then(Value::as_str) == Some("fn")
        }));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn private_paths_and_symbols_stay_out_of_shared_shape_storage() {
        let dir = scratch("privacy-train");
        let model_dir = dir.join("models");
        let source = dir.join("acme").join("auth.rs");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        let content = "pub struct AcmeSecretVault;\nimpl AcmeSecretVault {\n    pub fn unlock_token(&self) -> u64 { 42 }\n}\n";
        fs::write(&source, content).unwrap();
        let inputs = vec![TrainInput {
            key: format!("dir:{}", source.display()),
            path: source.clone(),
            kind: "code".to_string(),
            content: Ok(content.to_string()),
        }];
        train_inputs(&model_dir, inputs).unwrap();
        let model = load(&model_dir).unwrap().unwrap();
        model.verify().unwrap();
        let model_text = fs::read_to_string(model_paths(&model_dir).0).unwrap();
        let ledger_text = fs::read_to_string(crate::ledger::ledger_path(&model_dir)).unwrap();
        for leaked in ["acme", "auth.rs", "AcmeSecretVault", "unlock_token"] {
            assert!(
                !model_text.contains(leaked),
                "model leaked {leaked}: {model_text}"
            );
            assert!(
                !ledger_text.contains(leaked),
                "ledger leaked {leaked}: {ledger_text}"
            );
        }
        assert!(
            model
                .shapes
                .iter()
                .flat_map(|shape| &shape.provenance)
                .all(|prov| prov.source.starts_with("blind:")),
            "private provenance must be blind: {:?}",
            model
                .shapes
                .iter()
                .map(|shape| &shape.provenance)
                .collect::<Vec<_>>()
        );
        assert!(
            model
                .surface_bindings
                .iter()
                .all(|binding| binding["surface"] == "fn")
        );
        let manifest = load_manifest(&model_dir).unwrap().unwrap();
        assert!(
            manifest.sources.keys().all(|key| key.starts_with("blind:")),
            "manifest keys leaked: {:?}",
            manifest.sources.keys().collect::<Vec<_>>()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn model_verify_privacy_refuses_private_paths_and_non_allowlisted_surfaces() {
        let mut model = ShapeModel::empty();
        let mut shape = ShapeRecord::new(
            "claim",
            BTreeMap::new(),
            json!({"form": "claim"}),
            vec![ShapeProvenance {
                source: "/private/acme/auth.rs".to_string(),
                source_hash: "h".to_string(),
                kind: "code".to_string(),
                locator: "line:1".to_string(),
            }],
        );
        shape.id = shape.compute_id();
        model.upsert(shape);
        model.normalize();
        model.model_id = model.compute_id();
        let path_error = model.verify().unwrap_err();
        assert!(path_error.contains("private source"), "{path_error}");

        let mut clean = ShapeModel::empty();
        let mut shape = ShapeRecord::new(
            "claim",
            BTreeMap::new(),
            json!({"form": "claim"}),
            vec![ShapeProvenance {
                source: "blind:abc".to_string(),
                source_hash: "h".to_string(),
                kind: "code".to_string(),
                locator: "line:1".to_string(),
            }],
        );
        shape.id = shape.compute_id();
        clean.upsert(shape);
        clean.normalize();
        clean.model_id = clean.compute_id();
        clean.verify().unwrap();
        clean.surface_bindings.push(json!({
            "shape": clean.shapes[0].id,
            "role": "token",
            "surface": "AcmeSecretVault",
            "source_hash": "h"
        }));
        clean.model_id = clean.compute_id();
        let surface_error = clean.verify().unwrap_err();
        assert!(surface_error.contains("allowlist"), "{surface_error}");
    }

    #[test]
    fn shape_schema_slots_and_surface_cues_are_recorded() {
        let dir = scratch("schema-cues");
        let model_dir = dir.join("models");
        let doc = dir.join("rules.md");
        fs::write(
            &doc,
            "If the sky is dark, then the ground is wet.\nRule: lawful(?x) :- kind(?x, group).\nproduct(v, v) = q(v)\n",
        )
        .unwrap();
        let inputs = vec![TrainInput {
            key: "doc:rules".to_string(),
            path: doc.clone(),
            kind: "doc".to_string(),
            content: Ok("If the sky is dark, then the ground is wet.\nRule: lawful(?x) :- kind(?x, group).\nproduct(v, v) = q(v)\n".to_string()),
        }];
        train_inputs(&model_dir, inputs).unwrap();
        let model = load(&model_dir).unwrap().unwrap();
        model.verify().unwrap();
        assert!(!model.surface_bindings.is_empty(), "no surface bindings");
        assert!(model.surface_bindings.iter().any(|binding| {
            binding.get("role").and_then(Value::as_str) == Some("conclusion")
                && binding.get("surface").and_then(Value::as_str) == Some("then")
        }));
        let conditional = model
            .shapes
            .iter()
            .find(|shape| shape.scheme == "conditional")
            .expect("conditional shape");
        assert_eq!(
            conditional.slots.get("premise").map(String::as_str),
            Some("clause")
        );
        let rule = model
            .shapes
            .iter()
            .find(|shape| shape.scheme == "rule")
            .expect("rule shape");
        assert_eq!(
            rule.slots.get("head").map(String::as_str),
            Some("predicate")
        );
        let support = model.support_by_scheme();
        assert!(
            support["conditional"]["surface_bindings"] >= 1,
            "{support:?}"
        );
        assert!(support["conditional"]["sources"] >= 1, "{support:?}");
        let manifest = load_manifest(&model_dir).unwrap().unwrap();
        let ledger = crate::ledger::load(&model_dir).unwrap().unwrap();
        ledger.verify().unwrap();
        assert!(
            ledger
                .observations(Some("shape-model"))
                .iter()
                .any(|observe| observe.source == "doc:rules" && observe.units > 0)
        );
        assert!(
            manifest
                .sources
                .get("doc:rules")
                .and_then(|row| row.ledger_event.as_deref())
                .is_some()
        );
        ledger.verify_shape_projection(&manifest).unwrap();
        ledger.verify_shape_model_projection(&model).unwrap();
        assert_eq!(
            ledger
                .fold_shape_model()
                .unwrap()
                .expect("folded shape model")
                .model_id,
            model.model_id
        );
        let text = "If the sky is dark, then the ground is wet.\nRule: lawful(?x) :- kind(?x, group).\nproduct(v, v) = q(v)\n";
        let again = train_inputs(
            &model_dir,
            vec![TrainInput {
                key: "doc:rules".to_string(),
                path: doc,
                kind: "doc".to_string(),
                content: Ok(text.to_string()),
            }],
        )
        .unwrap();
        assert_eq!(again.skipped, 1, "{again:?}");
        assert_eq!(
            crate::ledger::load(&model_dir).unwrap().unwrap().ledger_id,
            ledger.ledger_id
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn support_ranking_puts_multi_source_shapes_before_single_source_witnesses() {
        let mut model = ShapeModel::empty();
        let make = |scheme: &str, sources: &[&str]| {
            let provenance = sources
                .iter()
                .map(|source| ShapeProvenance {
                    source: (*source).to_string(),
                    source_hash: "hash".to_string(),
                    kind: "doc".to_string(),
                    locator: "line:1".to_string(),
                })
                .collect();
            let mut shape =
                ShapeRecord::new(scheme, BTreeMap::new(), json!({"form": scheme}), provenance);
            shape.id = shape.compute_id();
            shape
        };
        let shared = make("claim", &["a:one", "b:two"]);
        let single = make("contrast", &["c:three"]);
        model.upsert(shared);
        model.upsert(single);
        model.normalize();
        model.model_id = model.compute_id();
        model.verify().unwrap();
        let shared_shape = model
            .shapes
            .iter()
            .find(|shape| shape.scheme == "claim")
            .expect("claim shape");
        assert_eq!(model.shape_support(shared_shape), ShapeSupport::Supported);
        let ranked = model.ranked_shapes();
        assert_eq!(ranked[0].scheme, "claim");
        assert_eq!(ranked[1].scheme, "contrast");
        let support = model.support_by_scheme();
        assert_eq!(support["claim"]["supported_shapes"], 1);
        assert_eq!(support["contrast"]["single_source_shapes"], 1);
        assert_eq!(support["claim"]["sources"], 2);
    }

    #[test]
    fn repeated_conditional_across_sources_merges_support() {
        let dir = scratch("support-merge");
        let model_dir = dir.join("models");
        let one = dir.join("one.md");
        let two = dir.join("two.md");
        let shared = "If the sky is dark, then the ground is wet.\n";
        let extra = "If it rains, then the street is wet.\nRule: lawful(?x) :- kind(?x, group).\n";
        fs::write(&one, shared).unwrap();
        fs::write(&two, format!("{shared}{extra}")).unwrap();
        let inputs = vec![
            TrainInput {
                key: "doc:one".to_string(),
                path: one,
                kind: "doc".to_string(),
                content: Ok(shared.to_string()),
            },
            TrainInput {
                key: "doc:two".to_string(),
                path: two,
                kind: "doc".to_string(),
                content: Ok(format!("{shared}{extra}")),
            },
        ];
        train_inputs(&model_dir, inputs).unwrap();
        let model = load(&model_dir).unwrap().unwrap();
        model.verify().unwrap();
        let conditional = model
            .shapes
            .iter()
            .find(|shape| shape.scheme == "conditional")
            .expect("conditional shape");
        assert!(model.shape_sources(conditional) >= 2);
        assert_eq!(model.shape_support(conditional), ShapeSupport::Supported);
        let rule = model
            .shapes
            .iter()
            .find(|shape| shape.scheme == "rule")
            .expect("rule shape");
        assert_eq!(model.shape_support(rule), ShapeSupport::SingleSource);
        let support = model.support_by_scheme();
        assert!(support["conditional"]["supported_shapes"] >= 1);
        assert_eq!(support["rule"]["single_source_shapes"], 1);
        let ranked = model.ranked_shapes();
        let conditional_at = ranked
            .iter()
            .position(|shape| shape.scheme == "conditional")
            .expect("ranked conditional");
        let rule_at = ranked
            .iter()
            .position(|shape| shape.scheme == "rule")
            .expect("ranked rule");
        assert!(
            conditional_at < rule_at,
            "conditional should outrank single-source rule"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn repeated_family_generalization_is_idempotent() {
        let mut model = ShapeModel::empty();
        for (index, form) in ["a", "b"].into_iter().enumerate() {
            let mut shape = ShapeRecord::new(
                "claim",
                BTreeMap::new(),
                json!({"effects": [{"form": form}]}),
                vec![ShapeProvenance {
                    source: format!("doc:{index}"),
                    source_hash: "hash".to_string(),
                    kind: "doc".to_string(),
                    locator: "line:1".to_string(),
                }],
            );
            shape.id = shape.compute_id();
            model.upsert(shape);
        }
        assert!(generalize_family_shapes(&mut model).unwrap() >= 1);
        assert_eq!(generalize_family_shapes(&mut model).unwrap(), 0);
    }

    #[test]
    fn document_forms_train_merge_verify_and_stay_text_free() {
        let dir = scratch("document-forms");
        let model_dir = dir.join("models");
        let one = "# Validate input\n\n1. Read the input value.\n2. Check the guard.\n\nWarning: rejected input must not be persisted.\n";
        let two = "# Parse request\n\n1. Parse the request body.\n2. Validate the guard.\n\nWarning: missing input must not be stored.\n";
        let inputs = vec![
            TrainInput {
                key: "library:a.md".to_string(),
                path: dir.join("a.md"),
                kind: "library".to_string(),
                content: Ok(one.to_string()),
            },
            TrainInput {
                key: "library:b.md".to_string(),
                path: dir.join("b.md"),
                kind: "library".to_string(),
                content: Ok(two.to_string()),
            },
        ];
        let report = train_inputs(&model_dir, inputs).unwrap();
        assert!(report.document_forms >= 1, "{report:?}");
        let model = load(&model_dir).unwrap().unwrap();
        model.verify().unwrap();
        let shape = model
            .shapes
            .iter()
            .find(|shape| {
                shape.scheme == crate::form_blocks::DOCUMENT_SCHEME
                    && shape.pattern["name"] == "doc_procedure_constraint"
            })
            .expect("document form");
        assert_eq!(
            shape.slots.get("procedure").map(String::as_str),
            Some("procedure")
        );
        assert_eq!(
            shape.slots.get("constraint").map(String::as_str),
            Some("constraint")
        );
        assert_eq!(shape.provenance.len(), 2, "{:?}", shape.provenance);
        assert_eq!(shape.constraints, vec!["order:procedure_before_constraint"]);
        assert!(shape.provenance.iter().any(|row| row.locator == "line:1-6"));
        let model_text = fs::read_to_string(model_paths(&model_dir).0).unwrap();
        assert!(!model_text.contains("Read the input value"), "{model_text}");
        assert!(!model_text.contains("rejected input"), "{model_text}");
        assert!(!model_text.contains("request body"), "{model_text}");
        let ledger = crate::ledger::load(&model_dir).unwrap().unwrap();
        ledger.verify().unwrap();
        ledger.verify_shape_model_projection(&model).unwrap();

        let mut bad = model.clone();
        let mut forged = ShapeRecord::new(
            crate::form_blocks::DOCUMENT_SCHEME,
            BTreeMap::from([("plot".to_string(), "plot".to_string())]),
            json!({
                "scheme": crate::form_blocks::DOCUMENT_SCHEME,
                "name": "doc_plot",
                "blocks": ["plot"],
                "expression": "blocks: plot"
            }),
            vec![ShapeProvenance {
                source: "library:bad.md".to_string(),
                source_hash: "hash".to_string(),
                kind: "library".to_string(),
                locator: "line:1-1".to_string(),
            }],
        );
        forged.id = forged.compute_id();
        bad.upsert(forged);
        bad.normalize();
        bad.model_id = bad.compute_id();
        assert!(
            bad.verify().unwrap_err().contains("unknown block role"),
            "unknown block roles must refuse"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn held_out_document_skeleton_projects_known_against_the_trained_model() {
        let dir = scratch("held-out-blocks");
        let model_dir = dir.join("models");
        let training =
            "# Do\n\n1. Read the input.\n2. Check the guard.\n\nWarning: keep the output.\n";
        train_inputs(
            &model_dir,
            vec![TrainInput {
                key: "library:a.md".to_string(),
                path: dir.join("a.md"),
                kind: "library".to_string(),
                content: Ok(training.to_string()),
            }],
        )
        .unwrap();
        let model = load(&model_dir).unwrap().unwrap();
        let held_out = "# Run\n\n1. Parse the request.\n2. Validate the guard.\n\nWarning: reject bad input.\n";
        let matches = match_source_shapes(Path::new("held.md"), held_out, &model).unwrap();
        let form = matches
            .iter()
            .find(|item| item.scheme == crate::form_blocks::DOCUMENT_SCHEME)
            .expect("held-out document form");
        assert_eq!(form.slots.len(), 2);
        assert!(form.known, "{form:?}");
        let unseen = match_source_shapes(
            Path::new("other.md"),
            "Only a plain paragraph with enough words appears here.",
            &model,
        )
        .unwrap();
        let form = unseen
            .iter()
            .find(|item| item.scheme == crate::form_blocks::DOCUMENT_SCHEME)
            .expect("unseen document form");
        assert!(
            !form.known,
            "unseen skeleton must project unknown: {form:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn family_lgg_emits_generalizes_and_specializes_edges_with_witnesses() {
        let mut model = ShapeModel::empty();
        let make = |pattern: Value| {
            let mut shape = ShapeRecord::new(
                "claim",
                BTreeMap::new(),
                pattern,
                vec![ShapeProvenance {
                    source: "doc:a".to_string(),
                    source_hash: "hash".to_string(),
                    kind: "doc".to_string(),
                    locator: "line:1".to_string(),
                }],
            );
            shape.id = shape.compute_id();
            shape
        };
        model.upsert(make(json!({"effects": [{"form": ">"}]})));
        model.upsert(make(json!({"effects": [{"form": "<"}]})));
        let added = generalize_family_shapes(&mut model).unwrap();
        assert!(added >= 1, "expected generalized family shape");
        model.normalize();
        model.model_id = model.compute_id();
        model.verify().unwrap();
        assert!(model.relations.iter().any(|relation| {
            relation["kind"] == "generalizes"
                && relation["witness"]
                    .as_str()
                    .is_some_and(|witness| witness.starts_with("lgg:"))
        }));
        assert!(model.relations.iter().any(|relation| {
            relation["kind"] == "specializes"
                && relation["witness"]
                    .as_str()
                    .is_some_and(|witness| witness.starts_with("specialize:"))
        }));
    }
}
