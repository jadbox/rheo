//! Genuine natural contradictions: two independent sources disagree.
//!
//! The positive is the widely repeated claim that the Great Wall is visible
//! from space; the negative is NASA's correction. The near-miss is a qualified
//! positive ("only under very favorable conditions") that must not be paired
//! with the unqualified negation. The unprovable case has no formalizable
//! claim. Both quotes are cited for the positive.

use rheo_read::{graph, index, query, wordnet::WordNet};
use serde_json::Value;
use std::path::PathBuf;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn wordnet() -> Option<WordNet> {
    let dir = manifest().join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.is_dir() {
        return None;
    }
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).expect("wordnet"),
    )
}

fn reply(text: &str, wordnet: &WordNet) -> String {
    let index = index::build(text, None);
    let graph = graph::build(text, &index, wordnet);
    query::reply_with_text(
        "is this document logical?",
        &index,
        &graph,
        wordnet,
        None,
        Some(text),
    )
    .expect("reply")
    .to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Observed {
    Contradiction,
    Consistent,
    Unknown,
}

fn observe(text: &str) -> Observed {
    if text.lines().any(|line| line.starts_with("unknown:")) {
        Observed::Unknown
    } else if text.lines().any(|line| line.starts_with("no: ")) {
        Observed::Contradiction
    } else {
        Observed::Consistent
    }
}

#[test]
fn the_two_source_gold_is_exact() {
    let Some(wordnet) = wordnet() else {
        let message = "missing WordNet; the two-source gold needs the lexicon";
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("{message}");
        }
        eprintln!("skip: {message}");
        return;
    };
    let gold =
        std::fs::read_to_string(manifest().join("../rheo-reason/tests/gold/consistency-claims-gold.jsonl"))
            .expect("gold");
    let cases: Vec<Value> = gold
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("gold line"))
        .collect();

    let mut positives = 0usize;
    let mut missed = 0usize;
    let mut non_negatives = 0usize;
    let mut false_positives = 0usize;
    let mut unprovable = 0usize;
    let mut refusals = 0usize;
    let mut known_gaps = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for case in &cases {
        let id = case["id"].as_str().expect("id");
        let text = case["text"].as_str().expect("text");
        let expected = case["expected"].as_str().expect("expected");
        let rendered = reply(text, &wordnet);
        let observed = observe(&rendered);
        if expected == "contradiction" {
            if case["known_gap"].as_bool().unwrap_or(false) {
                known_gaps += 1;
                assert_ne!(
                    observed,
                    Observed::Contradiction,
                    "`{id}` is no longer a gap; promote it to a positive"
                );
                continue;
            }
            if observed == Observed::Contradiction {
                positives += 1;
                for key in ["first", "second"] {
                    let sentence = case[key].as_str().expect("pair");
                    if !rendered.contains(sentence) {
                        failures.push(format!("`{id}` does not cite {key}"));
                    }
                }
            } else {
                missed += 1;
                failures.push(format!("`{id}` missed the contradiction"));
            }
        } else {
            non_negatives += 1;
            if observed == Observed::Contradiction {
                false_positives += 1;
                failures.push(format!("`{id}` false positive: {rendered}"));
            }
        }
        if case["category"] == "unprovable" {
            unprovable += 1;
            if observed != Observed::Contradiction {
                refusals += 1;
            }
        }
    }
    let precision = positives as f64 / (positives + false_positives) as f64;
    let recall = positives as f64 / (positives + missed) as f64;
    let refusal_rate = if unprovable == 0 {
        1.0
    } else {
        refusals as f64 / unprovable as f64
    };
    println!(
        "illogicality-claims: positives={positives} non-negatives={non_negatives} \
         unprovable={unprovable} known_gaps={known_gaps} precision={precision:.4} \
         recall={recall:.4} refusal_rate={refusal_rate:.4}"
    );
    assert!(failures.is_empty(), "{failures:#?}");
}
