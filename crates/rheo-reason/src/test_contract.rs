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

use crate::code_eval::{FnDef, Value, evaluate_with};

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
    let consts = module_consts(source);
    let functions = function_defs(source);
    let code = code_only(source);
    check_with(source, name, &consts, &functions, &code)
}

/// Judge many functions in one file. The module tables and the code mask are
/// prepared once, not once per name: a 40-name file scans its source once.
pub fn check_many(source: &str, names: &[String]) -> Vec<(String, TestVerdict)> {
    let consts = module_consts(source);
    let functions = function_defs(source);
    let code = code_only(source);
    names
        .iter()
        .map(|name| {
            (
                name.clone(),
                check_with(source, name, &consts, &functions, &code),
            )
        })
        .collect()
}

fn check_with(
    source: &str,
    name: &str,
    consts: &BTreeMap<String, Value>,
    functions: &BTreeMap<String, FnDef>,
    code: &str,
) -> TestVerdict {
    let Some(slice) = crate::code_source::function_slice(source, name) else {
        return TestVerdict::Refused(format!("no function `{name}` in the file"));
    };
    let params = crate::code_source::parameter_names(slice);
    let Some(open) = slice.find('{') else {
        return TestVerdict::Refused(format!("no body for `{name}`"));
    };
    let body = slice[open + 1..slice.len() - 1].trim();
    let mut checked = 0usize;
    let mut skipped = 0usize;
    let mut found = 0usize;
    // Assertions are read from code, never from a string or a comment: a test
    // fixture that quotes `assert!` must not judge the function it describes.
    for (line, code_line) in source.lines().zip(code.lines()) {
        if !code_line.contains("assert_eq!(") {
            continue;
        }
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
        let Ok(outcome) = evaluate_with(body, &args, consts, functions) else {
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
    for (line, code_line) in source.lines().zip(code.lines()) {
        if !code_line.contains("assert!(") {
            continue;
        }
        let Some((call, _)) = assert_truth(line.trim()) else {
            continue;
        };
        // A method on the call (`discover(...).is_empty()`) is judged by
        // evaluating the whole expression against the file's functions.
        let Some(args_text) = call_arguments(call, name) else {
            if !mentions_call(call, name) {
                continue;
            }
            found += 1;
            match evaluate_with(call, &[], consts, functions) {
                Ok(outcome) if outcome.value == Value::Bool(true) => checked += 1,
                Ok(outcome) => {
                    return TestVerdict::Violates {
                        call: call.to_string(),
                        got: outcome.value.display(),
                        want: "true".to_string(),
                    };
                }
                Err(_) => skipped += 1,
            }
            continue;
        };
        found += 1;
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
        let Ok(outcome) = evaluate_with(body, &args, consts, functions) else {
            skipped += 1;
            continue;
        };
        if outcome.value == Value::Bool(true) {
            checked += 1;
        } else {
            return TestVerdict::Violates {
                call: call.to_string(),
                got: outcome.value.display(),
                want: "true".to_string(),
            };
        }
    }
    for (line, code_line) in source.lines().zip(code.lines()) {
        if !code_line.contains("assert_ne!(") {
            continue;
        }
        let Some((left, right)) = assert_two(line.trim(), "assert_ne!(") else {
            continue;
        };
        if !mentions_call(left, name) && !mentions_call(right, name) {
            continue;
        }
        found += 1;
        let (Ok(got), Ok(want)) = (
            operand(left, name, &params, body, consts, functions),
            operand(right, name, &params, body, consts, functions),
        ) else {
            skipped += 1;
            continue;
        };
        match relation("!=", &got, &want) {
            Some(true) => checked += 1,
            Some(false) => {
                return TestVerdict::Violates {
                    call: format!("{left} != {right}"),
                    got: format!("{} != {}", got.display(), want.display()),
                    want: "a true comparison".to_string(),
                };
            }
            None => skipped += 1,
        }
    }
    for (line, code_line) in source.lines().zip(code.lines()) {
        if !code_line.contains("assert!(") {
            continue;
        }
        let Some((left, op, right)) = assert_relation(line.trim()) else {
            continue;
        };
        // The judgment is about `name`: at least one operand must call it.
        if !mentions_call(left, name) && !mentions_call(right, name) {
            continue;
        }
        found += 1;
        let (Ok(got), Ok(want)) = (
            operand(left, name, &params, body, consts, functions),
            operand(right, name, &params, body, consts, functions),
        ) else {
            skipped += 1;
            continue;
        };
        match relation(op, &got, &want) {
            Some(true) => checked += 1,
            Some(false) => {
                return TestVerdict::Violates {
                    call: format!("{left} {op} {right}"),
                    got: format!("{} {op} {}", got.display(), want.display()),
                    want: "a true comparison".to_string(),
                };
            }
            None => skipped += 1,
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

/// The source with string, raw-string, and line-comment contents blanked, so
/// a quoted `assert!` is data, not a test. Newlines are preserved.
pub fn code_only(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out = bytes.to_vec();
    let blank = |out: &mut [u8], from: usize, to: usize| {
        let to = to.min(out.len());
        for (offset, slot) in out[from..to].iter_mut().enumerate() {
            if bytes[from + offset] != b'\n' {
                *slot = b' ';
            }
        }
    };
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            let start = index;
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            blank(&mut out, start, index);
            continue;
        }
        // A block comment, `/** */` included, nests in Rust: a `fn` inside a
        // doc example is shown, not declared.
        if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
            let start = index;
            let mut depth = 0usize;
            index += 2;
            depth += 1;
            while index < bytes.len() && depth > 0 {
                if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
                    depth += 1;
                    index += 2;
                } else if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
                    depth -= 1;
                    index += 2;
                } else {
                    index += 1;
                }
            }
            blank(&mut out, start, index);
            continue;
        }
        // `r"..."`, `r#"..."#`, and the byte-string `br#"..."#` forms.
        let raw = if byte == b'r' {
            Some(index)
        } else if byte == b'b' && bytes.get(index + 1) == Some(&b'r') {
            Some(index + 1)
        } else {
            None
        };
        if let Some(raw) = raw {
            let mut cursor = raw + 1;
            let mut hashes = 0usize;
            while bytes.get(cursor) == Some(&b'#') {
                hashes += 1;
                cursor += 1;
            }
            if bytes.get(cursor) == Some(&b'"') {
                let mut end = cursor + 1;
                while end < bytes.len() {
                    if bytes[end] == b'"'
                        && (0..hashes).all(|k| bytes.get(end + 1 + k) == Some(&b'#'))
                    {
                        end += 1 + hashes;
                        break;
                    }
                    end += 1;
                }
                blank(&mut out, index, end.min(bytes.len()));
                index = end;
                continue;
            }
        }
        if byte == b'"' {
            let start = index;
            let mut cursor = index + 1;
            while cursor < bytes.len() {
                match bytes[cursor] {
                    b'\\' => cursor += 2,
                    b'"' => {
                        cursor += 1;
                        break;
                    }
                    b'\n' => break,
                    _ => cursor += 1,
                }
            }
            blank(&mut out, start, cursor.min(bytes.len()));
            index = cursor;
            continue;
        }
        index += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| source.to_string())
}

/// Does `text` begin with a call to `name`? A method may follow the call.
fn mentions_call(text: &str, name: &str) -> bool {
    let text = text.trim().trim_start_matches('&').trim_start();
    text.strip_prefix(name)
        .is_some_and(|rest| rest.starts_with('('))
}

/// Evaluate one operand of a relation: a call to `name` with literal
/// arguments, or a literal. Anything else refuses.
fn operand(
    text: &str,
    name: &str,
    params: &[String],
    body: &str,
    consts: &BTreeMap<String, Value>,
    functions: &BTreeMap<String, FnDef>,
) -> Result<Value, ()> {
    let Some(args_text) = call_arguments(text, name) else {
        // A method on a call (`discover("...").is_empty()`) or a call to a
        // same-file helper still evaluates if every argument is grounded.
        return evaluate_with(text.trim_start_matches('&'), &[], consts, functions)
            .map(|outcome| outcome.value)
            .or_else(|_| literal(text).ok_or(()));
    };
    let mut values = Vec::new();
    for arg in split_top(args_text) {
        values.push(literal(arg).ok_or(())?);
    }
    if values.len() != params.len() {
        return Err(());
    }
    let args: Vec<(&str, Value)> = params.iter().map(String::as_str).zip(values).collect();
    evaluate_with(body, &args, consts, functions)
        .map(|outcome| outcome.value)
        .map_err(|_| ())
}

/// `left <op> right` for the values the evaluator models; `None` when the
/// values do not compare.
fn relation(op: &str, left: &Value, right: &Value) -> Option<bool> {
    let ordering = match (left, right) {
        (Value::Int(a), Value::Int(b)) => a.partial_cmp(b),
        (Value::Str(a), Value::Str(b)) => a.partial_cmp(b),
        (Value::Char(a), Value::Char(b)) => a.partial_cmp(b),
        _ => None,
    };
    match op {
        "==" => Some(left == right),
        "!=" => Some(left != right),
        "<" => ordering.map(|order| order.is_lt()),
        "<=" => ordering.map(|order| order.is_le()),
        ">" => ordering.map(|order| order.is_gt()),
        ">=" => ordering.map(|order| order.is_ge()),
        _ => None,
    }
}

/// `assert!(<left> <op> <right>)` at the top level: a relative observation.
fn assert_relation(line: &str) -> Option<(&str, &str, &str)> {
    let at = line.find("assert!(")?;
    let rest = &line[at + "assert!(".len()..];
    let mut depth = 0usize;
    let mut close = None;
    for (index, ch) in rest.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => {
                close = Some(index);
                break;
            }
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    let inner = &rest[..close?];
    let (at, op) = comparison(inner)?;
    Some((inner[..at].trim(), op, inner[at + op.len()..].trim()))
}

/// The first comparison operator outside brackets and strings.
fn comparison(text: &str) -> Option<(usize, &'static str)> {
    const OPS: [&str; 6] = ["<=", ">=", "==", "!=", "<", ">"];
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut string = false;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if string {
            if byte == b'\\' {
                index += 2;
                continue;
            }
            if byte == b'"' {
                string = false;
            }
            index += 1;
            continue;
        }
        match byte {
            b'"' => string = true,
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ if depth == 0 => {
                for op in OPS {
                    if text[index..].starts_with(op) {
                        return Some((index, op));
                    }
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// `assert!(f(<literal args>))`: a positive boolean observation. A message
/// clause after a top-level comma is allowed.
fn assert_truth(line: &str) -> Option<(&str, &str)> {
    let at = line.find("assert!(")?;
    let rest = &line[at + "assert!(".len()..];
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
    let (call, _) = match split {
        Some(comma) => (&rest[..comma], &rest[comma + 1..]),
        None => (rest, ""),
    };
    let call = call.trim().trim_end_matches(");").trim();
    if call.contains("==") || call.contains("!=") || call.contains('<') || call.contains('>') {
        return None;
    }
    Some((call, call))
}

/// Every `fn name(params) { body }` in the file, so an assertion may call a
/// helper in the same file.
fn function_defs(source: &str) -> BTreeMap<String, FnDef> {
    let mut out = BTreeMap::new();
    let mut from = 0usize;
    while let Some(at) = source[from..].find("fn ") {
        let at = from + at;
        from = at + 3;
        let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
        let prefix = source[line_start..at].trim();
        if !prefix.is_empty()
            && !prefix.split_whitespace().all(|word| {
                matches!(
                    word,
                    "pub" | "pub(crate)" | "async" | "const" | "unsafe" | "extern" | "default"
                )
            })
        {
            continue;
        }
        let Some(slice) = crate::code_source::function_slice(source, {
            let rest = &source[at + 3..];
            match rest.find('(') {
                Some(end) => rest[..end].trim(),
                None => continue,
            }
        }) else {
            continue;
        };
        let name = source[at + 3..]
            .split('(')
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }
        let params = crate::code_source::parameter_names(slice);
        if let Some(open) = slice.find('{') {
            out.insert(
                name,
                FnDef {
                    params,
                    body: slice[open + 1..slice.len() - 1].trim().to_string(),
                },
            );
        }
    }
    out
}

/// `assert_eq!(left, right)` at the top level, split at the first top comma.
fn assert_pair(line: &str) -> Option<(&str, &str)> {
    assert_two(line, "assert_eq!(")
}

/// Two top-level arguments after `marker`.
fn assert_two<'a>(line: &'a str, marker: &str) -> Option<(&'a str, &'a str)> {
    let at = line.find(marker)?;
    let rest = &line[at + marker.len()..];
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

/// The argument text when `call` is exactly `<name>(…)`; a method after the
/// call (`f(…).len()`) is not an argument list.
fn call_arguments<'a>(call: &'a str, name: &str) -> Option<&'a str> {
    let rest = call.trim_start().strip_prefix(name)?.trim_start();
    let inner = rest.strip_prefix('(')?;
    let bytes = inner.as_bytes();
    let mut depth = 1i32;
    let mut string = false;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if string {
            match byte {
                b'\\' => index += 1,
                b'"' => string = false,
                _ => {}
            }
            index += 1;
            continue;
        }
        match byte {
            b'"' => string = true,
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return inner[index + 1..]
                        .trim()
                        .is_empty()
                        .then(|| &inner[..index]);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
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

    #[test]
    fn an_ordinal_relation_is_a_judgment() {
        let source = r#"
fn rank(x: i64) -> i64 { x }

#[test]
fn tests() {
    assert!(rank(1) < rank(2));
    assert!(rank(3) > rank(2));
}
"#;
        assert_eq!(
            check(source, "rank"),
            TestVerdict::Satisfies {
                checked: 2,
                skipped: 0
            }
        );
    }

    #[test]
    fn a_false_relation_is_a_violation() {
        let source = r#"
fn rank(x: i64) -> i64 { x }

#[test]
fn tests() { assert!(rank(1) > rank(2)); }
"#;
        let verdict = check(source, "rank");
        assert!(
            matches!(verdict, TestVerdict::Violates { .. }),
            "{verdict:?}"
        );
    }
}
