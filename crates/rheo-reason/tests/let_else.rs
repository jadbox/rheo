//! A let-else binding and a value that quotes ` when ` are one clause each.

use rheo_reason::spec::project_prose;

#[test]
fn a_let_else_binding_stays_one_bind() {
    let sentence = "`f` binds `Some(position)` to `lower.find(term) else { return false; }`; returns `window.contains(\" when \")`.";
    let spec = project_prose("t", sentence).expect("project");
    let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
    assert_eq!(kinds, ["bind", "return"], "{spec:?}");
    assert_eq!(spec.effects[0].subject, "Some(position)");
    // The value carries the sentence's quote as provenance (0180); its text is
    // the code.
    let value = rheo_reason::spec::unfence_code(&spec.effects[0].relation);
    assert!(value.ends_with("else { return false; }"), "{value:?}");
    // The quoted ` when ` is data: the return keeps it, no guard.
    assert_eq!(spec.effects[1].object, "window.contains(\" when \")");
}
