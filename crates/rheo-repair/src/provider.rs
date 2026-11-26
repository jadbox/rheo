//! Candidate providers for the repair search.

use crate::action::RepairAction;
use crate::cargo;
use plugin_api::SandboxPolicy;
use plugin_lsp::json::Value;
use plugin_lsp::{LanguageProfile, Position, Range, Session};
use rheo_reason::canonical::fnv1a64;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub trait Provider {
    fn actions(&self, root: &Path) -> Result<Vec<RepairAction>, String>;
}

/// Compiler suggestions, the first provider.
pub struct CompilerProvider {
    pub command: String,
    pub sandbox: SandboxPolicy,
}

impl Provider for CompilerProvider {
    fn actions(&self, root: &Path) -> Result<Vec<RepairAction>, String> {
        cargo::suggestions(root, &self.command, self.sandbox)
    }
}

/// A provider over actions already observed in one state. Used by adapters
/// that cannot re-query cheaply.
pub struct StaticProvider {
    pub actions: Vec<RepairAction>,
}

impl Provider for StaticProvider {
    fn actions(&self, _root: &Path) -> Result<Vec<RepairAction>, String> {
        Ok(self.actions.clone())
    }
}

/// LSP diagnostics and code actions for the current state.
pub struct LspProvider {
    session: RefCell<Session>,
}

impl LspProvider {
    pub fn new(root: &Path, profile: LanguageProfile) -> Result<Self, String> {
        Ok(Self {
            session: RefCell::new(Session::open_with(root, profile)?),
        })
    }
}

impl Provider for LspProvider {
    fn actions(&self, root: &Path) -> Result<Vec<RepairAction>, String> {
        let mut session = self.session.borrow_mut();
        let profile = session.profile();
        let mut files = Vec::new();
        walk(root, &mut files, profile.extension)?;
        files.sort();
        files.truncate(32);
        let mut actions = Vec::new();
        let mut seen = BTreeSet::new();
        for file in files {
            let diagnostics = match session.diagnostics(&file) {
                Ok(diagnostics) => diagnostics,
                Err(_) => continue,
            };
            for diagnostic in diagnostics.iter().take(8) {
                let range = diagnostic_range(diagnostic);
                let offered = match session.code_actions(&file, range, diagnostic) {
                    Ok(offered) => offered,
                    Err(_) => continue,
                };
                for action in offered.into_iter().take(4) {
                    if action.edits.is_empty() {
                        continue;
                    }
                    let key = format!(
                        "{}|{}|{}|{}",
                        action.title,
                        file.display(),
                        range.start.line,
                        action.edits.len()
                    );
                    if !seen.insert(key.clone()) {
                        continue;
                    }
                    let insertion = action.edits.iter().all(|edit| {
                        edit.edits
                            .iter()
                            .all(|change| change.range.start == change.range.end)
                    });
                    let first = &action.edits[0];
                    let line = first
                        .edits
                        .first()
                        .map(|change| change.range.start.line as usize)
                        .unwrap_or(range.start.line as usize);
                    actions.push(RepairAction {
                        id: format!("{:016x}", fnv1a64(key.as_bytes())),
                        source: "lsp".to_string(),
                        diagnostic: action.title,
                        file: first.path.clone(),
                        line,
                        insertion,
                        edits: action.edits,
                        predicted_effect: None,
                    });
                }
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
}

fn walk(root: &Path, out: &mut Vec<PathBuf>, extension: &str) -> Result<(), String> {
    for entry in fs::read_dir(root).map_err(|error| format!("{}: {error}", root.display()))? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            if matches!(
                name.as_str(),
                ".git" | ".rheo" | "target" | "node_modules" | "vendor" | "dist" | "build"
            ) {
                continue;
            }
            walk(&path, out, extension)?;
        } else if path
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|value| value == extension.trim_start_matches('.'))
        {
            out.push(path);
        }
    }
    Ok(())
}

fn diagnostic_range(diagnostic: &Value) -> Range {
    let start = diagnostic.get("range").and_then(|range| range.get("start"));
    let position = |value: Option<&Value>| Position {
        line: value
            .and_then(|value| value.get("line"))
            .and_then(|line| line.as_i64())
            .unwrap_or(0) as u32,
        character: value
            .and_then(|value| value.get("character"))
            .and_then(|character| character.as_i64())
            .unwrap_or(0) as u32,
    };
    let start = position(start);
    Range {
        start,
        end: position(diagnostic.get("range").and_then(|range| range.get("end"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_server_refuses_without_a_fallback() {
        const BOGUS: LanguageProfile = LanguageProfile {
            name: "none",
            server: "__rheo_missing_lsp_server__",
            server_args: &[],
            server_env: "RHEO_TEST_MISSING_LSP_SERVER_9F3A",
            language_id: "none",
            extension: ".none",
            index_label: "none",
            symbol_prefix: "#",
            ready_token: None,
            probe_open: "(",
            probe_indent: "",
            probe_close: ")",
        };
        let root = std::env::temp_dir().join(format!("rheo-repair-lsp-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        assert!(LspProvider::new(&root, BOGUS).is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
