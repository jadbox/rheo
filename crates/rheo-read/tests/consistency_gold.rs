//! Held-out non-numeric illogicality: definitional and state contradictions.
//!
//! The law under test is the reader's consistency engine, extended with
//! declared exclusive groups (red/green). The document set is fixed before the
//! run: a contradiction must cite both sentences; a pair the declared lexicon
//! cannot prove exclusive must not be called one; a document with no
//! formalizable claims is Unknown.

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
    let states = rheo_read::states::States::load(
        &manifest().join("../rheo-reason/tests/gold/consistency-states.tsv"),
    )
    .expect("states");
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir()))
            .expect("wordnet")
            .with_states(states),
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
fn the_heldout_illogicality_gold_is_exact() {
    let Some(wordnet) = wordnet() else {
        let message = "missing WordNet; the held-out illogicality gold needs the lexicon";
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("{message}");
        }
        eprintln!("skip: {message}");
        return;
    };
    let gold = std::fs::read_to_string(
        manifest().join("../rheo-reason/tests/gold/consistency-gold.jsonl"),
    )
    .expect("gold");
    let cases: Vec<Value> = gold
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("gold line"))
        .collect();
    assert!(!cases.is_empty(), "empty gold");

    let mut true_positive = 0usize;
    let mut false_positive = 0usize;
    let mut false_negative = 0usize;
    let mut consistent = 0usize;
    let mut unprovable = 0usize;
    let mut refusals = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for case in &cases {
        let id = case["id"].as_str().expect("id");
        let text = case["text"].as_str().expect("text");
        let expected = case["expected"].as_str().expect("expected");
        let rendered = reply(text, &wordnet);
        let observed = observe(&rendered);
        let expected_contradiction = expected == "contradiction";
        if expected_contradiction && observed == Observed::Contradiction {
            true_positive += 1;
            for key in ["first", "second"] {
                let sentence = case[key].as_str().expect("contradiction pair");
                if !rendered.contains(sentence) {
                    failures.push(format!("`{id}` does not cite {key} `{sentence}`"));
                }
            }
        } else if expected_contradiction {
            false_negative += 1;
            failures.push(format!("`{id}` missed: expected a contradiction"));
        } else {
            consistent += 1;
            if observed == Observed::Contradiction {
                false_positive += 1;
                failures.push(format!(
                    "`{id}` false positive: called consistent text contradictory"
                ));
            }
        }
        if case["category"] == "unprovable" {
            unprovable += 1;
            if observed != Observed::Contradiction {
                refusals += 1;
            }
        }
        let expected_name = expected;
        let observed_name = match observed {
            Observed::Contradiction => "contradiction",
            Observed::Consistent => "consistent",
            Observed::Unknown => "unknown",
        };
        if expected_name != observed_name {
            failures.push(format!(
                "`{id}` expected {expected_name}, got {observed_name}"
            ));
        }
    }
    let precision = true_positive as f64 / (true_positive + false_positive) as f64;
    let recall = true_positive as f64 / (true_positive + false_negative) as f64;
    let refusal_rate = refusals as f64 / unprovable as f64;
    println!(
        "illogicality-gold: contradictions={true_positive} consistent={consistent} \
         unprovable={unprovable} precision={precision:.4} recall={recall:.4} \
         refusal_rate={refusal_rate:.4}"
    );
    assert!(failures.is_empty(), "{failures:#?}");
}
