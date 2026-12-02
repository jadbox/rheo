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

#[test]
fn a_bracketed_chain_is_else_if() {
    let sentence = "`f` when `a` [then `x()`]; else when `b` [then `y()`]; otherwise [then `z()`].";
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(&spec, Some("fn f()")).expect("synth");
    assert!(
        made.body.contains("else if b"),
        "an `else when` arm is `else if`:\n{}",
        made.body
    );
}

/// A guard chain whose arms return, closed by a tail or a final else, keeps
/// its `else if`. The reader must state the arm as a chained arm, never as a
/// nested block: `} else if n < 10 {` became `} else {if n < 10 { … }}`.
#[test]
fn a_return_chain_keeps_else_if() {
    for (source, signature) in [
        (
            "fn describe(n: i64) -> &'static str { if n == 0 { return \"none\"; } else if n < 10 { return \"low\"; } \"ok\" }",
            "fn describe(n: i64) -> &'static str",
        ),
        (
            "fn pick(n: i64) -> i64 { if n == 0 { return 1; } else if n < 10 { return 2; } else { return 3; } }",
            "fn pick(n: i64) -> i64",
        ),
    ] {
        let sentence = rheo_rust::code_prose::explain_function(source).expect("explain");
        let spec = project_prose("test", &sentence).expect("spec");
        let made = synth_with(&spec, Some(signature)).expect("synth");
        assert!(
            made.body.contains("} else if n < 10 {"),
            "a return arm is `else if`:\n{sentence}\n{}",
            made.body
        );
    }
}

#[test]
fn two_bare_whens_are_independent() {
    // Without the cue, the second `when` is a separate if; only its own
    // `otherwise` pairs with it.
    let sentence = "`f` when `a` [then `x()`]; when `b` [then `y()`]; otherwise [then `z()`].";
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(&spec, Some("fn f()")).expect("synth");
    assert!(
        !made.body.contains("else if b"),
        "a bare `when` is not a chained arm:\n{}",
        made.body
    );
}
