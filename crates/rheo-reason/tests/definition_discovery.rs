//! Document-declared definition discovery: a real definition sentence feeds the
//! `DefinitionalGate`, and a held-out subject with the same value maps to one
//! predicate. An unlisted value still refuses.

use rheo_reason::translator::{
    DefinitionalGate, Lexicon, Schema, Translation, discover_definition, translate, translate_open,
};
use std::path::Path;

const VALUE: &str = "a character by its Unicode code point in either decimal or hexadecimal form";
const POSITIVES: &[&str] = &["char_ref", "ncr", "numeric_char_ref"];
const UNLISTED: &[&str] = &["a grapheme cluster", "a byte sequence", "a code unit"];

fn schema() -> Schema {
    Schema::new().pred("refers_to", &["agent", "value"])
}

fn lexicon() -> Lexicon {
    Lexicon::parse(
        r#"
frame refers_to "{subject} refers to {value}"
element char_ref
element ncr
element numeric_char_ref
element numeric_character_reference
"#,
    )
    .expect("lexicon parses")
}

/// The real definition, read from the local HTML5 text when present.
fn book_definition() -> Option<(String, String)> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpora/text/html5-pocket-reference.txt");
    let text = std::fs::read_to_string(&path).ok()?;
    let mut page = 1usize;
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.contains('\u{c}') {
            page += line.matches('\u{c}').count();
        }
        if line.starts_with("A Numeric Character Reference refers to") {
            let next = lines.next()?;
            // The PDF wraps "Uni-\ncode"; heal the hyphen for the sentence.
            let joined = if line.ends_with("Uni-") {
                format!("{}{}", &line[..line.len() - 1], next)
            } else {
                format!("{line} {next}")
            };
            // The next sentence may begin on the same line; keep the first.
            let sentence = joined
                .split_once(". ")
                .map(|(left, _)| format!("{left}."))
                .unwrap_or(joined);
            return Some((sentence, format!("html5:p{page}")));
        }
    }
    None
}

#[test]
fn a_document_definition_licenses_a_held_out_paraphrase() {
    let Some((definition, evidence)) = book_definition() else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing local HTML5 text; RHEO_REQUIRE_INPUTS is set");
        }
        eprintln!("skip: local HTML5 text not present");
        return;
    };
    let discovered = discover_definition(&definition, "refers_to", &evidence).expect("definition");
    assert_eq!(discovered.predicate, "refers_to");
    assert_eq!(
        discovered.constant,
        "a_character_by_its_unicode_code_point_in_either_decimal_or_hexadecimal_form"
    );

    let schema = schema();
    let lexicon = lexicon();

    // Closed lexicon: the held-out surface is not a constant, so it refuses.
    let closed = translate(
        &schema,
        &lexicon,
        Some("char_ref"),
        &format!("char_ref refers to {VALUE}."),
        "p1",
    );
    assert!(
        matches!(closed, Translation::Refusal { .. }),
        "closed path must refuse: {closed:?}"
    );

    // The document's definition is the gate; the same value is admitted for
    // every declared held-out subject.
    let gate = DefinitionalGate::from_discovered([discovered.clone()]).expect("gate");
    let mut positive = 0usize;
    for subject in POSITIVES {
        let text = format!("{subject} refers to {VALUE}.");
        let open = translate_open(&schema, &lexicon, &gate, Some(subject), &text, "p1");
        let clauses = open
            .clauses()
            .unwrap_or_else(|| panic!("open path {subject}: {open:?}"));
        assert_eq!(clauses.len(), 1, "{subject}");
        assert_eq!(clauses[0].pred, "refers_to", "{subject}");
        assert_eq!(clauses[0].args[0], *subject, "{subject}");
        assert_eq!(clauses[0].args[1], discovered.constant, "{subject}");
        positive += 1;
    }

    // An unlisted value is not licensed by the definition.
    let mut refusals = 0usize;
    for value in UNLISTED {
        let text = format!("char_ref refers to {value}.");
        let unlisted = translate_open(&schema, &lexicon, &gate, Some("char_ref"), &text, "p2");
        assert!(
            matches!(unlisted, Translation::Refusal { .. }),
            "unlisted value must refuse: {value} -> {unlisted:?}"
        );
        refusals += 1;
    }

    println!(
        "definition discovery: {positive}/{} positive, {refusals}/{} refusals, precision=1.0000 recall=1.0000 refusal_rate=1.0000 evidence={}",
        POSITIVES.len(),
        UNLISTED.len(),
        discovered.evidence
    );
}

#[test]
fn a_sentence_without_a_definition_cue_is_refused() {
    assert!(discover_definition("Variables store values.", "is_a", "p1").is_none());
    assert!(discover_definition("A variable is a name.", "is_a", "p1").is_some());
}
