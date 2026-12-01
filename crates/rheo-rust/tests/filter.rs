//! A filter's predicate is not its parameter, and `|x|` is not `|&x|`.

use rheo_reason::spec::project_prose;
use rheo_rust::synth_with;

#[test]
fn a_stated_binder_keeps_its_own_closure_shape() {
    // A binder the sentence stated (`keeps each copied v`) is the source's
    // closure shape: added `&` would rename the pattern the source wrote.
    let spec = project_prose(
        "body",
        "keeps each copied `v` in `values` when `v % 2 == 0`.",
    )
    .expect("spec");
    let made = synth_with(&spec, Some("pub fn evens(values: &[i64]) -> Vec<i64>")).expect("synth");
    assert!(
        made.body.contains(".filter(|v| v % 2 == 0)"),
        "{}",
        made.body
    );
    // A derived binder (`keeps the values when …`) still destructures: the
    // chain's element is a reference and the predicate reads a value.
    let spec = project_prose("body", "keeps the `values` when `value % 2 == 0`.").expect("spec");
    let made = synth_with(&spec, Some("pub fn evens(values: &[i64]) -> Vec<i64>")).expect("synth");
    assert!(
        made.body.contains(".filter(|&value| value % 2 == 0)"),
        "{}",
        made.body
    );
}

#[test]
fn a_filter_map_carries_its_predicate() {
    let sentence = r#"`identifiers_of` keeps the `toks` when `tok.kind == TokenKind::Id && !is_keyword(&tok.text)` and maps each `tok` to `tok.text.as_str()`."#;
    let spec = project_prose("test", sentence).expect("spec");
    let made = synth_with(
        &spec,
        Some("fn identifiers_of(toks: &[Token]) -> Vec<&str>"),
    )
    .expect("synth");
    assert!(
        made.body
            .contains("|tok| tok.kind == TokenKind::Id && !is_keyword(&tok.text)"),
        "the predicate is carried, not encoded into the parameter:\n{}",
        made.body
    );
    assert!(
        !made.body.contains("tok_kind____"),
        "the predicate is not a name:\n{}",
        made.body
    );
}
