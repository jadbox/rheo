//! S3.3 multi-language code holdout: Python accumulator and build loops.
//!
//! The fixture is fresh and never used by the corpus. The AST lens and the
//! prose sentence are two projections of one operation; the keys are frozen.

use rheo_reason::adapter::{body_from_spec, project_prose};

const SOURCE: &str = include_str!("holdout/py_iteration.py");

const SUM_SENTENCE: &str = "`sum_weights` returns the sum of `weights`.";
const MAP_SENTENCE: &str = "`doubled` maps each `weight` in `weights` to `weight * 2`";

const SUM_KEY: &str = "fold(lit:\"0\",\"source\"($\"weights\",$\"weights\"),\"sum\")";
const MAP_KEY: &str = "\"map\"($\"weights\",?\"_0\",lit:\"_0 * 2\")";

fn prose_body(sentence: &str) -> rheo_reason::adapter::Body {
    let spec = project_prose("body", sentence).expect("the frozen sentence projects");
    body_from_spec(&spec).expect("the frozen sentence builds")
}

#[test]
fn the_py_sum_is_lifted_to_a_reduce_with_a_frozen_key() {
    let body =
        rheo_py::core_ast::body_from_ast(SOURCE, "sum_weights").expect("the AST reads the sum");
    assert!(matches!(body, rheo_reason::adapter::Body::Reduce { .. }));
    assert_eq!(body.operation(), Ok("reduce"));
    let ast_key = body.key();
    eprintln!("py sum_weights ast key: {ast_key}");
    assert_eq!(ast_key, SUM_KEY, "the sum key drifted");
    assert_eq!(
        ast_key,
        prose_body(SUM_SENTENCE).key(),
        "one sum, two projections"
    );
}

#[test]
fn the_py_build_loop_is_lifted_to_a_transform_with_a_frozen_key() {
    let body =
        rheo_py::core_ast::body_from_ast(SOURCE, "doubled").expect("the AST reads the build loop");
    assert!(matches!(body, rheo_reason::adapter::Body::Transform(_)));
    assert_eq!(body.operation(), Ok("transform"));
    let ast_key = body.key();
    eprintln!("py doubled ast key: {ast_key}");
    assert_eq!(ast_key, MAP_KEY, "the map key drifted");
    assert_eq!(
        ast_key,
        prose_body(MAP_SENTENCE).key(),
        "one map, two projections"
    );
}

#[test]
fn the_py_read_is_deterministic() {
    for name in ["sum_weights", "doubled"] {
        let first = rheo_py::core_ast::core_ir(SOURCE, name).expect("ast");
        let second = rheo_py::core_ast::core_ir(SOURCE, name).expect("ast");
        assert_eq!(
            first.key(),
            second.key(),
            "{name}: the key is not deterministic"
        );
    }
}
