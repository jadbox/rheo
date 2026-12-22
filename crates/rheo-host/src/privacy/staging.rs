//! Blinded staging pool and `k >= 2` LGG promotion into the shared shape model.

use super::crypto::blind_party;
use super::episode::{BlindedCandidate, depth};
use super::scope::Scope;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_PROMOTION_PARTIES: usize = 16;
pub const MAX_PROMOTION_SLOTS: usize = 8;
pub const MAX_PROMOTION_DEPTH: usize = 6;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StagingRecord {
    pub candidate: BlindedCandidate,
    pub parties: BTreeSet<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct StagingPool {
    pub semantics: String,
    pub records: Vec<StagingRecord>,
}

impl StagingPool {
    pub fn empty() -> Self {
        Self {
            semantics: "rheo-staging/v1".to_string(),
            records: Vec::new(),
        }
    }
}

fn staging_path(dir: &Path) -> PathBuf {
    dir.join("shape-staging.rheom")
}

pub fn load_staging(dir: &Path) -> Result<StagingPool, String> {
    let path = staging_path(dir);
    if !path.exists() {
        return Ok(StagingPool::empty());
    }
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let pool: StagingPool = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if pool.semantics != "rheo-staging/v1" {
        return Err("staging: unsupported semantics".to_string());
    }
    Ok(pool)
}

pub fn save_staging(dir: &Path, pool: &StagingPool) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let body = serde_json::to_string_pretty(pool).map_err(|error| error.to_string())?;
    let path = staging_path(dir);
    let tmp = path.with_extension("rheom.tmp");
    fs::write(&tmp, format!("{body}\n")).map_err(|error| format!("{}: {error}", tmp.display()))?;
    fs::rename(&tmp, &path).map_err(|error| format!("{}: {error}", path.display()))
}

#[derive(Clone, Debug)]
pub enum StageOutcome {
    Staged,
    AlreadySeen,
    Promoted(BlindedCandidate),
}

fn lgg_json(left: &Value, right: &Value, slots: &mut usize) -> Option<Value> {
    if left == right {
        return Some(left.clone());
    }
    if *slots >= MAX_PROMOTION_SLOTS {
        return None;
    }
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => {
            let mut out = serde_json::Map::new();
            let mut shared = 0usize;
            for (key, left_value) in a {
                let Some(right_value) = b.get(key) else {
                    continue;
                };
                if let Some(value) = lgg_json(left_value, right_value, slots) {
                    out.insert(key.clone(), value);
                    shared += 1;
                }
            }
            if shared == 0 && !a.is_empty() && !b.is_empty() {
                return None;
            }
            Some(Value::Object(out))
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            let mut out = Vec::with_capacity(a.len());
            for (left_item, right_item) in a.iter().zip(b) {
                out.push(lgg_json(left_item, right_item, slots)?);
            }
            Some(Value::Array(out))
        }
        (Value::String(a), Value::String(b))
            if a.starts_with("?slot") || b.starts_with("?slot") =>
        {
            Some(Value::String(a.clone()))
        }
        _ => {
            let slot = *slots;
            *slots += 1;
            Some(Value::String(format!("?slot_{slot}")))
        }
    }
}

/// Stage a blinded candidate under the party's blinded id. Promotion requires
/// at least two independent parties; differing patterns are anti-unified
/// (LGG) under a bounded slot/depth cap.
pub fn stage_candidate(
    dir: &Path,
    party: &str,
    candidate: &BlindedCandidate,
) -> Result<StageOutcome, String> {
    if candidate.kind.trim().is_empty() {
        return Err("staging: candidate kind is required".to_string());
    }
    let party_ref = blind_party(party);
    let mut pool = load_staging(dir)?;
    if let Some(existing) = pool
        .records
        .iter_mut()
        .find(|record| record.candidate == *candidate)
    {
        if !existing.parties.insert(party_ref) {
            return Ok(StageOutcome::AlreadySeen);
        }
        if existing.parties.len() >= 2 {
            let promoted = existing.candidate.clone();
            save_staging(dir, &pool)?;
            return Ok(StageOutcome::Promoted(promoted));
        }
        save_staging(dir, &pool)?;
        return Ok(StageOutcome::Staged);
    }
    let mut matched = None;
    for (index, record) in pool.records.iter().enumerate() {
        if record.candidate.kind != candidate.kind
            || record.parties.contains(&party_ref)
            || record.parties.len() > MAX_PROMOTION_PARTIES
        {
            continue;
        }
        let mut slots = 0usize;
        let Some(pattern) = lgg_json(&record.candidate.pattern, &candidate.pattern, &mut slots)
        else {
            continue;
        };
        if slots > MAX_PROMOTION_SLOTS || depth(&pattern) > MAX_PROMOTION_DEPTH {
            continue;
        }
        let promoted = BlindedCandidate {
            kind: candidate.kind.clone(),
            pattern,
            tags: record
                .candidate
                .tags
                .intersection(&candidate.tags)
                .cloned()
                .collect(),
        };
        if promoted.slot_count() > MAX_PROMOTION_SLOTS
            || depth(&promoted.pattern) > MAX_PROMOTION_DEPTH
        {
            continue;
        }
        matched = Some((index, promoted));
        break;
    }
    if let Some((index, promoted)) = matched {
        let parties = {
            let record = &mut pool.records[index];
            record.parties.insert(party_ref);
            record.parties.clone()
        };
        if parties.len() >= 2 {
            pool.records.push(StagingRecord {
                candidate: promoted.clone(),
                parties,
            });
            save_staging(dir, &pool)?;
            return Ok(StageOutcome::Promoted(promoted));
        }
        save_staging(dir, &pool)?;
        return Ok(StageOutcome::Staged);
    }
    pool.records.push(StagingRecord {
        candidate: candidate.clone(),
        parties: BTreeSet::from([party_ref]),
    });
    save_staging(dir, &pool)?;
    Ok(StageOutcome::Staged)
}

/// Promote a corroborated candidate into the shared shape model as an
/// Inferred shared shape with a blind provenance witness.
pub fn promote_candidate_to_model(
    dir: &Path,
    candidate: &BlindedCandidate,
    party_refs: &[String],
) -> Result<String, String> {
    if candidate.kind.trim().is_empty() || party_refs.len() < 2 {
        return Err("staging: promotion requires kind and k >= 2 parties".to_string());
    }
    let mut model = crate::model::load(dir)?.unwrap_or_else(crate::model::ShapeModel::empty);
    let mut manifest =
        crate::model::load_manifest(dir)?.unwrap_or_else(|| crate::model::ShapeManifest {
            model_id: model.model_id.clone(),
            ..Default::default()
        });
    let mut ledger = crate::ledger::load(dir)?.unwrap_or_default();
    let provenance: Vec<crate::model::ShapeProvenance> = party_refs
        .iter()
        .map(|party| crate::model::ShapeProvenance {
            source: format!("blind:{party}"),
            source_hash: crate::learn::short_digest(party),
            kind: "shared".to_string(),
            locator: "staged".to_string(),
        })
        .collect();
    let mut slots = std::collections::BTreeMap::new();
    if let Value::Object(map) = &candidate.pattern {
        for key in map.keys() {
            slots.insert(key.clone(), "term".to_string());
        }
    }
    let mut shape = crate::model::ShapeRecord::new(
        candidate.kind.clone(),
        slots,
        candidate.pattern.clone(),
        provenance,
    );
    shape.scope = Scope::Shared;
    shape.id = shape.compute_id();
    let (added, _) = model.upsert(shape);
    if !added {
        return Ok("existing".to_string());
    }
    model.normalize();
    let new_id = model.compute_id();
    if model.model_id != new_id {
        model.parent_id = Some(model.model_id.clone());
        model.model_id = new_id.clone();
    }
    manifest.model_id = model.model_id.clone();
    crate::ledger::append_shape_projection(&mut ledger, &model)?;
    crate::ledger::save(dir, &ledger)?;
    crate::model::save(dir, &model, &manifest)?;
    Ok(new_id)
}

/// Promote every staging bucket that has reached k >= 2 independent parties.
pub fn promote_staging(dir: &Path) -> Result<Vec<String>, String> {
    let pool = load_staging(dir)?;
    let mut promoted = Vec::new();
    for record in pool
        .records
        .iter()
        .filter(|record| record.parties.len() >= 2)
    {
        let party_refs: Vec<String> = record.parties.iter().cloned().collect();
        let id = promote_candidate_to_model(dir, &record.candidate, &party_refs)?;
        if id != "existing" {
            promoted.push(id);
        }
    }
    Ok(promoted)
}
