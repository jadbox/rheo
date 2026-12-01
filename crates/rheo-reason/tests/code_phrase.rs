//! The code-phrase translator: a natural phrase to a clause sentence, through
//! a closed lexicon, with a named refusal for anything unmapped.

use rheo_reason::code_phrase::{Language, TranslateError, translate};

const NATURAL: &str = "returns the first even value in `xs`, or `None` when there is none";
const CLAUSE: &str =
    "returns the first `x` in `xs` when `x % 2 == 0`, or `None` when there is none.";

#[test]
fn a_natural_phrase_maps_to_the_reader_clause() {
    assert_eq!(translate(Language::Rust, NATURAL).unwrap(), CLAUSE);
    // The mapped clause projects: the translator is a stage, not a bypass.
    assert!(rheo_reason::spec::project_prose("t", CLAUSE).is_ok());
}

/// The translator's reason, or its "no phrase" marker, for an assertion.
fn refusal(error: TranslateError) -> String {
    match error {
        TranslateError::Refused(reason) => reason,
        TranslateError::NotAPhrase => "not a declared phrase".to_string(),
    }
}

#[test]
fn an_unmapped_phrase_refuses_by_name() {
    // A sentence with no declared phrase is not a phrase; another law may read
    // it, so it is not a translator refusal.
    let error = translate(Language::Rust, "does something clever").unwrap_err();
    assert_eq!(error, TranslateError::NotAPhrase, "{error:?}");
    let term = refusal(
        translate(
            Language::Rust,
            "returns the first prime value in `xs`, or `None` when there is none",
        )
        .unwrap_err(),
    );
    assert!(term.contains("unmapped term"), "{term}");
}

#[test]
fn a_property_outside_the_table_refuses_by_name() {
    let error = refusal(translate(Language::Rust, "returns the area of `shape`").unwrap_err());
    assert!(error.contains("unmapped property"), "{error}");
}

#[test]
fn a_count_class_outside_the_table_refuses_by_name() {
    let error = refusal(translate(Language::Rust, "counts the vowels in `text`").unwrap_err());
    assert!(error.contains("unmapped count class"), "{error}");
}

#[test]
fn a_call_template_needs_its_words_and_names() {
    // A literal word differs: no template matches, so the phrase is unmapped.
    let error = translate(Language::Rust, "clamps `value` between `lo` and").unwrap_err();
    assert_eq!(error, TranslateError::NotAPhrase, "{error:?}");
    // A placeholder that is not a name refuses the whole pattern.
    let error = translate(Language::Rust, "repeats `a.b` `times` times").unwrap_err();
    assert_eq!(error, TranslateError::NotAPhrase, "{error:?}");
}

#[test]
fn literal_alternatives_disjoin() {
    assert_eq!(
        translate(
            Language::Rust,
            r#"returns whether `raw` is `"yes"` or `"on"`"#
        )
        .unwrap(),
        r#"returns `raw == "yes" || raw == "on"`."#
    );
    // N literals, with an Oxford comma.
    assert_eq!(
        translate(
            Language::Rust,
            r#"returns whether `raw` is `"yes"`, `"on"`, or `"1"`"#
        )
        .unwrap(),
        r#"returns `raw == "yes" || raw == "on" || raw == "1"`."#
    );
    // A bare word is a predicate, not a literal. `is empty` has its own
    // declared predicate law; a word outside both tables refuses.
    assert!(translate(Language::Rust, "returns whether `name` is blank").is_err());
}

#[test]
fn a_declared_loop_phrase_states_the_while() {
    let clause = translate(Language::Rust, "skips the leading spaces in `text`").unwrap();
    assert!(
        clause.starts_with("binds `mut index` to `0`; while `index < text.len()`"),
        "{clause}"
    );
    assert!(clause.ends_with("returns `index`."), "{clause}");
    // The synonym is the same law.
    assert_eq!(
        translate(Language::Rust, "skips the leading whitespace in `text`").unwrap(),
        clause
    );
    // The subject must be a name, not an expression.
    assert!(translate(Language::Rust, "skips the leading spaces in `a.b`").is_err());
}

#[test]
fn declared_predicates_take_a_name_argument() {
    assert_eq!(
        translate(
            Language::Rust,
            "returns whether `text` starts with `prefix`"
        )
        .unwrap(),
        "returns `text.starts_with(prefix)`."
    );
    assert_eq!(
        translate(Language::Rust, "returns whether `text` is empty").unwrap(),
        "returns `text.is_empty()`."
    );
    // An argument must be a name, not an expression.
    assert!(translate(Language::Rust, "returns whether `text` starts with `a.b`").is_err());
}

#[test]
fn typescript_predicates_use_their_own_spellings() {
    assert_eq!(
        translate(Language::TypeScript, "returns whether `text` is empty").unwrap(),
        "returns `text.length === 0`."
    );
    assert_eq!(
        translate(
            Language::TypeScript,
            "returns whether `text` starts with `prefix`"
        )
        .unwrap(),
        "returns `text.startsWith(prefix)`."
    );
    // A language-neutral mechanism maps to the same clause; the adapter
    // spells the expression.
    assert_eq!(
        translate(Language::TypeScript, "adds up the values").unwrap(),
        "returns the sum of `values`."
    );
    // A phrase with no TypeScript spelling refuses rather than emitting a
    // Rust call.
    let error = translate(Language::TypeScript, "returns how many vowels `text` has").unwrap_err();
    // No TypeScript row and no clause spelling: not a translator phrase.
    assert_eq!(error, TranslateError::NotAPhrase, "{error:?}");
}

#[test]
fn a_ts_count_class_names_a_converted_collection() {
    // The reader reads `<collection>.length` as the count of `<collection>`,
    // so the TypeScript spelling must be the converted collection, not a
    // method chain the reader quotes raw.
    let words = translate(
        Language::TypeScript,
        "returns the number of words in `text`",
    )
    .unwrap();
    assert_eq!(
        words,
        "returns the count of `text.trim().split(/\\s+/).filter(Boolean)`."
    );
    let spaces = translate(Language::TypeScript, "counts the spaces in `text`").unwrap();
    assert_eq!(
        spaces,
        "returns the count of `text.split(\"\").filter((ch) => /\\s/.test(ch))`."
    );
}

#[test]
fn how_many_uses_the_count_classes() {
    assert_eq!(
        translate(Language::Rust, "returns how many words `text` has").unwrap(),
        "returns `text.split_whitespace().count()`."
    );
    assert_eq!(
        translate(Language::Rust, "returns how many lines `text` has").unwrap(),
        "returns `text.lines().count()`."
    );
    let error =
        refusal(translate(Language::Rust, "returns how many vowels `text` has").unwrap_err());
    assert!(error.contains("unmapped count class"), "{error}");
}

#[test]
fn a_conversion_names_its_target() {
    assert_eq!(
        translate(Language::Rust, "turns `text` into lowercase").unwrap(),
        "returns `text.to_lowercase()`."
    );
    assert_eq!(
        translate(Language::Rust, "turns `text` into uppercase").unwrap(),
        "returns `text.to_uppercase()`."
    );
    let error = refusal(translate(Language::Rust, "turns `text` into titlecase").unwrap_err());
    assert!(error.contains("unmapped conversion"), "{error}");
}

#[test]
fn a_trim_and_a_character_class_quantifier_map() {
    assert_eq!(
        translate(Language::Rust, "returns `text` with the spaces trimmed").unwrap(),
        "returns `text.trim().to_string()`."
    );
    assert_eq!(
        translate(Language::Rust, "returns whether `text` has any digits").unwrap(),
        "returns `text.chars().any(|c| c.is_ascii_digit())`."
    );
    let error =
        refusal(translate(Language::Rust, "returns whether `text` has any emoji").unwrap_err());
    assert!(error.contains("unmapped character class"), "{error}");
}

#[test]
fn an_average_refuses_with_its_reason() {
    let error = refusal(translate(Language::Rust, "returns the average of `values`").unwrap_err());
    assert!(error.contains("not a total function"), "{error}");
}

#[test]
fn joins_maps_the_element_and_joins_in_both_adapters() {
    let expected =
        "maps each `name` in `names` to `name.clone()`, then joins the results with `\", \"`.";
    assert_eq!(
        translate(Language::Rust, "joins the names with a comma").unwrap(),
        expected
    );
    assert_eq!(
        translate(Language::TypeScript, "joins the names with a comma").unwrap(),
        expected
    );
}

#[test]
fn largest_maps_to_the_reduction_clause_in_both_adapters() {
    let expected = "returns the largest of `xs`.";
    assert_eq!(
        translate(Language::Rust, "returns the largest value in `xs`").unwrap(),
        expected
    );
    assert_eq!(
        translate(Language::TypeScript, "returns the largest value in `xs`").unwrap(),
        expected
    );
}

#[test]
fn even_sum_maps_to_filter_then_sum_in_both_adapters() {
    let expected = "keeps the `xs` when `x % 2 == 0` and returns the sum of them.";
    assert_eq!(
        translate(Language::Rust, "returns the sum of the even values in `xs`").unwrap(),
        expected
    );
    assert_eq!(
        translate(
            Language::TypeScript,
            "returns the sum of the even values in `xs`"
        )
        .unwrap(),
        expected
    );
    let spec = rheo_reason::spec::project_prose("body", expected).expect("spec");
    assert_eq!(spec.effects[0].kind, "filter");
    assert_eq!(spec.effects[0].relation, "predicate");
    assert_eq!(spec.effects[0].object, "x % 2 == 0");
}

#[test]
fn first_negative_and_its_index_map_in_rust() {
    let first =
        "returns the first `value` in `values` when `value < 0`, or `None` when there is none.";
    let index = "for each `(index, value)` in `values.iter().enumerate()` [when `*value < 0`, then `return Some(index)`]; returns `None`.";
    assert_eq!(
        translate(
            Language::Rust,
            "returns the first negative value in `values`, or `None` when there is none"
        )
        .unwrap(),
        first
    );
    assert_eq!(
        translate(
            Language::Rust,
            "returns the index of the first negative value in `values`, or `None` when there is none"
        )
        .unwrap(),
        index
    );
}

#[test]
fn a_stated_shape_refuses_when_the_adapter_has_no_sentence_for_it() {
    // `iter().enumerate()` and `Some(index)` are Rust's spelling. A translator
    // that emitted them for TypeScript produced `*value` and `(min, max)` in a
    // file that then did not compile; the adapter must refuse instead.
    assert!(
        translate(
            Language::TypeScript,
            "returns the first negative value in `values`, or `None` when there is none"
        )
        .is_err()
    );
    assert!(
        translate(
            Language::TypeScript,
            "returns the index of the first negative value in `values`, or `None` when there is none"
        )
        .is_err()
    );
    // The shape TypeScript does state: `findIndex` with `-1`.
    assert_eq!(
        translate(
            Language::TypeScript,
            "returns the index of the first negative value in `values`, or -1 when there is none"
        )
        .unwrap(),
        "returns the index of the first `value` in `values` when `value < 0`, or `-1` when there is none."
    );
}

#[test]
fn smallest_and_largest_is_one_law_with_each_language_spelling() {
    assert_eq!(
        translate(
            Language::Rust,
            "returns the smallest and largest values in `xs`"
        )
        .unwrap(),
        "binds `mut min` to `xs[0]`; binds `mut max` to `xs[0]`; for each x in `xs` [when `*x < min`, then sets `min` to `*x`; when `*x > max`, then sets `max` to `*x`]; returns `(min, max)`."
    );
    assert_eq!(
        translate(
            Language::TypeScript,
            "returns the smallest and largest values in `xs`"
        )
        .unwrap(),
        "binds `let min` to `xs[0]`; binds `let max` to `xs[0]`; for each `x` in `xs` [when `x < min`, then sets `min` to `x`; when `x > max`, then sets `max` to `x`]; returns `[min, max]`."
    );
}

#[test]
fn a_stated_average_maps_and_the_bare_average_refuses() {
    let expected = "returns the average of `values`, or `0` when there are none.";
    for language in [Language::Rust, Language::TypeScript] {
        assert_eq!(
            translate(
                language,
                "returns the average of `values`, or 0 when there are none"
            )
            .unwrap(),
            expected
        );
        assert!(translate(language, "returns the average of `values`").is_err());
    }
}
