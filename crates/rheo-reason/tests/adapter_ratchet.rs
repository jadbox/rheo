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

/// An adapter may touch the engine only through `rheo_reason::adapter`.
///
/// The API module exists so a second and third adapter cost the same as the
/// first: one declared vocabulary, one compiler-checked boundary. The ratchet
/// fails if any adapter source reaches past it — a direct `rheo_reason::prose::`
/// or `rheo_reason::spec::` is the back door this test closes.
#[test]
fn adapters_touch_only_the_adapter_api() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut offenders = Vec::new();
    for adapter in ["rheo-ts", "rheo-rust", "rheo-py"] {
        let dir = root.join("crates").join(adapter).join("src");
        if !dir.exists() {
            continue;
        }
        for file in walk(&dir) {
            let text = std::fs::read_to_string(&file).unwrap_or_default();
            let production = text.split("\nmod tests {").next().unwrap_or(&text);
            for (at, _) in production.match_indices("rheo_reason::") {
                let rest = &production[at + "rheo_reason::".len()..];
                let module: String = rest
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                    .collect();
                // The crate's own door may name its own module.
                if module == "adapter" || (adapter == "rheo-ts" && module == "code_ts") {
                    continue;
                }
                offenders.push(format!("{}: rheo_reason::{module}", file.display()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "an adapter reached past the API: {offenders:?}"
    );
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
