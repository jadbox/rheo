//! S3.2: a sentence's own "therefore" is a local derivation.

use rheo_read::ops::{CompactOptions, compact_prose};
use rheo_read::wordnet::WordNet;
use std::path::PathBuf;

fn wordnet() -> Option<WordNet> {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.is_dir() {
        return None;
    }
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).expect("wordnet"),
    )
}

#[test]
fn a_sentence_states_its_own_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let positive =
        "The super operands are implicitly borrowed and are therefore place expression contexts.";
    let report = compact_prose(positive, &wordnet, None, CompactOptions::default())
        .expect("the positive report");
    let edges: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "sentence-conclusion")
        .collect();
    assert_eq!(edges.len(), 1, "{edges:?}");
    assert!(edges[0].witness.contains("therefore"), "{edges:?}");

    // A conclusion on another sentence has no premise in its own sentence.
    let apart = "The values are red. The places are therefore blue.";
    let report =
        compact_prose(apart, &wordnet, None, CompactOptions::default()).expect("the apart report");
    assert!(
        report
            .entailments
            .iter()
            .all(|edge| edge.rule_id != "sentence-conclusion"),
        "{:?}",
        report.entailments
    );
}
