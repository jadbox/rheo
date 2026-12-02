//! The request door: a natural phrase becomes a function only when the
//! emitted body reads back to the same mechanism. The set is held out from the
//! translator's phrase rows and the shapes a daily user asks for.

const BUILT: &[&str] = &[
    "add a function named total that adds up the values",
    "add a function named biggest that returns the largest value in values",
    "add a function named double that doubles every value",
    "add a function named evens that keeps only the positive values",
    "add a function named sum_even that returns the sum of the even values in values",
    "add a function named count_words(text: &str) -> usize that counts the words in text",
    "add a function named is_empty_text(text: &str) -> bool that returns whether text is empty",
    "add a function named first_word(text: &str) -> &str that returns the first word of text",
    "add a function named lower(text: &str) -> String that turns text into lowercase",
    "add a function named first_negative(values: &[i64]) -> Option<i64> that returns the first `value` in `values` when `value < 0`, or `None` when there is none",
    "add a function named first_negative_index(values: &[i64]) -> i64 that returns the index of the first `value` in `values` when `value < 0`, or `-1` when there is none",
    // A collection is an expression, not only a name: the split call is the
    // map's receiver, and the trailing `to part.trim()` is the value, never a
    // file destination.
    "add a function named parse_tags(text: &str) -> Vec<&str> that maps each part in text.split(\",\") to part.trim()",
    "add a function named trim_parts(text: &str) -> Vec<&str> that maps each part in text.split_whitespace() to part.trim()",
    // A join is a collection law, with or without an element law in front of
    // it: one body each, and the source's separator.
    "add a function named join_tags(parts: &[&str]) -> String that returns the `parts` joined by comma",
    "add a function named parse_tags(text: &str) -> String that maps each part in text.split(\",\") to part.trim() then joins the results with comma",
    "add a function named join_tags(tags: &[&str]) -> String that returns the tags joined by comma",
    // A filter and a join: the predicate is the element law, the collect owns
    // the elements the join consumes.
    "add a function named join_positives(xs: &[&str]) -> String that keeps each x in xs when x.len() > 0, then joins the results with comma",
];

const REFUSED: &[(&str, &str)] = &[
    // Outside the declared mechanism grammar: no cue, no guess.
    (
        "add a function named parse_json that deserializes text",
        "outside the lexicon",
    ),
    // A derived average is synthesized as its guard, but the reader has no
    // inverse for that guard yet, so the certificate refuses it by name.
    (
        "add a function named average(values: &[i64]) -> f64 that returns the average of values, or 0 when there are none",
        "re-projects",
    ),
];

#[test]
fn a_request_builds_only_when_its_body_re_projects() {
    let mut built = 0usize;
    for request in BUILT {
        match rheo_rust::request_loop(request) {
            Ok((generated, spec, explanation)) => {
                built += 1;
                assert!(!generated.source.trim().is_empty(), "{request}");
                assert!(!spec.effects.is_empty(), "{request}");
                assert!(!explanation.trim().is_empty(), "{request}");
            }
            Err(reason) => panic!("{request}: refused: {reason}"),
        }
    }
    assert_eq!(built, BUILT.len(), "the request door lost a row");
    for (request, expected) in REFUSED {
        match rheo_rust::request_loop(request) {
            Ok((generated, _, _)) => {
                panic!("{request}: built but should refuse: {}", generated.source)
            }
            Err(reason) => assert!(
                reason.contains(expected),
                "{request}: refused for the wrong reason: {reason}"
            ),
        }
    }
}

#[test]
fn the_filter_stage_survives_synthesis() {
    let (generated, spec, _) = rheo_rust::request_loop(
        "add a function named sum_even that returns the sum of the even values in values",
    )
    .expect("filter and reduce");
    assert!(
        generated.source.contains("filter("),
        "the filter stage was dropped: {}",
        generated.source
    );
    assert!(
        spec.effects.iter().any(|effect| effect.kind == "filter"),
        "the spec lost its filter"
    );
}

#[test]
fn an_expression_collection_needs_a_signature() {
    let reason =
        rheo_rust::request_loop("add a function named count_words that counts the words in text")
            .expect_err("an expression collection cannot infer a parameter");
    assert!(
        reason.contains("declare the function signature"),
        "{reason}"
    );
}
