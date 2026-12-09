//! Thin adapters import the engine's wrappers; they do not re-wrap them.
//!
//! The gate reads the `rheo_reason::adapter::{…}` import list, not one
//! spelling of it: rustfmt may put the names on the brace line or below it,
//! and a grouped import is still the same law.

/// The names imported from `rheo_reason::adapter::{…}`, whitespace-insensitive.
fn adapter_imports(text: &str) -> Vec<String> {
    let marker = "rheo_reason::adapter::{";
    let Some(start) = text.find(marker) else {
        return Vec::new();
    };
    let after = start + marker.len();
    let Some(len) = text[after..].find('}') else {
        return Vec::new();
    };
    text[after..after + len]
        .split(',')
        .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|name| !name.is_empty())
        .collect()
}

/// A name is imported, possibly aliased (`flatten as flat`).
fn imports(names: &[String], wanted: &str) -> bool {
    names.iter().any(|name| {
        name == wanted
            || name
                .strip_prefix(wanted)
                .is_some_and(|rest| rest.starts_with(" as "))
    })
}

#[test]
fn adapters_import_the_engine_wrappers() {
    let reader = include_str!("../src/reader_seq.rs");
    let prose = include_str!("../src/code_prose.rs");
    let ts = include_str!("../../rheo-ts/src/code_ts.rs");
    assert!(
        !reader.contains("fn closes_char("),
        "reader_seq wraps closes_char"
    );
    assert!(!reader.contains("fn flat("), "reader_seq wraps flat");
    assert!(!reader.contains("fn fence("), "reader_seq wraps fence");
    assert!(!prose.contains("fn flat("), "code_prose wraps flat");
    assert!(!ts.contains("fn fence("), "code_ts wraps fence");
    let reader_imports = adapter_imports(reader);
    assert!(
        imports(&reader_imports, "flatten"),
        "reader_seq imports flatten: {reader_imports:?}"
    );
    let prose_imports = adapter_imports(prose);
    assert!(
        imports(&prose_imports, "flatten"),
        "code_prose imports flatten: {prose_imports:?}"
    );
    let ts_imports = adapter_imports(ts);
    assert!(
        imports(&ts_imports, "fence"),
        "code_ts imports fence: {ts_imports:?}"
    );
}
