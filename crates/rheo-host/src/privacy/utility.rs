//! Counterfactual form utility and bounded incremental promotion.

use super::episode::{learn_transitions, read_episodes};
use super::staging::promote_staging;
use crate::learn::canonical_json;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// Counterfactual ablation: does removing this form change the active set for
/// the demand? A form that is never active or whose removal changes nothing is
/// a no-effect miss; a form whose removal removes/reshapes activity is causal.
pub fn ablate_form_causality(
    catalog: &rheo_reason::form_spec::FormCatalog,
    demand: &rheo_reason::form_spec::FormDemand,
    form_id: &str,
) -> bool {
    let before = catalog.participation(demand).active;
    if !before.iter().any(|id| id == form_id) {
        return false;
    }
    let decayed = BTreeSet::from([form_id.to_string()]);
    let after = catalog.participation_with_decayed(demand, &decayed).active;
    before != after
}

/// Record one counterfactual form utility outcome in the shared ledger.
pub fn record_form_ablation(
    model_dir: &Path,
    catalog: &rheo_reason::form_spec::FormCatalog,
    demand: &rheo_reason::form_spec::FormDemand,
    form_id: &str,
    witness: &str,
) -> Result<Option<String>, String> {
    if form_id.trim().is_empty() {
        return Err("form utility: form_id is required".to_string());
    }
    let causal = ablate_form_causality(catalog, demand, form_id);
    let mut ledger = crate::ledger::load(model_dir)?.unwrap_or_default();
    let ablation = crate::explore::Ablation {
        kind: "form_utility".to_string(),
        target: form_id.to_string(),
        metric: "causal_ablation".to_string(),
        on: u32::from(causal),
        off: 0,
        delta: if causal { 1 } else { -1 },
        held_out_checked: 0,
        held_out_matched: 0,
        verdict: if causal { "keep" } else { "decay" }.to_string(),
        witness: if witness.trim().is_empty() {
            format!("ablation:{form_id}")
        } else {
            witness.trim().to_string()
        },
    };
    let (event_id, added) = ledger.append_once(crate::ledger::LearningEvent::Ablation { ablation });
    if added {
        crate::ledger::save(model_dir, &ledger)?;
    }
    Ok(Some(event_id))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PromotionReport {
    pub processed_episodes: usize,
    pub transitions: usize,
    pub promoted_shapes: Vec<String>,
    pub elapsed_ms: u128,
    pub rollback_digest: String,
    pub skipped_budget: bool,
}

/// Bounded, idempotent promotion from the blinded episode stream into staging
/// and then the shared model. The hot path never calls this; write a receipt
/// with a rollback digest for every pass.
pub fn promote_bounded(model_dir: &Path, budget_ms: u64) -> Result<PromotionReport, String> {
    let started = std::time::Instant::now();
    let episodes = read_episodes(model_dir)?;
    let processed = episodes.len();
    let mut transitions = 0usize;
    let mut promoted_shapes = Vec::new();
    if started.elapsed().as_millis() <= u128::from(budget_ms) {
        let learned = learn_transitions(model_dir)?;
        transitions = learned.len();
    }
    if started.elapsed().as_millis() <= u128::from(budget_ms) {
        promoted_shapes.extend(promote_staging(model_dir)?);
    }
    let elapsed_ms = started.elapsed().as_millis();
    let skipped_budget = elapsed_ms > u128::from(budget_ms);
    let rollback_digest = crate::learn::short_digest(&canonical_json(&serde_json::json!({
        "processed": processed,
        "transitions": transitions,
        "promoted": promoted_shapes,
    })));
    let report = PromotionReport {
        processed_episodes: processed,
        transitions,
        promoted_shapes,
        elapsed_ms,
        rollback_digest,
        skipped_budget,
    };
    fs::create_dir_all(model_dir).map_err(|error| format!("{}: {error}", model_dir.display()))?;
    let receipt = model_dir.join("promotion-receipt.json");
    let body = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    fs::write(&receipt, format!("{body}\n"))
        .map_err(|error| format!("{}: {error}", receipt.display()))?;
    Ok(report)
}
