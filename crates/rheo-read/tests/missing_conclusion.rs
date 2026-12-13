//! The prose half: a conclusion the premises entail but the text does not
//! state. The engine must (1) derive it with a two-premise proof, and (2)
//! accept an inserted sentence only when it is derivable — a wrong insertion
//! is never entailed and never cut.
//!
//! The synthetic documents live in `tmpagent/prose-gap/`; the strings are
//! inline so the gate needs no corpus.

use rheo_read::ops::{CompactOptions, SentenceClass, closure_answer, compact_prose};
use rheo_read::wordnet::WordNet;

fn wordnet() -> Option<WordNet> {
    let dir = std::env::var_os("RHEO_LEXICONS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("training/lexicons"));
    let path = dir.join("wordnet-3.1");
    let path = if path.join("index.noun").is_file() {
        path
    } else if path.join("dict").join("index.noun").is_file() {
        path.join("dict")
    } else {
        eprintln!("no wordnet at {}; skipping", path.display());
        return None;
    };
    Some(WordNet::load_cached(&path, None).expect("wordnet"))
}

const PREMISES: &str = "A dog is a mammal.\nA mammal is an animal.\n";

fn compact(text: &str, wordnet: &WordNet) -> rheo_read::ops::CompactReport {
    compact_prose(text, wordnet, None, CompactOptions::default()).expect("compact")
}

/// The unstated conclusion is derived: the closure names `dog -> animal via
/// mammal`, and `closure_answer` returns the two-premise proof.
#[test]
fn an_unstated_conclusion_is_derived_with_its_middle() {
    let Some(wordnet) = wordnet() else { return };
    let report = compact(PREMISES, &wordnet);
    assert_eq!(report.closure.direct, 2, "{:?}", report.closure);
    assert!(
        report
            .closure
            .pairs
            .iter()
            .any(|pair| pair.contains("animal via mammal")),
        "the closure must derive the unstated link: {:?}",
        report.closure.pairs
    );
    let answer = closure_answer(&report, &wordnet, "dog", "animal")
        .expect("the unstated conclusion is provable");
    assert!(answer.contains("mammal"), "{answer}");
    assert_eq!(report.entailed_count, 0, "nothing stated is entailed yet");
}

/// Inserting the derived sentence is accepted: it is cut as entailed, with its
/// derivation, and the render stays sound.
#[test]
fn the_derived_conclusion_is_accepted_as_entailed() {
    let Some(wordnet) = wordnet() else { return };
    let stated = format!("{PREMISES}A dog is an animal.\n");
    let report = compact(&stated, &wordnet);
    assert!(
        report.entailed_count >= 1,
        "the stated conclusion must be entailed: {report:?}"
    );
    assert!(
        report
            .cuts
            .iter()
            .any(|cut| cut.class == SentenceClass::Entailed),
        "the stated conclusion is cut as entailed"
    );
    assert!(report.invariance.sound, "{:?}", report.invariance);
}

/// The oracle: a wrong insertion is not derivable, never entailed, never cut.
#[test]
fn a_wrong_insertion_is_refused() {
    let Some(wordnet) = wordnet() else { return };
    let wrong = format!("{PREMISES}A dog is a reptile.\n");
    // The wrong link must not be derivable from the premises. Stating it is a
    // direct definition, which `closure_answer` names as `(stated)`; that is
    // not an entailment and must not be counted as one.
    let premises = compact(PREMISES, &wordnet);
    assert!(
        closure_answer(&premises, &wordnet, "dog", "reptile").is_none(),
        "a reptile link must not be derivable from the premises"
    );
    let report = compact(&wrong, &wordnet);
    if let Some(answer) = closure_answer(&report, &wordnet, "dog", "reptile") {
        assert!(answer.ends_with("(stated)"), "{answer}");
    }
    assert_eq!(
        report.entailed_count, 0,
        "the wrong sentence must not be entailed"
    );
    assert!(
        !report
            .cuts
            .iter()
            .any(|cut| cut.class == SentenceClass::Entailed),
        "the wrong sentence must not be cut"
    );
}
