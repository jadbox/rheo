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

/// A courtesy around a question, or a courtesy alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formality {
    Greeting,
    Thanks,
    Farewell,
}

const GREETINGS: [&str; 8] = [
    "hello",
    "hi",
    "hey",
    "greetings",
    "good morning",
    "good afternoon",
    "good evening",
    "howdy",
];
const THANKS: [&str; 3] = ["thanks", "thank you", "much appreciated"];
const FAREWELLS: [&str; 6] = [
    "goodbye",
    "good bye",
    "bye",
    "see you",
    "farewell",
    "good night",
];

/// Cues long enough to strip from the front without swallowing a word
/// (`hi story` is not a greeting).
const PREFIXES: [&str; 7] = [
    "hello",
    "greetings",
    "good morning",
    "good afternoon",
    "good evening",
    "thank you",
    "please",
];

/// The courtesy a prompt is, when it is one and nothing else. A greeting may
/// carry the engine's name or `there` (`hello Rheo`, `hi there`).
pub fn formality_only(question: &str) -> Option<Formality> {
    let text = question
        .trim()
        .trim_end_matches(['.', '!', '?', ','])
        .trim()
        .to_ascii_lowercase();
    let bare = |cue: &str| {
        text.strip_prefix(cue)
            .is_some_and(|rest| matches!(rest.trim(), "" | "rheo" | "there" | "rheo there"))
    };
    if GREETINGS.iter().any(|cue| bare(cue)) {
        return Some(Formality::Greeting);
    }
    if THANKS.iter().any(|cue| bare(cue)) {
        return Some(Formality::Thanks);
    }
    if FAREWELLS.iter().any(|cue| bare(cue)) {
        return Some(Formality::Farewell);
    }
    None
}

/// Strip leading courtesies from a question, keeping the question. `None`
/// when nothing was stripped or only a courtesy was left (which
/// [`formality_only`] answers instead).
pub fn strip_formality(question: &str) -> Option<String> {
    let mut rest = question.trim().to_string();
    let mut changed = false;
    loop {
        let lowered = rest.to_ascii_lowercase();
        let Some(cue) = PREFIXES.iter().find(|cue| {
            lowered
                .strip_prefix(**cue)
                .is_some_and(|after| after.chars().next().is_none_or(|ch| !ch.is_alphanumeric()))
        }) else {
            break;
        };
        let after = rest[cue.len()..].trim_start_matches(|ch: char| {
            ch.is_whitespace() || matches!(ch, ',' | '.' | '!' | '?' | ':' | ';')
        });
        if after.is_empty() {
            break;
        }
        rest = after.to_string();
        changed = true;
    }
    changed.then_some(rest)
}

/// The declared reply to a courtesy. Not a document claim; no span.
pub fn formality_reply(formality: Formality) -> &'static str {
    match formality {
        Formality::Greeting => "Hello. I am Rheo. Ask me about a document, or about myself.",
        Formality::Thanks => "You are welcome.",
        Formality::Farewell => "Goodbye. The ledger remains available.",
    }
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
pub use text::{FileEdit, Position, Range, TextEdit, apply_edits, offset_of, position_of, text_at};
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

/// One immutable document, parsed once: its text, a stable hash, and its pages.
/// Every projection (reasoner evidence, code finder, form oracle) reads the
/// same pages and the same hash, so a certificate can name the exact source.
#[derive(Debug, Clone)]
pub struct Source {
    name: String,
    text: String,
    hash: u64,
    pages: Vec<Page>,
}

impl Source {
    /// Split page-marked text (`\f=== page N ===`) into pages. The page marker
    /// is the extractor's own convention; a source without markers is one page.
    pub fn new(name: &str, text: &str) -> Self {
        let mut pages = Vec::new();
        let mut next = 1usize;
        for chunk in text.split('\u{c}') {
            let chunk = chunk.trim_start_matches('\n');
            let (number, body) = match chunk.strip_prefix("=== page ") {
                Some(rest) => match rest.find(" ===") {
                    Some(end) => {
                        let number = rest[..end].trim().parse().unwrap_or(next);
                        (number, &rest[end + 4..])
                    }
                    None => (next, chunk),
                },
                None => (next, chunk),
            };
            let body = body
                .lines()
                .filter(|line| !line.trim_start().starts_with("file:///"))
                .collect::<Vec<_>>()
                .join("\n");
            if !body.trim().is_empty() {
                next = number + 1;
                pages.push(Page { number, text: body });
            }
        }
        Self {
            name: name.to_string(),
            hash: fnv1a64(text.as_bytes()),
            text: text.to_string(),
            pages,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    pub fn page(&self, number: usize) -> Option<&Page> {
        self.pages.iter().find(|page| page.number == number)
    }

    pub fn hash(&self) -> u64 {
        self.hash
    }

    pub fn hash_hex(&self) -> String {
        format!("{:016x}", self.hash)
    }

    /// Whether a page attests `quote`, ignoring line-wrap whitespace.
    pub fn page_has(&self, number: usize, quote: &str) -> bool {
        let Some(page) = self.page(number) else {
            return false;
        };
        normalized(&page.text).contains(&normalized(quote))
    }
}

/// The extractor and the reader both use FNV-1a; this keeps the certificate
/// hash stable without pulling the engine into the plugin protocol.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn normalized(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod source_tests {
    use super::*;

    #[test]
    fn a_source_splits_pages_and_hashes_its_text() {
        let source = Source::new(
            "book",
            "=== page 3 ===\nFilename: main.rs\nfn main() {}\n\u{c}=== page 4 ===\nhello\n",
        );
        assert_eq!(source.name(), "book");
        assert_eq!(
            source.text(),
            "=== page 3 ===\nFilename: main.rs\nfn main() {}\n\u{c}=== page 4 ===\nhello\n"
        );
        assert_eq!(source.pages().len(), 2);
        assert_eq!(
            source.page(3).map(|p| p.text.contains("fn main")),
            Some(true)
        );
        assert!(source.page_has(3, "Filename: main.rs"));
        assert!(!source.page_has(4, "Filename"));
        assert_eq!(source.hash_hex().len(), 16);
        assert_eq!(
            source.hash(),
            Source::new(
                "other",
                "=== page 3 ===\nFilename: main.rs\nfn main() {}\n\u{c}=== page 4 ===\nhello\n"
            )
            .hash()
        );
    }
}

#[cfg(test)]
mod api_tests {
    use super::*;

    #[test]
    fn courtesies_are_a_closed_set() {
        assert_eq!(formality_only("Hello!"), Some(Formality::Greeting));
        assert_eq!(formality_only("hello Rheo"), Some(Formality::Greeting));
        assert_eq!(formality_only("thanks"), Some(Formality::Thanks));
        assert_eq!(formality_only("goodbye"), Some(Formality::Farewell));
        assert_eq!(formality_only("hello what is Germany?"), None);
        assert_eq!(
            strip_formality("Hello, what is Germany?").as_deref(),
            Some("what is Germany?")
        );
        assert_eq!(
            strip_formality("Please explain the order.").as_deref(),
            Some("explain the order.")
        );
        assert_eq!(strip_formality("history of Germany"), None);
        assert_eq!(strip_formality("hello"), None);
    }

    #[test]
    fn sandbox_labels_and_compact_quotes_are_stable() {
        assert_eq!(SandboxPolicy::Bwrap.label(), "bwrap");
        assert_eq!(SandboxPolicy::None.label(), "none");
        assert_eq!(compact_quote("  a \n b "), "a b");
        assert_eq!(compact_quote(&"x".repeat(90)).chars().count(), 78);
    }
}
