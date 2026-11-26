//! Persist and reload the shared evidence ledger.

use rheo_reason::canonical::GroundAtom;
use rheo_reason::complex::Tier;
use rheo_reason::evidence::{Ledger, Observation, Step};
use rheo_reason::syntax::Span;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) fn write(root: &Path, plan_id: &str, ledger: &Ledger) -> Result<PathBuf, String> {
    let dir = root.join(".rheo/ledger");
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let path = dir.join(format!("{plan_id}.json"));
    let text = serde_json::to_string_pretty(&to_json(ledger))
        .map_err(|error| format!("ledger: {error}"))?;
    fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path)
}

fn to_json(ledger: &Ledger) -> Value {
    json!({
        "semantics": ledger.semantics,
        "claim": atom_json(&ledger.claim),
        "root": ledger.root,
        "steps": ledger.steps.iter().map(step_json).collect::<Vec<_>>(),
        "observations": ledger.observations.iter().map(observation_json).collect::<Vec<_>>(),
    })
}

fn step_json(step: &Step) -> Value {
    json!({
        "rule": step.rule,
        "premises": step.premises,
        "conclusion": atom_json(&step.conclusion),
        "observations": step.observations,
        "payload": step.payload,
        "tier": tier_name(step.tier),
    })
}

fn observation_json(observation: &Observation) -> Value {
    json!({
        "id": observation.id,
        "scheme": observation.scheme,
        "subject": observation.subject,
        "span": observation.span.as_ref().map(span_json),
        "digest": observation.digest,
        "tier": tier_name(observation.tier),
        "payload": observation.payload,
    })
}

fn atom_json(atom: &GroundAtom) -> Value {
    json!({"pred": atom.pred, "args": atom.args, "negated": atom.negated})
}

fn span_json(span: &Span) -> Value {
    json!({"source": span.source.as_ref(), "order": span.order})
}

fn tier_name(tier: Tier) -> &'static str {
    match tier {
        Tier::Predicted => "predicted",
        Tier::Inferred => "inferred",
        Tier::Observed => "observed",
        Tier::Hypothesized => "hypothesized",
        Tier::Hypothetical => "hypothetical",
    }
}
