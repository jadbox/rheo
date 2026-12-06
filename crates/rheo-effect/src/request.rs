//! The request input normalizer shared by the CLI and the service.
//!
//! `@path` is one target everywhere: this module strips the marker before any
//! parser sees it. An existing file or directory is a target; an email
//! (`a@b.com`) and an unresolved `@word` stay prose. A path-like token that
//! does not exist is a named missing target. The one normalizer lives here, not
//! in the CLI, so the service can build the same request.

use std::path::Path;

/// A document/ledger extension makes a `@token` a target; a prose `@word` or a
/// `@user.name` mention does not.
const DOCUMENT: &[&str] = &["pdf", "txt", "md", "markdown", "rhl"];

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
}
