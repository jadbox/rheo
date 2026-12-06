//! One prompt router.
//!
//! The prompt carries the intent; the handlers carry the flags. This module is
//! the single answer to `Question | Repair | Construct | Action | Unsupported`
//! for the CLI front door. A new action family must add a classification row,
//! not another `if` in every caller.

use crate::plugin_host::{authors_code, code_intent};
use plugin_api::SandboxPolicy;
use std::path::{Path, PathBuf};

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
    /// Paths the repair may not edit, relative to the root or absolute.
    pub frozen: Vec<PathBuf>,
    /// Wall-clock budget for one reproduction or dependency command.
    pub timeout: Option<u64>,
    /// Refuse before a repair if the volume has less free space than this.
    pub min_free_mb: Option<u64>,
    /// Handler-specific flags and their values, in order.
    pub rest: Vec<String>,
}

/// The value of a flag that takes one argument: the next token, with the
/// flag's own error, and the two-step index advance. One template, one row
/// per flag (the arm inversion).
fn value(args: &[String], index: &mut usize, flag: &str, what: &str) -> Result<String, String> {
    let value = args
        .get(*index + 1)
        .ok_or_else(|| format!("`{flag}` requires {what}"))?
        .clone();
    *index += 2;
    Ok(value)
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
    let mut frozen = Vec::new();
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
            "--repro" => repro = Some(value(args, &mut index, "--repro", "a command")?),
            "--session" => session = Some(value(args, &mut index, "--session", "an id")?),
            "--symptom" => symptom = Some(value(args, &mut index, "--symptom", "text")?),
            "--lsp" => lsp = Some(value(args, &mut index, "--lsp", "a mode")?),
            "--trace" => trace = Some(value(args, &mut index, "--trace", "a file")?),
            "--sarif" => sarif = Some(value(args, &mut index, "--sarif", "a file or -")?),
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
            "--frozen" => {
                frozen.push(PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--frozen` requires a path".to_string())?,
                ));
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
        frozen,
        timeout,
        min_free_mb,
        rest,
    }))
}

/// Classify one prompt. The order is the contract:
/// repair, attested construction, command/LSP action, unsupported code,
/// ordinary question.
/// A resolved action target. The surface is one question: a file, a directory,
/// or one function inside a file. Every verb projects the same three shapes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    File(PathBuf),
    Dir(PathBuf),
    Function { file: PathBuf, name: String },
}

pub(crate) fn unquote(text: &str) -> String {
    text.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string()
}

/// A name as an adapter prints it: an identifier, optionally qualified by the
/// type that owns it (`PriceCache.put`, `Counter::bump`). The audit prints
/// these names, so the selector must accept them; one separator style, never
/// mixed, so a stray `a.b::c` is not a name.
/// A printed owner may carry the declaration's generics (`find<'a>`); the
/// function's name is the part every verb resolves.
pub(crate) fn bare_function_name(name: &str) -> String {
    // A callable's name is its binding site, quoted labels and all; a `<` in
    // the label is data, not a generic parameter.
    if is_callable_name(name) {
        return name.to_string();
    }
    let Some(at) = name.find('<') else {
        return name.to_string();
    };
    let base = name[..at].trim_end();
    if name.ends_with('>') && is_identifier_path(base) {
        base.to_string()
    } else {
        name.to_string()
    }
}

pub(crate) fn is_function_name(text: &str) -> bool {
    is_callable_name(text) || is_identifier_path(text)
}

/// A callable bound at a call is named `callee(<source label>)`, qualified by
/// its line on a repeat (`callee("label")@12`). This is the name `check`,
/// `audit`, and `explain` print, so it must also be a name they accept.
fn is_callable_name(text: &str) -> bool {
    let text = match text.rsplit_once('@') {
        Some((base, at)) if !at.is_empty() && at.bytes().all(|byte| byte.is_ascii_digit()) => base,
        _ => text,
    };
    let Some((callee, label)) = text.split_once('(') else {
        return false;
    };
    let Some(label) = label.strip_suffix(')') else {
        return false;
    };
    is_identifier_path(callee) && is_string_literal(label)
}

fn is_string_literal(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(quote) = chars.next() else {
        return false;
    };
    if (quote != '"' && quote != '\'') || text.len() < 2 || !text.ends_with(quote) {
        return false;
    }
    let mut escaped = false;
    for ch in text[1..text.len() - 1].chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        // An unescaped quote would close the literal before the label does.
        if ch == quote {
            return false;
        }
    }
    !escaped
}

fn is_identifier_path(text: &str) -> bool {
    let parts: Vec<&str> = if text.contains("::") {
        text.split("::").collect()
    } else {
        text.split('.').collect()
    };
    !text.is_empty()
        && parts.iter().all(|part| {
            // A TypeScript private member is printed `Owner.#name` and a
            // `$` is an identifier character: the name the tool prints is the
            // name it accepts.
            let part = part.strip_prefix('#').unwrap_or(part);
            !part.is_empty()
                && part
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$')
        })
}

/// Resolve the many human forms to one target:
///
/// - `code.rs`, `./src`, `"code.rs"`
/// - `myfunc in code.rs`, `function myfunc in code.rs`
/// - `code.rs function myfunc`, `code.rs:myfunc`
///
/// A path decides first: the forms that name a function are tried only when
/// their path is a real file, so a directory named `function` is not stolen.
pub(crate) fn resolve_target(text: &str) -> Result<Target, String> {
    let text = unquote(text);
    let rest = text.strip_prefix("the ").unwrap_or(&text);
    // `function <fn> in <path>`
    if let Some(after) = rest.strip_prefix("function ")
        && let Some((name, path)) = after.split_once(" in ")
    {
        let (name, path) = (bare_function_name(&unquote(name)), unquote(path));
        if is_function_name(&name) && Path::new(&path).is_file() {
            return Ok(Target::Function {
                file: PathBuf::from(path),
                name,
            });
        }
    }
    // `<path> function <fn>`
    if let Some((path, name)) = rest.split_once(" function ") {
        let (path, name) = (unquote(path), bare_function_name(&unquote(name)));
        if is_function_name(&name) && Path::new(&path).is_file() {
            return Ok(Target::Function {
                file: PathBuf::from(path),
                name,
            });
        }
    }
    // `<path>:<fn>` (the older rebuild spelling). A callable's label may carry
    // a colon (`test('deep: 0')`), so every colon is tried and the path is the
    // first prefix that names a real file.
    for (at, _) in rest.match_indices(':') {
        let (path, name) = (
            unquote(&rest[..at]),
            bare_function_name(&unquote(&rest[at + 1..])),
        );
        if is_function_name(&name) && Path::new(&path).is_file() {
            return Ok(Target::Function {
                file: PathBuf::from(path),
                name,
            });
        }
    }
    // `<fn> in <path>`
    if let Some((name, path)) = rest.split_once(" in ") {
        let (name, path) = (bare_function_name(&unquote(name)), unquote(path));
        if is_function_name(&name) && Path::new(&path).is_file() {
            return Ok(Target::Function {
                file: PathBuf::from(path),
                name,
            });
        }
    }
    let path = PathBuf::from(&text);
    if path.is_file() {
        return Ok(Target::File(path));
    }
    if path.is_dir() {
        return Ok(Target::Dir(path));
    }
    Err(format!("{} is not a file or a directory", text))
}

/// Strip a leading `@` from every token that names an existing file or
/// directory. `@docs/a.md` and `@crates/foo` are targets; `a@b.com` and an
/// unresolved `@word` stay prose. One normalizer runs before every parser, so
/// the code, document, and scope routes all see the same bare path.
pub(crate) fn strip_at_paths(args: &[String]) -> Vec<String> {
    strip_at_paths_with(args, |path| path.is_file() || path.is_dir())
}

/// A path-like `@token` (`@docs/a.md`, `@a.md`) that does not exist. A prose
/// `@word` or a `@user.name` mention is not a document and stays prose; only a
/// separator or a document extension makes the token a target.
pub(crate) fn missing_at_path(args: &[String]) -> Option<String> {
    const DOCUMENT: &[&str] = &["pdf", "txt", "md", "markdown", "rhl"];
    for arg in args {
        for token in arg.split_whitespace() {
            let Some(rest) = token.strip_prefix('@') else {
                continue;
            };
            let rest = rest.trim_end_matches([',', '.', ';', ':', ')', '?', '!']);
            if rest.is_empty() || rest.contains('@') {
                continue;
            }
            let document = Path::new(rest)
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    DOCUMENT.contains(&extension.to_ascii_lowercase().as_str())
                });
            if !(rest.contains('/') || document) {
                continue;
            }
            if !Path::new(rest).exists() {
                return Some(format!("@{rest}"));
            }
        }
    }
    None
}

fn strip_at_paths_with(args: &[String], exists: impl Fn(&Path) -> bool) -> Vec<String> {
    args.iter()
        .map(|arg| {
            if !arg.contains('@') {
                return arg.clone();
            }
            let mut changed = false;
            let tokens: Vec<String> = arg
                .split_whitespace()
                .map(|token| match strip_at_token(token, &exists) {
                    Some(stripped) => {
                        changed = true;
                        stripped
                    }
                    None => token.to_string(),
                })
                .collect();
            if changed {
                tokens.join(" ")
            } else {
                arg.clone()
            }
        })
        .collect()
}

/// `@<path>` -> `<path>`, keeping trailing sentence punctuation. The longest
/// prefix that names a real path wins, so `@a.md.` is `a.md` plus `.`.
fn strip_at_token(token: &str, exists: &impl Fn(&Path) -> bool) -> Option<String> {
    let rest = token.strip_prefix('@')?;
    let mut end = rest.len();
    loop {
        let candidate = unquote(&rest[..end]);
        if !candidate.is_empty() && exists(Path::new(&candidate)) {
            return Some(format!("{candidate}{}", &rest[end..]));
        }
        let trimmed = rest[..end].trim_end_matches(|ch: char| ",.;:?!\"'".contains(ch));
        if trimmed.len() == end {
            return None;
        }
        end = trimmed.len();
    }
}

/// The target-first projection of a prompt (A2/A5/A6): an explicit `@path`,
/// a `Read <path>.` prefix, or one bare existing path. The question keeps the
/// text the target token did not consume; intent stays `classify`'s answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Targeted {
    pub target: Option<Target>,
    pub question: String,
    /// A code target with a prose question: the caller must choose
    /// `--code` or `--prose`; the parser never guesses.
    pub ambiguous: bool,
    /// How the target was named, for the caller's own message.
    pub form: &'static str,
}

pub(crate) fn targets(
    prompt: &str,
    kind: &dyn Fn(&Path) -> Option<bool>,
) -> Result<Targeted, String> {
    let prompt = prompt.trim();
    // `Read <path>. <question>`: the first sentence names the source.
    if let Some(rest) = prompt
        .strip_prefix("Read ")
        .or_else(|| prompt.strip_prefix("read "))
    {
        let mut parts = rest.splitn(2, char::is_whitespace);
        let head = parts.next().unwrap_or("").trim().trim_end_matches('.');
        let tail = parts.next().unwrap_or("");
        let path = unquote(head);
        if path_like(&path) && (kind(Path::new(&path)).is_some() || document_extension(&path)) {
            return Ok(finish(
                Some(Target::File(PathBuf::from(path))),
                tail,
                "read",
            ));
        }
    }
    // `@path` anywhere; a token that is not a resolvable document is left in
    // the question (an email or a mention is prose, not a target).
    let mut at = Vec::new();
    let mut rest = Vec::new();
    for token in prompt.split_whitespace() {
        let trimmed = token.trim_matches(|ch: char| ",.;:?!".contains(ch));
        if let Some(raw) = trimmed.strip_prefix('@') {
            let path = unquote(raw);
            if !path.is_empty() && (kind(Path::new(&path)).is_some() || document_extension(&path)) {
                at.push(path);
                continue;
            }
        }
        rest.push(token);
    }
    if at.len() > 1 {
        return Err("multiple `@` targets are a comparison scope, not declared yet".to_string());
    }
    if let Some(path) = at.first() {
        return Ok(finish(
            Some(Target::File(PathBuf::from(path))),
            &rest.join(" "),
            "at",
        ));
    }
    // One bare existing path. A separator or an extension marks a token as a
    // path, so a prose word that happens to name a file is not stolen.
    let mut target = None;
    let mut rest = Vec::new();
    for token in prompt.split_whitespace() {
        let trimmed = token.trim_matches(|ch: char| ",.;:?!".contains(ch));
        // A separator/extension marks a path anywhere; a bare existing name
        // is a target only at the front (`src what is inside?`), so a prose
        // word that happens to name a file is not stolen mid-question.
        if target.is_none()
            && (rest.is_empty() || path_like(trimmed))
            && let Some(file) = kind(Path::new(trimmed))
        {
            target = Some(if file {
                Target::File(PathBuf::from(trimmed))
            } else {
                Target::Dir(PathBuf::from(trimmed))
            });
            continue;
        }
        rest.push(token);
    }
    let form = if target.is_some() { "path" } else { "" };
    Ok(finish(target, &rest.join(" "), form))
}

fn finish(target: Option<Target>, question: &str, form: &'static str) -> Targeted {
    let question = question.trim();
    let ambiguous = target.as_ref().is_some_and(|target| match target {
        Target::File(path) => {
            rheo_code::code_reader::is_code_path(path) && prose_question(question)
        }
        _ => false,
    });
    Targeted {
        target,
        question: question.to_string(),
        ambiguous,
        form,
    }
}

/// A question opened by an interrogative reads as prose. A code verb
/// (`audit`, `review`, `check`, …) is not a question, so a code target with
/// one is not ambiguous.
fn prose_question(question: &str) -> bool {
    let first = question
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(|ch: char| !ch.is_ascii_alphabetic())
        .to_lowercase();
    matches!(
        first.as_str(),
        "what"
            | "why"
            | "how"
            | "where"
            | "who"
            | "whom"
            | "whose"
            | "when"
            | "which"
            | "does"
            | "do"
            | "did"
            | "is"
            | "are"
            | "was"
            | "were"
            | "can"
            | "could"
            | "should"
            | "would"
            | "will"
    )
}

fn path_like(text: &str) -> bool {
    !text.is_empty() && (text.contains('/') || text.contains('.') || text.starts_with('~'))
}

fn document_extension(path: &str) -> bool {
    [".md", ".txt", ".rst", ".html", ".pdf", ".org"]
        .iter()
        .any(|extension| path.to_lowercase().ends_with(extension))
}

pub(crate) fn classify(prompt: &str) -> Request {
    let prompt = prompt.trim().to_string();
    if is_repair(&prompt) {
        return Request::Repair { prompt };
    }
    // `code review <path>` is the reader's: the object is a document to judge,
    // not a file to author. `code` is an authoring verb, but this sentence's
    // verb is `review`.
    let lower = prompt.to_ascii_lowercase();
    if ["code review", "code audit", "code check"]
        .iter()
        .any(|cue| lower.starts_with(cue))
    {
        return Request::Question { prompt };
    }
    // A contextual how-to (`How do I make a file...`) is still an action.
    // Strip the question wrapper before asking the planners.
    let routed = crate::plugin_host::clean_action_prompt(&prompt);
    if rheo_build::recognizes(&routed) {
        return Request::Construct { prompt };
    }
    // A named file is an object the file planner writes literally; the
    // authoring verb does not make it a construction.
    if plugin_bash::writes_named_file(&routed) {
        return Request::Action { prompt };
    }
    // An authoring verb owns its sentence even when no goal matches: the
    // construction grammar must refuse by name, never fall to the library or
    // to a shell command (a TS sum request once became an executed Bun
    // hello-world). `ask` answers the named refusal in the one envelope.
    if authors_code(&routed) {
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
    use std::path::{Path, PathBuf};

    #[test]
    fn a_private_member_name_is_an_identifier() {
        // `explain` prints `MCPStore.#name`; `check` must accept it.
        assert!(super::is_identifier_path("MCPStore.#generateServerId"));
        assert!(super::is_identifier_path("MCPStore.#buildMcpClientConfig"));
        assert!(super::is_identifier_path("Utils.$el"));
        assert!(!super::is_identifier_path("not a name"));
        assert!(!super::is_identifier_path("a.#"));
    }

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
    fn every_folded_value_flag_binds_its_argument() {
        let args: Vec<String> = [
            "--repro",
            "cargo test",
            "--session",
            "s1",
            "--symptom",
            "the pump is off",
            "--lsp",
            "none",
            "--trace",
            "trace.json",
            "--sarif",
            "out.sarif",
            "Fix it",
        ]
        .into_iter()
        .map(str::to_string)
        .collect();
        let common = super::parse_common(&args).expect("parse").expect("common");
        assert_eq!(common.repro.as_deref(), Some("cargo test"));
        assert_eq!(common.session.as_deref(), Some("s1"));
        assert_eq!(common.symptom.as_deref(), Some("the pump is off"));
        assert_eq!(common.lsp.as_deref(), Some("none"));
        assert_eq!(common.trace.as_deref(), Some("trace.json"));
        assert_eq!(common.sarif.as_deref(), Some("out.sarif"));
        assert_eq!(common.prompt, "Fix it");
    }

    #[test]
    fn a_missing_value_names_its_flag() {
        let args: Vec<String> = ["--repro"].into_iter().map(str::to_string).collect();
        let error = match super::parse_common(&args) {
            Ok(_) => panic!("expected a refusal"),
            Err(error) => error,
        };
        assert_eq!(error, "`--repro` requires a command");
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
            ("build a react login form", Intent::Construct),
            (
                "Code a typescript function named doubled that maps each value in values to value * 2 in ts/construct.ts",
                Intent::Construct,
            ),
            ("rename add to sum in src/lib.rs", Intent::Action),
            // `code` is an authoring verb, but `code review` names the reader.
            ("code review src/lib.rs", Intent::Question),
            (
                "add a function named join_tags(parts: &[&str]) -> String that returns the `parts` joined by comma to src/join_tags.rs",
                Intent::Unsupported,
            ),
            (
                "add a function named parse_tags(text: &str) -> Vec<&str> that maps each part in text.split_whitespace() to part.trim() to src/parse_tags.rs",
                Intent::Unsupported,
            ),
        ];
        for (prompt, expected) in cases {
            assert_eq!(classify(prompt).intent(), expected, "{prompt}");
        }
    }
    #[test]
    fn at_paths_are_stripped_and_emails_are_prose() {
        let exists = |path: &Path| {
            matches!(
                path.to_str(),
                Some("docs/a.md" | "./doc.md" | "src" | "crates/foo")
            )
        };
        // The canonical form: the target is inside the quoted prompt.
        let prompt = vec!["@docs/a.md what is x?".to_string()];
        assert_eq!(
            super::strip_at_paths_with(&prompt, exists),
            vec!["docs/a.md what is x?".to_string()]
        );
        // A whole prompt is rewritten token by token; an email is not a path.
        let prompt = vec!["@src what is inside? mail a@b.com".to_string()];
        assert_eq!(
            super::strip_at_paths_with(&prompt, exists),
            vec!["src what is inside? mail a@b.com".to_string()]
        );
        // A trailing sentence period is kept, not eaten by the path.
        let dotted = vec!["@docs/a.md.".to_string()];
        assert_eq!(
            super::strip_at_paths_with(&dotted, exists),
            vec!["docs/a.md.".to_string()]
        );
        // An unresolved mention is prose, not a target.
        let prose = vec!["@nobody what?".to_string()];
        assert_eq!(
            super::strip_at_paths_with(&prose, exists),
            vec!["@nobody what?".to_string()]
        );
    }

    #[test]
    fn targets_are_parsed_before_intent() {
        let kind = |path: &Path| match path.to_str() {
            Some("docs/a.md" | "doc.md" | "./doc.md" | "lib.rs") => Some(true),
            Some("src") => Some(false),
            _ => None,
        };
        let at = super::targets("@docs/a.md what is x?", &kind).expect("at");
        assert_eq!(
            at.target,
            Some(super::Target::File(PathBuf::from("docs/a.md")))
        );
        assert_eq!(at.question, "what is x?");
        assert_eq!(at.form, "at");
        assert!(!at.ambiguous);

        let read = super::targets("Read ./doc.md. Where did it say X?", &kind).expect("read");
        assert_eq!(
            read.target,
            Some(super::Target::File(PathBuf::from("./doc.md")))
        );
        assert_eq!(read.question, "Where did it say X?");

        let bare = super::targets("explain lib.rs", &kind).expect("bare");
        assert_eq!(
            bare.target,
            Some(super::Target::File(PathBuf::from("lib.rs")))
        );
        assert_eq!(bare.question, "explain");

        let prose = super::targets("what is a shell?", &kind).expect("prose");
        assert_eq!(prose.target, None);
        assert_eq!(prose.question, "what is a shell?");

        let ambiguous = super::targets("lib.rs what is this?", &kind).expect("ambiguous");
        assert!(ambiguous.ambiguous, "{ambiguous:?}");

        let dir = super::targets("src what is inside?", &kind).expect("dir");
        assert_eq!(dir.target, Some(super::Target::Dir(PathBuf::from("src"))));
        assert!(!dir.ambiguous);

        let missing = super::targets("@missing.md please", &kind).expect("doc ext");
        assert_eq!(
            missing.target,
            Some(super::Target::File(PathBuf::from("missing.md")))
        );

        let scope = super::targets("@docs/a.md @doc.md compare", &kind).expect_err("scope");
        assert!(scope.contains("comparison scope"), "{scope}");
    }
    #[test]
    fn target_parse_p95_is_under_a_millisecond() {
        let kind = |_: &Path| Some(true);
        let prompts = [
            "@docs/a.md what is x?",
            "Read ./doc.md. Where did it say X?",
            "explain lib.rs",
            "what is a shell?",
            "lib.rs what is this?",
            "src what is inside?",
            "audit lib.rs",
            "map crates/rheo-ts/src",
        ];
        let mut micros = Vec::new();
        for _ in 0..10_000 {
            for prompt in prompts {
                let start = std::time::Instant::now();
                let _ = super::targets(prompt, &kind).expect("parse");
                micros.push(start.elapsed().as_micros() as u64);
            }
        }
        micros.sort_unstable();
        let p95 = micros[micros.len() * 95 / 100];
        eprintln!("target-parse p95: {p95}us over {} parses", micros.len());
        assert!(p95 < 1_000, "p95 {p95}us");
    }
}
