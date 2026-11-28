//! How many of the workspace's own doc comments are mechanism-shaped? A
//! contract must project onto the shared effect IR before a body can be judged
//! against it. This is a coverage measurement, not a gate on prose quality.
//!
//! Run: `cargo test -p rheo-reason --test doc_contracts -- --nocapture`

use std::path::{Path, PathBuf};

use rheo_reason::spec::project_prose;

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn function_item(text: &str, at: usize) -> bool {
    let line_start = text[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let prefix = text[line_start..at].trim();
    prefix.is_empty()
        || prefix.split_whitespace().all(|word| {
            matches!(
                word,
                "pub" | "pub(crate)" | "async" | "const" | "unsafe" | "extern" | "default"
            )
        })
}

/// A contract's leading predicate is a declared mechanism; a description
/// refuses. This mirrors the checker's gate.
fn mechanism_contract(doc: &str) -> bool {
    let mut text = doc.trim();
    if let Some(rest) = text.strip_prefix('`')
        && let Some((_, tail)) = rest.split_once('`')
    {
        text = tail.trim();
    }
    matches!(
        text.split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase()
            .as_str(),
        "returns"
            | "keeps"
            | "maps"
            | "opens"
            | "closes"
            | "starts"
            | "stops"
            | "reports"
            | "turns"
            | "binds"
            | "evicts"
            | "runs"
    )
}

fn documented_contract(source: &str, at: usize) -> Option<String> {
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let mut doc = Vec::new();
    for line in source[..line_start].lines().rev() {
        let trimmed = line.trim();
        if trimmed.starts_with("#[") {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("///") {
            doc.push(rest.trim());
            continue;
        }
        break;
    }
    doc.reverse();
    let doc = doc.join(" ").trim().to_string();
    (!doc.is_empty()).then_some(doc)
}

#[test]
fn the_workspaces_doc_contracts_are_counted() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    collect(&root.join("crates"), &mut files);
    let (mut functions, mut documented, mut mechanisms, mut refused) = (0usize, 0usize, 0, 0);
    let mut examples = Vec::new();
    let mut reasons: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for file in &files {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        let mut from = 0usize;
        while let Some(at) = source[from..].find("fn ") {
            let at = from + at;
            from = at + 3;
            if !function_item(&source, at) {
                continue;
            }
            functions += 1;
            let Some(doc) = documented_contract(&source, at) else {
                continue;
            };
            documented += 1;
            if !mechanism_contract(&doc) {
                continue;
            }
            match project_prose("contract", &doc) {
                Ok(_) => {
                    mechanisms += 1;
                    if examples.len() < 8 {
                        examples.push(format!("{}: {doc}", file.display()));
                    }
                }
                Err(reason) => {
                    refused += 1;
                    *reasons.entry(reason).or_default() += 1;
                }
            }
        }
    }
    println!(
        "doc-contracts: functions={functions} documented={documented} mechanisms={mechanisms} refused={refused}"
    );
    for (reason, count) in &reasons {
        println!("reason: {reason} count={count}");
    }
    for example in &examples {
        println!("mechanism: {example}");
    }
    assert!(documented > 0, "no documented function in the workspace");
}
