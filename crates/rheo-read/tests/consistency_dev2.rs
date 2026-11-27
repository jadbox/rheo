//! Scope/quality development set for the consistency guard. Unlike the frozen
//! holdout, this file may be tuned on; the fresh holdout is separate.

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
fn the_scope_and_quality_dev_set_is_exact() {
    let Some(wordnet) = wordnet() else {
        let message = "missing WordNet; the scope dev set needs the lexicon";
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("{message}");
        }
        eprintln!("skip: {message}");
        return;
    };
    let gold =
        std::fs::read_to_string(manifest().join("../rheo-reason/tests/gold/consistency-claims-dev2.jsonl"))
            .expect("dev2");
    let cases: Vec<Value> = gold
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("dev2 line"))
        .collect();
    let mut failures = Vec::new();
    for case in &cases {
        let id = case["id"].as_str().expect("id");
        let expected = match case["expected"].as_str().expect("expected") {
            "contradiction" => Observed::Contradiction,
            "consistent" => Observed::Consistent,
            _ => Observed::Unknown,
        };
        let observed = observe(&reply(case["text"].as_str().expect("text"), &wordnet));
        println!("dev2: {id} expected={expected:?} observed={observed:?}");
        if observed != expected {
            failures.push(format!(
                "{id}: expected {expected:?}, observed {observed:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
