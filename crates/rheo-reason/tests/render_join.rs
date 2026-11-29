//! The rendered-collection sentence has an explicit and a condensed form.

use rheo_reason::code_ts::synthesize_spec;
use rheo_reason::spec::project_prose;

const HEADER: &str = "function rules(m: readonly string[]): string";

fn body(sentence: &str) -> String {
    let spec = project_prose("t", sentence).unwrap_or_else(|error| panic!("{sentence}: {error}"));
    synthesize_spec(&spec, HEADER)
        .unwrap_or_else(|error| panic!("{sentence}: {error}"))
        .body
}

#[test]
fn a_condensed_render_sentence_is_the_same_law() {
    let explicit = "`rules` maps each (`c`, `i`) in `m` to `` `x${i}${c}` ``, then joins the results with `'\\n'`.";
    let condensed =
        "`rules` maps `c`, `i` in `m` to `` `x${i}${c}` ``, then joins with a line break.";
    let first = body(explicit);
    let second = body(condensed);
    assert_eq!(first, second);
    assert!(first.contains(".map((c, i) =>"), "{first}");
    assert!(first.contains(".join('\\n')"), "{first}");
}

#[test]
fn a_phrase_separator_is_semantic_and_unknown_ones_refuse() {
    let comma = body("`rules` maps `c`, `i` in `m` to `` `x${c}` ``, then joins with a comma.");
    assert!(comma.contains(".join(',')"), "{comma}");
    let refused = project_prose(
        "t",
        "`rules` maps `c` in `m` to `` `x${c}` ``, then joins with a semicolon of doom.",
    );
    assert!(
        refused.is_err(),
        "an unknown phrase must refuse: {refused:?}"
    );
}
