//! Documented pre/postconditions checked against the body on a real corpus.
//!
//! `# Safety` must be `unsafe fn`; `# Panics` must have a panic site or the
//! check refuses when the body calls a callee. The corpus is the repository
//! and the toolchain's Rust source; the held-out half is chosen by a stable
//! hash of the function name.

use rheo_reason::canonical::fnv1a64;
use rheo_reason::contract::{Verdict, WorkspaceFacts, contract_from_doc};
use std::path::{Path, PathBuf};

/// The opt-in crates corpus: one path per line.
fn extra_paths() -> std::collections::BTreeSet<PathBuf> {
    let Some(list) = std::env::var_os("RHEO_CONTRACT_EXTRA") else {
        return std::collections::BTreeSet::new();
    };
    std::fs::read_to_string(list)
        .map(|text| {
            text.lines()
                .map(|line| PathBuf::from(line.trim()))
                .collect()
        })
        .unwrap_or_default()
}

fn files() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut roots = vec![root.join("src")];
    if let Ok(entries) = std::fs::read_dir(root.join("crates")) {
        for entry in entries.flatten() {
            let src = entry.path().join("src");
            if src.is_dir() {
                roots.push(src);
            }
        }
    }
    let mut out = Vec::new();
    for root in roots {
        collect(&root, &mut out);
    }
    out.sort();
    out.extend(std_files());
    // An opt-in crates corpus: a file of paths, one per line.
    for path in extra_paths() {
        if path.is_file() {
            out.push(path);
        }
    }
    out.sort();
    out.dedup();
    out
}

fn std_files() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(home.join(".rustup/toolchains")) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let library = entry.path().join("lib/rustlib/src/rust/library");
        for name in ["core/src", "alloc/src", "std/src"] {
            let root = library.join(name);
            if root.is_dir() {
                collect(&root, &mut out);
            }
        }
    }
    out.sort();
    out
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

struct Pair {
    name: String,
    path: PathBuf,
    doc: String,
    span: String,
}

fn pairs() -> (WorkspaceFacts, Vec<Pair>) {
    let mut out = Vec::new();
    let mut sources = Vec::new();
    for path in files() {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        sources.push((path.clone(), text.clone()));
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            if !trimmed.starts_with("pub fn ") && !trimmed.starts_with("pub unsafe fn ") {
                continue;
            }
            let Some(name) = trimmed
                .strip_prefix("pub unsafe fn ")
                .or_else(|| trimmed.strip_prefix("pub fn "))
                .and_then(|rest| rest.split(['(', '<', ' ']).next())
            else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let mut docs = Vec::new();
            let mut cursor = index;
            while cursor > 0 {
                let previous = lines[cursor - 1].trim_start();
                if let Some(rest) = previous.strip_prefix("///") {
                    docs.push(rest.trim());
                    cursor -= 1;
                    continue;
                }
                if previous.starts_with("#[") {
                    cursor -= 1;
                    continue;
                }
                break;
            }
            if docs.is_empty() {
                continue;
            }
            docs.reverse();
            let doc = docs.join("\n");
            let contract = contract_from_doc(&doc);
            if !contract.panics && !contract.safety && !contract.errors {
                continue;
            }
            // The opt-in natural-positive corpus keeps the audit-clean laws.
            // A `# Panics`-only contract is not measurable until the
            // closed-world boundary exists; it stays on the mutant set.
            if contract.panics
                && !contract.safety
                && !contract.errors
                && extra_paths().contains(&path)
                && std::env::var_os("RHEO_CONTRACT_PANICS").is_none()
            {
                continue;
            }
            out.push(Pair {
                name: name.to_string(),
                path: path.clone(),
                doc,
                span: format!("{}:{}", path.display(), index + 1),
            });
        }
    }
    (WorkspaceFacts::build(sources), out)
}

#[test]
fn documented_contracts_are_checked_on_a_real_corpus() {
    let (workspace, pairs) = pairs();
    assert!(pairs.len() >= 50, "only {} contract pairs", pairs.len());
    let mut satisfied = 0usize;
    let mut violated = 0usize;
    let mut refused = 0usize;
    let mut heldout = 0usize;
    let mut heldout_satisfied = 0usize;
    let mut heldout_violated = 0usize;
    let mut heldout_refused = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut causes: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for pair in &pairs {
        let is_heldout = fnv1a64(pair.name.as_bytes()).is_multiple_of(2);
        if is_heldout {
            heldout += 1;
        }
        match workspace.check(&pair.path, &pair.doc, &pair.name, &pair.span) {
            Verdict::Satisfied => {
                satisfied += 1;
                if is_heldout {
                    heldout_satisfied += 1;
                }
            }
            Verdict::Violated { law, .. } => {
                violated += 1;
                if is_heldout {
                    heldout_violated += 1;
                }
                failures.push(format!(
                    "{} ({}) {law} doc={:?}",
                    pair.name,
                    pair.span,
                    pair.doc.chars().take(120).collect::<String>()
                ));
            }
            Verdict::Refused(reason) => {
                refused += 1;
                if is_heldout {
                    heldout_refused += 1;
                }
                let cause = reason
                    .split_once(": ")
                    .map(|(_, cause)| cause)
                    .unwrap_or(reason.as_str())
                    .to_string();
                *causes.entry(cause).or_default() += 1;
            }
        }
    }
    let stated = pairs.len();
    let precision = satisfied as f64 / (satisfied + violated) as f64;
    let recall = satisfied as f64 / stated as f64;
    let refusal_rate = refused as f64 / stated as f64;
    println!(
        "contract-auto: pairs={stated} heldout={heldout} satisfied={satisfied} heldout_satisfied={heldout_satisfied} violated={violated} heldout_violated={heldout_violated} refused={refused} heldout_refused={heldout_refused} precision={precision:.4} recall={recall:.4} refusal_rate={refusal_rate:.4}"
    );
    println!("refused_by_cause={causes:?}");
    for failure in failures.iter().take(10) {
        println!("note: {failure}");
    }
    assert!(
        precision >= 0.9,
        "precision {precision:.4} below the 0.9 floor: {failures:#?}"
    );
    assert!(
        std_files().is_empty() || heldout >= 20,
        "held-out contracts too few: {heldout}"
    );
}
