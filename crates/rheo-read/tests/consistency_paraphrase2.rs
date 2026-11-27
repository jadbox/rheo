//! A larger corpus of verbatim corrections (52 positives, 10 qualified
//! near-misses), split by a stable hash. Run with --ignored; no tuning on the
//! held-out half.

use rheo_read::{graph, index, query, wordnet::WordNet};
use serde_json::Value;
use std::collections::BTreeMap;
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

fn observe(text: &str) -> &'static str {
    if text.lines().any(|line| line.starts_with("unknown:")) {
        "unknown"
    } else if text.lines().any(|line| line.starts_with("no: ")) {
        "contradiction"
    } else {
        "consistent"
    }
}

fn split(id: &str) -> &'static str {
    if id.bytes().map(|b| b as usize).sum::<usize>() % 2 == 0 {
        "dev"
    } else {
        "heldout"
    }
}

#[derive(Default)]
struct Stats {
    positives: usize,
    found: usize,
    missed: usize,
    near: usize,
    false_positives: usize,
}

#[test]
#[ignore = "corpus measurement: run explicitly; do not tune on the held-out half"]
fn the_second_paraphrase_corpus_is_measured() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: missing WordNet");
        return;
    };
    let gold = std::fs::read_to_string(
        manifest().join("../rheo-reason/tests/gold/consistency-claims-paraphrase2.jsonl"),
    )
    .expect("large corpus");
    let cases: Vec<Value> = gold
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("case"))
        .collect();
    let mut stats: BTreeMap<&str, Stats> = BTreeMap::new();
    for case in &cases {
        let id = case["id"].as_str().expect("id");
        let expected = case["expected"].as_str().expect("expected");
        let half = split(id);
        if std::env::var("RHEO_HALF").is_ok_and(|want| want != half) {
            continue;
        }
        let observed = observe(&reply(case["text"].as_str().expect("text"), &wordnet));
        let entry = stats.entry(half).or_default();
        if expected == "contradiction" {
            entry.positives += 1;
            if observed == "contradiction" {
                entry.found += 1;
            } else {
                entry.missed += 1;
            }
        } else {
            entry.near += 1;
            if observed == "contradiction" {
                entry.false_positives += 1;
            }
        }
        println!("case {half} {id} expected={expected} observed={observed}");
    }
    let mut total = Stats::default();
    for (half, s) in &stats {
        let precision = s.found as f64 / (s.found + s.false_positives).max(1) as f64;
        let recall = s.found as f64 / s.positives.max(1) as f64;
        println!(
            "large-corpus {half}: positives={} found={} missed={} near={} false_positives={} precision={precision:.4} recall={recall:.4}",
            s.positives, s.found, s.missed, s.near, s.false_positives,
        );
        total.positives += s.positives;
        total.found += s.found;
        total.missed += s.missed;
        total.near += s.near;
        total.false_positives += s.false_positives;
    }
    let precision = total.found as f64 / (total.found + total.false_positives).max(1) as f64;
    let recall = total.found as f64 / total.positives.max(1) as f64;
    println!(
        "large-corpus all: positives={} found={} missed={} near={} false_positives={} precision={precision:.4} recall={recall:.4}",
        total.positives, total.found, total.missed, total.near, total.false_positives,
    );
    assert_eq!(
        total.false_positives, 0,
        "a qualified near-miss was called a contradiction"
    );
}
