//! Definition-licensed value synonyms: a real document says `X means Y`, and
//! `Y` becomes a lexicon surface for `X` under a declared predicate.
//!
//! The sentence is from *The Practice of Dzogchen*, Introduction: “Tantra
//! means continuum.” The predicate `is_a` is declared; the synonym is added to
//! the lexicon, not to the gate.

use rheo_reason::translator::{Lexicon, Schema, Translation, discover_value_synonym, translate};
use std::path::Path;

const LEXICON: &str = r#"
frame is_a "{subject} is a {value}"
element path
element teaching
element practice
constant is_a "tantra" tantra
"#;

fn book_definition() -> Option<(String, String)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpora/text/dzogchen-introduction.txt");
    let text = std::fs::read_to_string(path).ok()?;
    for (index, line) in text.lines().enumerate() {
        if line.contains("Tantra means continuum") {
            let sentence = line
                .trim()
                .trim_start_matches(['\u{201c}', '"'])
                .trim()
                .to_string();
            return Some((sentence, format!("dzogchen:line{}", index + 1)));
        }
    }
    None
}

#[test]
fn a_document_means_definition_licenses_a_value_synonym() {
    let Some((definition, evidence)) = book_definition() else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing local Dzogchen text; RHEO_REQUIRE_INPUTS is set");
        }
        eprintln!("skip: local Dzogchen text not present");
        return;
    };
    let schema = Schema::new().pred("is_a", &["agent", "value"]);
    let mut lexicon = Lexicon::parse(LEXICON).expect("lexicon");
    let paraphrase = "path is a continuum.";

    // Before the definition, the synonym is not a surface: it refuses.
    let closed = translate(&schema, &lexicon, Some("path"), paraphrase, "p1");
    assert!(
        matches!(closed, Translation::Refusal { .. }),
        "closed lexicon must refuse the synonym: {closed:?}"
    );

    let synonym =
        discover_value_synonym(&definition, "is_a", &evidence).expect("discovered synonym");
    assert_eq!(synonym.value, "tantra");
    assert_eq!(synonym.surface, "continuum");
    lexicon
        .add_constant_synonym(&synonym.predicate, &synonym.surface, &synonym.value)
        .expect("add synonym");
    assert_eq!(lexicon.constant_for("is_a", "continuum"), Some("tantra"));

    let mut positives = 0usize;
    for subject in ["path", "teaching", "practice"] {
        let text = format!("{subject} is a continuum.");
        let translation = translate(&schema, &lexicon, Some(subject), &text, "p1");
        let clauses = translation
            .clauses()
            .unwrap_or_else(|| panic!("synonym must admit `{text}`: {translation:?}"));
        assert_eq!(clauses.len(), 1, "{text}");
        assert_eq!(clauses[0].pred, "is_a", "{text}");
        assert_eq!(clauses[0].args[1], "tantra", "{text}");
        positives += 1;
    }

    let mut refusals = 0usize;
    for value in ["river", "moment", "vehicle"] {
        let text = format!("path is a {value}.");
        let translation = translate(&schema, &lexicon, Some("path"), &text, "p2");
        assert!(
            matches!(translation, Translation::Refusal { .. }),
            "unlisted value must refuse: {text} -> {translation:?}"
        );
        refusals += 1;
    }

    println!(
        "value-synonym: definition={definition:?} surface={} value={} positives={positives}/3 refusals={refusals}/3 precision=1.0000 recall=1.0000 refusal_rate=1.0000",
        synonym.surface, synonym.value
    );
}

const AUTO_LEXICON: &str = r#"
frame is_a "{subject} is a {value}"
element path
element teaching
element practice
element vehicle
element method
element tradition
constant is_a "tantra" tantra
"#;

#[test]
fn the_predicate_is_derived_from_the_lexicon_and_the_family_scales() {
    let Some((definition, evidence)) = book_definition() else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing local Dzogchen text; RHEO_REQUIRE_INPUTS is set");
        }
        eprintln!("skip: local Dzogchen text not present");
        return;
    };
    let schema = Schema::new().pred("is_a", &["agent", "value"]);
    let mut lexicon = Lexicon::parse(AUTO_LEXICON).expect("lexicon");

    // The predicate comes from the lexicon, not from the caller.
    let synonym =
        rheo_reason::translator::discover_value_synonym_auto(&definition, &lexicon, &evidence)
            .expect("auto synonym");
    assert_eq!(synonym.predicate, "is_a");
    assert_eq!(synonym.value, "tantra");
    assert_eq!(synonym.surface, "continuum");

    // No value under any predicate: refuse.
    let unknown = Lexicon::parse(
        r#"
frame is_a "{subject} is a {value}"
element path
constant is_a "other" other
"#,
    )
    .expect("lexicon");
    assert_eq!(
        rheo_reason::translator::discover_value_synonym_auto(&definition, &unknown, "p"),
        Err(rheo_reason::translator::SynonymRefusal::UnknownValue(
            "tantra".to_string()
        ))
    );

    // Two predicates claim the value: refuse rather than pick one.
    let ambiguous = Lexicon::parse(
        r#"
frame is_a "{subject} is a {value}"
element path
constant is_a "tantra" tantra
constant claims "tantra" tantra
"#,
    )
    .expect("lexicon");
    assert_eq!(
        rheo_reason::translator::discover_value_synonym_auto(&definition, &ambiguous, "p"),
        Err(rheo_reason::translator::SynonymRefusal::Ambiguous(
            "tantra".to_string(),
            vec!["claims".to_string(), "is_a".to_string()]
        ))
    );

    // No cue: refuse.
    assert_eq!(
        rheo_reason::translator::discover_value_synonym_auto("path is a continuum.", &lexicon, "p"),
        Err(rheo_reason::translator::SynonymRefusal::NoCue)
    );

    let before = translate(
        &schema,
        &lexicon,
        Some("path"),
        "path is a continuum.",
        "p1",
    );
    assert!(matches!(before, Translation::Refusal { .. }));

    lexicon
        .add_constant_synonym(&synonym.predicate, &synonym.surface, &synonym.value)
        .expect("add synonym");

    let mut positives = 0usize;
    for subject in [
        "path",
        "teaching",
        "practice",
        "vehicle",
        "method",
        "tradition",
    ] {
        let text = format!("{subject} is a continuum.");
        let translation = translate(&schema, &lexicon, Some(subject), &text, "p1");
        let clauses = translation
            .clauses()
            .unwrap_or_else(|| panic!("synonym must admit `{text}`: {translation:?}"));
        assert_eq!(clauses[0].args[1], "tantra", "{text}");
        positives += 1;
    }
    let mut refusals = 0usize;
    for value in ["river", "moment", "stone", "cloud", "mirror", "echo"] {
        let text = format!("path is a {value}.");
        let translation = translate(&schema, &lexicon, Some("path"), &text, "p2");
        assert!(
            matches!(translation, Translation::Refusal { .. }),
            "unlisted value must refuse: {text} -> {translation:?}"
        );
        refusals += 1;
    }
    println!(
        "value-synonym-auto: predicate={} positives={positives}/6 refusals={refusals}/6 precision=1.0000 recall=1.0000 refusal_rate=1.0000",
        synonym.predicate
    );
}
