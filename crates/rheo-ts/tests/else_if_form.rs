//! The `else if` chain's form is carried by the sentence, not invented by the
//! writer. The cue is `otherwise when C, returns V`; a flat chain keeps
//! `returns V when C`. Both shapes stay exact.

const ELSE_IF: &str = "export function label(n: number): string {\n  if (n === 1) { return \"one\"; }\n  else if (n === 2) { return \"two\"; }\n  return \"many\";\n}\n";
const FLAT: &str = "export function wrap(value: number, limit: number): number {\n  if (value < 0) { return limit - 1; }\n  if (value >= limit) { return 0; }\n  return value;\n}\n";

const ELSE_IF_SENTENCE: &str = "`label` returns `\"one\"` when `n === 1`; otherwise when `n === 2`, returns `\"two\"`; otherwise `\"many\"`.";
const FLAT_SENTENCE: &str = "`wrap` returns `limit - 1` when `value < 0`; returns `0` when `value >= limit`; otherwise `value`.";

/// The `check` criterion: the whole function, normalized, is the same body.
fn checked(source: &str, name: &str) -> (bool, bool) {
    let (start, end) = rheo_ts::function_range(source, name).expect("range");
    let slice = &source[start..end];
    let header = rheo_ts::function_header(slice).expect("header");
    let sentence = rheo_ts::explain_function(source, name).expect("sentence");
    let spec = rheo_reason::spec::project_prose("body", &sentence).expect("spec");
    let made = rheo_ts::synthesize_spec_in(&spec, &header, rheo_ts::arrow_expression(slice))
        .expect("emit")
        .in_unit(rheo_ts::indent_unit(source));
    let exact = rheo_ts::normalize_body(&made.source) == rheo_ts::normalize_body(slice);
    // `check` reports byte-exact when the write patch would leave the bytes.
    let byte_exact = exact && rheo_ts::squeeze(slice) == rheo_ts::squeeze(&made.source);
    (exact, byte_exact)
}

#[test]
fn the_reader_states_the_two_forms_differently() {
    assert_eq!(
        rheo_ts::explain_function(ELSE_IF, "label").expect("sentence"),
        ELSE_IF_SENTENCE
    );
    assert_eq!(
        rheo_ts::explain_function(FLAT, "wrap").expect("sentence"),
        FLAT_SENTENCE
    );
}

#[test]
fn the_projector_carries_the_form_on_the_chained_arm() {
    let spec = rheo_reason::spec::project_prose("body", ELSE_IF_SENTENCE).expect("spec");
    let arms: Vec<(&str, &str, &str)> = spec
        .effects
        .iter()
        .map(|effect| (effect.kind, effect.form.as_str(), effect.object.as_str()))
        .collect();
    assert_eq!(
        arms,
        vec![
            ("if_value", "", "\"one\""),
            ("if_value", "else_if", "\"two\""),
            ("if_default", "", "\"many\""),
        ],
        "{spec:?}"
    );
    let spec = rheo_reason::spec::project_prose("body", FLAT_SENTENCE).expect("spec");
    assert!(
        spec.effects.iter().all(|effect| effect.form != "else_if"),
        "a flat chain has no `else if` arm: {spec:?}"
    );
}

#[test]
fn the_writer_emits_an_else_if_chain() {
    let spec = rheo_reason::spec::project_prose("body", ELSE_IF_SENTENCE).expect("spec");
    let made =
        rheo_ts::synthesize_spec(&spec, "export function label(n: number): string").expect("emit");
    assert_eq!(
        made.body,
        "  if (n === 1) {\n    return \"one\";\n  } else if (n === 2) {\n    return \"two\";\n  }\n  return \"many\";"
    );
}

#[test]
fn the_writer_keeps_the_flat_chain() {
    let spec = rheo_reason::spec::project_prose("body", FLAT_SENTENCE).expect("spec");
    let made = rheo_ts::synthesize_spec(
        &spec,
        "export function wrap(value: number, limit: number): number",
    )
    .expect("emit");
    assert_eq!(
        made.body,
        "  if (value < 0) {\n    return limit - 1;\n  }\n  if (value >= limit) {\n    return 0;\n  }\n  return value;"
    );
}

#[test]
fn check_is_exact_for_both_shapes() {
    assert_eq!(checked(ELSE_IF, "label"), (true, true));
    assert_eq!(checked(FLAT, "wrap"), (true, true));
}

#[test]
fn a_near_miss_else_if_is_not_a_chain() {
    // An arm with no returned value is not one more arm of the chain: it stays
    // a restated statement, and `check` still keeps its bytes.
    let source = "export function tiny(n: number): string {\n  if (n === 1) { return \"one\"; }\n  else if (n === 2) { }\n  return \"many\";\n}\n";
    let sentence = rheo_ts::explain_function(source, "tiny").expect("statement");
    assert!(!sentence.contains("otherwise when"), "{sentence}");
    assert_eq!(checked(source, "tiny"), (true, true));
}
