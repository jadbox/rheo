//! External fact-check pairs: VitaminC test split (claim, evidence, verdict).
//!
//! The sample is not committed. Download 200 REFUTES + 200 SUPPORTS into a
//! local JSONL and set `RHEO_VITAMINC`, or place it at
//! `$RHEO_DATA/vitaminc-sample.jsonl`. The test skips when it is absent.
//! Run explicitly:
//! `RHEO_VITAMINC=... cargo test -p rheo-read --test vitaminc_auto -- --ignored --nocapture`

use rheo_read::query::consistency::measurement_view;
use rheo_read::{graph, index, query, wordnet::WordNet};
use serde_json::Value;
use std::path::PathBuf;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn corpus_path() -> Option<PathBuf> {
    let path = std::env::var_os("RHEO_VITAMINC")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("RHEO_DATA")
                .map(|root| PathBuf::from(root).join("vitaminc-sample.jsonl"))
        })?;
    path.is_file().then_some(path)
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
#[ignore = "external corpus measurement; run explicitly"]
fn vitaminc_claims_are_measured() {
    let Some(path) = corpus_path() else {
        eprintln!("skip: no VitaminC sample; set RHEO_VITAMINC or RHEO_DATA");
        return;
    };
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let text = std::fs::read_to_string(&path).expect("vitaminc");
    let rows: Vec<Value> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("row"))
        .collect();
    let (mut refutes, mut found, mut supports, mut false_positives, mut refused) = (0, 0, 0, 0, 0);
    let mut classes: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    let mut examples: std::collections::BTreeMap<&str, Vec<String>> =
        std::collections::BTreeMap::new();
    for row in &rows {
        let label = row["label"].as_str().expect("label");
        let claim = row["claim"].as_str().expect("claim");
        let evidence = row["evidence"].as_str().expect("evidence");
        let document = format!("=== page 1 ===\n{evidence}\n{claim}\n");
        let index = index::build(&document, None);
        let graph = graph::build(&document, &index, &wordnet);
        let reply = query::reply_with_text(
            "is this document logical?",
            &index,
            &graph,
            &wordnet,
            None,
            Some(&document),
        )
        .expect("reply")
        .to_string();
        let observed = observe(&reply);
        if label == "REFUTES" {
            refutes += 1;
            if observed == Observed::Contradiction {
                found += 1;
                println!(
                    "FOUND claim={claim:?} evidence={evidence:?} reply={}",
                    reply.lines().next().unwrap_or("")
                );
            } else {
                if observed == Observed::Unknown {
                    refused += 1;
                }
                let claim_view = measurement_view(claim, &wordnet);
                let evidence_view = measurement_view(evidence, &wordnet);
                let document_view = measurement_view(&document, &wordnet);
                let mut claim_keys = std::collections::BTreeSet::new();
                let mut evidence_keys = std::collections::BTreeSet::new();
                for key in &document_view.keys {
                    let pair = (key.entity.as_str(), key.property.as_str());
                    if claim.contains(&key.sentence) {
                        claim_keys.insert(pair);
                    }
                    if evidence.contains(&key.sentence) {
                        evidence_keys.insert(pair);
                    }
                }
                let shared = !claim_keys.is_disjoint(&evidence_keys);
                let numeric = claim.chars().any(|ch| ch.is_ascii_digit())
                    && evidence.chars().any(|ch| ch.is_ascii_digit());
                let class = if !numeric {
                    "non-numeric"
                } else if document_view.topic.is_none() && !shared {
                    "numeric-no-topic"
                } else if !shared {
                    "numeric-no-shared-key"
                } else {
                    "numeric-shared-key"
                };
                *classes.entry(class).or_default() += 1;
                let bucket = examples.entry(class).or_default();
                if bucket.len() < 2 {
                    bucket.push(format!("{claim} || {evidence}"));
                }
                if class == "numeric-no-shared-key" {
                    let claim_entities: std::collections::BTreeSet<&str> =
                        claim_keys.iter().map(|(entity, _)| *entity).collect();
                    let evidence_entities: std::collections::BTreeSet<&str> =
                        evidence_keys.iter().map(|(entity, _)| *entity).collect();
                    let sub = if claim_keys.is_empty() || evidence_keys.is_empty() {
                        "no-measurement"
                    } else if claim_entities.is_disjoint(&evidence_entities) {
                        "entity-mismatch"
                    } else {
                        "property-mismatch"
                    };
                    *classes.entry(sub).or_default() += 1;
                    let bucket = examples.entry(sub).or_default();
                    if bucket.len() < 4 {
                        bucket.push(format!("{claim} || {evidence}"));
                    }
                }
                if claim_view.sentences > 1 || evidence_view.sentences > 1 {
                    *classes.entry("multi-sentence-flag").or_default() += 1;
                }
                if std::env::var_os("RHEO_VITAMINC_ALL").is_some() {
                    println!("miss\t{class}\t{claim}\t{evidence}");
                }
            }
        } else if label == "SUPPORTS" {
            supports += 1;
            if observed == Observed::Contradiction {
                false_positives += 1;
                println!(
                    "FALSE POSITIVE claim={claim:?} evidence={evidence:?} detail={}",
                    reply
                        .lines()
                        .filter(|line| line.trim_start().starts_with("- ["))
                        .take(3)
                        .collect::<Vec<_>>()
                        .join(" | ")
                );
            }
        }
    }
    let precision = found as f64 / (found + false_positives).max(1) as f64;
    let recall = found as f64 / refutes.max(1) as f64;
    let refusal = refused as f64 / refutes.max(1) as f64;
    println!(
        "vitaminc: refutes={refutes} found={found} supports={supports} false_positives={false_positives} refused={refused} precision={precision:.4} recall={recall:.4} refusal_rate={refusal:.4}"
    );
    for (class, count) in &classes {
        println!("miss-class: {class} count={count}");
        if let Some(items) = examples.get(class) {
            for example in items {
                println!("  example: {example:?}");
            }
        }
    }
}
