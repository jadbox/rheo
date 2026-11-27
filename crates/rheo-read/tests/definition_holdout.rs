//! A blind definition gold on The Rust Programming Language: a third document,
//! different from the HTML5 Cookbook and Atiyoga, authored from the source
//! before the reader ran.
//!
//! This measures the baseline. The target is 0.90 exact (see `0089`); the test
//! enforces the soundness invariant now: a non-answer must not print rows, and
//! an answer must cite the expected page and defining fragment.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query::{self, Reply};
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

struct Prompt {
    document: String,
    question: String,
    status: String,
    page: usize,
    quote: String,
}

#[test]
fn definition_holdout_measures_baseline() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let gold_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../rheo-reason/tests/gold/definition-holdout.tsv");
    let gold = load_gold(&gold_path).expect("definition gold");
    let wordnet = WordNet::load_ask(&wordnet_dir, None).expect("wordnet");

    let mut by_document: std::collections::BTreeMap<&str, Vec<&Prompt>> =
        std::collections::BTreeMap::new();
    for row in &gold {
        by_document
            .entry(row.document.as_str())
            .or_default()
            .push(row);
    }

    let mut exact = 0usize;
    let mut false_answers = 0usize;
    let mut misses = Vec::new();
    for (document, rows) in &by_document {
        let Some(text) = load_document(document) else {
            eprintln!("skip: {document} not found");
            continue;
        };
        let report = index::build_filtered(&text, None, Some(&wordnet));
        let graph = graph::build(&text, &report, &wordnet);
        for row in rows {
            let reply = match query::reply_with_text(
                &row.question,
                &report,
                &graph,
                &wordnet,
                None,
                Some(&text),
            ) {
                Ok(reply) => reply,
                Err(message) => Reply::refused(&row.question, message),
            };
            let status = reply.verdict.status();
            let evidence = reply.rows();
            if row.status != "answer" && !evidence.is_empty() {
                false_answers += 1;
                misses.push(format!(
                    "{}: expected {}, got answer with {} rows",
                    row.question,
                    row.status,
                    evidence.len()
                ));
                continue;
            }
            if row.status != "answer" {
                if status != row.status {
                    misses.push(format!(
                        "{}: expected {}, got {}",
                        row.question, row.status, status
                    ));
                    continue;
                }
                exact += 1;
                continue;
            }
            if status != "answer" {
                misses.push(format!(
                    "{}: expected answer, got {} ({})",
                    row.question,
                    status,
                    reply.reason().unwrap_or("")
                ));
                continue;
            }
            let cited = evidence.iter().any(|evidence| {
                normalize(&evidence.quote).contains(&normalize(&row.quote))
                    && evidence.page == row.page
            });
            if !cited {
                let seen = evidence
                    .iter()
                    .map(|evidence| format!("p{}:{}", evidence.page, evidence.quote))
                    .collect::<Vec<_>>()
                    .join(" | ");
                misses.push(format!(
                    "{}: expected p{} {:?}, got {seen}",
                    row.question, row.page, row.quote
                ));
                continue;
            }
            exact += 1;
        }
    }
    let total = gold.len();
    println!(
        "definition holdout: rows={total} exact={exact} ({:.2}) target=0.90 false_answers={false_answers}",
        exact as f64 / total as f64
    );
    for miss in &misses {
        println!("  {miss}");
    }
    // The baseline is measured; the target is 0.90. Do not hide a wrong answer.
    assert_eq!(false_answers, 0, "a non-answer printed rows");
}

fn normalize(text: &str) -> String {
    // Source line-break hyphens, compounds, curly apostrophes, and PDF
    // ligatures are the same words as the authored quote.
    let mut folded = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '’' | '‘' => folded.push('\''),
            'ﬁ' => folded.push_str("fi"),
            'ﬀ' => folded.push_str("ff"),
            'ﬂ' => folded.push_str("fl"),
            '-' | '–' | '—' => {
                let next = chars.peek().copied();
                if next.is_some_and(char::is_whitespace) {
                    while let Some(next) = chars.peek() {
                        if !next.is_whitespace() {
                            break;
                        }
                        chars.next();
                    }
                } else {
                    folded.push(' ');
                }
            }
            _ => folded.push(ch),
        }
    }
    folded
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn load_document(document: &str) -> Option<String> {
    let path = if let Some(rest) = document.strip_prefix("~/") {
        PathBuf::from(std::env::var("HOME").ok()?).join(rest)
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(document)
    };
    fs::read_to_string(path).ok()
}

fn load_gold(path: &Path) -> Result<Vec<Prompt>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in input.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 5 {
            return Err(format!(
                "{}:{}: expected document, question, status, page, quote",
                path.display(),
                index + 1
            ));
        }
        rows.push(Prompt {
            document: fields[0].to_string(),
            question: fields[1].to_string(),
            status: fields[2].to_string(),
            page: fields[3]
                .parse()
                .map_err(|_| format!("{}:{}: page", path.display(), index + 1))?,
            quote: fields[4].to_string(),
        });
    }
    Ok(rows)
}

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}
