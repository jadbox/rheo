//! The transform request: `replace "dogs" with "cats" in notes.md`.
//!
//! A code path refuses here: a blind text replace is legal for prose spans, not
//! for a code identifier, which the language adapter/LSP owns.

use super::Refusal;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformIntent {
    pub find: String,
    pub replace: String,
    pub path: PathBuf,
    /// A write is explicit: the prompt says `and overwrite`, or the CLI adds
    /// `--write`. A bare replace is a preview.
    pub write: bool,
}

pub fn parse(text: &str) -> Result<TransformIntent, Refusal> {
    let body = text.trim().strip_prefix("replace ").ok_or_else(shape)?;
    let (left, right) = body.split_once(" with ").ok_or_else(shape)?;
    let (right, path) = right.rsplit_once(" in ").ok_or_else(shape)?;
    let find = unquote(left).ok_or_else(shape)?;
    let replace = unquote(right).ok_or_else(shape)?;
    let (path, write) = split_write(path.trim());
    // A path with whitespace or quotes is not a path: the ` in ` that
    // produced it came from inside the quoted replacement (a loop body's
    // `for w in xs`), and this prompt belongs to the code planner, whose
    // refusal must not be pre-empted by a misparse here.
    if path.contains(|ch: char| ch.is_whitespace() || ch == '"' || ch == '\'') {
        return Err(shape());
    }
    let path = PathBuf::from(path);
    if path.as_os_str().is_empty() {
        return Err(shape());
    }
    if !crate::code_reader::is_prose_path(&path) {
        return Err(Refusal::new(
            "code_identifier_requires_lsp",
            format!(
                "`{}` is not prose; edit code through the language adapter",
                path.display()
            ),
        ));
    }
    Ok(TransformIntent {
        find,
        replace,
        path,
        write,
    })
}

/// The write suffix is explicit and stripped from the path.
fn split_write(path: &str) -> (&str, bool) {
    for suffix in [" and overwrite", " and save", " and write"] {
        if let Some(path) = path.strip_suffix(suffix) {
            return (path.trim(), true);
        }
    }
    (path, false)
}

fn shape() -> Refusal {
    Refusal::new(
        "intent_shape",
        "expected `replace \"old\" with \"new\" in <prose file>`",
    )
}

fn unquote(text: &str) -> Option<String> {
    let text = text.trim();
    if text.len() >= 2 {
        let bytes = text.as_bytes();
        let quote = bytes[0];
        if (quote == b'"' || quote == b'\'') && bytes[bytes.len() - 1] == quote {
            let inner = &text[1..text.len() - 1];
            return (!inner.is_empty()).then(|| inner.to_string());
        }
    }
    (!text.is_empty()).then(|| text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quoted_replace_names_the_prose_file() {
        let intent = parse("replace \"dogs\" with \"cats\" in notes.md").expect("intent");
        assert_eq!(intent.find, "dogs");
        assert_eq!(intent.replace, "cats");
        assert_eq!(intent.path, PathBuf::from("notes.md"));
        assert!(!intent.write);
    }

    #[test]
    fn a_write_suffix_is_explicit_and_not_part_of_the_path() {
        let intent =
            parse("replace \"dogs\" with \"cats\" in notes.md and overwrite").expect("intent");
        assert_eq!(intent.path, PathBuf::from("notes.md"));
        assert!(intent.write);
    }

    #[test]
    fn a_code_path_refuses_to_the_lsp() {
        let error = parse("replace \"dogs\" with \"cats\" in src/lib.rs").unwrap_err();
        assert_eq!(error.code, "code_identifier_requires_lsp");
    }

    #[test]
    fn a_malformed_request_refuses_by_name() {
        for text in [
            "replace dogs with cats",
            "replace \"dogs\" cats in a.md",
            "hello",
        ] {
            assert_eq!(parse(text).unwrap_err().code, "intent_shape", "{text}");
        }
    }
}
