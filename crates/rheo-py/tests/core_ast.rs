//! The Python AST lens reads the two loop shapes as one operation, and the
//! prose sentence for the same operation shares its key.

use rheo_reason::adapter::{body_from_spec, project_prose};

const SUM: &str = "def total(values):\n    total = 0\n    for value in values:\n        total += value\n    return total\n";
const MAP: &str = "def doubled(values):\n    out = []\n    for value in values:\n        out.append(value * 2)\n    return out\n";

#[test]
fn the_ast_reads_the_accumulator_and_the_build_map() {
    let sum = rheo_py::core_ast::body_from_ast(SUM, "total").expect("accumulator");
    assert_eq!(sum.operation(), Ok("reduce"));
    let map = rheo_py::core_ast::body_from_ast(MAP, "doubled").expect("build map");
    assert!(
        matches!(&map, rheo_reason::adapter::Body::Transform(_)),
        "the build loop is not a transform: {map:?}"
    );
    // Any other body refuses by name.
    let other = "def add(a, b):\n    return a + b\n";
    assert!(rheo_py::core_ast::body_from_ast(other, "add").is_err());
}

#[test]
fn the_prose_and_the_python_ast_share_one_key() {
    let prose = project_prose("body", "`total` returns the sum of `values`.").expect("prose");
    let body = body_from_spec(&prose).expect("body");
    let ast = rheo_py::core_ast::body_from_ast(SUM, "total").expect("ast");
    assert_eq!(ast.key(), body.key(), "one sum, two projections");

    let prose = project_prose(
        "body",
        "`doubled` maps each `value` in `values` to `value * 2`.",
    )
    .expect("prose");
    let body = body_from_spec(&prose).expect("body");
    let ast = rheo_py::core_ast::body_from_ast(MAP, "doubled").expect("ast");
    assert_eq!(ast.key(), body.key(), "one map, two projections");
}
