//! External extractor gold: The Go Programming Language, Chapter 2 (pp. 46-49).
//!
//! Gates `graph::build` admitted claims (`claims.tsv`) on recall and precision
//! against `experiments/extractor-gold/go-ch2.tsv` (authored before running the
//! extractor). Skips when the local book text or WordNet is absent.
#![cfg(feature = "derived-gold")]

use rheo_read::graph;
use rheo_read::index;
use rheo_read::reader::pages;
use rheo_read::wordnet::WordNet;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

struct GoldRow {
    page: usize,
    quote_norm: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn go_text() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RHEO_GO_TEXT") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    let mut candidates = Vec::new();
    if let Some(data) = std::env::var_os("RHEO_DATA") {
        candidates.push(PathBuf::from(data).join("go/the-go-programming-language.txt"));
    }
    candidates.push(root().join("corpora/text/the-go-programming-language.txt"));
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(
            PathBuf::from(home)
                .join(".cache/rheo-llm/The_Go_Programming_Language-2140ecb688638efe.txt"),
        );
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn norm(text: &str) -> String {
    let lower = text
        .to_lowercase()
        .replace(['\u{2019}', '\u{2018}'], "'")
        .replace(['\u{201c}', '\u{201d}'], "\"");
    let mut out = String::with_capacity(lower.len());
    let mut space = true;
    for ch in lower.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            space = false;
        } else if !space {
            out.push(' ');
            space = true;
        }
    }
    out.trim().to_string()
}

fn load_gold(path: &Path) -> Vec<GoldRow> {
    let text = fs::read_to_string(path).expect("go-ch2.tsv");
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert!(fields.len() >= 6, "expected 6 columns: {line}");
            GoldRow {
                page: fields[0].parse().expect("page"),
                quote_norm: norm(fields[5]),
            }
        })
        .collect()
}

#[test]
fn go_ch2_claim_recall_and_precision_gate() {
    let wordnet_dir = root().join("training/lexicons/wordnet-3.1/dict");
    if !wordnet_dir.is_dir() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let Some(text_path) = go_text() else {
        eprintln!("skip: Go book text not found");
        return;
    };
    let gold = load_gold(&root().join("experiments/extractor-gold/go-ch2.tsv"));
    assert_eq!(gold.len(), 66);
    let min_page = gold.iter().map(|r| r.page).min().unwrap();
    let max_page = gold.iter().map(|r| r.page).max().unwrap();

    // Slice to the gold pages so the gate runs in under a second while keeping
    // the exact page numbers.
    let full = fs::read_to_string(&text_path).expect("read Go book");
    let mut slice = String::new();
    for page in pages(&full) {
        if page.number >= min_page && page.number <= max_page {
            if !slice.is_empty() {
                slice.push('\u{c}');
            }
            slice.push_str(&format!("=== page {} ===\n{}\n", page.number, page.text));
        }
    }

    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let idx = index::build(&slice, None);
    let report = graph::build(&slice, &idx, &wordnet);

    // A claim's identity is its clause; the sentence is the provenance parent.
    // A gold row is witnessed by a clause that contains it. When no clause
    // covers a sentence-spanning gold row, the parent sentence is the fallback
    // for recall, but it does not create a second witness. One clause is one
    // candidate: two patterns over the same clause are one claim (rule 35), not
    // two, so the precision denominator is the distinct clause set.
    let mut seen_clauses = std::collections::BTreeSet::new();
    let candidates: Vec<(usize, String, String)> = report
        .claims
        .iter()
        .filter(|c| c.page >= min_page && c.page <= max_page)
        .filter_map(|c| {
            let clause = if c.clause.is_empty() {
                c.sentence.as_str()
            } else {
                c.clause.as_str()
            };
            let clause_norm = norm(clause);
            if !seen_clauses.insert((c.page, clause_norm.clone())) {
                return None;
            }
            Some((c.page, clause_norm, norm(&c.sentence)))
        })
        .collect();

    let mut matched = 0usize;
    let mut used = BTreeSet::new();
    for row in &gold {
        if let Some((i, _)) = candidates
            .iter()
            .enumerate()
            .find(|(_, (p, clause, _))| *p == row.page && clause.contains(&row.quote_norm))
        {
            matched += 1;
            used.insert(i);
        } else if candidates
            .iter()
            .any(|(p, _, sentence)| *p == row.page && sentence.contains(&row.quote_norm))
        {
            matched += 1;
        }
    }
    let precision = if candidates.is_empty() {
        0.0
    } else {
        used.len() as f64 / candidates.len() as f64
    };
    let recall = matched as f64 / gold.len() as f64;
    let f1 = if precision + recall > 0.0 {
        2.0 * precision * recall / (precision + recall)
    } else {
        0.0
    };
    println!(
        "go-ch2 claim gate: candidates={} P={}/{} ({:.0}%) R={}/{} ({:.0}%) F1={:.0}%",
        candidates.len(),
        used.len(),
        candidates.len(),
        100.0 * precision,
        matched,
        gold.len(),
        100.0 * recall,
        100.0 * f1
    );
    assert!(
        recall >= 0.50,
        "claim recall dropped below 50%: {matched}/{} ({:.1}%)",
        gold.len(),
        100.0 * recall
    );
    assert!(
        precision >= 0.70,
        "claim precision dropped below 70%: {}/{} ({:.1}%)",
        used.len(),
        candidates.len(),
        100.0 * precision
    );
}
