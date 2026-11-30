//! A conditional chain is one form: the writer collapses a chained arm.

use rheo_reason::spec::project_prose;
use rheo_rust::synth_with;

#[test]
fn a_flat_chain_is_else_if() {
    let sentence = "`f` when `a`, then `x()`; when `b`, then `y()`; otherwise `z()`.";
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(&spec, Some("fn f()")).expect("synth");
    assert!(
        made.body.contains("else if b"),
        "a chained arm is `else if`:\n{}",
        made.body
    );
}
