//! A judgment gold: the reader judges attested claims, or abstains.
//!
//! The questions and expected verdicts are authored from the text, not from the
//! reader: a positive/negative pair is `no`; a consistent pair is `yes`; a
//! document with no formalizable claim is `unknown`. A verdict that prints
//! rows when it is not `no` is a false answer.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query;
use rheo_read::wordnet::WordNet;
use std::path::{Path, PathBuf};

const CONTRADICTION: &str = "=== page 1 ===\nThe door is open.\nThe door is not open.\n";
const CONSISTENT: &str = "=== page 1 ===\nThe door is open.\nThe sky is blue.\n";
const NO_CLAIMS: &str = "=== page 1 ===\nContents\n1. Introduction\n2. Methods\n";

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

fn answer(text: &str, question: &str, wordnet: &WordNet) -> String {
    let index = index::build(text, None);
    let graph = graph::build(text, &index, wordnet);
    query::reply_with_text(question, &index, &graph, wordnet, None, Some(text))
        .map(|reply| reply.to_string())
        .unwrap_or_else(|reason| format!("refused: {reason}"))
}

/// The verdict line, independent of the echoed question and the citations.
fn verdict(text: &str) -> Option<&str> {
    text.lines().map(str::trim_start).find_map(|line| {
        ["yes", "no", "unknown", "none"]
            .into_iter()
            .find(|word| line.starts_with(&format!("{word}:")))
    })
}

#[test]
fn a_judgment_is_not_a_lookup() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_ask(&dir, None).expect("wordnet");

    let contradictory = answer(CONTRADICTION, "is this document logical?", &wordnet);
    assert_eq!(
        verdict(&contradictory),
        Some("no"),
        "a positive/negative pair is `no`:\n{contradictory}"
    );
    assert!(
        contradictory.contains("not open"),
        "the contradiction cites the claim:\n{contradictory}"
    );

    let consistent = answer(CONSISTENT, "is this document logical?", &wordnet);
    assert_eq!(
        verdict(&consistent),
        Some("yes"),
        "distinct states are not a contradiction:\n{consistent}"
    );

    let silent = answer(NO_CLAIMS, "is this document logical?", &wordnet);
    assert_eq!(
        verdict(&silent),
        Some("unknown"),
        "no formalizable claim is `unknown`, not `logical`:\n{silent}"
    );
}
