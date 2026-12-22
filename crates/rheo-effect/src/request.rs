//! The request input normalizer shared by the CLI and the service.
//!
//! `@path` is one target everywhere: this module strips the marker before any
//! parser sees it. An existing file or directory is a target; an email
//! (`a@b.com`) and an unresolved `@word` stay prose. A path-like token that
//! does not exist is a named missing target. The one normalizer lives here, not
//! in the CLI, so the service can build the same request.

use std::path::{Path, PathBuf};

/// A document/ledger extension makes a `@token` a target; a prose `@word` or a
/// `@user.name` mention does not.
const DOCUMENT: &[&str] = &["pdf", "txt", "md", "markdown", "rhl"];

/// A resolved request target. A prose document is distinct from a code file:
/// the reader answers a document, the code adapters answer a source file. A
/// function is one named body inside an existing file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    File(PathBuf),
    Dir(PathBuf),
    Document(PathBuf),
    Function { file: PathBuf, name: String },
}

impl Target {
    /// The path the target names; a function's file is its source.
    pub fn path(&self) -> &Path {
        match self {
            Self::File(path) | Self::Dir(path) | Self::Document(path) => path,
            Self::Function { file, .. } => file,
        }
    }
}

/// The flags the request grammar owns. A handler's own flags stay in its argv;
/// this is the minimal shared set, not a second `Options`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Flags {
    pub json: bool,
    pub quiet: bool,
    pub profile: Option<String>,
}

/// One prompt as the CLI and the service read it: the targets it names, the
/// question with the target tokens removed, and the shared flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub targets: Vec<Target>,
    pub question: String,
    pub flags: Flags,
}

/// A path-like `@token` that does not exist. The caller refuses by name; it
/// must not silently read the token as prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingTarget {
    pub token: String,
}

impl std::fmt::Display for MissingTarget {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "`{}` does not name a file or directory",
            self.token
        )
    }
}

impl std::error::Error for MissingTarget {}

/// The neutral request intent. The CLI maps its richer route onto this; the
/// service uses the same subset. A classification outside the subset is
/// `Other`, a named boundary rather than a guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Question,
    Compact,
    AuditLogic,
    Transform,
    Repair,
    Construct,
    Action,
    /// A code request outside the construction grammar: the adapter may still
    /// answer it, else it refuses.
    Unsupported,
    Profile,
    Courtesy,
    Refuse,
    Other,
}

impl Request {
    /// Parse one prompt (or a list of prompt words) into the shared request.
    ///
    /// The `@path` normalizer runs first, so a path-like target that does not
    /// exist is a named `MissingTarget`. An existing `@file`/`@dir` is a
    /// target; an email (`a@b.com`) and an unresolved `@word` stay prose. A
    /// bare existing path, `Read <path>.`, and the function forms
    /// (`fn in file`, `file:fn`, `function fn in file`, `file function fn`)
    /// are the same target grammar the CLI uses.
    pub fn parse(raw: &[String]) -> Result<Self, MissingTarget> {
        if let Some(token) = missing_target(raw) {
            return Err(MissingTarget { token });
        }
        let flags = parse_flags(raw);
        let stripped = strip_targets(raw);
        let text = stripped.join(" ");
        let mut targets = Vec::new();
        for arg in raw {
            for token in arg.split_whitespace() {
                if let Some(target) = at_target(token) {
                    targets.push(target);
                }
            }
        }
        if targets.is_empty() {
            if let Some((target, question)) = read_target(&text) {
                return Ok(Self {
                    targets: vec![target],
                    question,
                    flags,
                });
            }
            if let Some(target) = function_target(&text) {
                return Ok(Self {
                    targets: vec![target],
                    question: String::new(),
                    flags,
                });
            }
            if let Some((target, question)) = bare_target(&text) {
                return Ok(Self {
                    targets: vec![target],
                    question,
                    flags,
                });
            }
        }
        let paths: Vec<String> = targets
            .iter()
            .map(|target| target.path().display().to_string())
            .collect();
        let profile = flags.profile.clone();
        let question = text
            .split_whitespace()
            .filter(|token| !is_shared_flag(token))
            .filter(|token| profile.as_deref() != Some(*token))
            .filter(|token| {
                let bare = unquote(token.trim_end_matches([',', '.', ';', ':', ')', '?', '!']));
                !paths.iter().any(|path| path == &bare)
            })
            .collect::<Vec<_>>()
            .join(" ");
        Ok(Self {
            targets,
            question,
            flags,
        })
    }
}

fn parse_flags(raw: &[String]) -> Flags {
    let mut flags = Flags::default();
    let mut tokens = raw.iter().flat_map(|arg| arg.split_whitespace());
    while let Some(token) = tokens.next() {
        match token {
            "--json" => flags.json = true,
            "--quiet" | "-q" => flags.quiet = true,
            "--profile" => flags.profile = tokens.next().map(str::to_string),
            _ => {
                if let Some(profile) = token.strip_prefix("--profile=") {
                    flags.profile = Some(profile.to_string());
                }
            }
        }
    }
    flags
}

fn is_shared_flag(token: &str) -> bool {
    matches!(token, "--json" | "--quiet" | "-q" | "--profile") || token.starts_with("--profile=")
}

fn exists(path: &Path) -> bool {
    path.is_file() || path.is_dir()
}

fn classify(path: &Path) -> Target {
    if path.is_dir() {
        return Target::Dir(path.to_path_buf());
    }
    let document = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| DOCUMENT.contains(&extension.to_ascii_lowercase().as_str()));
    if document {
        Target::Document(path.to_path_buf())
    } else {
        Target::File(path.to_path_buf())
    }
}

/// `@<path>` as a target, with the same longest-existing-prefix rule as
/// `strip_at_token`, so `@a.md.` is `a.md`.
fn at_target(token: &str) -> Option<Target> {
    let rest = token.strip_prefix('@')?;
    let mut end = rest.len();
    loop {
        let candidate = unquote(&rest[..end]);
        if !candidate.is_empty() && exists(Path::new(&candidate)) {
            return Some(classify(Path::new(&candidate)));
        }
        let trimmed = rest[..end].trim_end_matches(|ch: char| ",.;:?!\"'".contains(ch));
        if trimmed.len() == end {
            return None;
        }
        end = trimmed.len();
    }
}

/// `Read <path>. <question>`: the first sentence names the source.
fn read_target(text: &str) -> Option<(Target, String)> {
    let rest = text
        .strip_prefix("Read ")
        .or_else(|| text.strip_prefix("read "))?;
    let mut parts = rest.splitn(2, char::is_whitespace);
    let head = parts.next().unwrap_or("").trim().trim_end_matches('.');
    let tail = parts.next().unwrap_or("").trim();
    let path = unquote(head);
    if !path.is_empty() && exists(Path::new(&path)) {
        Some((classify(Path::new(&path)), tail.to_string()))
    } else {
        None
    }
}

/// The function forms the CLI already accepts, on the whole prompt:
/// `fn in file`, `file:fn`, `function fn in file`, `file function fn`.
fn function_target(text: &str) -> Option<Target> {
    let text = unquote(text);
    let rest = text.strip_prefix("the ").unwrap_or(&text);
    if let Some(after) = rest.strip_prefix("function ")
        && let Some((name, path)) = after.split_once(" in ")
    {
        let (name, path) = (bare_function_name(&unquote(name)), unquote(path));
        if is_function_name(&name) && Path::new(&path).is_file() {
            return Some(Target::Function {
                file: PathBuf::from(path),
                name,
            });
        }
    }
    if let Some((path, name)) = rest.split_once(" function ") {
        let (path, name) = (unquote(path), bare_function_name(&unquote(name)));
        if is_function_name(&name) && Path::new(&path).is_file() {
            return Some(Target::Function {
                file: PathBuf::from(path),
                name,
            });
        }
    }
    for (at, _) in rest.match_indices(':') {
        let (path, name) = (
            unquote(&rest[..at]),
            bare_function_name(&unquote(&rest[at + 1..])),
        );
        if is_function_name(&name) && Path::new(&path).is_file() {
            return Some(Target::Function {
                file: PathBuf::from(path),
                name,
            });
        }
    }
    if let Some((name, path)) = rest.split_once(" in ") {
        let (name, path) = (bare_function_name(&unquote(name)), unquote(path));
        if is_function_name(&name) && Path::new(&path).is_file() {
            return Some(Target::Function {
                file: PathBuf::from(path),
                name,
            });
        }
    }
    None
}

/// One bare existing path: at the front (`src what is inside?`) or anywhere
/// with a separator/extension (`explain lib.rs`). A prose word is not stolen.
fn bare_target(text: &str) -> Option<(Target, String)> {
    let mut target = None;
    let mut rest = Vec::new();
    for (index, token) in text.split_whitespace().enumerate() {
        let trimmed = unquote(token.trim_end_matches([',', '.', ';', ':', ')', '?', '!']));
        let path_like = trimmed.contains('/') || trimmed.contains('.') || trimmed.starts_with('~');
        if target.is_none()
            && (index == 0 || path_like)
            && !trimmed.is_empty()
            && exists(Path::new(&trimmed))
        {
            target = Some(classify(Path::new(&trimmed)));
        } else {
            rest.push(token);
        }
    }
    target.map(|target| (target, rest.join(" ")))
}

/// A name as an adapter prints it: an identifier, optionally qualified by the
/// type that owns it (`PriceCache.put`, `Counter::bump`). One separator style,
/// never mixed, so a stray `a.b::c` is not a name.
pub fn bare_function_name(name: &str) -> String {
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

pub fn is_function_name(text: &str) -> bool {
    is_callable_name(text) || is_identifier_path(text)
}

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
        if ch == quote {
            return false;
        }
    }
    !escaped
}

pub fn is_identifier_path(text: &str) -> bool {
    let parts: Vec<&str> = if text.contains("::") {
        text.split("::").collect()
    } else {
        text.split('.').collect()
    };
    !text.is_empty()
        && parts.iter().all(|part| {
            let part = part.strip_prefix('#').unwrap_or(part);
            !part.is_empty()
                && part
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$')
        })
}

/// Strip the first token matching `matches(bare)`, dropping an immediately
/// preceding locating preposition (`in`, `from`, `of`, `on`, `inside`) so no
/// dangling preposition remains, and preserving trailing sentence punctuation.
pub fn strip_named_target(question: &str, matches: impl Fn(&str) -> bool) -> String {
    let mut tokens: Vec<&str> = question.split_whitespace().collect();
    let Some(index) = tokens.iter().position(|token| {
        let bare = token.trim_matches(|ch: char| {
            matches!(
                ch,
                ',' | ';' | ':' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | '"' | '\'' | '?' | '!' | '.'
            )
        });
        let bare = bare.strip_prefix('@').unwrap_or(bare);
        let path_shaped = token.starts_with('@')
            || token.starts_with("file://")
            || bare.contains('/')
            || bare.contains('.');
        path_shaped && matches(bare)
    }) else {
        return question.trim().to_string();
    };
    let removed = tokens.remove(index);
    let trailing = removed
        .chars()
        .rev()
        .take_while(|ch| matches!(ch, '?' | '!' | '.' | ',' | ';'))
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>();
    if index > 0 {
        let prev = tokens[index - 1].to_ascii_lowercase();
        if matches!(prev.as_str(), "in" | "from" | "of" | "on" | "inside") {
            tokens.remove(index - 1);
        }
    }
    let mut out = tokens.join(" ");
    if !trailing.is_empty() && !out.is_empty() && !out.ends_with(['?', '!', '.']) {
        out.push_str(&trailing);
    }
    out
}

/// Strip a leading `@` from every token that names an existing file or
/// directory. One call runs before every parser, so the code, document, and
/// scope routes all see the same bare path.
pub fn strip_targets(args: &[String]) -> Vec<String> {
    strip_targets_with(args, |path| path.is_file() || path.is_dir())
}

/// The same normalizer with an injected filesystem predicate (a test seam).
pub fn strip_targets_with(args: &[String], exists: impl Fn(&Path) -> bool) -> Vec<String> {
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

/// A path-like `@token` (`@docs/a.md`, `@a.md`) that does not exist. A prose
/// `@word` or a `@user.name` mention is not a document and stays prose; only a
/// separator or a document extension makes the token a target.
pub fn missing_target(args: &[String]) -> Option<String> {
    missing_target_with(args, |path| path.exists())
}

/// The same missing-target check with an injected filesystem predicate, so a
/// relative `@path` can be resolved under `--root`.
pub fn missing_target_with(args: &[String], exists: impl Fn(&Path) -> bool) -> Option<String> {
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
            if !exists(Path::new(rest)) {
                return Some(format!("@{rest}"));
            }
        }
    }
    None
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

/// Trim whitespace and one pair of matching quotes.
pub fn unquote(text: &str) -> String {
    text.trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim()
        .to_string()
}

/// Phase 10's spec/root request: a prose specification and the project it
/// judges. The spec is an explicit document, a shallow name search, or the
/// prompt itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecSource {
    Document(PathBuf),
    Prompt(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecAction {
    Suggest,
    Match,
    Delete,
    Generate,
    /// Reverse direction: propose prose updates to the spec document so it
    /// reflects the current code instead of editing the code to match the spec.
    UpdateSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecRequest {
    pub spec: SpecSource,
    pub root: PathBuf,
    pub action: SpecAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecResolution {
    Resolved(SpecRequest),
    Clarify { candidates: Vec<PathBuf>, why: String },
    Refused { code: &'static str, why: String, next: String },
}

/// Resolve a Phase 10 prompt against `root`.
///
/// Explicit: `Using docs/whitepaper.md, ...`.
/// Named: `Does the code match whitepaper?` — a shallow, case-insensitive
/// search of the root and its immediate directories.
/// Root: `./`, `.`, `the code`, `the project`, `this repo`, or a path after
/// `to`/`in`.
/// Prompt-only: no document name (`Make a python script ...`).
pub fn resolve_spec(prompt: &str, root: &Path) -> SpecResolution {
    let text = prompt.trim();
    let lower = text.to_ascii_lowercase();
    let action = if lower.starts_with("update ")
        && (lower.contains("reflect") || lower.contains("match the code") || lower.contains("match ./"))
    {
        SpecAction::UpdateSpec
    } else if lower.contains("delete") {
        SpecAction::Delete
    } else if lower.contains("match") {
        SpecAction::Match
    } else if lower.contains("generate")
        || lower.contains("make ")
        || lower.contains("write ")
        || lower.contains("create ")
    {
        SpecAction::Generate
    } else {
        SpecAction::Suggest
    };

    let root = match root_cue(text, &lower, root) {
        Ok(root) => root,
        Err((code, why, next)) => {
            return SpecResolution::Refused { code, why, next };
        }
    };

    if let Some(path) = explicit_spec(text, &lower) {
        let full = under(&root, &path);
        if !full.exists() {
            return SpecResolution::Refused {
                code: "spec_not_found",
                why: format!("`{}` does not exist", full.display()),
                next: "name an existing document or pass an explicit path".to_string(),
            };
        }
        if !full.is_file() {
            return SpecResolution::Refused {
                code: "spec_document",
                why: format!("`{}` is not one document", full.display()),
                next: "name one prose document".to_string(),
            };
        }
        return SpecResolution::Resolved(SpecRequest {
            spec: SpecSource::Document(full),
            root,
            action,
        });
    }

    if let Some(name) = spec_name(text, &lower, action) {
        if name.is_empty() {
            return SpecResolution::Refused {
                code: "spec_name",
                why: "the request names no document".to_string(),
                next: "name a document, or give the specification in the prompt".to_string(),
            };
        }
        if name.contains('/') || name.contains('.') {
            let full = under(&root, Path::new(&name));
            if !full.exists() {
                return SpecResolution::Refused {
                    code: "spec_not_found",
                    why: format!("`{}` does not exist", full.display()),
                    next: "name an existing document or pass an explicit path".to_string(),
                };
            }
            if !full.is_file() {
                return SpecResolution::Refused {
                    code: "spec_document",
                    why: format!("`{}` is not one document", full.display()),
                    next: "name one prose document".to_string(),
                };
            }
            return SpecResolution::Resolved(SpecRequest {
                spec: SpecSource::Document(full),
                root,
                action,
            });
        }
        let candidates = search(&root, &name);
        return match candidates.len() {
            0 => SpecResolution::Refused {
                code: "spec_not_found",
                why: format!("no document named `{name}` in {}", root.display()),
                next: "name an existing document or pass an explicit path".to_string(),
            },
            1 => SpecResolution::Resolved(SpecRequest {
                spec: SpecSource::Document(candidates[0].clone()),
                root,
                action,
            }),
            _ => SpecResolution::Clarify {
                candidates,
                why: format!("more than one document is named `{name}`"),
            },
        };
    }

    SpecResolution::Resolved(SpecRequest {
        spec: SpecSource::Prompt(text.to_string()),
        root,
        action,
    })
}

/// An explicit `Using <path>, ...` spec.
fn explicit_spec(text: &str, lower: &str) -> Option<PathBuf> {
    let cue = "using ";
    let start = lower.find(cue)?;
    let rest = &text[start + cue.len()..];
    let (path, _) = rest.split_once(',')?;
    let path = path.trim().trim_start_matches('@');
    if path.is_empty() || (!path.contains('/') && !path.contains('.')) {
        return None;
    }
    Some(PathBuf::from(path))
}

/// The document name after `update`, `match`, `follow the`, `follow`, `for`, or `using`.
fn spec_name(text: &str, lower: &str, action: SpecAction) -> Option<String> {
    for cue in ["update ", "match ", "follow the ", "follow ", "for ", "using "] {
        if cue == "for " && action != SpecAction::Generate {
            continue;
        }
        let Some(start) = lower.find(cue) else {
            continue;
        };
        let rest = &text[start + cue.len()..];
        let rest = rest
            .strip_prefix("the ")
            .or_else(|| rest.strip_prefix("The "))
            .unwrap_or(rest);
        let token = rest
            .split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | '?' | ';' | ':'))
            .next()
            .unwrap_or("")
            .trim_matches('`')
            .trim_end_matches('.');
        return Some(token.to_string());
    }
    None
}

/// The root after `to`/`in`: `./`, `.`, `the code`, `the project`, `this repo`,
/// or a path-like token. A bare word is a root only when it is a directory, so
/// `to analyze an image` is not read as a root.
fn root_cue(
    text: &str,
    lower: &str,
    root: &Path,
) -> Result<PathBuf, (&'static str, String, String)> {
    for cue in ["to ", "in "] {
        let Some(start) = lower.find(cue) else {
            continue;
        };
        let rest = &text[start + cue.len()..];
        let token = rest
            .split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | '?' | ';' | ':'))
            .next()
            .unwrap_or("")
            .trim_matches('`');
        let token = token.trim_end_matches('.').trim();
        if token.is_empty() {
            continue;
        }
        let lowered = token.to_ascii_lowercase();
        if matches!(lowered.as_str(), "." | "./" | "the code" | "the project" | "this repo") {
            return Ok(root.to_path_buf());
        }
        if lowered.starts_with('.') || lowered.starts_with('/') || lowered.starts_with('~') {
            let path = if lowered.starts_with('~') {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .unwrap_or_default()
                    .join(token.trim_start_matches('~').trim_start_matches('/'))
            } else {
                under(root, Path::new(token))
            };
            if path.is_dir() {
                return Ok(path);
            }
            // A prompt rewritten against `--root` names the file it writes
            // (`… to a.py` becomes `… to /root/a.py`); the file is a target,
            // not the spec root.
            if path.is_file() {
                continue;
            }
            return Err((
                "spec_root",
                format!("`{}` is not a directory", path.display()),
                "name an existing project directory".to_string(),
            ));
        }
        let path = root.join(token);
        if path.is_dir() {
            return Ok(path);
        }
    }
    Ok(root.to_path_buf())
}

fn under(root: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

/// A shallow, case-insensitive search: the root and its immediate directories.
fn search(root: &Path, name: &str) -> Vec<PathBuf> {
    let target = name
        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_' && ch != '-')
        .to_ascii_lowercase();
    if target.is_empty() {
        return Vec::new();
    }
    let mut dirs = vec![root.to_path_buf()];
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && !ignored(&path) {
                dirs.push(path);
            }
        }
    }
    let mut found = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if stem == target {
                found.push(path);
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

fn ignored(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|name| name.to_str()),
        Some(".git" | "target" | "node_modules" | "vendor" | "build" | "dist")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_named_target_drops_adjacent_preposition_and_keeps_punctuation() {
        assert_eq!(
            strip_named_target("What is the implicate order in spec.md?", |bare| bare == "spec.md"),
            "What is the implicate order?"
        );
        assert_eq!(
            strip_named_target("What is life in the universe in spec.md?", |bare| bare == "spec.md"),
            "What is life in the universe?"
        );
        assert_eq!(
            strip_named_target("Compare alpha and spec.md", |bare| bare == "spec.md"),
            "Compare alpha and"
        );
        assert_eq!(
            strip_named_target("What is the implicate order?", |bare| bare == "spec.md"),
            "What is the implicate order?"
        );
    }

    #[test]
    fn a_missing_document_target_is_named_and_a_prose_mention_is_not() {
        let missing = vec!["@rheo-missing-doc.md what is x?".to_string()];
        assert_eq!(
            missing_target(&missing),
            Some("@rheo-missing-doc.md".to_string())
        );
        let prose = vec!["@nobody what is x? mail a@b.com".to_string()];
        assert_eq!(missing_target(&prose), None);
    }

    #[test]
    fn an_email_and_an_unresolved_mention_stay_prose() {
        let exists = |path: &Path| matches!(path.to_str(), Some("docs/a.md" | "src"));
        let prompt = vec!["@docs/a.md what is x? mail a@b.com @nobody".to_string()];
        assert_eq!(
            strip_targets_with(&prompt, exists),
            vec!["docs/a.md what is x? mail a@b.com @nobody".to_string()]
        );
    }

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn a_document_target_is_typed_and_the_question_is_clean() {
        let document = root().join("../../README.md");
        let prompt = format!("@{} what is x?", document.display());
        let request = Request::parse(&[prompt]).expect("a request");
        assert_eq!(request.targets, vec![Target::Document(document)]);
        assert_eq!(request.question, "what is x?");
    }

    #[test]
    fn a_code_file_a_directory_and_a_function_are_distinct() {
        let source = root().join("src/request.rs");
        let code = Request::parse(&[format!("@{} explain", source.display())]).expect("code");
        assert_eq!(code.targets, vec![Target::File(source.clone())]);

        let directory = root().join("src");
        let dir =
            Request::parse(&[format!("@{} what is inside?", directory.display())]).expect("dir");
        assert_eq!(dir.targets, vec![Target::Dir(directory)]);

        let function =
            Request::parse(&[format!("parse in {}", source.display())]).expect("function");
        assert_eq!(
            function.targets,
            vec![Target::Function {
                file: source.clone(),
                name: "parse".to_string(),
            }]
        );
        assert!(function.question.is_empty());

        let colon = Request::parse(&[format!("{}:parse", source.display())]).expect("colon");
        assert_eq!(colon.targets, function.targets);
    }

    #[test]
    fn an_email_and_an_unresolved_mention_are_not_targets() {
        let prompt = vec!["@nobody what is x? mail a@b.com".to_string()];
        let request = Request::parse(&prompt).expect("prose");
        assert!(request.targets.is_empty());
        assert_eq!(request.question, "@nobody what is x? mail a@b.com");
    }

    #[test]
    fn a_missing_at_path_is_a_named_missing_target() {
        let missing = Request::parse(&["@rheo-missing-doc.md what is x?".to_string()]);
        assert_eq!(
            missing,
            Err(MissingTarget {
                token: "@rheo-missing-doc.md".to_string(),
            })
        );
    }

    #[test]
    fn the_shared_flags_are_read_once() {
        let document = root().join("../../README.md");
        let request = Request::parse(&[
            format!("@{}", document.display()),
            "what is x?".to_string(),
            "--json".to_string(),
            "--quiet".to_string(),
            "--profile".to_string(),
            "profiles/test".to_string(),
        ])
        .expect("flags");
        assert!(request.flags.json);
        assert!(request.flags.quiet);
        assert_eq!(request.flags.profile.as_deref(), Some("profiles/test"));
        assert_eq!(request.question, "what is x?");
    }
}

#[cfg(test)]
mod spec_tests {
    use super::*;
    use std::fs;

    fn root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo-spec-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("docs")).expect("docs");
        fs::write(dir.join("docs/whitepaper.md"), "# Spec\n").expect("spec");
        dir
    }

    fn document(root: &Path) -> PathBuf {
        root.join("docs/whitepaper.md")
    }

    #[test]
    fn the_decision_examples_resolve() {
        let root = root("examples");
        let resolved = |prompt: &str| resolve_spec(prompt, &root);
        assert_eq!(
            resolved("Using docs/whitepaper.md, suggest improvements to ./"),
            SpecResolution::Resolved(SpecRequest {
                spec: SpecSource::Document(document(&root)),
                root: root.clone(),
                action: SpecAction::Suggest,
            })
        );
        assert_eq!(
            resolved("Does the code match whitepaper?"),
            SpecResolution::Resolved(SpecRequest {
                spec: SpecSource::Document(document(&root)),
                root: root.clone(),
                action: SpecAction::Match,
            })
        );
        assert_eq!(
            resolved("What can I delete in the code that doesn't follow the whitepaper?"),
            SpecResolution::Resolved(SpecRequest {
                spec: SpecSource::Document(document(&root)),
                root: root.clone(),
                action: SpecAction::Delete,
            })
        );
        assert_eq!(
            resolved("Generate code for whitepaper"),
            SpecResolution::Resolved(SpecRequest {
                spec: SpecSource::Document(document(&root)),
                root: root.clone(),
                action: SpecAction::Generate,
            })
        );
        assert_eq!(
            resolved("Update whitepaper to reflect the code"),
            SpecResolution::Resolved(SpecRequest {
                spec: SpecSource::Document(document(&root)),
                root: root.clone(),
                action: SpecAction::UpdateSpec,
            })
        );
        assert_eq!(
            resolved(
                "Make a python script that calls llama.cpp Qwen3VL model to analyze an image contents."
            ),
            SpecResolution::Resolved(SpecRequest {
                spec: SpecSource::Prompt(
                    "Make a python script that calls llama.cpp Qwen3VL model to analyze an image contents."
                        .to_string()
                ),
                root: root.clone(),
                action: SpecAction::Generate,
            })
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_question_containing_for_is_not_mistaken_for_a_spec_name() {
        let root = root("for-cue");
        let prompt = "What measured evidence exists for free roam, unseen detail continuation and branching active set?";
        let resolved = resolve_spec(prompt, &root);
        assert_eq!(
            resolved,
            SpecResolution::Resolved(SpecRequest {
                spec: SpecSource::Prompt(prompt.to_string()),
                root: root.clone(),
                action: SpecAction::Suggest,
            })
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_name_search_is_case_insensitive_and_absent_refuses() {
        let root = root("search");
        assert_eq!(
            resolve_spec("Does the code match Whitepaper?", &root),
            SpecResolution::Resolved(SpecRequest {
                spec: SpecSource::Document(document(&root)),
                root: root.clone(),
                action: SpecAction::Match,
            })
        );
        assert!(matches!(
            resolve_spec("Does the code match missingdoc?", &root),
            SpecResolution::Refused { code: "spec_not_found", .. }
        ));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn two_matching_documents_clarify() {
        let root = root("ambiguous");
        fs::write(root.join("whitepaper.md"), "# Shadow\n").expect("shadow");
        match resolve_spec("Does the code match whitepaper?", &root) {
            SpecResolution::Clarify { candidates, .. } => {
                assert_eq!(candidates.len(), 2, "{candidates:?}");
                assert!(candidates.contains(&document(&root)), "{candidates:?}");
            }
            other => panic!("{other:?}"),
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_named_file_target_keeps_the_root() {
        let root = root("file-target");
        fs::write(root.join("a.py"), "def seed():\n    return 0\n").expect("source");
        match resolve_spec("add a function named word_total to a.py", &root) {
            SpecResolution::Resolved(request) => assert_eq!(request.root, root),
            other => panic!("expected a resolved spec, got {other:?}"),
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_absent_root_or_explicit_document_refuses() {
        let root = root("refuse");
        assert!(matches!(
            resolve_spec(
                "Using docs/whitepaper.md, suggest improvements to ./missing",
                &root
            ),
            SpecResolution::Refused { code: "spec_root", .. }
        ));
        assert!(matches!(
            resolve_spec("Using docs/nope.md, suggest improvements to ./", &root),
            SpecResolution::Refused { code: "spec_not_found", .. }
        ));
        let _ = fs::remove_dir_all(&root);
    }
}
