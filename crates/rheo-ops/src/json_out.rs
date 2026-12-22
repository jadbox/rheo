//! One exit for machine-readable answers: every JSON object carries the
//! project snapshot, policy digest, and verified model snapshot it was derived
//! from.

use serde_json::Value;
use std::cell::Cell;
use std::path::Path;

thread_local! {
    static SKIP_PIN: Cell<bool> = const { Cell::new(false) };
}

/// Run a JSON-emitting in-process operation without re-hashing the workspace
/// and verifying the model snapshot. The MCP layer attaches its own session
/// metadata; the CLI path keeps the pinned contract.
pub(crate) fn without_pin<T>(action: impl FnOnce() -> T) -> T {
    SKIP_PIN.with(|skip| skip.set(true));
    let result = action();
    SKIP_PIN.with(|skip| skip.set(false));
    result
}

/// Pin `snapshot`, `policy_digest`, and `model_snapshot` on a JSON value for
/// `target`.
pub(crate) fn pin(value: &mut Value, target: &Path) {
    if SKIP_PIN.with(Cell::get) {
        return;
    }
    let resolved = crate::content_gate::resolve_source_path(&target.to_string_lossy());
    rheo_host::session::pin_snapshot(value, &resolved);
}

fn attach_write_report(value: &mut Value) {
    let (receipt_path, looks_gate) = match value.as_object() {
        Some(object) => (
            object
                .get("receipt")
                .and_then(Value::as_str)
                .map(str::to_string),
            object.contains_key("report")
                || object.contains_key("changed_units")
                || object.contains_key("checks")
                || object.contains_key("shape")
                || object.contains_key("diff"),
        ),
        None => return,
    };
    if value
        .as_object()
        .is_some_and(|object| object.contains_key("report"))
    {
        return;
    }
    let report = if let Some(receipt_path) = receipt_path {
        std::fs::read_to_string(receipt_path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .map(|receipt| rheo_host::write_report::from_receipt(&receipt))
    } else if looks_gate {
        Some(rheo_host::write_report::from_preview(value))
    } else {
        None
    };
    let Some(report) = report else {
        return;
    };
    let Some(object) = value.as_object_mut() else {
        return;
    };
    for key in [
        "receipt_summary",
        "oracle",
        "diff_summary",
        "accepted",
        "impact",
        "change_impact",
        "warnings",
        "tips",
        "next",
    ] {
        if key == "receipt_summary" {
            if let Some(summary) = report.get("receipt") {
                object
                    .entry("receipt_summary".to_string())
                    .or_insert_with(|| summary.clone());
            }
        } else if let Some(item) = report.get(key) {
            object
                .entry(key.to_string())
                .or_insert_with(|| item.clone());
        }
    }
    object.insert("report".to_string(), report);
}

/// Render a JSON value pinned to `target`.
pub(crate) fn render(mut value: Value, target: &Path, compact: bool) -> Result<String, String> {
    pin(&mut value, target);
    attach_write_report(&mut value);
    rheo_host::guidance::attach(&mut value, None);
    if compact {
        serde_json::to_string(&value).map_err(|error| error.to_string())
    } else {
        serde_json::to_string_pretty(&value).map_err(|error| error.to_string())
    }
}

/// Print a JSON value pinned to `target`.
pub(crate) fn print(value: Value, target: &Path) -> Result<(), String> {
    println!("{}", render(value, target, false)?);
    Ok(())
}

/// Print a compact JSON value pinned to `target` (for answers that keep the
/// one-line `Json::render` / `Value::to_string` shape).
pub(crate) fn print_compact(value: Value, target: &Path) -> Result<(), String> {
    println!("{}", render(value, target, true)?);
    Ok(())
}

/// Print one `rheo-effect` envelope with the same snapshot pin, keeping the
/// envelope's compact shape when it is already the right one.
pub(crate) fn print_envelope(envelope: &rheo_effect::Envelope, target: &Path) {
    print_envelope_with_model(envelope, target, None);
}

/// Print one envelope, pinning the session snapshot and the shape model that
/// contributed a proposal (when any).
pub(crate) fn print_envelope_with_model(
    envelope: &rheo_effect::Envelope,
    target: &Path,
    model_id: Option<&str>,
) {
    print_envelope_with_participation(envelope, target, model_id, None);
}

/// Print one envelope with an optional participation object carrying the full
/// active/latent form evidence outside the concise `next` steps.
pub(crate) fn print_envelope_with_participation(
    envelope: &rheo_effect::Envelope,
    target: &Path,
    model_id: Option<&str>,
    participation: Option<Value>,
) {
    let rendered = envelope.render();
    let Ok(mut value) = serde_json::from_str::<Value>(&rendered) else {
        println!("{rendered}");
        return;
    };
    pin(&mut value, target);
    if let Some(object) = value.as_object_mut() {
        if let Some(model_id) = model_id {
            object.insert("model_id".to_string(), serde_json::json!(model_id));
        }
        if let Some(participation) = participation {
            object.insert("participation".to_string(), participation);
        }
    }
    rheo_host::guidance::attach(&mut value, None);
    match serde_json::to_string(&value) {
        Ok(text) => println!("{text}"),
        Err(_) => println!("{rendered}"),
    }
}

/// Print a JSON string emitted by another type (a transform certificate)
/// pinned to `target`; a non-JSON string is printed unchanged.
pub(crate) fn print_json_text(text: &str, target: &Path) {
    match serde_json::from_str::<Value>(text) {
        Ok(mut value) => {
            pin(&mut value, target);
            rheo_host::guidance::attach(&mut value, None);
            match serde_json::to_string(&value) {
                Ok(text) => println!("{text}"),
                Err(_) => println!("{text}"),
            }
        }
        Err(_) => println!("{text}"),
    }
}
