//! P3: a statement's terminator is the source's, not the writer's guess.
//!
//! A semicolon-free block keeps no `;` on a binding, a loop mutation, a set, or
//! the returned tail. The fold law re-spells `n += x` as a reduction (a
//! declared translation, not a terminator loss); the same block written
//! `n = n + x` stays a statement sequence and is byte-exact.

const BLOCK: &str = "export function sum(xs: number[]): number {\n  let n = 0\n  for (const x of xs) { n = n + x }\n  return n\n}\n";
const FOLD: &str = "export function sum(xs: number[]): number {\n  let n = 0\n  for (const x of xs) { n += x }\n  return n\n}\n";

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
    let byte_exact = exact && rheo_ts::squeeze(slice) == rheo_ts::squeeze(&made.source);
    (exact, byte_exact)
}

#[test]
fn a_semicolon_free_fold_is_a_declared_translation() {
    // `n += x` is the sum law: the writer re-spells the loop as a reduction.
    // That is a translation choice, not a terminator loss, but `check` must
    // not call the re-spelled bytes exact.
    let (exact, _) = checked(FOLD, "sum");
    assert!(!exact, "a reduce is not the source's loop");
}

#[test]
fn a_semicolon_free_block_is_byte_exact() {
    assert_eq!(checked(BLOCK, "sum"), (true, true));
    let (start, end) = rheo_ts::function_range(BLOCK, "sum").expect("range");
    let slice = &BLOCK[start..end];
    let sentence = rheo_ts::explain_function(BLOCK, "sum").expect("sentence");
    let spec = rheo_reason::spec::project_prose("body", &sentence).expect("spec");
    let made = rheo_ts::synthesize_spec_in(
        &spec,
        &rheo_ts::function_header(slice).expect("header"),
        rheo_ts::arrow_expression(slice),
    )
    .expect("emit");
    assert!(made.body.contains("let n = 0\n"), "{}", made.body);
    assert!(made.body.contains("n = n + x\n"), "{}", made.body);
    assert!(made.body.ends_with("return n"), "{}", made.body);
    assert!(!made.body.ends_with(';'), "{}", made.body);
}
