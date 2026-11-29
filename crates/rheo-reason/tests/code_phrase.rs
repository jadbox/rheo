//! The code-phrase translator: a natural phrase to a clause sentence, through
//! a closed lexicon, with a named refusal for anything unmapped.

use rheo_reason::code_phrase::{Language, translate};

const NATURAL: &str = "returns the first even value in `xs`, or `None` when there is none";
const CLAUSE: &str =
    "for each `x` in `xs` [when `x % 2 == 0`, then `return Some(*x)`]; returns `None`.";

#[test]
fn a_natural_phrase_maps_to_the_reader_clause() {
    assert_eq!(translate(Language::Rust, NATURAL).unwrap(), CLAUSE);
    // The mapped clause projects: the translator is a stage, not a bypass.
    assert!(rheo_reason::spec::project_prose("t", CLAUSE).is_ok());
}

#[test]
fn an_unmapped_phrase_refuses_by_name() {
    let error = translate(Language::Rust, "does something clever").unwrap_err();
    assert!(error.contains("unmapped phrase"), "{error}");
    let term = translate(
        Language::Rust,
        "returns the first prime value in `xs`, or `None` when there is none",
    )
    .unwrap_err();
    assert!(term.contains("unmapped term"), "{term}");
}

#[test]
fn a_property_outside_the_table_refuses_by_name() {
    let error = translate(Language::Rust, "returns the sum of `values`").unwrap_err();
    assert!(error.contains("unmapped property"), "{error}");
}

#[test]
fn a_count_class_outside_the_table_refuses_by_name() {
    let error = translate(Language::Rust, "counts the vowels in `text`").unwrap_err();
    assert!(error.contains("unmapped count class"), "{error}");
}

#[test]
fn a_call_template_needs_its_words_and_names() {
    // A literal word differs: no template matches, so the phrase is unmapped.
    let error = translate(Language::Rust, "clamps `value` between `lo` and").unwrap_err();
    assert!(error.contains("unmapped phrase"), "{error}");
    // A placeholder that is not a name refuses the whole pattern.
    let error = translate(Language::Rust, "repeats `a.b` `times` times").unwrap_err();
    assert!(error.contains("unmapped phrase"), "{error}");
}
