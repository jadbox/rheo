//! Shared-store migration: scrub legacy privacy leaks and re-chain ledgers.

use super::scope::{
    abstract_gap_signature, hash_existing_query_key, is_public_surface, source_ref,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScrubReport {
    pub surfaces_dropped: usize,
    pub sources_blinded: usize,
    pub queries_hashed: usize,
    pub unresolved_scrubbed: usize,
    pub projections_updated: usize,
    pub events_rebuilt: usize,
    pub manifest_remapped: usize,
    pub model_id: Option<String>,
}

fn scrub_shape_value(value: &mut Value, report: &mut ScrubReport) -> Result<(), String> {
    let mut model: crate::model::ShapeModel =
        serde_json::from_value(value.clone()).map_err(|error| format!("shape scrub: {error}"))?;
    for shape in &mut model.shapes {
        for prov in &mut shape.provenance {
            let sanitized = source_ref(&prov.kind, &prov.source);
            if sanitized != prov.source {
                prov.source = sanitized;
                report.sources_blinded += 1;
            }
        }
    }
    let before = model.surface_bindings.len();
    model.surface_bindings.retain(|binding| {
        binding
            .get("surface")
            .and_then(Value::as_str)
            .is_some_and(is_public_surface)
    });
    report.surfaces_dropped += before.saturating_sub(model.surface_bindings.len());
    for section in &mut model.sections {
        let sanitized = source_ref(&section.kind, &section.source);
        if sanitized != section.source {
            section.source = sanitized;
            report.sources_blinded += 1;
        }
    }
    model.model_id = model.compute_id();
    report.model_id = Some(model.model_id.clone());
    model.verify()?;
    *value = serde_json::to_value(&model).map_err(|error| error.to_string())?;
    Ok(())
}

fn scrub_event(
    event: &mut crate::ledger::LearningEvent,
    report: &mut ScrubReport,
) -> Result<(), String> {
    use crate::ledger::LearningEvent;
    match event {
        LearningEvent::Query { participation } => {
            let key = hash_existing_query_key(&participation.query_key);
            if key != participation.query_key {
                participation.query_key = key;
                report.queries_hashed += 1;
            }
        }
        LearningEvent::Unresolved {
            query_key,
            tokens,
            reason,
            ..
        } => {
            let key = hash_existing_query_key(query_key);
            if key != *query_key {
                *query_key = key;
                report.unresolved_scrubbed += 1;
            }
            let gap = format!("gap:{}", abstract_gap_signature(reason));
            if *tokens != vec![gap.clone()] {
                *tokens = vec![gap];
                report.unresolved_scrubbed += 1;
            }
        }
        LearningEvent::Observe { observe } => {
            let source = source_ref("observe", &observe.source);
            if source != observe.source {
                observe.source = source;
                report.sources_blinded += 1;
            }
        }
        LearningEvent::Distinction { distinction } => {
            let source = source_ref("observe", &distinction.source);
            if source != distinction.source {
                distinction.source = source;
                report.sources_blinded += 1;
            }
        }
        LearningEvent::Projection {
            model,
            model_id,
            projection,
        } if model == "shape-model" => {
            scrub_shape_value(projection, report)?;
            if let Some(new_id) = projection.get("model_id").and_then(Value::as_str)
                && new_id != model_id
            {
                *model_id = new_id.to_string();
                report.projections_updated += 1;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Scrub an existing local model directory in place: hash raw query keys,
/// replace unresolved tokens with abstract gap signatures, blind private
/// provenance paths, drop non-allowlisted surface bindings, and re-chain the
/// learning ledger so every projection matches the sanitized model.
pub fn scrub_model_dir(dir: &Path) -> Result<ScrubReport, String> {
    let mut report = ScrubReport::default();
    let shape_path = dir.join(crate::model::MODEL_FILE);
    let mut model_id: Option<String> = None;
    if shape_path.exists() {
        let text = fs::read_to_string(&shape_path)
            .map_err(|error| format!("{}: {error}", shape_path.display()))?;
        let mut value: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        scrub_shape_value(&mut value, &mut report)?;
        let model: crate::model::ShapeModel =
            serde_json::from_value(value).map_err(|error| error.to_string())?;
        model_id = Some(model.model_id.clone());
        let body = crate::learn::json_body(&model)?;
        crate::learn::atomic_save(dir, crate::model::MODEL_FILE, &body)?;
    }
    let ledger_file = crate::ledger::ledger_path(dir);
    let rebuilt = if ledger_file.exists() {
        let text = fs::read_to_string(&ledger_file)
            .map_err(|error| format!("{}: {error}", ledger_file.display()))?;
        let old: crate::ledger::LearningLedger =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let mut events = Vec::with_capacity(old.events.len());
        for record in &old.events {
            let mut event = record.event.clone();
            scrub_event(&mut event, &mut report)?;
            events.push(event);
            report.events_rebuilt += 1;
        }
        let mut rebuilt = crate::ledger::LearningLedger::default();
        rebuilt.append_many(events)?;
        rebuilt.verify()?;
        let body = crate::learn::json_body(&rebuilt)?;
        crate::learn::atomic_save(dir, crate::ledger::LEDGER_FILE, &body)?;
        Some(rebuilt)
    } else {
        None
    };
    let observation_for = |model: &str, source: &str, hash: &str| -> Option<String> {
        rebuilt.as_ref().and_then(|ledger| {
            ledger.events.iter().find_map(|record| match &record.event {
                crate::ledger::LearningEvent::Observe { observe }
                    if observe.model == model
                        && observe.source == source
                        && observe.source_hash == hash =>
                {
                    Some(record.id.clone())
                }
                _ => None,
            })
        })
    };
    let manifest_path = dir.join(crate::model::MANIFEST_FILE);
    if manifest_path.exists() {
        let text = fs::read_to_string(&manifest_path)
            .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
        let mut manifest: crate::model::ShapeManifest =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let old_sources = std::mem::take(&mut manifest.sources);
        for (key, mut row) in old_sources {
            let blind_key = source_ref("observe", &key);
            if blind_key != key {
                report.manifest_remapped += 1;
            }
            if row.path.contains('/') || row.path.contains('\\') {
                row.path = blind_key.clone();
                report.sources_blinded += 1;
            }
            row.ledger_event = observation_for("shape-model", &blind_key, &row.hash);
            manifest.sources.insert(blind_key, row);
        }
        if let Some(id) = &model_id {
            manifest.model_id = id.clone();
        }
        manifest.verify()?;
        let body = crate::learn::json_body(&manifest)?;
        crate::learn::atomic_save(dir, crate::model::MANIFEST_FILE, &body)?;
    }
    let domain_manifest_path = dir.join(crate::domain::DOMAIN_MANIFEST_FILE);
    if domain_manifest_path.exists() {
        let text = fs::read_to_string(&domain_manifest_path)
            .map_err(|error| format!("{}: {error}", domain_manifest_path.display()))?;
        let mut manifest: crate::domain::DomainManifest =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;
        for (key, row) in &mut manifest.sources {
            let source = source_ref("observe", key);
            row.ledger_event = observation_for("domain-model", &source, &row.hash);
        }
        manifest.verify()?;
        let body = crate::learn::json_body(&manifest)?;
        crate::learn::atomic_save(dir, crate::domain::DOMAIN_MANIFEST_FILE, &body)?;
    }
    if rebuilt.is_some() {
        crate::form_model::refresh_holon_projections(Some(dir))?;
    }
    Ok(report)
}
