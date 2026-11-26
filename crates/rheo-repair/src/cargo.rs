//! Compiler suggestions as repair actions.
//!
//! A compiler message can carry several child suggestions. Each child is its
//! own action; flattening them together can mix an import with an unrelated
//! replacement.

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
        let parent = message
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("compiler suggestion");
        let code = message
            .get("code")
            .and_then(|code| code.get("code"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let mut groups: Vec<(&str, Vec<&Value>)> = Vec::new();
        if let Some(spans) = message.get("spans").and_then(Value::as_array) {
            let spans = spans
                .iter()
                .filter(|span| span.get("suggested_replacement").is_some())
                .collect();
            groups.push((parent, spans));
        }
        for child in message
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let label = child
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or(parent);
            if let Some(spans) = child.get("spans").and_then(Value::as_array) {
                let spans = spans
                    .iter()
                    .filter(|span| span.get("suggested_replacement").is_some())
                    .collect::<Vec<_>>();
                if !spans.is_empty() {
                    groups.push((label, spans));
                }
            }
        }
        for (label, spans) in groups {
            let diagnostic = if code.is_empty() {
                label.to_string()
            } else {
                format!("{code}: {label}")
            };
            let mut files: BTreeMap<PathBuf, Vec<TextEdit>> = BTreeMap::new();
            let mut first_line = 0usize;
            let mut key = diagnostic.clone();
            for span in spans {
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
                key.push_str(&format!(
                    "|{file}:{line_start}:{column_start}:{line_end}:{column_end}:{replacement}"
                ));
                files.entry(root.join(file)).or_default().push(TextEdit {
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
            if !seen.insert(key.clone()) {
                continue;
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
            let insertion = edits.iter().all(|edit| {
                edit.edits
                    .iter()
                    .all(|change| change.range.start == change.range.end)
            });
            actions.push(RepairAction {
                id: format!("{:016x}", fnv1a64(key.as_bytes())),
                source: "compiler".to_string(),
                diagnostic,
                file: edits[0].path.clone(),
                line: first_line,
                insertion,
                edits,
                predicted_effect: None,
            });
        }
    }
    actions.sort_by(|left, right| {
        right
            .insertion
            .cmp(&left.insertion)
            .then_with(|| left.diagnostic.cmp(&right.diagnostic))
            .then_with(|| left.id.cmp(&right.id))
    });
    Ok(actions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_compiler_message_becomes_one_grounded_action() {
        let root = std::env::temp_dir().join(format!(
            "rheo-repair-cargo-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/main.rs"), "x = 1;\n").unwrap();
        let json = r#"{"reason":"compiler-message","message":{"level":"error","message":"cannot find value `x`","code":{"code":"E0425"},"spans":[{"file_name":"src/main.rs","line_start":1,"column_start":1,"line_end":1,"column_end":2,"suggested_replacement":"y"}]}}"#;
        let command = format!("printf '%s\\n' '{json}' 'not compiler json'");
        let actions = suggestions(&root, &command, SandboxPolicy::None).expect("suggestions");
        assert_eq!(actions.len(), 1, "{actions:?}");
        assert_eq!(actions[0].diagnostic, "E0425: cannot find value `x`");
        assert_eq!(actions[0].file, root.join("src/main.rs"));
        assert!(!actions[0].insertion);
        assert_eq!(actions[0].edits[0].edits[0].new_text, "y");
        let _ = fs::remove_dir_all(&root);
    }
}
