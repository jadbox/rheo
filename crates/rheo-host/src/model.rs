//! Learned shape model: canonical, text-free logic shapes with a file-hash
//! cache manifest.
//!
//! The model lives outside git under `./models/` (or `$RHEO_MODEL_DIR`).
//! `shape-model.rheom` stores only normalized forms, typed slots, relations,
//! and provenance digests/locators — never source sentences or definitions.
//! `shape-model.manifest.json` caches which source files were trained at which
//! content hash so `rheo train` can skip already analyzed documents.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const MODEL_DIR_DEFAULT: &str = "models";
pub const MODEL_FILE: &str = "shape-model.rheom";
pub const MANIFEST_FILE: &str = "shape-model.manifest.json";
pub const MANIFEST_VERSION: u32 = 1;
pub const MODEL_SEMANTICS: &str = "rheo-shape-model/v1";
pub const MODEL_VOCABULARY: &str = "rheo-shape/v1";
pub const MODEL_EXTRACTOR: &str = "shape-extractor/v1";
pub const SHAPE_TIER: &str = "Inferred";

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

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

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
    pub provenance: Vec<ShapeProvenance>,
    pub tier: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ShapeProvenance {
    pub source: String,
    pub source_hash: String,
    pub kind: String,
    pub locator: String,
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
        }));
        (true, false)
    }

    pub fn normalize(&mut self) {
        for shape in &mut self.shapes {
            shape.tier = SHAPE_TIER.to_string();
            shape.provenance.sort();
            shape.provenance.dedup();
            shape.id = shape.compute_id();
        }
        self.shapes.sort_by(|left, right| left.id.cmp(&right.id));
        self.rules.sort_by_key(canonical_json);
        self.relations.sort_by_key(canonical_json);
        self.surface_bindings.sort_by_key(canonical_json);
    }

    pub fn scheme_counts(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for shape in &self.shapes {
            *counts.entry(shape.scheme.clone()).or_default() += 1;
        }
        counts
    }

    pub fn provenance_sources(&self) -> BTreeSet<String> {
        self.shapes
            .iter()
            .flat_map(|shape| shape.provenance.iter().map(|item| item.source.clone()))
            .collect()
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
            provenance,
            tier: SHAPE_TIER.to_string(),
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
}

impl Default for ShapeManifest {
    fn default() -> Self {
        Self {
            version: MANIFEST_VERSION,
            extractor: MODEL_EXTRACTOR.to_string(),
            model_id: String::new(),
            sources: BTreeMap::new(),
            last_receipt: None,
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
        Ok(())
    }
}

/// A source passed to `rheo train`. `content` carries a named refusal for an
/// unsupported/unreadable document instead of silently skipping it.
#[derive(Clone, Debug)]
pub struct TrainInput {
    pub key: String,
    pub path: PathBuf,
    pub kind: String,
    pub content: Result<String, String>,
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
    pub shapes_total: usize,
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
            "shapes_total": self.shapes_total,
            "refused_causes": self.refused_causes,
            "model": self.model_path.display().to_string(),
            "manifest": self.manifest_path.display().to_string(),
        })
    }
}

pub fn model_dir(explicit: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(dir) = explicit {
        return Ok(dir.to_path_buf());
    }
    if let Some(dir) = std::env::var_os("RHEO_MODEL_DIR") {
        return Ok(PathBuf::from(dir));
    }
    std::env::current_dir()
        .map(|cwd| cwd.join(MODEL_DIR_DEFAULT))
        .map_err(|error| format!("cwd: {error}"))
}

pub fn model_paths(dir: &Path) -> (PathBuf, PathBuf) {
    (dir.join(MODEL_FILE), dir.join(MANIFEST_FILE))
}

pub fn load(dir: &Path) -> Result<Option<ShapeModel>, String> {
    let (path, _) = model_paths(dir);
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let model: ShapeModel = serde_json::from_str(&text)
        .map_err(|error| format!("{} is corrupt: {error}", path.display()))?;
    model.verify()?;
    Ok(Some(model))
}

pub fn load_manifest(dir: &Path) -> Result<Option<ShapeManifest>, String> {
    let (_, path) = model_paths(dir);
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let manifest: ShapeManifest = serde_json::from_str(&text)
        .map_err(|error| format!("{} is corrupt: {error}", path.display()))?;
    manifest.verify()?;
    Ok(Some(manifest))
}

/// Save the model and companion manifest atomically. Both temp files are
/// written first, so a serialize/disk failure leaves the old pair intact.
pub fn save(dir: &Path, model: &ShapeModel, manifest: &ShapeManifest) -> Result<(), String> {
    model.verify()?;
    manifest.verify()?;
    fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let (model_path, manifest_path) = model_paths(dir);
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let suffix = format!(".tmp-{}-{sequence}", std::process::id());
    let model_tmp = model_path.with_file_name(format!("{MODEL_FILE}{suffix}"));
    let manifest_tmp = manifest_path.with_file_name(format!("{MANIFEST_FILE}{suffix}"));
    let model_body = format!(
        "{}\n",
        serde_json::to_string_pretty(model).map_err(|error| error.to_string())?
    );
    let manifest_body = format!(
        "{}\n",
        serde_json::to_string_pretty(manifest).map_err(|error| error.to_string())?
    );
    let write = || -> Result<(), String> {
        fs::write(&model_tmp, model_body)
            .map_err(|error| format!("{}: {error}", model_tmp.display()))?;
        fs::write(&manifest_tmp, manifest_body)
            .map_err(|error| format!("{}: {error}", manifest_tmp.display()))?;
        fs::rename(&model_tmp, &model_path)
            .map_err(|error| format!("{}: {error}", model_path.display()))?;
        fs::rename(&manifest_tmp, &manifest_path)
            .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
        Ok(())
    };
    let outcome = write();
    if outcome.is_err() {
        let _ = fs::remove_file(&model_tmp);
        let _ = fs::remove_file(&manifest_tmp);
    }
    outcome
}

/// Train the model from explicit inputs. Unchanged hashes in the manifest are
/// skipped; changed/new sources are extracted and merged append-only.
pub fn train_inputs(model_dir: &Path, mut inputs: Vec<TrainInput>) -> Result<TrainReport, String> {
    if inputs.is_empty() {
        return Err("no supported code or documents to train".to_string());
    }
    let existing = load(model_dir)?;
    let mut manifest = load_manifest(model_dir)?.unwrap_or_default();
    let cache_valid = existing.as_ref().is_some_and(|model| {
        manifest.extractor == MODEL_EXTRACTOR && manifest.model_id == model.model_id
    });
    if !cache_valid {
        manifest.sources.clear();
        manifest.extractor = MODEL_EXTRACTOR.to_string();
    }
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
        if cache_valid
            && manifest.sources.get(&input.key).is_some_and(|trained| {
                trained.hash == hash
                    && trained.kind == input.kind
                    && trained.extractor == MODEL_EXTRACTOR
            })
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
        let mut shaped = Vec::new();
        for shape in extracted {
            let provenance = shape.into_provenance(&input.key, &hash, &input.kind);
            shaped.push(provenance);
        }
        let count = shaped.len();
        for shape in shaped {
            let id = shape.id.clone();
            let (added, merged) = model.upsert(shape);
            if added {
                report.shapes_added += 1;
                added_ids.push(id.clone());
            }
            if merged {
                report.shapes_merged += 1;
                merged_ids.push(id.clone());
            }
        }
        witness_digests.push(hash.clone());
        manifest.sources.insert(
            input.key,
            TrainedSource {
                path: input.path.display().to_string(),
                hash,
                kind: input.kind,
                extractor: MODEL_EXTRACTOR.to_string(),
                shapes: count,
            },
        );
        report.analyzed += 1;
        dirty = true;
    }
    if dirty || !model_dir.join(MODEL_FILE).exists() {
        model.normalize();
        let new_id = model.compute_id();
        if old_id.as_deref() != Some(new_id.as_str()) {
            model.parent_id = old_id.clone();
        }
        model.model_id = new_id;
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
        save(model_dir, &model, &manifest)?;
    }
    report.model_id = model.model_id;
    report.parent_id = model.parent_id;
    report.shapes_total = model.shapes.len();
    Ok(report)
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
    let mut inputs = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let mut items: Vec<_> = entries.flatten().collect();
        items.sort_by_key(|entry| entry.file_name());
        for item in items {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let Ok(file_type) = item.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                if rheo_reason::adapter::skipped_dir(&name)
                    || matches!(
                        name.as_str(),
                        "node_modules" | "dist" | "build" | "testdata" | "vendor"
                    )
                {
                    continue;
                }
                stack.push(path);
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            if !is_trainable_path(&path) {
                continue;
            }
            let key = format!("dir:{}", path.display());
            let kind = if is_code_path(&path) { "code" } else { "doc" };
            let content = fs::read_to_string(&path).map_err(|error| error.to_string());
            inputs.push(TrainInput {
                key,
                path,
                kind: kind.to_string(),
                content,
            });
        }
    }
    Ok(inputs)
}

fn is_doc_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("md" | "markdown" | "txt" | "rhl")
    )
}

fn is_code_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("rs" | "ts" | "tsx" | "js" | "mjs" | "cjs" | "py" | "go" | "wgsl")
    )
}

pub fn is_trainable_path(path: &Path) -> bool {
    is_doc_path(path) || is_code_path(path)
}

/// Collect the global library's text documents as training inputs. PDFs with
/// no fresh text mirror are named refusals; callers may convert missing
/// mirrors before calling.
pub fn library_inputs() -> Result<Vec<TrainInput>, String> {
    let entries = rheo_library::enumerate()?;
    let mut inputs = Vec::new();
    for entry in entries {
        if entry.broken {
            inputs.push(TrainInput {
                key: format!("library:{}", entry.name),
                path: entry.path,
                kind: "library".to_string(),
                content: Err("broken_library_entry".to_string()),
            });
            continue;
        }
        match entry.kind {
            rheo_library::EntryKind::File => {
                let key = format!("library:{}", entry.name);
                let content = if rheo_library::is_text_path(&entry.path) {
                    fs::read_to_string(&entry.path).map_err(|error| error.to_string())
                } else {
                    Err("unsupported_library_file".to_string())
                };
                inputs.push(TrainInput {
                    key,
                    path: entry.path,
                    kind: "library".to_string(),
                    content,
                });
            }
            rheo_library::EntryKind::Folder => {
                for doc in entry.docs {
                    let key = format!("library:{}", doc.relpath);
                    let content = if doc.is_text {
                        fs::read_to_string(&doc.text_path).map_err(|error| error.to_string())
                    } else {
                        Err("pending_pdf_conversion".to_string())
                    };
                    inputs.push(TrainInput {
                        key,
                        path: doc.path,
                        kind: "library".to_string(),
                        content,
                    });
                }
            }
        }
    }
    Ok(inputs)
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
    for row in rows {
        if let Some(kind) = row.get("kind").and_then(Value::as_str) {
            kinds.insert(kind.to_string());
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
        "oracle_scope": witness.get("scope").and_then(Value::as_str).unwrap_or("unknown"),
        "baseline": witness.get("baseline").and_then(Value::as_str).unwrap_or("unknown"),
        "red_before": witness.get("red_before").and_then(Value::as_str).unwrap_or("unknown"),
        "status": "applied",
    });
    let plan_id = value
        .get("plan_id")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    Ok(vec![ShapeDraft {
        scheme: "change_plan".to_string(),
        slots,
        pattern,
        locator: format!("plan:{plan_id}"),
    }])
}

fn extract_doc(text: &str) -> Result<Vec<ShapeDraft>, String> {
    let graph = rheo_read::discourse::read("train", text);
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
        drafts.push(ShapeDraft {
            scheme: scheme.to_string(),
            slots,
            pattern,
            locator: format!("line:{}", passage.cite.line),
        });
    }
    Ok(drafts)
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
            drafts.push(ShapeDraft {
                scheme: "operation".to_string(),
                slots: BTreeMap::new(),
                pattern: json!({"language": "go", "operation": operation}),
                locator: format!("line:{line}"),
            });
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
        match rheo_code::code_reader::explain(language, text, &name) {
            Ok(sentence) => match rheo_reason::spec::project_prose("shape", &sentence) {
                Ok(spec) if !spec.effects.is_empty() => {
                    let (pattern, slots) = effect_pattern(&spec);
                    drafts.push(ShapeDraft {
                        scheme: "operation".to_string(),
                        slots,
                        pattern,
                        locator: format!("line:{line}"),
                    });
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

struct ShapeDraft {
    scheme: String,
    slots: BTreeMap<String, String>,
    pattern: Value,
    locator: String,
}

impl ShapeDraft {
    fn into_provenance(self, source: &str, source_hash: &str, kind: &str) -> ShapeRecord {
        ShapeRecord::new(
            self.scheme,
            self.slots,
            self.pattern,
            vec![ShapeProvenance {
                source: source.to_string(),
                source_hash: source_hash.to_string(),
                kind: kind.to_string(),
                locator: self.locator,
            }],
        )
    }
}

fn short_digest(text: &str) -> String {
    crate::session::content_digest(text.as_bytes())
}

/// Deterministic JSON text with sorted object keys.
fn canonical_json(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::String(value) => serde_json::to_string(value).unwrap_or_default(),
        Value::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(canonical_json)
                .collect::<Vec<_>>()
                .join(",")
        ),
        Value::Object(map) => {
            let mut keys: Vec<_> = map.keys().collect();
            keys.sort();
            format!(
                "{{{}}}",
                keys.into_iter()
                    .map(|key| format!(
                        "{}:{}",
                        serde_json::to_string(key).unwrap_or_default(),
                        canonical_json(&map[key])
                    ))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rheo-model-{tag}-{}-{}",
            std::process::id(),
            TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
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
        }));
        broken.model_id = broken.compute_id();
        assert!(broken.verify().unwrap_err().contains("missing target"));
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
}
