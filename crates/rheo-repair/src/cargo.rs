//! Compiler suggestions as repair actions.

use crate::action::RepairAction;
use plugin_api::{make_file_edit, Position, Range, SandboxPolicy, TextEdit};
use rheo_reason::canonical::fnv1a64;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub fn suggestions(
    root: &Path,
    command: &str,
    sandbox: SandboxPolicy,
) -> Result<Vec<RepairAction>, String> {
    let output = plugin_bash::run_sandboxed(root, root, command, sandbox)
        .map_err(|error| format!("diagnostics: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let mut actions = Vec::new();
    let mut seen = BTreeSet::new();
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if value.get("reason").and_then(Value::as_str) != Some("compiler-message") {
            continue;
        }
        let Some(message) = value.get("message") else {
            continue;
        };
        if message.get("level").and_then(Value::as_str) != Some("error") {
            continue;
        }
        let text = message
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("compiler suggestion")
            .to_string();
        let code = message
            .get("code")
            .and_then(|code| code.get("code"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let diagnostic = if code.is_empty() {
            text
        } else {
            format!("{code}: {text}")
        };
        let mut files: BTreeMap<PathBuf, Vec<TextEdit>> = BTreeMap::new();
        let mut first_line = 0usize;
        for span in message
            .get("spans")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .chain(
                message
                    .get("children")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .flat_map(|child| {
                        child
                            .get("spans")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                    }),
            )
        {
            let Some(replacement) = span.get("suggested_replacement").and_then(Value::as_str)
            else {
                continue;
            };
            let Some(file) = span.get("file_name").and_then(Value::as_str) else {
                continue;
            };
            let line_start = span.get("line_start").and_then(Value::as_u64).unwrap_or(1) as u32;
            let column_start = span
                .get("column_start")
                .and_then(Value::as_u64)
                .unwrap_or(1) as u32;
            let line_end = span
                .get("line_end")
                .and_then(Value::as_u64)
                .unwrap_or(line_start as u64) as u32;
            let column_end = span
                .get("column_end")
                .and_then(Value::as_u64)
                .unwrap_or(column_start as u64) as u32;
            if first_line == 0 {
                first_line = line_start.saturating_sub(1) as usize;
            }
            let path = root.join(file);
            files.entry(path).or_default().push(TextEdit {
                range: Range {
                    start: Position {
                        line: line_start.saturating_sub(1),
                        character: column_start.saturating_sub(1),
                    },
                    end: Position {
                        line: line_end.saturating_sub(1),
                        character: column_end.saturating_sub(1),
                    },
                },
                new_text: replacement.to_string(),
            });
        }
        let mut edits = Vec::new();
        for (path, changes) in files {
            if let Ok(edit) = make_file_edit(&path, changes) {
                edits.push(edit);
            }
        }
        if edits.is_empty() {
            continue;
        }
        let key = format!("{diagnostic}|{first_line}|{}", edits.len());
        if !seen.insert(key.clone()) {
            continue;
        }
        actions.push(RepairAction {
            id: format!("{:016x}", fnv1a64(key.as_bytes())),
            source: "compiler".to_string(),
            diagnostic,
            file: edits[0].path.clone(),
            line: first_line,
            edits,
            predicted_effect: None,
        });
    }
    Ok(actions)
}
