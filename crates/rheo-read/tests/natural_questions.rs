//! Natural-question prompt bank over attached-note fixtures and repo prose.
//!
//! Answers must carry a cited span; misses must name a refusal cause. The
//! report prints the denominator per frame so coverage is measured, not
//! asserted.

use rheo_read::{graph, index, query, wordnet::WordNet};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

struct Row {
    frame: String,
    document: String,
    question: String,
    expect: String,
    contains: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/natural")
}

fn wordnet() -> Option<WordNet> {
    let dir = root().join("training/lexicons/wordnet-3.1/dict");
    dir.is_dir()
        .then(|| WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())))
        .transpose()
        .ok()
        .flatten()
}

fn load_bank(file: &str) -> Vec<Row> {
    fs::read_to_string(fixtures().join(file))
        .expect("prompt bank")
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 5, "bank row: {line}");
            Row {
                frame: fields[0].to_string(),
                document: fields[1].to_string(),
                question: fields[2].to_string(),
                expect: fields[3].to_string(),
                contains: fields[4].to_string(),
            }
        })
        .collect()
}

fn document_path(alias: &str) -> PathBuf {
    match alias.strip_prefix("repo:") {
        Some(relative) => root().join(relative),
        None => fixtures().join(alias),
    }
}

fn flat(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[test]
fn natural_questions_answer_with_support_or_name_the_refusal() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let mut docs: BTreeMap<PathBuf, (String, index::IndexReport, graph::GraphReport)> =
        BTreeMap::new();
    let mut failures = Vec::new();
    let mut total_rows = 0usize;
    for (bank, file) in [
        ("dev", "questions.tsv"),
        ("holdout", "questions_holdout.tsv"),
    ] {
        let rows = load_bank(file);
        assert!(rows.len() >= 10, "{bank} rows: {}", rows.len());
        total_rows += rows.len();
        let mut answered = 0usize;
        let mut refused = 0usize;
        let mut checked = 0usize;
        let mut per_frame: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for row in &rows {
            let path = document_path(&row.document);
            let (text, index, graph) = docs.entry(path.clone()).or_insert_with(|| {
                let text = fs::read_to_string(&path).expect("document");
                let index = index::build(&text, None);
                let graph = graph::build(&text, &index, &wordnet);
                (text, index, graph)
            });
            let reply = match query::reply_with_text(
                &row.question,
                index,
                graph,
                &wordnet,
                None,
                Some(text),
            ) {
                Ok(reply) => reply,
                Err(error) => {
                    failures.push(format!(
                        "{bank}/{}: `{}` errored: {error}",
                        row.frame, row.question
                    ));
                    continue;
                }
            };
            let rendered = reply.to_string();
            let flat_rendered = flat(&rendered);
            let outcome = reply.outcome();
            let answered_here = outcome == query::Outcome::Answered;
            match row.expect.as_str() {
                "answer" => {
                    if !answered_here {
                        failures.push(format!(
                            "{bank}/{}: `{}` did not answer: {rendered}",
                            row.frame, row.question
                        ));
                        continue;
                    }
                    if !flat_rendered.contains(&flat(&row.contains)) {
                        failures.push(format!(
                            "{bank}/{}: `{}` missing `{}`: {rendered}",
                            row.frame, row.question, row.contains
                        ));
                        continue;
                    }
                    let evidence = reply.rows();
                    if evidence.is_empty() {
                        failures.push(format!(
                            "{bank}/{}: `{}` answered without rows: {rendered}",
                            row.frame, row.question
                        ));
                        continue;
                    }
                    let flat_doc = flat(text);
                    for cite in &evidence {
                        if cite.quote.trim().is_empty()
                            || !flat_doc.contains(&flat(&cite.quote))
                            || cite.page == 0
                        {
                            failures.push(format!(
                                "{bank}/{}: `{}` has an uncited row {:?}: {rendered}",
                                row.frame, row.question, cite
                            ));
                        }
                    }
                    answered += 1;
                    per_frame.entry(row.frame.clone()).or_default().0 += 1;
                }
                "check" => {
                    if !answered_here || !flat_rendered.contains(&flat(&row.contains)) {
                        failures.push(format!(
                            "{bank}/{}: `{}` check failed: {rendered}",
                            row.frame, row.question
                        ));
                        continue;
                    }
                    checked += 1;
                    per_frame.entry(row.frame.clone()).or_default().0 += 1;
                }
                "unknown" | "refused" => {
                    if answered_here {
                        failures.push(format!(
                            "{bank}/{}: `{}` should refuse, answered: {rendered}",
                            row.frame, row.question
                        ));
                        continue;
                    }
                    let reason = reply.reason().unwrap_or("");
                    if reason.is_empty() || !flat_rendered.contains(&flat(&row.contains)) {
                        failures.push(format!(
                            "{bank}/{}: `{}` refusal missing `{}`: {rendered}",
                            row.frame, row.question, row.contains
                        ));
                        continue;
                    }
                    refused += 1;
                    per_frame.entry(row.frame.clone()).or_default().1 += 1;
                }
                other => failures.push(format!(
                    "{bank}/{}: unknown expected outcome `{other}`",
                    row.frame
                )),
            }
        }
        let frames: Vec<String> = per_frame
            .iter()
            .map(|(frame, (answers, refusals))| format!("{frame}={answers}/{refusals}"))
            .collect();
        println!(
            "natural-questions[{bank}]: rows={} answered={answered} checked={checked} refused={refused} frames={}",
            rows.len(),
            frames.join(",")
        );
    }
    assert!(total_rows >= 50, "bank rows: {total_rows}");
    assert!(
        failures.is_empty(),
        "natural-question failures ({}):\n{}",
        failures.len(),
        failures.join("\n")
    );
}
