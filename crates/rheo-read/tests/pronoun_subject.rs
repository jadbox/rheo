use rheo_read::ops::{CompactOptions, SentenceClass, compact_prose};
use rheo_read::wordnet::WordNet;

fn wordnet() -> Option<WordNet> {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.exists() {
        return None;
    }
    WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).ok()
}

fn report(text: &str, wordnet: &WordNet) -> Vec<(SentenceClass, String, Option<String>)> {
    let opts = CompactOptions {
        chapter: None,
        pages: None,
        condense: false,
        core: false,
        span_cut: false,
    };
    compact_prose(text, wordnet, None, opts)
        .expect("compact")
        .sentences
        .into_iter()
        .map(|row| {
            (
                row.class,
                row.reason,
                row.cause.map(|cause| format!("{cause:?}")),
            )
        })
        .collect()
}

#[test]
fn a_pronoun_subject_is_an_essential_state() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    // `it is raining` was refused because `it` is a stopword; a pronoun heads
    // its own subject phrase, so the copula state is admitted.
    let rows = report("It is raining.\n", &wordnet);
    assert!(
        rows.iter()
            .any(|(class, reason, _)| *class == SentenceClass::Essential
                && reason == "claim:state"),
        "{rows:?}"
    );
    // A pronoun is a subject, not a term: it never defines one.
    let rows = report("It is a cat.\n", &wordnet);
    assert!(
        rows.iter()
            .all(|(_, reason, _)| reason != "claim:definition"),
        "{rows:?}"
    );
}

#[test]
fn a_demonstrative_that_is_a_subject() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    // `That is green` is a demonstrative subject, not the relative/complement
    // lead; `which` stays interrogative and is refused.
    let rows = report("That is green.\n", &wordnet);
    assert!(
        rows.iter()
            .any(|(class, reason, _)| *class == SentenceClass::Essential
                && reason == "claim:property"),
        "{rows:?}"
    );
    let rows = report("Which is green.\n", &wordnet);
    assert!(
        rows.iter()
            .all(|(class, _, _)| *class != SentenceClass::Essential),
        "{rows:?}"
    );
}

#[test]
fn a_negated_pronoun_subject_is_a_visible_negative_candidate() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    // A negative claim is a visible candidate (rule 37), never an unparsed
    // parse miss: the pronoun subject is what made it unparsed.
    let rows = report("It is not raining.\n", &wordnet);
    assert!(
        rows.iter()
            .any(|(class, reason, cause)| *class == SentenceClass::Candidate
                && reason == "candidate:claim_negative"
                && cause.as_deref() == Some("ClaimNegative")),
        "{rows:?}"
    );
}
