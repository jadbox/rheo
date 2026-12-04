//! One identifier predicate: the Rust emitter imports the engine's block
//! utility rather than carrying a byte-identical copy.

#[test]
fn one_identifier_predicate() {
    let reason = include_str!("../../rheo-reason/src/block.rs");
    let adapter = include_str!("../../rheo-reason/src/adapter.rs");
    let rust = include_str!("../src/spec_rust.rs");
    assert_eq!(
        reason.matches("pub fn identifier(").count(),
        1,
        "the engine owns one identifier predicate"
    );
    assert!(
        adapter.contains("identifier"),
        "the thin adapter API re-exports it"
    );
    assert!(
        !rust.contains("fn is_identifier("),
        "the Rust emitter no longer carries a duplicate"
    );
    assert!(
        rust.contains("identifier as is_identifier"),
        "the Rust emitter imports the shared predicate"
    );
}
