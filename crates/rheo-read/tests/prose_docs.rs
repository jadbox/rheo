//! The numeric prose audit over a 30-document contrast gold.
//!
//! Fifteen tracked documents are copied verbatim and fifteen get one authored
//! sentence in a section that already carries a claim with a stated subject.
//! The authored sentence changes only the value, so the existing law must bind
//! the same subject and kind and report the pair. A consistent document must
//! report nothing.
//!
//! A finding is replayed from its cited lines: the line exists, holds the start
//! of the cited sentence, the subject and the value. A pair whose values are
//! equal, a finding on a consistent document, or a failed replay is `wrong`.

use plugin_lp::prose::{Audit, Finding, Span, audit};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

struct Row {
    id: String,
    source: String,
    verdict: String,
    line_a: Option<usize>,
    line_b: Option<usize>,
    seed_line: String,
}

fn gold_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/prose-contrast")
}

fn manifest() -> Vec<Row> {
    let text = fs::read_to_string(gold_dir().join("manifest.tsv")).expect("manifest");
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 6, "manifest row: {line}");
            Row {
                id: fields[0].to_string(),
                source: fields[1].to_string(),
                verdict: fields[2].to_string(),
                line_a: fields[3].parse().ok(),
                line_b: fields[4].parse().ok(),
                seed_line: fields[5].to_string(),
            }
        })
        .collect()
}

/// The words of a subject, ignoring punctuation and case.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}

fn holds_subject(line: &str, subject: &str) -> bool {
    let lower = line.to_lowercase();
    words(subject).iter().all(|word| lower.contains(word))
}

/// The value as its own token, so `0` does not match `100` or `0.5`.
fn holds_value(line: &str, value: &str) -> bool {
    let bytes = line.as_bytes();
    for (index, _) in line.match_indices(value) {
        let before = index == 0 || !(bytes[index - 1].is_ascii_digit() || bytes[index - 1] == b'.');
        let end = index + value.len();
        let after = end == line.len() || !(bytes[end].is_ascii_digit() || bytes[end] == b'.');
        if before && after {
            return true;
        }
    }
    false
}

/// A cited line holds the start of the cited sentence, its subject and its value.
fn replay(lines: &[&str], span: &Span, value: &str, subject: &str) -> Result<(), String> {
    let line = lines
        .get(span.line.checked_sub(1).ok_or("line 0")?)
        .ok_or_else(|| format!("line {} does not exist", span.line))?;
    let head: String = span.sentence.chars().take(24).collect();
    if !line.contains(&head) {
        return Err(format!(
            "line {} does not hold the start of `{head}`",
            span.line
        ));
    }
    if !holds_subject(line, subject) {
        return Err(format!(
            "line {} does not hold subject `{subject}`",
            span.line
        ));
    }
    if !holds_value(line, value) {
        return Err(format!("line {} does not hold value `{value}`", span.line));
    }
    Ok(())
}

fn replay_finding(finding: &Finding, audit: &Audit, lines: &[&str]) -> Result<(), String> {
    match finding {
        Finding::Overrun(overrun) => {
            if let Some(pair) = &overrun.disagreement {
                if overrun.total == overrun.limit {
                    return Err("the pair states one value".to_string());
                }
                replay(lines, &pair.low, &overrun.limit_text(), &pair.subject)?;
                replay(lines, &pair.high, &overrun.total_text(), &pair.subject)?;
                return Ok(());
            }
            if overrun.total <= overrun.limit {
                return Err("an overrun's parts do not pass its bound".to_string());
            }
            for index in overrun.parts.iter().chain(std::iter::once(&overrun.bound)) {
                let claim = &audit.claims[*index];
                replay(
                    lines,
                    &Span {
                        line: claim.line,
                        sentence: claim.sentence.clone(),
                    },
                    &claim.value_text(),
                    claim.subject.as_deref().unwrap_or(""),
                )?;
            }
            Ok(())
        }
        Finding::Unattributed { bounds, .. } => {
            for index in bounds {
                let claim = &audit.claims[*index];
                replay(
                    lines,
                    &Span {
                        line: claim.line,
                        sentence: claim.sentence.clone(),
                    },
                    &claim.value_text(),
                    claim.subject.as_deref().unwrap_or(""),
                )?;
            }
            Ok(())
        }
        Finding::DimensionError { sentence, .. } => {
            if lines.iter().any(|line| line.contains(sentence)) {
                Ok(())
            } else {
                Err("a dimension error cites no line".to_string())
            }
        }
    }
}

fn pair_lines(finding: &Finding) -> Option<(usize, usize)> {
    match finding {
        Finding::Overrun(overrun) => overrun
            .disagreement
            .as_ref()
            .map(|pair| (pair.low.line, pair.high.line)),
        Finding::Unattributed { .. } | Finding::DimensionError { .. } => None,
    }
}

#[test]
fn a_seeded_contradiction_is_a_pair_and_a_consistent_document_is_silent() {
    let rows = manifest();
    assert_eq!(rows.len(), 30, "the gold is 30 documents");
    let mut seeded = 0usize;
    let mut consistent = 0usize;
    let mut found = 0usize;
    let mut wrong = 0usize;
    let mut claims = 0usize;
    let mut skipped = 0usize;
    let mut pairs = 0usize;
    let mut kinds: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut misses: Vec<String> = Vec::new();
    let mut failures: Vec<String> = Vec::new();

    for row in &rows {
        assert!(
            row.source.ends_with(".md"),
            "{}: source `{}` is not a Markdown document",
            row.id,
            row.source
        );
        let text = fs::read_to_string(gold_dir().join(format!("{}.md", row.id)))
            .unwrap_or_else(|error| panic!("{}: {error}", row.id));
        let lines: Vec<&str> = text.lines().collect();
        let audit = audit(&text);
        claims += audit.claims.len();
        skipped += audit.skipped;
        for finding in &audit.findings {
            let kind = match finding {
                Finding::Overrun(overrun) if overrun.disagreement.is_some() => "disagreement",
                Finding::Overrun(_) => "overrun",
                Finding::Unattributed { .. } => "unattributed",
                Finding::DimensionError { .. } => "dimension_error",
            };
            *kinds.entry(kind).or_default() += 1;
        }

        match row.verdict.as_str() {
            "consistent" => {
                consistent += 1;
                if !audit.findings.is_empty() {
                    wrong += audit.findings.len();
                    failures.push(format!(
                        "{}: consistent document has {} finding(s)",
                        row.id,
                        audit.findings.len()
                    ));
                }
            }
            "seeded" => {
                seeded += 1;
                for finding in &audit.findings {
                    if let Err(reason) = replay_finding(finding, &audit, &lines) {
                        wrong += 1;
                        failures.push(format!("{}: {reason}", row.id));
                    }
                }
                let line_a = row.line_a.expect("seeded line_a");
                let line_b = row.line_b.expect("seeded line_b");
                let seed = lines
                    .get(line_b.checked_sub(1).expect("seed line"))
                    .copied()
                    .unwrap_or("");
                if seed != row.seed_line.as_str() {
                    wrong += 1;
                    failures.push(format!(
                        "{}: manifest seed line does not match line {line_b}",
                        row.id
                    ));
                }
                let hit = audit.findings.iter().find(|finding| {
                    let Some((low, high)) = pair_lines(finding) else {
                        return false;
                    };
                    let lines_match =
                        (low == line_a && high == line_b) || (low == line_b && high == line_a);
                    let Finding::Overrun(overrun) = finding else {
                        return false;
                    };
                    lines_match && overrun.total != overrun.limit
                });
                if hit.is_some() {
                    found += 1;
                    pairs += 1;
                } else {
                    misses.push(format!(
                        "{}: no pair citing lines {line_a} and {line_b}",
                        row.id
                    ));
                }
            }
            other => panic!("{}: verdict `{other}`", row.id),
        }
    }

    let recall = found as f64 / seeded as f64;
    println!(
        "prose-contrast: docs={} seeded={seeded} consistent={consistent} claims={claims} skipped={skipped} pairs={pairs}",
        rows.len()
    );
    println!(
        "recall={found}/{seeded} ({recall:.3}) wrong={wrong} findings={:?}",
        kinds
    );
    println!(
        "skips by class: skipped quantities={skipped} (the audit has no skip-reason taxonomy)"
    );
    for miss in &misses {
        println!("miss: {miss}");
    }
    for failure in &failures {
        println!("wrong: {failure}");
    }

    assert!(recall >= 0.9, "recall {recall:.3} is below 0.9");
    assert_eq!(wrong, 0, "a finding did not replay: {failures:?}");
}
