//! A map binder is the source's pattern. Python's `old, new` is not a Rust
//! closure pattern, so the adapter refuses it by name instead of spelling it.

use rheo_reason::spec::project_prose;
use rheo_rust::synth_with;

#[test]
fn a_destructuring_map_binder_is_refused_by_name() {
    let spec = project_prose("t", "maps each `a, b` in `pairs` to `a + b`.").expect("spec");
    let error = synth_with(
        &spec,
        Some("pub fn total(pairs: &[(i64, i64)]) -> Vec<i64>"),
    )
    .expect_err("a Python tuple binder is not a Rust closure pattern");
    assert!(error.contains("destructuring map binder"), "{error}");
}
