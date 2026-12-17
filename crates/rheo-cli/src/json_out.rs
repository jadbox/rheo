//! One exit for machine-readable answers: every JSON object carries the
//! project snapshot, policy digest, and verified model snapshot it was derived
//! from.

use serde_json::Value;
use std::path::Path;

/// Pin `snapshot`, `policy_digest`, and `model_snapshot` on a JSON value for
/// `target`.
pub(crate) fn pin(value: &mut Value, target: &Path) {
    rheo_host::session::pin_snapshot(value, target);
}

/// Print a JSON value pinned to `target`.
pub(crate) fn print(mut value: Value, target: &Path) -> Result<(), String> {
    pin(&mut value, target);
    println!(
        "{}",
        serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
    );
    Ok(())
}

/// Print a compact JSON value pinned to `target` (for answers that keep the
/// one-line `Json::render` / `Value::to_string` shape).
pub(crate) fn print_compact(mut value: Value, target: &Path) -> Result<(), String> {
    pin(&mut value, target);
    println!(
        "{}",
        serde_json::to_string(&value).map_err(|error| error.to_string())?
    );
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
            match serde_json::to_string(&value) {
                Ok(text) => println!("{text}"),
                Err(_) => println!("{text}"),
            }
        }
        Err(_) => println!("{text}"),
    }
}
