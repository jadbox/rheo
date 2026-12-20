//! Code → prose: the essential control shape of a function, in words.
//!
//! The first declared shape is a single `if <cond> { <then> } else { <else> }`.
//! The condition and both outcomes are read verbatim from the body; every
//! other body refuses. A misread branch would be a wrong explanation, so the
//! shape is narrow on purpose.

use rheo_reason::adapter::{CoreIR, flatten as flat, plain_ident as plain, project_prose};
/// The `CoreIR` of a source body: explain, project, build, and lower it.
/// The tests and the S2.2a synthesis use one projection, not three copies.
pub fn core_of(source: &str) -> Result<CoreIR, String> {
    let prose = explain_function(source)?;
    let spec = project_prose("core", &prose)?;
    let body = rheo_reason::adapter::body_from_spec(&spec)?;
    Ok(body.lower())
}

/// Explain a function whose body is a single `if`/`else`.
/// The effects of a guard chain whose body is exactly
/// `if c { return X } if d { A } else { B }`: a guarded return and a
/// value chain, in the source's shape. `None` for any other body; the sentence
/// law remains the fallback. This is structural — it reads the braces, not a
/// flat sentence.
pub fn guard_chain_effects(slice: &str, label: &str) -> Option<Vec<rheo_reason::adapter::Effect>> {
    let (_, body) = function_body(slice).ok()?;
    let (condition, first, tail) = if_block(body)?;
    let value = first
        .strip_prefix("return ")?
        .trim()
        .trim_end_matches(';')
        .trim();
    if value.is_empty() || value.contains(';') {
        return None;
    }
    let (case, then_value, after) = if_block(tail)?;
    let after = after.trim_start().strip_prefix("else")?.trim_start();
    let open = after.find('{')?;
    if !after[..open].trim().is_empty() {
        return None;
    }
    let close = matching(after, open).ok()?;
    if !after[close + 1..].trim().is_empty() || then_value.is_empty() {
        return None;
    }
    let otherwise = after[open + 1..close].trim();
    if otherwise.is_empty() {
        return None;
    }
    let span = rheo_reason::adapter::Span {
        source: label.to_string(),
        line: 1,
    };
    let effect = |kind: &'static str, subject: &str, relation: &str, object: &str| {
        rheo_reason::adapter::Effect {
            kind,
            subject: subject.to_string(),
            relation: relation.to_string(),
            object: object.to_string(),
            declaration: String::new(),
            form: String::new(),
            binders: String::new(),
            span: span.clone(),
        }
    };
    Some(vec![
        effect("retif", condition, "then", value),
        effect("if_value", case, "", then_value),
        effect("if_default", "", "otherwise", otherwise),
    ])
}

/// `if <condition> { <block> } <tail>`: the header, the block, and what follows.
fn if_block(text: &str) -> Option<(&str, &str, &str)> {
    let rest = text.trim_start().strip_prefix("if ")?;
    let open = rest.find('{')?;
    let condition = rest[..open].trim();
    let close = matching(rest, open).ok()?;
    let block = rest[open + 1..close].trim();
    let tail = rest[close + 1..].trim();
    Some((condition, block, tail))
}

thread_local! {
    /// Whether the render shapes (`.join`, a call-chain receiver) are read as
    /// collection laws. The construct certificate turns it on for a body the
    /// writer just emitted; the reader of arbitrary source keeps them
    /// uninterpreted, because a `Path::join` and a slice join differ only by a
    /// type the sentence does not carry.
    static RENDER_READ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn explain_function(source: &str) -> Result<String, String> {
    explain_source(source)
}

/// The read-back capability for a render body the writer emitted: a join and a
/// call-chain receiver are lawful there, and only there.
pub fn explain_function_with_render(source: &str) -> Result<String, String> {
    RENDER_READ.with(|on| on.set(true));
    let made = explain_source(source);
    RENDER_READ.with(|on| on.set(false));
    made
}

fn render_read() -> bool {
    RENDER_READ.with(std::cell::Cell::get)
}

fn explain_source(source: &str) -> Result<String, String> {
    let (name, body) = function_body(source)?;
    // A unit function's control/macro tail is a statement, not a returned
    // value: `match …` and `println!(…)` are written without `return`.
    // The offset is taken before comments/masking replace the body.
    let unit = {
        let at = body.as_ptr() as usize - source.as_ptr() as usize;
        rheo_reason::adapter::declares_unit(&source[..at])
    };
    // A line comment is not code: it is skipped before parsing and never
    // quoted. The newline is kept so statements stay separated.
    let body = strip_comments(body);
    // A raw string is one literal: mask it before any scan and restore it in
    // the sentence. Otherwise a semicolon or a comment inside it splits it.
    let (body, raw) = mask_raw_strings(&body)?;
    // A nested item is restated by the clause law, never interpreted.
    let text = explain_body(&name, &body)?;
    let text = unit_tail(&text, unit);
    Ok(rheo_reason::adapter::harmonize(&restore_raw(&text, &raw)))
}

/// In a unit function, a control expression or a macro call at the tail is a
/// statement (`then …`), not a returned value (`returns …`). A plain call is
/// left alone: the writer may add a semicolon the source did not have.
fn unit_tail(text: &str, unit: bool) -> String {
    if !unit {
        return text.to_string();
    }
    let Some(at) = text.rfind("returns ") else {
        return text.to_string();
    };
    let value = &text[at + "returns ".len()..];
    if value.contains(" when ") {
        return text.to_string();
    }
    // A flat loop body (`for each …, returns …`) is the pre-unit shape; only
    // a bracketed arm/body has the statement form.
    if text[..at]
        .rfind("for each ")
        .is_some_and(|loop_at| !text[loop_at..at].contains('['))
    {
        return text.to_string();
    }
    // The value is fenced in the sentence; the cue is inside the fence.
    let bare = value.trim_start_matches('`');
    let blockish = [
        "match ",
        "if ",
        "loop ",
        "unsafe {",
        "println!",
        "print!",
        "debug_assert!",
    ]
    .iter()
    .any(|cue| bare.starts_with(cue));
    if !blockish {
        return text.to_string();
    }
    format!("{}then {}", &text[..at], value)
}

/// Replace every raw string with a name-like token, so the statement splitter
/// never sees a semicolon or a comment inside it.
fn mask_raw_strings(body: &str) -> Result<(String, Vec<String>), String> {
    let bytes = body.as_bytes();
    // Only a raw string in code is a literal; the same text inside a normal
    // string or a comment is text.
    let code = rheo_reason::adapter::code_mask(body);
    let mut out = String::with_capacity(body.len());
    let mut literals: Vec<String> = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let start = if !code.get(at).copied().unwrap_or(false) {
            None
        } else if bytes[at] == b'r' {
            Some(at)
        } else if matches!(bytes[at], b'b' | b'c') && bytes.get(at + 1) == Some(&b'r') {
            Some(at + 1)
        } else {
            None
        };
        if let Some(start) = start {
            let mut hashes = 0usize;
            let mut cursor = start + 1;
            while bytes.get(cursor) == Some(&b'#') {
                hashes += 1;
                cursor += 1;
            }
            if bytes.get(cursor) == Some(&b'"') {
                let mut close = String::new();
                close.push(char::from(34));
                close.push_str(&"#".repeat(hashes));
                if let Some(found) = body[cursor + 1..].find(&close) {
                    let end = cursor + 1 + found + close.len();
                    let literal = &body[at..end];
                    out.push_str(&format!("rheo_raw_{}", literals.len()));
                    literals.push(literal.to_string());
                    at = end;
                    continue;
                }
            }
        }
        let ch = body[at..]
            .chars()
            .next()
            .ok_or("a raw string is not closed")?;
        out.push(ch);
        at += ch.len_utf8();
    }
    Ok((out, literals))
}

fn restore_raw(text: &str, literals: &[String]) -> String {
    let mut out = text.to_string();
    for (index, literal) in literals.iter().enumerate() {
        let token = format!("rheo_raw_{index}");
        // A literal that itself contains a backtick needs the wider fence.
        // When the token is the whole span, fence the literal; when it sits
        // inside a larger span (a call argument), widen that span instead.
        if out.contains(&rheo_reason::adapter::fence(&token)) {
            out = out.replace(
                &rheo_reason::adapter::fence(&token),
                &rheo_reason::adapter::fence(literal),
            );
            continue;
        }
        let Some(at) = out.find(&token) else {
            continue;
        };
        let before = &out[..at];
        let Some(open) = before.rfind('`') else {
            out = out.replace(&token, literal);
            continue;
        };
        let open_run = before[..=open]
            .chars()
            .rev()
            .take_while(|ch| *ch == '`')
            .count();
        let after = &out[at + token.len()..];
        let Some(close) = after.find('`') else {
            out = out.replace(&token, literal);
            continue;
        };
        let close_at = at + token.len() + close;
        let close_run = out[close_at..].chars().take_while(|ch| *ch == '`').count();
        if open_run != close_run || open_run == 0 {
            out = out.replace(&token, literal);
            continue;
        }
        if open_run > 1 {
            // The span is already wide enough for the literal's tick.
            out = out.replace(&token, literal);
            continue;
        }
        let content = out[open + 1..close_at].replace(&token, literal);
        let run_start = open + 1 - open_run;
        // Widen by the content's own longest tick run (`fence`), not to a fixed
        // double: a fixed width is a marker the projection cannot see, and a
        // restored raw string without a tick round-trips as a single fence.
        out.replace_range(
            run_start..close_at + close_run,
            &rheo_reason::adapter::fence(&content),
        );
    }
    out
}

/// Remove `// …` outside strings and char literals, keeping newlines.
pub fn strip_comments(body: &str) -> String {
    let bytes = body.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut at = 0usize;
    let copy_literal = |out: &mut Vec<u8>, at: &mut usize, quote: u8| {
        out.push(bytes[*at]);
        *at += 1;
        while *at < bytes.len() {
            out.push(bytes[*at]);
            if bytes[*at] == b'\\' {
                *at += 1;
                if *at < bytes.len() {
                    out.push(bytes[*at]);
                }
            } else if bytes[*at] == quote {
                *at += 1;
                break;
            }
            *at += 1;
        }
    };
    while at < bytes.len() {
        let next = bytes.get(at + 1).copied();
        // A comment only outside a string or a char literal.
        if bytes[at] == b'/' && next == Some(b'/') {
            while at < bytes.len() && bytes[at] != b'\n' {
                at += 1;
            }
            continue;
        }
        if bytes[at] == b'"' {
            copy_literal(&mut out, &mut at, b'"');
            continue;
        }
        if bytes[at] == b'\'' && rheo_reason::adapter::closes_char(body, at) {
            copy_literal(&mut out, &mut at, b'\'');
            continue;
        }
        out.push(bytes[at]);
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

thread_local! {
    /// How many bodies the current explanation has opened. A law that only
    /// holds for the function's own body (`lone_loop`) reads this; a nested
    /// block keeps the restatement its parent composes.
    static BODY_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether the function is an entry point in Rust: `pub`/`pub(crate)` is the
/// crate's API surface, and any attribute that is not inert may call it (the
/// test harness through `#[test]`, a proc-macro test through `#[apply(...)]`).
/// An entry point is called from outside the file, so it is never a dead
/// candidate.
/// A function annotated as a test (including inside `mod tests`) is called by
/// the test harness, not production code.
fn is_test_function(source: &str, name: &str) -> bool {
    let needle = format!("fn {name}(");
    source.match_indices(&needle).any(|(at, _)| {
        let mut found = false;
        for line in source[..at].lines().rev() {
            let line = line.trim();
            if line.is_empty() || line.starts_with("///") || line.starts_with("//!") {
                continue;
            }
            if line.starts_with("#[") {
                found |= line.contains("test");
            } else {
                break;
            }
        }
        found
    })
}

pub fn entry_point(source: &str, name: &str) -> bool {
    if is_test_function(source, name) {
        return true;
    }
    let Some(slice) = rheo_reason::adapter::function_slice(source, name) else {
        return false;
    };
    // A slice may carry its own attribute block, and a caller may see it
    // starting at `fn`: collect both.
    let at = source.find(slice).unwrap_or(0);
    let above: String = source[..at]
        .lines()
        .rev()
        .take_while(|line| line.trim_start().starts_with("#["))
        .collect::<Vec<_>>()
        .join(" ");
    let attributes = format!("{above} {slice}");
    let mut rest = attributes.as_str();
    while let Some(start) = rest.find("#[") {
        rest = &rest[start + 2..];
        let name: String = rest
            .chars()
            .take_while(|ch| ch.is_alphanumeric() || matches!(ch, '_' | ':'))
            .collect();
        let inert = matches!(
            name.as_str(),
            "inline"
                | "cold"
                | "must_use"
                | "deprecated"
                | "allow"
                | "warn"
                | "deny"
                | "forbid"
                | "cfg"
                | "cfg_attr"
                | "doc"
                | "repr"
                | "track_caller"
                | "non_exhaustive"
                | "expect"
        );
        if !inert {
            return true;
        }
    }
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let prefix = &source[line_start..at];
    prefix
        .split_whitespace()
        .any(|word| matches!(word, "pub" | "pub(crate)" | "pub(super)" | "pub(in"))
}

/// A body compiled only under `#[cfg(...)]`: its references are
/// target-specific, so the current target's deadness is unknown, never dead.
/// `#[cfg(test)]` is the test boundary (`entry_point`), not a platform gate.
pub fn cfg_gated(source: &str, name: &str) -> bool {
    let Some(slice) = rheo_reason::adapter::function_slice(source, name) else {
        return false;
    };
    let at = source.find(slice).unwrap_or(0);
    let above: String = source[..at]
        .lines()
        .rev()
        .take_while(|line| line.trim_start().starts_with("#["))
        .collect::<Vec<_>>()
        .join(" ");
    let attributes = format!("{above} {slice}");
    attributes.contains("#[cfg(") && !attributes.contains("#[cfg(test)]")
}

#[cfg(test)]
mod entry_point_tests {
    use super::*;

    #[test]
    fn a_platform_gated_body_is_not_dead() {
        let source = "#[cfg(target_os = \"macos\")]\nfn mac_only() {}\n\nfn plain() {}\n";
        assert!(
            cfg_gated(source, "mac_only"),
            "a cfg body is a platform gate"
        );
        assert!(!cfg_gated(source, "plain"));
        let test_only = "#[cfg(test)]\nfn helper() {}\n";
        assert!(
            !cfg_gated(test_only, "helper"),
            "cfg(test) is the test boundary"
        );
    }

    #[test]
    fn a_test_or_public_function_is_an_entry_point() {
        let source = "#[test]\nfn one() {}\n\npub fn two() {}\n\nfn three() {}\n\n#[apply(cases)]\nfn four() {}\n\n#[inline]\nfn five() {}\n";
        assert!(entry_point(source, "one"), "test attr");
        assert!(entry_point(source, "two"), "pub");
        assert!(!entry_point(source, "three"), "private");
        // A proc-macro test attribute calls the function; an inert attribute
        // does not make it an entry point.
        assert!(entry_point(source, "four"), "apply");
        assert!(!entry_point(source, "five"), "inline");
    }
}

/// A body (not a whole function): leading bindings, then the rest.
fn explain_body(name: &str, body: &str) -> Result<String, String> {
    BODY_DEPTH.with(|depth| depth.set(depth.get() + 1));
    let made = explain_body_inner(name, body);
    BODY_DEPTH.with(|depth| depth.set(depth.get().saturating_sub(1)));
    made
}

/// The canonical backwards decimal write: `while value >= 10 { … }` writing
/// least-significant first, then the final digit. A bounded inverse of the
/// writer; any other loop stays the generic sequence.
fn write_backwards_body(name: &str, body: &str) -> Option<String> {
    let flat: String = body.split_whitespace().collect();
    let rest = flat.strip_prefix("while")?;
    let (value, rest) = rest.split_once(">=10{")?;
    let value = value.trim();
    let (out, rest) = rest.split_once('=')?;
    let out = out.trim();
    let expected = format!(
        "{out}.sub(1);*{out}=b'0'+({value}%10)asu8;{value}/=10;}}{out}={out}.sub(1);*{out}=b'0'+{value}asu8;"
    );
    if value.is_empty() || out.is_empty() || rest != expected {
        return None;
    }
    Some(format!(
        "`{name}` writes the decimal digits of `{value}` backwards into `{out}`."
    ))
}

/// The inverse of the argmin writer: the exact chain reads back as the
/// sentence `argmin_clause` parses. A different chain is left to the generic
/// reader, so this never claims a mechanism the writer did not write.
fn argmin_body(name: &str, body: &str) -> Option<String> {
    let flat = body.trim().trim_end_matches(';').trim();
    let flat = flat.strip_prefix("return ").unwrap_or(flat);
    // The chain must be the whole body, not a clause inside a statement run.
    // A `min_by_key` in the middle leaves a `;` or a brace on the prefix; a
    // collection/key that carries one is a different body, and the generic
    // reader must name it.
    let whole = |text: &str| !text.contains(';') && !text.contains('{') && !text.contains('}');
    // Index: `xs.iter().enumerate().map(|(index, x)| (index, key))
    // .filter(|(_, d)| *d < f64::INFINITY).min_by(...).map(|(index, _)| index
    // as i64).unwrap_or(0)`.
    if let Some((collection, rest)) = flat.split_once(".iter().enumerate().map(|(index, ")
        && let Some((sample, rest)) = rest.split_once(")| (index, ")
        && let Some(key) = rest.strip_suffix(
            ")).filter(|(_, d)| *d < f64::INFINITY).min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap()).map(|(index, _)| index as i64).unwrap_or(0)",
        )
    {
        let collection = collection.trim();
        let sample = sample.trim();
        let key = key.trim();
        if whole(collection)
            && !collection.is_empty()
            && !sample.is_empty()
            && !key.is_empty()
        {
            return Some(format!(
                "`{name}` returns the index of the `{sample}` in `{collection}` with the smallest `{key}` while ignoring a key that is not below positive infinity or `0`."
            ));
        }
    }
    // Element: `xs.iter().min_by_key(|x| key).copied()`.
    if let Some((collection, rest)) = flat.split_once(".iter().min_by_key(|")
        && let Some((param, rest)) = rest.split_once("| ")
        && let Some(key) = rest.strip_suffix(").copied()")
    {
        let collection = collection.trim();
        let param = param.trim();
        let key = key.trim();
        if whole(collection)
            && whole(key)
            && !collection.is_empty()
            && !param.is_empty()
            && !key.is_empty()
        {
            return Some(format!(
                "`{name}` returns the `{param}` in `{collection}` with the smallest `{key}` or `None`."
            ));
        }
    }
    None
}

/// A chain is the whole body, or it is a clause inside a statement run.
fn whole_body(text: &str) -> bool {
    !text.contains(';') && !text.contains('{') && !text.contains('}')
}

/// The inverse of `Ty::default()`: an empty value of the declared type.
fn empty_default_body(name: &str, body: &str) -> Option<String> {
    let flat = body.trim();
    if !whole_body(flat) {
        return None;
    }
    let ty = flat.trim_end_matches(';').trim().strip_suffix("::default()")?;
    if ty.is_empty() || !ty.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return None;
    }
    Some(format!("`{name}` returns an empty `{ty}`."))
}

/// The inverse of `core::str::from_utf8(buf)`: the bytes as text, or the
/// UTF-8 error.
fn utf8_slice_body(name: &str, body: &str) -> Option<String> {
    let flat = body.trim().trim_end_matches(';').trim();
    if !whole_body(flat) {
        return None;
    }
    let source = flat
        .strip_prefix("core::str::from_utf8(")?
        .strip_suffix(')')?
        .trim();
    if source.is_empty() {
        return None;
    }
    Some(format!(
        "`{name}` returns the string formed by the bytes of `{source}`, or the UTF-8 error."
    ))
}

/// The inverse of the last-segment split: the path's last piece.
fn last_segment_body(name: &str, body: &str) -> Option<String> {
    let flat = body.trim().trim_end_matches(';').trim();
    if !whole_body(flat) {
        return None;
    }
    let rest = flat.strip_suffix(".next().unwrap_or(\"\")")?;
    let (source, _) = rest.split_once(".rsplit(")?;
    if source.is_empty() {
        return None;
    }
    Some(format!("`{name}` returns the last path segment of `{source}`."))
}

/// The inverse of the delimiter-scan writer: a `match_indices` vector and
/// the odd-count last index, with the stated default.
fn scan_body(name: &str, body: &str) -> Option<String> {
    let flat = body.trim();
    let after = flat.strip_prefix("let indices: Vec<usize> = ")?;
    let (source, rest) = after.split_once(".match_indices(\"")?;
    let (delimiter, rest) = rest.split_once("\").map(|(index, _)| index).collect();")?;
    let marker = "if indices.len() % 2 == 1 { indices[indices.len() - 1] } else { ";
    let after_if = rest.split_once(marker)?.1;
    let otherwise = after_if.strip_suffix('}')?.trim();
    let default = otherwise
        .strip_prefix("Some(")
        .and_then(|value| value.strip_suffix(')'))
        .unwrap_or(otherwise);
    let source = source.trim();
    let delimiter = delimiter.trim();
    if source.is_empty() || delimiter.is_empty() || default.is_empty() {
        return None;
    }
    let quoted = format!("\"{}\"", delimiter.replace('"', "\\\""));
    Some(format!(
        "`{name}` counts the {quoted} in {source} and returns the index of the last occurrence when the count is odd; otherwise {default}."
    ))
}

/// The inverse of a Rust fold with the source's own step:
/// `xs.iter().fold(identity, |a, b| value)` is one `FoldBy`.
fn fold_by_body(name: &str, body: &str) -> Option<String> {
    let flat = body.trim().trim_end_matches(';').trim();
    if flat.contains(';') || flat.contains('{') || flat.contains('}') {
        return None;
    }
    let (collection, rest) = flat.split_once(".iter().fold(")?;
    let (identity, rest) = rest.split_once(", |")?;
    let (binders, rest) = rest.split_once("| ")?;
    let (a, b) = binders.split_once(", ")?;
    let value = rest.strip_suffix(')')?.trim();
    if collection.trim().is_empty()
        || identity.trim().is_empty()
        || a.trim().is_empty()
        || b.trim().is_empty()
        || value.is_empty()
    {
        return None;
    }
    let value = rheo_reason::adapter::fence(value);
    Some(format!(
        "`{name}` folds `{}` from `{}` with `{}` and `{}` giving {value}.",
        collection.trim(),
        identity.trim(),
        a.trim(),
        b.trim()
    ))
}

/// The inverse of a nullish fallback chain: `a.or(b).unwrap_or(0)` is the
/// first present value, or the default.
fn fallback_body(name: &str, body: &str) -> Option<String> {
    let flat = body.trim().trim_end_matches(';').trim();
    if !whole_body(flat) {
        return None;
    }
    let (head, default) = flat.rsplit_once(".unwrap_or(")?;
    let default = default.strip_suffix(')')?.trim();
    let (first, mut tail) = head.split_once(".or(")?;
    let mut values = vec![first.trim()];
    loop {
        match tail.split_once(").or(") {
            Some((value, rest)) => {
                values.push(value.trim());
                tail = rest;
            }
            None => {
                values.push(tail.strip_suffix(')')?.trim());
                break;
            }
        }
    }
    if values.iter().any(|value| value.is_empty()) || default.is_empty() {
        return None;
    }
    let mut sentence = format!("`{name}` returns `{}` when present", values[0]);
    for value in &values[1..] {
        sentence.push_str(&format!("; otherwise `{value}` when present"));
    }
    sentence.push_str(&format!("; otherwise `{default}`."));
    Some(sentence)
}

/// The inverse of a literal list join: `[a, b, c].join(sep)` is the values
/// joined by the separator. A slice join (`parts.join(sep)`) is the collection
/// form, not this one.
fn list_join_body(name: &str, body: &str) -> Option<String> {
    let flat = body.trim().trim_end_matches(';').trim();
    if !whole_body(flat) {
        return None;
    }
    let inner = flat.strip_prefix('[')?;
    let (list, rest) = inner.split_once("].join(")?;
    let separator = rest.strip_suffix(')')?;
    let values: Vec<&str> = list.split(',').map(str::trim).collect();
    if values.len() < 2 || values.iter().any(|value| value.is_empty()) {
        return None;
    }
    let joined = match values.as_slice() {
        [first, second] => format!("{first} and {second}"),
        _ => format!(
            "{} and {}",
            values[..values.len() - 1].join(", "),
            values[values.len() - 1]
        ),
    };
    Some(format!(
        "`{name}` returns the {joined} joined by `{separator}`."
    ))
}

/// The inverse of the `position` chain: the first index satisfying a
/// condition, or the stated default. A different chain stays a quote.
fn first_index_body(name: &str, body: &str) -> Option<String> {
    let flat = body.trim().trim_end_matches(';').trim();
    if !whole_body(flat) {
        return None;
    }
    // The cast form (`…map(|index| index as i64).unwrap_or(-1)`) is the
    // `find_index_value` row; this inverse owns the bare `Option<usize>` form.
    if flat.contains(".map(") {
        return None;
    }
    let (collection, rest) = flat.split_once(".iter().position(|")?;
    let (item, rest) = rest.split_once("| ")?;
    let (condition, rest) = rest.split_once(").unwrap_or(")?;
    let default = rest.strip_suffix(')')?.trim();
    let whole = |text: &str| !text.contains(';') && !text.contains('{') && !text.contains('}');
    if collection.trim().is_empty()
        || item.trim().is_empty()
        || condition.trim().is_empty()
        || default.is_empty()
        || !whole(collection)
        || !whole(condition)
    {
        return None;
    }
    Some(format!(
        "`{name}` returns the index of the first `{}` in `{}` when `{}`, or `{}` when there is none.",
        item.trim(),
        collection.trim(),
        condition.trim(),
        default
    ))
}

/// The inverse of the Rust group-by writer: a map seeded empty, one
/// `for &item in collection` loop that pushes the item into
/// `entry(key).or_default()`, and the map as the tail.
fn group_by_body(name: &str, body: &str) -> Option<String> {
    let lines: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.len() != 5 {
        return None;
    }
    let first = lines[0].strip_prefix("let mut ")?;
    let (groups, rest) = first.split_once(':')?;
    let groups = groups.trim();
    if groups.is_empty() || !rest.trim().ends_with("= std::collections::BTreeMap::new();") {
        return None;
    }
    let loop_line = lines[1].strip_prefix("for &")?;
    let (item, rest) = loop_line.split_once(" in ")?;
    let collection = rest.strip_suffix(" {")?.trim();
    let entry = lines[2].strip_prefix(&format!("{groups}.entry("))?;
    let (key, rest) = entry.split_once(").or_default().push(")?;
    let pushed = rest.strip_suffix(");")?.trim();
    if pushed != item.trim() || lines[3] != "}" || lines[4] != groups {
        return None;
    }
    Some(format!(
        "`{name}` groups each `{}` in `{}` by `{}`.",
        item.trim(),
        collection,
        key.trim()
    ))
}

/// The inverse of the Rust dedup writer: a `BTreeSet` guard, an output vector,
/// one `for &item in collection` loop that pushes on the first insert, and the
/// vector as the tail.
fn dedup_body(name: &str, body: &str) -> Option<String> {
    let lines: Vec<&str> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.len() != 8 {
        return None;
    }
    let seen = lines[0].strip_prefix("let mut ")?.strip_suffix(
        " = std::collections::BTreeSet::new();",
    )?;
    let out = lines[1]
        .strip_prefix("let mut ")?
        .strip_suffix(" = Vec::new();")?;
    let loop_line = lines[2].strip_prefix("for &")?;
    let (item, rest) = loop_line.split_once(" in ")?;
    let collection = rest.strip_suffix(" {")?.trim();
    let item = item.trim();
    if lines[3] != format!("if {seen}.insert({item}) {{") {
        return None;
    }
    if lines[4] != format!("{out}.push({item});") || lines[5] != "}" || lines[6] != "}" {
        return None;
    }
    if lines[7] != out {
        return None;
    }
    Some(format!(
        "`{name}` keeps the first occurrence of each `{item}` in `{collection}`."
    ))
}

fn explain_body_inner(name: &str, entered: &str) -> Result<String, String> {
    if let Some(sentence) = scan_body(name, entered) {
        return Ok(sentence);
    }
    if let Some(sentence) = fold_by_body(name, entered) {
        return Ok(sentence);
    }
    if let Some(sentence) = write_backwards_body(name, entered) {
        return Ok(sentence);
    }
    if let Some(sentence) = argmin_body(name, entered) {
        return Ok(sentence);
    }
    // One body, one dedent: a clause span is carried relative to its block.
    let body = crate::reader_seq::dedented(entered);
    let body = body.as_str();
    if let Some(sentence) = empty_default_body(name, body) {
        return Ok(sentence);
    }
    if let Some(sentence) = utf8_slice_body(name, body) {
        return Ok(sentence);
    }
    if let Some(sentence) = last_segment_body(name, body) {
        return Ok(sentence);
    }
    if let Some(sentence) = fallback_body(name, body) {
        return Ok(sentence);
    }
    if let Some(sentence) = list_join_body(name, body) {
        return Ok(sentence);
    }
    if let Some(sentence) = first_index_body(name, body) {
        return Ok(sentence);
    }
    if let Some(sentence) = group_by_body(name, body) {
        return Ok(sentence);
    }
    if let Some(sentence) = dedup_body(name, body) {
        return Ok(sentence);
    }
    // An empty body (comments are already stripped) is one clause: the
    // function does nothing.
    if body.trim().is_empty() {
        return Ok(format!("`{name}` does nothing."));
    }
    if std::env::var_os("RHEO_TRACE_MATCHING").is_some() {
        eprintln!(
            "body: {} :: {}",
            name,
            body.trim_start().chars().take(60).collect::<String>()
        );
    }
    // The specific laws first: their sentences are contracts. A body they
    // refuse falls to the sequence composer, which writes one clause per
    // top-level statement.
    let parsed = || -> Result<String, String> {
        let (bindings, rest) = leading_bindings(body)?;
        if bindings.is_empty() {
            explain_after_bindings(name, rest)
        } else {
            explain_bound(name, &bindings, rest)
        }
    };
    // An explanation that cannot be recomposed from its own sentence is
    // weaker than one that can: the composed clause sequence is preferred
    // only when the sentence the older laws wrote does not project.
    let composed = || crate::reader_seq::explain_sequence(name, body);
    match parsed() {
        Ok(text) => {
            if projects(&text) {
                trace_sentence("parsed", &text);
                return Ok(text);
            }
            trace_law("parsed: did not project");
            match composed() {
                Some(text) if projects(&text) => {
                    trace_sentence("composed", &text);
                    Ok(text)
                }
                Some(text) => {
                    trace_sentence("composed: did not project", &text);
                    Ok(text)
                }
                None => {
                    trace_law("composed: none");
                    Ok(text)
                }
            }
        }
        Err(reason) => {
            trace_law(&format!("parsed refused: {reason}"));
            match composed() {
                Some(text) if projects(&text) => {
                    trace_sentence("composed", &text);
                    return Ok(text);
                }
                Some(text) => trace_sentence("composed: did not project", &text),
                None => trace_law("composed: none"),
            }
            // A nested control branch is a shape the clause grammar cannot
            // compose. Restate the whole body as one quoted span: the source,
            // its attribution, and the round trip survive; no false mechanism
            // is claimed.
            if reason.contains("nested control branch") {
                let quoted = format!(
                    "`{name}` then `{}`.",
                    rheo_reason::adapter::fence(body.trim())
                );
                if projects(&quoted) {
                    trace_sentence("quoted", &quoted);
                    return Ok(quoted);
                }
                trace_law("quoted: did not project");
            }
            // A body that is one conditional loop, after every other law has
            // declined it: the loop is the whole mechanism.
            if BODY_DEPTH.with(|depth| depth.get()) == 1
                && let Some(text) = crate::reader_seq::lone_loop(name, body)
                && projects(&text)
            {
                trace_sentence("lone_loop", &text);
                return Ok(text);
            }
            Err(reason)
        }
    }
}

/// Whether a sentence projects onto the shared effects.
fn projects(text: &str) -> bool {
    match rheo_reason::adapter::project_prose("explain", text) {
        Ok(_) => true,
        Err(reason) => {
            if std::env::var_os("RHEO_READ_TRACE").is_some() {
                eprintln!("projection: {reason}");
            }
            false
        }
    }
}

/// The law that produced an explanation, for RHEO_READ_TRACE.
fn trace_law(law: &str) {
    if std::env::var_os("RHEO_READ_TRACE").is_some() {
        eprintln!("law: {law}");
    }
}

/// The law and the sentence it produced, for RHEO_READ_TRACE.
fn trace_sentence(law: &str, text: &str) {
    if std::env::var_os("RHEO_READ_TRACE").is_some() {
        eprintln!(
            "law+text: {law} :: {}",
            text.chars().take(240).collect::<String>()
        );
    }
}

fn explain_after_bindings(name: &str, body: &str) -> Result<String, String> {
    if body.trim_start().starts_with("match ") {
        return match_body(name, body);
    }
    if let Some(chain) = guard_chain(name, body) {
        return chain;
    }
    // A call statement is not a value: `xs.push(x)` is a mutation.
    if let Some(text) = state_law(name, body) {
        return Ok(text);
    }
    if let Some(text) = expression(name, body) {
        return Ok(text);
    }
    if let Some(text) = bare_expression(name, body) {
        return Ok(text);
    }
    if let Some(text) = sequence(name, "", body)? {
        return Ok(text);
    }
    // A body that is one code-shaped expression is still read: the span is
    // quoted, so the claim keeps its provenance even when no value law names
    // it. Projection decides whether that value can be synthesized.
    let expr = body.trim().trim_end_matches(';').trim();
    // A `;` inside the expression's own braces (`Ok(match … { …; … })`) is
    // part of the value, not a second statement.
    if split_top(expr, ';').len() == 1
        && !expr.starts_with('{')
        && rheo_reason::adapter::is_expression(expr)
        && ![
            "if ", "for ", "while ", "match ", "let ", "return ", "use ", "static ", "type ",
            "struct ", "enum ", "impl ", "mod ", "const ", "pub ", "unsafe ",
        ]
        .iter()
        .any(|cue| expr.starts_with(cue))
    {
        return Ok(format!(
            "`{name}` returns `{}`.",
            rheo_reason::adapter::flatten(expr)
        ));
    }
    // A lone guarded statement: the `if` has type `()`, so no value law owns
    // it, and the branch law's `else` requirement is the wrong question.
    if let Some(text) = crate::reader_seq::lone_guarded(name, body) {
        trace_sentence("lone_guarded", &text);
        return Ok(text);
    }
    if let Some(chain) = if_chain(name, body) {
        trace_law("if_chain");
        return chain;
    }
    match if_else(body) {
        Ok((condition, then, after, otherwise, else_after, guarded)) => {
            // A guard with a tail is a statement, not a value: the sentence
            // says so, and the writer keeps the form the source had.
            let text = if guarded {
                format!(
                    "{} when {}, then {}; returns {}.",
                    rheo_reason::adapter::fence(name),
                    rheo_reason::adapter::fence(&condition),
                    rheo_reason::adapter::fence(&format!("return {then}")),
                    rheo_reason::adapter::fence(&otherwise)
                )
            } else {
                rheo_reason::adapter::guard_block_sentence(
                    name,
                    &condition,
                    &then,
                    after.as_deref(),
                    &otherwise,
                    else_after.as_deref(),
                )
            };
            trace_sentence("if_else", &text);
            Ok(text)
        }
        Err(error) => match block_then_tail(name, "", body) {
            Ok(Some(text)) => {
                trace_sentence("block_then_tail", &text);
                Ok(text)
            }
            Ok(None) => Err(error),
            Err(nested) => Err(nested),
        },
    }
}

fn explain_bound(name: &str, bindings: &[(String, String)], rest: &str) -> Result<String, String> {
    // A binding whose value is a control expression composes with the rest:
    // `let x = if c { a } else { b }; tail` is "binds x to a when c;
    // otherwise b; and <tail>". The value's own law supplies the sentence.
    if let Some(((binding, value), tail)) = bindings.split_first()
        && control_value(value)
        // A match used as a value is quoted: expanding its arms into the
        // sentence loses the binding it belongs to.
        && !value.trim_start().starts_with("match ")
        && !value.trim_start().starts_with("if let ")
        && !value.trim_start().starts_with("while let ")
    {
        let value_text = explain_after_bindings(name, value)?;
        let value_tail = strip_lead(name, &value_text)?;
        let value_tail = value_tail
            .strip_prefix("returns ")
            .map(|rest| format!("binds {} to {rest}", rheo_reason::adapter::fence(binding)))
            .ok_or("a control binding did not return")?;
        let rest_text = if tail.is_empty() {
            explain_after_bindings(name, rest)?
        } else {
            explain_bound(name, tail, rest)?
        };
        let rest_tail = strip_lead(name, &rest_text)?;
        return Ok(format!(
            "`{name}` {}; and {rest_tail}",
            value_tail.trim_end_matches('.')
        ));
    }
    let prefix = bindings
        .iter()
        .map(|(binding, value)| {
            format!(
                "binds {} to {}",
                rheo_reason::adapter::fence(binding),
                rheo_reason::adapter::fence(value)
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    let rest = rest.trim_start();
    if rest.starts_with("for ") {
        return match loop_then_tail(name, &prefix, rest) {
            Ok(text) => Ok(text),
            Err(error) => match block_then_tail(name, &prefix, rest) {
                Ok(Some(text)) => Ok(text),
                _ => Err(error),
            },
        };
    }
    // A `while` loop after the bindings is one step, and the line after it is
    // the value: `let mut out; while … { … } out`. The loop body is quoted,
    // not decomposed; the shape is a statement in a sequence, like a macro.
    if rest.starts_with("while ") {
        let open = rest.find('{').ok_or("a while loop needs a body")?;
        let close = matching(rest, open)?;
        // A simple loop is the composed law's (it states the loop's clauses,
        // and `edit` can reach them); only a loop with a nested loop or a
        // label is quoted as one step.
        let inner = &rest[open + 1..close];
        let nested = ["while ", "for ", "loop "]
            .iter()
            .any(|cue| inner.contains(cue))
            || inner.contains('\'');
        if !nested {
            return Err("a simple while is the composed law's".to_string());
        }
        let loop_text = rest[..=close].trim();
        let tail = rest[close + 1..].trim();
        let lead = if prefix.is_empty() {
            String::new()
        } else {
            format!(" {prefix};")
        };
        if tail.is_empty() {
            return Ok(format!(
                "`{name}`{lead} then {}.",
                rheo_reason::adapter::fence(loop_text)
            ));
        }
        if tail.contains(';') || tail.contains(['{', '}']) {
            return Err("trailing steps after the while".to_string());
        }
        let tail = tail.strip_prefix("return ").unwrap_or(tail).trim();
        return Ok(format!(
            "`{name}`{lead} then {}; returns `{}`.",
            rheo_reason::adapter::fence(loop_text),
            rheo_reason::adapter::flatten(tail)
        ));
    }
    if rest.starts_with("match ") || rest.starts_with("if ") {
        let text = explain_after_bindings(name, rest)?;
        let head = format!("`{name}` ");
        return Ok(text.replacen(&head, &format!("`{name}` {prefix}; "), 1));
    }
    if let Some(text) = sequence(name, &prefix, rest)? {
        return Ok(text);
    }
    let tail = rest.trim();
    // A body that ends at its bindings is a unit sequence: no tail.
    if tail.is_empty() {
        return Ok(format!("`{name}` {prefix}."));
    }
    if tail.contains(';') || tail.contains(['{', '}']) {
        return Err("trailing steps after the bindings".to_string());
    }
    // A plain tail takes the clause separator; a tail that is itself a value
    // chain (`returns A when c; otherwise B`, or an `if` value) keeps `and`,
    // because the two spellings then select different laws: `and` keeps the
    // chain one value (`bind_return`), `;` makes it clauses the sequence law
    // cannot carry (`if_value`).
    // `and` also stays when a binding's value is block-like (`match`, a
    // `let … else { … }`): splicing `;` there lets the sequence law read the
    // value as a statement and lose the step the source wrote.
    let blockish = prefix.contains('{') || prefix.contains(" else ");
    let glue = if tail.contains(" when ") || tail.trim_start().starts_with("if ") || blockish {
        " and returns "
    } else {
        "; returns "
    };
    Ok(format!(
        "`{name}` {prefix}{glue}`{}`.",
        rheo_reason::adapter::flatten(tail)
    ))
}

/// A binding value that is one expression: balanced brackets, not a block.
fn single_value(value: &str) -> bool {
    let value = value.trim_start();
    if value.starts_with('{') {
        return false;
    }
    let mut depth = 0i32;
    for ch in value.chars() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0
}

/// A binding value that is one control expression: `if`/`match`/`for`/`while`
/// with balanced braces.
fn control_value(value: &str) -> bool {
    let value = value.trim_start();
    if !["if ", "match ", "while ", "for "]
        .iter()
        .any(|cue| value.starts_with(cue))
    {
        return false;
    }
    let mut depth = 0i32;
    for ch in value.chars() {
        match ch {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    depth == 0
}

/// The tail of a sentence that leads with the function name.
fn strip_lead<'a>(name: &str, text: &'a str) -> Result<&'a str, String> {
    text.strip_prefix(&format!("`{name}` "))
        .ok_or_else(|| "an explanation did not lead with the name".to_string())
}

type Bindings<'a> = (Vec<(String, String)>, &'a str);

/// A statement sequence: `a(); b(); tail` (no control block). Statements are
/// quoted verbatim; the verb is `then`, never an invented effect.
fn sequence(name: &str, prefix: &str, body: &str) -> Result<Option<String>, String> {
    let body = body.trim();
    if ["if ", "for ", "while ", "match "]
        .iter()
        .any(|cue| body.starts_with(cue))
    {
        return Ok(None);
    }
    let segments = split_top(body, ';');
    if segments.len() < 2 {
        return Ok(None);
    }
    // A block that ends in `return v;` ends at its exit: the source's `;`
    // leaves an empty final segment, and `then `return v`` would be read as a
    // pretend statement. Inside a block the grammar states a return as
    // `returns v`, which projects to the return statement. At the function's
    // own body the same clause is the value tail (the writer drops the
    // keyword), so a top-level `return v;` keeps that named refusal.
    let mut tail_at = segments.len() - 1;
    if segments[tail_at].trim().is_empty()
        && BODY_DEPTH.with(|depth| depth.get()) > 1
        && let Some(at) = segments[..tail_at]
            .iter()
            .rposition(|segment| !segment.trim().is_empty())
        && is_exit(segments[at].trim())
    {
        tail_at = at;
    }
    let tail = segments[tail_at];
    let statements = &segments[..tail_at];
    if prefix.trim().is_empty()
        && statements
            .iter()
            .all(|statement| statement.trim().is_empty())
    {
        return Ok(None);
    }
    let mut clauses = Vec::new();
    let binding = prefix.trim().trim_end_matches(';').trim();
    if !binding.is_empty() {
        clauses.push(binding.to_string());
    }
    for statement in statements {
        let statement = statement.trim();
        if statement.is_empty() {
            continue;
        }
        let clause = statement_clause(name, statement)?;
        // Every segment here is a terminated statement, so it is a step. A
        // quoted call whose argument is a block (`drop(unsafe { own });`)
        // reaches the clause law as a `returns` value and the writer would emit
        // `return drop(…)`. A macro with braces only inside its format string
        // (`println!("{}")`) has no code brace and is already read as a step.
        let clause = match clause.strip_prefix("returns ") {
            Some(value)
                if has_code_brace(value.trim().trim_matches('`'))
                    && !value.trim().trim_matches('`').contains('!')
                    && rheo_reason::adapter::is_expression(value.trim().trim_matches('`')) =>
            {
                format!("then {value}")
            }
            _ => clause,
        };
        clauses.push(clause);
    }
    let tail = tail.trim();
    if tail == "return" {
        clauses.push("returns nothing".to_string());
    } else if !tail.is_empty() {
        // The tail may itself be a block followed by an expression.
        if tail.contains(['{', '}'])
            || ["if ", "for ", "while ", "match "]
                .iter()
                .any(|cue| tail.starts_with(cue))
        {
            let text = explain_body(name, tail)?;
            let clause = strip_lead(name, &text)?.trim_end_matches('.').to_string();
            // This branch *is* the body's tail: a restated statement there is
            // the function's value, so the writer must not append `;`.
            clauses.push(
                clause
                    .strip_prefix("then ")
                    .map(|value| format!("returns {value}"))
                    .unwrap_or(clause),
            );
        } else {
            let value = tail.strip_prefix("return ").unwrap_or(tail).trim();
            clauses.push(format!("returns {}", rheo_reason::adapter::fence(value)));
        }
    }
    if clauses.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!("`{name}` {}.", clauses.join("; "))))
}

/// A statement that leaves its block: `return` or `return v`.
fn is_exit(statement: &str) -> bool {
    statement == "return" || statement.starts_with("return ")
}

/// A non-tail statement of a sequence: a flat call is quoted; a binding or a
/// control block is explained by its own law and spliced as a clause.
/// A state mutation on a receiver: `xs.insert(0, v)`, `xs.push(v)`,
/// `xs.pop()`, `xs.remove(0)`, in any adapter's spelling. Returns
/// `(collection, relation, value)` for the four element laws.
/// An assignment to a place the IR knows: `s.counts[i] += 1`, `*p = v`.
/// A compound update is its own sentence (`adds v to t`), so the writer keeps
/// the spelling the source chose. A bare name keeps its restated form, so the
/// corpus does not move under a change of spelling.
pub(crate) fn place_assignment(statement: &str) -> Option<String> {
    let statement = statement.trim().trim_end_matches(';').trim();
    for op in ["+=", "-=", "*=", "/="] {
        if let Some((target, value)) = statement.split_once(&format!(" {op} ")) {
            // A bare name keeps its restated form, so the corpus does not move
            // under a change of spelling; a place names its verb.
            if plain(target.trim()) {
                return None;
            }
            return rheo_reason::adapter::compound_place_clause(target.trim(), op, value.trim());
        }
    }
    let (target, value) = statement.split_once(" = ")?;
    let target = target.trim();
    if plain(target) || !rheo_reason::adapter::place(target) {
        return None;
    }
    Some(format!(
        "sets {} to {}",
        rheo_reason::adapter::fence(target),
        rheo_reason::adapter::fence(value.trim())
    ))
}

fn state_mutation(statement: &str) -> Option<(String, &'static str, String)> {
    let statement = statement.trim().trim_end_matches(';').trim();
    // The call opens at the statement's first `(`; its receiver is the last
    // `.` before it, so a field path (`self.items`) is one place.
    let (head, args) = statement.split_once('(')?;
    let args = args.trim().strip_suffix(')')?.trim();
    let (receiver, method) = head.rsplit_once('.')?;
    let receiver = receiver.trim();
    if !rheo_reason::adapter::place(receiver) {
        return None;
    }
    let value = |text: &str| {
        (!text.is_empty() && !text.contains([';', '{', '}'])).then(|| text.to_string())
    };
    match (method.trim(), args) {
        ("insert", args) => {
            let (at, value) = args.split_once(',')?;
            (at.trim() == "0").then_some(())?;
            Some((
                receiver.to_string(),
                "insert_front",
                value.trim().to_string(),
            ))
        }
        // A one-value `push` is the collection append; a custom method that
        // takes several arguments (`Paragraph::push(line, body)`) is an
        // ordinary call and is restated as a statement.
        ("push" | "append", args) => {
            if split_top(args, ',').len() > 1 {
                return None;
            }
            // A struct literal is one element, not a block: `out.push(S { … })`
            // appends `S { … }`. The brace is balanced and the argument is an
            // expression, so the append keeps its step.
            let args = args.trim();
            let element = if args.contains(['{', '}']) {
                rheo_reason::adapter::is_expression(args).then(|| args.to_string())
            } else {
                value(args)
            };
            Some((receiver.to_string(), "append", element?))
        }
        ("pop", "") => Some((receiver.to_string(), "drop_last", String::new())),
        ("pop" | "remove", "0") | ("shift", "") => {
            Some((receiver.to_string(), "drop_first", String::new()))
        }
        ("unshift" | "push_front", args) => {
            Some((receiver.to_string(), "insert_front", value(args)?))
        }
        _ => None,
    }
}

/// A state body: a bare mutation or one guarded mutation.
fn state_law(name: &str, body: &str) -> Option<String> {
    let body = body.trim();
    if let Some((collection, relation, value)) = state_mutation(body) {
        return Some(format!(
            "`{name}` {}.",
            rheo_reason::adapter::state_clause(relation, &collection, &value)
        ));
    }
    guarded_state(name, body)
}

/// A guarded mutation: `if !grow { xs.pop(); }` is one conditional effect.
fn guarded_state(name: &str, body: &str) -> Option<String> {
    let rest = body.trim().strip_prefix("if ")?;
    let open = rest.find('{')?;
    let condition = rest[..open].trim();
    let block = rest[open..].trim();
    let inner = block.strip_prefix('{')?.strip_suffix('}')?.trim();
    let (collection, relation, value) = state_mutation(inner)?;
    let clause = rheo_reason::adapter::state_clause(relation, &collection, &value);
    let condition = match condition.strip_prefix('!') {
        Some(inner) if plain(inner.trim()) => {
            format!("{} is false", rheo_reason::adapter::fence(inner.trim()))
        }
        _ => rheo_reason::adapter::fence(condition),
    };
    Some(format!("`{name}` {clause} when {condition}."))
}

fn statement_clause(name: &str, statement: &str) -> Result<String, String> {
    // A declaration is restated, not explained: `use`, `static`, `type`, and
    // friends are not values and have no body law.
    if [
        "use ", "static ", "type ", "struct ", "enum ", "impl ", "mod ", "const ", "pub ",
        "unsafe ",
    ]
    .iter()
    .any(|cue| statement.starts_with(cue))
    {
        // A block expression statement (`unsafe { … };`) keeps its own
        // terminator: the writer restates the span, so the `;` is part of it.
        let statement = if rheo_reason::adapter::expression_block(statement) {
            format!("{statement};")
        } else {
            statement.to_string()
        };
        return Ok(format!("then {}", rheo_reason::adapter::fence(&statement)));
    }
    if let Some((collection, relation, value)) = state_mutation(statement) {
        return Ok(rheo_reason::adapter::state_clause(
            relation,
            &collection,
            &value,
        ));
    }
    // A mutation of a place is the same clause TypeScript states for the same
    // shape: a compound update names its verb, a plain assignment sets the
    // place to its new value.
    if let Some(clause) = place_assignment(statement) {
        return Ok(clause);
    }
    // At the function's own body, a terminated call is a step even when its
    // argument carries braces (`xs.insert(x, S { .. });`): the body law would
    // read the call as a returned value and the writer would drop the `;`.
    // A nested body is composed by its parent, which states its own scope.
    let control = ["if ", "for ", "while ", "match ", "let "]
        .iter()
        .any(|cue| statement.starts_with(cue));
    if BODY_DEPTH.with(|depth| depth.get()) == 1
        && !control
        && statement.contains('(')
        && rheo_reason::adapter::is_expression(statement)
    {
        return Ok(format!("then {}", rheo_reason::adapter::fence(statement)));
    }
    if !has_code_brace(statement) && !control {
        return Ok(format!("then {}", rheo_reason::adapter::fence(statement)));
    }
    // A lone binding (`let x = value`, the `;` consumed by the split) is one
    // clause, not a body.
    let with_semi = format!("{statement};");
    if let Ok((bindings, rest)) = leading_bindings(&with_semi)
        && rest.trim().is_empty()
        && bindings.len() == 1
    {
        let (binding, value) = &bindings[0];
        return Ok(format!(
            "binds {} to {}",
            rheo_reason::adapter::fence(binding),
            rheo_reason::adapter::fence(value)
        ));
    }
    let text = explain_body(name, statement)?;
    let clause = strip_lead(name, &text)?.trim_end_matches('.').to_string();
    if clause.is_empty() {
        return Err("an empty statement clause".to_string());
    }
    // This function phrases a statement, and a statement is a step. A place
    // update with a block value (`total += if c { 1 } else { 2 }`) and a
    // control clause (`if c { … }`) have no value law, so the quoted fallback
    // says `returns`; the writer would then emit `return total += …`.
    if let Some(value) = clause.strip_prefix("returns ") {
        let inner = value.trim().trim_matches('`');
        let place_update = [" += ", " -= ", " *= ", " /= ", " = "]
            .iter()
            .any(|op| inner.contains(op));
        let control = ["if ", "match ", "for ", "while "]
            .iter()
            .any(|cue| inner.starts_with(cue));
        if place_update || control {
            return Ok(format!("then {value}"));
        }
    }
    Ok(clause)
}

/// Split at a top-level character, respecting brackets and strings.
fn split_top(text: &str, separator: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut quote = None;
    for (index, ch) in text.char_indices() {
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            found if found == separator && depth == 0 => {
                out.push(&text[start..index]);
                start = index + ch.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&text[start..]);
    out
}

/// `for <pattern> in <iter> { <acc> <op> <expr>; } <tail>`: one accumulating
/// statement in the loop body.
fn loop_then_tail(name: &str, prefix: &str, rest: &str) -> Result<String, String> {
    let after_for = rest.strip_prefix("for ").ok_or("not a for loop")?;
    let in_at = after_for.find(" in ").ok_or("a for loop needs ` in `")?;
    let pattern = after_for[..in_at].trim();
    let iter_and = &after_for[in_at + " in ".len()..];
    let open = iter_and.find('{').ok_or("no loop body")?;
    let iter = iter_and[..open].trim();
    let close = matching(iter_and, open)?;
    let body = iter_and[open + 1..close].trim();
    let tail = iter_and[close + 1..].trim();
    if tail.is_empty() || tail.contains(';') || tail.contains(['{', '}']) {
        return Err("trailing steps after the loop".to_string());
    }
    // A loop whose body is one nested loop is a composition, not a quoted
    // statement: emit the inner loop's own clause so the parser nests the
    // frames and the IR keeps the inner loop.
    if body.starts_with("for ") {
        let after = body.strip_prefix("for ").ok_or("not a for loop")?;
        let in_at = after.find(" in ").ok_or("an inner for needs ` in `")?;
        let inner_pattern = after[..in_at].trim();
        let rest = &after[in_at + " in ".len()..];
        let open = rest.find('{').ok_or("no inner loop body")?;
        let inner_iter = rest[..open].trim();
        let close = matching(rest, open)?;
        let inner_body = rest[open + 1..close].trim();
        if !rest[close + 1..].trim().is_empty() {
            return Err("a nested loop is the whole body".to_string());
        }
        // The first slice is the guarded push: a body whose whole statement is
        // `if [let] c { out.push(v); }`. A multi-statement nested body keeps
        // the old quote; its sentence is not yet exact.
        let guarded_push = (inner_body.starts_with("if let ") || inner_body.starts_with("if "))
            && inner_body.contains(".push(");
        if !guarded_push {
            return Err("a nested loop is not a guarded push".to_string());
        }
        let lead = if prefix.is_empty() {
            format!("`{name}`")
        } else {
            format!("`{name}` {prefix}")
        };
        return Ok(format!(
            "{lead}; for each `{pattern}` in `{iter}` [for each `{inner_pattern}` in `{inner_iter}` [then {}]]; returns `{tail}`.",
            rheo_reason::adapter::fence(inner_body)
        ));
    }
    // A guarded accumulating statement: `if <cond> { <acc> += <e>; }`.
    if let Some(inner) = body.strip_prefix("if ") {
        let inner_open = inner.find('{').ok_or("no guarded body")?;
        let condition = inner[..inner_open]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let inner_close = matching(inner, inner_open)?;
        if !inner[inner_close + 1..].trim().is_empty() {
            return Err("an else on the loop branch is not the shape".to_string());
        }
        let statement = inner[inner_open + 1..inner_close]
            .trim()
            .trim_end_matches(';')
            .trim();
        if statement.contains(';') || statement.contains(['{', '}']) {
            return Err("a multi-statement branch is not the shape".to_string());
        }
        let (verb, target, value) = loop_statement(statement)?;
        // A guarded identity accumulation is a filter over the collection and
        // a reduction of it: `keeps each x in xs when c and returns the sum of
        // them`. The seed is the reduction's identity, not a restatement.
        let element = value.trim().trim_start_matches('*').trim();
        if element == pattern.trim()
            && target.trim() == tail.trim()
            && matches!(verb, "adds" | "multiplies")
        {
            let noun = if verb == "adds" { "sum" } else { "product" };
            // The fold's closure binds the element; the source's `*value` is
            // that binding, not part of the predicate.
            let condition = condition.replace(&format!("*{}", pattern.trim()), pattern.trim());
            return Ok(format!(
                "`{name}` keeps each `{pattern}` in `{iter}` when `{condition}` and returns the {noun} of them."
            ));
        }
        let clause = rheo_reason::adapter::loop_clause(verb, &target, &value);
        return Ok(format!(
            "`{name}` {prefix}; for each `{pattern}` in `{iter}`, when `{condition}`, {clause}; returns `{tail}`."
        ));
    }
    // A multi-statement body: each statement is quoted verbatim; a control
    // block or an inner binding refuses.
    let segments: Vec<&str> = split_top(body, ';')
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if segments.len() > 1 {
        for statement in &segments {
            if statement.contains(['{', '}'])
                || ["if ", "for ", "while ", "match ", "let "]
                    .iter()
                    .any(|cue| statement.starts_with(cue))
            {
                return Err("a control or binding statement is not the loop sequence".to_string());
            }
        }
        let lead = if prefix.is_empty() {
            format!("`{name}`")
        } else {
            // The join supplies the separator; a trailing `;` here would
            // render `;;`.
            format!("`{name}` {prefix}")
        };
        let mut clauses = vec![
            lead,
            format!(
                "for each {} in {}",
                rheo_reason::adapter::fence(pattern),
                rheo_reason::adapter::fence(iter)
            ),
        ];
        for statement in &segments {
            clauses.push(format!("then {}", rheo_reason::adapter::fence(statement)));
        }
        clauses.push(format!("returns {}", rheo_reason::adapter::fence(tail)));
        return Ok(format!("{}.", clauses.join("; ")));
    }
    let statement = body.trim_end_matches(';').trim();
    if statement.contains(';') || statement.contains(['{', '}']) {
        return Err("a multi-statement loop body is not the shape".to_string());
    }
    let (verb, target, value) = loop_statement(statement)?;
    Ok(rheo_reason::adapter::loop_sentence(
        rheo_reason::adapter::Loop {
            name,
            prefix,
            pattern,
            iter,
            verb,
            target: &target,
            value: &value,
            tail,
        },
    ))
}

fn loop_statement(statement: &str) -> Result<(&'static str, String, String), String> {
    // A `let` in a loop body is a binding, not an accumulator update: the
    // `sets` shape needs an existing place. The composed reader owns it.
    if statement.trim_start().starts_with("let ") {
        return Err("a loop binding is not an accumulator update".to_string());
    }
    if let Some((target, value)) = statement.split_once(" += ") {
        return Ok(("adds", target.trim().to_string(), value.trim().to_string()));
    }
    if let Some((target, value)) = statement.split_once(" *= ") {
        return Ok((
            "multiplies",
            target.trim().to_string(),
            value.trim().to_string(),
        ));
    }
    if let Some((target, value)) = statement.split_once(" -= ") {
        return Ok((
            "subtracts",
            target.trim().to_string(),
            value.trim().to_string(),
        ));
    }
    if let Some((target, value)) = statement
        .strip_suffix(')')
        .and_then(|body| body.split_once(".push("))
    {
        return Ok((
            "appends",
            target.trim().to_string(),
            value.trim().to_string(),
        ));
    }
    if let Some((target, value)) = statement
        .strip_suffix(')')
        .and_then(|body| body.split_once(".extend("))
    {
        return Ok((
            "extends",
            target.trim().to_string(),
            value.trim().to_string(),
        ));
    }
    if let Some((target, value)) = statement.split_once(" = ") {
        return Ok(("sets", target.trim().to_string(), value.trim().to_string()));
    }
    Err("a loop statement is not an accumulator update".to_string())
}

/// Leading `let <name>[: <type>] = <expr>;` bindings; a destructuring or
/// multi-statement binding refuses.
fn leading_bindings(mut rest: &str) -> Result<Bindings<'_>, String> {
    let mut bindings = Vec::new();
    loop {
        let trimmed = rest.trim_start();
        let Some(after_let) = trimmed.strip_prefix("let ") else {
            break;
        };
        // The declaration is quoted whole: `let mut chars = …` binds
        // `mut chars`, and its sentence says so. The plain name is for the
        // pattern checks; the label is what a reader (and a projection) sees.
        // A declaration without an initializer is a statement, not a binding:
        // stop before the first top-level `;` if no top-level `=` precedes it.
        let first = split_top(after_let, ';')
            .first()
            .copied()
            .unwrap_or(after_let);
        let Some(eq) = after_let.find(" = ") else {
            break;
        };
        if !first.contains(" = ") {
            break;
        }
        let head = after_let[..eq].trim();
        let name = head
            .trim_start_matches("mut ")
            .split(':')
            .next()
            .unwrap_or(head)
            .trim();
        let label = head;
        // A simple name, or a tuple pattern quoted verbatim `(a, b, _)`.
        let simple = !name.is_empty()
            && name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        let tuple = name.starts_with('(')
            && name.ends_with(')')
            && name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ',' | '(' | ')' | ' '));
        // Any pattern before the `=` is a declaration: a tuple, a struct, a
        // slice, or a variant with a payload. It is code by position.
        let pattern = rheo_reason::adapter::is_expression(head);
        if !simple && !tuple && !pattern {
            return Err("a destructuring binding is not the shape".to_string());
        }
        let tail = &after_let[eq + 3..];
        let mut depth = 0usize;
        let mut semi = None;
        for (index, ch) in tail.char_indices() {
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                ';' if depth == 0 => {
                    semi = Some(index);
                    break;
                }
                _ => {}
            }
        }
        let semi = semi.ok_or("a binding has no `;`")?;
        let value = tail[..semi].trim();
        // A control expression is one value even though it has braces and
        // inner `;`; its own law explains it, so the binding composes. A
        // struct literal, a closure, and a `let ... else` fallback are one
        // value too; a bare block is not. Only a top-level `;` splits the
        // value: a semicolon inside a brace belongs to the value.
        let top_level_semicolon = split_top(value, ';').len() > 1;
        if top_level_semicolon || (value.contains(['{', '}']) && !single_value(value)) {
            return Err("a binding body is not one expression".to_string());
        }
        bindings.push((label.to_string(), rheo_reason::adapter::flatten(value)));
        rest = &tail[semi + 1..];
    }
    Ok((bindings, rest.trim_start()))
}

/// Two or more early-return guards followed by a tail, or an
/// if/else-if/else chain. `if a { return 1; } if b { return 2; } 3` is a
/// statement run (a `then` step per arm); `if a { return 1; } else if b {
/// return 2; } else { return 3; }` is one chain, stated as the clause pair so
/// the writer spells `else if`/`else`.
fn guard_chain(name: &str, body: &str) -> Option<Result<String, String>> {
    let mut rest = body.trim();
    // Each arm carries its own form: `true` is an early `return v`, `false` is
    // the value the arm yields. A chain may mix them (a guard returns, the tail
    // is the function's value); the sentence must say which each arm is.
    let mut guards: Vec<(String, String, bool)> = Vec::new();
    let mut any_else_if = false;
    loop {
        // Only an `else if` joins an arm to the chain: a plain `if` after a
        // guard is a new statement, and its value is not an `otherwise`.
        let mut joined = false;
        let arm = if let Some(after) = rest.strip_prefix("else ") {
            if !after.starts_with("if ") {
                break;
            }
            any_else_if = true;
            joined = true;
            after
        } else if rest.starts_with("if ") {
            rest
        } else {
            break;
        };
        if std::env::var_os("RHEO_TRACE_MATCHING").is_some() {
            eprintln!("guard arm: {arm:?}");
        }
        let open = arm.find('{')?;
        let close = match matching(arm, open) {
            Ok(close) => close,
            Err(reason) => return Some(Err(reason)),
        };
        let body = arm[open + 1..close].trim();
        let (value, is_return) = match body.strip_prefix("return ") {
            Some(value) => (value.trim().trim_end_matches(';').trim(), true),
            // A value arm belongs to the mixed chain only: a chain with no
            // `return` anywhere is a value chain and keeps its own law.
            None if joined && guards.iter().any(|(_, _, is_return)| *is_return) => {
                (body.trim_end_matches(';').trim(), false)
            }
            None => break,
        };
        if value.is_empty() || value.contains(';') || value.contains(['{', '}']) {
            break;
        }
        guards.push((
            arm["if ".len()..open]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
            rheo_reason::adapter::flatten(value),
            is_return,
        ));
        rest = arm[close + 1..].trim_start();
    }
    if guards.is_empty() {
        return None;
    }
    // An `else { return v; }` block is the chain's default.
    let mut otherwise: Option<(String, bool)> = None;
    if let Some(after) = rest.strip_prefix("else ") {
        let open = match after.find('{') {
            Some(open) => open,
            None => return Some(Err("an else arm is not one returned value".to_string())),
        };
        let close = match matching(after, open) {
            Ok(close) => close,
            Err(reason) => return Some(Err(reason)),
        };
        let body = after[open + 1..close].trim();
        let (value, is_return) = match body.strip_prefix("return ") {
            Some(value) => (value.trim().trim_end_matches(';').trim(), true),
            None if guards.iter().any(|(_, _, is_return)| *is_return) => {
                (body.trim_end_matches(';').trim(), false)
            }
            None => return Some(Err("an else arm is not one returned value".to_string())),
        };
        if value.is_empty() || value.contains(';') || value.contains(['{', '}']) {
            return Some(Err("an else arm is not one returned value".to_string()));
        }
        otherwise = Some((rheo_reason::adapter::flatten(value), is_return));
        rest = after[close + 1..].trim_start();
    }
    // Separate guards and a tail are a statement run: each arm is a return
    // step, and the tail is the value.
    if !any_else_if && otherwise.is_none() {
        if guards.len() == 1 && rest.is_empty() {
            return None;
        }
        if rest.is_empty() || rest.contains(';') || rest.contains(['{', '}']) {
            return Some(Err("trailing steps after the guards".to_string()));
        }
        let mut clauses: Vec<String> = guards
            .iter()
            .map(|(condition, value, _)| {
                format!(
                    "when {}, then {}",
                    rheo_reason::adapter::fence(condition),
                    rheo_reason::adapter::fence(&format!(
                        "return {}",
                        rheo_reason::adapter::flatten(value)
                    ))
                )
            })
            .collect();
        clauses.push(format!(
            "returns {}",
            rheo_reason::adapter::fence(&rheo_reason::adapter::flatten(rest))
        ));
        return Some(Ok(format!("`{name}` {}.", clauses.join("; "))));
    }
    // One chain: every arm after the first nests in the pair, the else is the
    // default, and a value tail after the chain stays a sibling.
    if otherwise.is_some() && !rest.is_empty() {
        return Some(Err("trailing steps after the guards".to_string()));
    }
    if !rest.is_empty() && (rest.contains(';') || rest.contains(['{', '}'])) {
        return Some(Err("trailing steps after the guards".to_string()));
    }
    // A pure-return chain is one value: every arm `returns v`. A mixed chain
    // states each arm's own form (`then `return v`` or `returns v`).
    let mixed = guards.iter().any(|(_, _, is_return)| !is_return)
        || otherwise.as_ref().is_some_and(|(_, is_return)| !is_return);
    let mut clauses: Vec<String> = Vec::new();
    for (index, (condition, value, is_return)) in guards.iter().enumerate() {
        let arm = if mixed && *is_return {
            format!(
                "when {} [then {}]",
                rheo_reason::adapter::fence(condition),
                rheo_reason::adapter::fence(&format!("return {value}"))
            )
        } else {
            format!(
                "when {} [returns {}]",
                rheo_reason::adapter::fence(condition),
                rheo_reason::adapter::fence(value)
            )
        };
        if index == 0 {
            clauses.push(arm);
        } else {
            // An `else if` is a chained arm, not a nested block: the cue sits
            // outside the arm's own sentence, so the writer collapses it back
            // to `else if` instead of `else { if … }`.
            clauses.push(format!("else {arm}"));
        }
    }
    if let Some((value, is_return)) = otherwise {
        let arm = if mixed && is_return {
            format!(
                "then {}",
                rheo_reason::adapter::fence(&format!("return {value}"))
            )
        } else {
            format!("returns {}", rheo_reason::adapter::fence(&value))
        };
        clauses.push(format!("otherwise [{arm}]"));
    } else if !rest.is_empty() {
        clauses.push(format!(
            "returns {}",
            rheo_reason::adapter::fence(&rheo_reason::adapter::flatten(rest))
        ));
    }
    Some(Ok(format!("`{name}` {}.", clauses.join("; "))))
}

/// A `match` over literal/unit patterns, each arm one expression.
fn match_body(name: &str, body: &str) -> Result<String, String> {
    let rest = body.strip_prefix("match ").ok_or("not a match")?;
    let open = rest.find('{').ok_or("no match block")?;
    let scrutinee = rest[..open]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let close = matching(rest, open)?;
    if !rest[close + 1..].trim().is_empty() {
        return Err("trailing steps after the match".to_string());
    }
    let mut otherwise = None;
    let mut arms = Vec::new();
    for arm in split_arms(&rest[open + 1..close]) {
        let (pattern, value) = arm.split_once("=>").ok_or("an arm has no `=>`")?;
        let pattern = pattern.trim();
        // A block arm is a value block: the whole match is one quoted value,
        // written verbatim and attributed to its span.
        let Ok(value) = outcome(value) else {
            return Ok(format!(
                "`{name}` returns {}.",
                rheo_reason::adapter::fence(&flat(body))
            ));
        };
        if pattern.contains(" if ") {
            // A guarded arm is a value: quote the whole match. A struct-variant
            // pattern (`Verdict::Count { count, .. }`) is a pattern, not a
            // block, and the dispatch law reads it.
            return Ok(format!(
                "`{name}` returns {}.",
                rheo_reason::adapter::fence(&flat(body))
            ));
        }
        // A named default (`other => panic!("{other}")`) is a real binding:
        // dropping the name would make the value refer to nothing.
        if matches!(pattern, "_" | "other" | "rest") && !mentions_ident(&value, pattern) {
            otherwise = Some(value);
        } else {
            arms.push((pattern.to_string(), value));
        }
    }
    if arms.is_empty() {
        return Err("no literal arms".to_string());
    }
    let mut clauses: Vec<String> = arms
        .iter()
        .map(|(pattern, value)| format!("returns `{value}` when `{scrutinee}` is `{pattern}`"))
        .collect();
    if let Some(otherwise) = otherwise {
        clauses.push(format!("otherwise `{otherwise}`"));
    }
    let text = format!("`{name}` {}.", clauses.join("; "));
    // The reader guarantees a sentence that projects. A shape the value laws
    // decline (a literal dispatch with an expression arm) is quoted whole
    // instead of claiming a mechanism the projector cannot read.
    if rheo_reason::adapter::project_prose("match", &text).is_ok() {
        return Ok(text);
    }
    Ok(format!(
        "`{name}` returns {}.",
        rheo_reason::adapter::fence(&flat(body))
    ))
}

/// Whether a value mentions an identifier as a word.
fn mentions_ident(value: &str, name: &str) -> bool {
    let bytes = value.as_bytes();
    let mut from = 0usize;
    while let Some(found) = value[from..].find(name) {
        let at = from + found;
        let before_ok = at == 0
            || !matches!(
                bytes[at - 1] as char,
                'a'..='z' | 'A'..='Z' | '0'..='9' | '_'
            );
        let end = at + name.len();
        let after_ok = end == bytes.len()
            || !matches!(
                bytes[end] as char,
                'a'..='z' | 'A'..='Z' | '0'..='9' | '_'
            );
        if before_ok && after_ok {
            return true;
        }
        from = end;
    }
    false
}

/// A guard body is bracketed when it carries more than a statement run: a
/// composed binding whose run ends in an exit, or a control block after another
/// clause. An exit is a returned value (`binds x to v; returns …`) or a
/// `return` statement (`…; then `return …``); spliced flat, either would be read
/// as the outer sequence's tail.
fn bracket_guard_body(then: String, then_composed: bool, inner: &str) -> String {
    if then.starts_with('[') {
        return then;
    }
    let exit = rheo_reason::adapter::rsplit_outside_fences(&then, "; ").is_some_and(|(_, last)| {
        let last = last.trim_start();
        last.starts_with("returns ")
            || last
                .strip_prefix("then `")
                .is_some_and(|rest| rest == "return`" || rest.starts_with("return "))
    });
    let tail_binding = then_composed && then.starts_with("binds ") && exit;
    let nested = split_top(inner, ';').iter().skip(1).any(|statement| {
        ["if ", "for ", "while ", "match ", "loop "]
            .iter()
            .any(|cue| statement.trim_start().starts_with(cue))
    });
    let multiple_controls = top_level_controls(inner) >= 2;
    let nested_control = first_control_has_nested(inner);
    // A guard whose branch is itself a clause form (`for each … , then …`)
    // has a comma inside the branch; the flat `when c, <branch>` spelling
    // cannot say where the condition ends. The bracketed arm is the same
    // statement in the grammar's own delimiter.
    let branch_clause = ["for each ", "while ", "loop "]
        .iter()
        .any(|cue| then.starts_with(cue));
    // A run whose arm carries a block statement (`unsafe { … }`) needs the
    // bracket: the `; ` after its first clause would end the guard and the
    // rest would run unconditionally (probe9 `f`, probe11 `cc`).
    // A run whose arm carries a block statement (`unsafe { … }`) needs the
    // bracket: the `; ` after its first clause would end the guard and the
    // rest would run unconditionally (probe9 `f`, probe11 `cc`).
    let multi_clause = then.contains("unsafe {")
        && rheo_reason::adapter::split_outside_fences(&then, "; ").is_some();
    if tail_binding
        || nested
        || multiple_controls
        || nested_control
        || branch_clause
        || multi_clause
    {
        format!("[{then}]")
    } else {
        then
    }
}

/// Whether the first top-level control of a block contains another control.
/// `for decl in .. { for sort in .. { if .. } }` is a nested scope; a single
/// `for x in .. { push(x) }` is a flat loop and stays flat.
fn first_control_has_nested(inner: &str) -> bool {
    let lines: Vec<&str> = inner
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let indent_of = |line: &str| line.chars().take_while(|ch| *ch == ' ').count();
    let Some(base) = lines.iter().map(|line| indent_of(line)).min() else {
        return false;
    };
    let any_control = |text: &str| {
        ["for ", "while ", "if ", "match ", "loop "]
            .iter()
            .any(|cue| text.starts_with(cue))
    };
    // A nested *loop* is the scope-changing case; an `if` inside one loop is
    // a flat guard body the corpus already round-trips.
    let loop_control = |text: &str| {
        ["for ", "while ", "loop "]
            .iter()
            .any(|cue| text.starts_with(cue))
    };
    let Some(at) = lines
        .iter()
        .position(|line| indent_of(line) == base && any_control(line.trim_start()))
    else {
        return false;
    };
    lines[at + 1..]
        .iter()
        .take_while(|line| indent_of(line) > base)
        .any(|line| loop_control(line.trim_start()))
}

/// Top-level control statements in a block: the lines at the block's own
/// minimum indent that start with `for`/`while`/`if`/`match`/`loop`. A guard
/// whose block has two of them must be bracketed; one is a plain branch.
fn top_level_controls(inner: &str) -> usize {
    let lines: Vec<&str> = inner
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let indent_of = |line: &str| line.chars().take_while(|ch| *ch == ' ').count();
    let Some(base) = lines.iter().map(|line| indent_of(line)).min() else {
        return 0;
    };
    lines
        .iter()
        .filter(|line| {
            indent_of(line) == base
                && ["for ", "while ", "if ", "match ", "loop "]
                    .iter()
                    .any(|cue| line.trim_start().starts_with(cue))
        })
        .count()
}

/// Split match arms at top-level commas (not inside calls, lists, or strings).
fn split_arms(content: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (index, ch) in content.char_indices() {
        if let Some(open) = quote {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
            } else if ch == open {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                let arm = content[start..index].trim();
                if !arm.is_empty() {
                    out.push(arm);
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    let arm = content[start..].trim();
    if !arm.is_empty() {
        out.push(arm);
    }
    out
}

fn function_body(source: &str) -> Result<(String, &str), String> {
    let start = source.find("fn ").ok_or("no function")?;
    let rest = &source[start + "fn ".len()..];
    let name_end = rest.find('(').ok_or("no parameters")?;
    let name = rest[..name_end].trim();
    if name.is_empty() {
        return Err("no function name".to_string());
    }
    let open = rest.find('{').ok_or("no body")?;
    let close = matching(rest, open)?;
    Ok((name.to_string(), rest[open + 1..close].trim()))
}

/// A method chain: an identifier or path, then at least one `.method(…)`, over
/// a closed character set. No assignment, block, or statement.
fn chain_expression(flat: &str) -> bool {
    // A boolean expression (`a || b`, `a && b`) is not a chain; treating it as
    // one produced a wrong spec.
    if flat.contains([';', '{', '}', '=']) || flat.contains("||") || flat.contains("&&") {
        return false;
    }
    let Some(first) = flat.find('.') else {
        return false;
    };
    let head = &flat[..first];
    if head.is_empty()
        || !head
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':'))
    {
        return false;
    }
    flat.matches('(').count() >= 1
        && flat.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(
                    ch,
                    '_' | '.'
                        | ':'
                        | '('
                        | ')'
                        | '['
                        | ']'
                        | ','
                        | '"'
                        | '\''
                        | '&'
                        | '*'
                        | '|'
                        | ' '
                        | '!'
                )
        })
}

/// A whole-body call: `callee(args)` with balanced brackets. A control word
/// (`if`, `match`, `for`, `while`, `return`, `let`) is not a callee.
fn call_expression(flat: &str) -> Option<(String, String)> {
    let open = flat.find('(')?;
    let callee = flat[..open].trim();
    if callee.is_empty()
        || !callee
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':' | '.'))
        || callee.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        || matches!(
            callee,
            "if" | "match" | "for" | "while" | "loop" | "return" | "let" | "unsafe"
        )
    {
        return None;
    }
    let mut depth = 0usize;
    let mut close = None;
    for (offset, ch) in flat[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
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
    if !flat[close + 1..].trim().is_empty() {
        return None;
    }
    let args = flat[open + 1..close].trim();
    if args.contains(['{', '}']) {
        return None;
    }
    Some((callee.to_string(), args.to_string()))
}

fn render_call(call: &(String, String)) -> String {
    format!("{}({})", call.0, call.1)
}

/// A body that is one expression: a two-slot arithmetic term or a slice
/// reduction. The name is a label; the body's syntax is the claim.
pub(crate) fn expression(name: &str, body: &str) -> Option<String> {
    // A `;` terminates the statement: a call there is a step, not the body's
    // value. The trimmed value feeds the value laws below; the terminator is
    // remembered for the call law.
    let terminated = body.trim_end().ends_with(';');
    let flat = rheo_reason::adapter::flatten(body);
    let flat = flat.trim().trim_end_matches(';').trim();
    let identifier = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            && !text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
    };
    let literal = |text: &str| !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit());
    // The UTF-8 text of a byte slice.
    if let Some(source) = flat
        .strip_prefix("core::str::from_utf8(")
        .and_then(|rest| rest.strip_suffix(')'))
        .map(str::trim)
        .filter(|source| !source.is_empty() && rheo_reason::adapter::is_expression(source))
    {
        return Some(format!(
            "`{name}` returns the string formed by the bytes of `{source}`, or the UTF-8 error."
        ));
    }
    // The empty value of a type.
    if let Some(ty) = flat
        .strip_suffix("::default()")
        .map(str::trim)
        .filter(|ty| !ty.is_empty() && rheo_reason::adapter::is_expression(ty))
    {
        return Some(format!("`{name}` returns an empty `{ty}`."));
    }
    // The last path segment: the canonical split the adapter writes.
    if let Some(source) = flat
        .strip_suffix(".rsplit(['/', '\\\\']).next().unwrap_or(\"\")")
        .map(str::trim)
        .filter(|source| !source.is_empty())
    {
        return Some(format!(
            "`{name}` returns the last path segment of `{source}`."
        ));
    }
    let parts: Vec<&str> = flat.split(' ').collect();
    if let [left, op, right] = parts.as_slice()
        && matches!(*op, "+" | "-" | "*" | "/")
        && (identifier(left) || literal(left))
        && (identifier(right) || literal(right))
        && (identifier(left) || identifier(right))
        && left != right
    {
        return Some(rheo_reason::adapter::arithmetic_sentence(
            name, left, op, right,
        ));
    }
    // The index of the first matching element: the index row's Rust spelling.
    if let Some((base, item, condition, default)) = find_index_value(flat) {
        return Some(rheo_reason::adapter::first_index_sentence(
            name, item, base, condition, default,
        ));
    }
    // The first element satisfying a condition: the construct row's Rust
    // spelling, read back to the neutral sentence.
    if let Some((base, item, condition, reference)) = find_value(flat) {
        return Some(if reference {
            rheo_reason::adapter::first_reference_sentence(name, item, base, condition, "nothing")
        } else {
            rheo_reason::adapter::first_sentence(name, item, base, condition, "nothing")
        });
    }
    // A named reduction is more specific than a method call:
    // `xs.iter().copied().max().unwrap_or(0)` is the largest of `xs`, not a
    // call to `unwrap_or`.
    for (suffix, op) in [
        (".iter().sum()", "sum"),
        (".iter().product()", "product"),
        (".iter().copied().sum()", "sum"),
        (".iter().copied().product()", "product"),
        (".iter().count()", "count"),
        (".iter().copied().max().unwrap_or(0)", "max"),
        (".iter().copied().min().unwrap_or(0)", "min"),
        (".iter().copied().max()", "max"),
        (".iter().copied().min()", "min"),
    ] {
        if let Some(iter) = flat.strip_suffix(suffix)
            && identifier(iter)
        {
            return Some(rheo_reason::adapter::reduce_sentence(name, op, iter));
        }
    }
    // A count over an iterator expression: `text.split_whitespace().count()`
    // is the count of that expression, not a method chain.
    if let Some(iter) = flat.strip_suffix(".count()") {
        let iter = iter.trim();
        // A plain call chain is one collection (`text.split_whitespace()`);
        // a filter or map chain is a composition with its own law, and a
        // signature cannot be inferred from it here.
        if !iter.is_empty() && !iter.contains(".filter(") && !iter.contains(".map(") {
            return Some(rheo_reason::adapter::reduce_sentence(name, "count", iter));
        }
    }
    // A declared digit count: the base-10 length of the absolute value.
    if let Some(text) = digit_count_value(name, flat) {
        return Some(text);
    }
    // A collection quantifier: `xs.iter().any(|x| c)` is the same sentence
    // the TypeScript adapter reads from `.some`/`.every`. The closure keeps
    // its source condition, including the Rust `*x` deref: the sentence states
    // the form the writer must spell.
    if let Some(text) = quantifier_value(name, flat) {
        return Some(text);
    }
    // A filter or a map over a slice: the same sentence the TypeScript
    // adapter produces, whatever the collection syntax.
    if let Some(text) = slice_transform(name, flat) {
        return Some(text);
    }
    // A join with no element law: `parts.join(", ")`.
    if let Some(text) = join_value(name, flat) {
        return Some(text);
    }
    // A single call: `g(a)` / `self.g(a)` / `T::f(a)`. The source's own
    // terminator decides the clause: `f(x);` is a step, `f(x)` is the body's
    // value. A method name is not a return type — `HashMap::insert` returns
    // the old value while `Vec::insert` returns `()` — so the adapter must
    // not guess an effect from the name and drop the value the source has.
    if let Some(call) = call_expression(flat) {
        if terminated {
            return Some(format!(
                "`{name}` then {}.",
                rheo_reason::adapter::fence(&render_call(&call))
            ));
        }
        return Some(format!("`{name}` returns `{}`.", render_call(&call)));
    }
    // A method chain, only after the specific reductions: `xs.iter().copied()
    // .sum()` is "the sum of xs", not a chain.
    if chain_expression(flat) {
        return Some(format!("`{name}` returns `{flat}`."));
    }
    None
}

/// `values.iter().position(|&value| value < 0).map(|index| index as i64)
/// .unwrap_or(-1)`: the index row.
fn find_index_value(flat: &str) -> Option<(&str, &str, &str, &str)> {
    let (head, default) = flat.rsplit_once(".map(|index| index as i64).unwrap_or(")?;
    let default = default.strip_suffix(')')?;
    let head = head.strip_suffix(')')?;
    let (base, rest) = head.split_once(".iter().position(|&")?;
    let (item, condition) = rest.split_once("| ")?;
    let name = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            && !text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
    };
    (name(base) && name(item) && default.parse::<i64>().is_ok())
        .then_some((base, item, condition, default))
}

/// `values.iter().copied().find(|&value| value < 0)`: the construct row.
/// The sentence carries the iterator form: `&x` is a reference receiver
/// (`.iter().find`), `x` is the copied element (`.iter().copied().find`), so
/// the writer re-emits the source's own chain.
fn find_value(flat: &str) -> Option<(&str, &str, &str, bool)> {
    let mut found = None;
    for (prefix, copied) in [
        (".iter().copied().find(|&", true),
        (".iter().copied().find(|", true),
        (".iter().find(|&", false),
        (".iter().find(|", false),
    ] {
        if let Some(at) = flat.find(prefix) {
            found = Some((at, prefix, copied));
            break;
        }
    }
    let (at, prefix, copied) = found?;
    let base = flat[..at].trim();
    let rest = &flat[at + prefix.len()..];
    let rest = rest.strip_suffix(')')?;
    let (item, condition) = rest.split_once("| ")?;
    let item = item.trim_start_matches('&');
    let name = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            && !text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
    };
    if !(name(base) && name(item)) {
        return None;
    }
    Some((base, item, condition, !copied))
}

/// `values.iter().copied().filter(|x| *x > 0).collect::<Vec<i64>>()` ->
/// "keeps the `values` when `x > 0`". A closure dereference (`*x`) is the
/// reference artifact, not part of the predicate.
fn slice_transform(name: &str, flat: &str) -> Option<String> {
    let filter_at = flat.find(".filter(");
    if let Some(at) = filter_at {
        let base = simple_base(&flat[..at])?;
        let open = at + ".filter".len();
        let close = paren_close(flat, open)?;
        let (param, predicate) = closure_text(&flat[open + 1..close])?;
        let mut after = flat[close + 1..].trim();
        let mut map = None;
        if after.starts_with(".map(") {
            let mopen = close + 1 + ".map".len();
            let mclose = paren_close(flat, mopen)?;
            let (map_param, value) = closure_text(&flat[mopen + 1..mclose])?;
            if map_param != param {
                return None;
            }
            map = Some((map_param, value));
            after = flat[mclose + 1..].trim();
        }
        // A copy form after the filter: `.filter(…).cloned().collect()` states
        // the clone; `.filter(…).cloned()` before a reduction does not re-read.
        let mut cloned = false;
        if let Some(rest) = after.strip_prefix(".cloned()")
            && collect_tail(rest.trim())
        {
            cloned = true;
            after = rest.trim();
        }
        // A filter and a join: the collect owns the elements and the join
        // consumes them; the copy form is the adapter's, not the sentence's.
        if let Some(separator) = join_tail(after) {
            return Some(match &map {
                Some((_, value)) => rheo_reason::adapter::filter_map_join_sentence(
                    name, base, &param, &predicate, value, separator,
                ),
                None => rheo_reason::adapter::filter_join_sentence(
                    name, base, &param, &predicate, separator,
                ),
            });
        }
        // Only the collected predicate filter states a copy form it can write
        // back; a reduction or a threshold keeps its own law.
        if cloned && (map.is_some() || comparison(&predicate).is_some()) {
            return None;
        }
        // A reduction is the whole mechanism: `.filter(...).sum()` is a
        // filter *and* a reduction, never the threshold clause alone. The
        // closure's `*x` is the reference artifact, not part of the predicate.
        if let Some(noun) = reduce_noun(after) {
            let predicate = predicate
                .strip_prefix(&format!("*{param}"))
                .map(|rest| format!("{param}{rest}"))
                .unwrap_or_else(|| predicate.clone());
            return Some(match map {
                Some((param, value)) => rheo_reason::adapter::filter_map_reduce_sentence(
                    name, base, &param, &predicate, &value, noun,
                ),
                None => rheo_reason::adapter::filter_reduce_sentence(
                    name, base, &param, &predicate, noun,
                ),
            });
        }
        // A deref closure (`|x| *x > 0`) is the threshold clause; a
        // by-value binding (`|&x| x > 0`) is the predicate clause. The
        // sentence must carry the form the emitter will spell.
        if map.is_none()
            && !param.starts_with('&')
            && let Some((subject, operator, object)) = comparison(&predicate)
        {
            return Some(rheo_reason::adapter::threshold_sentence(
                name, base, subject, operator, object,
            ));
        }
        if !collect_tail(after) {
            return None;
        }
        // The chain's copy form is the source's: `.iter().copied().filter(…)`
        // is stated, not derived from the element type; `.cloned()` after the
        // filter is the owned-element form.
        let copy = if cloned {
            "cloned"
        } else if flat[..at].contains(".copied()") {
            "copied"
        } else {
            ""
        };
        return Some(match map {
            Some((param, value)) => {
                rheo_reason::adapter::composition_sentence(name, base, &predicate, &param, &value)
            }
            None => rheo_reason::adapter::filter_sentence_of(name, base, &param, &predicate, copy),
        });
    }
    let at = flat.find(".map(")?;
    let base = simple_base(&flat[..at])?;
    let open = at + ".map".len();
    let close = paren_close(flat, open)?;
    let (param, value) = closure_text(&flat[open + 1..close])?;
    let after = flat[close + 1..].trim();
    // A map, a collect, then a join is the render sentence.
    if let Some(separator) = join_tail(after) {
        return Some(rheo_reason::adapter::render_sentence(
            name,
            std::slice::from_ref(&param),
            base,
            &value,
            separator,
        ));
    }
    // A map and a reduction of the mapped set: `xs.iter().map(|x| f).sum()`
    // is the sum of `f` over `xs`, not a quoted chain.
    if let Some(noun) = reduce_noun(after) {
        return Some(rheo_reason::adapter::map_reduce_sentence(
            name, base, &param, &value, noun,
        ));
    }
    if !collect_tail(after) {
        return None;
    }
    Some(rheo_reason::adapter::map_sentence(
        name, base, &param, &value,
    ))
}

/// `xs.iter().any(|x| *x > 0)` / `.all(…)`: a collection quantifier.
/// The receiver is a slice, the closure is the sentence's own parameter and
/// condition, and a trailing call is not this row.
/// The digit count: `n.unsigned_abs().checked_ilog10().unwrap_or(0) as i64 + 1`.
/// The source is read back to the neutral sentence; the request row owns the
/// spelling.
fn digit_count_value(name: &str, flat: &str) -> Option<String> {
    let base = flat.strip_suffix(" + 1")?;
    let base = base.strip_suffix(" as i64").unwrap_or(base);
    let value = base
        .strip_suffix(".unsigned_abs().checked_ilog10().unwrap_or(0)")
        .or_else(|| base.strip_suffix(".checked_ilog10().unwrap_or(0)"))?;
    if value.is_empty() || value.chars().any(|ch| !(ch.is_alphanumeric() || ch == '_')) {
        return None;
    }
    Some(format!("`{name}` returns how many digits `{value}` has"))
}

fn quantifier_value(name: &str, flat: &str) -> Option<String> {
    for (cue, any) in [
        (".iter().any(", true),
        (".iter().all(", false),
        (".any(", true),
        (".all(", false),
    ] {
        let Some(at) = flat.find(cue) else {
            continue;
        };
        let base = simple_base(&flat[..at])?;
        let open = at + cue.len() - 1;
        let close = paren_close(flat, open)?;
        if !flat[close + 1..].trim().is_empty() {
            continue;
        }
        let inner = flat[open + 1..close].trim();
        let rest = inner.strip_prefix('|')?;
        let end = rest.find('|')?;
        let param = rest[..end].trim();
        if param.is_empty() || param.contains(',') {
            continue;
        }
        let condition = rheo_reason::adapter::flatten(rest[end + 1..].trim());
        return Some(rheo_reason::adapter::quantify_sentence(
            name, any, param, base, &condition,
        ));
    }
    None
}

/// `parts.join(", ")`: a collection joined by the separator its source states.
fn join_value(name: &str, flat: &str) -> Option<String> {
    // A `.join` is a collection join only in a render read-back; `Path::join`
    // in arbitrary source is a method call on a path, and the sentence carries
    // no type to tell them apart.
    if !render_read() {
        return None;
    }
    let (base, separator) = flat.rsplit_once(".join(")?;
    let separator = separator.strip_suffix(')')?.trim();
    let base = simple_base(base)?;
    if separator.is_empty() {
        return None;
    }
    Some(rheo_reason::adapter::join_sentence(name, base, separator))
}

/// `x > 0` as (subject, operator, object) when it is one comparison of a
/// name against a literal or a name.
fn comparison(predicate: &str) -> Option<(&str, &str, &str)> {
    let tokens: Vec<&str> = predicate.split_whitespace().collect();
    let [subject, operator, object] = tokens.as_slice() else {
        return None;
    };
    if !matches!(*operator, "<" | "<=" | ">" | ">=" | "==" | "!=") {
        return None;
    }
    let name = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            && !text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
    };
    let literal = |text: &str| {
        !text.is_empty()
            && (text.parse::<i64>().is_ok() || text.starts_with('"') || text.starts_with('\''))
    };
    (name(subject) && (literal(object) || name(object))).then_some((subject, operator, object))
}

/// A reduction tail of a transform: `.sum()` / `.max().unwrap_or(0)`.
fn reduce_noun(text: &str) -> Option<&'static str> {
    let text = text.trim();
    [
        (".sum()", "sum"),
        (".product()", "product"),
        (".count()", "count"),
        (".max().unwrap_or(0)", "largest"),
        (".min().unwrap_or(0)", "smallest"),
        (".max()", "largest"),
        (".min()", "smallest"),
    ]
    .into_iter()
    .find_map(|(suffix, noun)| (text == suffix).then_some(noun))
}

/// The receiver of a transform, without an `iter().copied()` adapter. The
/// receiver may be a call chain of its own (`text.split(',')`): a collection
/// is an expression, not only a name. A filter or map inside it is a
/// composition with its own law, so it is not a base here.
fn simple_base(text: &str) -> Option<&str> {
    let base = text.trim();
    let base = base
        .strip_suffix(".iter().copied()")
        .or_else(|| base.strip_suffix(".iter()"))
        .unwrap_or(base);
    let name_only = !base.is_empty()
        && base
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    if name_only {
        return Some(base);
    }
    // A call-chain receiver is a render shape: the writer emitted it, so the
    // certificate may read it back; arbitrary source keeps it uninterpreted.
    let allowed = |ch: char| {
        ch.is_ascii_alphanumeric()
            || matches!(ch, '_' | '(' | ')' | ',' | '\'' | '"' | '.' | ':' | ' ')
    };
    (render_read()
        && !base.is_empty()
        && !base.contains(".filter(")
        && !base.contains(".map(")
        && base.chars().all(allowed))
    .then_some(base)
}

/// The index of the `)` matching the `(` at `open`.
fn paren_close(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = open;
    let bytes = text.as_bytes();
    while index < bytes.len() {
        match bytes[index] {
            b'"' | b'\'' => {
                let quote = bytes[index];
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index += 2;
                        continue;
                    }
                    if bytes[index] == quote {
                        break;
                    }
                    index += 1;
                }
            }
            b'(' => depth += 1,
            b')' => {
                depth = depth.saturating_sub(1);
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

/// `|x| *x > 0` -> (`x`, `x > 0`).
fn closure_text(text: &str) -> Option<(String, String)> {
    let text = text.trim().strip_prefix('|')?;
    let end = text.find('|')?;
    let param = text[..end].trim();
    if param.is_empty() || param.contains(',') {
        return None;
    }
    let body = text[end + 1..].trim();
    let body = body
        .strip_prefix(&format!("*{param}"))
        .map(|rest| format!("{param}{rest}"))
        .unwrap_or_else(|| body.to_string());
    Some((param.to_string(), flat(&body)))
}

/// `.collect::<Vec<_>>().join(sep)`: the separator of a render.
fn join_tail(after: &str) -> Option<&str> {
    let rest = after.strip_prefix(".collect")?;
    let open = rest.find('(')?;
    let close = open + rest[open..].find(')')?;
    let tail = rest[close + 1..].trim();
    tail.strip_prefix(".join(")?
        .strip_suffix(')')
        .map(str::trim)
}

fn collect_tail(after: &str) -> bool {
    after.is_empty() || after.starts_with(".collect(") || after.starts_with(".collect::<")
}

/// A comparison or boolean operator at the top level: a proposition. An
/// operator nested in a call argument is part of a value expression.
fn top_level_proposition(flat: &str) -> bool {
    let bytes = flat.as_bytes();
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
                // Operators are ASCII; a byte offset inside a multibyte
                // character is not a boundary and cannot start one.
                if flat.is_char_boundary(index) {
                    for op in ["||", "&&", "==", "!=", "<=", ">=", " < ", " > "] {
                        if flat[index..].starts_with(op) {
                            return true;
                        }
                    }
                }
            }
            _ => {}
        }
        index += 1;
    }
    false
}

/// A body that is one expression: an atom (`true`, `"edit"`, `None`,
/// `Intent::Query`), a struct literal, or any verbatim expression the specific
/// laws did not name. It is quoted, never interpreted. A control keyword, a
/// top-level `;`, a boolean operator, or a comparison refuses, so a
/// proposition is not restated as a value.
fn bare_expression(name: &str, body: &str) -> Option<String> {
    // A `;` terminates the statement: the expression is a step, not a value.
    let terminated = body.trim_end().ends_with(';');
    let flat = rheo_reason::adapter::flatten(body);
    let flat = flat.trim().trim_end_matches(';').trim();
    if flat.is_empty()
        || flat.contains(';')
        || [
            "if ", "match ", "for ", "while ", "loop ", "let ", "return ", "{",
        ]
        .iter()
        .any(|cue| flat.starts_with(cue))
        // A block expression is a statement, not a bare value: the
        // restatement path keeps its terminator.
        || rheo_reason::adapter::expression_block(flat)
        || top_level_proposition(flat)
    {
        return None;
    }
    let mut depth = 0i32;
    for ch in flat.chars() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return None;
        }
        if depth > 2 {
            return None;
        }
    }
    if depth != 0 {
        return None;
    }
    let token = flat.split_whitespace().count();
    let quoted = flat.len() >= 2
        && ((flat.starts_with('"') && flat.ends_with('"'))
            || (flat.starts_with('\'') && flat.ends_with('\'')))
        && !flat[1..flat.len() - 1].contains(['"', '\'']);
    if !quoted && token > 1 && !flat.ends_with(')') && !flat.ends_with(']') && !flat.ends_with('}')
    {
        return None;
    }
    Some(if terminated {
        format!("`{name}` then `{flat}`.")
    } else {
        format!("`{name}` returns `{flat}`.")
    })
}

/// A chain of conditionals: a plain `if/else` is a one-arm chain;
/// `if a { x } else if b { y } else { z }` adds arms. Every arm may run
/// statements before its value, so the clause is
/// "returns x when a after s; …; otherwise z after t".
fn if_chain(name: &str, body: &str) -> Option<Result<String, String>> {
    match if_chain_clause(body)? {
        Ok(clause) => Some(Ok(format!("`{name}` {clause}."))),
        Err(reason) => Some(Err(reason)),
    }
}

/// One arm of a chain.
struct ChainArm {
    condition: String,
    /// A value expression, or a `then …`/`otherwise …` clause when
    /// `statements` is true.
    value: String,
    /// Statements that run before the value.
    leading: Vec<String>,
    terminated: bool,
    statements: bool,
    /// The arm is a run of two or more statements. The flat chain form has
    /// one clause per arm, so a run is a block: the writer brackets it.
    multi: bool,
}

impl ChainArm {
    /// A statement arm: a terminated run, or a block expression in statement
    /// position (`unsafe { … }`, whose value is `()`).
    fn is_statement(&self) -> bool {
        self.statements
            || (self.leading.is_empty()
                && (self.terminated || self.value.trim_start().starts_with("unsafe {")))
    }
}

/// One arm block. A value may carry statements before it (`after`); a
/// terminated run of plain statements is one `then`/`otherwise` chain.
fn chain_arm(condition: String, block: &str, otherwise: bool) -> Option<ChainArm> {
    let terminated = block.trim_end().ends_with(';');
    if let Ok((mut value, leading)) = outcome_parts(block) {
        // A terminated block statement (`unsafe { … };`) keeps its own
        // terminator; the writer omits one for a block statement.
        if terminated && rheo_reason::adapter::block_statement(&value) {
            value.push(';');
        }
        return Some(ChainArm {
            condition,
            value,
            leading,
            terminated,
            statements: false,
            multi: false,
        });
    }
    let steps = steps(block).ok()?;
    // A run of statements is one bracket, `; `-separated: a comma join would
    // put two `then` clauses in one arm, and the projector reads the arm as a
    // single statement whose text still carries backticks.
    let value = if steps.len() > 1 {
        format!(
            "[{}]",
            steps
                .iter()
                .map(|step| format!("then `{step}`"))
                .collect::<Vec<_>>()
                .join("; ")
        )
    } else if otherwise {
        otherwise_chain(&steps)
    } else {
        then_chain(&steps)
    };
    Some(ChainArm {
        condition,
        value,
        leading: Vec::new(),
        terminated: true,
        statements: true,
        multi: steps.len() > 1,
    })
}

/// The chain clause without the function name, for a sequence tail.
pub(crate) fn if_chain_clause(body: &str) -> Option<Result<String, String>> {
    let body = body.trim();
    let mut rest = body.strip_prefix("if ")?;
    // A chain is a value when its arms end in an expression, and a guarded
    // statement when every arm is a statement run. `if c { f(); } else { g(); }`
    // is `when c, then f; otherwise g`; `if c { 1 } else { 2 }` is a value.
    // The chain may stop after an `else if` arm when every arm is a statement.
    let mut arms: Vec<ChainArm> = Vec::new();
    loop {
        let open = rest.find('{')?;
        let condition = flat(&rest[..open]);
        let close = matching(rest, open).ok()?;
        arms.push(chain_arm(condition, &rest[open + 1..close], false)?);
        rest = rest[close + 1..].trim_start();
        if let Some(next) = rest.strip_prefix("else if ") {
            rest = next;
            continue;
        }
        let otherwise = if let Some(next) = rest.strip_prefix("else ") {
            let open = next.find('{')?;
            let close = matching(next, open).ok()?;
            if !next[close + 1..].trim().is_empty() {
                // Steps after the else are the body's tail: the block law
                // composes the guard with them.
                return None;
            }
            Some(chain_arm(String::new(), &next[open + 1..close], true)?)
        } else {
            // A chain with no `otherwise` is a statement chain; a value chain
            // needs its default, and the value laws own a missing one. Steps
            // after the last arm are a tail, not part of the chain.
            if !rest.is_empty() {
                return None;
            }
            None
        };
        // An arm that is a run of statements is a block, not one clause: the
        // flat form would put two `then`s inside one arm. A statement chain
        // brackets it; a value chain cannot state it.
        if arms.iter().all(ChainArm::is_statement)
            && otherwise.as_ref().is_none_or(ChainArm::is_statement)
        {
            let step = |arm: &ChainArm| {
                // A bracketed arm needs no comma: `when c [ … ]`.
                if arm.value.starts_with('[') {
                    format!("when `{}` {}", arm.condition, arm.value)
                } else if arm.statements {
                    format!("when `{}`, {}", arm.condition, arm.value)
                } else {
                    format!("when `{}`, then `{}`", arm.condition, arm.value)
                }
            };
            let Some(otherwise) = &otherwise else {
                // A chain with no default is right-nested: the else branch is
                // itself a guarded statement. Without the nesting a run of
                // `when` clauses would read as independent guards.
                let mut clause = step(&arms[0]);
                for arm in &arms[1..] {
                    clause.push_str(&format!("; otherwise [{}]", step(arm)));
                }
                return Some(Ok(clause));
            };
            let mut parts: Vec<String> = arms.iter().map(step).collect();
            parts.push(if otherwise.multi {
                // A run of statements is one bracketed block.
                format!("otherwise {}", otherwise.value)
            } else if otherwise.statements {
                otherwise.value.clone()
            } else {
                format!("otherwise `{}`", otherwise.value)
            });
            return Some(Ok(parts.join("; ")));
        }
        // A value chain: every arm is one expression, with statements before
        // it written as `after`. A multi-statement arm is a block, not a
        // value, so a value chain cannot carry one.
        if arms.iter().any(|arm| arm.multi) || otherwise.as_ref().is_some_and(|arm| arm.multi) {
            return None;
        }
        let otherwise = otherwise?;
        if arms.iter().any(|arm| arm.statements) || otherwise.statements {
            return None;
        }
        let mut clause = String::new();
        for arm in &arms {
            let arm = if arm.leading.is_empty() {
                format!(
                    "returns {} when {}",
                    rheo_reason::adapter::fence(&arm.value),
                    rheo_reason::adapter::fence(&arm.condition)
                )
            } else {
                format!(
                    "returns {} when {} after {}",
                    rheo_reason::adapter::fence(&arm.value),
                    rheo_reason::adapter::fence(&arm.condition),
                    rheo_reason::adapter::fence(&join_leading(&arm.leading))
                )
            };
            clause.push_str(&format!("{arm}; "));
        }
        let otherwise = if otherwise.leading.is_empty() {
            format!(
                "otherwise {}",
                rheo_reason::adapter::fence(&otherwise.value)
            )
        } else {
            format!(
                "otherwise {} after {}",
                rheo_reason::adapter::fence(&otherwise.value),
                rheo_reason::adapter::fence(&join_leading(&otherwise.leading))
            )
        };
        return Some(Ok(format!("{clause}{otherwise}")));
    }
}

/// A run of statements as the `after` span. A control block ends its own
/// statement, so no `;` follows it; an expression block keeps its own `;`.
fn join_leading(leading: &[String]) -> String {
    let mut out = String::new();
    for (at, statement) in leading.iter().enumerate() {
        if at > 0 {
            let previous = leading[at - 1].trim();
            if rheo_reason::adapter::block_statement(previous)
                && !rheo_reason::adapter::expression_block(previous)
            {
                out.push(' ');
            } else {
                out.push_str("; ");
            }
        }
        out.push_str(statement.trim());
    }
    out
}

/// A conditional's two outcomes and the steps leading each, plus whether the
/// source is a bare guard with a tail.
type IfElseParts = (String, String, Option<String>, String, Option<String>, bool);

fn if_else(body: &str) -> Result<IfElseParts, String> {
    let rest = body.strip_prefix("if ").ok_or("not a single conditional")?;
    let open = crate::reader_seq::block_open(rest).ok_or("no then block")?;
    let condition = rest[..open]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let close = matching(rest, open)?;
    let after = rest[close + 1..].trim_start();
    if !after.starts_with("else") {
        // Early return: `if <cond> { return <A>; } <B>`.
        let returned = rest[open + 1..close]
            .trim()
            .strip_prefix("return ")
            .ok_or("no else")?
            .trim()
            .trim_end_matches(';')
            .trim();
        if returned.is_empty() || returned.contains(';') || returned.contains(['{', '}']) {
            return Err("not one early return".to_string());
        }
        let otherwise = after.trim();
        if otherwise.is_empty() || otherwise.contains(';') || otherwise.contains(['{', '}']) {
            return Err("trailing steps after the early return".to_string());
        }
        return Ok((
            condition,
            rheo_reason::adapter::flatten(returned),
            None,
            rheo_reason::adapter::flatten(otherwise),
            None,
            // The source is a guard with a tail: `if c { return a } b`.
            true,
        ));
    }
    let (then, then_leading) = outcome_parts(&rest[open + 1..close])?;
    let after = after.strip_prefix("else").ok_or("no else")?.trim_start();
    let open = after.find('{').ok_or("no else block")?;
    if !after[..open].trim().is_empty() {
        return Err("else-if or a label is not the shape".to_string());
    }
    let close = matching(after, open)?;
    let (otherwise, else_leading) = outcome_parts(&after[open + 1..close])?;
    if !after[close + 1..].trim().is_empty() {
        return Err("trailing steps".to_string());
    }
    let after = (!then_leading.is_empty()).then(|| then_leading.join("; "));
    let else_after = (!else_leading.is_empty()).then(|| else_leading.join("; "));
    Ok((condition, then, after, otherwise, else_after, false))
}

/// A block statement followed by a tail: `if <c> { <steps> } [else { <steps> }]
/// <tail>` or `for <p> in <xs> { <steps> } <tail>`. Each body is a flat list of
/// verbatim statements; a nested block, binding, or `else if` refuses.
fn block_then_tail(name: &str, prefix: &str, body: &str) -> Result<Option<String>, String> {
    let body = body.trim();
    let (head, tail, composed) = if let Some(rest) = body.strip_prefix("if ") {
        let open = crate::reader_seq::block_open(rest).ok_or("no conditional block")?;
        let condition = flat(&rest[..open]);
        let close = matching(rest, open)?;
        let then_composed = steps(&rest[open + 1..close]).is_err();
        let then = block_clause(name, &rest[open + 1..close])?;
        let after = rest[close + 1..].trim_start();
        // The chain continues (`else if c { … }`). The remainder is the same
        // law's clause list, so the whole chain states as one: the first arm,
        // the `else when` cue, and the remainder — which carries the body's
        // tail through the same laws.
        if let Some(chain) = after.strip_prefix("else if ") {
            // The first arm is a statement block: a run joins with `; ` inside
            // one bracket, never with a comma.
            let arm_text = explain_body(name, &rest[open + 1..close])?;
            let arm = strip_lead(name, &arm_text)?
                .trim_end_matches('.')
                .to_string();
            let inner_text = explain_body(name, &format!("if {chain}"))?;
            let inner = strip_lead(name, &inner_text)?
                .trim_end_matches('.')
                .to_string();
            let head = format!(
                "when {} [{arm}]; else {inner}",
                rheo_reason::adapter::fence(&condition)
            );
            let binding = prefix.trim().trim_end_matches(';').trim();
            let head = if binding.is_empty() {
                head
            } else {
                format!("{binding}; {head}")
            };
            return Ok(Some(format!("`{name}` {head}.")));
        }
        if let Some(after) = after.strip_prefix("else") {
            let after = after.trim_start();
            // The else block has its own offsets; `open`/`close` belong to the
            // then block. Shadowing them sliced the then body from `rest`
            // with the else's offsets (a wrong body, and a panic inside a
            // multibyte character).
            let else_open = after.find('{').ok_or("no else block")?;
            if !after[..else_open].trim().is_empty() {
                return Err("else-if is not the shape".to_string());
            }
            let else_close = matching(after, else_open)?;
            let otherwise_composed = steps(&after[else_open + 1..else_close]).is_err();
            let otherwise = block_otherwise(name, &after[else_open + 1..else_close])?;
            let then = bracket_guard_body(then, then_composed, &rest[open + 1..close]);
            // 0175 probe: a composed arm at the `if/else` site (where `add`'s
            // arm is built) is a block; the bracket states its extent.
            let then = if !then.starts_with('[')
                && then_composed
                && then.starts_with("binds ")
                && rheo_reason::adapter::split_outside_fences(&then, "; ").is_some()
            {
                format!("[{then}]")
            } else {
                then
            };
            (
                // A bracketed arm needs no comma: `when c [ … ]`.
                match then.strip_prefix('[') {
                    Some(_) => format!(
                        "when {} {then}; {otherwise}",
                        rheo_reason::adapter::fence(&condition)
                    ),
                    None => format!(
                        "when {}, {then}; {otherwise}",
                        rheo_reason::adapter::fence(&condition)
                    ),
                },
                after[else_close + 1..].trim().to_string(),
                then_composed || otherwise_composed,
            )
        } else {
            let then = bracket_guard_body(then, then_composed, &rest[open + 1..close]);
            (
                match then.strip_prefix('[') {
                    Some(_) => {
                        format!("when {} {then}", rheo_reason::adapter::fence(&condition))
                    }
                    None => format!("when {}, {then}", rheo_reason::adapter::fence(&condition)),
                },
                after.trim().to_string(),
                then_composed,
            )
        }
    } else if let Some(rest) = body.strip_prefix("for ") {
        let in_at = rest.find(" in ").ok_or("a for loop needs ` in `")?;
        let pattern = flat(&rest[..in_at]);
        let iter_and = &rest[in_at + " in ".len()..];
        // A `{` inside the iterator's own string (`format!("n{mid}")`) is data:
        // the body opens at the first brace outside a string.
        let open = crate::reader_seq::block_open(iter_and).ok_or("no loop body")?;
        let iter = flat(&iter_and[..open]);
        let close = matching(iter_and, open)?;
        let inner = &iter_and[open + 1..close];
        // A control block after another clause is not a flat loop body: this
        // law cannot state its scope, so the clause composer writes the
        // bracketed form.
        if split_top(inner, ';').iter().skip(1).any(|statement| {
            ["if ", "for ", "while ", "match ", "loop "]
                .iter()
                .any(|cue| statement.trim_start().starts_with(cue))
        }) {
            return Ok(None);
        }
        let then_composed = steps(inner).is_err();
        let then = block_clause(name, inner)?;
        let tail = iter_and[close + 1..].trim().to_string();
        // A loop body is a statement position: its value is the step `then X`,
        // and a step that is not an append is bracketed so the loop survives
        // the projection. Reading the value as the function's answer would
        // drop the loop.
        let head = if let Some(value) = then.strip_prefix("returns ") {
            let clause = statement_position(format!("returns {value}"));
            format!("for each `{pattern}` in `{iter}` [{clause}]")
        } else {
            // A loop body is bracketed when it is itself a clause form (a
            // nested loop or guard) or a composed run: a flat
            // `for each … , a; b` has no delimiter between the loop's scope
            // and the clause run.
            let clause_form = ["for each ", "while ", "loop ", "when "]
                .iter()
                .any(|cue| then.starts_with(cue));
            // An empty body after a binding needs the bracket (the prefix and
            // the loop are two clauses); a bare `for … {}` keeps the comma
            // form, whose `does nothing` is the projector's unit clause.
            let empty_body = then == "does nothing";
            let bracketed = clause_form
                || (tail.is_empty() && then_composed && (!empty_body || !prefix.trim().is_empty()))
                || rheo_reason::adapter::split_outside_fences(&then, "; ").is_some();
            // A bracket is a statement block: its last clause is a step, so a
            // `returns` from a value law would emit `return …`.
            let then = if bracketed {
                format!("[{}]", statement_step(&then))
            } else {
                then
            };
            // The comma stays: the writer parses `for each … , [clause]`
            // (measured: dropping it costs 2 differs, 2 lossy, 4 inconclusive).
            format!("for each `{pattern}` in `{iter}`, {then}")
        };
        (head, tail, then_composed)
    } else {
        return Ok(None);
    };
    if tail.is_empty() {
        // The block is the whole body. The statements before it are not
        // dropped: `let a = 1; for … { … }` is a binding and a loop, and the
        // loop's own sentence would otherwise swallow the binding. Only a
        // branch that needed composition (bindings/statements) is a complete
        // description; a bare `if { … }` with no else is not, and keeps
        // refusing.
        if !composed {
            return Ok(None);
        }
        let binding = prefix.trim().trim_end_matches(';').trim();
        return Ok(Some(if binding.is_empty() {
            format!("`{name}` {head}.")
        } else {
            format!("`{name}` {binding}; {head}.")
        }));
    }
    explain_with_tail(name, prefix, head, &tail).map(Some)
}

/// A `{` at bracket depth zero: a block or a statement-level struct literal.
/// A brace inside a call (`Err(X { .. })`, `json!({ .. })`) is data.
fn top_brace(text: &str) -> bool {
    let mask = rheo_reason::adapter::code_mask(text);
    let mut depth = 0usize;
    for (at, ch) in text.char_indices() {
        if !mask.get(at).copied().unwrap_or(true) {
            continue;
        }
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '{' => {
                if depth == 0 {
                    return true;
                }
                depth += 1;
            }
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    false
}

/// A block body as a flat list of verbatim statements. A trailing segment
/// without `;` is a value, not a step: a macro token tree's brace is data only
/// in a real statement (`println!(json!({ … }));`), never in the tail value.
fn steps(text: &str) -> Result<Vec<String>, String> {
    let segments = split_top(text, ';');
    let mut out = Vec::new();
    for statement in &segments {
        let statement = statement.trim();
        if statement.is_empty() {
            continue;
        }
        // A statement is a statement by its head and by a brace at bracket
        // depth zero, not by any brace: `return Err(SpecError::InvalidInterval
        // { lo, hi })` carries a struct literal inside a call, which is data;
        // `return if c { … }` opens a block at depth zero, which the flat step
        // cannot state.
        let block = top_brace(statement)
            || statement.starts_with('{')
            || statement.starts_with("unsafe {")
            || ["if ", "for ", "while ", "match ", "loop ", "let "]
                .iter()
                .any(|cue| statement.starts_with(cue))
            || crate::reader_seq::labelled_control(statement);
        if block {
            return Err("a nested block or binding is not the shape".to_string());
        }
        out.push(flat(statement));
    }
    if out.is_empty() {
        return Err("an empty block is not the shape".to_string());
    }
    Ok(out)
}

/// A block body as a clause: flat statements are `then …`; anything else is
/// itself a body, explained by the same laws.
fn block_clause(name: &str, text: &str) -> Result<String, String> {
    if let Ok(steps) = steps(text) {
        return Ok(then_chain(&steps));
    }
    // A block whose last statement is not `;`-terminated ends in a value:
    // `then X` is `returns X`, or the writer appends a semicolon and the
    // block's value becomes a statement. A bare block arm is the exception:
    // `{ a(); b() }` is a statement, not a value.
    let value_tail = !text.trim_end().ends_with(';') && !text.trim().starts_with('{');
    let text = explain_body(name, text)?;
    let clause = strip_lead(name, &text)?.trim_end_matches('.').to_string();
    // A branch that is itself a conditional would nest "when"/"otherwise"
    // without a delimiter; refuse rather than emit an ambiguous sentence.
    // A clause may also *begin* with the cue: `when x [then y]`.
    if clause.starts_with("when ")
        || clause.starts_with("otherwise ")
        || clause.contains(" when ")
        || clause.contains(" otherwise ")
    {
        return Err("a nested control branch is not the shape".to_string());
    }
    Ok(if value_tail {
        final_value(clause)
    } else {
        clause
    })
}

/// The byte offset of the last `; ` at bracket depth zero and outside a code
/// span. The scan is over ASCII syntax; `;` is one byte.
fn last_clause_separator(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut fence = false;
    let mut last = None;
    for (at, byte) in bytes.iter().enumerate() {
        match byte {
            b'`' => fence = !fence,
            b'(' | b'[' | b'{' if !fence => depth += 1,
            b')' | b']' | b'}' if !fence => depth -= 1,
            b';' if !fence && depth == 0 && bytes.get(at + 1) == Some(&b' ') => last = Some(at),
            _ => {}
        }
    }
    last
}

/// The last clause of an arm block is the value: `then X` becomes `returns X`.
/// The split is at a *top-level* `; `: a separator inside a bracket or a code
/// span belongs to its clause, and splicing there turned a loop body's step
/// into a return (`for each … [binds loc; returns push_str]`).
fn final_value(clause: String) -> String {
    if let Some(at) = last_clause_separator(&clause) {
        let (head, last) = clause.split_at(at);
        let last = last.trim_start_matches("; ");
        if let Some(value) = last.strip_prefix("then ") {
            return format!("{head}; returns {value}");
        }
    }
    clause
        .strip_prefix("then ")
        .map(|value| format!("returns {value}"))
        .unwrap_or(clause)
}

/// A value in statement position is a statement: the final `returns X` clause
/// becomes `then X`. A guarded value is a chain of its own and is left alone.
fn statement_position(clause: String) -> String {
    let cue = "returns ";
    let convert = |head: &str, value: &str| {
        if value.contains(" when ") {
            None
        } else if head.is_empty() {
            Some(format!("then {value}"))
        } else {
            Some(format!("{head}; then {value}"))
        }
    };
    if let Some((head, tail)) = clause.rsplit_once("; ")
        && let Some(tail) = tail.strip_prefix(cue)
        && let Some(made) = convert(head, tail)
    {
        return made;
    }
    if let Some(value) = clause.strip_prefix(cue)
        && let Some(made) = convert("", value)
    {
        return made;
    }
    clause
}

fn then_chain(steps: &[String]) -> String {
    steps
        .iter()
        .map(|step| format!("then `{step}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A clause sequence in a statement position: its last clause is `then`, not
/// `returns`, because the block discards its value.
fn statement_step(clause: &str) -> String {
    match clause.rsplit_once("; returns ") {
        Some((head, tail)) => format!("{head}; then {tail}"),
        None => match clause.strip_prefix("returns ") {
            Some(tail) => format!("then {tail}"),
            None => clause.to_string(),
        },
    }
}

fn block_otherwise(name: &str, text: &str) -> Result<String, String> {
    if let Ok(steps) = steps(text) {
        // A run of more than one step is one else arm, not a chain of them:
        // `otherwise a, otherwise b` puts `b` in no else at all.
        if steps.len() > 1 {
            let clauses: Vec<String> = steps.iter().map(|step| format!("then `{step}`")).collect();
            return Ok(format!("otherwise [{}]", clauses.join("; ")));
        }
        return Ok(otherwise_chain(&steps));
    }
    let clause = block_clause(name, text)?;
    // A composed else body with more than one clause is bracketed: spliced
    // flat after `otherwise `, only its first clause stays in the else.
    if clause.contains("; ") || clause.contains(" returns ") {
        return Ok(format!("otherwise [{clause}]"));
    }
    Ok(format!("otherwise {clause}"))
}

fn otherwise_chain(steps: &[String]) -> String {
    steps
        .iter()
        .map(|step| format!("otherwise `{step}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The guarded or iterated steps, then the trailing statements; the last
/// statement is the returned expression.
fn explain_with_tail(name: &str, prefix: &str, head: String, tail: &str) -> Result<String, String> {
    // The tail is itself a body: statements, bindings, or a second block.
    let tail_text = explain_body(name, tail)?;
    let tail_clause = strip_lead(name, &tail_text)?
        .trim_end_matches('.')
        .to_string();
    // A quoted tail is the function's value; a plain statement tail keeps
    // its own law.
    let tail_clause = if tail_clause.starts_with("then ```") {
        format!("returns {}", tail_clause.trim_start_matches("then "))
    } else {
        tail_clause
    };
    let mut clauses = Vec::new();
    let binding = prefix.trim().trim_end_matches(';').trim();
    if !binding.is_empty() {
        clauses.push(binding.to_string());
    }
    clauses.push(head);
    clauses.push(tail_clause);
    Ok(format!("`{name}` {}.", clauses.join("; ")))
}

/// A brace in code, not in a string or a comment: `format!("{}")` is data.
fn has_code_brace(text: &str) -> bool {
    let mask = rheo_reason::adapter::code_mask(text);
    text.bytes()
        .enumerate()
        .any(|(at, byte)| matches!(byte, b'{' | b'}') && mask[at])
}

/// An arm block: the statements before the value, and the value. A binding
/// before the value is the arm's `after` clause, not a second law: the reader
/// emits `returns V when C after S`, and `if_value_block` carries `S`.
fn outcome_parts(text: &str) -> Result<(String, Vec<String>), String> {
    let text = text.trim();
    // The statement scanner decides where a statement ends: a `;` inside a
    // block is not the end, and a control block ends at its `}` even without
    // one. Splitting on `;` glued `for … { … } tail` into one part, so a tail
    // after a loop could not be stated.
    let parts = crate::reader_seq::statements(text);
    let Some((last, leading)) = parts.split_last() else {
        return Err("not one outcome expression".to_string());
    };
    // A single statement is one outcome (the old law's reading); a tail after
    // statements is a value only when the block does not end in `;`.
    if !leading.is_empty() && last.1 {
        return Err("not one outcome expression".to_string());
    }
    let leading: Vec<String> = leading.iter().map(|(part, _)| part.clone()).collect();
    let value = last.0.trim_end_matches(';').trim();
    // A nested delimiter is part of the value: a struct literal, a call with
    // an `unsafe { … }`, a closure. A bare block or a control expression is
    // not an arm value and keeps refusing.
    if value.is_empty() || !single_value(value) {
        return Err("not one outcome expression".to_string());
    }
    if value.starts_with('{')
        || ["if ", "match ", "for ", "while ", "loop "]
            .iter()
            .any(|cue| value.starts_with(cue))
    {
        return Err("nested block".to_string());
    }
    Ok((rheo_reason::adapter::flatten(value), leading))
}

fn outcome(text: &str) -> Result<String, String> {
    let text = text.trim();
    if has_code_brace(text) {
        return Err("nested block".to_string());
    }
    let text = text.strip_prefix("return ").unwrap_or(text).trim();
    let text = text.trim_end_matches(';').trim();
    if text.contains(';') || text.is_empty() {
        return Err("not one outcome expression".to_string());
    }
    Ok(rheo_reason::adapter::flatten(text))
}

/// The index of the `}` matching the `{` at `open`.
fn matching(text: &str, open: usize) -> Result<usize, String> {
    // A brace inside a string or a char literal (`"{}"`, `'{'`) is data.
    let mask = rheo_reason::adapter::code_mask(text);
    let mut depth = 0usize;
    for (offset, ch) in text[open..].char_indices() {
        if !mask[open + offset] {
            continue;
        }
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Ok(open + offset);
                }
            }
            _ => {}
        }
    }
    if std::env::var_os("RHEO_TRACE_MATCHING").is_some() {
        eprintln!(
            "matching-fail: {}",
            std::backtrace::Backtrace::force_capture()
        );
    }
    Err(format!(
        "unclosed block: {}",
        text.chars().take(70).collect::<String>()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `min_by_key` inside a statement run is a clause, not the whole
    /// body: the inverse must not treat the prefix as its collection.
    #[test]
    fn a_rsplit_with_an_escaped_separator_reads() {
        let source = "pub fn file_name(path: &str) -> &str {\n    path.rsplit(['/', '\\\\']).next().unwrap_or(\"\")\n}\n";
        let (name, body) = function_body(source).expect("both-separator body");
        assert_eq!(name, "file_name");
        assert!(body.contains("rsplit"), "{body}");
    }

    #[test]
    fn a_min_by_key_inside_a_statement_run_is_not_the_whole_body() {
        let body = "if xs.is_empty() {\n        return None;\n    }\n    let c: Vec<_> = xs.iter().collect();\n    if let Some((x, _)) = c.iter().min_by_key(|(_, k)| *k) {\n        return Some(*x);\n    }\n    None";
        assert!(
            argmin_body("f", body).is_none(),
            "{:?}",
            argmin_body("f", body)
        );
    }

    #[test]
    fn a_single_argmin_chain_is_the_body() {
        assert_eq!(
            argmin_body("f", "xs.iter().min_by_key(|x| *x).copied()").as_deref(),
            Some("`f` returns the `x` in `xs` with the smallest `*x` or `None`.")
        );
    }

    #[test]
    fn a_single_if_else_explains() {
        let source = "pub fn classify(prompt: &str) -> Intent {\n    if prompt.starts_with(\"compact\") {\n        Intent::Compact\n    } else {\n        Intent::Query\n    }\n}\n";
        let text = explain_function(source).expect("explain");
        assert!(text.contains("`classify`"), "{text}");
        assert!(text.contains("prompt.starts_with(\"compact\")"), "{text}");
        assert!(text.contains("Intent::Compact"), "{text}");
        assert!(text.contains("Intent::Query"), "{text}");
    }

    #[test]
    fn a_state_mutation_explains() {
        let source = "fn advance(snake: &mut Vec<(i32, i32)>, head: (i32, i32), grow: bool) {\n    snake.insert(0, head);\n    if !grow {\n        snake.pop();\n    }\n}\n";
        let text = explain_function(source).expect("advance");
        assert_eq!(
            text,
            "`advance` inserts `head` at the front of `snake`; drops the last `snake` element when `grow` is false."
        );
    }

    #[test]
    fn an_early_return_explains() {
        let text = explain_function("fn sign(x: i64) -> i64 { if x < 0 { return -1; } 1 }")
            .expect("early");
        // A guard with a tail is a statement, and the sentence says so: the
        // value-chain reading would lose the form and the writer would print
        // `if x < 0 { -1 } else { 1 }`.
        assert_eq!(text, "`sign` when `x < 0`, then `return -1`; returns `1`.");
    }

    #[test]
    fn a_multi_statement_loop_explains() {
        let text = explain_function(
            "fn stats(xs: &[i64]) -> i64 { let mut sum = 0; let mut count = 0; for x in xs { sum += x; count += 1; } sum + count }",
        )
        .expect("multi loop");
        assert!(text.contains("for each x in `xs`"), "{text}");
        // A compound place update is its own clause: the verb carries the
        // operator, so the writer re-emits the source spelling.
        assert!(text.contains("adds x to `sum`"), "{text}");
        assert!(text.contains("adds `1` to `count`"), "{text}");
        assert!(text.contains("returns `sum + count`"), "{text}");
    }

    #[test]
    fn a_comment_between_statements_is_not_code() {
        let text = explain_function("fn f(x: i64) -> i64 { check(x); // note\n let y = x + 1; y }")
            .expect("comment");
        assert!(text.contains("binds y to `x + 1`"), "{text}");
        assert!(!text.contains("note"), "{text}");
    }

    #[test]
    fn a_nested_comparison_is_a_value() {
        let text = explain_function(
            "fn page(&self, n: i64) -> Option<i64> { self.pages.iter().find(|page| page.number == n).map(|page| page.number) }",
        )
        .expect("nested comparison");
        assert!(text.contains("returns `self.pages.iter()"), "{text}");
    }

    #[test]
    fn a_control_block_in_the_middle_composes() {
        let text =
            explain_function("fn run(x: i64) -> i64 { check(x); if x > 0 { log(x); } finish(x) }")
                .expect("mid control");
        assert!(text.contains("then `check(x)`"), "{text}");
        assert!(text.contains("when `x > 0`, then `log(x)`"), "{text}");
        assert!(text.contains("returns `finish(x)`"), "{text}");
    }

    #[test]
    fn a_binding_in_the_middle_composes() {
        let text = explain_function("fn run(x: i64) -> i64 { check(x); let y = x + 1; y }")
            .expect("mid binding");
        assert!(text.contains("binds y to `x + 1`"), "{text}");
        assert!(text.contains("returns y"), "{text}");
        // A trailing `;` means the last statement is not a returned value.
        let text =
            explain_function("fn t() { let x = 1; assert_eq!(x, 1); }").expect("unit test body");
        assert!(!text.contains("returns"), "{text}");
        assert!(text.contains("then `assert_eq!(x, 1)`"), "{text}");
    }

    #[test]
    fn a_terminated_call_with_a_literal_argument_is_a_step() {
        // A call whose argument carries braces is still one terminated
        // statement: the body law must not read it as the function's value.
        let text = explain_function(
            "fn put(&mut self, ttl: u64) {\n    let at = 1 + ttl;\n    self.sessions.insert(at, Session { at });\n}",
        )
        .expect("call statement");
        assert!(text.contains("then `self.sessions.insert"), "{text}");
        assert!(!text.contains("returns"), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("test", &text).is_ok(),
            "the step sentence must project: {text}"
        );
    }

    #[test]
    fn a_lone_terminated_call_is_a_step() {
        let text = explain_function("fn record(&mut self, user: &str) { self.record(user); }")
            .expect("lone call");
        assert!(text.contains("then `self.record(user)`"), "{text}");
        assert!(!text.contains("returns"), "{text}");
    }

    #[test]
    fn an_else_if_chain_explains() {
        let text = explain_function(
            "fn wrap(value: i32, limit: i32) -> i32 { if value < 0 { limit - 1 } else if value >= limit { 0 } else { value } }",
        )
        .expect("chain");
        assert_eq!(
            text,
            "`wrap` returns `limit - 1` when `value < 0`; returns `0` when `value >= limit`; otherwise `value`."
        );
    }

    #[test]
    fn a_filter_and_a_map_explain_semantically() {
        let text = explain_function(
            "fn positives(values: &[i64]) -> Vec<i64> { values.iter().copied().filter(|x| *x > 0).collect::<Vec<i64>>() }",
        )
        .expect("filter");
        // The copied-slice element is pinned, so the sentence states the
        // threshold the projector reads, not an opaque predicate.
        assert_eq!(text, "`positives` keeps the `values` when x > 0.");
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        assert!(
            spec.effects
                .iter()
                .any(|effect| effect.kind == "filter" && effect.relation == "gt"),
            "{text}"
        );
        let text = explain_function(
            "fn doubled(values: &[i64]) -> Vec<i64> { values.iter().copied().map(|x| x * 2).collect::<Vec<i64>>() }",
        )
        .expect("map");
        assert_eq!(text, "`doubled` maps each x in `values` to `x * 2`.");
        let text = explain_function(
            "fn doubled_positives(values: &[i64]) -> Vec<i64> { values.iter().copied().filter(|x| *x > 0).map(|x| x * 2).collect::<Vec<i64>>() }",
        )
        .expect("composition");
        assert_eq!(
            text,
            "`doubled_positives` maps each x in `values` to `x * 2` when `x > 0`."
        );
    }

    #[test]
    fn an_embedded_raw_string_widens_its_span() {
        let text = explain_function("fn f() { g(r#\"a`b\"#); }").expect("embedded raw");
        assert!(text.contains("`` g(r#\"a`b\"#) ``"), "{text}");
    }

    #[test]
    fn a_raw_string_with_a_backtick_is_one_span() {
        let text = explain_function("fn help() -> &'static str { r#\"use `rheo` to ask\"# }")
            .expect("raw string");
        assert_eq!(text, "`help` returns `` r#\"use `rheo` to ask\"# ``.");
    }

    #[test]
    fn every_explained_fixture_sentence_projects() {
        let sources = [
            // A returned match value.
            "fn f(v: Value) -> u32 { match v { Value::A { x } => x, _ => 0 } }",
            // A labelled loop.
            "fn f(n: u32) -> u32 { let mut i = 0; 'outer: while i < n { i += 1; if i == 3 { continue 'outer; } } i }",
            // An uninitialized declaration.
            "fn f() -> u32 { let mut x: u32; x = 1; x }",
            // Wildcard effects.
            "fn f(c: &mut Child) { let _ = c.kill(); let _ = c.wait(); }",
            // A nested delimiter in an arm value.
            "fn f(x: u32) -> Option<u32> { if x > 0 { let y = g(x); Some(unsafe { h(y) }) } else { None } }",
        ];
        for source in sources {
            let sentence =
                explain_function(source).unwrap_or_else(|reason| panic!("{source}: {reason}"));
            assert!(
                rheo_reason::adapter::project_prose("p", &sentence).is_ok(),
                "composer/projector closure: {sentence}"
            );
        }
    }

    #[test]
    fn an_else_if_chain_without_a_default_keeps_its_chain() {
        // `if c { a(); } else if d { b(); }` has no final `else`, so the
        // sentence right-nests the else branch; the writer must keep `else if`.
        let text = explain_function("fn f(k: u32) { if k == 0 { a(); } else if k == 1 { b(); } }")
            .expect("chain without default");
        assert!(text.contains("when `k == 0`"), "{text}");
        assert!(text.contains("otherwise [when `k == 1`"), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_default_arm_may_bind_before_its_value() {
        // `if c { 0 } else { let s = …; value }` is a value chain whose
        // default carries an `after` clause.
        let text = explain_function(
            "fn f(n: u64) -> i64 { if n == 0 { 0 } else { let s = (8 - n) * 8; (n << s) as i64 >> s } }",
        )
        .expect("default with a binding");
        assert!(
            text.contains("otherwise") && text.contains(" after "),
            "{text}"
        );
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_bare_block_body_is_a_statement() {
        let text = explain_function(
            "fn f(owned: *mut ()) { { let ref_cnt = owned; let old_cnt = 1; if old_cnt != 1 { return; } release_shared(ref_cnt); } }",
        )
        .expect("bare block");
        assert!(text.contains("then `{"), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_terminated_branch_pair_is_a_guarded_statement() {
        // `if c { f(); } else { g(); }` is a statement pair, not a value pair.
        let text = explain_function(
            "fn f(ok: bool) { if ok { println!(\"a\"); } else { println!(\"b\"); } }",
        )
        .expect("unit branch");
        assert!(
            text.contains("when `ok`, then `println!(\"a\")`; otherwise `println!(\"b\")`"),
            "{text}"
        );
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
        // A value pair is unchanged.
        let value = explain_function("fn f(ok: bool) -> u32 { if ok { 1 } else { 2 } }")
            .expect("value branch");
        assert!(value.contains("returns `1` when `ok`"), "{value}");
    }

    #[test]
    fn an_else_if_chain_of_statements_is_one_chain() {
        let text = explain_function(
            "fn f(a: bool, b: bool) { if a { println!(\"a\"); } else if b { println!(\"b\"); } else { println!(\"c\"); } }",
        )
        .expect("unit else-if chain");
        assert!(text.contains("when b"), "{text}");
        assert!(text.contains("otherwise"), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_lone_flat_guard_projects() {
        let text =
            explain_function("fn f(c: bool) { if c { println!(\"a\"); } }").expect("lone guard");
        assert!(text.contains("when c"), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
        // Two independent guards stay two statements.
        let two = explain_function(
            "fn f(a: bool, b: bool) { if a { println!(\"a\"); } if b { println!(\"b\"); } }",
        )
        .expect("two guards");
        assert!(
            rheo_reason::adapter::project_prose("p", &two).is_ok(),
            "{two}"
        );
    }

    #[test]
    fn a_wildcard_binding_body_is_an_effect() {
        let text = explain_function("fn f(c: &mut Child) { let _ = c.kill(); let _ = c.wait(); }")
            .expect("wildcard effects");
        assert!(text.contains("binds _ to"), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_predicate_chain_with_constructor_values_is_an_if_value() {
        let text = explain_function(
            "fn f(x: u32) -> Option<&'static str> { if x == 0 { Some(\"zero\") } else { None } }",
        )
        .expect("predicate chain");
        assert!(
            text.contains("returns `Some(\"zero\")` when `x == 0`"),
            "{text}"
        );
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_backtick_in_a_value_chain_keeps_its_otherwise() {
        // The condition owns a char literal `'`'`; a single fence would close
        // on it and swallow the `otherwise` arm.
        let text = explain_function(
            "fn fenced(text: &str) -> String { if text.contains('`') { format!(\"`` {text} ``\") } else { format!(\"`{text}`\") } }",
        )
        .expect("backtick chain");
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        assert!(
            spec.effects
                .iter()
                .any(|effect| effect.kind == "if_default"),
            "{text}"
        );
    }

    #[test]
    fn a_pipe_inside_a_call_is_not_a_condition_connective() {
        let text =
            explain_function("fn f(text: &str) -> bool { matches!(text, \"true\" | \"false\") }")
                .expect("matches pipe");
        assert!(
            text.contains("matches!(text, \"true\" | \"false\")"),
            "{text}"
        );
    }

    #[test]
    fn an_uninitialized_declaration_is_a_statement() {
        let text = explain_function("fn f() -> u32 { let mut x: u32; x = 1; x }")
            .expect("uninitialized declaration");
        assert!(text.contains("then `let mut x: u32`"), "{text}");
        assert!(text.contains("sets x to"), "{text}");
        // The one-letter name is harmonized bare; `then` is a declared cue.
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_nested_delimiter_is_one_arm_value() {
        let text = explain_function(
            "fn f(x: u32) -> Option<u32> { if x > 0 { let y = g(x); Some(unsafe { h(y) }) } else { None } }",
        )
        .expect("nested delimiter value");
        assert!(
            text.contains("returns `Some(unsafe { h(y) })` when `x > 0`"),
            "{text}"
        );
        // A bare block is a statement arm, never a value: the sentence says
        // `then`, not `returns`.
        let block = explain_function("fn f(x: bool) -> u32 { if x { { a(); b() } } else { 0 } }")
            .expect("bare block arm");
        assert!(block.contains("then `{ a(); b() }`"), "{block}");
        assert!(!block.contains("returns `{ a(); b() }`"), "{block}");
        assert!(
            rheo_reason::adapter::project_prose("p", &block).is_ok(),
            "{block}"
        );
    }

    #[test]
    fn an_if_let_pattern_brace_is_not_the_block() {
        let text = explain_function(
            "fn f(g: Gate) -> Vec<u32> { let mut out = Vec::new(); if let Gate::Admitted { at } = g { out.push(at); } out }",
        )
        .expect("if-let pattern brace");
        assert!(
            text.contains("when `let Gate::Admitted { at } = g`"),
            "{text}"
        );
        assert!(text.contains("returns `out`"), "{text}");
    }

    #[test]
    fn a_let_else_is_a_statement_the_clause_grammar_restates() {
        // A `let-else` binds a *pattern*, not a name: its else block is a
        // second statement, so the whole statement is restated rather than
        // folded into a binding value.
        let text = explain_function("fn f() -> u32 { let Some(x) = g() else { return 0; }; x }")
            .expect("let-else body");
        assert!(
            text.contains("then `let Some(x) = g() else { return 0; }`"),
            "{text}"
        );
        // A one-letter name reads bare in the display form (`returns x`).
        assert!(text.contains("returns x"), "{text}");
        // A bare block binding is still not one value at the top level.
        assert!(
            explain_function("fn h() { let _x = { a(); b() }; }").is_err(),
            "a block value must refuse"
        );
    }

    #[test]
    fn a_block_body_composes_with_bindings() {
        let text = explain_function(
            "fn truncate(text: &str) -> String { if text.chars().count() <= 100 { text.to_string() } else { let mut out: String = text.chars().take(99).collect(); out.push('x'); out } }",
        )
        .expect("block body");
        // A conditional value is one chain: the else arm's binding and its
        // steps are the `after` clause, not a second kind of branch sentence.
        assert!(
            text.contains("returns `text.to_string()` when `text.chars().count() <= 100`"),
            "{text}"
        );
        assert!(text.contains("otherwise `out` after"), "{text}");
        assert!(text.contains("let mut out: String = "), "{text}");
    }

    #[test]
    fn a_block_tail_is_itself_a_body() {
        let text = explain_function(
            "fn side(lines: &[String], out: &mut String) { for line in lines { out.push(line); } if lines.len() > 3 { out.push(\"more\"); } else { out.push(\"less\"); } }",
        )
        .expect("block tail");
        assert!(text.contains("for each `line` in `lines`"), "{text}");
        assert!(text.contains("when `lines.len() > 3`"), "{text}");
    }

    #[test]
    fn a_struct_literal_binding_is_quoted() {
        let text = explain_function(
            "fn plan(title: &str) -> Step { let step = Step { title: title.to_string(), files: Vec::new() }; step }",
        )
        .expect("struct binding");
        assert!(
            text.contains("binds `step` to `Step { title: title.to_string(), files: Vec::new() }`"),
            "{text}"
        );
        assert!(text.contains("returns `step`"), "{text}");
        // A block-valued binding is not one expression: it is restated whole,
        // and the writer splices the block it was given.
        let block = explain_function("fn f() -> i64 { let x = { 1 }; x }").expect("block binding");
        assert!(block.contains("then `let x = { 1 }`"), "{block}");
        assert!(
            rheo_reason::adapter::project_prose("p", &block).is_ok(),
            "{block}"
        );
    }

    #[test]
    fn a_control_valued_binding_composes() {
        let text = explain_function(
            "fn label(kind: i64) -> &'static str { let name = match kind { 1 => \"one\", _ => \"many\" }; name }",
        )
        .expect("match binding");
        // A match used as a value is quoted, not expanded into the sentence.
        assert!(
            text.contains("binds `name` to `match kind { 1 => \"one\", _ => \"many\" }`"),
            "{text}"
        );
        assert!(text.contains("and returns `name`"), "{text}");
        let text = explain_function(
            "fn pick(flag: bool) -> i64 { let value = if flag { 1 } else { 2 }; value }",
        )
        .expect("if binding");
        // A control value is quoted whole: the binding states its own value,
        // and the projection may quote it without interpreting the branches.
        assert!(
            text.contains("binds `value` to `if flag { 1 } else { 2 }`"),
            "{text}"
        );
    }

    #[test]
    fn a_single_expression_body_is_quoted() {
        let text = explain_function("fn kind(&self) -> &str { \"report\" }").expect("atom");
        assert_eq!(text, "`kind` returns `\"report\"`.");
        let text = explain_function(
            "fn make(step: Step) -> EditStep { EditStep { title: step.title, files: vec![step] } }",
        )
        .expect("struct literal");
        assert!(text.contains("EditStep {"), "{text}");
        // A disjunction is a value the laws do not name: it is quoted, so the
        // claim keeps its span.
        let text =
            explain_function("fn f(a: bool, b: bool) -> bool { a || b }").expect("disjunction");
        assert_eq!(text, "f returns `a || b`.");
    }

    #[test]
    fn a_destructuring_binding_is_quoted_verbatim() {
        let text = explain_function(
            "fn split(xs: &[i64]) -> i64 { let (low, high) = bounds(xs); high - low }",
        )
        .expect("destructuring");
        assert!(
            text.contains("binds `(low, high)` to `bounds(xs)`"),
            "{text}"
        );
        assert!(text.contains("returns `high - low`"), "{text}");
    }

    #[test]
    fn a_statement_sequence_explains() {
        let text = explain_function("fn run(x: i64) -> i64 { let y = f(x); g(y); h(y) }")
            .expect("sequence");
        assert!(text.contains("binds y to `f(x)`"), "{text}");
        assert!(text.contains("then `g(y)`"), "{text}");
        assert!(text.contains("returns `h(y)`"), "{text}");
    }

    #[test]
    fn a_named_match_default_that_its_value_uses_is_quoted() {
        let source = "fn probability_of(question: &str) -> Probability {\n    match answer(question) {\n        Outcome::Probability(probability) => probability,\n        other => panic!(\"expected a probability, got {other:?}\"),\n    }\n}\n";
        let text = explain_function(source).expect("match");
        assert!(text.contains("returns `match answer(question)"), "{text}");
        assert!(text.contains("other => panic!"), "{text}");
        // A default whose value does not use its name stays `otherwise`.
        let source =
            "fn f(x: u8) -> u8 {\n    match x {\n        1 => 10,\n        _ => 0,\n    }\n}\n";
        let text = explain_function(source).expect("literal");
        assert!(text.contains("otherwise `0`"), "{text}");
    }

    #[test]
    fn a_branched_loop_explains() {
        let text = explain_function(
            "fn positive(xs: &[i64]) -> i64 { let mut sum = 0; for x in xs { if x > 0 { sum += x; } } sum }",
        )
        .expect("branch");
        // A guarded identity accumulation is a filter and a reduction: the
        // seed is the reduction's identity, and the writer folds it.
        assert!(
            text.contains("keeps each x in `xs` when `x > 0` and returns the sum of them"),
            "{text}"
        );
    }

    #[test]
    fn an_accumulating_loop_explains() {
        let text = explain_function(
            "fn total(xs: &[i64]) -> i64 { let mut sum = 0; for x in xs { sum += x; } sum }",
        )
        .expect("loop");
        assert!(
            text.contains("for each x in `xs`, adds x to `sum`"),
            "{text}"
        );
        assert!(text.contains("returns `sum`"), "{text}");
    }

    #[test]
    fn a_binding_then_branch_explains() {
        let text =
            explain_function("fn rank(x: i64) -> i64 { let y = x + 1; if y > 10 { return 3; } 1 }")
                .expect("binding");
        assert!(text.contains("binds y to `x + 1`"), "{text}");
        assert!(text.contains("when `y > 10`, then `return 3`"), "{text}");
    }

    #[test]
    fn a_one_letter_name_still_quotes_a_block_arm_match() {
        // A one-letter owner is written bare (`f returns …`); the quote law
        // must read the name before ` returns ` or the body refuses.
        let text = explain_function(
            "fn f(x: i32) -> bool { match x { 0 => false, 1 => { return false; } _ => true } }",
        )
        .expect("explain");
        assert!(text.starts_with("f returns"), "{text}");
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        assert!(
            spec.effects.iter().any(|effect| effect.kind == "quote"),
            "{spec:?}"
        );
    }

    #[test]
    fn a_guard_chain_explains() {
        let text = explain_function(
            "fn rank(x: i64) -> i64 { if x > 10 { return 3; } if x > 5 { return 2; } 1 }",
        )
        .expect("chain");
        // A run of guards is a statement run: each arm says `when c, then
        // return v`. The value form is a different source shape (an if/else
        // expression) and reading it here would lose the form.
        assert!(text.contains("when `x > 10`, then `return 3`"), "{text}");
        assert!(text.contains("when `x > 5`, then `return 2`"), "{text}");
        assert!(text.contains("returns `1`"), "{text}");
    }

    #[test]
    fn a_literal_match_explains() {
        let text = explain_function(
            "fn name(k: u8) -> &'static str { match k { 1 => \"one\", 2 => \"two\", _ => \"other\" } }",
        )
        .expect("match");
        assert!(text.contains("returns `\"one\"` when k is `1`"), "{text}");
        assert!(text.contains("when k is `2`"), "{text}");
        assert!(text.contains("otherwise `\"other\"`"), "{text}");
    }

    #[test]
    fn a_composed_branch_that_ends_in_a_return_states_the_exit() {
        // A branch with a binding is bracketed, so its trailing `return` is the
        // block's exit: `returns a`, never a pretend `then return a` statement,
        // which the writer must refuse.
        let source = "fn f(x: u8) -> usize { if x == 0 { let a = 1; return a; } 0 }";
        let text = explain_function(source).expect("branch exit");
        assert_eq!(
            text,
            "f when `x == 0` [binds a to `1`; returns a]; returns `0`."
        );
        let spec = rheo_reason::adapter::project_prose("f", &text).expect("project");
        let made = crate::synth_with(&spec, Some("fn f(x: u8) -> usize")).expect("synth");
        assert_eq!(
            made.body.trim(),
            "if x == 0 {\n    let a = 1;\n    return a;\n}\n0"
        );
    }

    #[test]
    fn a_composed_block_that_ends_in_a_bare_return_states_the_unit_exit() {
        let text = explain_function("fn f(c: bool) { if c { let a = 1; touch(a); return; } }")
            .expect("unit exit");
        assert!(text.contains("returns nothing"), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("f", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_braced_else_keeps_its_nested_block_one_pad_deeper() {
        // A request may state a braced else whose arm is a guard: the writer
        // must emit the nested `if` one level deeper than the `else`, not at
        // the else's own pad.
        let sentence = "`f` for each `x` in `xs` [when `a` [then `touch()`]; otherwise [when `b` [then `touch()`]; otherwise [then `touch()`]]].";
        let spec = rheo_reason::adapter::project_prose("f", sentence).expect("spec");
        let made =
            crate::synth_with(&spec, Some("fn f(a: bool, b: bool, xs: &[u8])")).expect("synth");
        assert!(
            made.body.contains("} else {\n        if b {"),
            "the nested guard is one pad deeper:\n{}",
            made.body
        );
    }

    #[test]
    fn a_multiline_call_in_an_arm_flattens_to_one_clause() {
        // The sentence is one line per clause: a multi-line call is flattened
        // at read time, and the write path is a patch that keeps the source's
        // layout. A future arm law must preserve both halves of that pair.
        let source = "fn guard(ok: bool) {\n    if !ok {\n        println!(\n            \"{}\",\n            Json::object(vec![\n                (\"status\", \"refused\"),\n            ])\n        );\n        return;\n    }\n    touch();\n}\n";
        let text = explain_function(source).expect("multi-line call");
        assert!(!text.contains('\n'), "the sentence is one line: {text}");
        assert!(
            text.contains(
                "then `println!( \"{}\", Json::object(vec![ (\"status\", \"refused\"),]))`"
            ),
            "{text}"
        );
        assert!(
            rheo_reason::adapter::project_prose("f", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_chain_states_each_arms_own_form() {
        // `if … { return A } else if … { B }`: one guard returns, the next arm
        // is the chain's value. Stating both as `returns` would lose the exit;
        // stating both as `then return` would lose the value.
        let source = "fn len(byte: u8) -> Option<usize> {\n    if byte <= 0x7F {\n        return Some(1);\n    } else if byte <= 0xDF {\n        Some(2)\n    } else {\n        None\n    }\n}";
        let text = explain_function(source).expect("mixed chain");
        assert!(text.contains("[then `return Some(1)`]"), "{text}");
        assert!(text.contains("[returns `Some(2)`]"), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("f", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_guarded_block_then_tail_explains() {
        let text =
            explain_function("fn f(x: i64) -> i64 { if x > 0 { a(); b(); } else { c(); } d() }")
                .expect("explain");
        assert_eq!(
            text,
            "f when `x > 0`, then `a()`, then `b()`; otherwise `c()`; returns `d()`."
        );
    }

    #[test]
    fn a_loop_block_then_tail_explains() {
        let text =
            explain_function("fn f(xs: &[i64]) -> i64 { for x in xs { g(x); h(x); } total() }")
                .expect("explain");
        assert_eq!(
            text,
            "f for each x in `xs` [then `g(x)`; then `h(x)`]; returns `total()`."
        );
    }

    #[test]
    fn a_nested_block_then_tail_composes() {
        // A block inside a block is a scope inside a scope.
        let text = explain_function("fn f(x: i64) -> i64 { if x > 0 { if x > 1 { a() } } b() }")
            .expect("nested");
        assert_eq!(
            text,
            "f when `x > 0` [when `x > 1` [then `a()`]]; returns `b()`."
        );
    }

    #[test]
    fn a_lone_terminated_guard_is_one_clause() {
        // The `if` has type `()`: one guarded statement, no value law. The
        // receiver is a place, so the push is the append clause and the guard
        // scopes it.
        let text = explain_function(
            "fn note(&mut self, name: &'static str) { if !self.order.contains(&name) { self.order.push(name); } }",
        )
        .expect("guarded body");
        assert_eq!(
            text,
            "`note` appends `name` to `self.order` when `!self.order.contains(&name)`."
        );
    }

    #[test]
    fn a_guard_with_a_nested_loop_is_bracketed() {
        // The guard's block is one loop whose body is another loop; the
        // comma form would put the inner loop outside the guard.
        let text = explain_function(
            "fn f(c: bool) -> i64 { if c { for a in xs { for b in ys { return 1; } } } 0 }",
        )
        .expect("nested loop");
        assert!(text.contains("when c ["), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_quantifier_chain_reads_back_as_the_sentence() {
        let text =
            explain_function("fn has_positive(xs: &[i64]) -> bool { xs.iter().any(|x| *x > 0) }")
                .expect("quantifier");
        assert_eq!(
            text,
            "`has_positive` returns whether any x in `xs` satisfies `*x > 0`."
        );
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_guard_with_two_top_level_controls_is_bracketed() {
        let text =
            explain_function("fn f(c: bool) -> i64 { if c { for x in a { } for y in b { } } 0 }")
                .expect("two loops");
        // Both controls are inside the guard's bracket (the comma before it is
        // the reader's flat form, and the bracket is what scopes them).
        let bracket = text.find('[').expect("a guard bracket");
        let first = text.find("for each x in a").expect("first loop");
        let second = text.find("for each y in b").expect("second loop");
        assert!(bracket < first && first < second, "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_guard_whose_branch_is_a_loop_is_bracketed() {
        // The guard's branch is a loop clause with its own comma; the flat
        // `when c, for each …` form puts the loop outside the guard.
        let text = explain_function(
            "fn f(c: bool, xs: &[i64], out: &mut Vec<i64>) { if c { for x in xs { out.push(*x); } } }",
        )
        .expect("loop branch");
        assert!(text.contains("when c [for each "), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_nested_loop_body_is_bracketed_even_with_a_tail() {
        // A loop whose body is another loop is one clause form: flat, the outer
        // iterator swallows the inner `for each`.
        let text = explain_function(
            "fn f(xs: &[i64], ys: &[i64]) -> i64 { for x in xs { for y in ys { g(x, y); } } total() }",
        )
        .expect("nested loops");
        assert!(text.contains("[for each "), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_struct_literal_push_is_an_append() {
        // A struct literal is one element; the brace is not a block.
        let text = explain_function(
            "fn f(span: &S, out: &mut Vec<Fix>) { out.push(Fix { file: span.file.clone(), line: 0 }); }",
        )
        .expect("struct push");
        assert!(text.contains("appends `Fix {"), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_guard_chain_is_built_from_the_body() {
        let slice = "fn interval(lo: i64, hi: i64) -> Result<i64, E> { if lo > hi { return Err(E); } if lo == hi { Ok(lo) } else { Ok(hi) } }";
        let effects = guard_chain_effects(slice, "p").expect("chain");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["retif", "if_value", "if_default"]);
        assert_eq!(effects[0].object, "Err(E)");
        assert_eq!(effects[1].object, "Ok(lo)");
        assert_eq!(effects[2].object, "Ok(hi)");
        // A body that is not `if c { return X } if d { A } else { B }` has no
        // structural chain.
        assert!(guard_chain_effects("fn f(x: i64) -> i64 { x }", "p").is_none());
    }

    #[test]
    fn a_while_after_bindings_is_one_step_and_a_tail() {
        // A nested loop (the docstring scanner) is one quoted step; a simple
        // loop stays the composed law's.
        let nested = explain_function(
            "fn f(lines: &[&str]) -> usize { let mut i = 0; while i < lines.len() { while i < 2 { i += 1; } i += 1; } i }",
        )
        .expect("nested while");
        assert!(nested.contains("then `while"), "{nested}");
        assert!(
            rheo_reason::adapter::project_prose("p", &nested).is_ok(),
            "{nested}"
        );
        let simple = explain_function(
            "fn f(lines: &[&str]) -> usize { let mut i = 0; while i < lines.len() { i += 1; } i }",
        )
        .expect("simple while");
        assert!(simple.contains("while "), "{simple}");
        assert!(simple.contains("returns"), "{simple}");
    }

    #[test]
    fn a_tail_call_is_a_value_even_when_its_name_sounds_like_a_mutation() {
        // `HashMap::insert` returns the old value; a method name is not a
        // return type. The source's own terminator decides the clause.
        let value = explain_function(
            "fn insert(&mut self, item: Item) -> Option<Item> { self.items.insert(item.sku.clone(), item) }",
        )
        .expect("tail call");
        assert_eq!(
            value,
            "`insert` returns `self.items.insert(item.sku.clone(), item)`."
        );
        let step = explain_function(
            "fn insert(&mut self, item: Item) { self.items.insert(item.sku.clone(), item); }",
        )
        .expect("terminated call");
        assert_eq!(
            step,
            "`insert` then `self.items.insert(item.sku.clone(), item)`."
        );
    }

    #[test]
    fn a_lone_loop_is_a_body_and_a_lone_guard_is_one_too() {
        // A body that is one conditional loop is the loop it spells.
        let text = explain_function("fn f(&mut self) { while self.running { self.n += 1; } }")
            .expect("a lone loop is a body");
        assert!(text.contains("while `self.running`"), "{text}");
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
        let nested = explain_function("fn f() { if x { if y { a } else { b } } else { c } }")
            .expect("a nested block is restated");
        assert!(nested.contains("then `"), "{nested}");
        // No `else` and no tail: the arm's value cannot escape a unit body, so
        // a statement arm need not end in `;`.
        assert_eq!(
            explain_function("fn f() { if x { a } }").expect("a lone guard is a body"),
            "f when x [then a]."
        );
    }

    #[test]
    fn an_escaped_quote_does_not_split_a_match_arm() {
        let arms =
            split_arms(r#""comma" => "\", \"".to_string(), "space" => "\" \"".to_string(),"#);
        assert_eq!(arms.len(), 2, "{arms:?}");
        assert!(arms[0].contains("comma"));
        assert!(arms[1].contains("space"));
    }
}

#[cfg(test)]
mod group_by_tests {
    use super::explain_function;

    #[test]
    fn a_group_by_loop_reads_its_buckets() {
        let source = "pub fn group_by_parity(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>> {\n    let mut groups: std::collections::BTreeMap<_, Vec<_>> = std::collections::BTreeMap::new();\n    for &x in xs {\n        groups.entry(x % 2).or_default().push(x);\n    }\n    groups\n}\n";
        let sentence = explain_function(source).expect("read");
        assert_eq!(
            sentence,
            "`group_by_parity` groups each x in `xs` by `x % 2`."
        );
    }
}

#[cfg(test)]
mod dedup_tests {
    use super::explain_function;

    #[test]
    fn a_dedup_loop_reads_its_first_occurrences() {
        let source = "pub fn dedup(xs: &[i64]) -> Vec<i64> {\n    let mut seen = std::collections::BTreeSet::new();\n    let mut out = Vec::new();\n    for &x in xs {\n        if seen.insert(x) {\n            out.push(x);\n        }\n    }\n    out\n}\n";
        let sentence = explain_function(source).expect("sentence");
        assert_eq!(
            sentence,
            "`dedup` keeps the first occurrence of each x in `xs`."
        );
    }
}

#[cfg(test)]
mod reduction_tests {
    use super::explain_function;

    #[test]
    fn direct_iterator_sum_and_product_are_named_reductions() {
        let sum = explain_function(
            "pub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n",
        )
        .expect("sum");
        assert_eq!(sum, "`total` returns the sum of `values`.");
        let product = explain_function(
            "pub fn product(values: &[i64]) -> i64 {\n    values.iter().product()\n}\n",
        )
        .expect("product");
        assert_eq!(product, "`product` returns the product of `values`.");
    }
}
