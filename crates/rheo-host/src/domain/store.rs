//! Domain model/manifest storage, paths, reports, and the shared cache trait.

use super::{
    DOMAIN_EXTRACTOR, DOMAIN_FILE, DOMAIN_MANIFEST_FILE, DOMAIN_MANIFEST_VERSION, DomainModel,
};
use crate::learn::{self};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) fn domain_dir() -> Result<PathBuf, String> {
    learn::resolve_model_dir(None)
}

pub fn domain_paths(dir: &Path) -> (PathBuf, PathBuf) {
    (dir.join(DOMAIN_FILE), dir.join(DOMAIN_MANIFEST_FILE))
}

pub fn load_domain_model(dir: &Path) -> Result<Option<DomainModel>, String> {
    let (path, _) = domain_paths(dir);
    let Some(model) = learn::load_json::<DomainModel>(&path)? else {
        return Ok(None);
    };
    model.verify()?;
    Ok(Some(model))
}

pub fn load_domain_manifest(dir: &Path) -> Result<Option<DomainManifest>, String> {
    let (_, path) = domain_paths(dir);
    let Some(manifest) = learn::load_json::<DomainManifest>(&path)? else {
        return Ok(None);
    };
    manifest.verify()?;
    Ok(Some(manifest))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainTrainedSource {
    pub path: String,
    pub hash: String,
    pub kind: String,
    pub extractor: String,
    pub candidates: usize,
    pub promoted: usize,
    pub quarantined: usize,
    #[serde(default)]
    pub refused: usize,
    #[serde(default)]
    pub refused_causes: BTreeMap<String, usize>,
    #[serde(default)]
    pub auto_admitted: usize,
    #[serde(default)]
    pub auto_quarantined: usize,
    #[serde(default)]
    pub auto_retracted: usize,
    #[serde(default)]
    pub covered_by: usize,
    #[serde(default)]
    pub quarantine_causes: BTreeMap<String, usize>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub held_out_checked: usize,
    #[serde(default)]
    pub held_out_matched: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ledger_event: Option<String>,
}

impl learn::CachedSource for DomainTrainedSource {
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DomainReceipt {
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub model_id: String,
    #[serde(default)]
    pub promoted: Vec<String>,
    #[serde(default)]
    pub quarantined: Vec<String>,
    #[serde(default)]
    pub refused_causes: BTreeMap<String, usize>,
    #[serde(default)]
    pub witness_digests: Vec<String>,
    #[serde(default)]
    pub plans: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainManifest {
    pub version: u32,
    pub extractor: String,
    pub model_id: String,
    #[serde(default)]
    pub sources: BTreeMap<String, DomainTrainedSource>,
    #[serde(default)]
    pub last_receipt: Option<DomainReceipt>,
    #[serde(default)]
    pub exchanges: Vec<crate::explore::ExchangeRecord>,
}

impl Default for DomainManifest {
    fn default() -> Self {
        Self {
            version: DOMAIN_MANIFEST_VERSION,
            extractor: DOMAIN_EXTRACTOR.to_string(),
            model_id: String::new(),
            sources: BTreeMap::new(),
            last_receipt: None,
            exchanges: Vec::new(),
        }
    }
}

impl DomainManifest {
    pub fn verify(&self) -> Result<(), String> {
        if self.version != DOMAIN_MANIFEST_VERSION {
            return Err(format!(
                "domain manifest: unsupported version {} (expected {DOMAIN_MANIFEST_VERSION})",
                self.version
            ));
        }
        for exchange in &self.exchanges {
            exchange.verify()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
pub struct DomainTrainReport {
    pub model_id: String,
    pub parent_id: Option<String>,
    pub analyzed: usize,
    pub skipped: usize,
    pub refused: usize,
    pub promoted: usize,
    pub quarantined: usize,
    pub expectations_added: usize,
    pub guided_sources: usize,
    pub guided_sections: usize,
    pub core_expectations: usize,
    pub blessed_packs: usize,
    pub auto_candidates: usize,
    pub auto_admitted: usize,
    pub auto_quarantined: usize,
    pub auto_retracted: usize,
    pub held_out_checked: usize,
    pub held_out_matched: usize,
    pub contributions_added: usize,
    pub covered_by_added: usize,
    pub domains_total: usize,
    pub refused_causes: BTreeMap<String, usize>,
    pub quarantined_causes: BTreeMap<String, usize>,
    pub promoted_ids: Vec<String>,
    pub quarantined_ids: Vec<String>,
    pub ledger: crate::domain::LedgerStats,
    pub exploration: crate::explore::ExplorationReport,
    pub model_path: PathBuf,
    pub manifest_path: PathBuf,
}

impl DomainTrainReport {
    pub fn to_json(&self, target: &str) -> Value {
        json!({
            "status": "ok",
            "target": target,
            "model_id": self.model_id,
            "parent_id": self.parent_id,
            "analyzed": self.analyzed,
            "skipped": self.skipped,
            "refused": self.refused,
            "promoted": self.promoted,
            "quarantined": self.quarantined,
            "expectations_added": self.expectations_added,
            "guided_sources": self.guided_sources,
            "guided_sections": self.guided_sections,
            "core_expectations": self.core_expectations,
            "blessed_packs": self.blessed_packs,
            "auto_candidates": self.auto_candidates,
            "auto_admitted": self.auto_admitted,
            "auto_quarantined": self.auto_quarantined,
            "auto_retracted": self.auto_retracted,
            "held_out_checked": self.held_out_checked,
            "held_out_matched": self.held_out_matched,
            "contributions_added": self.contributions_added,
            "covered_by_added": self.covered_by_added,
            "quarantined_causes": self.quarantined_causes,
            "domains_total": self.domains_total,
            "promoted_ids": self.promoted_ids,
            "quarantined_ids": self.quarantined_ids,
            "refused_causes": self.refused_causes,
            "ledger": self.ledger,
            "exploration": self.exploration,
            "model": self.model_path.display().to_string(),
            "manifest": self.manifest_path.display().to_string(),
        })
    }
}

pub fn save_domain_model(
    dir: &Path,
    model: &DomainModel,
    manifest: &DomainManifest,
) -> Result<(), String> {
    model.verify()?;
    manifest.verify()?;
    let model_body = learn::json_body(model)?;
    let manifest_body = learn::json_body(manifest)?;
    learn::atomic_save_pair(
        dir,
        DOMAIN_FILE,
        &model_body,
        DOMAIN_MANIFEST_FILE,
        &manifest_body,
    )
}

