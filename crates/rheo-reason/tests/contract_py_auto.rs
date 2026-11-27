//! Python adapter corpus: a docstring `Raises:` entry against a raise site.
//!
//! The corpus is opt-in (`RHEO_PY_CORPUS`, one path per line) so third-party
//! source is never committed. The unit tests pin the adapter's outcomes; this
//! test measures a real corpus and prints every violation for audit.

use rheo_reason::contract::Verdict;
use rheo_reason::contract_py::{check, contract_from_doc};
use std::path::PathBuf;

fn files() -> Vec<PathBuf> {
    let Some(list) = std::env::var_os("RHEO_PY_CORPUS") else {
        return Vec::new();
    };
    std::fs::read_to_string(list)
        .map(|text| {
            text.lines()
                .map(|line| PathBuf::from(line.trim()))
                .filter(|path| path.is_file())
                .collect()
        })
        .unwrap_or_default()
}

/// The `def name(` at the start of a (possibly indented) line.
fn def_name(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let rest = trimmed
        .strip_prefix("def ")
        .or_else(|| trimmed.strip_prefix("async def "))?;
    let name = rest.split('(').next()?.trim();
    (!name.is_empty()).then_some(name)
}

/// The docstring that starts after `index`, as text. Handles `"""` and `'''`,
/// one-line and multi-line forms.
fn docstring(lines: &[&str], index: usize) -> Option<String> {
    let mut at = index + 1;
    while at < lines.len() && lines[at].trim().is_empty() {
        at += 1;
    }
    let first = lines.get(at)?;
    let trimmed = first.trim();
    let quote = if trimmed.starts_with("\"\"\"") {
        "\"\"\""
    } else if trimmed.starts_with("'''") {
        "'''"
    } else {
        return None;
    };
    let after = &trimmed[quote.len()..];
    if let Some(end) = after.find(quote) {
        return Some(after[..end].to_string());
    }
    let mut doc = String::from(after);
    for line in &lines[at + 1..] {
        if let Some(end) = line.find(quote) {
            doc.push('\n');
            doc.push_str(&line[..end]);
            return Some(doc);
        }
        doc.push('\n');
        doc.push_str(line);
    }
    None
}

#[test]
fn python_raises_contracts_are_checked() {
    let mut pairs = 0usize;
    let mut satisfied = 0usize;
    let mut violated = 0usize;
    let mut refused = 0usize;
    let mut notes: Vec<String> = Vec::new();
    for path in files() {
        // A `.pyi` file is a declaration: its body is `...`, not code.
        if path.extension().is_some_and(|ext| ext == "pyi") {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let lines: Vec<&str> = source.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let Some(name) = def_name(line) else {
                continue;
            };
            let Some(doc) = docstring(&lines, index) else {
                continue;
            };
            if !doc.to_ascii_lowercase().contains("raises:") {
                continue;
            }
            if contract_from_doc(&doc).raises.is_empty() {
                continue;
            }
            pairs += 1;
            let span = format!("{}:{}", path.display(), index + 1);
            match check(&doc, &source, name, &span) {
                Verdict::Satisfied => satisfied += 1,
                Verdict::Violated { law, .. } => {
                    violated += 1;
                    if notes.len() < 15 {
                        notes.push(format!("{law} {span} {name}"));
                    }
                }
                Verdict::Refused(_) => refused += 1,
            }
        }
    }
    let precision = satisfied as f64 / (satisfied + violated).max(1) as f64;
    println!(
        "py-contract: pairs={pairs} satisfied={satisfied} violated={violated} refused={refused} precision={precision:.4}"
    );
    for note in &notes {
        println!("note: {note}");
    }
    if std::env::var_os("RHEO_PY_CORPUS").is_some() {
        assert!(pairs > 0, "the pinned Python corpus has no Raises pairs");
    }
}
