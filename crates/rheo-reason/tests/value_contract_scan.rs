//! Stage 0b: does a value-contract corpus exist?
//!
//! Counts candidate pairs where a function's doc states a value postcondition
//! (`returns the sum`, `never returns zero`, `returns x + y`) or a test asserts
//! a call's value (`assert_eq!(f(2, 3), 5)`). The count decides whether the
//! straight-line prover has a consumer.

use rheo_reason::code_eval::{FnDef, Value};
use std::path::{Path, PathBuf};

fn files() -> Vec<PathBuf> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace = manifest
        .parent()
        .and_then(|path| path.parent())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| manifest.clone());
    let mut roots = vec![manifest.join("src")];
    if let Ok(entries) = std::fs::read_dir(workspace.join("crates")) {
        for entry in entries.flatten() {
            let src = entry.path().join("src");
            if src.is_dir() {
                roots.push(src);
            }
        }
    }
    let mut out = Vec::new();
    for root in roots {
        collect(&root, &mut out);
    }
    out.sort();
    out
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// Replace comments, strings, chars, and raw strings with spaces, preserving
/// offsets and newlines, so brace matching sees code only.
fn mask(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out = bytes.to_vec();
    let blank = |out: &mut Vec<u8>, start: usize, end: usize| {
        for byte in &mut out[start..end] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    };
    let mut index = 0usize;
    while index < bytes.len() {
        let two = bytes.get(index + 1).copied();
        if bytes[index] == b'/' && two == Some(b'/') {
            let start = index;
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            blank(&mut out, start, index);
            continue;
        }
        if bytes[index] == b'/' && two == Some(b'*') {
            let start = index;
            index += 2;
            while index + 1 < bytes.len() && !(bytes[index] == b'*' && bytes[index + 1] == b'/') {
                index += 1;
            }
            index = (index + 2).min(bytes.len());
            blank(&mut out, start, index);
            continue;
        }
        if bytes[index] == b'r' {
            let mut cursor = index + 1;
            let mut hashes = 0usize;
            while bytes.get(cursor) == Some(&b'#') {
                hashes += 1;
                cursor += 1;
            }
            if bytes.get(cursor) == Some(&b'"')
                && index > 0
                && !bytes[index - 1].is_ascii_alphanumeric()
            {
                let start = index;
                cursor += 1;
                while cursor < bytes.len() {
                    if bytes[cursor] == b'"' {
                        let mut tail = cursor + 1;
                        let mut seen = 0usize;
                        while seen < hashes && bytes.get(tail) == Some(&b'#') {
                            seen += 1;
                            tail += 1;
                        }
                        if seen == hashes {
                            cursor = tail;
                            break;
                        }
                    }
                    cursor += 1;
                }
                blank(&mut out, start, cursor);
                index = cursor;
                continue;
            }
        }
        if bytes[index] == b'"' {
            let start = index;
            index += 1;
            while index < bytes.len() {
                if bytes[index] == b'\\' {
                    index += 2;
                } else if bytes[index] == b'"' {
                    index += 1;
                    break;
                } else {
                    index += 1;
                }
            }
            blank(&mut out, start, index);
            continue;
        }
        if bytes[index] == b'\'' {
            // A char literal closes; a lifetime has no closing quote.
            let char_literal = bytes.get(index + 1) == Some(&b'\\')
                || (index + 2 < bytes.len() && bytes[index + 2] == b'\'');
            if char_literal {
                let start = index;
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index += 2;
                    } else if bytes[index] == b'\'' {
                        index += 1;
                        break;
                    } else {
                        index += 1;
                    }
                }
                blank(&mut out, start, index);
                continue;
            }
        }
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The closing brace matching the `{` at `open` in masked text.
fn matching_brace(masked: &str, open: usize) -> Option<usize> {
    let bytes = masked.as_bytes();
    let mut depth = 0usize;
    let mut index = open;
    while index < bytes.len() {
        match bytes[index] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// Function bodies in one file, keyed by name. A declaration without a body
/// (`fn f();` in a trait) is skipped.
fn bodies(text: &str) -> std::collections::BTreeMap<String, String> {
    let masked = mask(text);
    let mut out = std::collections::BTreeMap::new();
    let mut offset = 0usize;
    for line in text.lines() {
        let start = offset;
        offset += line.len() + 1;
        let Some(name) = fn_name(line.trim_start()) else {
            continue;
        };
        let Some(open) = masked[start..].find('{').map(|at| start + at) else {
            continue;
        };
        if let Some(semi) = masked[start..].find(';').map(|at| start + at)
            && semi < open
        {
            continue;
        }
        let Some(close) = matching_brace(&masked, open) else {
            continue;
        };
        out.entry(name.to_string())
            .or_insert_with(|| text[open + 1..close].to_string());
    }
    out
}

/// A body the v0 string effect IR could model: assignments, if/else, returns,
/// and a small closed set of string methods, with no parse, format, filesystem,
/// match, or fallible call.
fn v0_string_body(body: &str) -> bool {
    const ALLOWED: [&str; 9] = [
        ".split_whitespace(",
        ".split(",
        ".join(",
        ".trim(",
        ".to_lowercase(",
        ".replace(",
        ".chars(",
        ".len(",
        ".contains(",
    ];
    const FORBIDDEN: [&str; 18] = [
        "parse(",
        "format!",
        "fs::",
        "std::",
        "Path",
        "HashMap",
        "BTreeMap",
        "match ",
        "=>",
        "unwrap(",
        "expect(",
        "read_to_string",
        "write!",
        "find(",
        "char_indices",
        "strip_prefix",
        "trim_start_matches",
        "?",
    ];
    ALLOWED.iter().any(|method| body.contains(method))
        && !FORBIDDEN.iter().any(|marker| body.contains(marker))
}

/// A string expression without loops, match, indexing, or fallible calls:
/// a body a small exact string effect IR can model.
fn string_exact_body(body: &str) -> bool {
    v0_string_body(body)
        && !["for ", "while ", "loop ", "match ", "?", "["]
            .iter()
            .any(|marker| body.contains(marker))
}

/// Integer-only, call-free, loop-free: a body a small exact effect IR can
/// model without floats, strings, methods, or opaque calls.
fn int_exact_body(body: &str) -> bool {
    if body.contains('"')
        || body.contains(" as f32")
        || body.contains(" as f64")
        || body.contains("for ")
        || body.contains("while ")
        || body.contains("loop ")
        || body.contains("unsafe")
        || body.contains("match ")
    {
        return false;
    }
    // A float literal: a digit, a dot, a digit.
    let bytes = body.as_bytes();
    if bytes
        .windows(3)
        .any(|w| w[0].is_ascii_digit() && w[1] == b'.' && w[2].is_ascii_digit())
    {
        return false;
    }
    // A call: a word immediately followed by `(`, excluding control forms.
    let mut word = String::new();
    for ch in body.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            word.push(ch);
            continue;
        }
        if ch == '('
            && !word.is_empty()
            && !matches!(
                word.as_str(),
                "if" | "match" | "while" | "for" | "return" | "Some" | "Ok" | "Err"
            )
        {
            return false;
        }
        word.clear();
    }
    // It must actually compute: a digit or an operator.
    body.chars().any(|ch| ch.is_ascii_digit())
        && [
            " + ", " - ", " * ", " / ", " % ", " < ", " > ", " == ", " != ",
        ]
        .iter()
        .any(|op| body.contains(op))
}

/// What the body needs beyond a plain method chain.
fn body_features(body: &str) -> &'static str {
    if body.contains('|') {
        "closure"
    } else if body.contains("format!") {
        "format"
    } else if body.contains("collect")
        || body.contains(".map(")
        || body.contains(".filter(")
        || body.contains("for ")
        || body.contains("while ")
    {
        "iterator-or-loop"
    } else if body.contains('.') {
        "plain-chain"
    } else {
        "other"
    }
}

/// The shape of the body, by the largest coverable class.
fn body_shape(body: &str) -> &'static str {
    let lower = body.to_lowercase();
    let string_methods = [
        ".trim(",
        ".split(",
        ".join(",
        ".replace(",
        ".to_lowercase(",
        ".to_uppercase(",
        ".chars(",
        ".starts_with(",
        ".ends_with(",
        ".contains(",
        ".push_str(",
        ".concat(",
        ".as_str(",
    ];
    if string_methods.iter().any(|method| lower.contains(method)) {
        return "string-transform";
    }
    let arithmetic = [
        " + ", " - ", " * ", " / ", " % ", ".min(", ".max(", ".abs(", ".pow(", " += ", " -= ",
    ];
    if arithmetic.iter().any(|operator| lower.contains(operator)) {
        return "arithmetic";
    }
    if lower.contains("match ") && body.matches("=>").count() >= 2 {
        return "literal-map";
    }
    if lower.contains("if ") && lower.contains("else") {
        return "literal-map";
    }
    "other"
}

/// A doc sentence that states a value, not just a shape.
fn value_cue(text: &str) -> bool {
    let lower = text.to_lowercase();
    if !lower.contains("return") && !lower.contains("result is") {
        return false;
    }
    [
        "sum",
        "product",
        "difference",
        "quotient",
        "remainder",
        "count",
        "number of",
        "length",
        "size",
        "maximum",
        "minimum",
        "larger",
        "smaller",
        "zero",
        "true if",
        "false if",
        "true when",
        "false when",
        "the result",
        "x +",
        "a +",
        "+ b",
        "- b",
        "== ",
        "!= ",
        " / ",
        " * ",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
}

fn fn_name(line: &str) -> Option<&str> {
    let at = line.find("fn ")?;
    let prefix = line[..at].trim();
    let allowed = [
        "pub",
        "pub(crate)",
        "async",
        "unsafe",
        "const",
        "extern",
        "default",
    ];
    if !prefix.is_empty()
        && !prefix
            .split_whitespace()
            .all(|word| allowed.contains(&word))
    {
        return None;
    }
    let rest = &line[at + 3..];
    let name = rest
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .next()?;
    (!name.is_empty() && rest.contains('(')).then_some(name)
}

/// A free call's name: `add(2, 3)` -> `add`; a path or method is not v0.
fn callee_name(left: &str) -> Option<&str> {
    let at = left.find('(')?;
    let head = left[..at].trim();
    if head.contains("::") || head.contains('.') {
        return None;
    }
    let name = head
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .next()?;
    (!name.is_empty()).then_some(name)
}

/// Integer/bool literal arguments and expected value: the straight-line slice.
fn int_assert(left: &str, right: &str) -> bool {
    let Some(open) = left.find('(') else {
        return false;
    };
    let Some(close) = left.rfind(')') else {
        return false;
    };
    let args = &left[open + 1..close];
    let literal = |text: &str| {
        let text = text.trim();
        let unsigned = text.strip_prefix('-').unwrap_or(text);
        !unsigned.is_empty() && unsigned.chars().all(|ch| ch.is_ascii_digit() || ch == '_')
    };
    let expected = right
        .trim()
        .trim_end_matches(')')
        .trim_end_matches(';')
        .trim();
    let expected = expected == "true" || expected == "false" || literal(expected);
    let args_ok = args
        .split(',')
        .map(str::trim)
        .filter(|arg| !arg.is_empty())
        .all(literal);
    expected && args_ok
}

/// A free call `name(args)` with nothing after the closing paren.
fn free_call(left: &str) -> Option<(&str, &str, &str)> {
    let open = left.find('(')?;
    let head = left[..open].trim();
    if head.is_empty() || head.contains('.') || head.contains("::") {
        return None;
    }
    let bytes = left.as_bytes();
    let mut depth = 0usize;
    let mut close = None;
    for (index, byte) in bytes.iter().enumerate().skip(open) {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(index);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    // A method chain on the result is evaluated against the returned value;
    // any other suffix is not a free call.
    let chain = left[close + 1..].trim();
    if !chain.is_empty() && !chain.starts_with('.') {
        return None;
    }
    Some((head, &left[open + 1..close], chain))
}

/// A closed argument expression has no free variable: evaluate it, or refuse.
/// `&"x".repeat(90)` is closed; `&solution` names a local and refuses.
fn closed_argument(
    text: &str,
    consts: &std::collections::BTreeMap<String, Value>,
) -> Option<Value> {
    let text = text.trim().trim_start_matches('&').trim();
    rheo_reason::code_eval::evaluate(text, &[], consts)
        .ok()
        .map(|outcome| outcome.value)
}

/// Split on commas at the top level, outside strings, chars, and brackets.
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
            b'\'' => {
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index += 2;
                    } else if bytes[index] == b'\'' {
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

/// A literal value: string, char, integer, or boolean. A reference (`&"x"`)
/// is the same value.
/// `let <name> = <expr>;` at the function body's own depth.
fn let_start(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("let ")?;
    let rest = rest.strip_prefix("mut ").unwrap_or(rest);
    let (name, rest) = rest.split_once('=')?;
    let name = name.trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let value = rest.trim();
    (!value.is_empty()).then_some((name, value))
}

fn literal(text: &str) -> Option<Value> {
    let mut text = text.trim();
    while let Some(rest) = text.strip_prefix('&') {
        text = rest.trim();
    }
    if let Some(inner) = text
        .strip_prefix("vec![")
        .and_then(|rest| rest.strip_suffix(']'))
    {
        let mut out = Vec::new();
        for part in split_top(inner) {
            if part.trim().is_empty() {
                continue;
            }
            out.push(literal(part)?);
        }
        return Some(Value::List(out));
    }
    if let Some(inner) = text
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        return Some(Value::Str(unescape(inner)));
    }
    if let Some(inner) = text
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        let inner = unescape(inner);
        let mut chars = inner.chars();
        let ch = chars.next()?;
        return (chars.next().is_none()).then_some(Value::Char(ch));
    }
    match text {
        "true" => return Some(Value::Bool(true)),
        "false" => return Some(Value::Bool(false)),
        _ => {}
    }
    // A unit enum variant: a declared path, not a local.
    if let Some((ty, variant)) = text.split_once("::")
        && !ty.is_empty()
        && !variant.is_empty()
        && ty.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        && variant
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Some(Value::Enum(text.to_string()));
    }
    let digits = text.replace('_', "");
    let digits = digits.strip_prefix('-').unwrap_or(&digits);
    if !digits.is_empty() && digits.chars().all(|ch| ch.is_ascii_digit()) {
        return text.replace('_', "").parse().ok().map(Value::Int);
    }
    None
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        if chars[index] != '\\' {
            out.push(chars[index]);
            index += 1;
            continue;
        }
        index += 1;
        let Some(&escaped) = chars.get(index) else {
            break;
        };
        match escaped {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            '\\' => out.push('\\'),
            '"' => out.push('"'),
            '\'' => out.push('\''),
            '0' => out.push('\0'),
            'u' => {
                let mut cursor = index + 1;
                if chars.get(cursor) != Some(&'{') {
                    index += 1;
                    continue;
                }
                cursor += 1;
                let start = cursor;
                while chars.get(cursor) != Some(&'}') {
                    cursor += 1;
                }
                let digits: String = chars[start..cursor].iter().collect();
                if let Ok(value) = u32::from_str_radix(&digits, 16)
                    && let Some(ch) = char::from_u32(value)
                {
                    out.push(ch);
                }
                index = cursor + 1;
                continue;
            }
            other => out.push(other),
        }
        index += 1;
    }
    out
}

fn strip_tail(text: &str) -> &str {
    let mut text = text.trim();
    loop {
        let trimmed = text.trim_end_matches([')', ';']).trim_end();
        if trimmed.len() == text.len() {
            return text;
        }
        text = trimmed;
    }
}

/// Parameter names of `fn name(...)`, excluding receivers.
fn signature_params(text: &str, name: &str) -> Option<Vec<String>> {
    let needle = format!("fn {name}(");
    let at = text.find(&needle)?;
    let open = at + needle.len() - 1;
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut close = None;
    for (offset, byte) in bytes[open..].iter().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let inner = &text[open + 1..close?];
    let mut out = Vec::new();
    for part in split_top(inner) {
        let part = part.trim();
        if part.is_empty() || part.contains("self") {
            continue;
        }
        let before = part.split(':').next().unwrap_or(part).trim();
        let name = before
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_start_matches('&')
            .trim();
        if !name.is_empty() {
            out.push(name.to_string());
        }
    }
    Some(out)
}

/// Literal module constants, by name.
fn module_consts(text: &str) -> std::collections::BTreeMap<String, Value> {
    let mut out = std::collections::BTreeMap::new();
    for line in text.lines() {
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

/// Callee definitions in one file: the first body per name plus its parameters.
fn function_defs(
    text: &str,
    fn_bodies: &std::collections::BTreeMap<String, String>,
) -> std::collections::BTreeMap<String, FnDef> {
    let mut out = std::collections::BTreeMap::new();
    for (name, body) in fn_bodies {
        if let Some(params) = signature_params(text, name) {
            out.insert(
                name.clone(),
                FnDef {
                    params,
                    body: body.clone(),
                },
            );
        }
    }
    out
}

/// Evaluate the callee body on literal arguments and compare with the expected
/// literal. The error string is the refusal reason.
fn eval_assert(
    text: &str,
    fn_bodies: &std::collections::BTreeMap<String, String>,
    callee: &str,
    left: &str,
    right: &str,
    consts: &std::collections::BTreeMap<String, Value>,
    functions: &std::collections::BTreeMap<String, FnDef>,
) -> Result<(Value, Value), String> {
    let (_, inner, chain) = free_call(left).ok_or("not a free call")?;
    let body = fn_bodies.get(callee).ok_or("no body")?;
    let params = signature_params(text, callee).ok_or("no signature")?;
    let mut values = Vec::new();
    for arg in split_top(inner) {
        if arg.trim().is_empty() {
            continue;
        }
        values.push(
            literal(arg)
                .or_else(|| closed_argument(arg, consts))
                .ok_or_else(|| format!("non-literal argument `{}`", arg.trim()))?,
        );
    }
    if params.len() != values.len() {
        return Err(format!("arity {} vs {}", params.len(), values.len()));
    }
    let expected = literal(strip_tail(right)).ok_or("non-literal expected value")?;
    let args: Vec<(&str, Value)> = params.iter().map(String::as_str).zip(values).collect();
    let outcome = rheo_reason::code_eval::evaluate_with(body, &args, consts, functions)
        .map_err(|reason| format!("evaluator: {reason}"))?;
    let value = if chain.is_empty() {
        outcome.value
    } else {
        let chained = format!("__result{chain}");
        rheo_reason::code_eval::evaluate_with(
            &chained,
            &[("__result", outcome.value)],
            consts,
            functions,
        )
        .map_err(|reason| format!("evaluator: {reason}"))?
        .value
    };
    Ok((value, expected))
}

/// `assert_eq!(call(args), expected)` at top level: a value observation.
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
    let right = rest[comma + 1..].trim();
    let expected = right
        .chars()
        .any(|ch| ch.is_ascii_digit() || ch == '"' || ch == '\'');
    (left.contains('(') && expected).then_some((left, right))
}

#[test]
fn value_contract_corpus_is_counted() {
    let files = files();
    let mut docs = Vec::new();
    let mut asserts = Vec::new();
    let mut local_asserts = Vec::new();
    let mut eval_exact = 0usize;
    let mut eval_mismatch = 0usize;
    let mut eval_refused = 0usize;
    let mut refusal_reasons: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    let mut eval_notes: Vec<String> = Vec::new();
    let mut int_asserts = Vec::new();
    let mut domains: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    let mut shapes: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    let mut shape_examples: std::collections::BTreeMap<&str, Vec<String>> =
        std::collections::BTreeMap::new();
    let mut shape_fns: std::collections::BTreeMap<&str, std::collections::BTreeSet<String>> =
        std::collections::BTreeMap::new();
    let mut coverable: Vec<String> = Vec::new();
    let mut coverable_fns = std::collections::BTreeSet::new();
    let mut int_exact: Vec<String> = Vec::new();
    let mut int_exact_fns = std::collections::BTreeSet::new();
    let mut string_exact: Vec<String> = Vec::new();
    let mut features: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    let mut string_exact_fns = std::collections::BTreeSet::new();
    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let declared: std::collections::BTreeSet<&str> = text
            .lines()
            .filter_map(|line| fn_name(line.trim_start()))
            .collect();
        let fn_bodies = bodies(&text);
        let consts = module_consts(&text);
        let functions = function_defs(&text, &fn_bodies);
        let mut block = String::new();
        let mut block_line = 0usize;
        // The test's own `let` bindings, evaluated at the function body's
        // depth: a struct literal or a call with literal arguments is a setup
        // value, not a guess. Anything unevaluable is absent and refuses.
        let mut locals: std::collections::BTreeMap<String, Value> =
            std::collections::BTreeMap::new();
        let mut depth = 0i32;
        let mut body_depth = 0i32;
        // A `let` may be a multi-line struct literal; accumulate it.
        let mut pending: Option<(String, String)> = None;
        for (index, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            let opens = line.matches('{').count() as i32;
            let closes = line.matches('}').count() as i32;
            if let Some((name, mut value)) = pending.take() {
                value.push(' ');
                value.push_str(trimmed);
                if value.trim_end().ends_with(';') {
                    let mut environment = consts.clone();
                    environment.extend(locals.clone());
                    let expr = value.trim_end().trim_end_matches(';').trim();
                    if let Ok(outcome) =
                        rheo_reason::code_eval::evaluate_with(expr, &[], &environment, &functions)
                    {
                        locals.insert(name, outcome.value);
                    }
                } else {
                    pending = Some((name, value));
                }
                depth += opens - closes;
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("///") {
                if block.is_empty() {
                    block_line = index + 1;
                }
                block.push_str(rest);
                block.push(' ');
                continue;
            }
            if trimmed.starts_with('#') {
                continue;
            }
            if let Some(name) = fn_name(trimmed) {
                if value_cue(&block) {
                    docs.push(format!("{}:{}:{name}", path.display(), block_line));
                }
                block.clear();
                locals.clear();
                body_depth = depth;
                depth += opens - closes;
                continue;
            }
            if depth == body_depth + 1
                && let Some((name, expr)) = let_start(trimmed)
            {
                let expr = expr.trim();
                if expr.ends_with(';') {
                    let mut environment = consts.clone();
                    environment.extend(locals.clone());
                    let value = expr.trim_end_matches(';').trim();
                    if let Ok(outcome) =
                        rheo_reason::code_eval::evaluate_with(value, &[], &environment, &functions)
                    {
                        locals.insert(name.to_string(), outcome.value);
                    }
                } else {
                    pending = Some((name.to_string(), expr.to_string()));
                }
            }
            if let Some((left, right)) = assert_pair(trimmed) {
                let entry = format!("{}:{}:{left} == {right}", path.display(), index + 1);
                asserts.push(entry.clone());
                if let Some(callee) = callee_name(left)
                    && declared.contains(callee)
                {
                    local_asserts.push(entry.clone());
                    let mut environment = consts.clone();
                    environment.extend(locals.clone());
                    match eval_assert(
                        &text,
                        &fn_bodies,
                        callee,
                        left,
                        right,
                        &environment,
                        &functions,
                    ) {
                        Ok((got, want)) if got == want => eval_exact += 1,
                        Ok((got, want)) => {
                            eval_mismatch += 1;
                            if eval_notes.len() < 24 {
                                eval_notes.push(format!(
                                    "mismatch {entry} got {} want {}",
                                    got.display(),
                                    want.display()
                                ));
                            }
                        }
                        Err(reason) => {
                            eval_refused += 1;
                            let class = if reason.starts_with("not a free call") {
                                "not-a-free-call"
                            } else if reason.starts_with("non-literal argument") {
                                "non-literal-argument"
                            } else if reason.starts_with("unsupported") {
                                "unsupported-expression"
                            } else if reason.starts_with("unknown function") {
                                "unknown-function"
                            } else if reason.starts_with("arity") {
                                "arity"
                            } else {
                                "other"
                            };
                            *refusal_reasons.entry(class.to_string()).or_default() += 1;
                            if eval_notes.len() < 24 {
                                eval_notes.push(format!("refused {entry}: {reason}"));
                            }
                        }
                    }
                    let domain = if left.contains('"') {
                        "string-arg"
                    } else if int_assert(left, right) {
                        int_asserts.push(entry.clone());
                        "int-args-int-expected"
                    } else if left.contains('.') {
                        "path-or-method"
                    } else if left.contains("true") || left.contains("false") {
                        "bool-arg"
                    } else {
                        "other"
                    };
                    *domains.entry(domain).or_default() += 1;
                    if let Some(body) = fn_bodies.get(callee) {
                        let shape = body_shape(body);
                        *shapes.entry(shape).or_default() += 1;
                        shape_fns
                            .entry(shape)
                            .or_default()
                            .insert(callee.to_string());
                        if shape == "string-transform" && v0_string_body(body) {
                            coverable.push(entry.clone());
                            coverable_fns.insert(callee.to_string());
                            *features.entry(body_features(body)).or_default() += 1;
                        }
                        if int_exact_body(body) {
                            int_exact.push(entry.clone());
                            int_exact_fns.insert(callee.to_string());
                        }
                        if string_exact_body(body) {
                            string_exact.push(entry.clone());
                            string_exact_fns.insert(callee.to_string());
                        }
                        let bucket = shape_examples.entry(shape).or_default();
                        if bucket.len() < 5 {
                            bucket.push(entry.clone());
                        }
                    }
                }
            }
            if !trimmed.is_empty() {
                block.clear();
            }
            depth += opens - closes;
        }
    }
    println!(
        "value-contracts: files={} doc_candidates={} assert_candidates={} local_asserts={} int_asserts={} total={}",
        files.len(),
        docs.len(),
        asserts.len(),
        local_asserts.len(),
        int_asserts.len(),
        docs.len() + asserts.len()
    );
    for (reason, count) in &refusal_reasons {
        println!("refusal-class: {reason} count={count}");
    }
    println!(
        "code-eval: pairs={} exact={eval_exact} mismatch={eval_mismatch} refused={eval_refused}",
        local_asserts.len()
    );
    for note in &eval_notes {
        println!("eval: {note}");
    }
    for example in docs.iter().take(8) {
        println!("doc: {example}");
    }
    for example in local_asserts.iter().take(6) {
        println!("local: {example}");
    }
    for example in int_asserts.iter().take(10) {
        println!("int: {example}");
    }
    println!("domains: {domains:?}");
    println!("shapes: {shapes:?}");
    println!(
        "v0-string: pairs={} functions={} features={features:?}",
        coverable.len(),
        coverable_fns.len()
    );
    for example in coverable.iter().take(10) {
        println!("v0: {example}");
    }
    println!(
        "int-exact: pairs={} functions={} {:?}",
        int_exact.len(),
        int_exact_fns.len(),
        int_exact_fns
    );
    for example in int_exact.iter().take(10) {
        println!("int: {example}");
    }
    println!(
        "string-exact: pairs={} functions={} {:?}",
        string_exact.len(),
        string_exact_fns.len(),
        string_exact_fns
    );
    for example in string_exact.iter().take(10) {
        println!("str: {example}");
    }
    for (shape, names) in &shape_fns {
        println!("shape-functions {shape}: {} {:?}", names.len(), names);
    }
    for (shape, examples) in &shape_examples {
        for example in examples {
            println!("shape {shape}: {example}");
        }
    }
    // A wrong evaluation is not a measurement: fail the gate rather than
    // report it. Every value the scanner derives must agree with the test.
    assert_eq!(eval_mismatch, 0, "the evaluator disagreed with a test");
    assert!(!files.is_empty(), "no Rust sources found");
}
