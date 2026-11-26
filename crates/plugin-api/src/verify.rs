//! One verifier capability: check a workspace, report diagnostics, propose a
//! repair. The driver chooses the first verifier that recognizes the root.

use crate::{EditStep, Plugin, SandboxPolicy};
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
    pub byte_start: Option<u64>,
    pub byte_end: Option<u64>,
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
pub struct CheckResult {
    pub label: String,
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
}

pub trait Verifier: Plugin {
    /// Whether this verifier knows how to check `root`.
    fn detects(&self, root: &Path) -> bool;
    fn check(&self, root: &Path, sandbox: SandboxPolicy) -> Result<CheckResult, String>;
    /// Propose at most one repair for the failed check.
    fn repair(&self, root: &Path, check: &CheckResult) -> Result<Option<EditStep>, String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_summary_cites_code_and_location() {
        let diagnostic = Diagnostic {
            message: "cannot find value".to_string(),
            code: Some("E0425".to_string()),
            file: Some(PathBuf::from("src/main.rs")),
            line: Some(4),
            column: Some(7),
            byte_start: None,
            byte_end: None,
            suggestions: Vec::new(),
        };
        assert_eq!(
            diagnostic.summary(),
            "error[E0425]: cannot find value (src/main.rs:4:7)"
        );
        let bare = Diagnostic {
            code: None,
            file: None,
            line: None,
            column: None,
            ..diagnostic
        };
        assert_eq!(bare.summary(), "error: cannot find value (compiler)");
    }
}
