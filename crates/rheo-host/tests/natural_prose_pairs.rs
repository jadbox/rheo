//! The natural-prose wall's labelled sample (2026-12-08).
//!
//! Prints doc-condition / body-predicate pairs for hand-labelling: is the
//! doc's condition the *same proposition* as the body's predicate (allowing
//! paraphrase), or a genuinely different proposition? Nothing is wired: the
//! labels measure what any future reader must beat.

use rheo_host::docdrift::report;
use std::collections::BTreeMap;

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn natural_prose_pairs() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let drift = report(&root);
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    let dict = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet required");
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let mut printed = 0usize;
    for doc in drift.candidate_docs() {
        if printed >= 30 {
            break;
        }
        let Some((file, line)) = doc.cite.rsplit_once(':') else {
            continue;
        };
        let resolved = root
            .join(file.trim_start_matches("./crates/"))
            .canonicalize()
            .unwrap_or_else(|_| root.join(file.trim_start_matches("./crates/")));
        let text = texts
            .entry(resolved.clone())
            .or_insert_with(|| std::fs::read_to_string(&resolved).unwrap_or_default())
            .clone();
        let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
            .into_iter()
            .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
        else {
            continue;
        };
        let flat = located.doc.replace('\n', " ");
        let Some(condition) = rheo_reason::spec::spec_sentences(&flat)
            .iter()
            .find_map(|sentence| {
                rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                    .map(|ext| ext.condition)
            })
        else {
            continue;
        };
        let Some((body_pred, _)) = rheo_reason::contract::returned_predicate(&text, &located.name)
        else {
            continue;
        };
        printed += 1;
        eprintln!(
            "PAIR {printed:02} {}:{line} fn={} cond={:?} body={:?}",
            file.rsplit('/').next().unwrap_or(file),
            located.name,
            condition.chars().take(90).collect::<String>(),
            body_pred.chars().take(90).collect::<String>()
        );
    }
    eprintln!("PAIR-TOTAL {printed}");
    assert!(printed > 0, "expected condition/body pairs");
}

/// Hand labels for the 30 pairs above (2026-12-08): `true` when the doc
/// condition and the body predicate state the *same proposition*, allowing
/// paraphrase; `false` when they are genuinely different propositions.
const EQUIVALENT: [bool; 30] = [
    false, false, true, false, false, false, false, false, false, true, false, false, true, true,
    false, false, false, false, false, false, false, false, false, false, false, false, true, true,
    false, true,
];

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn comparator_against_the_labels() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let drift = report(&root);
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    let dict = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    let wordnet = rheo_read::wordnet::WordNet::load(&dict).expect("wordnet");
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let (mut index, mut tp, mut fp, mut fn_, mut tn) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for doc in drift.candidate_docs() {
        if index >= 30 {
            break;
        }
        let Some((file, line)) = doc.cite.rsplit_once(':') else {
            continue;
        };
        let resolved = root
            .join(file.trim_start_matches("./crates/"))
            .canonicalize()
            .unwrap_or_else(|_| root.join(file.trim_start_matches("./crates/")));
        let text = texts
            .entry(resolved.clone())
            .or_insert_with(|| std::fs::read_to_string(&resolved).unwrap_or_default())
            .clone();
        let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
            .into_iter()
            .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
        else {
            continue;
        };
        let flat = located.doc.replace('\n', " ");
        let Some(condition) = rheo_reason::spec::spec_sentences(&flat)
            .iter()
            .find_map(|sentence| {
                rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                    .map(|ext| ext.condition)
            })
        else {
            continue;
        };
        let Some((body_pred, _)) = rheo_reason::contract::returned_predicate(&text, &located.name)
        else {
            continue;
        };
        let agrees = matches!(
            rheo_reason::contract::compare_predicates(&condition, &body_pred, &is_verb),
            rheo_reason::contract::PredicateComparison::Agree
        );
        let truth = EQUIVALENT[index];
        match (agrees, truth) {
            (true, true) => tp += 1,
            (true, false) => fp += 1,
            (false, true) => fn_ += 1,
            (false, false) => tn += 1,
        }
        index += 1;
    }
    eprintln!(
        "NPLABEL pairs={index} equivalent={} agrees={} tp={tp} fp={fp} fn={fn_} tn={tn}",
        EQUIVALENT.iter().filter(|value| **value).count(),
        tp + fp
    );
    assert_eq!(index, 30, "the labelled sample must be the same 30 pairs");
}
