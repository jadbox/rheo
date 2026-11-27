//! A held-out two-source set: real corrections the engine was not developed
//! against. Run explicitly; never tune on this file.
//!
//! `cargo test -p rheo-read --test consistency_holdout -- --ignored --nocapture`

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
#[ignore = "holdout: measure once, never tune on it"]
fn the_holdout_two_source_pairs_are_measured() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: missing WordNet");
        return;
    };
    let gold = std::fs::read_to_string(
        manifest().join("../rheo-reason/tests/gold/consistency-claims-holdout.jsonl"),
    )
    .expect("holdout");
    let cases: Vec<Value> = gold
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("holdout line"))
        .collect();
    let (mut positives, mut missed, mut false_positives, mut consistent) = (0, 0, 0, 0);
    let (mut refusals, mut unprovable) = (0, 0);
    for case in &cases {
        let id = case["id"].as_str().expect("id");
        let expected = case["expected"].as_str().expect("expected");
        let observed = observe(&reply(case["text"].as_str().expect("text"), &wordnet));
        println!("holdout: {id} expected={expected} observed={observed:?}");
        if expected == "contradiction" {
            if observed == Observed::Contradiction {
                positives += 1;
            } else {
                missed += 1;
            }
        } else if expected == "unknown" {
            unprovable += 1;
            if observed != Observed::Contradiction {
                refusals += 1;
            }
        } else {
            consistent += 1;
            if observed == Observed::Contradiction {
                false_positives += 1;
            }
        }
    }
    let precision = positives as f64 / (positives + false_positives) as f64;
    let recall = positives as f64 / (positives + missed) as f64;
    let refusal_rate = refusals as f64 / unprovable.max(1) as f64;
    println!(
        "illogicality-holdout: positives={positives} missed={missed} \
         consistent={consistent} false_positives={false_positives} \
         unprovable={unprovable} refusals={refusals} precision={precision:.4} \
         recall={recall:.4} refusal_rate={refusal_rate:.4}"
    );
    // This is a measurement, not a gate: it was run once on 2026-11-26 with
    // precision 0.60, recall 0.25, refusal 0.33. Any change that tunes on
    // these cases retires the file; a fresh set must take its place.
    assert_eq!(cases.len(), 20, "holdout cases changed");
}
