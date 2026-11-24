//! The plugin protocol shared by the rheo CLI host and its statically linked
//! plugins.
//!
//! A plugin declares one capability at a time: normalization, pre-ledger
//! resolution, fallback resolution, command help, action planning, or
//! verification. The host registers each capability separately, so adding a
//! new hook does not grow a grab-bag trait on every plugin. Contexts here carry
//! only host-neutral types; a plugin crate never depends on another plugin.

use std::path::Path;

/// How a command step is isolated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SandboxPolicy {
    /// Require `bwrap`. Refuse when it is absent.
    #[default]
    Bwrap,
    /// Run directly. This is an explicit opt-out, never a silent fallback.
    None,
}

impl SandboxPolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bwrap => "bwrap",
            Self::None => "none",
        }
    }
}

/// The one identity every capability shares.
pub trait Plugin: Send + Sync {
    fn name(&self) -> &'static str;
}

/// `(source, quote)` for a command flag or document line.
pub type Basis = (String, String);

/// One page of an optional evidence document used for plan provenance.
#[derive(Debug, Clone)]
pub struct Page {
    pub number: usize,
    pub text: String,
}

/// `(source, matched lines/flags)` from a command's own help.
pub type HelpMatch = (String, Vec<(String, String)>);

/// A `--help` / `man` lookup: `(command, modifier) -> attested matches`.
pub type HelpLookup<'a> = dyn Fn(&str, &str) -> Option<HelpMatch> + 'a;

/// The question for a pre-ledger resolver (`calc`, `math-lp`). `document` is
/// the optional evidence text a reader may lend; the CLI leaves it empty.
pub struct PreContext<'a> {
    pub question: &'a str,
    pub document: Option<&'a str>,
}

/// A resolved pre-ledger answer, with its machine-readable projection.
pub struct PluginAnswer {
    pub text: String,
    pub json: String,
    pub exit: u8,
}

/// Historical name for a pre-ledger answer.
pub type PreOutput = PluginAnswer;

/// A question that fell through to the cited-command-help fallback.
pub struct FallbackContext<'a> {
    pub question: &'a str,
    pub document: Option<&'a str>,
    pub suggest: bool,
}

#[derive(Debug, Clone)]
pub struct FallbackOutput {
    pub source: String,
    pub lines: Vec<(String, String)>,
    /// A suggested template `(text, basis source, reason)`; never observed.
    pub suggestion: Option<(String, String, String)>,
}

/// Prompt normalization before routing.
pub trait NormalizePlugin: Plugin {
    fn normalize(&self, question: &str) -> Option<String>;
}

/// Exact pre-ledger resolution. The answer projection is the registry's choice:
/// the CLI uses [`PluginAnswer`]; the reader uses its typed `Reply`.
pub trait PrePlugin: Plugin {
    type Answer;
    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<Self::Answer>;
}

/// Cited external-source fallback after the ledger is unknown.
pub trait FallbackPlugin: Plugin {
    fn resolve_fallback(&self, ctx: &FallbackContext<'_>) -> Option<FallbackOutput>;
}

/// Post-answer annotation. The reader uses it; the CLI has no refine stage.
pub trait RefinePlugin: Plugin {
    type Answer;
    fn refine_reply(&self, question: &str, answer: &mut Self::Answer, document: Option<&str>);
}

/// Command `--help`/`man` lookup used by action planning.
pub trait HelpProvider: Plugin {
    fn lookup_command_flags(
        &self,
        cmd: &str,
        modifier: &str,
    ) -> Option<(String, Vec<(String, String)>)>;
}

/// Everything an action planner may read. `pages` is optional evidence;
/// `help` is the host-supplied command-help capability.
pub struct ActionContext<'a> {
    pub prompt: &'a str,
    pub root: &'a Path,
    pub pages: &'a [Page],
    /// The one document explicitly in scope, when the client supplied it.
    pub document: Option<&'a str>,
    pub help: &'a HelpLookup<'a>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basis_and_pages_are_plain_data() {
        let basis: Basis = ("p1".to_string(), "line".to_string());
        assert_eq!(basis.0, "p1");
        let page = Page {
            number: 1,
            text: "text".to_string(),
        };
        assert_eq!(page.text, "text");
    }
}

mod action;
mod edit;
mod json;
mod step;
mod text;
mod verify;
mod write;

pub use action::{
    ActionPlugin, Claim, ClausePlanner, PlanFailure, ReportStep, edit_plan, one, split_clauses,
};
pub use edit::{
    Applied, BatchEdit, EditStep, apply, apply_many, basis_json, coalesce, make_file_edit,
};
pub use json::Json;
pub use step::{CheckReport, CommandOutput, Plan, StepHost, StepKind, StepOutcome};
pub use text::{FileEdit, Position, Range, TextEdit, offset_of, position_of, text_at};
pub use verify::{CheckResult, Diagnostic, Suggestion, Verifier};
pub use write::{Previous, WriteStep};

/// Short, single-line quote for approval reports.
pub fn compact_quote(quote: &str) -> String {
    let trimmed = quote.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.chars().count() <= 80 {
        trimmed
    } else {
        let prefix: String = trimmed.chars().take(77).collect();
        format!("{prefix}…")
    }
}
