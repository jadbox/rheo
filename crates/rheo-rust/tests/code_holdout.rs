//! S3.3 multi-language code holdout: Rust iterator reductions.
//!
//! The fixture is fresh and never used by the corpus. The Rust AST lens reads
//! accumulator and build loops; an iterator chain is its **named boundary**, so
//! the lens refuses by name and the prose projection carries the operation.
//! The keys below are frozen: a reader change must update them deliberately.

use rheo_reason::adapter::{body_from_spec, project_prose};

const SOURCE: &str = include_str!("holdout/rust_iteration.rs");

const COUNT_SENTENCE: &str = "`count_below` keeps each `sample` in `samples` when `sample < threshold` and returns the count of them.";
const SUM_SENTENCE: &str = "`total_square` maps each `sample` in `samples` to `sample * sample` and returns the sum of them.";

const COUNT_KEY: &str = "fold(lit:\"0\",\"source\"($\"samples\",\"filter\"($\"samples\",\"lt\"(lit:\"threshold\",?\"_0\"))),\"count\")";
const SUM_KEY: &str = "fold(lit:\"0\",\"source\"($\"samples\",\"map\"($\"samples\",?\"_0\",lit:\"_0 * _0\")),\"sum\")";

fn prose_body(sentence: &str) -> rheo_reason::adapter::Body {
    let spec = project_prose("body", sentence).expect("the frozen sentence projects");
    body_from_spec(&spec).expect("the frozen sentence builds")
}

fn rust_sentence(name: &str) -> String {
    let slice =
        rheo_reason::adapter::function_slice(SOURCE, name).expect("the fixture has the function");
    rheo_rust::code_prose::explain_function(slice).expect("the prose reader explains the body")
}

#[test]
fn the_rust_ast_lens_names_the_iterator_boundary() {
    for name in ["count_below", "total_square"] {
        let error = rheo_rust::core_ast::body_from_ast(SOURCE, name)
            .expect_err("an iterator chain is outside the AST lens");
        assert_eq!(error, "not an accumulator or build loop", "{name}");
    }
}

#[test]
fn the_rust_reductions_project_to_frozen_keys() {
    let count = rust_sentence("count_below");
    assert_eq!(count, COUNT_SENTENCE, "the count sentence drifted");
    let sum = rust_sentence("total_square");
    assert_eq!(sum, SUM_SENTENCE, "the sum sentence drifted");

    let count_body = prose_body(&count);
    assert_eq!(
        count_body.operation(),
        Ok("reduce"),
        "the count is a reduce"
    );
    let count_key = count_body.key();
    eprintln!("rust count_below key: {count_key}");
    assert_eq!(count_key, COUNT_KEY, "the count key drifted");

    let sum_body = prose_body(&sum);
    assert_eq!(sum_body.operation(), Ok("reduce"), "the sum is a reduce");
    let sum_key = sum_body.key();
    eprintln!("rust total_square key: {sum_key}");
    assert_eq!(sum_key, SUM_KEY, "the sum key drifted");
}

#[test]
fn the_rust_read_is_deterministic() {
    for name in ["count_below", "total_square"] {
        let first = rust_sentence(name);
        let second = rust_sentence(name);
        assert_eq!(first, second, "{name}: the sentence is not deterministic");
        assert_eq!(
            prose_body(&first).key(),
            prose_body(&second).key(),
            "{name}: the key is not deterministic"
        );
    }
}
