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

#[cfg(test)]
mod tests {
    use super::*;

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
