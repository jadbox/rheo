//! One candidate repair action, grounded in an observed diagnostic.

use plugin_api::FileEdit;
use rheo_reason::syntax::Span;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct RepairAction {
    pub id: String,
    pub source: String,
    pub diagnostic: String,
    pub file: PathBuf,
    pub line: usize,
    /// All edits insert text; additions come before replacements in search.
    pub insertion: bool,
    pub edits: Vec<FileEdit>,
    /// Optional predicted condition. The planner never trusts this; it
    /// re-observes after applying.
    pub predicted_effect: Option<String>,
}

impl RepairAction {
    pub fn span(&self) -> Span {
        Span::new(format!("{}:{}", self.file.display(), self.line + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn span_cites_the_one_based_line() {
        let action = RepairAction {
            id: "id".to_string(),
            source: "compiler".to_string(),
            diagnostic: "cannot find value".to_string(),
            file: PathBuf::from("src/main.rs"),
            line: 4,
            insertion: true,
            edits: Vec::new(),
            predicted_effect: None,
        };
        assert_eq!(&*action.span().source, "src/main.rs:5");
    }
}
