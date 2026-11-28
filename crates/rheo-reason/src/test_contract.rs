//! A contract derived from a function's own tests.
//!
//! When a doc comment is not a mechanism, the tests are the contract: for a
//! function `f`, every `assert_eq!(f(<literal args>), <literal>)` in the same
//! file is a value observation. The body is evaluated on those arguments and
//! compared with the assertion. A disagreement is the test's own witness, so a
//! violation is structural rather than guessed; anything the evaluator cannot
//! run refuses with a count.
//!
//! The scan is deliberately small: literal arguments, a literal expectation,
//! and one function. A call to another function, a struct, an enum, or a
//! borrow the evaluator does not model refuses.

use std::collections::BTreeMap;

use crate::code_eval::{Value, evaluate_with};

/// The judgment of a body against its tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestVerdict {
    /// Every evaluable assert holds.
    Satisfies { checked: usize, skipped: usize },
    /// A test's own call disagrees with the body.
    Violates {
        call: String,
        got: String,
        want: String,
    },
    /// No test, or none the evaluator can run.
    Refused(String),
}

/// Judge `name`'s body against the literal-argument assertions in `source`.
pub fn check(source: &str, name: &str) -> TestVerdict {
    let Some((params, body)) = function_parts(source, name) else {
        return TestVerdict::Refused(format!("no function `{name}` in the file"));
    };
    let consts = module_consts(source);
    let mut checked = 0usize;
    let mut skipped = 0usize;
    let mut found = 0usize;
    for line in source.lines() {
        let Some((left, right)) = assert_pair(line.trim()) else {
            continue;
        };
        let Some(args_text) = call_arguments(left, name) else {
            continue;
        };
        found += 1;
        let Some(want) = literal(right) else {
            skipped += 1;
            continue;
        };
        let mut values = Vec::new();
        let mut ok = true;
        for arg in split_top(args_text) {
            match literal(arg) {
                Some(value) => values.push(value),
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if !ok || values.len() != params.len() {
            skipped += 1;
            continue;
        }
        let args: Vec<(&str, Value)> = params.iter().map(String::as_str).zip(values).collect();
        let functions = BTreeMap::new();
        let Ok(outcome) = evaluate_with(body, &args, &consts, &functions) else {
            skipped += 1;
            continue;
        };
        if outcome.value == want {
            checked += 1;
        } else {
            return TestVerdict::Violates {
                call: left.to_string(),
                got: outcome.value.display(),
                want: want.display(),
            };
        }
    }
    if found == 0 {
        return TestVerdict::Refused(format!("`{name}` has no literal-argument test"));
    }
    if checked == 0 {
        return TestVerdict::Refused(format!(
            "`{name}` has {found} test(s); none is evaluable ({skipped} skipped)"
        ));
    }
    TestVerdict::Satisfies { checked, skipped }
}

/// The declared parameter names and the brace-balanced body of `name`.
fn function_parts<'a>(source: &'a str, name: &str) -> Option<(Vec<String>, &'a str)> {
    let needle = format!("fn {name}(");
    let at = source.find(&needle)?;
    let open_paren = at + needle.len() - 1;
    let close_paren = source[open_paren..]
        .find(')')
        .map(|offset| open_paren + offset)?;
    let params = &source[open_paren + 1..close_paren];
    let mut names = Vec::new();
    for param in params.split(',') {
        let param = param.trim();
        if param.is_empty() {
            continue;
        }
        let (name, _) = param.split_once(':')?;
        let name = name
            .trim()
            .trim_start_matches("mut ")
            .trim_start_matches('&')
            .trim();
        if !name.is_empty() && name != "self" {
            names.push(name.to_string());
        }
    }
    let open = close_paren + source[close_paren..].find('{')?;
    let mut depth = 0usize;
    let mut close = None;
    for (offset, ch) in source[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    close = Some(open + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    Some((names, source[open + 1..close].trim()))
}

/// `assert_eq!(left, right)` at the top level, split at the first top comma.
fn assert_pair(line: &str) -> Option<(&str, &str)> {
    let at = line.find("assert_eq!(")?;
    let rest = &line[at + "assert_eq!(".len()..];
    let mut depth = 0usize;
    let mut split = None;
    for (index, ch) in rest.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                split = Some(index);
                break;
            }
            _ => {}
        }
    }
    let comma = split?;
    let left = rest[..comma].trim();
    let right = rest[comma + 1..].trim().trim_end_matches(");").trim();
    Some((left, right))
}

/// The argument text when `call` is exactly `<name>(…)`.
fn call_arguments<'a>(call: &'a str, name: &str) -> Option<&'a str> {
    let rest = call.strip_prefix(name)?.trim_start();
    let inner = rest.strip_prefix('(')?;
    let close = inner.rfind(')')?;
    inner[close + 1..]
        .trim()
        .is_empty()
        .then(|| &inner[..close])
}

/// `const NAME: T = <literal>;`
fn module_consts(source: &str) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("const ") else {
            continue;
        };
        let Some((left, right)) = rest.split_once('=') else {
            continue;
        };
        let name = left.split(':').next().unwrap_or("").trim();
        let value = right.split(';').next().unwrap_or("");
        if let Some(value) = literal(value) {
            out.insert(name.to_string(), value);
        }
    }
    out
}

/// A ground literal argument or expectation.
fn literal(text: &str) -> Option<Value> {
    let mut text = text.trim();
    while let Some(rest) = text.strip_prefix('&') {
        text = rest.trim();
    }
    if text == "true" || text == "false" {
        return Some(Value::Bool(text == "true"));
    }
    if let Ok(value) = text.parse::<i64>() {
        return Some(Value::Int(value));
    }
    if let Some(inner) = text
        .strip_prefix("\"")
        .and_then(|rest| rest.strip_suffix('"'))
    {
        return Some(Value::Str(unescape(inner)));
    }
    if let Some(inner) = text
        .strip_prefix("vec![")
        .and_then(|rest| rest.strip_suffix(']'))
    {
        let mut items = Vec::new();
        for part in split_top(inner) {
            if part.trim().is_empty() {
                continue;
            }
            items.push(literal(part)?);
        }
        return Some(Value::List(items));
    }
    if let Some(inner) = text
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        let mut items = Vec::new();
        for part in split_top(inner) {
            if part.trim().is_empty() {
                continue;
            }
            items.push(literal(part)?);
        }
        return Some(Value::List(items));
    }
    None
}

/// Rust string escapes in a source literal (`\n`, `\t`, `\"`, …).
fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Split at top-level commas, ignoring strings and brackets.
fn split_top(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'"' => {
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index += 2;
                    } else if bytes[index] == b'"' {
                        break;
                    } else {
                        index += 1;
                    }
                }
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                out.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    out.push(&text[start..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"
const LIMIT: i64 = 10;

fn below(x: i64) -> i64 {
    if x < LIMIT { 1 } else { 0 }
}

#[test]
fn tests() {
    assert_eq!(below(9), 1);
    assert_eq!(below(10), 0);
}
"#;

    #[test]
    fn a_passing_test_is_satisfied() {
        assert_eq!(
            check(SOURCE, "below"),
            TestVerdict::Satisfies {
                checked: 2,
                skipped: 0
            }
        );
    }

    #[test]
    fn a_disagreeing_test_is_a_violation_with_its_own_call() {
        let source = SOURCE.replace("assert_eq!(below(9), 1);", "assert_eq!(below(9), 7);");
        let verdict = check(&source, "below");
        assert!(
            matches!(verdict, TestVerdict::Violates { .. }),
            "{verdict:?}"
        );
        if let TestVerdict::Violates { call, got, want } = verdict {
            assert!(call.contains("below(9)"), "{call}");
            assert_eq!(got, "1");
            assert_eq!(want, "7");
        }
    }

    #[test]
    fn a_function_without_a_literal_test_refuses() {
        let verdict = check("fn f(x: i64) -> i64 { x + 1 }", "f");
        assert!(matches!(verdict, TestVerdict::Refused(_)), "{verdict:?}");
    }
}
