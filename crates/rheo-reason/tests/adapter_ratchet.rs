//! The crate split's precondition, as a ratchet.
//!
//! `spec.rs` is the projector; the crate split needs it to name no adapter.
//! It names none in production code now — the emitter lives in `spec_rust`, and
//! the verbs that spell a body live there with it. The one remaining mention is
//! the test module's import: a test of the projector may compose through the
//! emitter, because the split is about the projection path, not about what a
//! test is allowed to ask.
//!
//! The bound stays as a guard: it may never rise.

#[test]
fn the_projector_never_names_an_adapter_in_production() {
    let spec = include_str!("../src/spec.rs");
    let production = spec.split("\nmod tests {").next().unwrap_or(spec);
    let count = production.matches("crate::spec_rust::").count()
        + production.matches("crate::code_ts::").count()
        + production.matches("crate::code_prose::").count()
        + production.matches("crate::code_py::").count();
    assert_eq!(
        count, 0,
        "spec.rs names {count} adapters in production code"
    );
}

/// The TypeScript adapter has one public door: `crates/rheo-ts`. Production
/// code in any other crate names `rheo_ts::…`, never `rheo_reason::code_ts::…`,
/// so the physical move of the module is a file move and not a change of every
/// call site. The module's own declaration and the door itself are the only
/// allowed mentions.
#[test]
fn the_typescript_adapter_has_one_door() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut offenders = Vec::new();
    for entry in walk(&root.join("crates")) {
        // Tests may ask any adapter anything; the door is about production.
        if entry.to_string_lossy().contains("/tests/") {
            continue;
        }
        let text = std::fs::read_to_string(&entry).unwrap_or_default();
        let production = text.split("\nmod tests {").next().unwrap_or(&text);
        if production.contains("rheo_reason::code_ts") {
            let allowed = entry.ends_with("rheo-ts/src/lib.rs")
                || entry.ends_with("rheo-reason/src/lib.rs");
            if !allowed {
                offenders.push(entry.display().to_string());
            }
        }
    }
    assert!(offenders.is_empty(), "the back door is open: {offenders:?}");
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    out
}
