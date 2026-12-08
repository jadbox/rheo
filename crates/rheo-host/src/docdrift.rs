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

/// A windowed unified diff: common head/tail are context (2 lines), the
/// changed middle is `-`/`+`. Returns the diff text.
fn unified_diff(path: &Path, before: &str, after: &str) -> String {
    let old: Vec<&str> = before.trim_matches('\n').lines().collect();
    let new: Vec<&str> = after.trim_matches('\n').lines().collect();
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let room = old.len().min(new.len()) - head;
    let mut tail = 0;
    while tail < room && old[old.len() - 1 - tail] == new[new.len() - 1 - tail] {
        tail += 1;
    }
    const CONTEXT: usize = 2;
    let shown = head.min(CONTEXT);
    let tail_shown = tail.min(CONTEXT);
    let old_count = shown + (old.len() - head - tail) + tail_shown;
    let new_count = shown + (new.len() - head - tail) + tail_shown;
    let hunk = head - shown + 1;
    let displayed = path.display().to_string();
    let displayed = displayed.strip_prefix("./").unwrap_or(&displayed);
    let displayed = displayed.strip_prefix('/').unwrap_or(displayed);
    let mut out = format!("--- a/{displayed}\n+++ b/{displayed}\n");
    out.push_str(&format!("@@ -{hunk},{old_count} +{hunk},{new_count} @@\n"));
    for line in &old[head - shown..head] {
        out.push_str(&format!(" {line}\n"));
    }
    for line in &old[head..old.len() - tail] {
        out.push_str(&format!("-{line}\n"));
    }
    for line in &new[head..new.len() - tail] {
        out.push_str(&format!("+{line}\n"));
    }
    for line in &old[old.len() - tail..old.len() - tail + tail_shown] {
        out.push_str(&format!(" {line}\n"));
    }
    out
}

/// Locate one documented function in one file, with its text.
fn locate_one(
    file: &Path,
    name: &str,
) -> Result<(String, rheo_read::contracts::LocatedFunction), String> {
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let parent = file.parent().unwrap_or(Path::new("."));
    let located = rheo_read::contracts::locate(parent)
        .into_iter()
        .find(|item| item.path == file && item.name == name)
        .ok_or_else(|| {
            format!(
                "no documented public function `{name}` in {}",
                file.display()
            )
        })?;
    Ok((text, located))
}

/// The body's explained sentence and its laws for one function.
fn body_sentence(text: &str, name: &str) -> Result<(String, Vec<LawRow>), String> {
    let slice = rheo_reason::code_source::function_slice(text, name)
        .ok_or_else(|| format!("`{name}` is not a function in the file"))?;
    let sentence = rheo_rust::code_prose::explain_function(slice)?;
    let spec = rheo_reason::spec::project_prose("body", &sentence)?;
    Ok((sentence, law_rows(&spec)))
}

/// The doc sentences that drift: a sentence whose laws the body does not
/// state. Returns (drifting sentence, body sentence, body laws, located).
fn drifting_sentences(
    file: &Path,
    name: &str,
) -> Result<
    (
        Vec<String>,
        String,
        Vec<LawRow>,
        rheo_read::contracts::LocatedFunction,
        String,
    ),
    String,
> {
    let (text, located) = locate_one(file, name)?;
    let (body_sentence, body) = body_sentence(&text, name)?;
    let body_keys: BTreeSet<&str> = body.iter().map(|(_, key, _)| key.as_str()).collect();
    let mut drifting = Vec::new();
    for sentence in spec_sentences(&located.doc.replace('\n', " ")) {
        let rows = match rheo_reason::spec::project_prose(&located.doc_cite, &sentence) {
            Ok(spec) => law_rows(&spec),
            Err(_) => continue,
        };
        if rows
            .iter()
            .any(|(_, key, _)| !body_keys.contains(key.as_str()))
        {
            drifting.push(sentence);
        }
    }
    Ok((drifting, body_sentence, body, located, text))
}

/// A proposed comment repair: the unified diff and the full repaired text.
pub struct CommentFix {
    pub diff: String,
    pub after: String,
}

/// Propose rewriting the descriptor comment so it states the body's laws:
/// drifting sentences are replaced by the body's own explained sentence,
/// sound sentences kept verbatim. A doctest-bearing comment refuses (manual
/// review), as does a comment that already agrees.
pub fn comment_fix(file: &Path, name: &str) -> Result<CommentFix, String> {
    let (drifting, body_sentence, body, located, text) = drifting_sentences(file, name)?;
    if located.doc.contains("```") {
        return Err("the comment carries a doctest; update it by hand".to_string());
    }
    if drifting.is_empty() {
        return Err(format!(
            "no drift: the comment on `{name}` already states the body's laws"
        ));
    }
    let body_keys: BTreeSet<&str> = body.iter().map(|(_, key, _)| key.as_str()).collect();
    let mut kept: Vec<String> = Vec::new();
    let mut replaced = false;
    for sentence in spec_sentences(&located.doc.replace('\n', " ")) {
        let rows = match rheo_reason::spec::project_prose(&located.doc_cite, &sentence) {
            Ok(spec) => law_rows(&spec),
            Err(_) => {
                kept.push(sentence);
                continue;
            }
        };
        let drifts = rows
            .iter()
            .any(|(_, key, _)| !body_keys.contains(key.as_str()));
        if drifts {
            if !replaced {
                kept.push(body_sentence.clone());
                replaced = true;
            }
            // Further drifting sentences state laws the body does not: drop.
        } else {
            kept.push(sentence);
        }
    }
    let rebuilt = kept.join(" ");
    // The rebuilt comment must now state only laws the body states.
    let rows = doc_laws(&rebuilt, &located.doc_cite);
    if rows
        .iter()
        .any(|(_, key, _)| !body_keys.contains(key.as_str()))
    {
        return Err("the rebuilt comment still drifts; refused".to_string());
    }
    // Rewrap at 96 columns under the block's own indent.
    let lines: Vec<&str> = text.lines().collect();
    let first = lines[located.doc_start_line];
    let indent = first[..first.len() - first.trim_start().len()].to_string();
    let mut doc_lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in rebuilt.split_whitespace() {
        if !current.is_empty() && current.len() + 1 + word.len() > 96 {
            doc_lines.push(format!("{indent}/// {current}"));
            current = String::new();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        doc_lines.push(format!("{indent}/// {current}"));
    }
    let mut after_lines: Vec<String> = lines[..located.doc_start_line]
        .iter()
        .map(|s| s.to_string())
        .collect();
    after_lines.extend(doc_lines);
    after_lines.extend(
        lines[located.doc_end_line + 1..]
            .iter()
            .map(|s| s.to_string()),
    );
    let mut after = after_lines.join("\n");
    after.push('\n');
    let diff = unified_diff(file, &text, &after);
    Ok(CommentFix { diff, after })
}

/// Apply a comment repair: write, then re-judge; a comment that still drifts
/// restores the original file. Returns the backup path.
pub fn apply_comment_fix(file: &Path, name: &str) -> Result<PathBuf, String> {
    let fix = comment_fix(file, name)?;
    let before =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let backup = file.with_extension("rs.rheo-backup");
    std::fs::write(&backup, &before).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &fix.after).map_err(|error| format!("{}: {error}", file.display()))?;
    // Re-judge the repaired file: the comment must now be a proof.
    let mut probe = DriftReport::default();
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    if let Ok((_, located)) = locate_one(file, name) {
        let doc = doc_laws(&located.doc.replace('\n', " "), &located.doc_cite);
        if let Ok((_, body)) = body_sentence(&text, name) {
            judge(
                name,
                &located.doc_cite,
                &located.fn_cite,
                &doc,
                &body,
                &mut probe,
            );
        }
    }
    if probe.proofs.is_empty() {
        std::fs::write(file, &before).map_err(|error| format!("{}: {error}", file.display()))?;
        return Err(format!(
            "the repaired comment on `{name}` does not hold; restored {}",
            file.display()
        ));
    }
    Ok(backup)
}

/// Preview a code repair for one drift: synthesize the body from the
/// drifting doc sentence on a scratch copy (the same gated write the apply
/// uses) and diff it. Nothing in the real file changes.
pub fn code_fix_preview(file: &Path, name: &str) -> Result<String, String> {
    let (drifting, _, _, _, text) = drifting_sentences(file, name)?;
    let Some(sentence) = drifting.first() else {
        return Err(format!(
            "no drift: the comment on `{name}` already states the body's laws"
        ));
    };
    let dir = file.parent().unwrap_or(Path::new("."));
    let scratch = dir.join(format!(".drift-preview-{name}.rs"));
    std::fs::write(&scratch, &text).map_err(|error| format!("{}: {error}", scratch.display()))?;
    let outcome = crate::update::write_rust(&scratch, name, Some(sentence));
    let made = std::fs::read_to_string(&scratch).ok();
    let _ = std::fs::remove_file(&scratch);
    let backup = scratch.with_extension("rs.rheo-backup");
    let _ = std::fs::remove_file(&backup);
    match (outcome, made) {
        (Ok(_), Some(after)) => Ok(unified_diff(file, &text, &after)),
        (Ok(_), None) => Err("the preview synthesis produced no file".to_string()),
        (Err(reason), _) => Err(reason),
    }
}

/// Apply a code repair for one drift through the guarded write (sentence
/// restatement + crate tests + revert on failure): the doc sentence is the
/// spec, unmodified.
pub fn apply_code_fix(file: &Path, name: &str) -> Result<crate::update::WriteReport, String> {
    let (drifting, _, _, _, _) = drifting_sentences(file, name)?;
    let Some(sentence) = drifting.first() else {
        return Err(format!(
            "no drift: the comment on `{name}` already states the body's laws"
        ));
    };
    crate::update::write_rust(file, name, Some(sentence))
}
