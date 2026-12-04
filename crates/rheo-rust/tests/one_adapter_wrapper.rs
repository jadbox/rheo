//! Thin adapters import the engine's wrappers; they do not re-wrap them.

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
    assert!(
        reader.contains("flatten as flat"),
        "reader_seq imports flatten"
    );
    assert!(
        prose.contains("flatten as flat"),
        "code_prose imports flatten"
    );
    assert!(ts.contains("adapter::{fence"), "code_ts imports fence");
}
