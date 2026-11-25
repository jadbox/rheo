//! One prompt router.
//!
//! The prompt carries the intent; the handlers carry the flags. This module is
//! the single answer to `Question | Repair | Construct | Action | Unsupported`
//! for the CLI front door. A new action family must add a classification row,
//! not another `if` in every caller.

use crate::plugin_host::code_intent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Intent {
    Question,
    Repair,
    Construct,
    Action,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Request {
    Question { prompt: String },
    Repair { prompt: String },
    Construct { prompt: String },
    Action { prompt: String },
    Unsupported { prompt: String },
}

impl Request {
    pub(crate) fn intent(&self) -> Intent {
        match self {
            Self::Question { .. } => Intent::Question,
            Self::Repair { .. } => Intent::Repair,
            Self::Construct { .. } => Intent::Construct,
            Self::Action { .. } => Intent::Action,
            Self::Unsupported { .. } => Intent::Unsupported,
        }
    }
}

/// Classify one prompt. The order is the contract:
/// repair, attested construction, command/LSP action, unsupported code,
/// ordinary question.
pub(crate) fn classify(prompt: &str) -> Request {
    let prompt = prompt.trim().to_string();
    if is_repair(&prompt) {
        return Request::Repair { prompt };
    }
    // A contextual how-to (`How do I make a file...`) is still an action.
    // Strip the question wrapper before asking the planners.
    let routed = crate::plugin_host::clean_action_prompt(&prompt);
    if rheo_build::recognizes(&routed) {
        return Request::Construct { prompt };
    }
    if plugin_bash::recognizes(&routed) || plugin_lsp::detects(&routed) {
        return Request::Action { prompt };
    }
    if code_intent(&routed) {
        return Request::Unsupported { prompt };
    }
    Request::Question { prompt }
}

/// Imperative repair intent. A question is never a repair, even if it contains
/// `fix` or `broken`.
pub(crate) fn is_repair(prompt: &str) -> bool {
    let prompt = prompt.trim();
    if prompt.is_empty() || prompt.ends_with('?') {
        return false;
    }
    let lower = prompt.to_lowercase();
    let first = lower.split_whitespace().next().unwrap_or("");
    if matches!(
        first,
        "how"
            | "why"
            | "what"
            | "where"
            | "when"
            | "who"
            | "which"
            | "should"
            | "can"
            | "could"
            | "would"
            | "is"
            | "are"
            | "do"
            | "does"
    ) {
        return false;
    }
    lower.split_whitespace().take(5).any(|word| {
        matches!(
            word,
            "fix" | "repair" | "broken" | "panic" | "fail" | "fails" | "failing"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{Intent, classify};

    #[test]
    fn the_golden_route_table_is_stable() {
        let cases = [
            ("What is ownership?", Intent::Question),
            ("What are the qualities of a mouse?", Intent::Question),
            ("Fix the failing request", Intent::Repair),
            ("Please repair the broken import", Intent::Repair),
            ("How do I fix the failing request?", Intent::Question),
            ("Why does it fail", Intent::Question),
            ("create a folder called test", Intent::Action),
            (
                "make a rust function named list_html that returns a string that contains an html list with items cat, dog",
                Intent::Construct,
            ),
            (
                "Import Bevy crate in a new rust project that creates a window",
                Intent::Unsupported,
            ),
            ("rename add to sum in src/lib.rs", Intent::Action),
        ];
        for (prompt, expected) in cases {
            assert_eq!(classify(prompt).intent(), expected, "{prompt}");
        }
    }
}
