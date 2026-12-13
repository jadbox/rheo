//! Held-out Dune dynamic questions: K2.0 measurement gate.
//!
//! The test skips when the local PDF is absent. Set `RHEO_DUNE_PDF` to override
//! the default path. The gold is authored from the novel/profile, not by the
//! reader.
#![cfg(feature = "derived-gold")]

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}
use std::process::Command;

struct Row {
    question: String,
    status: String,
    entities: BTreeSet<String>,
    pages: BTreeSet<usize>,
    through_page: Option<usize>,
    through_scope: Option<String>,
    reason: String,
    intersection: Option<String>,
}

#[test]
fn dune_dynamic_questions_are_exact() {
    let pdf = dune_pdf();
    let Some(pdf) = pdf else {
        eprintln!("skip: Dune PDF not found; set RHEO_DUNE_PDF");
        return;
    };
    let gold = root().join("crates/rheo-reason/tests/gold/dune-dynamic-questions.tsv");
    let rows = load_gold(&gold).expect("dynamic question gold");
    let cache = std::env::temp_dir().join(format!("rheo-dune-dynamic-{}", std::process::id()));
    let _ = fs::remove_dir_all(&cache);
    fs::create_dir_all(&cache).expect("cache");

    let mut failures = Vec::new();
    for row in &rows {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rheo"));
        command
            .arg("ask")
            .arg(&pdf)
            .arg(&row.question)
            .arg("--cache-dir")
            .arg(&cache);
        if let Some(page) = row.through_page {
            command.arg("--through-page").arg(page.to_string());
        }
        if let Some(scope) = &row.through_scope {
            command.arg("--through-scope").arg(scope);
        }
        let output = command.output().expect("ask");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let combined = format!("{stdout}{stderr}");
        let code = output.status.code();
        let (entities, pages) = event_rows(&stdout);
        match row.status.as_str() {
            "answer" => {
                if code != Some(0) {
                    failures.push(format!(
                        "{}: expected answer, got exit {code:?}: {}",
                        row.question,
                        combined.trim()
                    ));
                } else if entities != row.entities || pages != row.pages {
                    failures.push(format!(
                        "{}: expected entities {:?} pages {:?}, got {:?} {:?}",
                        row.question, row.entities, row.pages, entities, pages
                    ));
                } else if !stdout.contains("validation: ok") {
                    failures.push(format!("{}: missing validation: ok", row.question));
                } else if let Some(intersection) = &row.intersection
                    && !stdout.contains(&format!("in both: {intersection}"))
                {
                    failures.push(format!(
                        "{}: missing intersection `{intersection}`",
                        row.question
                    ));
                }
            }
            "empty" => {
                if code != Some(0) {
                    failures.push(format!(
                        "{}: expected empty, got exit {code:?}: {}",
                        row.question,
                        combined.trim()
                    ));
                } else if !entities.is_empty() || !pages.is_empty() {
                    failures.push(format!(
                        "{}: expected empty, got {:?} {:?}",
                        row.question, entities, pages
                    ));
                }
            }
            "refuse" => {
                if code != Some(1) {
                    failures.push(format!(
                        "{}: expected refusal, got exit {code:?}: {}",
                        row.question,
                        combined.trim()
                    ));
                } else if !combined.contains(&row.reason) {
                    failures.push(format!(
                        "{}: refusal missing `{}`: {}",
                        row.question,
                        row.reason,
                        combined.trim()
                    ));
                }
            }
            status => failures.push(format!("{}: unknown status `{status}`", row.question)),
        }
    }
    let _ = fs::remove_dir_all(&cache);

    println!(
        "dune dynamic: questions={} passed={} failed={}",
        rows.len(),
        rows.len() - failures.len(),
        failures.len()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn dune_pdf() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("RHEO_DUNE_PDF") {
        let path = PathBuf::from(path);
        return path.is_file().then_some(path);
    }
    let home = std::env::var("HOME").ok()?;
    let path = PathBuf::from(home).join("Downloads/books/Frank Herbert.-.Children of Dune.pdf");
    path.is_file().then_some(path)
}

fn load_gold(path: &Path) -> Result<Vec<Row>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in input.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 8 {
            return Err(format!(
                "{}:{}: expected 8 columns, got {}",
                path.display(),
                index + 1,
                fields.len()
            ));
        }
        rows.push(Row {
            question: fields[0].to_string(),
            status: fields[1].to_string(),
            entities: split_set(fields[2]),
            pages: fields[3]
                .split('|')
                .filter(|value| !value.is_empty())
                .map(|value| value.parse().map_err(|_| format!("invalid page `{value}`")))
                .collect::<Result<_, _>>()?,
            through_page: fields[4]
                .parse()
                .map_err(|_| format!("{}:{}: invalid through_page", path.display(), index + 1))
                .ok(),
            through_scope: (!fields[5].is_empty()).then(|| fields[5].to_string()),
            reason: fields[6].to_string(),
            intersection: (!fields[7].is_empty()).then(|| fields[7].to_string()),
        });
    }
    Ok(rows)
}

fn split_set(value: &str) -> BTreeSet<String> {
    value
        .split('|')
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .collect()
}

fn event_rows(stdout: &str) -> (BTreeSet<String>, BTreeSet<usize>) {
    let mut entities = BTreeSet::new();
    let mut pages = BTreeSet::new();
    for line in stdout.lines() {
        let line = line.trim_start();
        let Some(rest) = line.strip_prefix("- ") else {
            continue;
        };
        let Some((entity, tail)) = rest.split_once(" — p") else {
            continue;
        };
        let page: String = tail.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(page) = page.parse() {
            entities.insert(entity.to_string());
            pages.insert(page);
        }
    }
    (entities, pages)
}
