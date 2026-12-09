//! P8.00 (2026-12-08): the composed guard/contract sentence projects and
//! synthesizes only as a complete dispatch — a guarded return needs its
//! `otherwise` arm, which the engine states as a law ("a predicate chain
//! needs an `otherwise`"). This test pins both directions, so a future
//! composition census cannot mistake a missing else for a missing table.

use rheo_reason::spec::project_prose;
use rheo_rust::spec_rust::synth_with;

const SIGNATURE: &str = "fn f(x: i32) -> i32";

#[test]
fn a_guarded_return_composes_only_with_its_otherwise_arm() {
    let spec = project_prose(
        "body",
        "`f` returns `g(x)` when `x > 0`; otherwise `h(x)`.",
    )
    .expect("the dispatch projects");
    let made = synth_with(&spec, Some(SIGNATURE)).expect("the dispatch synthesizes");
    assert!(
        made.body.contains("if x > 0") && made.body.contains("else"),
        "the body is a dispatch:\n{}",
        made.body
    );
    // The same guard without its else is refused by name, not guessed.
    let bare = project_prose("body", "`f` returns `g(x)` when `x > 0`.").expect("projects");
    let error = synth_with(&bare, Some(SIGNATURE)).expect_err("a predicate chain needs an else");
    assert!(error.contains("otherwise"), "{error}");
}

#[test]
fn a_literal_dispatch_composes() {
    let spec = project_prose(
        "body",
        "`f` returns `1` when `x` is 0; otherwise `2`.",
    )
    .expect("the literal dispatch projects");
    let made = synth_with(&spec, Some(SIGNATURE)).expect("it synthesizes");
    assert!(made.body.contains("match x"), "{}", made.body);
}
