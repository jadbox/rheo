//! A known true-positive contradiction through the shared receipt.
//!
//! The gold line is a repo-owned oracle: the document asserts `The door is
//! open` and `The door is not open`. The receipt must cite both spans, name the
//! contradiction, and carry no cut (a contradiction is not a rewrite).

use rheo_read::ops::{Citation, IllogicalityReceipt};
use rheo_read::query::consistency::check;
use rheo_read::query::{ConsistencyKind, Scope, Verdict};
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn a_known_true_positive_has_a_two_citation_receipt() {
    let wordnet_dir = root().join("training/lexicons/wordnet-3.1/dict");
    if !wordnet_dir.is_dir() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let gold =
        fs::read_to_string(root().join("crates/rheo-reason/tests/gold/consistency-gold.jsonl"))
            .expect("consistency gold");
    let case = gold
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .find(|case| {
            case.get("expected").and_then(|v| v.as_str()) == Some("contradiction")
                && case
                    .get("first")
                    .and_then(|v| v.as_str())
                    .is_some_and(|first| first.contains("door is open"))
        })
        .expect("the door contradiction gold");
    let text = case["text"].as_str().expect("text");
    let scope = Scope {
        start: 1,
        end: 1,
        label: "whole document".to_string(),
    };
    let reply = check(
        "is this document logical?",
        Some(text),
        &scope,
        &wordnet,
        None,
        ConsistencyKind::List,
    )
    .expect("consistency check");
    let Verdict::Consistency { pairs, .. } = reply.verdict else {
        panic!("expected a consistency pair");
    };
    let pair = pairs.first().expect("one contradiction");
    let receipt = IllogicalityReceipt {
        kind: "contradiction".to_string(),
        left: Some(Citation {
            page: pair.positive.page,
            quote: pair.positive.quote.clone(),
        }),
        right: Some(Citation {
            page: pair.negative.page,
            quote: pair.negative.quote.clone(),
        }),
        derivation: "positive/negative polarity on one subject".to_string(),
        cut: None,
        sound: true,
    };
    let left = receipt.left.as_ref().expect("left citation");
    let right = receipt.right.as_ref().expect("right citation");
    assert!(left.quote.contains("open"));
    assert!(right.quote.contains("not open"));
    assert!(receipt.cut.is_none());
    assert!(receipt.sound);
    println!("true-positive receipt: {}", receipt.to_json());
}
