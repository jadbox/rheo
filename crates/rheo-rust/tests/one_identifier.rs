//! One identifier predicate: the Rust emitter imports the engine's block
//! utility rather than carrying a byte-identical copy.

#[test]
fn one_identifier_predicate() {
    let reason = include_str!("../../rheo-reason/src/block.rs");
    let adapter = include_str!("../../rheo-reason/src/adapter.rs");
    let rust = include_str!("../src/spec_rust.rs");
    let synth = include_str!("../../rheo-reason/src/synth_body.rs");
    let py = include_str!("../../rheo-py/src/lib.rs");
    let ts = include_str!("../../rheo-ts/src/code_ts.rs");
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
    assert!(
        !synth.contains("fn identifier("),
        "the synthesis body imports the engine predicate"
    );
    assert!(
        synth.contains("use crate::block::{identifier")
            || synth.contains("use crate::block::identifier;"),
        "the synthesis body uses the engine predicate"
    );
    for (name, source) in [("rheo-py", py), ("rheo-ts", ts)] {
        assert!(
            !source.contains("fn simple("),
            "{name} no longer carries a duplicate"
        );
        assert!(
            source.contains("identifier as simple"),
            "{name} imports the shared predicate"
        );
    }
}
