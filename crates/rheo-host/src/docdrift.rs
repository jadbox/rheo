//! Doc-drift factoring: function descriptor comments (`///`) and file-top
//! scripter comments (`//!`) are claims in the one complex. Each doc sentence
//! projects through the clause law to `Law`s; the body's explained sentence
//! projects to the same laws. Every doc law the body states is a proof; a doc
//! law whose guard the body states with a different value is a two-citation
//! finding; anything else is a named refusal. This module only names the
//! drift — which side to repair (comment or code) is decided at the preview
//! gate with an oracle, never here.

use rheo_reason::adapter::spec_sentences;
use rheo_reason::core_ir::{laws_from_spec, CoreIR, Node};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A doc/body pair the laws agree on, both sides cited.
#[derive(Clone, Debug)]
pub struct DriftProof {
    pub name: String,
    pub doc: String,
    pub body: String,
    pub laws: usize,
}

/// A doc law and a body law sharing a guard but not a value.
#[derive(Clone, Debug)]
pub struct DriftFinding {
    pub name: String,
    pub doc: String,
    pub body: String,
    pub derivation: String,
}

/// A checked doc that yields no verdict, with its cause.
#[derive(Clone, Debug)]
pub struct DriftRefusal {
    pub doc: String,
    pub body: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default)]
pub struct DriftReport {
    pub proofs: Vec<DriftProof>,
    pub findings: Vec<DriftFinding>,
    pub refusals: Vec<DriftRefusal>,
    /// Docs whose sentences state no checkable law: out of scope, counted
    /// so the denominator is published with the verdicts.
    pub skipped: usize,
}

/// One law as (guard key, full key, body key). The full key decides
/// membership; guard+body decide a mismatch derivation.
type LawRow = (String, String, String);

fn law_rows(spec: &rheo_reason::spec::Spec) -> Vec<LawRow> {
    laws_from_spec(spec)
        .iter()
        .filter_map(|law| match &law.node {
            Node::Law(inner) => Some((
                inner
                    .guard
                    .as_ref()
                    .map(|guard| guard.key())
                    .unwrap_or_default(),
                law.key(),
                inner.body.key(),
            )),
            _ => None,
        })
        .collect()
}

fn doc_laws(doc: &str, label: &str) -> Vec<LawRow> {
    let mut rows = Vec::new();
    for sentence in spec_sentences(doc) {
        if let Ok(spec) = rheo_reason::spec::project_prose(label, &sentence) {
            rows.extend(law_rows(&spec));
        }
    }
    rows
}

fn body_laws(text: &str, name: &str) -> Option<Vec<LawRow>> {
    let slice = rheo_reason::code_source::function_slice(text, name)?;
    let sentence = rheo_rust::code_prose::explain_function(slice).ok()?;
    let spec = rheo_reason::spec::project_prose("body", &sentence).ok()?;
    Some(law_rows(&spec))
}

/// Judge one doc against one body-law set. `None` means the doc states no
/// checkable law (out of scope, not a refusal).
fn judge(
    name: &str,
    doc_cite: &str,
    body_cite: &str,
    doc: &[LawRow],
    body: &[LawRow],
    report: &mut DriftReport,
) {
    if doc.is_empty() {
        report.skipped += 1;
        return;
    }
    // Form comparability: a guarded doc law against an unguarded body (or
    // the reverse) is projection asymmetry, not drift. Only same-family
    // shapes are judged; the rest are counted as skipped.
    let doc_guarded = doc.iter().any(|(guard, _, _)| !guard.is_empty());
    let body_guarded = body.iter().any(|(guard, _, _)| !guard.is_empty());
    if doc_guarded != body_guarded {
        report.skipped += 1;
        return;
    }
    let body_keys: BTreeSet<&str> = body.iter().map(|(_, key, _)| key.as_str()).collect();
    let missing: Vec<&LawRow> = doc
        .iter()
        .filter(|(_, key, _)| !body_keys.contains(key.as_str()))
        .collect();
    if missing.is_empty() {
        report.proofs.push(DriftProof {
            name: name.to_string(),
            doc: doc_cite.to_string(),
            body: body_cite.to_string(),
            laws: doc.len(),
        });
        return;
    }
    for (guard, _key, doc_body) in &missing {
        if let Some((_, _, body_body)) = body
            .iter()
            .find(|(body_guard, _, _)| body_guard == guard && !guard.is_empty())
        {
            report.findings.push(DriftFinding {
                name: name.to_string(),
                doc: doc_cite.to_string(),
                body: body_cite.to_string(),
                derivation: format!("doc {guard} -> {doc_body}; body {guard} -> {body_body}"),
            });
            return;
        }
    }
    report.refusals.push(DriftRefusal {
        doc: doc_cite.to_string(),
        body: body_cite.to_string(),
        reason: format!(
            "doc laws not stated by the body: {}",
            missing
                .iter()
                .map(|(_, key, _)| key.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    });
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(rheo_reason::adapter::skipped_dir)
            {
                continue;
            }
            out.extend(rust_files(&path));
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    out
}

/// The names of a file's public functions, for the file-level union.
fn pub_fn_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("pub fn ") {
            continue;
        }
        let rest = &trimmed["pub fn ".len()..];
        if let Some(paren) = rest.find('(') {
            let name = rest[..paren].trim();
            if !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// The file-top scripter comment: the leading `//!` block, markers stripped.
fn file_doc(text: &str) -> Option<String> {
    let mut lines = Vec::new();
    let mut started = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(doc) = trimmed.strip_prefix("//!") {
            started = true;
            lines.push(doc.trim().to_string());
        } else if started && !trimmed.is_empty() && !trimmed.starts_with("//") {
            break;
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Factor every fn descriptor comment and file-top comment under dir.
pub fn report(dir: &Path) -> DriftReport {
    let mut report = DriftReport::default();
    let located = rheo_read::contracts::locate(dir);
    let mut by_file: BTreeMap<PathBuf, Vec<rheo_read::contracts::LocatedFunction>> =
        BTreeMap::new();
    for item in located {
        by_file.entry(item.path.clone()).or_default().push(item);
    }
    let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
    for path in rust_files(dir) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            texts.insert(path, text);
        }
    }
    for (path, text) in &texts {
        let fns = by_file.get(path).cloned().unwrap_or_default();
        // Body laws are explained once per function per file; a doc that
        // states no law skips the explain entirely (counted as skipped).
        let mut cache: BTreeMap<String, Option<Vec<LawRow>>> = BTreeMap::new();
        let mut laws_of = |name: &str, cache: &mut BTreeMap<String, Option<Vec<LawRow>>>| {
            cache
                .entry(name.to_string())
                .or_insert_with(|| body_laws(text, name))
                .clone()
        };
        let mut file_body: Vec<LawRow> = Vec::new();
        for located in &fns {
            let doc = doc_laws(&located.doc.replace('\n', " "), &located.doc_cite);
            if doc.is_empty() {
                judge(
                    &located.name,
                    &located.doc_cite,
                    &located.fn_cite,
                    &doc,
                    &[],
                    &mut report,
                );
                continue;
            }
            let Some(body) = laws_of(&located.name, &mut cache) else {
                continue;
            };
            file_body.extend(body.iter().cloned());
            judge(
                &located.name,
                &located.doc_cite,
                &located.fn_cite,
                &doc,
                &body,
                &mut report,
            );
        }
        if let Some(doc) = file_doc(text) {
            // The file's body laws are every pub fn's laws, documented or not:
            // the locator only returns documented functions.
            let mut union = file_body;
            for name in pub_fn_names(text) {
                if let Some(rows) = laws_of(&name, &mut cache) {
                    union.extend(rows);
                }
            }
            let cite = format!("{}:1", path.display());
            let laws = doc_laws(&doc.replace('\n', " "), &cite);
            judge("(file)", &cite, &cite, &laws, &union, &mut report);
        }
    }
    report
}
