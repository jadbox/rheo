//! Decision 0160, first projection: a binding run then a value chain is a
//! sequence tail. A shared-subject `is` arm is a match, not an equality.

use rheo_reason::spec::project_prose;
use rheo_rust::synth_with;

#[test]
fn a_binding_then_a_match_chain_is_a_tail() {
    let sentence = r#"`f` binds `ordering` to `left.partial_cmp(right)`; returns `Some(left == right)` when `op` is `"=="`; returns `Some(left != right)` when `op` is `"!="`; otherwise `None`."#;
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(
        &spec,
        Some("fn f(op: &str, left: i64, right: i64) -> Option<bool>"),
    )
    .expect("synth");
    assert!(made.body.contains("match op {"), "{}", made.body);
    assert!(
        made.body.contains(r#""==" => Some(left == right),"#),
        "{}",
        made.body
    );
    assert!(made.body.contains("_ => None,"), "{}", made.body);
}

#[test]
fn a_binding_then_a_code_chain_is_an_if_tail() {
    let sentence = r#"`f` binds `count` to `values.len()`; returns `Some(count)` when `count > 0`; otherwise `None`."#;
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(&spec, Some("fn f(values: &[i64]) -> Option<usize>")).expect("synth");
    assert!(made.body.contains("if count > 0"), "{}", made.body);
    assert!(made.body.contains("else {"), "{}", made.body);
}
