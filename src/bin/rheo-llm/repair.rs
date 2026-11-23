//! Post-edit verification: run `cargo check`, parse compiler diagnostics, and
//! turn machine-applicable suggestions into a repair edit.
//!
//! The compiler is the oracle. A suggestion is applied only when rustc marks it
//! machine-applicable or reports it as a `help` span (the E0384 "make mutable"
//! shape). Everything else is printed and the plan stops rather than guessing.

use plugin_bash::{Executor, Step};
use plugin_lsp::json::Value;
use plugin_lsp::{EditStep, FileEdit, Range, TextEdit, make_file_edit, position_of};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Suggestion {
    pub file: PathBuf,
    pub byte_start: u64,
    pub byte_end: u64,
    pub replacement: String,
    pub applicability: Option<String>,
    pub level: String,
}

#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub message: String,
    pub code: Option<String>,
    pub file: Option<PathBuf>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub suggestions: Vec<Suggestion>,
}

impl Diagnostic {
    pub fn summary(&self) -> String {
        let code = self
            .code
            .as_ref()
            .map(|code| format!("[{code}]"))
            .unwrap_or_default();
        let location = self
            .file
            .as_ref()
            .map(|file| {
                format!(
                    "{}:{}:{}",
                    file.display(),
                    self.line.unwrap_or(0),
                    self.column.unwrap_or(0)
                )
            })
            .unwrap_or_else(|| "compiler".to_string());
        format!("error{code}: {} ({location})", self.message)
    }
}

#[derive(Debug, Clone)]
pub struct Check {
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
}

/// Run `cargo check --message-format=json` in the workspace sandbox.
pub fn cargo_check(root: &Path) -> Result<Check, String> {
    if !plugin_bash::command_on_path("cargo") {
        return Err("cargo is not on PATH; cannot verify the edit".to_string());
    }
    let step = Step {
        command: "cargo check --message-format=json".to_string(),
        basis: None,
        checks: Vec::new(),
    };
    let mut executor = Executor::new(root);
    executor.run_step(root, &step)?;
    let diagnostics = parse_diagnostics(&executor.stdout);
    if executor.exit != 0 && diagnostics.is_empty() {
        return Err(format!(
            "cargo check failed without compiler diagnostics: {}",
            executor.stderr.trim()
        ));
    }
    Ok(Check {
        ok: executor.exit == 0,
        diagnostics,
    })
}

/// Build one repair edit from accepted suggestions, or `None` when rustc did
/// not offer a fix.
pub fn repair(root: &Path, check: &Check) -> Result<Option<EditStep>, String> {
    let mut accepted: Vec<&Suggestion> = check
        .diagnostics
        .iter()
        .flat_map(|diagnostic| diagnostic.suggestions.iter())
        .filter(|suggestion| is_applicable(suggestion))
        .collect();
    if accepted.is_empty() {
        return Ok(None);
    }
    accepted.sort_by_key(|suggestion| {
        (
            suggestion.file.clone(),
            suggestion.byte_start,
            suggestion.byte_end,
        )
    });
    accepted.dedup_by(|a, b| {
        a.file == b.file
            && a.byte_start == b.byte_start
            && a.byte_end == b.byte_end
            && a.replacement == b.replacement
    });
    let mut by_file: BTreeMap<PathBuf, Vec<TextEdit>> = BTreeMap::new();
    let mut last_end: BTreeMap<PathBuf, u64> = BTreeMap::new();
    for suggestion in accepted {
        let path = resolve(root, &suggestion.file)?;
        // Keep the first suggestion in an overlap; rustc sometimes emits a
        // broad span and a narrower help for the same fix.
        if last_end
            .get(&path)
            .is_some_and(|end| suggestion.byte_start < *end)
        {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let start = position_of(&text, suggestion.byte_start as usize);
        let end = position_of(&text, suggestion.byte_end as usize);
        if start > end {
            continue;
        }
        by_file.entry(path.clone()).or_default().push(TextEdit {
            range: Range { start, end },
            new_text: suggestion.replacement.clone(),
        });
        last_end.insert(path, suggestion.byte_end);
    }
    if by_file.is_empty() {
        return Ok(None);
    }
    let files: Vec<FileEdit> = by_file
        .into_iter()
        .map(|(path, edits)| make_file_edit(&path, edits))
        .collect::<Result<Vec<_>, _>>()?;
    let first = check
        .diagnostics
        .iter()
        .find(|diagnostic| !diagnostic.suggestions.is_empty());
    Ok(Some(EditStep {
        title: format!(
            "fix {} compiler error{}",
            check.diagnostics.len(),
            if check.diagnostics.len() == 1 {
                ""
            } else {
                "s"
            }
        ),
        files,
        basis: first.map(|diagnostic| ("rustc".to_string(), diagnostic.message.clone())),
    }))
}

fn is_applicable(suggestion: &Suggestion) -> bool {
    match suggestion.applicability.as_deref() {
        Some("MachineApplicable") => true,
        // rustc reports the E0384 `mut` insertion as a `help` child with no
        // applicability field.
        None => suggestion.level == "help",
        _ => false,
    }
}

fn resolve(root: &Path, file: &Path) -> Result<PathBuf, String> {
    let candidate = if file.is_absolute() {
        file.to_path_buf()
    } else {
        root.join(file)
    };
    let canonical = candidate
        .canonicalize()
        .map_err(|error| format!("{}: {error}", candidate.display()))?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    if !canonical.starts_with(&root) {
        return Err(format!(
            "compiler suggestion for `{}` is outside the workspace",
            candidate.display()
        ));
    }
    Ok(canonical)
}

fn parse_diagnostics(stdout: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if !line.starts_with('{') {
            continue;
        }
        let Ok(value) = Value::parse(line) else {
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
            .unwrap_or("compiler error")
            .to_string();
        let code = message
            .get("code")
            .and_then(|code| code.get("code"))
            .and_then(Value::as_str)
            .map(str::to_string);
        let mut suggestions = Vec::new();
        collect_suggestions(message, "error", &mut suggestions);
        let primary = message
            .get("spans")
            .and_then(Value::as_array)
            .and_then(|spans| {
                spans
                    .iter()
                    .find(|span| span.get("is_primary").and_then(Value::as_bool) == Some(true))
                    .or_else(|| spans.first())
            });
        let file = primary
            .and_then(|span| span.get("file_name"))
            .and_then(Value::as_str)
            .map(PathBuf::from);
        let line = primary
            .and_then(|span| span.get("line_start"))
            .and_then(Value::as_i64)
            .map(|line| line as u32);
        let column = primary
            .and_then(|span| span.get("column_start"))
            .and_then(Value::as_i64)
            .map(|column| column as u32);
        diagnostics.push(Diagnostic {
            message: text,
            code,
            file,
            line,
            column,
            suggestions,
        });
    }
    diagnostics
}

fn collect_suggestions(value: &Value, level: &str, out: &mut Vec<Suggestion>) {
    if let Some(spans) = value.get("spans").and_then(Value::as_array) {
        for span in spans {
            let Some(replacement) = span.get("suggested_replacement").and_then(Value::as_str)
            else {
                continue;
            };
            let Some(file) = span.get("file_name").and_then(Value::as_str) else {
                continue;
            };
            let Some(start) = span.get("byte_start").and_then(Value::as_i64) else {
                continue;
            };
            let Some(end) = span.get("byte_end").and_then(Value::as_i64) else {
                continue;
            };
            let applicability = span
                .get("suggested_applicability")
                .and_then(Value::as_str)
                .map(str::to_string);
            out.push(Suggestion {
                file: PathBuf::from(file),
                byte_start: start.max(0) as u64,
                byte_end: end.max(0) as u64,
                replacement: replacement.to_string(),
                applicability,
                level: level.to_string(),
            });
        }
    }
    if let Some(children) = value.get("children").and_then(Value::as_array) {
        for child in children {
            let child_level = child.get("level").and_then(Value::as_str).unwrap_or(level);
            collect_suggestions(child, child_level, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_help_suggestion() {
        let line = r#"{"reason":"compiler-message","message":{"level":"error","message":"cannot assign twice to immutable variable `total`","code":{"code":"E0384"},"spans":[{"file_name":"src/lib.rs","line_start":3,"column_start":5,"is_primary":true}],"children":[{"level":"help","message":"consider making this binding mutable","spans":[{"file_name":"src/lib.rs","byte_start":44,"byte_end":44,"suggested_replacement":"mut "}]}]}}"#;
        let diagnostics = parse_diagnostics(line);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code.as_deref(), Some("E0384"));
        assert_eq!(diagnostics[0].suggestions.len(), 1);
        assert!(is_applicable(&diagnostics[0].suggestions[0]));
    }

    #[test]
    fn ignores_non_errors_and_non_json() {
        let text = "warning: something\n{\"reason\":\"compiler-message\",\"message\":{\"level\":\"warning\"}}\nnot json";
        assert!(parse_diagnostics(text).is_empty());
    }
}
