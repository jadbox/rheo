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

/// Read a persisted ledger back. The receipt verifies it with the pack; this
/// function only parses, so a malformed or unknown field refuses by name.
pub(crate) fn read(path: &Path) -> Result<Ledger, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    let semantics = value
        .get("semantics")
        .and_then(Value::as_str)
        .ok_or("ledger: missing semantics")?
        .to_string();
    let claim = atom_from_json(value.get("claim").ok_or("ledger: missing claim")?)?;
    let root = value
        .get("root")
        .and_then(Value::as_u64)
        .ok_or("ledger: missing root")? as usize;
    let steps = value
        .get("steps")
        .and_then(Value::as_array)
        .ok_or("ledger: missing steps")?
        .iter()
        .map(step_from_json)
        .collect::<Result<Vec<_>, _>>()?;
    let observations = value
        .get("observations")
        .and_then(Value::as_array)
        .ok_or("ledger: missing observations")?
        .iter()
        .map(observation_from_json)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Ledger {
        semantics,
        claim,
        root,
        steps,
        observations,
    })
}

fn atom_from_json(value: &Value) -> Result<GroundAtom, String> {
    let pred = value
        .get("pred")
        .and_then(Value::as_str)
        .ok_or("ledger: atom has no pred")?
        .to_string();
    let args = value
        .get("args")
        .and_then(Value::as_array)
        .ok_or("ledger: atom has no args")?
        .iter()
        .map(|arg| arg.as_str().map(str::to_string).ok_or("ledger: atom arg"))
        .collect::<Result<Vec<_>, _>>()?;
    let negated = value
        .get("negated")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Ok(GroundAtom {
        pred,
        args,
        negated,
    })
}

fn observation_from_json(value: &Value) -> Result<Observation, String> {
    let id = value
        .get("id")
        .and_then(Value::as_str)
        .ok_or("ledger: observation has no id")?
        .to_string();
    let scheme = value
        .get("scheme")
        .and_then(Value::as_str)
        .ok_or("ledger: observation has no scheme")?
        .to_string();
    let subject = value
        .get("subject")
        .and_then(Value::as_str)
        .ok_or("ledger: observation has no subject")?
        .to_string();
    let span = value.get("span").and_then(span_from_json);
    let digest = value
        .get("digest")
        .and_then(Value::as_str)
        .map(str::to_string);
    let tier = tier_from_name(
        value
            .get("tier")
            .and_then(Value::as_str)
            .ok_or("ledger: observation has no tier")?,
    )?;
    let payload = value
        .get("payload")
        .and_then(Value::as_str)
        .map(str::to_string);
    Ok(Observation {
        id,
        scheme,
        subject,
        span,
        digest,
        tier,
        payload,
    })
}

fn step_from_json(value: &Value) -> Result<Step, String> {
    let rule = value
        .get("rule")
        .and_then(Value::as_str)
        .ok_or("ledger: step has no rule")?
        .to_string();
    let premises = value
        .get("premises")
        .and_then(Value::as_array)
        .ok_or("ledger: step has no premises")?
        .iter()
        .map(|p| p.as_u64().map(|n| n as usize).ok_or("ledger: premise"))
        .collect::<Result<Vec<_>, _>>()?;
    let conclusion = atom_from_json(
        value
            .get("conclusion")
            .ok_or("ledger: step has no conclusion")?,
    )?;
    let observations = value
        .get("observations")
        .and_then(Value::as_array)
        .ok_or("ledger: step has no observations")?
        .iter()
        .map(|o| {
            o.as_str()
                .map(str::to_string)
                .ok_or("ledger: step observation")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let payload = value
        .get("payload")
        .and_then(Value::as_str)
        .map(str::to_string);
    let tier = tier_from_name(
        value
            .get("tier")
            .and_then(Value::as_str)
            .ok_or("ledger: step has no tier")?,
    )?;
    Ok(Step {
        rule,
        premises,
        conclusion,
        observations,
        payload,
        tier,
    })
}

fn span_from_json(value: &Value) -> Option<Span> {
    let source = value.get("source").and_then(Value::as_str)?;
    let order = value.get("order").and_then(Value::as_u64).unwrap_or(0) as usize;
    Some(Span::at(source, order))
}

fn tier_from_name(name: &str) -> Result<Tier, String> {
    Ok(match name {
        "predicted" => Tier::Predicted,
        "inferred" => Tier::Inferred,
        "observed" => Tier::Observed,
        "hypothesized" => Tier::Hypothesized,
        "hypothetical" => Tier::Hypothetical,
        other => return Err(format!("ledger: unknown tier `{other}`")),
    })
}
