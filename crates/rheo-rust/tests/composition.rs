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
#[test]
fn the_ast_reads_the_nested_filter_map() {
    let path =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../rheo-read/src/exclusive.rs");
    let source = std::fs::read_to_string(path).expect("exclusive.rs");
    let body = rheo_rust::core_ast::body_from_ast(&source, "discover").expect("filter_map");
    assert_eq!(body.operation(), Ok("filter_map"));
    let key = body.key();
    eprintln!("filter_map key: {key}");
    assert!(key.contains("filter_map"), "{key}");
    assert!(key.contains("flat_map"), "{key}");
}
#[test]
fn the_prose_and_ast_filter_map_share_one_key() {
    let path =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../rheo-read/src/exclusive.rs");
    let source = std::fs::read_to_string(path).expect("exclusive.rs");
    let ast = rheo_rust::core_ast::body_from_ast(&source, "discover").expect("ast");
    let sentence = "keeps each \u{60}sentence\u{60} in \u{60}reader::pages(text).flat_map(|page| reader::sentences(&page.text))\u{60} when \u{60}from_sentence(&sentence)\u{60} is present, mapping it to \u{60}from_sentence(&sentence)\u{60}";
    let spec = project_prose("body", sentence).expect("prose");
    let prose = body_from_spec(&spec).expect("body");
    eprintln!("ast:   {}", ast.key());
    eprintln!("prose: {}", prose.key());
    assert_eq!(ast.key(), prose.key(), "one operation, two projections");
}
