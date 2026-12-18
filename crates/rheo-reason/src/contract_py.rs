//! The **Python adapter** of the contract law: a docstring `Raises:` entry
//! must correspond to a `raise` site in the body.
//!
//! The law — a documented obligation must hold of the body — is the same as
//! the Rust adapter's (`crate::contract`); only the surface syntax differs.
//! A body that can delegate the raise (a call to a callee, a bare re-raise, a
//! stub) refuses instead of being called a violation.

use crate::contract::Verdict;

/// The `Raises:` entries of a Python docstring.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PyContract {
    pub raises: Vec<String>,
}

/// Parse a Google-style `Raises:` section. Entries are indented under the
/// heading and start with `ExceptionName:`. A `:raises Name:` line is also
/// accepted.
pub fn contract_from_doc(doc: &str) -> PyContract {
    let lines: Vec<&str> = doc.lines().collect();
    let mut raises = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let trimmed = line.trim();
        let indent = line.len() - line.trim_start().len();
        if trimmed.eq_ignore_ascii_case("raises:") {
            index += 1;
            while index < lines.len() {
                let entry = lines[index];
                let entry_trimmed = entry.trim();
                let entry_indent = entry.len() - entry.trim_start().len();
                if entry_trimmed.is_empty() {
                    index += 1;
                    continue;
                }
                if entry_indent <= indent {
                    break;
                }
                if let Some(name) = entry_trimmed.split_once(':').map(|(name, _)| name.trim())
                    && is_exception_name(name)
                {
                    push_name(&mut raises, name);
                }
                index += 1;
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix(":raises ")
            && let Some(name) = rest.split([':', ' ']).next()
            && is_exception_name(name)
        {
            push_name(&mut raises, name);
        }
        index += 1;
    }
    raises.sort();
    raises.dedup();
    PyContract { raises }
}

fn push_name(out: &mut Vec<String>, name: &str) {
    let name = name
        .split(['(', '[', ' '])
        .next()
        .unwrap_or(name)
        .trim()
        .to_string();
    if !name.is_empty() && !out.contains(&name) {
        out.push(name);
    }
}

/// A documented exception name: a bare identifier ending in `Error`,
/// `Exception`, or `Warning` (the closed class Python's own docs use).
fn is_exception_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
        && (name.ends_with("Error")
            || name.ends_with("Exception")
            || name.ends_with("Warning")
            || name.ends_with("Exit")
            || name.ends_with("Interrupt"))
}

/// The facts of a Python function body that matter to a `Raises:` claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PyBody {
    pub raises: Vec<String>,
    pub calls: usize,
    /// A bare `raise` (re-raise) or a stub (`...`, `pass`) leaves the source
    /// of the exception outside the body.
    pub delegated: bool,
}

/// Mask comments and string literals, preserving offsets and newlines.
fn mask(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out = bytes.to_vec();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'#' {
            while index < bytes.len() && bytes[index] != b'\n' {
                out[index] = b' ';
                index += 1;
            }
            continue;
        }
        if bytes[index] == b'"' || bytes[index] == b'\'' {
            let quote = bytes[index];
            let triple =
                bytes.get(index + 1) == Some(&quote) && bytes.get(index + 2) == Some(&quote);
            let width = if triple { 3 } else { 1 };
            let end = (index + width).min(out.len());
            for slot in &mut out[index..end] {
                *slot = b' ';
            }
            index += width;
            while index < bytes.len() {
                let close = bytes[index] == quote
                    && (!triple
                        || (bytes.get(index + 1) == Some(&quote)
                            && bytes.get(index + 2) == Some(&quote)));
                if close {
                    let end = (index + width).min(out.len());
                    for slot in &mut out[index..end] {
                        *slot = b' ';
                    }
                    index += width;
                    break;
                }
                if bytes[index] != b'\n' {
                    out[index] = b' ';
                }
                index += 1;
            }
            continue;
        }
        index += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The body of `def name(...)` as (masked lines, first body indent).
fn body_lines(source: &str, name: &str) -> Option<Vec<String>> {
    let masked = mask(source);
    let lines: Vec<&str> = masked.lines().collect();
    let needle = format!("def {name}(");
    let at = lines
        .iter()
        .position(|line| line.trim_start().starts_with(&needle))?;
    let def_indent = indent(lines[at]);
    // The body starts at the next non-empty line, unless it is a one-liner.
    let mut index = at + 1;
    while index < lines.len() && lines[index].trim().is_empty() {
        index += 1;
    }
    if index >= lines.len() {
        return Some(Vec::new());
    }
    let body_indent = indent(lines[index]);
    if body_indent <= def_indent {
        // `def f(...): return x` on one line, or an empty body.
        let rest = lines[at]
            .split_once(':')
            .map(|(_, rest)| rest.trim().to_string())?;
        return Some(vec![rest]);
    }
    let mut out = Vec::new();
    while index < lines.len() {
        let line = lines[index];
        if !line.trim().is_empty() && indent(line) <= def_indent {
            break;
        }
        out.push(line.to_string());
        index += 1;
    }
    Some(out)
}

/// `raise ValueError(...)` -> `ValueError`; a bare `raise` marks delegation.
fn body_facts(body: &[String]) -> PyBody {
    let mut raises = Vec::new();
    let mut delegated = false;
    let mut calls = 0usize;
    let mut substantive = false;
    for line in body {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("raise") {
            let rest = trimmed.strip_prefix("raise").unwrap_or(trimmed).trim();
            if rest.is_empty() {
                delegated = true;
                substantive = true;
                continue;
            }
            let name = rest
                .split(['(', ' ', ','])
                .next()
                .unwrap_or(rest)
                .rsplit('.')
                .next()
                .unwrap_or(rest);
            if is_exception_name(name) {
                raises.push(name.to_string());
            }
            substantive = true;
            continue;
        }
        if trimmed == "..." || trimmed == "pass" {
            continue;
        }
        substantive = true;
        calls += count_calls(trimmed);
    }
    raises.sort();
    raises.dedup();
    PyBody {
        raises,
        calls,
        delegated: delegated || !substantive,
    }
}

/// Calls to a non-builtin name. A builtin cannot raise the documented
/// exception, so it does not make the body a delegator; a plain name may.
fn count_calls(line: &str) -> usize {
    const BUILTINS: [&str; 12] = [
        "len", "str", "int", "float", "bool", "list", "dict", "set", "tuple", "sorted", "min",
        "max",
    ];
    let bytes = line.as_bytes();
    let mut count = 0;
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            let word = &line[start..index];
            if bytes.get(index) == Some(&b'(')
                && !matches!(
                    word,
                    "if" | "for" | "while" | "return" | "not" | "and" | "or"
                )
                && !BUILTINS.contains(&word)
            {
                count += 1;
            }
            continue;
        }
        index += 1;
    }
    count
}

/// Whether the documented exception can come from an operation the body
/// scan does not model as a `raise`.
fn implicit_raise(name: &str, body: &str) -> bool {
    if name.ends_with("KeyError") || name.ends_with("IndexError") {
        return body.contains('[');
    }
    if name.ends_with("AttributeError") {
        return body.contains('.');
    }
    if name.ends_with("ZeroDivisionError") {
        return body.contains('/');
    }
    if name.ends_with("AssertionError") {
        return body.contains("assert ");
    }
    if name.ends_with("ValueError")
        || name.ends_with("TypeError")
        || name.ends_with("OverflowError")
    {
        return body.contains('(');
    }
    if name.ends_with("OSError") || name.ends_with("IOError") || name.ends_with("FileNotFoundError")
    {
        return body.contains("open(") || body.contains("Path(");
    }
    false
}

/// Check a docstring `Raises:` contract against a Python function body.
pub fn check(doc: &str, source: &str, name: &str, doc_span: &str) -> Verdict {
    let contract = contract_from_doc(doc);
    if contract.raises.is_empty() {
        return Verdict::Refused("no Raises section".to_string());
    }
    let Some(body) = body_lines(source, name) else {
        return Verdict::Refused(format!("no body for `{name}`"));
    };
    let facts = body_facts(&body);
    if facts.delegated {
        return Verdict::Refused("the raise may be in a callee or a re-raise".to_string());
    }
    let missing: Vec<&String> = contract
        .raises
        .iter()
        .filter(|name| !facts.raises.contains(name))
        .collect();
    if missing.is_empty() {
        return Verdict::Satisfied;
    }
    if facts.calls > 0 {
        return Verdict::Refused("the raise may be in a callee".to_string());
    }
    // A documented exception may be implicit: a dict subscript raises
    // `KeyError`, `int(text)` raises `ValueError`, and so on. The adapter
    // refuses rather than calling the doc a violation.
    let body = body.join("\n");
    for name in &missing {
        if implicit_raise(name, &body) {
            return Verdict::Refused(format!("`{name}` may be raised implicitly by the body"));
        }
    }
    if !facts.raises.is_empty() {
        return Verdict::Refused(format!(
            "a different exception is raised: {}",
            facts.raises.join(", ")
        ));
    }
    Verdict::Violated {
        law: "raises",
        doc_span: doc_span.to_string(),
        source_span: format!("def {name} has no raise site"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> &'static str {
        "Do a thing.\n\nRaises:\n    ValueError: if the input is bad.\n    OSError: if the disk is full.\n"
    }

    #[test]
    fn a_raises_section_parses_google_and_sphinx_forms() {
        assert_eq!(
            contract_from_doc(doc()).raises,
            vec!["OSError".to_string(), "ValueError".to_string()]
        );
        assert_eq!(
            contract_from_doc(":raises KeyError: when missing").raises,
            vec!["KeyError".to_string()]
        );
        assert!(contract_from_doc("No obligations.").raises.is_empty());
    }

    #[test]
    fn a_direct_raise_satisfies_and_a_quiet_body_violates() {
        let source = "def parse(text):\n    if not text:\n        raise ValueError('empty')\n    return text\n";
        // The full doc also lists OSError, which is not raised here.
        assert!(matches!(
            check(doc(), source, "parse", "doc:1"),
            Verdict::Refused(_)
        ));
        let only = "Raises:\n    ValueError: if empty.\n";
        assert_eq!(check(only, source, "parse", "doc:1"), Verdict::Satisfied);
        let quiet = "def add(a, b):\n    return a + b\n";
        assert!(matches!(
            check(only, quiet, "add", "doc:1"),
            Verdict::Violated { law: "raises", .. }
        ));
    }

    #[test]
    fn a_callee_or_a_different_exception_refuses() {
        let calls = "def parse(text):\n    return helper(text)\n";
        assert!(matches!(
            check(doc(), calls, "parse", "doc:1"),
            Verdict::Refused(_)
        ));
        let other = "def parse(text):\n    raise KeyError(text)\n";
        assert!(matches!(
            check(doc(), other, "parse", "doc:1"),
            Verdict::Refused(_)
        ));
    }
}
