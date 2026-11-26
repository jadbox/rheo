//! Post-edit verification: run `cargo check`, parse compiler diagnostics, and
//! turn machine-applicable suggestions into a repair edit.
//!
//! The compiler is the oracle. A suggestion is applied only when rustc marks it
//! machine-applicable or reports it as a `help` span (the E0384 "make mutable"
//! shape). Everything else is printed and the plan stops rather than guessing.

use plugin_api::{CheckResult, Diagnostic, EditStep, Plugin, SandboxPolicy, Suggestion, Verifier};
use plugin_bash::{Executor, Step};
use plugin_lsp::json::Value;
use plugin_lsp::{FileEdit, Range, TextEdit, make_file_edit, position_of};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The Cargo verifier: `cargo check` is the oracle for a Rust workspace.
pub struct CargoVerifier;

impl Plugin for CargoVerifier {
    fn name(&self) -> &'static str {
        "cargo"
    }
}

impl Verifier for CargoVerifier {
    fn detects(&self, root: &Path) -> bool {
        root.join("Cargo.toml").is_file()
    }

    fn check(&self, root: &Path, sandbox: SandboxPolicy) -> Result<CheckResult, String> {
        cargo_check(root, sandbox)
    }

    fn repair(&self, root: &Path, check: &CheckResult) -> Result<Option<EditStep>, String> {
        if let Some(fix) = repair(root, check)? {
            return Ok(Some(fix));
        }
        lsp_repair(root, check)
    }
}

fn span(diagnostic: &Diagnostic, root: &Path) -> Option<(PathBuf, Range)> {
    let file = diagnostic.file.as_ref()?;
    let start = diagnostic.byte_start?;
    let end = diagnostic.byte_end?;
    let path = resolve(root, file).ok()?;
    let text = std::fs::read_to_string(&path).ok()?;
    Some((
        path,
        Range {
            start: position_of(&text, start as usize),
            end: position_of(&text, end as usize),
        },
    ))
}

/// Run `cargo check --message-format=json` in the workspace sandbox.
pub fn cargo_check(root: &Path, sandbox: SandboxPolicy) -> Result<CheckResult, String> {
    if !plugin_bash::command_on_path("cargo") {
        return Err("cargo is not on PATH; cannot verify the edit".to_string());
    }
    let step = Step {
        command: "cargo check --message-format=json".to_string(),
        basis: None,
        checks: Vec::new(),
    };
    let mut executor = Executor::with_policy(root, sandbox);
    executor.run_step(root, &step)?;
    let diagnostics = parse_diagnostics(&executor.stdout);
    if executor.exit != 0 && diagnostics.is_empty() {
        return Err(format!(
            "cargo check failed without compiler diagnostics: {}",
            executor.stderr.trim()
        ));
    }
    Ok(CheckResult {
        label: "cargo check".to_string(),
        ok: executor.exit == 0,
        diagnostics,
    })
}

/// Build one repair edit from accepted suggestions, or `None` when rustc did
/// not offer a fix.
pub fn repair(root: &Path, check: &CheckResult) -> Result<Option<EditStep>, String> {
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

/// Fall back to the language server's quick fixes when the compiler offered
/// none. The request is standard LSP (`textDocument/codeAction`, `only:
/// quickfix`); only the diagnostic source is Rust-specific.
pub fn lsp_repair(root: &Path, check: &CheckResult) -> Result<Option<EditStep>, String> {
    if check.diagnostics.is_empty() {
        return Ok(None);
    }
    let mut session = plugin_lsp::Session::open(root)?;
    let mut chosen = None;
    for diagnostic in &check.diagnostics {
        let Some((path, range)) = span(diagnostic, root) else {
            continue;
        };
        let value = diagnostic_value(diagnostic, range);
        let actions = session.code_actions(&path, range, &value)?;
        if let Some(action) = choose_action(diagnostic, &actions) {
            chosen = Some((action.clone(), diagnostic.message.clone()));
            break;
        }
    }
    session.shutdown();
    let Some((action, message)) = chosen else {
        return Ok(None);
    };
    Ok(Some(EditStep {
        title: format!("apply `{}`", action.title),
        files: action.edits,
        basis: Some(("lsp".to_string(), message)),
    }))
}

fn choose_action<'a>(
    diagnostic: &Diagnostic,
    actions: &'a [plugin_lsp::CodeAction],
) -> Option<&'a plugin_lsp::CodeAction> {
    if actions.is_empty() {
        return None;
    }
    if let Some(preferred) = actions.iter().find(|action| action.preferred) {
        return Some(preferred);
    }
    // The request asks for imports when it can; a "Qualify with" action also
    // compiles, but the import is the intended, reusable fix.
    let imports: Vec<&plugin_lsp::CodeAction> = actions
        .iter()
        .filter(|action| action.title.to_ascii_lowercase().starts_with("import "))
        .collect();
    let pool: Vec<&plugin_lsp::CodeAction> = if imports.is_empty() {
        actions.iter().collect()
    } else {
        imports
    };
    // Import fixes often arrive as several candidates; prefer the shortest
    // edit that mentions the unresolved name (`std::fs` over `std::os::linux::fs`).
    if let Some(identifier) = backticked_identifier(&diagnostic.message) {
        let mut candidates: Vec<(&&plugin_lsp::CodeAction, usize)> = pool
            .iter()
            .filter_map(|action| {
                let text = action_text(action);
                (text.contains(&identifier)).then_some((action, text.len()))
            })
            .collect();
        candidates.sort_by_key(|(_, length)| *length);
        if let Some((action, _)) = candidates.first() {
            return Some(*action);
        }
    }
    pool.first().copied()
}

fn backticked_identifier(message: &str) -> Option<String> {
    for key in [
        "module", "crate", "type", "value", "function", "method", "trait", "macro", "constant",
        "variable", "struct", "enum",
    ] {
        let needle = format!("{key} `");
        if let Some(position) = message.find(&needle) {
            let start = position + needle.len();
            if let Some(end) = message[start..].find('`') {
                let text = &message[start..start + end];
                if !text.is_empty() {
                    return Some(text.to_string());
                }
            }
        }
    }
    let start = message.find('`')? + 1;
    let end = message[start..].find('`')? + start;
    let text = &message[start..end];
    (!text.is_empty()).then(|| text.to_string())
}

fn action_text(action: &plugin_lsp::CodeAction) -> String {
    action
        .edits
        .iter()
        .flat_map(|file| file.edits.iter())
        .map(|edit| edit.new_text.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn diagnostic_value(diagnostic: &Diagnostic, range: Range) -> Value {
    let mut fields = vec![
        ("range", range_value(range)),
        ("severity", Value::number(1)),
        ("source", Value::string("rustc")),
        ("message", Value::string(&diagnostic.message)),
    ];
    if let Some(code) = &diagnostic.code {
        fields.push(("code", Value::string(code)));
    }
    Value::object(fields)
}

fn range_value(range: Range) -> Value {
    Value::object(vec![
        (
            "start",
            Value::object(vec![
                ("line", Value::number(range.start.line)),
                ("character", Value::number(range.start.character)),
            ]),
        ),
        (
            "end",
            Value::object(vec![
                ("line", Value::number(range.end.line)),
                ("character", Value::number(range.end.character)),
            ]),
        ),
    ])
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
        let byte_start = primary
            .and_then(|span| span.get("byte_start"))
            .and_then(Value::as_i64)
            .map(|offset| offset.max(0) as u64);
        let byte_end = primary
            .and_then(|span| span.get("byte_end"))
            .and_then(Value::as_i64)
            .map(|offset| offset.max(0) as u64);
        diagnostics.push(Diagnostic {
            message: text,
            code,
            file,
            line,
            column,
            byte_start,
            byte_end,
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
    fn chooses_the_shortest_import_fix() {
        let action = |text: &str| plugin_lsp::CodeAction {
            title: text.to_string(),
            kind: Some("quickfix".to_string()),
            preferred: false,
            edits: vec![plugin_lsp::FileEdit {
                path: PathBuf::from("src/lib.rs"),
                edits: vec![plugin_lsp::TextEdit {
                    range: Range {
                        start: plugin_lsp::Position {
                            line: 0,
                            character: 0,
                        },
                        end: plugin_lsp::Position {
                            line: 0,
                            character: 0,
                        },
                    },
                    new_text: text.to_string(),
                }],
                previews: Vec::new(),
            }],
        };
        let diagnostic = Diagnostic {
            message: "cannot find module or crate `fs` in this scope".to_string(),
            code: Some("E0433".to_string()),
            file: None,
            line: None,
            column: None,
            byte_start: None,
            byte_end: None,
            suggestions: Vec::new(),
        };
        let long = action("use std::os::linux::fs;\n\n");
        let short = action("use std::fs;\n\n");
        let actions = [long, short];
        let chosen = choose_action(&diagnostic, &actions).expect("action");
        assert_eq!(action_text(chosen), "use std::fs;\n\n");
    }

    #[test]
    fn lsp_repair_uses_a_quick_fix() {
        if !std::process::Command::new("rust-analyzer")
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
        {
            if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
                panic!("RHEO_REQUIRE_INPUTS is set but rust-analyzer is not installed");
            }
            eprintln!("skip: rust-analyzer not installed");
            return;
        }
        let root = crate::workspace_root()
            .join("tmpagent")
            .join(format!("repair-lsp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).expect("src");
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"repair_lsp\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .expect("manifest");
        let source = "pub fn save() { let _ = fs::write(\"x\", \"y\"); }\n";
        std::fs::write(root.join("src/lib.rs"), source).expect("lib");
        let start = source.find("fs::").expect("fs") as u64;
        let check = CheckResult {
            label: "cargo check".to_string(),
            ok: false,
            diagnostics: vec![Diagnostic {
                message: "cannot find module or crate `fs` in this scope".to_string(),
                code: Some("E0433".to_string()),
                file: Some(PathBuf::from("src/lib.rs")),
                line: Some(1),
                column: Some(start as u32 + 1),
                byte_start: Some(start),
                byte_end: Some(start + 2),
                suggestions: Vec::new(),
            }],
        };
        let fix = lsp_repair(&root, &check).expect("lsp repair").expect("fix");
        assert_eq!(
            fix.basis.as_ref().map(|basis| basis.0.as_str()),
            Some("lsp")
        );
        plugin_lsp::apply(&root, &fix).expect("apply");
        let text = std::fs::read_to_string(root.join("src/lib.rs")).expect("lib");
        assert!(text.contains("use std::fs;"), "{text}");
        let status = std::process::Command::new("cargo")
            .args(["check", "--quiet"])
            .current_dir(&root)
            .status()
            .expect("cargo check");
        assert!(status.success());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ignores_non_errors_and_non_json() {
        let text = "warning: something\n{\"reason\":\"compiler-message\",\"message\":{\"level\":\"warning\"}}\nnot json";
        assert!(parse_diagnostics(text).is_empty());
    }

    fn temp_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "rheo-repair-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(root.join("src")).unwrap();
        root
    }

    #[test]
    fn cargo_check_observes_an_error_and_its_diagnostics() {
        let root = temp_root("cargo-check");
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"rheo-check-probe\"\nversion = \"0.0.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(
            root.join("src/main.rs"),
            "fn main() { let x: u32 = \"x\"; }\n",
        )
        .unwrap();
        let check = cargo_check(&root, SandboxPolicy::None).expect("cargo check");
        assert!(!check.ok, "{check:?}");
        assert!(!check.diagnostics.is_empty(), "{check:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_machine_applicable_suggestion_becomes_one_edit() {
        let root = temp_root("repair-edit");
        std::fs::write(root.join("src/main.rs"), "let x = 1;\n").unwrap();
        let file = PathBuf::from("src/main.rs");
        let check = CheckResult {
            label: "cargo check".to_string(),
            ok: false,
            diagnostics: vec![Diagnostic {
                message: "mismatched types".to_string(),
                code: Some("E0308".to_string()),
                file: Some(file.clone()),
                line: Some(1),
                column: Some(9),
                byte_start: Some(8),
                byte_end: Some(9),
                suggestions: vec![Suggestion {
                    file,
                    byte_start: 8,
                    byte_end: 9,
                    replacement: "2".to_string(),
                    applicability: Some("MachineApplicable".to_string()),
                    level: "error".to_string(),
                }],
            }],
        };
        let step = repair(&root, &check).expect("repair").expect("one edit");
        assert_eq!(step.title, "fix 1 compiler error");
        assert_eq!(
            step.basis.as_ref().map(|basis| basis.0.as_str()),
            Some("rustc")
        );
        assert_eq!(step.files.len(), 1);
        assert_eq!(step.files[0].edits[0].new_text, "2");
        let _ = std::fs::remove_dir_all(&root);
    }
}
