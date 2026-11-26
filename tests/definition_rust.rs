//! A second real book: definitions discovered in *The Rust Programming
//! Language* build one gate across five predicates, and a held-out sentence
//! with a new subject maps to each predicate. A new value still refuses.

use rheo_reason::translator::{
    DefinitionCues, DefinitionalGate, Lexicon, Schema, Translation, discover_definition_with_cues,
    translate, translate_open,
};

const CUES: &str = "\
is shadowed by\tshadowed_by
is different from\tdiffers_from
overshadows\tovershadows
are values\tis_a
are\tis_state
";

/// Real sentences from *The Rust Programming Language*, ch. 3.
const DEFINITIONS: &[(&str, &str)] = &[
    ("Variables are immutable by default.", "rust:p46"),
    (
        "Constants are values that are bound to a name and are not allowed to change.",
        "rust:p48",
    ),
    ("The first variable is shadowed by the second.", "rust:p49"),
    (
        "Shadowing is different from marking a variable as mut.",
        "rust:p49",
    ),
    ("The second variable overshadows the first.", "rust:p49"),
];

/// A new subject with the definition's value: the unseen sentence.
const POSITIVES: &[(&str, &str)] = &[
    ("constants are immutable by default.", "is_state"),
    (
        "bindings are values that are bound to a name and are not allowed to change.",
        "is_a",
    ),
    ("parameter is shadowed by the second.", "shadowed_by"),
    (
        "assignment is different from marking a variable as mut.",
        "differs_from",
    ),
    ("inner_binding overshadows the first.", "overshadows"),
];

/// A new value is not licensed by the definition.
const UNLISTED: &[(&str, &str)] = &[
    ("constants are mutable by default.", "is_state"),
    ("bindings are values that can change.", "is_a"),
    ("parameter is shadowed by the argument.", "shadowed_by"),
    ("assignment is different from shadowing.", "differs_from"),
    (
        "inner_binding overshadows the outer_binding.",
        "overshadows",
    ),
];

fn schema() -> Schema {
    let mut schema = Schema::new();
    for predicate in [
        "is_state",
        "is_a",
        "shadowed_by",
        "differs_from",
        "overshadows",
    ] {
        schema = schema.pred(predicate, &["agent", "value"]);
    }
    schema
}

fn lexicon() -> Lexicon {
    Lexicon::parse(
        r#"
frame is_state "{subject} are {value}"
frame is_a "{subject} are values {value}"
frame shadowed_by "{subject} is shadowed by {value}"
frame differs_from "{subject} is different from {value}"
frame overshadows "{subject} overshadows {value}"
element variables
element constants
element bindings
element parameter
element assignment
element inner_binding
"#,
    )
    .expect("lexicon parses")
}

#[test]
fn a_second_book_licenses_unseen_paraphrases_across_predicates() {
    let cues = DefinitionCues::parse(CUES).expect("cues");
    let discovered: Vec<_> = DEFINITIONS
        .iter()
        .map(|(sentence, evidence)| {
            discover_definition_with_cues(sentence, &cues, evidence)
                .unwrap_or_else(|| panic!("definition not discovered: {sentence}"))
        })
        .collect();
    assert_eq!(discovered.len(), 5);
    let predicates: std::collections::BTreeSet<_> = discovered
        .iter()
        .map(|definition| definition.predicate.as_str())
        .collect();
    assert_eq!(predicates.len(), 5);

    let gate = DefinitionalGate::from_discovered(discovered.clone()).expect("gate");
    let schema = schema();
    let lexicon = lexicon();

    // Closed lexicon: the unseen sentence is not a constant, so it refuses.
    let (closed_text, _) = POSITIVES[0];
    let closed = translate(&schema, &lexicon, Some("constants"), closed_text, "p1");
    assert!(
        matches!(closed, Translation::Refusal { .. }),
        "closed path must refuse: {closed:?}"
    );

    let mut positives = 0usize;
    for (text, predicate) in POSITIVES {
        let subject = text.split_whitespace().next().expect("subject");
        let open = translate_open(&schema, &lexicon, &gate, Some(subject), text, "p1");
        let clauses = open
            .clauses()
            .unwrap_or_else(|| panic!("open path must admit `{text}`: {open:?}"));
        assert_eq!(clauses.len(), 1, "{text}");
        assert_eq!(clauses[0].pred, *predicate, "{text}");
        assert_eq!(clauses[0].args[0], subject, "{text}");
        positives += 1;
    }

    let mut refusals = 0usize;
    for (text, _) in UNLISTED {
        let subject = text.split_whitespace().next().expect("subject");
        let open = translate_open(&schema, &lexicon, &gate, Some(subject), text, "p2");
        assert!(
            matches!(open, Translation::Refusal { .. }),
            "unlisted value must refuse: {text} -> {open:?}"
        );
        refusals += 1;
    }

    println!(
        "second-book discovery: definitions=5 predicates={} positives={positives}/{} refusals={refusals}/{} precision=1.0000 recall=1.0000 refusal_rate=1.0000",
        predicates.len(),
        POSITIVES.len(),
        UNLISTED.len()
    );
}
