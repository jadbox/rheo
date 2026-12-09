//! Module net (P8.00): the level above the operation graph.
//!
//! The guide (README, whitepaper) speaks at module level; the graph speaks at
//! operation level. This census derives one functional summary per crate from
//! the graph — its operations, the guards they enforce, the refusals they
//! make — and scores every guide sentence that names that crate against the
//! summary by content-word overlap. It prints the ranked pairs for hand
//! labelling; nothing is wired and no verdict moves here.

use rheo_host::docdrift::{operation_graph, report};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const STOP: [&str; 24] = [
    "that", "this", "with", "from", "when", "then", "than", "into", "over", "also",
    "each", "their", "there", "these", "those", "which", "what", "have", "been", "does",
    "will", "must", "only", "same",
];

fn words(text: &str) -> BTreeSet<String> {
    text.to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| word.len() >= 4 && !STOP.contains(word))
        .map(str::to_string)
        .collect()
}

fn crate_of(file: &str) -> Option<String> {
    let mut parts = file.split('/');
    while let Some(part) = parts.next() {
        if part == "crates" {
            return parts.next().map(str::to_string);
        }
    }
    None
}

fn summary_of(ops: &[&rheo_host::docdrift::OperationNode]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for op in ops {
        if !op.name.is_empty() {
            out.push(op.name.clone());
        }
        for edge in op.guards.iter().chain(op.refusals.iter()) {
            if seen.insert(edge.detail.clone()) {
                out.push(edge.detail.clone());
            }
        }
    }
    out.join(" ")
}

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn module_net_trial_census() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let crates = repo.join("crates");
    let report = report(&crates);
    let graph = operation_graph(&report, &crates, &[]);
    let mut by_crate: BTreeMap<String, Vec<&rheo_host::docdrift::OperationNode>> =
        BTreeMap::new();
    for op in &graph.operations {
        if let Some(name) = crate_of(&op.file) {
            by_crate.entry(name).or_default().push(op);
        }
    }
    let summaries: BTreeMap<String, String> = by_crate
        .iter()
        .map(|(name, ops)| (name.clone(), summary_of(ops)))
        .collect();
    eprintln!(
        "MN-GRAPH crates={} operations={}",
        summaries.len(),
        graph.operations.len()
    );
    let guides: Vec<PathBuf> = ["README.md", "docs/whitepaper.md"]
        .iter()
        .map(|rel| repo.join(rel))
        .filter(|path| path.is_file())
        .collect();
    let mut rows: Vec<(f64, String, String, String)> = Vec::new();
    let mut naming = 0usize;
    let mut classes: BTreeMap<&'static str, usize> = BTreeMap::new();
    for guide in &guides {
        let Ok(text) = std::fs::read_to_string(guide) else {
            continue;
        };
        for sentence in rheo_reason::spec::spec_sentences(&text) {
            let lower = sentence.to_ascii_lowercase();
            for (crate_name, summary) in &summaries {
                let named = lower.contains(&format!("`{crate_name}`"))
                    || lower.contains(&format!("{crate_name} "));
                if !named {
                    continue;
                }
                naming += 1;
                let sentence_words = words(&sentence);
                if sentence_words.is_empty() {
                    continue;
                }
                let summary_words = words(summary);
                let hits: Vec<&String> = sentence_words
                    .iter()
                    .filter(|word| summary_words.contains(*word) && *word != crate_name)
                    .collect();
                if hits.is_empty() {
                    continue;
                }
                let score = hits.len() as f64 / sentence_words.len() as f64;
                let trimmed = sentence.trim_start();
                let is_table = trimmed.starts_with('|');
                let is_identity = lower.contains(&format!(" is `{crate_name}`"))
                    || lower.contains(&format!("`{crate_name}` is the"));
                let class = if is_table {
                    "table"
                } else if is_identity {
                    "identity"
                } else {
                    "capability"
                };
                *classes.entry(class).or_default() += 1;
                rows.push((
                    score,
                    crate_name.clone(),
                    sentence.trim().chars().take(150).collect(),
                    hits.iter().map(|w| w.as_str()).collect::<Vec<_>>().join(" "),
                ));
            }
        }
    }
    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    for (score, crate_name, sentence, hits) in rows.iter().take(40) {
        eprintln!("MN {score:.2} crate={crate_name} hits=[{hits}] sentence={sentence:?}");
    }
    let half = rows.iter().filter(|row| row.0 >= 0.5).count();
    eprintln!(
        "MN-TOTAL naming={naming} scored={} ge_half={half} classes={classes:?}",
        rows.len()
    );
    assert!(!summaries.is_empty(), "expected crate summaries");
}
