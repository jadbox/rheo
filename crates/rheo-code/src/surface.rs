//! Surface telos: the promises a program makes to its environment, the
//! realizations that answer them, and the binding between the two.
//!
//! A public function is a membrane, but a program's **surface** is the
//! interaction grammar the environment can invoke: a CLI verb, an HTTP route,
//! an exported API call, a game input. The declared grammar (help text, route
//! table, docs) is the promise; the dispatch and handlers are the realization.
//! LSP answers "is this name referenced?"; it cannot answer "does this promise
//! have a behavior?", "is this flag consumed into an effect?", or "is this
//! handler a hidden second surface?". This module names that gap.
//!
//! The first adapter is the Rust CLI: a usage line is a promise, a
//! `match Some("verb")` arm with a body is a realization, and an arm whose
//! body is only `Err(...)` is a **refusal** (a deliberate tombstone), not a
//! hidden command.

use std::collections::BTreeSet;

/// One interaction the surface declares: a promise to the environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Promise {
    pub key: String,
    pub kind: &'static str,
    pub cite: String,
}

/// One interaction the program answers. `kind` is `command` or `refusal`
/// (a tombstone that tells the environment the organ is gone).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Realization {
    pub key: String,
    pub kind: &'static str,
    pub cite: String,
}

/// The binding of one promise to one realization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Binding {
    /// The surface promises it and the program answers it.
    Coherent { key: String, cite: String },
    /// The surface promises it; no realization answers it.
    PromisedOnly { key: String, promise: String },
    /// The program answers it; the surface never promises it.
    Hidden { key: String, realization: String },
}

/// Bind promises to realizations by key. Refusals are maintained surface,
/// not hidden commands; a refused key is neither coherent nor hidden.
pub fn bind(promises: &[Promise], realizations: &[Realization]) -> Vec<Binding> {
    let promised: BTreeSet<&str> = promises.iter().map(|p| p.key.as_str()).collect();
    let realized: BTreeSet<&str> = realizations
        .iter()
        .filter(|r| r.kind != "refusal")
        .map(|r| r.key.as_str())
        .collect();
    let mut out = Vec::new();
    for promise in promises {
        if realized.contains(promise.key.as_str()) {
            out.push(Binding::Coherent {
                key: promise.key.clone(),
                cite: promise.cite.clone(),
            });
        } else {
            out.push(Binding::PromisedOnly {
                key: promise.key.clone(),
                promise: promise.cite.clone(),
            });
        }
    }
    for realization in realizations {
        if realization.kind == "refusal" {
            continue;
        }
        if !promised.contains(realization.key.as_str()) {
            out.push(Binding::Hidden {
                key: realization.key.clone(),
                realization: realization.cite.clone(),
            });
        }
    }
    out
}

/// The CLI's declared verbs: a usage line `rheo <verb> ...`. A quoted prompt,
/// a `<placeholder>`, or a leading flag is the simple form, not a verb.
pub fn cli_promises(path: &str, source: &str) -> Vec<Promise> {
    let mut out: Vec<Promise> = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let text = line.trim_start();
        let Some(rest) = text.strip_prefix("rheo ") else {
            continue;
        };
        let token = rest.split_whitespace().next().unwrap_or("");
        let key = match token {
            "--version" | "-V" => "version",
            "" => continue,
            _ if token.starts_with('-')
                || token.starts_with('<')
                || token.starts_with('"')
                || token.starts_with('\'') =>
            {
                continue;
            }
            _ if token
                .chars()
                .all(|ch| ch.is_ascii_lowercase() || ch == '-' || ch == '_') =>
            {
                token
            }
            _ => continue,
        };
        if out.iter().any(|promise| promise.key == key) {
            continue;
        }
        out.push(Promise {
            key: key.to_string(),
            kind: "cli",
            cite: format!("{path}:{}", index + 1),
        });
    }
    out
}

/// The CLI's realized verbs: a top-level `match raw.first()` arm
/// `Some("verb") => ...`. A body that only returns `Err(...)` is a refusal.
pub fn cli_realizations(path: &str, source: &str) -> Vec<Realization> {
    let Some(start) = source.find("fn run()") else {
        return Vec::new();
    };
    let end = source[start + 1..]
        .find("\nfn ")
        .map(|offset| start + 1 + offset)
        .unwrap_or(source.len());
    let body = &source[start..end];
    let lines: Vec<&str> = body.lines().collect();
    let mut out: Vec<Realization> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let text = line.trim_start();
        let Some(rest) = text.strip_prefix("Some(\"") else {
            continue;
        };
        let Some(quote) = rest.find('"') else {
            continue;
        };
        let key = &rest[..quote];
        if key.is_empty() {
            continue;
        }
        // The arm's body runs to the next `Some(` or `_ =>` line.
        let mut arm = String::new();
        for (offset, next) in lines[index..].iter().enumerate() {
            let trimmed = next.trim_start();
            if offset > 0 && (trimmed.starts_with("Some(") || trimmed.starts_with("_ =>")) {
                break;
            }
            arm.push_str(next);
            arm.push('\n');
        }
        let kind = if arm.contains("return Err(") && !arm.contains("return Ok(") && !arm.contains("::")
        {
            "refusal"
        } else {
            "command"
        };
        if out.iter().any(|realization| realization.key == key) {
            continue;
        }
        out.push(Realization {
            key: key.to_string(),
            kind,
            cite: format!("{path}:{}", index + 1),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELP: &str = r#"Usage:
  rheo "<question>" [--root DIR]          the simple question form
  rheo tool <verb> ...                    read/grep
  rheo ask <source> "<question>" [options]
  rheo -p "<question>" [<source>] [options]
  rheo receipt --ledger <path>
  rheo receipt --assess <FILE>
  rheo help [command]
  rheo --version
"#;

    const DISPATCH: &str = r#"fn run() -> Result<ExitCode, String> {
    match raw.first().map(String::as_str) {
        Some("help") => return help_command(&raw[1..]),
        Some("tool") => return tool::command(&raw[1..]),
        Some("ask") => return ask::ask_command(&raw[1..]),
        Some("receipt") => return receipt::receipt_command(&raw[1..]),
        Some("version") | Some("--version") | Some("-V") => {
            print_version();
            return Ok(ExitCode::SUCCESS);
        }
        Some("old") => {
            return Err("`rheo old` was removed".to_string());
        }
        Some("hidden") => return hidden::command(&raw[1..]),
        _ => {}
    }
    Ok(ExitCode::SUCCESS)
}

fn help_command(args: &[String]) -> Result<ExitCode, String> {
    Ok(ExitCode::SUCCESS)
}
"#;

    #[test]
    fn the_surface_binds_promises_to_realizations() {
        let promises = cli_promises("main.rs", HELP);
        let realizations = cli_realizations("main.rs", DISPATCH);
        let bindings = bind(&promises, &realizations);
        assert!(bindings.iter().any(|b| matches!(b, Binding::Coherent { key, .. } if key == "tool")));
        assert!(bindings.iter().any(|b| matches!(b, Binding::Coherent { key, .. } if key == "receipt")));
        assert!(!bindings.iter().any(|b| matches!(b, Binding::PromisedOnly { .. })));
        let hidden: Vec<&str> = bindings
            .iter()
            .filter_map(|b| match b {
                Binding::Hidden { key, .. } => Some(key.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(hidden, vec!["hidden"]);
    }

    #[test]
    fn a_refusal_is_not_a_hidden_command() {
        let promises = cli_promises("main.rs", HELP);
        let realizations = cli_realizations("main.rs", DISPATCH);
        assert!(realizations.iter().any(|r| r.key == "old" && r.kind == "refusal"));
        assert!(!bind(&promises, &realizations)
            .iter()
            .any(|b| matches!(b, Binding::Hidden { key, .. } if key == "old")));
    }

    #[test]
    fn a_promised_verb_with_no_arm_is_promised_only() {
        let promises = vec![Promise {
            key: "ghost".to_string(),
            kind: "cli",
            cite: "main.rs:1".to_string(),
        }];
        let bindings = bind(&promises, &[]);
        assert!(matches!(&bindings[0], Binding::PromisedOnly { key, .. } if key == "ghost"));
    }
}
