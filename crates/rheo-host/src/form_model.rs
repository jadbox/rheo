//! One compiler path from the three local model layers to learned form context.
//!
//! `shape-model.rheom`, `domain-model.rheom`, and `structural-model.rheom` all
//! compile into one `LearnedContext` and one `FormCatalog`. Provenance is kept
//! per form; no adapter reconstructs model ids differently.

use crate::learn;
use crate::{domain, ledger, model};
use rheo_reason::form_spec::FormCatalog;
use rheo_reason::learned::{LearnedContext, LearnedForm, LearnedKinetic, LearnedSpatial};
use rheo_reason::template::{LearnedTemplate, LearnedTemplateAtom, TemplateBinding};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::UNIX_EPOCH;

type SnapshotStamp = Vec<(String, bool, u64, u128)>;

const MAX_SNAPSHOT_CACHE: usize = 8;

fn snapshot_stamp(dir: &Path) -> SnapshotStamp {
    const FILES: &[&str] = &[
        ledger::LEDGER_FILE,
        model::MODEL_FILE,
        model::MANIFEST_FILE,
        domain::DOMAIN_FILE,
        domain::DOMAIN_MANIFEST_FILE,
        STRUCTURAL_FILE,
        GUIDE_FILE,
    ];
    FILES
        .iter()
        .map(|name| match fs::metadata(dir.join(name)) {
            Ok(meta) => {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .map(|duration| duration.as_nanos())
                    .unwrap_or(0);
                ((*name).to_string(), true, meta.len(), mtime)
            }
            Err(_) => ((*name).to_string(), false, 0, 0),
        })
        .collect()
}

fn snapshot_cache() -> &'static Mutex<BTreeMap<PathBuf, (SnapshotStamp, CompiledModelSnapshot)>> {
    static CACHE: OnceLock<Mutex<BTreeMap<PathBuf, (SnapshotStamp, CompiledModelSnapshot)>>> =
        OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(BTreeMap::new()))
}

pub const STRUCTURAL_FILE: &str = "structural-model.rheom";
pub const GUIDE_FILE: &str = "writing-guide.md";
pub const SNAPSHOT_SCHEMA: &str = "rheo-model-snapshot/v1";

pub type StructuralModel = (
    Option<String>,
    Vec<LearnedSpatial>,
    Vec<LearnedKinetic>,
    Vec<LearnedTemplate>,
);

/// Compiled model layers: the context consumed by planning plus its catalog.
#[derive(Clone, Debug, Default)]
pub struct CompiledFormModel {
    pub context: LearnedContext,
    pub catalog: FormCatalog,
}

impl CompiledFormModel {
    pub fn catalog_digest(&self) -> String {
        self.catalog.digest()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ShapeLayerSnapshot {
    pub present: bool,
    pub model_id: Option<String>,
    pub model_digest: Option<String>,
    pub manifest_present: bool,
    pub manifest_model_id: Option<String>,
    pub manifest_digest: Option<String>,
    pub form_admission_count: usize,
    pub form_admissions_digest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DomainLayerSnapshot {
    pub present: bool,
    pub model_id: Option<String>,
    pub model_digest: Option<String>,
    pub manifest_present: bool,
    pub manifest_model_id: Option<String>,
    pub manifest_digest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StructuralLayerSnapshot {
    pub present: bool,
    pub model_id: Option<String>,
    pub digest: Option<String>,
    pub spatial: usize,
    pub kinetic: usize,
    pub templates: usize,
    pub generated_forms: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct GuideLayerSnapshot {
    pub present: bool,
    pub digest: Option<String>,
    pub digests: BTreeMap<String, String>,
    pub forms: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LedgerLayerSnapshot {
    pub present: bool,
    pub ledger_id: Option<String>,
    pub events: usize,
    pub events_digest: Option<String>,
    pub holomovement_digest: Option<String>,
}

/// One verified snapshot of every learned model layer and its canonical digest.
#[derive(Clone, Debug)]
pub struct CompiledModelSnapshot {
    pub dir: PathBuf,
    pub compiled: CompiledFormModel,
    pub snapshot_digest: String,
    /// One digest covering both form and domain views and their ledger.
    pub holomovement_digest: String,
    pub shape: ShapeLayerSnapshot,
    pub domain: DomainLayerSnapshot,
    pub structural: StructuralLayerSnapshot,
    pub guide: GuideLayerSnapshot,
    pub ledger: LedgerLayerSnapshot,
    pub shape_model: Option<model::ShapeModel>,
    pub shape_manifest: Option<model::ShapeManifest>,
    pub domain_model: Option<domain::DomainModel>,
    pub domain_manifest: Option<domain::DomainManifest>,
    pub learning_ledger: Option<ledger::LearningLedger>,
    pub structural_value: Option<serde_json::Value>,
    pub guide_source: Option<String>,
}

impl CompiledModelSnapshot {
    pub fn catalog_digest(&self) -> String {
        self.compiled.catalog_digest()
    }

    /// The global order over this snapshot's catalog: a projection of the same
    /// forms, not a second store.
    pub fn order_lattice(
        &self,
    ) -> rheo_reason::order::OrderLattice<rheo_reason::form_spec::FormSpec> {
        self.compiled.catalog.order_lattice()
    }

    pub fn order_digest(&self) -> String {
        self.order_lattice().digest()
    }

    /// Relational closure of a form in this snapshot's catalog.
    pub fn form_closure(
        &self,
        id: &str,
    ) -> Option<Vec<rheo_reason::holomovement::FormRelationField>> {
        self.compiled.catalog.relation_closure(id)
    }

    /// Plan from this snapshot's compiled context and retraction-pruned
    /// catalog, so a retracted form changes the plan's participation receipt.
    pub fn plan_program(
        &self,
        request: &str,
    ) -> Result<rheo_reason::program_plan::ProgramPlan, String> {
        let mut plan =
            rheo_reason::program_plan::plan_program_with_learned(request, &self.compiled.context)?;
        plan.refresh_participation_with_catalog(&self.compiled.catalog);
        Ok(plan)
    }

    /// Explicit higher-order forms over the catalog's local provenance orders.
    pub fn higher_orders(&self) -> Vec<rheo_reason::higher_form::HigherOrderForm> {
        rheo_reason::higher_form::higher_orders_of_catalog(&self.compiled.catalog)
    }

    /// Holon projection layers derived from this snapshot. They are views of
    /// the same state, not a second store.
    pub fn holon_projections(&self) -> Vec<(String, String, serde_json::Value)> {
        let catalog = &self.compiled.catalog;
        let form_keys: Vec<String> = catalog
            .all()
            .map(|form| rheo_reason::higher_form::form_key(form).0)
            .collect();
        let order = catalog.order_lattice();
        let order_digest = order.digest();
        let order_layer_id = format!("order:{order_digest}");
        let higher_orders = self.higher_orders();
        let higher_digest = rheo_reason::higher_form::higher_order_digest(&higher_orders);
        let higher_projection = json!({
            "higher_digest": higher_digest,
            "count": higher_orders.len(),
            "max_level": higher_orders.iter().map(|higher| higher.level).max().unwrap_or(0),
            "items": higher_orders
                .iter()
                .map(|higher| json!({
                    "id": higher.id,
                    "level": higher.level,
                    "key": higher.difference_key(),
                    "tier": higher.tier.label(),
                    "common_atoms": higher.common.atoms().into_iter().collect::<Vec<_>>(),
                    "differences": higher.differences.len(),
                }))
                .collect::<Vec<_>>(),
        });
        let form_projection = json!({
            "catalog_digest": self.catalog_digest(),
            "builtin": catalog.builtin.len(),
            "learned": catalog.learned.len(),
            "forms": form_keys,
            "guide_digests": catalog.guide_digests,
        });
        let order_projection = json!({
            "order_digest": order_digest,
            "nodes": order.nodes.len(),
            "edges": order.edges.len(),
            "height": order.height(),
            "refusals": order.refusals.len(),
            "maximal": order
                .maximal_nodes()
                .iter()
                .map(|node| json!({
                    "id": node.id,
                    "level": node.level,
                    "members": node.members,
                }))
                .collect::<Vec<_>>(),
        });
        let domain_projection = json!({
            "model_id": self.domain.model_id,
            "model_digest": self.domain.model_digest,
            "present": self.domain.present,
            "domain_model_id": self.domain_model.as_ref().map(|model| model.model_id.clone()),
            "domains": self.domain_model.as_ref().map(|model| model.domains.len()).unwrap_or(0),
            "laws": self.domain_model.as_ref().map(|model| {
                model.domains.iter().flat_map(|domain| domain.laws.iter().map(|law| {
                    json!({"domain": domain.id, "name": law.name, "formula": law.formula, "kind": law.kind})
                })).collect::<Vec<_>>()
            }).unwrap_or_default(),
        });
        let structural_projection = json!({
            "structural": self.structural,
            "value": self.structural_value,
        });
        let guide_projection = json!({
            "guide": self.guide,
            "source": self.guide_source,
        });
        vec![
            (
                "form-catalog".to_string(),
                format!("catalog:{}", self.catalog_digest()),
                form_projection,
            ),
            (
                "order-lattice".to_string(),
                order_layer_id,
                order_projection,
            ),
            (
                "higher-orders".to_string(),
                format!("higher:{higher_digest}"),
                higher_projection,
            ),
            (
                "domain-insights".to_string(),
                format!(
                    "domain:{}",
                    self.domain.model_id.as_deref().unwrap_or("absent")
                ),
                domain_projection,
            ),
            (
                "structural-model".to_string(),
                format!(
                    "structural:{}",
                    self.structural.model_id.as_deref().unwrap_or("absent")
                ),
                structural_projection,
            ),
            (
                "form-guide".to_string(),
                format!("guide:{}", self.guide.digest.as_deref().unwrap_or("absent")),
                guide_projection,
            ),
        ]
    }

    /// Append all derived holon projections into the one ledger. Repeated
    /// calls are idempotent.
    pub fn append_holon_projections(
        &self,
        ledger: &mut ledger::LearningLedger,
    ) -> Result<bool, String> {
        let mut added = false;
        for (layer, model_id, projection) in self.holon_projections() {
            added |= ledger::append_holon_projection(ledger, &layer, &model_id, &projection)?;
        }
        for form in self.compiled.catalog.all() {
            let Some(source) = form
                .provenance
                .sources
                .first()
                .map(|source| crate::privacy::source_ref("form", source))
            else {
                continue;
            };
            let span = form
                .provenance
                .locators
                .first()
                .cloned()
                .unwrap_or_else(|| "form".to_string());
            let record = ledger::DistinctionRecord {
                key: rheo_reason::higher_form::form_key(form).0,
                form: form.id.clone(),
                source,
                span,
                transformation: format!("enfold:form`{}`->key", form.id),
                falsifier: form.scope.falsifier.clone(),
                tier: form.tier.label().to_string(),
            };
            let (_, distinction_added) = ledger::append_distinction(ledger, &record)?;
            added |= distinction_added;
        }
        let order = self.compiled.catalog.order_lattice();
        let order_digest = order.digest();
        for node in order.maximal_nodes() {
            let Some(connector) = &node.connector else {
                continue;
            };
            let record = ledger::DistinctionRecord {
                key: connector.difference_key(),
                form: connector.id.clone(),
                source: "derived:order-lattice".to_string(),
                span: format!("order:{order_digest}#{}", node.id),
                transformation: format!("generalize:order(members={})", connector.parents.len()),
                falsifier: "a parent failure or counterexample revises the higher form".to_string(),
                tier: connector.tier.label().to_string(),
            };
            let (_, distinction_added) = ledger::append_distinction(ledger, &record)?;
            added |= distinction_added;
        }
        let higher_orders = self.higher_orders();
        let higher_digest = rheo_reason::higher_form::higher_order_digest(&higher_orders);
        for higher in &higher_orders {
            let record = ledger::DistinctionRecord {
                key: higher.difference_key(),
                form: higher.id.clone(),
                source: "derived:order-lattice".to_string(),
                span: format!("higher-orders:{higher_digest}#{}", higher.id),
                transformation: format!(
                    "generalize:higher-order(level={},children={})",
                    higher.level,
                    higher.children.len()
                ),
                falsifier:
                    "a child connector failure or counterexample revises the higher-order form"
                        .to_string(),
                tier: higher.tier.label().to_string(),
            };
            let (_, distinction_added) = ledger::append_distinction(ledger, &record)?;
            added |= distinction_added;
        }
        Ok(added)
    }

    /// Verify any holon projection events against the current snapshot views.
    /// A form or domain view that disagrees with the projected key refuses.
    /// Uses a disposable `lattice-cache.json` sidecar keyed by
    /// `(catalog_digest, ledger_id)` to skip recomputing the lattice when
    /// unchanged.
    pub fn verify_holon_projections(&self) -> Result<(), String> {
        let Some(ledger) = &self.learning_ledger else {
            return Ok(());
        };
        let catalog_digest = self.catalog_digest();
        let cache_path = self.dir.join("lattice-cache.json");
        if let Ok(text) = fs::read_to_string(&cache_path)
            && let Ok(cached) = serde_json::from_str::<serde_json::Value>(&text)
            && cached.get("catalog_digest").and_then(|v| v.as_str())
                == Some(catalog_digest.as_str())
            && cached.get("ledger_id").and_then(|v| v.as_str()) == Some(ledger.ledger_id.as_str())
        {
            return Ok(());
        }
        if let Some((model_id, projection)) = ledger.fold_holon_projection("form-catalog") {
            let expected = format!("catalog:{}", self.catalog_digest());
            if model_id != expected
                || projection
                    .get("catalog_digest")
                    .and_then(|value| value.as_str())
                    != Some(self.catalog_digest().as_str())
            {
                return Err(format!(
                    "holomovement: form-catalog projection `{model_id}` disagrees with snapshot catalog `{expected}`"
                ));
            }
        }
        if let Some((model_id, projection)) = ledger.fold_holon_projection("order-lattice") {
            let order = self.compiled.catalog.order_lattice();
            let digest = order.digest();
            let expected = format!("order:{digest}");
            if model_id != expected
                || projection
                    .get("order_digest")
                    .and_then(|value| value.as_str())
                    != Some(digest.as_str())
            {
                return Err(format!(
                    "holomovement: order-lattice projection `{model_id}` disagrees with snapshot order `{expected}`"
                ));
            }
            let records = ledger.distinctions();
            for node in order.maximal_nodes() {
                let Some(connector) = &node.connector else {
                    continue;
                };
                let key = connector.difference_key();
                let tier = connector.tier.label();
                let matching: Vec<&ledger::DistinctionRecord> =
                    records.iter().filter(|record| record.key == key).collect();
                if matching.is_empty() {
                    return Err(format!(
                        "holomovement: derived connector `{}` is missing from the ledger",
                        connector.id
                    ));
                }
                if let Some(record) = matching.iter().find(|record| record.tier != tier) {
                    return Err(format!(
                        "holomovement: derived connector `{}` tier `{}` does not match `{tier}`",
                        connector.id, record.tier
                    ));
                }
            }
            for record in records
                .iter()
                .filter(|record| record.source == "derived:order-lattice")
            {
                if !matches!(record.tier.as_str(), "inferred" | "hypothetical") {
                    return Err(format!(
                        "holomovement: derived connector `{}` claims tier `{}`",
                        record.form, record.tier
                    ));
                }
            }
        }
        if let Some((model_id, projection)) = ledger.fold_holon_projection("higher-orders") {
            let orders = self.higher_orders();
            let digest = rheo_reason::higher_form::higher_order_digest(&orders);
            let expected = format!("higher:{digest}");
            if model_id != expected
                || projection
                    .get("higher_digest")
                    .and_then(|value| value.as_str())
                    != Some(digest.as_str())
                || projection.get("count").and_then(|value| value.as_u64())
                    != Some(orders.len() as u64)
            {
                return Err(format!(
                    "holomovement: higher-orders projection `{model_id}` disagrees with snapshot higher orders `{expected}`"
                ));
            }
            let records = ledger.distinctions();
            for higher in &orders {
                let key = higher.difference_key();
                let tier = higher.tier.label();
                let matching: Vec<&ledger::DistinctionRecord> =
                    records.iter().filter(|record| record.key == key).collect();
                if matching.is_empty() {
                    return Err(format!(
                        "holomovement: derived higher-order `{}` is missing from the ledger",
                        higher.id
                    ));
                }
                if let Some(record) = matching.iter().find(|record| record.tier != tier) {
                    return Err(format!(
                        "holomovement: derived higher-order `{}` tier `{}` does not match `{tier}`",
                        higher.id, record.tier
                    ));
                }
            }
            for record in records
                .iter()
                .filter(|record| record.source == "derived:order-lattice")
            {
                if !matches!(record.tier.as_str(), "inferred" | "hypothetical") {
                    return Err(format!(
                        "holomovement: derived connector `{}` claims tier `{}`",
                        record.form, record.tier
                    ));
                }
            }
        }
        if let Some((model_id, projection)) = ledger.fold_holon_projection("domain-insights") {
            let expected = format!(
                "domain:{}",
                self.domain.model_id.as_deref().unwrap_or("absent")
            );
            if model_id != expected
                || projection.get("model_id").and_then(|value| value.as_str())
                    != self.domain.model_id.as_deref()
            {
                return Err(format!(
                    "holomovement: domain-insights projection `{model_id}` disagrees with snapshot domain view `{expected}`"
                ));
            }
        }
        let cache_body = json!({
            "catalog_digest": catalog_digest,
            "ledger_id": ledger.ledger_id,
        });
        let _ = fs::write(&cache_path, format!("{cache_body}\n"));
        Ok(())
    }

    /// Whether any model layer file is present in the snapshot directory.
    pub fn has_layers(&self) -> bool {
        self.shape.present
            || self.shape.manifest_present
            || self.domain.present
            || self.domain.manifest_present
            || self.structural.present
            || self.guide.present
            || self.ledger.present
    }

    /// Re-verify all embedded layers and the canonical snapshot digest.
    pub fn verify(&self) -> Result<(), String> {
        if let Some(model) = &self.shape_model {
            model.verify()?;
        }
        if let Some(manifest) = &self.shape_manifest {
            manifest.verify()?;
            if let Some(model) = &self.shape_model
                && !manifest.model_id.is_empty()
                && manifest.model_id != model.model_id
            {
                return Err(format!(
                    "shape manifest model_id `{}` does not match model `{}`",
                    manifest.model_id, model.model_id
                ));
            }
        }
        if let Some(domain_model) = &self.domain_model {
            domain_model.verify()?;
            domain_model.verify_links(self.shape_model.as_ref())?;
        }
        if let Some(manifest) = &self.domain_manifest {
            manifest.verify()?;
            if let Some(model) = &self.domain_model
                && !manifest.model_id.is_empty()
                && manifest.model_id != model.model_id
            {
                return Err(format!(
                    "domain manifest model_id `{}` does not match model `{}`",
                    manifest.model_id, model.model_id
                ));
            }
        }
        if let Some(ledger) = &self.learning_ledger {
            ledger.verify()?;
            if let (Some(domain_model), Some(manifest)) =
                (&self.domain_model, &self.domain_manifest)
            {
                ledger.verify_domain_projection(domain_model, manifest)?;
            }
            if self.shape_model.is_some()
                && let Some(manifest) = &self.shape_manifest
            {
                ledger.verify_shape_projection(manifest)?;
            }
            if let Some(shape) = &self.shape_model {
                ledger.verify_shape_model_projection(shape)?;
            }
        }
        let expected_shape =
            shape_layer_snapshot(self.shape_model.as_ref(), self.shape_manifest.as_ref())?;
        if expected_shape != self.shape {
            return Err("model snapshot: shape layer metadata mismatch".to_string());
        }
        let expected_domain =
            domain_layer_snapshot(self.domain_model.as_ref(), self.domain_manifest.as_ref())?;
        if expected_domain != self.domain {
            return Err("model snapshot: domain layer metadata mismatch".to_string());
        }
        let structural_model = match &self.structural_value {
            Some(value) => compile_structural_value(value)?,
            None => (None, Vec::new(), Vec::new(), Vec::new()),
        };
        let expected_structural = structural_layer_snapshot(
            self.structural_value.is_some(),
            self.structural_value.as_ref(),
            &structural_model,
        )?;
        if expected_structural != self.structural {
            return Err("model snapshot: structural layer metadata mismatch".to_string());
        }
        let expected_guide = match &self.guide_source {
            Some(source) => {
                let guide_path = self.dir.join(GUIDE_FILE);
                let pack = rheo_reason::form_guide::parse_guide(
                    source,
                    Some(&guide_path.display().to_string()),
                )?;
                let mut digests = BTreeMap::new();
                digests.insert(pack.id(), pack.digest.clone());
                GuideLayerSnapshot {
                    present: true,
                    digest: Some(pack.digest),
                    digests,
                    forms: pack.forms.len(),
                }
            }
            None => GuideLayerSnapshot {
                present: false,
                digest: None,
                digests: BTreeMap::new(),
                forms: 0,
            },
        };
        if expected_guide != self.guide {
            return Err("model snapshot: guide layer metadata mismatch".to_string());
        }
        if self.compiled.catalog.guide_digests != self.guide.digests {
            return Err("model snapshot: catalog guide digests mismatch".to_string());
        }
        rheo_reason::holomovement::FormGraph::from_catalog(&self.compiled.catalog).verify()?;
        self.verify_holon_projections()?;
        let expected_holon = compute_holomovement_digest(
            &self.compiled,
            &self.shape,
            &self.domain,
            &self.structural,
            &self.guide,
            &self.ledger,
        );
        if expected_holon != self.holomovement_digest {
            return Err(format!(
                "model snapshot: holomovement digest `{}` does not match payload `{expected_holon}`",
                self.holomovement_digest
            ));
        }
        let expected = compute_snapshot_digest(
            &self.compiled,
            &self.shape,
            &self.domain,
            &self.structural,
            &self.guide,
            &self.ledger,
            &self.holomovement_digest,
        );
        if expected != self.snapshot_digest {
            return Err(format!(
                "model snapshot: digest `{}` does not match payload `{expected}`",
                self.snapshot_digest
            ));
        }
        Ok(())
    }
}

fn value_digest<T: Serialize>(value: &T) -> Result<String, String> {
    let value = serde_json::to_value(value).map_err(|error| error.to_string())?;
    Ok(learn::short_digest(&learn::canonical_json(&value)))
}

fn shape_layer_snapshot(
    model: Option<&model::ShapeModel>,
    manifest: Option<&model::ShapeManifest>,
) -> Result<ShapeLayerSnapshot, String> {
    Ok(ShapeLayerSnapshot {
        present: model.is_some(),
        model_id: model.map(|model| model.model_id.clone()),
        model_digest: model.map(value_digest).transpose()?,
        manifest_present: manifest.is_some(),
        manifest_model_id: manifest.map(|manifest| manifest.model_id.clone()),
        manifest_digest: manifest.map(value_digest).transpose()?,
        form_admission_count: manifest
            .map(|manifest| manifest.form_admissions.len())
            .unwrap_or(0),
        form_admissions_digest: manifest
            .map(|manifest| value_digest(&manifest.form_admissions))
            .transpose()?,
    })
}

fn domain_layer_snapshot(
    model: Option<&domain::DomainModel>,
    manifest: Option<&domain::DomainManifest>,
) -> Result<DomainLayerSnapshot, String> {
    Ok(DomainLayerSnapshot {
        present: model.is_some(),
        model_id: model.map(|model| model.model_id.clone()),
        model_digest: model.map(value_digest).transpose()?,
        manifest_present: manifest.is_some(),
        manifest_model_id: manifest.map(|manifest| manifest.model_id.clone()),
        manifest_digest: manifest.map(value_digest).transpose()?,
    })
}

fn structural_layer_snapshot(
    present: bool,
    value: Option<&serde_json::Value>,
    model: &StructuralModel,
) -> Result<StructuralLayerSnapshot, String> {
    let (model_id, spatial, kinetic, templates) = model;
    let mut generated_forms = Vec::new();
    generated_forms.extend(spatial.iter().map(|form| form.name.clone()));
    generated_forms.extend(kinetic.iter().map(|form| form.name.clone()));
    generated_forms.extend(templates.iter().map(|form| form.name.clone()));
    Ok(StructuralLayerSnapshot {
        present,
        model_id: model_id.clone(),
        digest: value.map(|value| learn::short_digest(&learn::canonical_json(value))),
        spatial: spatial.len(),
        kinetic: kinetic.len(),
        templates: templates.len(),
        generated_forms,
    })
}

fn compute_holomovement_digest(
    compiled: &CompiledFormModel,
    shape: &ShapeLayerSnapshot,
    domain: &DomainLayerSnapshot,
    structural: &StructuralLayerSnapshot,
    guide: &GuideLayerSnapshot,
    ledger: &LedgerLayerSnapshot,
) -> String {
    let form_keys: Vec<String> = compiled
        .catalog
        .all()
        .map(|form| rheo_reason::higher_form::form_key(form).0)
        .collect();
    let order = compiled.catalog.order_lattice();
    let higher_orders = rheo_reason::higher_form::higher_orders_of_catalog(&compiled.catalog);
    let higher_digest = rheo_reason::higher_form::higher_order_digest(&higher_orders);
    let payload = json!({
        "schema": "rheo-holomovement/v3",
        "catalog_digest": compiled.catalog_digest(),
        "form_keys": form_keys,
        "order_digest": order.digest(),
        "order_height": order.height(),
        "order_nodes": order.nodes.len(),
        "order_edges": order.edges.len(),
        "order_refusals": order.refusals.len(),
        "higher_orders_digest": higher_digest,
        "higher_orders_count": higher_orders.len(),
        "higher_orders_max_level": higher_orders
            .iter()
            .map(|higher| higher.level)
            .max()
            .unwrap_or(0),
        "shape": shape,
        "domain": domain,
        "structural": structural,
        "guide": guide,
        "ledger": ledger,
    });
    format!(
        "holon_{}",
        learn::short_digest(&learn::canonical_json(&payload))
    )
}

fn compute_snapshot_digest(
    compiled: &CompiledFormModel,
    shape: &ShapeLayerSnapshot,
    domain: &DomainLayerSnapshot,
    structural: &StructuralLayerSnapshot,
    guide: &GuideLayerSnapshot,
    ledger: &LedgerLayerSnapshot,
    holomovement_digest: &str,
) -> String {
    let payload = json!({
        "schema": SNAPSHOT_SCHEMA,
        "model_id": &compiled.context.model_id,
        "catalog_digest": compiled.catalog_digest(),
        "shape": shape,
        "domain": domain,
        "structural": structural,
        "guide": guide,
        "ledger": ledger,
        "holomovement_digest": holomovement_digest,
    });
    learn::short_digest(&learn::canonical_json(&payload))
}

/// The verified snapshot digest for `explicit` or the default model directory
/// (`$RHEO_MODEL_DIR`, else `./models`). Missing optional layers are part of
/// the digest; a missing directory yields the deterministic empty snapshot.
pub fn snapshot_digest(explicit: Option<&Path>) -> Result<String, String> {
    Ok(load_snapshot(explicit)?.snapshot_digest)
}

/// The verified snapshot digest when at least one model layer is present.
/// Absent or unverifiable local models yield `None` so receipts stay
/// deterministic and ordinary answers never fail for a missing model.
pub fn verified_snapshot_digest(explicit: Option<&Path>) -> Option<String> {
    let snapshot = load_snapshot(explicit).ok()?;
    snapshot.has_layers().then_some(snapshot.snapshot_digest)
}

/// The receipt digest for a project rooted at `root`: `$RHEO_MODEL_DIR` when
/// set, else `root/models`. `None` when no layer is present or verification
/// fails.
pub fn receipt_snapshot_digest(root: &Path) -> Option<String> {
    let dir = match std::env::var_os("RHEO_MODEL_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => root.join(crate::learn::MODEL_DIR_DEFAULT),
    };
    verified_snapshot_digest(Some(&dir))
}

/// Load and verify one snapshot of all model layers, reusing a resident
/// stamp-keyed entry while every backing layer file is unchanged.
pub fn load_snapshot(explicit: Option<&Path>) -> Result<CompiledModelSnapshot, String> {
    let dir = model::model_dir(explicit)?;
    let dir = fs::canonicalize(&dir).unwrap_or(dir);
    let stamp = snapshot_stamp(&dir);
    if let Ok(guard) = snapshot_cache().lock()
        && let Some((cached_stamp, snapshot)) = guard.get(&dir)
        && *cached_stamp == stamp
    {
        return Ok(snapshot.clone());
    }
    let snapshot = load_snapshot_inner(Some(&dir), true)?;
    if let Ok(mut guard) = snapshot_cache().lock() {
        if guard.len() >= MAX_SNAPSHOT_CACHE && !guard.contains_key(&dir) {
            guard.clear();
        }
        guard.insert(dir, (stamp, snapshot.clone()));
    }
    Ok(snapshot)
}

fn load_snapshot_inner(
    explicit: Option<&Path>,
    verify_holon: bool,
) -> Result<CompiledModelSnapshot, String> {
    let dir = model::model_dir(explicit)?;
    let dir = fs::canonicalize(&dir).unwrap_or(dir);
    let learning_ledger = ledger::load(&dir)?;
    let mut shape_model = model::load(&dir)?;
    let holon_authority = learning_ledger.as_ref().is_some_and(|ledger| {
        ledger.fold_holon_projection("form-catalog").is_some()
            || ledger.fold_holon_projection("domain-insights").is_some()
    });
    if shape_model.is_none()
        && holon_authority
        && let Some(ledger) = &learning_ledger
    {
        shape_model = ledger.fold_shape_model()?;
    }
    let shape_manifest = model::load_manifest(&dir)?;
    if let (Some(model), Some(manifest)) = (&shape_model, &shape_manifest)
        && !manifest.model_id.is_empty()
        && manifest.model_id != model.model_id
    {
        return Err(format!(
            "shape manifest model_id `{}` does not match model `{}`",
            manifest.model_id, model.model_id
        ));
    }

    let mut domain_model = domain::load_domain_model(&dir)?;
    if domain_model.is_none()
        && holon_authority
        && let Some(ledger) = &learning_ledger
    {
        domain_model = ledger.fold_domain_model()?;
    }
    let domain_manifest = domain::load_domain_manifest(&dir)?;
    if let (Some(model), Some(manifest)) = (&domain_model, &domain_manifest)
        && !manifest.model_id.is_empty()
        && manifest.model_id != model.model_id
    {
        return Err(format!(
            "domain manifest model_id `{}` does not match model `{}`",
            manifest.model_id, model.model_id
        ));
    }
    if let Some(domain_model) = &domain_model {
        domain_model.verify_links(shape_model.as_ref())?;
    }

    if let Some(ledger) = &learning_ledger {
        if let (Some(domain_model), Some(manifest)) = (&domain_model, &domain_manifest) {
            ledger.verify_domain_projection(domain_model, manifest)?;
        }
        if shape_model.is_some()
            && let Some(manifest) = &shape_manifest
        {
            ledger.verify_shape_projection(manifest)?;
        }
        if let Some(shape) = &shape_model {
            ledger.verify_shape_model_projection(shape)?;
        }
    }

    let mut structural_value = read_structural_value(&dir.join(STRUCTURAL_FILE))?;
    if structural_value.is_none()
        && let Some(ledger) = &learning_ledger
        && let Some((_, projection)) = ledger.fold_holon_projection("structural-model")
    {
        structural_value = projection
            .get("value")
            .filter(|value| !value.is_null())
            .cloned();
    }
    let structural_model = match &structural_value {
        Some(value) => compile_structural_value(value)?,
        None => (None, Vec::new(), Vec::new(), Vec::new()),
    };
    let structural = structural_layer_snapshot(
        structural_value.is_some(),
        structural_value.as_ref(),
        &structural_model,
    )?;

    let mut context = compile_context(
        shape_model.as_ref(),
        domain_model.as_ref(),
        &structural_model,
    );
    let mut catalog = FormCatalog::from_context(&context);
    let guide_path = dir.join(GUIDE_FILE);
    let guide_text = match fs::read_to_string(&guide_path) {
        Ok(source) => Some(source),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => learning_ledger
            .as_ref()
            .and_then(|ledger| ledger.fold_holon_projection("form-guide"))
            .and_then(|(_, projection)| {
                projection
                    .get("source")
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_string)
            }),
        Err(error) => return Err(format!("guide `{}`: {error}", guide_path.display())),
    };
    let (guide, guide_source) = match guide_text {
        Some(source) => {
            let pack = rheo_reason::form_guide::parse_guide(
                &source,
                Some(&guide_path.display().to_string()),
            )?;
            let forms = pack.forms.len();
            let digest = pack.digest.clone();
            let id = pack.id();
            catalog.add_guide(id, digest.clone(), pack.forms)?;
            let guide = GuideLayerSnapshot {
                present: true,
                digest: Some(digest),
                digests: catalog.guide_digests.clone(),
                forms,
            };
            (guide, Some(source))
        }
        None => (
            GuideLayerSnapshot {
                present: false,
                digest: None,
                digests: catalog.guide_digests.clone(),
                forms: 0,
            },
            None,
        ),
    };

    // Lower-level feedback events in the same ledger retract the target form
    // and its dependents from this projection; no separate sync store exists.
    if let Some(ledger) = &learning_ledger {
        let requested = ledger.feedback_removed();
        if !requested.is_empty() {
            let mut graph = rheo_reason::holomovement::FormGraph::from_catalog(&catalog);
            let mut removed = BTreeSet::new();
            for target in &requested {
                removed.extend(graph.retract(target));
            }
            if !removed.is_empty() {
                catalog = catalog.without_ids(&removed);
                context.forms.retain(|form| !removed.contains(&form.name));
                context.spatial.retain(|form| !removed.contains(&form.name));
                context.kinetic.retain(|form| !removed.contains(&form.name));
                context
                    .templates
                    .retain(|form| !removed.contains(&form.name));
            }
        }
    }
    let shape = shape_layer_snapshot(shape_model.as_ref(), shape_manifest.as_ref())?;
    let domain = domain_layer_snapshot(domain_model.as_ref(), domain_manifest.as_ref())?;
    let ledger = LedgerLayerSnapshot {
        present: learning_ledger.is_some(),
        ledger_id: learning_ledger
            .as_ref()
            .map(|ledger| ledger.ledger_id.clone()),
        events: learning_ledger
            .as_ref()
            .map(|ledger| ledger.events.len())
            .unwrap_or(0),
        events_digest: learning_ledger.as_ref().map(|ledger| {
            learn::short_digest(&format!(
                "ledger:{}:{}",
                ledger.ledger_id,
                ledger.events.len()
            ))
        }),
        holomovement_digest: learning_ledger
            .as_ref()
            .map(|ledger| ledger.holomovement_digest()),
    };
    let compiled = CompiledFormModel { context, catalog };
    let holomovement_digest =
        compute_holomovement_digest(&compiled, &shape, &domain, &structural, &guide, &ledger);
    let snapshot_digest = compute_snapshot_digest(
        &compiled,
        &shape,
        &domain,
        &structural,
        &guide,
        &ledger,
        &holomovement_digest,
    );
    let snapshot = CompiledModelSnapshot {
        dir,
        compiled,
        snapshot_digest,
        holomovement_digest,
        shape,
        domain,
        structural,
        guide,
        ledger,
        shape_model,
        shape_manifest,
        domain_model,
        domain_manifest,
        learning_ledger,
        structural_value,
        guide_source,
    };
    if verify_holon {
        snapshot.verify_holon_projections()?;
    }
    Ok(snapshot)
}

/// Refresh the ledger's derived holon projections and distinction events from
/// the current model layers. This is an append-only derivation, not a second
/// store: a subsequent `load_snapshot` verifies the same views from the log.
pub fn refresh_holon_projections(explicit: Option<&Path>) -> Result<bool, String> {
    let snapshot = load_snapshot_inner(explicit, false)?;
    let mut ledger_model = ledger::load(&snapshot.dir)?.unwrap_or_default();
    let mut added = false;
    if let Some(shape) = &snapshot.shape_model {
        added |= ledger::append_shape_projection(&mut ledger_model, shape)?;
    }
    if let Some(domain) = &snapshot.domain_model {
        added |= ledger::append_domain_projection(&mut ledger_model, domain)?;
    }
    added |= snapshot.append_holon_projections(&mut ledger_model)?;
    if added {
        ledger::save(&snapshot.dir, &ledger_model)?;
    }
    Ok(added)
}

/// Load and compile every form layer from the model directory.
pub fn load_context(explicit: Option<&Path>) -> Result<LearnedContext, String> {
    let dir = model::model_dir(explicit)?;
    let shape_model = model::load(&dir)?;
    let domain_model = domain::load_domain_model(&dir)?;
    let structural = load_structural_model(&dir.join(STRUCTURAL_FILE))?;
    Ok(compile_context(
        shape_model.as_ref(),
        domain_model.as_ref(),
        &structural,
    ))
}

fn compile_context(
    shape_model: Option<&model::ShapeModel>,
    domain_model: Option<&domain::DomainModel>,
    structural: &StructuralModel,
) -> LearnedContext {
    let mut forms = Vec::new();
    let mut shape_id: Option<String> = None;
    let mut domain_id: Option<String> = None;
    if let Some(model) = shape_model {
        shape_id = Some(model.model_id.clone());
        for shape in &model.shapes {
            let library_provenance: Vec<&model::ShapeProvenance> = shape
                .provenance
                .iter()
                .filter(|provenance| provenance.source.starts_with("library:"))
                .collect();
            if library_provenance.is_empty() {
                continue;
            }
            let sources: Vec<String> = library_provenance
                .iter()
                .map(|provenance| crate::privacy::source_ref("form", &provenance.source))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let provenance: Vec<String> = library_provenance
                .iter()
                .map(|item| {
                    format!(
                        "{}#{}",
                        crate::privacy::source_ref("form", &item.source),
                        item.locator
                    )
                })
                .collect();
            let name = shape
                .pattern
                .get("name")
                .and_then(serde_json::Value::as_str)
                .or_else(|| {
                    shape
                        .pattern
                        .get("form")
                        .and_then(serde_json::Value::as_str)
                })
                .or_else(|| {
                    shape
                        .pattern
                        .get("relation")
                        .and_then(serde_json::Value::as_str)
                })
                .or_else(|| {
                    shape
                        .pattern
                        .get("kind")
                        .and_then(serde_json::Value::as_str)
                })
                .unwrap_or(&shape.scheme)
                .to_string();
            let phases = shape
                .pattern
                .get("phases")
                .or_else(|| shape.pattern.get("blocks"))
                .and_then(serde_json::Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(serde_json::Value::as_str)
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let mut tokens = BTreeSet::new();
            collect_pattern_tokens(&shape.pattern, &mut tokens);
            if shape.scheme == crate::form_blocks::DOCUMENT_SCHEME {
                for binding in &model.surface_bindings {
                    if binding.get("shape").and_then(serde_json::Value::as_str)
                        == Some(shape.id.as_str())
                        && binding.get("role").and_then(serde_json::Value::as_str) == Some("token")
                        && let Some(token) =
                            binding.get("surface").and_then(serde_json::Value::as_str)
                        && crate::form_blocks::PLAN_VOCABULARY.contains(&token)
                    {
                        tokens.insert(token.to_string());
                    }
                }
            }
            let expression = shape
                .pattern
                .get("expression")
                .or_else(|| shape.pattern.get("formula"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string();
            forms.push(LearnedForm {
                scheme: shape.scheme.clone(),
                name,
                constraints: shape.constraints.clone(),
                slots: shape.slots.keys().cloned().collect(),
                phases,
                tokens: tokens.into_iter().collect(),
                expression,
                sources,
                provenance,
            });
        }
    }
    if let Some(domain_model) = domain_model {
        domain_id = Some(domain_model.model_id.clone());
        for term in &domain_model.terms {
            let abstract_kind = matches!(
                term.kind.as_str(),
                "effect_role"
                    | "output_effect"
                    | "file_effect"
                    | "concurrency_effect"
                    | "network_effect"
                    | "relation"
                    | "law"
                    | "property"
                    | "expression"
                    | "branch"
                    | "field"
            );
            if term.kind == "conflict" || (term.support < 2 && !abstract_kind) {
                continue;
            }
            let sources: Vec<String> = term
                .sources
                .iter()
                .filter(|source| source.starts_with("library:"))
                .cloned()
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            if sources.is_empty() {
                continue;
            }
            let mut tokens = BTreeSet::new();
            push_words(&term.name, &mut tokens);
            push_words(&term.kind, &mut tokens);
            for alias in &term.aliases {
                push_words(alias, &mut tokens);
            }
            forms.push(LearnedForm {
                scheme: "term".to_string(),
                name: term.name.clone(),
                constraints: Vec::new(),
                slots: Vec::new(),
                phases: Vec::new(),
                tokens: tokens.into_iter().collect(),
                expression: format!("{} : {}", term.name, term.kind),
                provenance: sources
                    .iter()
                    .map(|source| format!("{source}#term:{}", term.name))
                    .collect(),
                sources,
            });
        }
        for domain in &domain_model.domains {
            if domain_model.is_retracted(&domain.id) {
                continue;
            }
            let library_provenance: Vec<&domain::DomainProvenance> = domain
                .provenance
                .iter()
                .filter(|provenance| provenance.source.starts_with("library:"))
                .collect();
            if library_provenance.is_empty() {
                continue;
            }
            let sources: Vec<String> = library_provenance
                .iter()
                .map(|provenance| crate::privacy::source_ref("form", &provenance.source))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            let provenance: Vec<String> = library_provenance
                .iter()
                .map(|item| {
                    format!(
                        "{}#{}",
                        crate::privacy::source_ref("form", &item.source),
                        item.locator
                    )
                })
                .collect();
            for law in &domain.laws {
                let mut tokens = BTreeSet::new();
                push_words(&law.name, &mut tokens);
                push_words(&law.kind, &mut tokens);
                push_words(&law.formula, &mut tokens);
                push_words(&domain.kind, &mut tokens);
                push_words(&domain.name, &mut tokens);
                forms.push(LearnedForm {
                    scheme: "law".to_string(),
                    name: law.name.clone(),
                    constraints: Vec::new(),
                    slots: Vec::new(),
                    phases: Vec::new(),
                    tokens: tokens.into_iter().collect(),
                    expression: law.formula.clone(),
                    sources: sources.clone(),
                    provenance: provenance.clone(),
                });
            }
        }
    }
    let (structural_id, spatial, kinetic, templates) = structural;
    let base_model_id = match (shape_id, domain_id) {
        (Some(shape), Some(domain)) => Some(format!("shape:{shape} domain:{domain}")),
        (Some(shape), None) => Some(shape),
        (None, Some(domain)) => Some(format!("domain:{domain}")),
        (None, None) => None,
    };
    let model_id = match (base_model_id, structural_id.clone()) {
        (Some(base), Some(structural)) => Some(format!("{base} structural:{structural}")),
        (Some(base), None) => Some(base),
        (None, Some(structural)) => Some(format!("structural:{structural}")),
        (None, None) => None,
    };
    LearnedContext {
        model_id,
        forms,
        spatial: spatial.clone(),
        kinetic: kinetic.clone(),
        templates: templates.clone(),
    }
}

/// Load every form layer and expose one shared-IR catalog alongside context.
pub fn load_compiled(explicit: Option<&Path>) -> Result<CompiledFormModel, String> {
    let dir = model::model_dir(explicit)?;
    let context = load_context(explicit)?;
    let mut catalog = FormCatalog::from_context(&context);
    let guide = dir.join(GUIDE_FILE);
    if guide.is_file() {
        catalog = rheo_reason::form_guide::load_into_catalog(catalog, &guide)?;
    }
    Ok(CompiledFormModel { context, catalog })
}

/// Load a structural model of layout and guarded-transition examples. Each
/// example set is induced through the generic spatial/kinetic inducers; a
/// malformed or inconsistent example set refuses by name.
pub fn load_structural_model(path: &Path) -> Result<StructuralModel, String> {
    let Some(value) = read_structural_value(path)? else {
        return Ok((None, Vec::new(), Vec::new(), Vec::new()));
    };
    compile_structural_value(&value)
}

fn read_structural_value(path: &Path) -> Result<Option<serde_json::Value>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let value =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Some(value))
}

fn compile_structural_value(value: &serde_json::Value) -> Result<StructuralModel, String> {
    let model_id = value
        .get("model_id")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let string_list = |item: Option<&serde_json::Value>| -> Vec<String> {
        item.and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut spatial = Vec::new();
    for entry in value
        .get("spatial")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = entry
            .get("name")
            .and_then(serde_json::Value::as_str)
            .ok_or("structural spatial form needs a name")?
            .to_string();
        let examples: Vec<Vec<String>> = entry
            .get("examples")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| format!("structural spatial form `{name}` needs examples"))?
            .iter()
            .map(|example| string_list(Some(example)))
            .collect();
        let composition = rheo_reason::spatial::induce(&examples)
            .map_err(|reason| format!("structural spatial form `{name}`: {reason}"))?;
        spatial.push(LearnedSpatial {
            name,
            composition,
            sources: string_list(entry.get("sources")),
            provenance: string_list(entry.get("provenance")),
        });
    }
    let mut kinetic = Vec::new();
    for entry in value
        .get("kinetic")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = entry
            .get("name")
            .and_then(serde_json::Value::as_str)
            .ok_or("structural kinetic form needs a name")?
            .to_string();
        let examples = |key: &str| -> Result<Vec<rheo_reason::kinetic::GuardedExample>, String> {
            let mut out = Vec::new();
            for item in entry
                .get(key)
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
            {
                let field = |key: &str| {
                    item.get(key)
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                        .ok_or_else(|| format!("structural kinetic form `{name}` needs `{key}`"))
                };
                let role = field("role")?;
                let state = field("state")?;
                let event = field("event")?;
                let next = field("next")?;
                let features: Vec<(String, String)> = item
                    .get("features")
                    .and_then(serde_json::Value::as_object)
                    .map(|map| {
                        map.iter()
                            .filter_map(|(key, value)| {
                                value.as_str().map(|value| (key.clone(), value.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                out.push(rheo_reason::kinetic::GuardedExample {
                    role,
                    state,
                    event,
                    features: features.into_iter().collect(),
                    next,
                });
            }
            Ok(out)
        };
        let positives = examples("positives")?;
        let negatives = examples("negatives")?;
        let induced = rheo_reason::kinetic::induce_guarded(&positives, &negatives)
            .map_err(|reason| format!("structural kinetic form `{name}`: {reason}"))?;
        kinetic.push(LearnedKinetic {
            name,
            kinetic: induced,
            sources: string_list(entry.get("sources")),
            provenance: string_list(entry.get("provenance")),
        });
    }
    let mut templates = Vec::new();
    for entry in value
        .get("templates")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
    {
        let name = entry
            .get("name")
            .and_then(serde_json::Value::as_str)
            .ok_or("structural template needs a name")?
            .to_string();
        let replaces = entry
            .get("replaces")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        let params = string_list(entry.get("params"));
        let mut atoms = Vec::new();
        for atom in entry
            .get("atoms")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
        {
            let template = atom
                .get("template")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| format!("structural template `{name}` atom needs a template"))?
                .to_string();
            let mut bindings = std::collections::BTreeMap::new();
            for (hole, value) in atom
                .get("bindings")
                .and_then(serde_json::Value::as_object)
                .into_iter()
                .flatten()
            {
                let binding = if let Some(port) =
                    value.get("port").and_then(serde_json::Value::as_str)
                {
                    TemplateBinding::Port(port.to_string())
                } else if let Some(constant) =
                    value.get("const").and_then(serde_json::Value::as_str)
                {
                    TemplateBinding::Const(constant.to_string())
                } else {
                    return Err(format!(
                        "structural template `{name}` atom `{template}` binding `{hole}` needs `port` or `const`"
                    ));
                };
                bindings.insert(hole.clone(), binding);
            }
            atoms.push(LearnedTemplateAtom { template, bindings });
        }
        templates.push(LearnedTemplate {
            name,
            replaces,
            params,
            atoms,
            sources: string_list(entry.get("sources")),
            provenance: string_list(entry.get("provenance")),
        });
    }
    Ok((model_id, spatial, kinetic, templates))
}

fn push_words(text: &str, out: &mut BTreeSet<String>) {
    let mut word = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            word.push(ch.to_ascii_lowercase());
        } else if !word.is_empty() {
            out.insert(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        out.insert(word);
    }
}

fn collect_pattern_tokens(value: &serde_json::Value, out: &mut BTreeSet<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                if matches!(key.as_str(), "kind" | "form" | "operation" | "relation")
                    && let Some(text) = item.as_str()
                {
                    out.insert(text.to_ascii_lowercase());
                }
                collect_pattern_tokens(item, out);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                collect_pattern_tokens(item, out);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rheo-form-model-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn base_guide() -> &'static str {
        "# Writing Shapes\nlicense: CC-BY-4.0\n\n```rheo-form paragraph\nslots: claim: claim required, evidence: span* required\norder: claim -> evidence\ngrounding: claim => finding; span => source-span\nrenderer: paragraph_default\n```\n"
    }

    fn base_structural() -> serde_json::Value {
        serde_json::json!({
            "model_id": "structural_test",
            "kinetic": [{
                "name": "guarded_modes",
                "positives": [
                    {"role":"adversary","state":"pursue","event":"special","features":{"window":"open"},"next":"evade"},
                    {"role":"adversary","state":"evade","event":"contact","features":{"window":"open"},"next":"return"},
                    {"role":"adversary","state":"evade","event":"contact","features":{"window":"closed"},"next":"pursue"}
                ],
                "negatives": [{"role":"adversary","state":"evade","event":"contact","features":{"window":"unknown"},"next":"return"}],
                "sources": ["structural:test"],
                "provenance": ["structural:test#1"]
            }]
        })
    }

    fn write_base_layers(dir: &Path) -> (model::ShapeModel, domain::DomainModel) {
        let shape = model::ShapeModel::empty();
        let shape_manifest = model::ShapeManifest {
            model_id: shape.model_id.clone(),
            ..Default::default()
        };
        model::save(dir, &shape, &shape_manifest).unwrap();
        let domain_model = domain::DomainModel::empty();
        let domain_manifest = domain::DomainManifest {
            model_id: domain_model.model_id.clone(),
            ..Default::default()
        };
        domain::save_domain_model(dir, &domain_model, &domain_manifest).unwrap();
        let ledger = ledger::LearningLedger::default();
        ledger::save(dir, &ledger).unwrap();
        fs::write(dir.join(GUIDE_FILE), base_guide()).unwrap();
        fs::write(
            dir.join(STRUCTURAL_FILE),
            serde_json::to_string_pretty(&base_structural()).unwrap(),
        )
        .unwrap();
        (shape, domain_model)
    }

    #[test]
    fn structural_model_compiles_through_one_path() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-form-model-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(STRUCTURAL_FILE);
        let body = serde_json::json!({
            "model_id": "structural_test",
            "kinetic": [{
                "name": "guarded_modes",
                "positives": [
                    {"role":"adversary","state":"pursue","event":"special","features":{"window":"open"},"next":"evade"},
                    {"role":"adversary","state":"evade","event":"contact","features":{"window":"open"},"next":"return"},
                    {"role":"adversary","state":"evade","event":"contact","features":{"window":"closed"},"next":"pursue"}
                ],
                "negatives": [{"role":"adversary","state":"evade","event":"contact","features":{"window":"unknown"},"next":"return"}],
                "sources": ["structural:test"],
                "provenance": ["structural:test#1"]
            }],
            "templates": [{
                "name": "nonempty_line_filter",
                "replaces": "lines_main",
                "params": [],
                "atoms": [{"template": "lines_main", "bindings": {"predicate": {"const": "!line.trim().is_empty()"}}}],
                "sources": ["structural:test"],
                "provenance": ["structural:test#2"]
            }]
        });
        fs::write(&path, serde_json::to_string_pretty(&body).unwrap()).unwrap();
        let guide = "# Writing Shapes\nlicense: CC-BY-4.0\n\n```rheo-form paragraph\nslots: claim: claim required, evidence: span* required\norder: claim -> evidence\ngrounding: claim => finding; span => source-span\nrenderer: paragraph_default\n```\n";
        fs::write(dir.join(GUIDE_FILE), guide).unwrap();
        let (id, spatial, kinetic, templates) = load_structural_model(&path).expect("structural");
        assert_eq!(id.as_deref(), Some("structural_test"));
        assert!(spatial.is_empty());
        assert_eq!(kinetic.len(), 1);
        assert_eq!(templates.len(), 1);
        assert_eq!(templates[0].name, "nonempty_line_filter");
        let context = LearnedContext {
            model_id: id,
            kinetic,
            templates,
            ..Default::default()
        };
        let catalog = FormCatalog::from_context(&context);
        assert!(catalog.find("guarded_modes").is_some());
        assert!(catalog.find("nonempty_line_filter").is_some());
        assert_eq!(catalog.summary().1, 2);
        let compiled = load_compiled(Some(&dir)).expect("compiled model");
        assert_eq!(
            compiled.context.model_id.as_deref(),
            Some("structural:structural_test")
        );
        assert!(compiled.catalog.find("guarded_modes").is_some());
        assert!(compiled.catalog.find("role_state").is_some());
        assert!(compiled.catalog.find("paragraph").is_some());
        assert_eq!(compiled.catalog.guide_digests.len(), 1);
        assert!(compiled.catalog.summary().0 > 10);
        let digest = compiled.catalog_digest();
        fs::write(
            dir.join(GUIDE_FILE),
            guide.replace("renderer: paragraph_default", "renderer: paragraph_alt"),
        )
        .unwrap();
        let changed = load_compiled(Some(&dir)).expect("changed model");
        assert_ne!(digest, changed.catalog_digest());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn document_forms_compile_into_supported_document_specs() {
        let dir = scratch("document-form-compile");
        let one = "# Validate input\n\n1. Read the input value.\n2. Check the guard.\n\nWarning: rejected input must not be persisted.\n";
        let two = "# Parse request\n\n1. Parse the request body.\n2. Validate the guard.\n\nWarning: missing input must not be stored.\n";
        let inputs = vec![
            crate::learn::TrainInput {
                key: "library:a.md".to_string(),
                path: dir.join("a.md"),
                kind: "library".to_string(),
                content: Ok(one.to_string()),
            },
            crate::learn::TrainInput {
                key: "library:b.md".to_string(),
                path: dir.join("b.md"),
                kind: "library".to_string(),
                content: Ok(two.to_string()),
            },
        ];
        model::train_inputs(&dir, inputs).unwrap();
        let compiled = load_compiled(Some(&dir)).expect("compiled model");
        let spec = compiled
            .catalog
            .find("doc_procedure_constraint")
            .expect("learned document form");
        assert_eq!(spec.scheme, rheo_reason::form_spec::FormScheme::Document);
        assert_eq!(
            spec.slot("procedure").map(|slot| slot.kind.clone()),
            Some(rheo_reason::form_spec::SlotKind::Procedure)
        );
        assert_eq!(
            spec.slot("constraint").map(|slot| slot.kind.clone()),
            Some(rheo_reason::form_spec::SlotKind::Constraint)
        );
        assert_eq!(
            spec.order,
            vec![("procedure".to_string(), "constraint".to_string())]
        );
        assert!(spec.effects.contains(&"validate".to_string()), "{spec:?}");
        assert!(spec.effects.contains(&"parse".to_string()), "{spec:?}");
        assert_eq!(spec.provenance.sources.len(), 2);
        assert_eq!(spec.tier, rheo_reason::form_spec::FormTier::Inferred);

        use rheo_reason::form_document::{
            DocumentFinding, parse_document, plan_document, render_document,
        };
        use rheo_reason::form_spec::PlanGoal;
        let findings = vec![
            DocumentFinding::claim(
                "p",
                "geometry",
                "Read the input value.",
                "library:a.md#line:3",
            ),
            DocumentFinding::claim(
                "c",
                "geometry",
                "Rejected input must not be persisted.",
                "library:a.md#line:6",
            ),
        ];
        let goal = PlanGoal::new("generate")
            .shape("doc_procedure_constraint")
            .topic("geometry");
        let plan = plan_document(&goal, &compiled.catalog, &findings).expect("document plan");
        let text = render_document(&plan).expect("render learned document form");
        let receipt = parse_document(&text, &plan.form, &plan.demand, plan.instances.len());
        assert!(receipt.ok, "{receipt:?}\n{text}");
        assert_eq!(receipt.slots.get("procedure"), Some(&1));
        assert_eq!(receipt.slots.get("constraint"), Some(&1));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn snapshot_digest_covers_every_layer_and_distinguishes_absence() {
        let dir = scratch("snapshot-layers");
        let (shape, domain_model) = write_base_layers(&dir);
        let base = load_snapshot(Some(&dir)).expect("snapshot");
        base.verify().expect("snapshot verifies");
        assert!(base.shape.present);
        assert!(base.domain.present);
        assert!(base.structural.present);
        assert!(base.guide.present);
        assert!(base.ledger.present);
        assert_eq!(base.shape.form_admission_count, 0);

        fs::write(
            dir.join(GUIDE_FILE),
            base_guide().replace("paragraph_default", "paragraph_alt"),
        )
        .unwrap();
        let guide_changed = load_snapshot(Some(&dir)).expect("guide changed");
        assert_ne!(base.snapshot_digest, guide_changed.snapshot_digest);

        let mut structural = base_structural();
        structural["model_id"] = serde_json::json!("structural_alt");
        fs::write(
            dir.join(STRUCTURAL_FILE),
            serde_json::to_string_pretty(&structural).unwrap(),
        )
        .unwrap();
        let structural_changed = load_snapshot(Some(&dir)).expect("structural changed");
        assert_ne!(
            guide_changed.snapshot_digest,
            structural_changed.snapshot_digest
        );
        assert_eq!(
            structural_changed.structural.model_id.as_deref(),
            Some("structural_alt")
        );

        let mut shape_changed = shape.clone();
        shape_changed.parent_id = Some("shape_parent".to_string());
        let shape_manifest = model::ShapeManifest {
            model_id: shape_changed.model_id.clone(),
            ..Default::default()
        };
        model::save(&dir, &shape_changed, &shape_manifest).unwrap();
        let after_shape = load_snapshot(Some(&dir)).expect("shape changed");
        assert_ne!(
            structural_changed.snapshot_digest,
            after_shape.snapshot_digest
        );

        let mut domain_changed = domain_model.clone();
        domain_changed.parent_id = Some("domain_parent".to_string());
        let domain_manifest = domain::DomainManifest {
            model_id: domain_changed.model_id.clone(),
            ..Default::default()
        };
        domain::save_domain_model(&dir, &domain_changed, &domain_manifest).unwrap();
        let after_domain = load_snapshot(Some(&dir)).expect("domain changed");
        assert_ne!(after_shape.snapshot_digest, after_domain.snapshot_digest);

        let mut learning = ledger::load(&dir).unwrap().unwrap();
        learning.append(ledger::LearningEvent::Unresolved {
            query_key: crate::privacy::query_key_for("snapshot probe"),
            tokens: vec!["gap:unclassified_gap".to_string()],
            reason: "snapshot_test".to_string(),
            model_id: "model_probe".to_string(),
        });
        ledger::save(&dir, &learning).unwrap();
        let after_ledger = load_snapshot(Some(&dir)).expect("ledger changed");
        assert_ne!(after_domain.snapshot_digest, after_ledger.snapshot_digest);

        fs::remove_file(dir.join(GUIDE_FILE)).unwrap();
        fs::remove_file(dir.join(STRUCTURAL_FILE)).unwrap();
        let absent = load_snapshot(Some(&dir)).expect("absent optional layers");
        absent.verify().expect("absent snapshot verifies");
        assert!(!absent.guide.present);
        assert!(absent.guide.digests.is_empty());
        assert!(!absent.structural.present);
        assert!(absent.structural.generated_forms.is_empty());
        assert_ne!(after_ledger.snapshot_digest, absent.snapshot_digest);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn snapshot_cache_reuses_unchanged_layers_and_invalidates_on_edit() {
        let dir = scratch("snapshot-cache");
        write_base_layers(&dir);
        let first = load_snapshot(Some(&dir)).expect("cold snapshot");
        let t0 = std::time::Instant::now();
        let second = load_snapshot(Some(&dir)).expect("warm snapshot");
        let warm = t0.elapsed();
        assert_eq!(first.snapshot_digest, second.snapshot_digest);
        assert!(warm.as_millis() < 25, "warm load took {warm:?}");
        let guide_path = dir.join(GUIDE_FILE);
        let prior = fs::read_to_string(&guide_path).unwrap();
        fs::write(&guide_path, format!("{prior}\n")).unwrap();
        let third = load_snapshot(Some(&dir)).expect("invalidated snapshot");
        assert_ne!(first.snapshot_digest, third.snapshot_digest);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn receipt_snapshot_digest_is_absent_without_layers_and_matches_snapshot() {
        let root = scratch("receipt-digest");
        let dir = root.join("models");
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(verified_snapshot_digest(Some(&dir)), None);
        write_base_layers(&dir);
        let snapshot = load_snapshot(Some(&dir)).expect("snapshot");
        assert_eq!(
            verified_snapshot_digest(Some(&dir)),
            Some(snapshot.snapshot_digest.clone())
        );
        assert_eq!(
            snapshot_digest(Some(&dir)).expect("digest"),
            snapshot.snapshot_digest
        );
        if std::env::var_os("RHEO_MODEL_DIR").is_none() {
            assert_eq!(
                receipt_snapshot_digest(&root),
                Some(snapshot.snapshot_digest.clone())
            );
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn snapshot_refuses_corrupt_guide_and_structural_layers() {
        let dir = scratch("snapshot-corrupt");
        write_base_layers(&dir);
        fs::write(
            dir.join(GUIDE_FILE),
            "```rheo-form broken\nslots: x: claim required\n",
        )
        .unwrap();
        let guide_error = load_snapshot(Some(&dir)).expect_err("corrupt guide must refuse");
        assert!(guide_error.contains("guide"), "{guide_error}");

        fs::write(dir.join(GUIDE_FILE), base_guide()).unwrap();
        fs::write(dir.join(STRUCTURAL_FILE), "{\"spatial\":[{}]}").unwrap();
        let structural_error =
            load_snapshot(Some(&dir)).expect_err("corrupt structural must refuse");
        assert!(
            structural_error.contains("structural"),
            "{structural_error}"
        );

        fs::write(
            dir.join(STRUCTURAL_FILE),
            serde_json::to_string_pretty(&base_structural()).unwrap(),
        )
        .unwrap();
        let mut snapshot = load_snapshot(Some(&dir)).expect("restored snapshot");
        snapshot.structural.model_id = Some("tampered".to_string());
        assert!(snapshot.verify().is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unified_holomovement_digest_covers_forms_and_domain_and_rejects_stale_projections() {
        let dir = scratch("holomovement-digest");
        write_base_layers(&dir);
        let base = load_snapshot(Some(&dir)).expect("snapshot");
        base.verify().expect("base verifies");
        assert!(base.holomovement_digest.starts_with("holon_"));
        assert_ne!(base.holomovement_digest, base.snapshot_digest);

        // Adding a form without any separate evidence event changes the one
        // unified digest; no manual form/domain sync is needed.
        let mut structural = base_structural();
        structural["kinetic"].as_array_mut().unwrap().push(serde_json::json!({
            "name": "second_form",
            "positives": [{"role":"player","state":"wait","event":"tick","features":{},"next":"move"}],
            "negatives": [{"role":"player","state":"wait","event":"tick","features":{"blocked":"true"},"next":"wait"}],
            "sources": ["structural:test"],
            "provenance": ["structural:test#2"]
        }));
        fs::write(
            dir.join(STRUCTURAL_FILE),
            serde_json::to_string_pretty(&structural).unwrap(),
        )
        .unwrap();
        let added_form = load_snapshot(Some(&dir)).expect("form added");
        assert_ne!(base.holomovement_digest, added_form.holomovement_digest);
        assert_ne!(base.catalog_digest(), added_form.catalog_digest());

        // Editing a domain insight changes the same unified digest.
        let mut domain = domain::DomainModel::empty();
        domain.parent_id = Some("domain_parent".to_string());
        let manifest = domain::DomainManifest {
            model_id: domain.model_id.clone(),
            ..Default::default()
        };
        domain::save_domain_model(&dir, &domain, &manifest).unwrap();
        let edited_domain = load_snapshot(Some(&dir)).expect("domain edited");
        assert_ne!(
            added_form.holomovement_digest,
            edited_domain.holomovement_digest
        );

        // Projections derived from the snapshot enter the same ledger and
        // verify; a stale or disagreeing form/domain view refuses.
        let mut ledger_model = ledger::load(&dir).unwrap().unwrap();
        assert!(
            edited_domain
                .append_holon_projections(&mut ledger_model)
                .expect("append projections")
        );
        ledger::save(&dir, &ledger_model).unwrap();
        let projected = load_snapshot(Some(&dir)).expect("projected verifies");
        projected.verify().expect("projected snapshot verifies");
        assert!(projected.holomovement_digest.starts_with("holon_"));
        assert_ne!(
            projected.holomovement_digest,
            edited_domain.holomovement_digest
        );
        assert_eq!(projected.catalog_digest(), edited_domain.catalog_digest());
        let order_digest = projected.order_digest();
        assert!(
            projected
                .holon_projections()
                .iter()
                .any(|(layer, model_id, projection)| layer == "order-lattice"
                    && model_id == &format!("order:{order_digest}")
                    && projection
                        .get("order_digest")
                        .and_then(|value| value.as_str())
                        == Some(order_digest.as_str())),
            "the global order is one ledger projection with its digest"
        );
        let higher_digest =
            rheo_reason::higher_form::higher_order_digest(&projected.higher_orders());
        assert!(
            projected
                .holon_projections()
                .iter()
                .any(|(layer, model_id, projection)| layer == "higher-orders"
                    && model_id == &format!("higher:{higher_digest}")
                    && projection
                        .get("higher_digest")
                        .and_then(|value| value.as_str())
                        == Some(higher_digest.as_str())),
            "higher-order forms are one bounded ledger projection"
        );

        // Changing the form view while the ledger still carries the old
        // form-catalog projection refuses: two views disagree on a key.
        let mut changed = structural;
        changed["kinetic"][0]["positives"][0]["event"] = serde_json::json!("alt_event");
        fs::write(
            dir.join(STRUCTURAL_FILE),
            serde_json::to_string_pretty(&changed).unwrap(),
        )
        .unwrap();
        let disagree = load_snapshot(Some(&dir)).expect_err("stale projection must refuse");
        assert!(disagree.contains("form-catalog"), "{disagree}");

        // Re-projecting the current snapshot is a derived view update, not a
        // second truth; the digest and verification agree again.
        let current = load_compiled(Some(&dir)).expect("current compiled");
        assert!(current.catalog.find("second_form").is_some());
        let mut ledger_model = ledger::load(&dir).unwrap().unwrap();
        let snapshot = CompiledModelSnapshot {
            dir: dir.clone(),
            compiled: current,
            snapshot_digest: String::new(),
            holomovement_digest: String::new(),
            shape: ShapeLayerSnapshot {
                present: edited_domain.shape.present,
                model_id: edited_domain.shape.model_id.clone(),
                model_digest: edited_domain.shape.model_digest.clone(),
                manifest_present: edited_domain.shape.manifest_present,
                manifest_model_id: edited_domain.shape.manifest_model_id.clone(),
                manifest_digest: edited_domain.shape.manifest_digest.clone(),
                form_admission_count: edited_domain.shape.form_admission_count,
                form_admissions_digest: edited_domain.shape.form_admissions_digest.clone(),
            },
            domain: edited_domain.domain.clone(),
            structural: structural_layer_snapshot(
                true,
                Some(&changed),
                &compile_structural_value(&changed).unwrap(),
            )
            .unwrap(),
            guide: edited_domain.guide.clone(),
            ledger: edited_domain.ledger.clone(),
            shape_model: edited_domain.shape_model.clone(),
            shape_manifest: edited_domain.shape_manifest.clone(),
            domain_model: edited_domain.domain_model.clone(),
            domain_manifest: edited_domain.domain_manifest.clone(),
            learning_ledger: None,
            structural_value: Some(changed),
            guide_source: edited_domain.guide_source.clone(),
        };
        // Recompute via load_snapshot after appending projections from a
        // freshly compiled snapshot built by load_snapshot's own verifier is
        // circular; append the projections directly from the current views.
        assert!(
            snapshot
                .append_holon_projections(&mut ledger_model)
                .expect("re-project current views")
        );
        ledger::save(&dir, &ledger_model).unwrap();
        let recompiled = load_snapshot(Some(&dir)).expect("re-projected");
        recompiled.verify().expect("re-projected verifies");
        assert_ne!(
            recompiled.holomovement_digest,
            edited_domain.holomovement_digest
        );

        // A disagreeing higher-orders projection refuses by layer name.
        let mut ledger_model = ledger::load(&dir).unwrap().unwrap();
        ledger::append_holon_projection(
            &mut ledger_model,
            "higher-orders",
            "higher:stale",
            &serde_json::json!({"higher_digest": "stale", "count": 0}),
        )
        .unwrap();
        ledger::save(&dir, &ledger_model).unwrap();
        let stale = load_snapshot(Some(&dir)).expect_err("stale higher orders must refuse");
        assert!(stale.contains("higher-orders"), "{stale}");

        // A disagreeing order-lattice projection refuses by layer name.
        let mut ledger_model = ledger::load(&dir).unwrap().unwrap();
        ledger::append_holon_projection(
            &mut ledger_model,
            "order-lattice",
            "order:stale",
            &serde_json::json!({"order_digest": "stale"}),
        )
        .unwrap();
        ledger::save(&dir, &ledger_model).unwrap();
        let stale = load_snapshot(Some(&dir)).expect_err("stale order projection must refuse");
        assert!(stale.contains("order-lattice"), "{stale}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn form_closure_and_ledger_retraction_update_dependent_plan_and_catalog() {
        let dir = scratch("form-relations");
        write_base_layers(&dir);
        let base = load_snapshot(Some(&dir)).expect("snapshot");
        let closure = base.form_closure("game_loop").expect("closure");
        let closure_ids: BTreeSet<&str> = closure.iter().map(|field| field.id.as_str()).collect();
        assert!(closure_ids.contains("game_loop"));
        assert!(closure_ids.contains("maze"), "maze requires game_loop");
        assert!(
            closure_ids.contains("collect"),
            "collect requires game_loop"
        );
        assert!(closure.iter().all(|field| !field.provenance.is_empty()));

        let request = "a 20x20 maze with ghosts, pellets, score, arrows";
        let before_plan = base.plan_program(request).expect("plan");
        assert!(
            before_plan
                .participation
                .active
                .iter()
                .any(|id| id == "maze" || id == "game_loop"),
            "base plan must activate a maze form: {:?}",
            before_plan.participation.active
        );

        // A lower-level failed outcome retracts game_loop and its dependents
        // through the one ledger. The snapshot catalog and plan participation
        // change with no separate sync.
        let mut ledger_model = ledger::load(&dir).unwrap().unwrap();
        ledger_model.append(ledger::LearningEvent::Feedback {
            feedback: ledger::FeedbackRecord {
                target: "game_loop".to_string(),
                outcome: "failed_test".to_string(),
                witness: "test:maze_contract".to_string(),
                removed: vec!["game_loop".to_string()],
            },
        });
        ledger::save(&dir, &ledger_model).unwrap();
        let pruned = load_snapshot(Some(&dir)).expect("pruned snapshot");
        assert!(pruned.compiled.catalog.find("game_loop").is_none());
        assert!(pruned.compiled.catalog.find("maze").is_none());
        assert!(pruned.compiled.catalog.find("collect").is_none());
        let after_plan = pruned.plan_program(request).expect("pruned plan");
        assert!(
            !after_plan
                .participation
                .active
                .iter()
                .any(|id| id == "maze" || id == "game_loop")
        );
        assert_ne!(
            before_plan.participation.active,
            after_plan.participation.active
        );
        assert_ne!(base.holomovement_digest, pruned.holomovement_digest);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ledger_reconstructs_every_layer_and_carries_provenanced_distinction_events() {
        let dir = scratch("ledger-canonical");
        write_base_layers(&dir);
        let base = load_snapshot(Some(&dir)).expect("snapshot");
        let mut ledger_model = ledger::load(&dir).unwrap().unwrap();
        ledger::append_shape_projection(&mut ledger_model, base.shape_model.as_ref().unwrap())
            .unwrap();
        ledger::append_domain_projection(&mut ledger_model, base.domain_model.as_ref().unwrap())
            .unwrap();
        assert!(base.append_holon_projections(&mut ledger_model).unwrap());
        let distinctions_before = ledger_model.distinctions().len();
        assert!(distinctions_before > 0);
        assert!(
            ledger_model
                .distinctions()
                .iter()
                .any(|distinction| distinction.source == "derived:order-lattice"
                    && distinction.tier == "inferred"),
            "the highest connectors are re-enfolded as inferred distinctions"
        );
        for distinction in ledger_model.distinctions() {
            assert!(!distinction.key.is_empty());
            assert!(!distinction.form.is_empty());
            assert!(!distinction.source.is_empty());
            assert!(!distinction.span.is_empty());
            assert!(!distinction.transformation.is_empty());
            assert!(!distinction.falsifier.is_empty());
            assert!(!distinction.tier.is_empty());
        }
        // Re-appending the same projections and distinctions is idempotent.
        assert!(!base.append_holon_projections(&mut ledger_model).unwrap());
        assert_eq!(ledger_model.distinctions().len(), distinctions_before);
        ledger::save(&dir, &ledger_model).unwrap();

        let projected = load_snapshot(Some(&dir)).expect("projected");
        projected.verify().expect("projected verifies");

        // Remove every layer model/source file; the ledger projections alone
        // reconstruct the same snapshot and the same unified digests.
        fs::remove_file(model::model_paths(&dir).0).unwrap();
        fs::remove_file(domain::domain_paths(&dir).0).unwrap();
        fs::remove_file(dir.join(STRUCTURAL_FILE)).unwrap();
        fs::remove_file(dir.join(GUIDE_FILE)).unwrap();
        let reconstructed = load_snapshot(Some(&dir)).expect("ledger reconstructs snapshot");
        reconstructed.verify().expect("reconstructed verifies");
        assert_eq!(reconstructed.snapshot_digest, projected.snapshot_digest);
        assert_eq!(
            reconstructed.holomovement_digest,
            projected.holomovement_digest
        );
        assert_eq!(reconstructed.catalog_digest(), projected.catalog_digest());
        assert_eq!(
            reconstructed.order_digest(),
            projected.order_digest(),
            "the ledger rebuilds the same order lattice"
        );
        assert!(reconstructed.shape_model.is_some());
        assert!(reconstructed.domain_model.is_some());
        assert!(reconstructed.structural_value.is_some());
        assert!(reconstructed.guide_source.is_some());
        assert_eq!(
            reconstructed
                .learning_ledger
                .as_ref()
                .unwrap()
                .distinctions()
                .len(),
            distinctions_before
        );

        // A derived connector promoted to a stronger tier on replay refuses.
        let mut tampered = ledger::load(&dir).unwrap().unwrap();
        ledger::append_distinction(
            &mut tampered,
            &ledger::DistinctionRecord {
                key: "derived_tampered".to_string(),
                form: "higher_tampered".to_string(),
                source: "derived:order-lattice".to_string(),
                span: "order:test#tampered".to_string(),
                transformation: "generalize:order(members=2)".to_string(),
                falsifier: "a parent failure revises the higher form".to_string(),
                tier: "observed".to_string(),
            },
        )
        .unwrap();
        ledger::save(&dir, &tampered).unwrap();
        let promoted = load_snapshot(Some(&dir)).expect_err("tier promotion must refuse");
        assert!(promoted.contains("claims tier"), "{promoted}");
        let _ = fs::remove_dir_all(&dir);
    }
}
