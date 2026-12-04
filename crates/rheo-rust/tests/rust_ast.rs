//! S0.3b: the Rust AST lens reads the two loop shapes the sentence can lose.
//!
//! The sum is the real `accumulator_sum` body; the map is an authored
//! real-shaped fixture (the repo's clean build loops are nested filter-maps or
//! wrapped tails), labelled as such.

use rheo_reason::adapter::project_prose;
use rheo_reason::synth_body::body_from_spec;
use rheo_rust::core_ast::body_from_ast;

const SUM: &str = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";

const MAP: &str = "pub fn labels(counts: &[i64]) -> Vec<i64> {\n    let mut out = Vec::new();\n    for value in counts {\n        out.push(value + 1);\n    }\n    out\n}\n";

const STRING: &str = "pub fn join(words: &[String]) -> String {\n    let mut out = String::new();\n    for word in words {\n        out.push_str(word);\n    }\n    out\n}\n";

fn prose(sentence: &str) -> rheo_reason::adapter::CoreIR {
    let spec = project_prose("body", sentence).expect("prose");
    body_from_spec(&spec).expect("body").lower()
}

#[test]
fn the_ast_reads_a_rust_sum() {
    let ast = body_from_ast(SUM, "total").expect("ast").lower();
    assert_eq!(ast.key(), prose("returns the sum of `values`").key());
}

#[test]
fn the_ast_reads_a_rust_build_map() {
    let ast = body_from_ast(MAP, "labels").expect("ast").lower();
    assert_eq!(
        ast.key(),
        prose("maps each `value` in `counts` to `value + 1`").key()
    );
}

#[test]
fn a_string_build_is_refused() {
    assert!(
        body_from_ast(STRING, "join").is_err(),
        "a string build is a render, not a Vec map"
    );
}
