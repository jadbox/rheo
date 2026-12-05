//! Natural-prose illogicality: passages from the HTML5 reference plus a few
//! explicit complements. The corpus itself is consistent, so the positives are
//! derived by negating or scoping a verbatim sentence; every case records the
//! source line. This separates what the engine can read from what a book
//! happens to say.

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

fn cases() -> Vec<Value> {
    std::fs::read_to_string(manifest().join("../rheo-reason/tests/gold/consistency-natural.jsonl"))
        .expect("natural gold")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("gold line"))
        .collect()
}

#[test]
fn the_natural_prose_gold_is_exact() {
    let Some(wordnet) = wordnet() else {
        let message = "missing WordNet; the natural-prose gold needs the lexicon";
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("{message}");
        }
        eprintln!("skip: {message}");
        return;
    };
    let mut true_positive = 0usize;
    let mut false_positive = 0usize;
    let mut false_negative = 0usize;
    let mut consistent = 0usize;
    let mut unprovable = 0usize;
    let mut refusals = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for case in &cases() {
        let id = case["id"].as_str().expect("id");
        let text = case["text"].as_str().expect("text");
        let expected = case["expected"].as_str().expect("expected");
        let rendered = reply(text, &wordnet);
        let observed = observe(&rendered);
        if expected == "contradiction" {
            if observed == Observed::Contradiction {
                true_positive += 1;
                for key in ["first", "second"] {
                    let sentence = case[key].as_str().expect("pair");
                    if !rendered.contains(sentence) {
                        failures.push(format!("`{id}` does not cite {key} `{sentence}`"));
                    }
                }
            } else {
                false_negative += 1;
                failures.push(format!("`{id}` missed a contradiction"));
            }
        } else {
            consistent += 1;
            if observed == Observed::Contradiction {
                false_positive += 1;
                failures.push(format!("`{id}` called a non-contradiction contradictory"));
            }
        }
        if case["category"] == "unprovable" {
            unprovable += 1;
            if observed != Observed::Contradiction {
                refusals += 1;
            }
        }
    }
    let precision = true_positive as f64 / (true_positive + false_positive) as f64;
    let recall = true_positive as f64 / (true_positive + false_negative) as f64;
    let refusal_rate = refusals as f64 / unprovable as f64;
    println!(
        "illogicality-natural: positives={true_positive} non-negatives={consistent} \
         unprovable={unprovable} precision={precision:.4} recall={recall:.4} \
         refusal_rate={refusal_rate:.4}"
    );
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn the_whole_html5_book_has_no_false_contradiction() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = manifest().join("../../corpora/text/html5-pocket-reference.txt");
    let Ok(text) = std::fs::read_to_string(&path) else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing {}", path.display());
        }
        eprintln!("skip: HTML5 text not present");
        return;
    };
    let rendered = reply(&text, &wordnet);
    assert!(
        rendered
            .lines()
            .any(|line| line.starts_with("yes: no explicit contradiction")),
        "{}",
        rendered.lines().take(8).collect::<Vec<_>>().join("\n")
    );
    let claims = rendered
        .lines()
        .find(|line| line.starts_with("yes: no explicit contradiction in "))
        .and_then(|line| {
            line.trim_start_matches("yes: no explicit contradiction in ")
                .split_whitespace()
                .next()
                .and_then(|count| count.parse::<usize>().ok())
        })
        .unwrap_or(0);
    println!("illogicality-natural-book: claims={claims} contradictions=0");
    assert!(claims > 100, "only {claims} attested claims");
}

#[test]
fn a_conclusion_is_not_an_asserted_fact() {
    let Some(wordnet) = wordnet() else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing WordNet");
        }
        return;
    };
    // The conclusion of an argument is what is to be derived, not a premise.
    let text = "The door is open.\n∴ The door is not open.\n";
    let rendered = reply(text, &wordnet);
    assert_eq!(observe(&rendered), Observed::Consistent, "{rendered}");
}
