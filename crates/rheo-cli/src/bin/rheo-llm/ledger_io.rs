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

pub(crate) fn read(path: &Path) -> Result<Ledger, String> {
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))?;
    from_json(&value)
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

fn from_json(value: &Value) -> Result<Ledger, String> {
    let semantics = string(value, "semantics")?;
    let claim = atom_from(value.get("claim").ok_or("missing claim")?)?;
    let root = value
        .get("root")
        .and_then(Value::as_u64)
        .ok_or("missing root")? as usize;
    let steps = value
        .get("steps")
        .and_then(Value::as_array)
        .ok_or("missing steps")?
        .iter()
        .map(step_from)
        .collect::<Result<Vec<_>, String>>()?;
    let observations = value
        .get("observations")
        .and_then(Value::as_array)
        .ok_or("missing observations")?
        .iter()
        .map(observation_from)
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Ledger {
        semantics,
        claim,
        root,
        steps,
        observations,
    })
}

fn step_from(value: &Value) -> Result<Step, String> {
    let rule = string(value, "rule")?;
    let premises = value
        .get("premises")
        .and_then(Value::as_array)
        .ok_or("missing premises")?
        .iter()
        .map(|item| {
            item.as_u64()
                .map(|item| item as usize)
                .ok_or_else(|| "bad premise".to_string())
        })
        .collect::<Result<Vec<_>, String>>()?;
    let conclusion = atom_from(value.get("conclusion").ok_or("missing conclusion")?)?;
    let observations = value
        .get("observations")
        .and_then(Value::as_array)
        .ok_or("missing observations")?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| "bad observation".to_string())
        })
        .collect::<Result<Vec<_>, String>>()?;
    let payload = value
        .get("payload")
        .and_then(Value::as_str)
        .map(str::to_string);
    let tier = tier_from(value.get("tier").and_then(Value::as_str).unwrap_or(""))?;
    Ok(Step {
        rule,
        premises,
        conclusion,
        observations,
        payload,
        tier,
    })
}

fn observation_from(value: &Value) -> Result<Observation, String> {
    let span = match value.get("span") {
        Some(Value::Object(span)) => Some(Span::at(
            span.get("source")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing span source".to_string())?,
            span.get("order").and_then(Value::as_u64).unwrap_or(0) as usize,
        )),
        Some(Value::Null) | None => None,
        _ => return Err("bad span".to_string()),
    };
    Ok(Observation {
        id: string(value, "id")?,
        scheme: string(value, "scheme")?,
        subject: string(value, "subject")?,
        span,
        digest: value
            .get("digest")
            .and_then(Value::as_str)
            .map(str::to_string),
        tier: tier_from(value.get("tier").and_then(Value::as_str).unwrap_or(""))?,
        payload: value
            .get("payload")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

fn atom_from(value: &Value) -> Result<GroundAtom, String> {
    Ok(GroundAtom {
        pred: string(value, "pred")?,
        args: value
            .get("args")
            .and_then(Value::as_array)
            .ok_or("missing args")?
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "bad arg".to_string())
            })
            .collect::<Result<Vec<_>, String>>()?,
        negated: value
            .get("negated")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

fn string(value: &Value, key: &str) -> Result<String, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("missing `{key}`"))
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

fn tier_from(value: &str) -> Result<Tier, String> {
    match value {
        "predicted" => Ok(Tier::Predicted),
        "inferred" => Ok(Tier::Inferred),
        "observed" => Ok(Tier::Observed),
        "hypothesized" => Ok(Tier::Hypothesized),
        "hypothetical" => Ok(Tier::Hypothetical),
        other => Err(format!("unknown tier `{other}`")),
    }
}
