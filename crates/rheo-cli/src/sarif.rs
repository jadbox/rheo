//! SARIF 2.1.0 candidates.
//!
//! A SARIF log is a JSON document with `runs[].results[]`. A result may carry
//! `fixes[].artifactChanges[].replacements[]`: a deleted region and inserted
//! text. Those replacements are ordinary `FileEdit`s, so a SARIF fix enters the
//! same red/green gate as an LSP action or a compiler suggestion.

use plugin_api::{FileEdit, Position, Range, TextEdit, make_file_edit};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One SARIF fix, ready to apply.
pub(crate) struct Candidate {
    pub title: String,
    pub edits: Vec<FileEdit>,
}

/// The first JSON value in `text` that has a `runs` array. Analyzers often
/// print a summary before the log, so a whole-document parse is not enough.
pub(crate) fn log(text: &str) -> Option<serde_json::Value> {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(text)
        && is_log(&value)
    {
        return Some(value);
    }
    let mut search = 0;
    while let Some(found) = text[search..].find("\"runs\"") {
        let limit = search + found;
        if let Some(value) = before(text, limit) {
            return Some(value);
        }
        search = limit + 6;
    }
    None
}

/// Try each `{` before the first `runs` key. A decoy string must not hide a
/// later log, so the caller repeats this for every `"runs"` occurrence.
fn before(text: &str, limit: usize) -> Option<serde_json::Value> {
    let mut offset = 0;
    for _ in 0..1024 {
        if offset >= limit {
            break;
        }
        let index = offset + text[offset..limit].find('{')?;
        let mut stream =
            serde_json::Deserializer::from_str(&text[index..]).into_iter::<serde_json::Value>();
        if let Some(Ok(value)) = stream.next()
            && is_log(&value)
        {
            return Some(value);
        }
        offset = index + 1;
    }
    None
}

fn is_log(value: &serde_json::Value) -> bool {
    value.get("runs").is_some_and(|runs| runs.is_array())
}

/// Deterministic candidates in document order. A result without a fix, or a
/// fix whose file or range is unusable, is skipped: none is invented.
pub(crate) fn candidates(root: &Path, log: &serde_json::Value) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    for run in array(log, "runs") {
        for result in array(run, "results") {
            let fallback = message(result.get("message"));
            let rule = result
                .get("ruleId")
                .and_then(|value| value.as_str())
                .unwrap_or("SARIF fix");
            for fix in array(result, "fixes") {
                let title = message(fix.get("description"))
                    .unwrap_or_else(|| fallback.clone().unwrap_or_else(|| rule.to_string()));
                let mut files: BTreeMap<PathBuf, Vec<TextEdit>> = BTreeMap::new();
                for change in array(fix, "artifactChanges") {
                    let Some(uri) = change
                        .get("artifactLocation")
                        .and_then(|location| location.get("uri"))
                        .and_then(|uri| uri.as_str())
                    else {
                        continue;
                    };
                    let Some(path) = resolve(root, uri) else {
                        continue;
                    };
                    for replacement in array(change, "replacements") {
                        let Some(region) = replacement.get("deletedRegion") else {
                            continue;
                        };
                        let range = region_range(region);
                        let new_text =
                            message(replacement.get("insertedContent")).unwrap_or_default();
                        files
                            .entry(path.clone())
                            .or_default()
                            .push(TextEdit { range, new_text });
                    }
                }
                let mut edits = Vec::new();
                for (path, texts) in files {
                    if let Ok(edit) = make_file_edit(&path, texts) {
                        edits.push(edit);
                    }
                }
                if !edits.is_empty() {
                    candidates.push(Candidate { title, edits });
                }
                if candidates.len() == 64 {
                    return candidates;
                }
            }
        }
    }
    candidates
}

fn array<'a>(value: &'a serde_json::Value, key: &str) -> &'a [serde_json::Value] {
    value
        .get(key)
        .and_then(|value| value.as_array())
        .map(|values| values.as_slice())
        .unwrap_or(&[])
}

/// A SARIF message object is `{ "text": ... }` or `{ "markdown": ... }`.
fn message(value: Option<&serde_json::Value>) -> Option<String> {
    let value = value?;
    value
        .get("text")
        .or_else(|| value.get("markdown"))
        .and_then(|text| text.as_str())
        .map(str::to_string)
}

/// SARIF regions are 1-based and end-exclusive; LSP positions are 0-based.
fn region_range(region: &serde_json::Value) -> Range {
    let line = |key: &str| {
        region
            .get(key)
            .and_then(|value| value.as_u64())
            .unwrap_or(1)
            .max(1) as u32
    };
    let start_line = line("startLine");
    let start_column = line("startColumn");
    Range {
        start: Position {
            line: start_line - 1,
            character: start_column - 1,
        },
        end: Position {
            line: line("endLine").max(start_line) - 1,
            character: line("endColumn").max(start_column) - 1,
        },
    }
}

/// A relative SARIF uri is root-relative; `file://` is decoded. A path outside
/// the workspace is refused, matching `plugin_api::apply`.
fn resolve(root: &Path, uri: &str) -> Option<PathBuf> {
    let path = if uri.starts_with("file://") {
        plugin_lsp::uri_path(uri).ok()?
    } else {
        PathBuf::from(uri)
    };
    let absolute = if path.is_absolute() {
        path
    } else {
        root.join(path)
    };
    let canonical = absolute.canonicalize().ok()?;
    canonical.starts_with(root).then_some(canonical)
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_a_log_after_a_decoy_runs_string() {
        let text = "note: \"runs\" is just a word\n{\"version\":\"2.1.0\",\"runs\":[]}";
        assert!(super::log(text).is_some());
    }

    #[test]
    fn finds_a_log_after_many_braces() {
        let prefix = "{}".repeat(200);
        let text = format!("noise {prefix}\n{{\"version\":\"2.1.0\",\"runs\":[]}}");
        assert!(super::log(&text).is_some());
    }
}
