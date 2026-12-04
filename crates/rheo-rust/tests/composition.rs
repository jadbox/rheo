//! S0.3b law 1: a nested loop is a nested clause, not a quoted store.

use rheo_reason::adapter::{body_from_spec, project_prose};

#[test]
fn a_nested_loop_is_a_nested_clause() {
    let path =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../rheo-read/src/exclusive.rs");
    let source = std::fs::read_to_string(path).expect("exclusive.rs");
    let slice = rheo_reason::code_source::function_slice(&source, "discover").expect("slice");
    let prose = rheo_rust::code_prose::explain_function(slice).expect("explain");
    eprintln!("prose: {prose}");
    assert!(
        prose.contains("[for each"),
        "no nested loop clause: {prose}"
    );
    let spec = project_prose("guide", &prose).expect("the nested sentence projects");
    let body = body_from_spec(&spec).expect("the nested sentence builds");
    assert_eq!(body.operation(), Err("loop"));
    let key = body.key();
    eprintln!("key: {key}");
    assert!(
        key.matches("loop(").count() >= 2,
        "the inner loop is not in the IR: {key}"
    );
}
