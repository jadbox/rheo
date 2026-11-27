//! One prompt router.
//!
//! The prompt carries the intent; the handlers carry the flags. This module is
//! the single answer to `Question | Repair | Construct | Action | Unsupported`
//! for the CLI front door. A new action family must add a classification row,
//! not another `if` in every caller.

use crate::plugin_host::code_intent;
use plugin_api::SandboxPolicy;
use std::path::PathBuf;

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

/// Flags whose value is the next argument. The shared parser preserves them
/// in `rest` for the handler that owns them.
const VALUE_FLAGS: &[&str] = &[
    "--profile",
    "--limit",
    "--against",
    "--through-page",
    "--through-scope",
    "--as-of",
    "--chapter",
    "--section",
    "--pages",
    "--scope-tag",
    "--retract",
    "--query-atom",
    "--answer-cert",
    "--cert",
    "--lexicon",
    "--top",
    "--cache-dir",
    "--document",
    "--test",
    "--roster",
    "--states",
    "--what-if",
    "--out",
    "--constants",
    "--map",
];

/// The common repair/front-door flags. A handler that needs its own flags
/// keeps them; it no longer copies these.
#[derive(Debug, Clone)]
pub(crate) struct Common {
    pub prompt: String,
    pub prompts: Vec<String>,
    pub positionals: Vec<String>,
    pub root: Option<PathBuf>,
    pub repro: Option<String>,
    pub session: Option<String>,
    pub symptom: Option<String>,
    pub json: bool,
    pub sandbox: SandboxPolicy,
    pub lsp: Option<String>,
    pub sarif: Option<String>,
    /// Where a repair run writes its candidate order, one JSON row each.
    pub trace: Option<String>,
    /// Wall-clock budget for one reproduction or dependency command.
    pub timeout: Option<u64>,
    /// Refuse before a repair if the volume has less free space than this.
    pub min_free_mb: Option<u64>,
    /// Handler-specific flags and their values, in order.
    pub rest: Vec<String>,
}

/// Parse the flags shared by `ask` repair and `-p`/`ask` prompts. Unknown flags
/// return `None`, so the caller can defer them to its own surface.
pub(crate) fn parse_common(args: &[String]) -> Result<Option<Common>, String> {
    let mut prompts = Vec::new();
    let mut positionals = Vec::new();
    let mut root = None;
    let mut repro = None;
    let mut session = None;
    let mut symptom = None;
    let mut json = false;
    let mut sandbox = SandboxPolicy::Bwrap;
    let mut lsp = None;
    let mut sarif = None;
    let mut trace = None;
    let mut timeout = None;
    let mut min_free_mb = None;
    let mut rest = Vec::new();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--" => {
                positionals.extend(args[index + 1..].iter().cloned());
                break;
            }
            "--root" => {
                root =
                    Some(PathBuf::from(args.get(index + 1).ok_or_else(|| {
                        "`--root` requires a directory".to_string()
                    })?));
                index += 2;
            }
            "--repro" => {
                repro = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--repro` requires a command".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--session" => {
                session = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--session` requires an id".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--symptom" => {
                symptom = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--symptom` requires text".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--lsp" => {
                lsp = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--lsp` requires a mode".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--trace" => {
                trace = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--trace` requires a file".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--sarif" => {
                sarif = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--sarif` requires a file or -".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "-p" | "--question" => {
                prompts.push(
                    args.get(index + 1)
                        .ok_or_else(|| "`-p` requires a prompt".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--timeout" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--timeout` requires seconds".to_string())?;
                let parsed: u64 = value
                    .parse()
                    .map_err(|_| "`--timeout` requires positive seconds".to_string())?;
                if parsed == 0 {
                    return Err("`--timeout` requires positive seconds".to_string());
                }
                timeout = Some(parsed);
                index += 2;
            }
            "--min-free-mb" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--min-free-mb` requires megabytes".to_string())?;
                let parsed: u64 = value
                    .parse()
                    .map_err(|_| "`--min-free-mb` requires positive megabytes".to_string())?;
                if parsed == 0 {
                    return Err("`--min-free-mb` requires positive megabytes".to_string());
                }
                min_free_mb = Some(parsed);
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--allow-unsandboxed" => {
                sandbox = SandboxPolicy::None;
                index += 1;
            }
            value if value.starts_with('-') => {
                if VALUE_FLAGS.contains(&value) {
                    let next = args
                        .get(index + 1)
                        .ok_or_else(|| format!("`{value}` requires a value"))?;
                    rest.push(value.to_string());
                    rest.push(next.clone());
                    index += 2;
                } else {
                    rest.push(value.to_string());
                    index += 1;
                }
            }
            value => {
                positionals.push(value.to_string());
                index += 1;
            }
        }
    }
    let prompt = if positionals.is_empty() {
        prompts.join(" ")
    } else {
        positionals.join(" ")
    };
    Ok(Some(Common {
        prompt,
        prompts,
        positionals,
        root,
        repro,
        session,
        symptom,
        json,
        sandbox,
        lsp,
        sarif,
        trace,
        timeout,
        min_free_mb,
        rest,
    }))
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
    fn the_flag_table_parses_repair_and_defers_ask_flags() {
        let args: Vec<String> = [
            "--root",
            "src",
            "--repro",
            "cargo check",
            "--lsp",
            "none",
            "Fix the failing code",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        let common = super::parse_common(&args).expect("parse").expect("common");
        assert_eq!(common.root.clone(), Some(std::path::PathBuf::from("src")));
        assert_eq!(common.repro.as_deref(), Some("cargo check"));
        assert_eq!(common.lsp.as_deref(), Some("none"));
        assert_eq!(common.prompt, "Fix the failing code");
        assert_eq!(classify(&common.prompt).intent(), Intent::Repair);

        let ask: Vec<String> = ["--profile", "x", "What is a crate?"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let ask = super::parse_common(&ask).expect("parse").expect("common");
        assert_eq!(ask.prompt, "What is a crate?");
        assert_eq!(ask.rest, vec!["--profile".to_string(), "x".to_string()]);
    }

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
