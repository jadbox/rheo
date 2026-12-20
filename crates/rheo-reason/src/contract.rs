//! Documented contracts checked against the declaration and body.
//!
//! Two laws, both exact and refusal-first:
//!
//! - `# Safety` in the doc means the function must be `unsafe fn`, unless the
//!   section says the call itself is safe and the obligation is on the result
//!   (`wrapping_offset`: "This operation itself is always safe, but using the
//!   resulting pointer is not.").
//! - `# Panics` in the doc means the body must contain a panic site. When the
//!   body has no site but calls another function, the panic may live in the
//!   callee, so the check refuses rather than claiming a violation.
//!
//! The body scan is lexical: comments, strings, raw strings, and char literals
//! are skipped; a body that cannot be delimited refuses.
//! The **Rust adapter** of the contract law: a documented obligation
//! (`# Safety`, `# Panics`, `# Errors`) must hold of the body. The law — a
//! requirement folded over a source span — is language-neutral; this module
//! reads Rust doc conventions. A second language reuses `Verdict`/`check`
//! and supplies its own syntax and corpus.
//!

use crate::block::collapse_whitespace;
use crate::block::is_ident_byte;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contract {
    pub panics: bool,
    pub safety: bool,
    /// The `# Safety` section says the call itself is safe and the obligation
    /// is on using the result. A safe declaration is then consistent; the
    /// section is not a caller precondition.
    pub safety_result: bool,
    pub errors: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyFacts {
    pub unsafe_fn: bool,
    /// The declaration is part of the public surface (`pub`, including
    /// `pub(crate)`); a private helper's `# Safety` is an internal invariant.
    pub public: bool,
    pub panic_site: bool,
    /// The body contains arithmetic, which can panic when overflow checks are
    /// on. A `# Panics` claim with no explicit site is then `Unknown`.
    pub arithmetic: bool,
    /// The body invokes a macro whose expansion is not read; it may panic.
    pub macro_site: bool,
    /// Calls in the body (excluding macros); a callee may panic.
    pub calls: usize,
    /// The declared return type's bare name, when parsed.
    pub return_name: Option<String>,
    /// The declared return type's full path head (`io::Result`), when the
    /// return is a path rather than a bare name.
    pub return_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Satisfied,
    Violated {
        law: &'static str,
        doc_span: String,
        source_span: String,
    },
    Refused(String),
}

/// Read the contract sections from a doc block.
pub fn contract_from_doc(text: &str) -> Contract {
    let flat = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let (safety, safety_result) = safety_contract(&lines);
    Contract {
        panics: lines
            .iter()
            .any(|line| line.eq_ignore_ascii_case("# panics"))
            || flat.contains("panics if")
            || flat.contains("panics when"),
        safety,
        safety_result,
        errors: errors_contract(&lines),
    }
}

/// The full path head of a return type (`io::Result<()>` -> `io::Result`).
fn return_path_head(text: &str) -> Option<String> {
    let head = text.split('<').next()?.trim();
    if head.contains("::") {
        Some(head.to_string())
    } else {
        None
    }
}

/// Std `Result` aliases. A new alias is a row, not a guess; a path outside the
/// table refuses rather than being called a violation.
fn known_result_path(path: &str) -> bool {
    matches!(
        path,
        "io::Result"
            | "std::io::Result"
            | "fmt::Result"
            | "std::fmt::Result"
            | "core::fmt::Result"
            | "thread::Result"
            | "std::thread::Result"
    )
}

/// `# Errors` is this function's contract only when its section states a
/// return obligation. A section about a later `open()` call or about the items
/// an iterator yields is not the function's return type contract.
fn errors_contract(lines: &[&str]) -> bool {
    let Some(start) = lines
        .iter()
        .position(|line| line.eq_ignore_ascii_case("# errors"))
    else {
        return false;
    };
    let section: Vec<&str> = lines[start + 1..]
        .iter()
        .take_while(|line| !line.starts_with("# "))
        .copied()
        .collect();
    let text = section.join(" ").to_lowercase();
    // "When the returned iterator calls next ..." is the value's contract, not
    // this function's return. A section about a returned value does not claim
    // that this declaration returns a `Result`.
    if text.contains("returned") || text.contains("the iterator") || text.contains("yielded") {
        return false;
    }
    text.contains("return") && (text.contains("error") || text.contains("err"))
}

/// An exact `# Safety` heading is a caller contract only when its section
/// states an obligation. `# Safety Note` is informational; so is "this method
/// by itself is safe". `must`, UB, a valid pointer, or the caller is a
/// contract.
fn safety_contract(lines: &[&str]) -> (bool, bool) {
    let mut exact = false;
    let mut collecting = false;
    let mut section = String::new();
    for line in lines {
        let lower = line.to_lowercase();
        if lower.starts_with('#') {
            collecting = lower == "# safety";
            exact |= collecting;
            continue;
        }
        if collecting {
            section.push_str(&lower);
            section.push(' ');
        }
    }
    let obligation = exact
        && (section.contains("must")
            || section.contains("undefined behavior")
            || section.contains("valid pointer")
            || section.contains("caller"));
    (obligation, obligation && subject_is_result(&section))
}

/// The section's subject from its first sentence: when the *operation*,
/// *function*, *call*, or *method* is called safe, the obligation is on the
/// result, not the caller. `wrapping_offset` states exactly this: "This
/// operation itself is always safe, but using the resulting pointer is not."
/// A safe declaration is consistent with that sentence.
fn subject_is_result(section: &str) -> bool {
    let first = section.split('.').next().unwrap_or("");
    let names_call = ["operation", "function", "call", "method"]
        .iter()
        .any(|word| first.contains(word));
    names_call && first.contains("safe")
}

/// Read the declaration/// Read the declaration and body facts for `name`.
/// The body text of the function whose declaration starts at `at`.
pub fn body_of(source: &str, at: usize) -> Option<&str> {
    let open = at + source.get(at..)?.find('{')?;
    let close = matching_brace_ignoring_comments(source, open)?;
    source.get(open + 1..close)
}

pub fn body_facts(source: &str, name: &str) -> Option<(BodyFacts, usize)> {
    let masked = mask_noncode(source);
    let (at, _) = crate::code_source::function_range(source, name)?;
    let line = masked[..at].matches('\n').count() + 1;
    let open = masked[at..].find('{')? + at;
    let line_start = masked[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let header = &masked[line_start..open];
    let unsafe_fn = header.contains("unsafe fn");
    let close = matching_brace_ignoring_comments(&masked, open)?;
    let body = &masked[open + 1..close];
    let panic_site = panic_site(body);
    let calls = call_count(body);
    let return_name = return_text(header)
        .and_then(parse_term)
        .map(|term| term.name);
    let return_path = return_text(header).and_then(return_path_head);
    Some((
        BodyFacts {
            unsafe_fn,
            public: header.trim_start().starts_with("pub"),
            panic_site,
            arithmetic: arithmetic_site(body),
            macro_site: macro_call(body),
            calls,
            return_name,
            return_path,
        },
        line,
    ))
}

/// Check the documented contract against the body.
pub fn check(doc: &str, source: &str, name: &str, doc_span: &str) -> Verdict {
    if let Some(verdict) = return_guard(doc, source, name, doc_span) {
        return verdict;
    }
    let contract = contract_from_doc(doc);
    if !contract.panics && !contract.safety && !contract.errors {
        return Verdict::Refused(NO_SECTION.to_string());
    }
    let Some((facts, line)) = body_facts(source, name) else {
        return Verdict::Refused("no source body".to_string());
    };
    if contract.safety && !contract.safety_result && !facts.unsafe_fn {
        if !facts.public {
            return Verdict::Refused(
                "a private helper's # Safety is an internal invariant".to_string(),
            );
        }
        return Verdict::Violated {
            law: "safety",
            doc_span: doc_span.to_string(),
            source_span: format!("line {line}: fn {name} is safe"),
        };
    }
    if contract.panics && !facts.panic_site {
        if facts.calls > 0 {
            return Verdict::Refused("the panic may be in a callee".to_string());
        }
        if facts.arithmetic {
            return Verdict::Refused("the panic may be an overflow in arithmetic".to_string());
        }
        if facts.macro_site {
            return Verdict::Refused("a macro may panic".to_string());
        }
        return Verdict::Violated {
            law: "panics",
            doc_span: doc_span.to_string(),
            source_span: format!("line {line}: no panic site in the body"),
        };
    }
    if contract.errors {
        let name = facts.return_name.as_deref();
        let path = facts.return_path.as_deref();
        if name == Some("Result") || path.is_some_and(known_result_path) {
            // A bare Result or a declared std alias.
        } else if name.is_some_and(|name| name.ends_with("Result"))
            || path.is_some_and(|path| path.ends_with("Result"))
        {
            return Verdict::Refused(format!(
                "the return type names an unresolved Result alias: {}",
                name.or(path).unwrap_or("")
            ));
        } else if let Some(name) = name {
            return Verdict::Violated {
                law: "errors",
                doc_span: doc_span.to_string(),
                source_span: format!("line {line}: fn {name} does not return Result"),
            };
        } else if let Some(path) = path {
            return Verdict::Refused(format!(
                "the return path `{path}` is not a known Result alias"
            ));
        } else {
            return Verdict::Refused("the return type is not parsed".to_string());
        }
    }
    Verdict::Satisfied
}

/// Byte offset just past the matching `}` for the `{` at `open`.
/// The source with comment and literal contents replaced by spaces. The length
/// and every newline are preserved, so offsets, line numbers, and slices stay
/// valid; extraction reads the same bytes from the original.
/// A closed boolean predicate: the document's claim and the body's return.
/// The splitter reads `||`, `&&`, `!`, parentheses, and a numeric threshold;
/// an opaque leaf is compared by its canonical text, never evaluated.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pred {
    Leaf(String),
    Threshold {
        lhs: String,
        op: String,
        value: String,
    },
    Not(Box<Pred>),
    And(Box<Pred>, Box<Pred>),
    Or(Box<Pred>, Box<Pred>),
}

impl std::fmt::Display for Pred {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Pred::Leaf(text) => write!(f, "{text}"),
            Pred::Threshold { lhs, op, value } => write!(f, "{lhs} {op} {value}"),
            Pred::Not(inner) => write!(f, "!({inner})"),
            Pred::And(left, right) => write!(f, "({left} && {right})"),
            Pred::Or(left, right) => write!(f, "({left} || {right})"),
        }
    }
}

impl Pred {
    fn parse(text: &str) -> Self {
        let text = strip_outer_parens(text.trim());
        if let Some((left, right)) = split_top(text, "||") {
            return Pred::Or(Box::new(Pred::parse(left)), Box::new(Pred::parse(right)));
        }
        if let Some((left, right)) = split_top(text, "&&") {
            return Pred::And(Box::new(Pred::parse(left)), Box::new(Pred::parse(right)));
        }
        if let Some(rest) = text.strip_prefix('!') {
            return Pred::Not(Box::new(Pred::parse(rest)));
        }
        if let Some((lhs, op, value)) = threshold(text) {
            return Pred::Threshold { lhs, op, value };
        }
        Pred::Leaf(collapse_whitespace(text))
    }
}

fn strip_outer_parens(text: &str) -> &str {
    let mut text = text.trim();
    loop {
        if !text.starts_with('(') || !text.ends_with(')') {
            return text;
        }
        let mut depth = 0i32;
        let mut balanced = true;
        for (at, ch) in text.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 && at + 1 < text.len() {
                        balanced = false;
                        break;
                    }
                }
                _ => {}
            }
        }
        if !balanced || depth != 0 {
            return text;
        }
        text = text[1..text.len() - 1].trim();
    }
}

fn split_top<'a>(text: &'a str, token: &str) -> Option<(&'a str, &'a str)> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut at = 0usize;
    while at < bytes.len() {
        // A byte walk must not slice inside a multi-byte character.
        if !text.is_char_boundary(at) {
            at += 1;
            continue;
        }
        let ch = bytes[at];
        if let Some(mark) = quote {
            if ch == b'\\' {
                at += 2;
                continue;
            }
            if ch == mark {
                quote = None;
            }
            at += 1;
            continue;
        }
        match ch {
            b'\'' | b'"' => quote = Some(ch),
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ => {
                if depth == 0 && text[at..].starts_with(token) {
                    return Some((&text[..at], &text[at + token.len()..]));
                }
            }
        }
        at += 1;
    }
    None
}

fn threshold(text: &str) -> Option<(String, String, String)> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut at = 0usize;
    while at < bytes.len() {
        // A byte walk must not slice inside a multi-byte character (an
        // em-dash in prose, a Unicode identifier).
        if !text.is_char_boundary(at) {
            at += 1;
            continue;
        }
        let ch = bytes[at];
        match ch {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            _ if depth == 0 => {
                for op in [">=", "<=", "==", "!=", ">", "<"] {
                    if text[at..].starts_with(op) {
                        let lhs = text[..at].trim();
                        let rhs = text[at + op.len()..].trim();
                        // A number may sit on the left (`0 < count`); the
                        // relation is the same with the subject first. A
                        // refactor that swaps the operands must not lose the
                        // contract.
                        let (lhs, op, value) = match (canonical_number(rhs), canonical_number(lhs))
                        {
                            (Some(value), _) => (lhs, op, value),
                            (None, Some(value)) => (rhs, flip_operator(op), value.to_string()),
                            _ => continue,
                        };
                        if !lhs.is_empty() {
                            return Some((collapse_whitespace(lhs), op.to_string(), value));
                        }
                    }
                }
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// The same relation with the operands exchanged.
fn flip_operator(op: &str) -> &'static str {
    match op {
        ">" => "<",
        "<" => ">",
        ">=" => "<=",
        "<=" => ">=",
        "==" => "==",
        "!=" => "!=",
        _ => unreachable!("operator table"),
    }
}

/// A decimal literal as canonical text: `1.80` -> `1.8`, `1.0` -> `1`.
/// Strings, not `f64`: `Spec`/`Verdict` derive `Eq`.
fn canonical_number(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty()
        || !text
            .chars()
            .all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+'))
        || !text.chars().any(|ch| ch.is_ascii_digit())
        || text.matches('.').count() > 1
    {
        return None;
    }
    let text = text.strip_prefix('+').unwrap_or(text);
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    };
    (!text.is_empty() && text != "-").then(|| text.to_string())
}

fn flatten_or<'a>(pred: &'a Pred, out: &mut Vec<&'a Pred>) {
    match pred {
        Pred::Or(left, right) => {
            flatten_or(left, out);
            flatten_or(right, out);
        }
        _ => out.push(pred),
    }
}

/// `None` when the two predicates agree; otherwise the smallest difference.
fn predicate_difference(doc: &Pred, body: &Pred) -> Option<String> {
    if doc == body {
        return None;
    }
    if let (
        Pred::Threshold {
            lhs: dl,
            op: do_,
            value: dv,
        },
        Pred::Threshold {
            lhs: bl,
            op: bo,
            value: bv,
        },
    ) = (doc, body)
        && dl == bl
        && do_ == bo
    {
        return Some(format!("`{dl}`: the doc says `{dv}`, the body says `{bv}`"));
    }
    let mut doc_leaves = Vec::new();
    let mut body_leaves = Vec::new();
    flatten_or(doc, &mut doc_leaves);
    flatten_or(body, &mut body_leaves);
    if doc_leaves.len() == 1 && body_leaves.len() == 1 {
        return Some(format!("the doc states `{doc}`, the body states `{body}`"));
    }
    let mut used = vec![false; body_leaves.len()];
    let mut differences = Vec::new();
    for doc_leaf in &doc_leaves {
        if let Some(at) = body_leaves
            .iter()
            .enumerate()
            .position(|(at, body_leaf)| !used[at] && body_leaf == doc_leaf)
        {
            used[at] = true;
            continue;
        }
        let mut matched = false;
        for (at, body_leaf) in body_leaves.iter().enumerate() {
            if used[at] {
                continue;
            }
            if let (
                Pred::Threshold {
                    lhs: dl, op: do_, ..
                },
                Pred::Threshold {
                    lhs: bl, op: bo, ..
                },
            ) = (doc_leaf, body_leaf)
                && dl == bl
                && do_ == bo
            {
                differences.push(format!(
                    "`{dl}`: the doc says `{doc_leaf}`, the body says `{body_leaf}`"
                ));
                used[at] = true;
                matched = true;
                break;
            }
        }
        if !matched {
            differences.push(format!("the doc states `{doc_leaf}`, the body does not"));
        }
    }
    for (at, body_leaf) in body_leaves.iter().enumerate() {
        if !used[at] {
            differences.push(format!("the body states `{body_leaf}`, the doc does not"));
        }
    }
    (!differences.is_empty()).then(|| differences.join("; "))
}

/// A documented return predicate. A whole fenced boolean is strict; prose with
/// one or more fenced thresholds/atoms is partial, and only a shared-lhs
/// threshold difference is a finding.
struct DocPredicate {
    expr: String,
    line: usize,
    partial: bool,
}

/// The fenced spans after the cue, excluding the `true`/`false` literal.
fn fenced_spans(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            break;
        };
        let span = after[..close].trim();
        if !matches!(
            span.to_ascii_lowercase().as_str(),
            "true" | "false" | "none" | "bool"
        ) && !span.is_empty()
        {
            out.push(span.to_string());
        }
        rest = &after[close + 1..];
    }
    out
}

/// The text outside every fenced span: prose around a threshold is what makes
/// the doc partial.
fn outside_fences(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            break;
        };
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// The worded presence of a call's result, when the prose outside the fenced
/// expression is exactly a presence clause: `is present`/`exists` names
/// `.is_some()`, `is absent`/`is missing` names `.is_none()`. Any other prose
/// leaves the condition organ in charge, so this law never guesses.
/// A range-prefix doc ("`CALL` is present and `SRC` at its start begins
/// with `LIT`") states the `CALL.is_some_and(|(start, _)| SRC[start..]
/// .starts_with(LIT))` body. Both sides are parsed, so a different call,
/// source, or literal refuses.
fn range_prefix_doc(rest: &str, body: &str) -> bool {
    if range_prefix_shape(body).is_none() {
        return false;
    }
    let rest = match rest.find(". ") {
        Some(at) => &rest[..at],
        None => rest.trim_end_matches('.').trim_end(),
    };
    let Some(canonical) = atom_canonical(rest) else {
        return false;
    };
    normalize_atom(&canonical) == normalize_atom(body)
}

/// `X.iter().any(|B| matches!(B, P1 | P2))` parsed as the variant paths
/// `[P1, P2]` over the whole body (not the return-predicate join, which
/// truncates a multi-line closure at its `{`). A guard, a leading `_`, or a
/// non-path alternative refuses.
fn matches_set_body(body: &str, receiver: &str) -> Option<Vec<String>> {
    let collapsed = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let prefix = format!("{receiver}.iter().any(|");
    let at = collapsed.find(&prefix)?;
    let rest = &collapsed[at + prefix.len()..];
    let (binder, rest) = rest.split_once('|')?;
    let binder = binder.trim();
    if binder.is_empty()
        || !binder
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let matches_at = rest.find("matches!(")?;
    let inner = &rest[matches_at + "matches!(".len()..];
    let mut depth = 0i32;
    let mut comma = None;
    for (index, ch) in inner.char_indices() {
        match ch {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth -= 1,
            ',' if depth == 0 => {
                comma = Some(index);
                break;
            }
            _ => {}
        }
    }
    let comma = comma?;
    if inner[..comma].trim() != binder {
        return None;
    }
    let patterns = &inner[comma + 1..];
    let mut depth = 0i32;
    let mut end = None;
    for (index, ch) in patterns.char_indices() {
        match ch {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' if depth == 0 && ch == ')' => {
                end = Some(index);
                break;
            }
            ')' | '}' | ']' => depth -= 1,
            _ => {}
        }
    }
    let list = &patterns[..end?];
    let mut alts = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (index, ch) in list.char_indices() {
        match ch {
            '(' | '{' | '[' => depth += 1,
            ')' | '}' | ']' => depth -= 1,
            '|' if depth == 0 => {
                alts.push(list[start..index].trim().to_string());
                start = index + 1;
            }
            _ => {}
        }
    }
    alts.push(list[start..].trim().to_string());
    let mut paths = Vec::new();
    for alt in alts {
        if alt.is_empty() || alt.contains(" if ") || alt.starts_with('_') || alt.contains("..=") {
            return None;
        }
        let path: String = alt
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == ':' || *ch == '_')
            .collect();
        if path.is_empty() || !path.contains("::") {
            return None;
        }
        paths.push(path);
    }
    Some(paths)
}

/// "some element of `X` is one of `P1`, `P2`" as `(X, [P1, P2])`.
fn matches_set_phrase(rest: &str) -> Option<(String, Vec<String>)> {
    let rest = rest.trim().trim_end_matches('.');
    let after = rest.strip_prefix("some element of `")?;
    let (receiver, after) = after.split_once("` is one of `")?;
    let mut paths = Vec::new();
    let mut tail = after;
    loop {
        let (path, after) = tail.split_once('`')?;
        if path.trim().is_empty() {
            return None;
        }
        paths.push(path.trim().to_string());
        let after = after.trim();
        if after.is_empty() {
            break;
        }
        tail = after.strip_prefix(", `")?;
    }
    Some((receiver.trim().to_string(), paths))
}

/// A variant-set doc ("some element of `X` is one of `P`, `Q`") states the
/// `X.iter().any(|b| matches!(b, P | Q))` body. Both sides are parsed; the
/// order is a set, so the comparison sorts, and a wrong variant refuses.
fn matches_set_doc(rest: &str, source: &str, name: &str) -> bool {
    let Some((receiver, mut doc_paths)) = matches_set_phrase(rest) else {
        return false;
    };
    let Some((_, body)) = fn_signature_and_body(source, name) else {
        return false;
    };
    let Some(mut body_paths) = matches_set_body(&body, &receiver) else {
        return false;
    };
    doc_paths.sort();
    body_paths.sort();
    doc_paths == body_paths
}

/// A digest doc ("`X` is the FNV-1a hash of `Y`") states the
/// `X == fnv1a64(Y)` body. Both sides are parsed, so a different digest,
/// field, or argument refuses.
fn digest_doc(rest: &str, body: &str) -> bool {
    if digest_shape(body).is_none() {
        return false;
    }
    let rest = match rest.find(". ") {
        Some(at) => &rest[..at],
        None => rest.trim_end_matches('.').trim_end(),
    };
    let Some(canonical) = atom_canonical(rest) else {
        return false;
    };
    normalize_atom(&canonical) == normalize_atom(body)
}

/// The rest of a `Returns the <…>` value line. The cue is capitalized: a
/// lowercase `returns the sum of them` on a continuation line is an example
/// inside a doc, not the function's own contract (measured: `prose.rs`'s
/// sentence writers).
fn value_return_rest(doc: &str) -> Option<String> {
    for line in doc.lines() {
        let text = line.trim().trim_start_matches("///").trim();
        if let Some(rest) = text.strip_prefix("Returns the ") {
            return Some(rest.trim_end_matches('.').trim().to_string());
        }
    }
    None
}

/// "sum of `X`" (and count/product/minimum/maximum), or the composition
/// "sum of the squares of `X`", as `(mechanism, map, X)`.
fn value_phrase_shape(rest: &str) -> Option<(String, Option<String>, String)> {
    let rest = rest.trim().trim_end_matches('.').trim();
    for (phrase, name) in [
        ("sum of ", "sum"),
        ("count of ", "count"),
        ("product of ", "product"),
        ("minimum of ", "minimum"),
        ("maximum of ", "maximum"),
    ] {
        if let Some(after) = rest.strip_prefix(phrase) {
            if name == "sum"
                && let Some(mapped) = after.strip_prefix("the squares of ")
            {
                let collection = simple_collection(mapped)?;
                return Some((name.to_string(), Some("square".to_string()), collection));
            }
            // A field of each element: "the sum of the <field> of `X`".
            if name == "sum"
                && let Some(rest) = after.strip_prefix("the ")
                && let Some((field, mapped)) = rest.split_once(" of ")
            {
                let field = field.trim();
                if !field.is_empty()
                    && field
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                    && let Some(collection) = simple_collection(mapped)
                {
                    return Some((name.to_string(), Some(field.to_string()), collection));
                }
            }
            let collection = simple_collection(after)?;
            return Some((name.to_string(), None, collection));
        }
    }
    None
}

/// A collection spelling: one backticked path of identifiers.
fn simple_collection(text: &str) -> Option<String> {
    let collection = text.trim().trim_matches('`').trim();
    if collection.is_empty()
        || !collection
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
    {
        return None;
    }
    Some(collection.to_string())
}

/// The body's tail as the same value mechanism: `X.iter().sum()`, or the
/// composition `X.iter().map(|b| b * b).sum()`.
fn value_chain_shape(body: &str) -> Option<(String, Option<String>, String)> {
    let body = body.trim().trim_end_matches(';').trim();
    if let Some(core) = body.strip_suffix(".sum()")
        && let Some(at) = core.find(".iter().map(|")
    {
        let collection = core[..at].trim();
        let rest = &core[at + ".iter().map(|".len()..];
        if let Some((binder, expr)) = rest.split_once('|') {
            let expr = expr.trim().strip_suffix(')').unwrap_or(expr.trim());
            if let Some(collection) = simple_collection(collection) {
                if expr.trim() == format!("{binder} * {binder}") {
                    return Some(("sum".to_string(), Some("square".to_string()), collection));
                }
                // A field of each element: `map(|b| b.<field>).sum()`.
                if let Some(field) = expr.trim().strip_prefix(&format!("{binder}."))
                    && !field.is_empty()
                    && field
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                {
                    return Some(("sum".to_string(), Some(field.to_string()), collection));
                }
            }
        }
    }
    // A map's values summed is the total over its per-key counts.
    if let Some(core) = body.strip_suffix(".values().sum()")
        && let Some(collection) = simple_collection(core)
    {
        return Some(("sum".to_string(), None, collection));
    }
    // A collection's length is its count, the same term as `.iter().count()`.
    if let Some(core) = body.strip_suffix(".len()")
        && let Some(collection) = simple_collection(core)
    {
        return Some(("count".to_string(), None, collection));
    }
    for (suffix, name) in [
        (".iter().sum()", "sum"),
        (".iter().count()", "count"),
        (".iter().product()", "product"),
        (".iter().min()", "minimum"),
        (".iter().max()", "maximum"),
    ] {
        if let Some(collection) = body.strip_suffix(suffix)
            && let Some(collection) = simple_collection(collection)
        {
            return Some((name.to_string(), None, collection));
        }
    }
    None
}

/// A value-mechanism doc ("returns the sum of `X`") states the body's
/// `X.iter().sum()` chain. Both sides are parsed; a different mechanism or
/// collection refuses. This is the first slice of the value term algebra: a
/// returned fold has a worded value, not only a boolean condition.
fn value_mechanism_doc(rest: &str, source: &str, name: &str) -> bool {
    let Some((mechanism, map, collection)) = value_phrase_shape(rest) else {
        return false;
    };
    let Some(body_text) = function_body_text(source, name) else {
        return false;
    };
    let shape = body_return_predicate(source, name)
        .and_then(|(tail, _)| value_chain_shape(&tail))
        .or_else(|| loop_reduction_shape(&body_text));
    let Some((body_mechanism, body_map, body_collection)) = shape else {
        return false;
    };
    mechanism == body_mechanism && map == body_map && collection == body_collection
}

fn function_body_text(source: &str, name: &str) -> Option<String> {
    let at = definition_offset(source, name)?;
    let open = at + source[at..].find('{')?;
    let close = matching_brace_ignoring_comments(source, open)?;
    Some(source[open + 1..close].to_string())
}

/// One accumulating loop over a collection:
/// `let mut acc = 0; for x in values { acc += *x; } acc` is the sum of
/// `values` (and identity 1 with `*=` is the product). The tail must be the
/// accumulator and the update must be the identity arithmetic on the binder.
fn loop_reduction_shape(body: &str) -> Option<(String, Option<String>, String)> {
    let compact = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let rest = compact.strip_prefix("let mut ")?;
    let (acc, rest) = rest.split_once('=')?;
    let acc = acc.trim();
    let (identity, rest) = rest.split_once(';')?;
    let identity = identity.trim();
    let rest = rest.trim();
    let rest = rest.strip_prefix("for ")?;
    let (header, rest) = rest.split_once('{')?;
    let (pattern, collection) = header.split_once(" in ")?;
    let (loop_body, tail) = rest.split_once('}')?;
    let tail = tail.trim().trim_end_matches(';').trim();
    let tail = tail.strip_prefix("return ").unwrap_or(tail).trim();
    if tail != acc {
        return None;
    }
    let update = loop_body.trim().trim_end_matches(';').trim();
    let pattern = pattern.trim().trim_start_matches('&').trim();
    if pattern.is_empty() || !pattern.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_') {
        return None;
    }
    let (operator, expression) = if let Some(expr) = update.strip_prefix(&format!("{acc} +=")) {
        ("sum", expr.trim())
    } else {
        let expr = update.strip_prefix(&format!("{acc} *="))?;
        ("product", expr.trim())
    };
    let expression = expression.trim().trim_start_matches('*').trim();
    if expression != pattern {
        return None;
    }
    let mechanism = match (operator, identity) {
        ("sum", "0") => "sum".to_string(),
        ("product", "1") => "product".to_string(),
        _ => return None,
    };
    let collection = collection.trim().strip_suffix(".iter()").unwrap_or(collection.trim());
    if collection.is_empty()
        || !collection
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
    {
        return None;
    }
    Some((mechanism, None, collection.to_string()))
}

/// The value sentence the body states, proved before it is returned. A body
/// whose tail is a value chain (`iter().sum()`, `len()`, …) yields
/// `Returns the count of `self.facts`.`, but only when the checker proves the
/// sentence; an unknown shape, a composite collection, or an unprovable
/// sentence is `None`. The gate is the checker, not the shape: the
/// derived-doc pass once wrote 20 false boolean sentences.
pub fn derived_value_sentence(source: &str, name: &str) -> Option<String> {
    let (body, _) = body_return_predicate(source, name)?;
    let (mechanism, map, collection) = value_chain_shape(&body)?;
    let sentence = match (mechanism.as_str(), map.as_deref()) {
        ("sum", None) => format!("Returns the sum of `{collection}`."),
        ("sum", Some("square")) => format!("Returns the sum of the squares of `{collection}`."),
        ("sum", Some(field)) => format!("Returns the sum of the {field} of `{collection}`."),
        ("count", None) => format!("Returns the count of `{collection}`."),
        ("product", None) => format!("Returns the product of `{collection}`."),
        ("minimum", None) => format!("Returns the minimum of `{collection}`."),
        ("maximum", None) => format!("Returns the maximum of `{collection}`."),
        _ => return None,
    };
    matches!(
        check_in_file_with_pack(&sentence, source, name, "derived", None),
        Verdict::Satisfied
    )
    .then_some(sentence)
}

/// A doc that states a declared value mechanism, for the engagement gate.
fn has_value_return_cue(doc: &str) -> bool {
    value_return_rest(doc).is_some_and(|rest| value_phrase_shape(&rest).is_some())
}

/// The plural of a closed-class noun: `determiner` -> `determiners`,
/// `auxiliary` -> `auxiliaries`. A spelling table, not a guess; an
/// unmodelled word (`stopword`) still pluralizes and will not match a set.
fn plural_noun(noun: &str) -> String {
    if let Some(stem) = noun.strip_suffix('y')
        && !stem.ends_with(['a', 'e', 'i', 'o', 'u'])
    {
        return format!("{stem}ies");
    }
    if noun.ends_with('s') || noun.ends_with("ch") || noun.ends_with("sh") || noun.ends_with('x') {
        return format!("{noun}es");
    }
    format!("{noun}s")
}

/// A local class binding: `fn is_<noun>(token) { SET.contains(&token) }` with
/// the doc "Returns `true` when the token is a/an <noun>", where `SET` is the
/// noun's plural. The function's own name is the derived binding (a closed
/// class is defined by its set), so no hand-written pack is needed. A doc noun
/// that is not the function's noun, or a set not derived from it, refuses.
fn local_class_doc(rest: &str, body: &str, name: &str) -> bool {
    let Some(noun) = name.strip_prefix("is_") else {
        return false;
    };
    if noun.is_empty()
        || !noun
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
    {
        return false;
    }
    let Some((set, _member)) = body_condition_facts(body).membership else {
        return false;
    };
    let rest = rest.trim().trim_end_matches('.').trim();
    let rest = rest.strip_prefix("the token is ").unwrap_or(rest);
    let doc_noun = rest
        .strip_prefix("an ")
        .or_else(|| rest.strip_prefix("a "))
        .unwrap_or(rest)
        .trim();
    if doc_noun != noun {
        return false;
    }
    plural_noun(noun).eq_ignore_ascii_case(set.trim())
}

/// The same binding, named as a finding: the doc and the function's name say
/// one noun, the body's membership tests a different set. Both sides are
/// derived (`plural_noun` and the set identifier), so a set swap is exact.
fn local_class_difference(rest: &str, body: &str, name: &str) -> Option<String> {
    let noun = name.strip_prefix("is_")?;
    if noun.is_empty()
        || !noun
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
    {
        return None;
    }
    let (set, _member) = body_condition_facts(body).membership?;
    let rest = rest.trim().trim_end_matches('.').trim();
    let rest = rest.strip_prefix("the token is ").unwrap_or(rest);
    let doc_noun = rest
        .strip_prefix("an ")
        .or_else(|| rest.strip_prefix("a "))
        .unwrap_or(rest)
        .trim();
    if doc_noun != noun {
        return None;
    }
    let expected = plural_noun(noun);
    if expected.eq_ignore_ascii_case(set.trim()) {
        return None;
    }
    Some(format!(
        "the doc and name say `{expected}`, the body tests `{set}`"
    ))
}

/// The doc gate with the source at hand: a local-class sentence is judgeable
/// by its function's name and set, which the doc alone cannot show.
pub fn has_judgeable_doc_in(doc: &str, source: &str, name: &str) -> bool {
    if has_judgeable_return_predicate(doc) {
        return true;
    }
    let Some((rest, _)) = return_cue_rest(doc) else {
        return false;
    };
    let Some((body, _)) = body_return_predicate(source, name) else {
        return false;
    };
    local_class_doc(&rest, &body, name)
}

/// A last-segment doc ("the last dot-separated segment of `X` starts with
/// `Y`") states the `X.rsplit(SEP)…starts_with(Y)` body. Both sides are
/// parsed, so a different receiver, separator, or literal refuses.
fn last_segment_doc(rest: &str, body: &str) -> bool {
    if last_segment_shape(body).is_none() {
        return false;
    }
    let rest = match rest.find(". ") {
        Some(at) => &rest[..at],
        None => rest.trim_end_matches('.').trim_end(),
    };
    let Some(canonical) = atom_canonical(rest) else {
        return false;
    };
    normalize_atom(&canonical) == normalize_atom(body)
}

fn presence_cue(outside: &str) -> Option<bool> {
    let text = outside.to_lowercase();
    let clause = text.split('.').next().unwrap_or(&text);
    let clause = collapse_space(clause);
    let clause = clause
        .strip_prefix("when ")
        .or_else(|| clause.strip_prefix("if "))
        .unwrap_or(&clause)
        .trim();
    match clause {
        "is present" | "is some" | "exists" | "is found" | "is available" => Some(true),
        "is absent" | "is none" | "does not exist" | "is missing" => Some(false),
        _ => None,
    }
}

fn collapse_space(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

const RETURN_TRUE_CUES: [&str; 12] = [
    "returns `true` iff",
    "returns `true` if",
    "returns `true` when",
    "returns true iff",
    "returns true if",
    "returns true when",
    // A Result's success condition, the writer's own form.
    "returns `ok` when",
    "returns ok when",
    // The derived-contract writer states a presence condition this way for an
    // Option return. The sentences are the engine's own, so the reader must
    // read its writer's vocabulary; the comparator is the same
    // `condition_agrees`.
    "returns the value when",
    "returns the value if",
    "returns `some` when",
    "returns some when",
];

/// Whether a doc states a boolean return predicate in the checker's
/// fragment — a `returns true` guard carrying its condition. Callers
/// that scan for contract-shaped docs engage only this fragment (plus
/// explicit Panics/Safety/Errors sections): a non-boolean return
/// description is another judge's fragment, never a refusal here.
pub fn states_return_predicate(doc: &str) -> bool {
    let lower = doc.to_ascii_lowercase();
    RETURN_TRUE_CUES.iter().any(|cue| lower.contains(cue))
}

/// The text after a `returns true when/if/iff` cue, joined over wrapped
/// doc lines until the sentence period. `None` when no cue is present.
fn return_cue_rest(doc: &str) -> Option<(String, usize)> {
    let lines: Vec<&str> = doc.lines().collect();
    let strip = |line: &str| {
        line.trim()
            .trim_start_matches("///")
            .trim_start_matches("//!")
            .trim_start_matches('*')
            .trim()
            .to_string()
    };
    for (index, line) in lines.iter().enumerate() {
        let text = strip(line);
        let lower = text.to_ascii_lowercase();
        let cue = RETURN_TRUE_CUES
            .iter()
            .find_map(|needle| lower.find(needle).map(|at| (at, needle.len())));
        let Some((cue, cue_len)) = cue else {
            continue;
        };
        // The sentence may wrap: join until the period so a threshold on the
        // next doc line is still part of the same claim.
        let mut rest = text[cue + cue_len..].to_string();
        let mut next = index + 1;
        while next < lines.len() && !rest.trim_end().ends_with('.') {
            let continuation = strip(lines[next]);
            if continuation.is_empty() {
                break;
            }
            rest.push(' ');
            rest.push_str(&continuation);
            next += 1;
        }
        return Some((rest, index));
    }
    None
}

/// Whether a predicate rest is code-shaped: a comparison operator or a
/// boolean join, the fragment the checker compares. Prose conditions
/// ("the complex changed") carry none of these and state no predicate
/// the checker can judge — they are another judge's fragment.
fn code_shaped(rest: &str) -> bool {
    rest.contains('<')
        || rest.contains('>')
        || rest.contains('=')
        || rest.contains("&&")
        || rest.contains("||")
}

/// Whether a doc's boolean return predicate is judgeable: a cue whose
/// condition is fenced or code-shaped. A prose condition behind a cue
/// ("returns true when the complex changed") states internal state no
/// param predicate can express; engaging it would publish a refusal
/// for a shape outside the fragment, so scans disengage instead.
/// The doc states a **prose** condition the condition organ reads: a return
/// cue, no fenced expression, no `# Panics`/`# Safety` section, and at least
/// one fact (a method, a comparison, or a presence). This is the class the
/// organ satisfies; the contract scan uses it to tag the proof, so the pack
/// can measure the organ separately from the panic/guard laws.
pub fn is_prose_condition(doc: &str) -> bool {
    let lower = doc.to_lowercase();
    if lower.contains("# panics") || lower.contains("# safety") {
        return false;
    }
    // The organ's path is exactly the one where the return-predicate law has no
    // closed expression to compare: no cue at all, or a partial cue whose prose
    // part the organ reads. A doc with a closed fenced predicate is the
    // predicate law's, not the organ's.
    match doc_return_predicate(doc) {
        Ok(None) => true,
        Ok(Some(found)) => found.partial,
        Err(_) => false,
    }
}

pub fn has_judgeable_return_predicate(doc: &str) -> bool {
    // A `# Panics`/`# Safety` section is a guard obligation, not a return.
    let lower = doc.to_lowercase();
    if lower.contains("# panics") || lower.contains("# safety") {
        return false;
    }
    // A declared value mechanism is judgeable by the value law, even though it
    // has no boolean cue.
    if has_value_return_cue(doc) {
        return true;
    }
    return_cue_rest(doc).is_some_and(|(rest, _)| {
        if !fenced_spans(&rest).is_empty() || code_shaped(&rest) {
            return true;
        }
        // A prose condition the condition organ can read (a quantifier over
        // elements, or a stated comparison) is judgeable: the organ either
        // satisfies it or the check refuses. Measured on the rustdoc gold:
        // this engages the `Returns true if any elements are NaN` family.
        let facts = doc_condition_facts(&rest);
        !facts.methods.is_empty()
            || facts.compare.is_some()
            || facts.presence.is_some()
            || facts.membership.is_some()
    })
}

/// The doc's return predicate: `returns true if <fenced expr>`, or prose with
/// fenced thresholds. A prose condition behind the cue is out of
/// fragment (`Ok(None)`); a code-shaped but unfenced one is the named
/// refusal below.
fn doc_return_predicate(doc: &str) -> Result<Option<DocPredicate>, String> {
    // A `# Panics`/`# Safety` section is a *guard* obligation: its `if` is a
    // condition on a panic site, not on the returned value. Reading it as a
    // return predicate proves a delegator falsely (measured: a body of
    // `cleave(energy)` returning bool "satisfied" a panic claim). The guard law
    // judges those sections against the body's `assert!`.
    let lower = doc.to_lowercase();
    if lower.contains("# panics") || lower.contains("# safety") {
        return Ok(None);
    }
    let Some((rest, at)) = return_cue_rest(doc) else {
        return Ok(None);
    };
    let spans = fenced_spans(&rest);
    if spans.is_empty() {
        return if code_shaped(&rest) {
            Err("the doc predicate is not a fenced expression".to_string())
        } else {
            Ok(None)
        };
    }
    let outside = outside_fences(&rest);
    let whole = spans.len() == 1
        && outside
            .chars()
            .all(|ch| ch.is_whitespace() || ch.is_ascii_punctuation());
    Ok(Some(DocPredicate {
        expr: if whole {
            spans[0].clone()
        } else {
            spans.join(" || ")
        },
        line: at + 1,
        partial: !whole,
    }))
}

/// Only a shared-lhs/op threshold with a different value is a finding in a
/// partial doc; a doc atom that the body spells differently is `Unknown`.
fn partial_difference(doc: &Pred, body: &Pred) -> Option<String> {
    let mut doc_leaves = Vec::new();
    let mut body_leaves = Vec::new();
    flatten_or(doc, &mut doc_leaves);
    flatten_or(body, &mut body_leaves);
    for doc_leaf in &doc_leaves {
        for body_leaf in &body_leaves {
            if let (
                Pred::Threshold {
                    lhs: dl,
                    op: do_,
                    value: dv,
                },
                Pred::Threshold {
                    lhs: bl,
                    op: bo,
                    value: bv,
                },
            ) = (doc_leaf, body_leaf)
                && dl == bl
                && do_ == bo
                && dv != bv
            {
                return Some(format!("`{dl}`: the doc says `{dv}`, the body says `{bv}`"));
            }
        }
    }
    None
}

/// The body's returned predicate: the tail expression (multi-line
/// chains and bracket-led literals joined), a final `return <expr>;`,
/// or the single binding the tail names. The line is the binding
/// line, not the `fn` line and not the tail.
fn body_return_predicate(source: &str, name: &str) -> Option<(String, usize)> {
    // Prefer the LAST definition of the name (a helper may share it);
    // fall back to the first when there is only one.
    let at = definition_offset(source, name)?;
    let open = at + source[at..].find('{')?;
    let close = matching_brace_ignoring_comments(source, open)?;
    let body = &source[open + 1..close];
    let body_line = source[..open + 1].matches('\n').count() + 1;
    let lines: Vec<&str> = body.lines().collect();
    let _tail_at = lines.iter().rposition(|line| {
        let line = line.trim();
        !line.is_empty() && !line.starts_with("//")
    })?;
    // Option/Result early-return form: a body whose guards all
    // `return None`/`return Err(…)` and whose tail constructs
    // `Some(…)`/`Ok(…)` reads as the conjunction of the negated guard
    // conditions — the presence condition. Only pre-loop guards qualify
    // (loop bodies keep their semantics), mirroring the bool form below.
    // A `?` in a Result body propagates an Err and would need an
    // `is_ok()` condition, which this reader does not state; the form
    // refuses rather than spell `is_some()` for a Result.
    let option = source[at..open].contains("-> Option<");
    let result = source[at..open].contains("-> Result<");
    if option || result {
        let mut guards: Vec<String> = Vec::new();
        // `let x = EXPR?;` before the loop is a presence conjunct of its
        // own: the `?` refuses exactly when EXPR is `None`.
        let mut question_parts: Vec<(usize, String)> = Vec::new();
        let mut saw_none = false;
        let mut saw_some = false;
        for (index, line) in lines[.._tail_at].iter().enumerate() {
            let trimmed = line.trim();
            if trimmed == "return None;" || (result && trimmed.starts_with("return Err(")) {
                saw_none = true;
            }
            if trimmed.starts_with("let ")
                && trimmed.ends_with("?;")
                && !trimmed.contains("else")
                && let Some(eq) = trimmed.find('=')
            {
                let expr = trimmed[eq + 1..].trim().trim_end_matches("?;").trim();
                if !expr.is_empty() {
                    // A `?` on a Result exits on `Err`, so the success
                    // condition is `is_ok()`; an Option keeps `is_some()`.
                    let presence = if result { "is_ok()" } else { "is_some()" };
                    question_parts.push((index, format!("{expr}.{presence}")));
                    if result {
                        saw_none = true;
                    }
                }
            }
            // A `Some(...)` construction anywhere before the tail counts:
            // a loop may assign `best = Some(region)` rather than return
            // the tail directly.
            if trimmed.contains("Some(") || (result && trimmed.contains("Ok(")) {
                saw_some = true;
            }
            if let Some(cond) = trimmed
                .strip_suffix('{')
                .and_then(|head| head.strip_prefix("if "))
            {
                guards.push(cond.trim().to_string());
            }
            if trimmed.starts_with("let Some(")
                && let Some(eq) = trimmed.find(") = ")
            {
                let callee = trimmed[eq + 4..].trim_end_matches(" else {").trim();
                if !callee.is_empty() {
                    guards.push(format!("{callee}.is_some()"));
                }
            }
        }
        let loop_at = lines[.._tail_at]
            .iter()
            .position(|line| line.trim_start().starts_with("for "));
        let pre_loop = &lines[..loop_at.unwrap_or(_tail_at)];
        let guards_pre_loop: Vec<String> = guards
            .iter()
            .filter(|guard| pre_loop.iter().any(|line| line.contains(guard.as_str())))
            .cloned()
            .collect();
        // The tail itself may be the `Some(...)`: a single-guard body
        // `if g { return None } Some(x)` constructs its value after the
        // guard, not in a pre-tail block.
        let tail_is_some = lines
            .get(_tail_at)
            .map(|line| {
                let line = line.trim();
                line.starts_with("Some(") || (result && line.starts_with("Ok("))
            })
            .unwrap_or(false);
        let question_pre_loop: Vec<String> = question_parts
            .into_iter()
            .filter(|(index, _)| *index < loop_at.unwrap_or(_tail_at))
            .map(|(_, part)| part)
            .collect();
        if saw_none
            && (saw_some || tail_is_some)
            && (!guards_pre_loop.is_empty() || !question_pre_loop.is_empty())
        {
            let mut parts: Vec<String> = question_pre_loop;
            parts.extend(guards_pre_loop.iter().map(|g| format!("!({g})")));
            return Some((parts.join(" && "), body_line));
        }
    }
    // Early-return guard form, read on the original lines (the join
    // below would collapse the whole body into one line): a bool body
    // with a literal tail whose every early exit returns the opposite
    // literal reads as the conjunction of the negated guard conditions.
    // `for` bodies keep their loop semantics and never qualify.
    {
        let tail_trim = lines[_tail_at].trim().trim_end_matches(';').trim();
        let tail_value = tail_trim
            .strip_prefix("return ")
            .map(str::trim)
            .unwrap_or(tail_trim)
            .trim_end_matches(';')
            .trim();
        if matches!(tail_value, "true" | "false") && source[at..open].contains("-> bool") {
            let opposite = format!(
                "return {};",
                if tail_value == "true" {
                    "false"
                } else {
                    "true"
                }
            );
            let mut guards: Vec<String> = Vec::new();
            for line in &lines[.._tail_at] {
                let trimmed = line.trim();
                if let Some(cond) = trimmed
                    .strip_suffix('{')
                    .and_then(|head| head.strip_prefix("if "))
                {
                    guards.push(cond.trim().to_string());
                }
                if trimmed.starts_with("let Some(")
                    && let Some(eq) = trimmed.find(") = ")
                {
                    let callee = trimmed[eq + 4..].trim_end_matches(" else {").trim();
                    if !callee.is_empty() {
                        guards.push(format!("{callee}.is_some()"));
                    }
                }
            }
            let loop_at = lines[.._tail_at]
                .iter()
                .position(|line| line.trim_start().starts_with("for "));
            let saw_opposite = lines[.._tail_at]
                .iter()
                .take(loop_at.unwrap_or(_tail_at))
                .any(|line| line.trim() == opposite);
            if saw_opposite && !guards.is_empty() {
                let mut parts: Vec<String> = guards.iter().map(|g| format!("!({g})")).collect();
                if tail_value == "false" {
                    parts.push("false".to_string());
                }
                return Some((parts.join(" && "), body_line));
            }
        }
    }
    // The tail may be a multi-line chain (`x\n .method()`) or a
    // bracket-led literal followed by its chain: join continuation
    // lines (starting with `.`) and lines following a line that ends
    // with `[` or `,` inside an unterminated bracket, so the predicate
    // reads as one expression. The tail index is then recomputed on
    // the joined lines (joining shifts indices).
    fn bracket_depth(text: &str) -> i32 {
        text.chars().fold(0, |depth, ch| match ch {
            '[' | '(' | '{' => depth + 1,
            ']' | ')' | '}' => depth - 1,
            _ => depth,
        })
    }
    let mut joined: Vec<String> = Vec::new();
    let mut depth = 0i32;
    for line in &lines {
        let trimmed = line.trim();
        // A continuation line starts with a method chain, a conjunction, or a
        // disjunction: a multi-line `a || b` is one predicate, not its last
        // operand (measured: `is_materialized` read as `|| self.shared...`).
        let continues = depth > 0
            || trimmed.starts_with('.')
            || trimmed.starts_with("&&")
            || trimmed.starts_with("||");
        depth = (depth + bracket_depth(line)).max(0);
        if continues && let Some(last) = joined.last_mut() {
            let last: &mut String = last;
            if !last.ends_with(' ') && !trimmed.starts_with('.') {
                last.push(' ');
            }
            last.push_str(trimmed);
        } else {
            joined.push(line.to_string());
        }
    }
    let lines: Vec<&str> = joined.iter().map(String::as_str).collect();
    let tail_at = lines
        .iter()
        .rposition(|line| {
            let line = line.trim();
            !line.is_empty() && !line.starts_with("//")
        })
        .unwrap_or(0);
    let tail_line = lines[tail_at].trim().trim_end_matches(';').trim();
    // A final `return <expr>;` in a bool-returning body names the same
    // predicate as a tail expression; only when it is the body's last
    // non-empty line (early returns keep their guarded shape).
    let tail = tail_line
        .strip_prefix("return ")
        .map(str::trim)
        .unwrap_or(tail_line)
        .trim_end_matches(';')
        .trim();
    // Guarded tail: `if C { return false; } <tail>` with no other return
    // before the tail reads as `!(C) && tail` — the negated guard is a
    // conjunct, never dropped. A tuple let-else guard
    // (`let (Some(a), Some(b)) = (E1, E2) else { return false; };`) adds
    // each RHS presence as a conjunct and substitutes the bindings into
    // the tail, so a rebound name is never read as the parameter it
    // shadows. Only the joined single-line forms qualify, and any other
    // return/loop/match before the tail refuses.
    if source[at..open].contains("-> bool") && !matches!(tail, "true" | "false") {
        fn split_top_commas(text: &str) -> Vec<String> {
            let mut out = Vec::new();
            let mut depth = 0i32;
            let mut start = 0usize;
            for (at, ch) in text.char_indices() {
                match ch {
                    '(' | '[' => depth += 1,
                    ')' | ']' => depth -= 1,
                    ',' if depth == 0 => {
                        out.push(text[start..at].trim().to_string());
                        start = at + 1;
                    }
                    _ => {}
                }
            }
            out.push(text[start..].trim().to_string());
            out
        }
        fn let_else_bindings(t: &str) -> Option<Vec<(String, String)>> {
            let inner = t
                .strip_prefix("let (")?
                .strip_suffix(" else { return false; };")?;
            let (pat, rhs) = inner.split_once(") = (")?;
            let pats = split_top_commas(pat);
            let rhss = split_top_commas(rhs.strip_suffix(')')?);
            if pats.is_empty() || pats.len() != rhss.len() {
                return None;
            }
            let mut out = Vec::new();
            for (p, r) in pats.iter().zip(rhss.iter()) {
                let name = p.trim().strip_prefix("Some(")?.strip_suffix(')')?.trim();
                if name.is_empty()
                    || !name
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                {
                    return None;
                }
                out.push((name.to_string(), r.trim().to_string()));
            }
            Some(out)
        }
        let mut parts: Vec<String> = Vec::new();
        let mut true_guards: Vec<String> = Vec::new();
        let mut bindings: Vec<(String, String)> = Vec::new();
        let mut clean = true;
        for line in &lines[..tail_at] {
            let t = line.trim();
            if t.is_empty() || t.starts_with("//") {
                continue;
            }
            if let Some(cond) = t
                .strip_prefix("if ")
                .and_then(|head| head.strip_suffix(" { return true; }"))
            {
                true_guards.push(cond.trim().to_string());
                continue;
            }
            if let Some(cond) = t
                .strip_prefix("if ")
                .and_then(|head| head.strip_suffix(" { return false; }"))
            {
                // `!(C)` for a positive guard; a guard already spelled
                // `!C` negates to `C` itself (no double negation).
                let cond = cond.trim();
                parts.push(match cond.strip_prefix('!') {
                    Some(rest) if !rest.starts_with('(') => rest.trim().to_string(),
                    _ => format!("!({cond})"),
                });
                continue;
            }
            if let Some(found) = let_else_bindings(t) {
                for (name, rhs) in &found {
                    parts.push(format!("{rhs}.is_some()"));
                    bindings.push((name.clone(), rhs.clone()));
                }
                continue;
            }
            if t.contains("return")
                || t.starts_with("for ")
                || t.starts_with("while ")
                || t.starts_with("match ")
            {
                clean = false;
                break;
            }
        }
        if clean && (!parts.is_empty() || !true_guards.is_empty()) {
            // Simultaneous substitution: a rebound name is its RHS
            // expression, never the shadowed parameter — applied to the
            // tail and to every true-guard condition alike.
            let substitute = |text: &str| -> String {
                let mut substituted = String::new();
                let mut current = String::new();
                for ch in text.chars() {
                    if ch.is_ascii_alphanumeric() || ch == '_' {
                        current.push(ch);
                    } else {
                        if let Some((_, rhs)) = bindings.iter().find(|(name, _)| name == &current) {
                            substituted.push_str(rhs);
                        } else {
                            substituted.push_str(&current);
                        }
                        current.clear();
                        substituted.push(ch);
                    }
                }
                if let Some((_, rhs)) = bindings.iter().find(|(name, _)| name == &current) {
                    substituted.push_str(rhs);
                } else {
                    substituted.push_str(&current);
                }
                substituted
            };
            parts.push(substitute(tail));
            let rest = parts.join(" && ");
            if true_guards.is_empty() {
                return Some((rest, body_line));
            }
            // `if C { return true; } REST` ≡ `C || REST`.
            let true_parts: Vec<String> = true_guards
                .iter()
                .map(|guard| format!("({})", substitute(guard)))
                .collect();
            return Some((format!("{} || {rest}", true_parts.join(" || ")), body_line));
        }
    }
    if tail
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        // The tail is a local bound once by a simple `let`; a `mut` local, a
        // second binding, or a later assignment means the name is not a fixed
        // value (measured: `let total = …sum(); total += 1; total` proved the
        // chain, ignoring the mutation).
        let mut hits = 0usize;
        let mut found = None;
        for (at, line) in lines[..tail_at].iter().enumerate() {
            let line = line.trim();
            if line.starts_with(&format!("let mut {tail} = ")) {
                return None;
            }
            if let Some(value) = line.strip_prefix(&format!("let {tail} = ")) {
                hits += 1;
                let value = value.trim().trim_end_matches(';').trim();
                if !value.is_empty() {
                    found = Some((value.to_string(), body_line + at));
                }
            }
            for op in ["=", "+=", "-=", "*=", "/="] {
                if line.starts_with(&format!("{tail} {op}")) {
                    return None;
                }
            }
        }
        if hits == 1 {
            return found;
        }
        return None;
    }
    Some((tail.to_string(), body_line + tail_at))
}

/// The body's returned predicate text and its line: the exported form of
/// `body_return_predicate` for projections that compare a doc condition
/// against the body in predicate space (doc-drift).
pub fn returned_predicate(source: &str, name: &str) -> Option<(String, usize)> {
    body_return_predicate(source, name)
}

/// How a doc condition and a body predicate compare. `Incomparable` is a
/// named non-verdict: the forms share no structure a difference could be
/// stated in, so neither agreement nor drift is claimed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PredicateComparison {
    Agree,
    Differ(String),
    Incomparable(String),
}

// ---------------------------------------------------------------------------
// The doc-condition organ: a prose condition and a code expression are
// normalized to the same three facts, then compared.
//
// Measured on the 13-row rustdoc gold (`crates/rheo-host/tests/
// doc_law_ablation.rs`): it lifts the engine's own agreement from 1/10 to 4/10
// with **zero false agreements and zero body-swap survivors**. That is below
// the 9/10 bar, so it is a *fallback* used only where no fenced expression
// exists, and a `Differ` is a refusal, never a finding.

/// A doc's quantifier over the elements it describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantifier {
    Plain,
    Any,
    All,
}

/// The facts both sides are normalized to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionFacts {
    pub quantifier: Quantifier,
    /// Predicate methods (`elements are NaN` -> `is_nan`).
    pub methods: BTreeSet<String>,
    /// A comparison: the operator and its bound.
    pub compare: Option<(&'static str, String)>,
    /// The value's presence: an absent value (`None`/`empty`/`nothing`).
    pub presence: Option<Presence>,
    /// A set membership: `(set, member)` from `SET.contains(x)` or
    /// "`SET` contains the x". The one atom a table predicate states.
    pub membership: Option<(String, String)>,
}

/// The value's presence: an absent value (`None`/`empty`/`nothing`) or a
/// present one (`Some`, \"not empty\"). Polarity is part of the fact: a
/// negated emptiness is presence, not absence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Absent,
    Present,
}

fn condition_identifier(token: &str) -> String {
    token
        .chars()
        .filter(|ch| ch.is_alphanumeric() || *ch == '_')
        .collect()
}

/// The bound segment of a comparison operand: a dotted or pathed operand
/// (`self.original_checks`, `Self::PURE`) is judged by its last segment —
/// the same reduction the body side applies — so the doc's worded bound
/// and the body's bound are one identity.
fn bound_segment(token: &str) -> String {
    let token = token.trim_end_matches(['.', ',', ';', ':']);
    // A decimal is one token: `1.0` is not the segment `0`. The canonical
    // number also normalizes `1.80` and a trailing period.
    if let Some(value) = canonical_number(token) {
        return value;
    }
    let segment = token
        .rsplit(['.', ':'])
        .find(|segment| !segment.is_empty())
        .unwrap_or(token);
    condition_identifier(segment)
}

/// The doc side of the condition.
pub fn doc_condition_facts(text: &str) -> ConditionFacts {
    let lower = text.to_lowercase().replace('`', "");
    // "PRONOUNS contains the token" is a set membership, one atom.
    let membership = lower.split_once(" contains ").and_then(|(set, member)| {
        let set = set.trim();
        let member = member
            .trim()
            .trim_end_matches('.')
            .trim_start_matches("the ")
            .trim()
            .trim_matches('"');
        (!set.is_empty() && !member.is_empty()).then(|| (set.to_string(), member.to_string()))
    });
    let words: Vec<&str> = lower.split_whitespace().collect();
    // The quantifier is the element-quantified form (`any elements`, `all of
    // the elements`), not the existential `any more bytes`.
    let quantified = lower.contains("any elements")
        || lower.contains("any of the elements")
        || lower.contains("any of its elements")
        || lower.contains("all elements")
        || lower.contains("all of the elements")
        || lower.contains("all the elements")
        || lower.contains("every element");
    let quantifier = if quantified && lower.contains("any") {
        Quantifier::Any
    } else if quantified {
        Quantifier::All
    } else {
        Quantifier::Plain
    };
    let mut methods = BTreeSet::new();
    if let Some(rest) = lower.split("elements are ").nth(1) {
        let adjective = condition_identifier(rest.split_whitespace().next().unwrap_or(""));
        if !adjective.is_empty() {
            methods.insert(format!("is_{adjective}"));
        }
    }
    // A fenced predicate call in the doc (`ch.is_alphanumeric()`) names
    // its method exactly: `.is_<word>(` contributes that method.
    for (at, _) in lower.match_indices(".is_") {
        let rest = &lower[at + 4..];
        let name: String = rest
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .collect();
        if !name.is_empty() && rest[name.len()..].starts_with('(') {
            methods.insert(format!("is_{name}"));
        }
    }
    // The natural phrasings of a comparison are the same relation: `more
    // than 1` is `> 1`, `at least 2` is `>= 2`. A worded doc is a contract,
    // not code, so the reader supplies the operator.
    let word_compare: Option<(&'static str, String)> = [
        ("less than or equal to", "<="),
        ("greater than or equal to", ">="),
        ("no more than", "<="),
        ("no less than", ">="),
        ("more than", ">"),
        ("at least", ">="),
        ("at most", "<="),
        ("not equal to", "!="),
        ("less than", "<"),
        ("greater than", ">"),
        ("equal to", "=="),
    ]
    .iter()
    .find_map(|(phrase, op)| {
        lower.split_once(phrase).map(|(_, rest)| {
            let bound = rest
                .split_whitespace()
                .map(bound_segment)
                .rev()
                .find(|word| !word.is_empty())
                .unwrap_or_default();
            (*op, bound)
        })
    });
    // A doc may quote the comparison as code (`count_numbers(&lower) >= 2`):
    // the writer emits the body's own expression, so the reader must be able
    // to read what the writer writes.
    let symbolic_compare: Option<(&'static str, String)> = if word_compare.is_some() {
        None
    } else {
        ["<=", ">=", "==", "!=", "<", ">"].iter().find_map(|op| {
            lower.split_once(op).map(|(_, rest)| {
                let bound = rest
                    .split_whitespace()
                    .next()
                    .map(bound_segment)
                    .unwrap_or_default();
                (*op, bound)
            })
        })
    };
    let compare = word_compare.or(symbolic_compare);
    // Polarity-aware presence: "not empty" is presence, plain "empty" is
    // absence. Words are punctuation-trimmed first ("empty." at a sentence
    // end is still the word `empty`).
    let clean: Vec<String> = words
        .iter()
        .map(|word| {
            word.trim_matches(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '-'))
                .to_string()
        })
        .collect();
    let negated_empty = clean
        .windows(2)
        .any(|pair| pair[0] == "not" && pair[1] == "empty")
        || clean
            .iter()
            .any(|word| matches!(word.as_str(), "nonempty" | "non-empty" | "notempty"));
    let presence = if negated_empty {
        Some(Presence::Present)
    } else if clean
        .iter()
        .any(|word| matches!(word.as_str(), "none" | "nothing" | "empty"))
    {
        Some(Presence::Absent)
    } else {
        None
    };
    ConditionFacts {
        quantifier,
        methods,
        compare,
        presence,
        membership,
    }
}

/// A method comparison (`cmple`) spells the operator it is.
fn call_operator(name: &str) -> Option<&'static str> {
    match name {
        "cmple" => Some("<="),
        "cmpge" => Some(">="),
        "cmplt" => Some("<"),
        "cmpgt" => Some(">"),
        "cmpeq" => Some("=="),
        "cmpne" => Some("!="),
        _ => None,
    }
}

/// The body side of the condition.
pub fn body_condition_facts(expr: &str) -> ConditionFacts {
    // `SET.contains(&x)` is a set membership, one atom.
    let membership = expr.split_once(".contains(").and_then(|(set, rest)| {
        let set = set
            .trim()
            .rsplit([' ', '(', '!'])
            .next()
            .unwrap_or(set)
            .trim();
        // The member is the argument inside the balanced parens — a call
        // argument (`contains(&first_word(text).as_str())`) keeps its own
        // closing paren, which a naive trim would eat.
        let mut depth = 1i32;
        let mut close_at = None;
        for (at, ch) in rest.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close_at = Some(at);
                        break;
                    }
                }
                _ => {}
            }
        }
        let member = close_at.map(|at| &rest[..at]).unwrap_or(rest);
        let member = member
            .trim()
            .trim_start_matches('&')
            .trim_start_matches("mut ")
            .trim()
            .trim_matches('"');
        (!set.is_empty() && !member.is_empty()).then(|| (set.to_string(), member.to_string()))
    });
    // `MAP.contains_key(&normalize(x))` is the same membership over a map
    // key: the member is the normalized argument's identity.
    let membership = membership.or_else(|| {
        expr.split_once(".contains_key(").and_then(|(set, rest)| {
            let set = set
                .trim()
                .rsplit([' ', '(', '!'])
                .next()
                .unwrap_or(set)
                .trim()
                .rsplit('.')
                .next()
                .unwrap_or(set)
                .trim();
            let member = rest
                .trim_end_matches(')')
                .trim()
                .trim_start_matches('&')
                .trim_start_matches("mut ")
                .trim()
                .trim_matches('"');
            let member = match member.rfind("normalize(") {
                Some(at) => member[at + "normalize(".len()..]
                    .trim_end_matches(')')
                    .trim(),
                None => member,
            };
            (!set.is_empty() && !member.is_empty()).then(|| (set.to_string(), member.to_string()))
        })
    });
    let quantifier = if expr.contains("||") || expr.contains(".any()") {
        Quantifier::Any
    } else if expr.contains("&&") || expr.contains(".all()") {
        Quantifier::All
    } else {
        Quantifier::Plain
    };
    let mut methods = BTreeSet::new();
    let mut compare = None;
    let mut presence = None;
    let bytes = expr.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        // The walker advances by bytes; a multi-byte character (an em-dash in
        // prose, a Unicode identifier) must not leave the index inside a char.
        if !expr.is_char_boundary(index) {
            index += 1;
            continue;
        }
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            let name = &expr[start..index];
            if expr.as_bytes().get(index) == Some(&b'(') {
                if let Some(op) = call_operator(name) {
                    if let Some(close) = expr[index..].find(')').map(|at| index + at) {
                        let argument = expr[index + 1..close].trim();
                        let bound = argument
                            .rsplit(['(', ':', ' '])
                            .next()
                            .map(condition_identifier)
                            .unwrap_or_default();
                        compare = Some((op, bound));
                    }
                } else if name.starts_with("is_") {
                    methods.insert(name.to_string());
                }
            }
            continue;
        }
        let rest = &expr[index..];
        for (symbol, op) in [
            ("<=", "<="),
            (">=", ">="),
            ("==", "=="),
            ("!=", "!="),
            ("<", "<"),
            (">", ">"),
        ] {
            if let Some(tail) = rest.strip_prefix(symbol) {
                let bound = tail
                    .trim_start_matches(|ch: char| {
                        ch.is_whitespace() || ch == '&' || ch == '\'' || ch == '"'
                    })
                    .split(|ch: char| {
                        !(ch.is_alphanumeric() || ch == '_' || ch == '.' || ch == ':')
                    })
                    .next()
                    .map(bound_segment)
                    .unwrap_or_default();
                compare = Some((op, bound));
                index += symbol.len();
                break;
            }
        }
        index += 1;
    }
    if expr.contains("None") || expr.contains("is_none()") || expr.contains("is_empty()") {
        presence = Some(Presence::Absent);
    }
    // Polarity: a negated emptiness/none test is presence, a negated
    // presence test is absence. Single-atom bodies only — a compound body
    // has no single presence fact.
    let trimmed = expr.trim();
    let negated_single = trimmed.starts_with('!')
        && !trimmed.starts_with("!=")
        && !trimmed[1..].contains("&&")
        && !trimmed[1..].contains("||");
    if negated_single && (trimmed.contains("is_empty()") || trimmed.contains("is_none()")) {
        presence = Some(Presence::Present);
    } else if negated_single && trimmed.contains("is_some()") {
        presence = Some(Presence::Absent);
    } else if presence.is_none() && expr.contains(".is_some()") {
        presence = Some(Presence::Present);
    }
    ConditionFacts {
        quantifier,
        methods,
        compare,
        presence,
        membership,
    }
}

/// Top-level `||` disjuncts of an expression (depth-aware).
fn split_top_disjuncts(condition: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let bytes = condition.as_bytes();
    let mut at = 0usize;
    while at + 1 < bytes.len() {
        match bytes[at] {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            b'|' if depth == 0 && bytes[at + 1] == b'|' => {
                out.push(condition[start..at].trim().to_string());
                start = at + 2;
                at += 1;
            }
            _ => {}
        }
        at += 1;
    }
    out.push(condition[start..].trim().to_string());
    out.retain(|atom| !atom.is_empty());
    out
}

/// Every membership a doc restates, split on ` or `: the disjunction-aware
/// counterpart of the single membership fact.
fn doc_memberships_of(text: &str) -> Vec<(String, String)> {
    let lower = text.to_lowercase().replace('`', "");
    lower
        .split(" or ")
        .filter_map(|part| {
            let (set, member) = part.split_once(" contains ")?;
            let set = set.trim();
            let member = member
                .trim()
                .trim_end_matches('.')
                .trim_start_matches("the ")
                .trim()
                .trim_matches('"');
            (!set.is_empty() && !member.is_empty()).then(|| (set.to_string(), member.to_string()))
        })
        .collect()
}

/// Opposite presence polarity on the same identifier: the doc says `X is
/// nonempty` and the body tests `X.is_empty()`. A different receiver stays
/// Unknown; only a shared identifier is a two-citation finding.
fn presence_polarity_difference(doc: &str, body: &str) -> Option<String> {
    let doc_facts = doc_condition_facts(doc);
    let body_facts = body_condition_facts(body);
    let (Some(doc_presence), Some(body_presence)) = (doc_facts.presence, body_facts.presence)
    else {
        return None;
    };
    if doc_presence == body_presence {
        return None;
    }
    let identifier = |word: &str| {
        word.trim_matches(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
            .to_lowercase()
    };
    let doc_words: std::collections::BTreeSet<String> = doc
        .split_whitespace()
        .map(identifier)
        .filter(|word| word.len() >= 3 && !matches!(word.as_str(), "the" | "and" | "not"))
        .collect();
    let shared = body
        .split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .map(str::to_lowercase)
        .any(|word| doc_words.contains(&word));
    if !shared {
        return None;
    }
    Some(format!(
        "doc says `{}` but body returns `{}`",
        doc.trim().trim_end_matches('.'),
        body.trim()
    ))
}

/// Do the doc's condition and the body's expression state one condition?
/// A plain doc accepts any quantifier; a stated comparison must match; a doc
/// with no method, quantifier, or comparison never agrees (no vacuous proof).
pub fn condition_agrees(doc: &str, body: &str) -> bool {
    let doc_text = doc;
    let body_text = body;
    let doc = doc_condition_facts(doc);
    let body = body_condition_facts(body);
    if doc.quantifier != Quantifier::Plain && doc.quantifier != body.quantifier {
        return false;
    }
    if !doc.methods.is_empty() && !doc.methods.is_subset(&body.methods) {
        return false;
    }
    // The fact model states one presence polarity, not one per receiver. A
    // doc with two presence atoms (`adapter is present and its language is
    // present`) makes the single fact ambiguous: mutating the first to
    // "absent" still proved, so the pair refuses instead.
    let body_presence =
        |text: &str| text.matches(".is_some()").count() + text.matches(".is_none()").count();
    if presence_phrases(doc_text) > 1 || body_presence(body_text) > 1 {
        return false;
    }
    if let Some(presence) = doc.presence
        && body.presence != Some(presence)
    {
        return false;
    }
    // A set membership is judged as the pair (set, member): the doc's noun and
    // the body's borrowed name are one identity. When every disjunct of an
    // `||` body is a membership, the doc must state them all — half a
    // membership disjunction is not the contract either.
    if let Some((doc_set, doc_member)) = &doc.membership {
        let body_parts = split_top_disjuncts(body_text);
        if body_parts.len() > 1 {
            let body_memberships: Vec<(String, String)> = body_parts
                .iter()
                .filter_map(|part| body_condition_facts(part).membership)
                .collect();
            if body_memberships.len() == body_parts.len() {
                let norm = |pairs: &[(String, String)]| {
                    pairs
                        .iter()
                        .map(|(set, member)| {
                            (
                                set.to_lowercase(),
                                member.trim_start_matches('&').trim().to_string(),
                            )
                        })
                        .collect::<std::collections::BTreeSet<_>>()
                };
                return norm(&doc_memberships_of(doc_text)) == norm(&body_memberships);
            }
        }
        return body.membership.as_ref().is_some_and(|(set, member)| {
            set.eq_ignore_ascii_case(doc_set)
                && member.trim_start_matches('&') == doc_member.trim_start_matches('&')
        });
    }
    match (&doc.compare, &body.compare) {
        (Some((doc_op, doc_bound)), Some((body_op, body_bound))) => {
            // Disjunction completeness: an `||` body is proved only by a
            // doc stating every method disjunct as well as the comparison
            // — half a disjunction is not the contract.
            let complete = body.quantifier != Quantifier::Any || doc.methods == body.methods;
            // The doc side is lowercased by its reader, so bound identity
            // is case-insensitive (`pure` names `PURE`).
            // The bound is an identity, not a substring: `1.0` does not
            // contain the doc's `0`, and treating it as `> 0` proved a
            // changed threshold.
            complete
                && doc_op == body_op
                && (doc_bound.is_empty() || doc_bound.eq_ignore_ascii_case(body_bound))
        }
        (Some(_), None) => false,
        (None, Some(_)) => {
            // A disjunction body's comparison disjunct must be stated too.
            body.quantifier != Quantifier::Any
                && (!doc.methods.is_empty() || doc.presence.is_some())
        }
        (None, None) => {
            !doc.methods.is_empty() || doc.quantifier != Quantifier::Plain || doc.presence.is_some()
        }
    }
}

/// One spelling for a set-membership atom: `SET.contains(&x)`,
/// `SET.contains(x)`, and "`SET` contains the x" all become
/// `SET.contains(x)`. A member argument that is not a simple name (a call, an
/// expression) is unchanged, so the organ never guesses.
fn table_atom(expr: &str) -> String {
    let expr = expr.trim().trim_matches('`').trim();
    let (set, arg) = if let Some(at) = expr.find(".contains(") {
        (
            expr[..at].trim(),
            expr[at + ".contains(".len()..].trim_end_matches(')').trim(),
        )
    } else if let Some((set, arg)) = expr.split_once(" contains ") {
        (set.trim(), arg.trim())
    } else {
        return expr.to_string();
    };
    let set = set.trim_matches('`').trim();
    let arg = arg
        .trim_matches('`')
        .trim_start_matches('&')
        .trim_start_matches("mut ")
        .trim_start_matches("the ")
        .trim();
    let simple = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
            && !set.is_empty()
    };
    if simple(set) && simple(arg) {
        format!("{set}.contains({arg})")
    } else {
        expr.to_string()
    }
}

/// Compare a doc condition expression with a body predicate expression:
/// equal predicates agree; a shared threshold with a different value (or
/// two structured predicates the full difference can state) differs;
/// otherwise the structural quad fallback compares subject/relation/
/// polarity component-wise — agreement needs every component equal, a
/// difference needs subject and relation shared. Anything else is
/// incomparable rather than guessed.
pub fn compare_predicates(
    doc_expr: &str,
    body_expr: &str,
    is_verb: &dyn Fn(&str) -> bool,
) -> PredicateComparison {
    // A set membership is one atom in two spellings: the body writes
    // `PRONOUNS.contains(&token)`, the doc writes "`PRONOUNS` contains the
    // token". Canonicalize both before the predicate parse; anything else is
    // unchanged.
    let doc_expr = &table_atom(doc_expr);
    let body_expr = &table_atom(body_expr);
    let doc = Pred::parse(doc_expr);
    let body = Pred::parse(body_expr);
    if doc == body {
        return PredicateComparison::Agree;
    }
    if let Some(diff) = partial_difference(&doc, &body) {
        return PredicateComparison::Differ(diff);
    }
    let structured = |pred: &Pred| !matches!(pred, Pred::Leaf(_));
    if structured(&doc)
        && structured(&body)
        && let Some(diff) = predicate_difference(&doc, &body)
    {
        return PredicateComparison::Differ(diff);
    }
    // Legacy single-leaf difference: a code-shaped leaf doc (one token, no
    // prose spaces) against a single-leaf body states a difference the
    // checker has always reported. Prose leaves stay incomparable.
    let mut doc_leaves = Vec::new();
    flatten_or(&doc, &mut doc_leaves);
    let mut body_leaves = Vec::new();
    flatten_or(&body, &mut body_leaves);
    let doc_code_shaped = matches!(&doc, Pred::Leaf(t) if !t.contains(' ') && !t.is_empty());
    // The body side must also be code-shaped (one token) or structured: a
    // whole if-expression as one leaf is not a predicate statement.
    let body_code_shaped = matches!(&body, Pred::Leaf(t) if !t.contains(' ') && !t.is_empty());
    if doc_leaves.len() == 1
        && !body_leaves.is_empty()
        && (doc_code_shaped || structured(&doc))
        && (structured(&body) || body_code_shaped)
        && let Some(diff) = predicate_difference(&doc, &body)
    {
        return PredicateComparison::Differ(diff);
    }
    if let (Some(dq), Some(bq)) = (
        crate::spec::condition_quad(doc_expr, is_verb),
        crate::spec::condition_quad(body_expr, is_verb),
    ) {
        if dq == bq {
            return PredicateComparison::Agree;
        }
        if dq.subject == bq.subject && dq.relation == bq.relation {
            return PredicateComparison::Differ(format!(
                "subject `{}`: doc `{doc_expr}`, body `{body_expr}`",
                dq.subject
            ));
        }
        // Admitted-shape agreement (P8 judgment gate): when the body is
        // an admitted membership/is_some leaf and the doc decomposes,
        // agreement needs a shared content word between the doc object
        // and the body literals/callee — polarity alone is too weak
        // (a subject-swap mutant would agree). Negated with a shared
        // word differs; without a shared word, incomparable.
        let body_words: Vec<String> = body_expr
            .to_ascii_lowercase()
            .split(|ch: char| !ch.is_ascii_alphanumeric())
            .map(str::to_string)
            .filter(|word| word.len() >= 3)
            .collect();
        let subject_consistent = dq.subject == bq.subject
            || dq
                .subject
                .split_whitespace()
                .all(|word| body_words.contains(&word.to_ascii_lowercase()))
            || dq.subject.replace('.', " ") == bq.subject.replace('.', " ");
        let shared_word = dq
            .object
            .split_whitespace()
            .chain(dq.subject.split_whitespace())
            .any(|word| body_words.contains(&word.to_string()));
        // Object consistency: a copula doc does not agree by subject
        // alone — unless the body relation is `present`, the subjects
        // are *exactly* equal, and the object is a noun classification
        // (not an adjective property list like "warm and kindly": a
        // conjunction in the object marks a property list, not a class).
        let object_is_property_list = dq
            .object
            .split_whitespace()
            .any(|word| word.eq_ignore_ascii_case("and"));
        let object_is_adjective = object_is_property_list;
        let object_consistent = !dq.relation.is_empty()
            || (bq.relation == "present" && dq.subject == bq.subject && !object_is_adjective)
            || dq
                .object
                .split_whitespace()
                .any(|word| body_words.contains(&word.to_string()));
        let body_admitted = bq.relation == "contains" || bq.relation == "present";
        if body_admitted && (subject_consistent || shared_word) && object_consistent {
            if dq.negated {
                return PredicateComparison::Differ(format!(
                    "polarity: doc `{doc_expr}`, body `{body_expr}`"
                ));
            }
            return PredicateComparison::Agree;
        }
    }
    PredicateComparison::Incomparable(format!("doc `{doc}`, body `{body}`"))
}

/// `CALL.is_some_and(|v| SET.contains(v))` as `(call, set)`, or `None`:
/// the closure must test membership of its own binder and nothing else.
fn option_membership_shape(body: &str) -> Option<(String, String)> {
    let (call, rest) = body.trim().split_once(".is_some_and(")?;
    let closure = rest.trim().strip_suffix(')')?;
    let inner = closure.strip_prefix('|')?;
    let (params, cond) = inner.split_once('|')?;
    let param = params.trim().trim_start_matches('&').trim();
    let (set, arg) = cond.trim().split_once(".contains(")?;
    let arg = arg.strip_suffix(')')?.trim();
    let arg = arg.trim_start_matches('&').trim();
    if arg != param {
        return None;
    }
    Some((call.trim().to_string(), set.trim().to_string()))
}

/// The option-membership doc: "`SET` contains the value of `CALL`" — the
/// two fenced spans are the set and the call, in that order, and the prose
/// between them says `contains`. Exact span identity, never a guess.
fn option_membership_doc(rest: &str, body: &str) -> bool {
    let Some((call, set)) = option_membership_shape(body) else {
        return false;
    };
    if !rest.contains("contains") {
        return false;
    }
    let spans = fenced_spans(rest);
    spans.len() == 2
        && collapse_space(&spans[0]) == collapse_space(&set)
        && collapse_space(&spans[1]) == collapse_space(&call)
}

/// `OUTER.iter().any(|(_, INNER)| INNER.iter().any(|t| t.as_str() == ARG))`
/// as `(outer, arg)`, or `None`: the inner receiver must be the outer
/// closure's second binder, and the inner body one equality of that
/// binder (optionally `.as_str()`) against the argument.
fn nested_any_shape(body: &str) -> Option<(String, String)> {
    let (outer, rest) = body.trim().split_once(".iter().any(")?;
    let closure = rest.trim().strip_suffix(')')?;
    let inner = closure.strip_prefix('|')?;
    let (params, cond) = inner.split_once('|')?;
    let inner_binder = params
        .trim()
        .trim_start_matches('(')
        .trim_end_matches(')')
        .rsplit(',')
        .next()?
        .trim()
        .trim_start_matches('&')
        .trim();
    if inner_binder.is_empty() || inner_binder == "_" {
        return None;
    }
    let (receiver, rest2) = cond.trim().split_once(".iter().any(")?;
    if receiver.trim() != inner_binder {
        return None;
    }
    let closure2 = rest2.trim().strip_suffix(')')?;
    let inner2 = closure2.strip_prefix('|')?;
    let (params2, cond2) = inner2.split_once('|')?;
    let binder2 = params2.trim().trim_start_matches('&').trim();
    let (lhs, rhs) = cond2.split_once("==")?;
    let side = |text: &str| -> String {
        let text = text.trim().trim_start_matches('*').trim();
        let text = text.strip_suffix(".as_str()").unwrap_or(text);
        text.trim().trim_start_matches('&').trim().to_string()
    };
    let (left, right) = (side(lhs), side(rhs));
    let arg = if left == binder2 {
        right
    } else if right == binder2 {
        left
    } else {
        return None;
    };
    if arg.is_empty() || arg.contains("&&") || arg.contains("||") {
        return None;
    }
    Some((outer.trim().to_string(), arg.to_string()))
}

/// The RHS of `let NAME = RHS;` inside `name`'s own body, or `None` when
/// the binding is not exactly that simple form there.
fn let_rhs_in(source: &str, name: &str, binding: &str) -> Option<String> {
    let at = definition_offset(source, name)?;
    let open = at + source[at..].find('{')?;
    let body = &source[open..matching_brace_ignoring_comments(source, open)?];
    let needle = format!("let {binding} = ");
    let start = body.find(&needle)? + needle.len();
    let rhs = body[start..].split(';').next()?.trim();
    if rhs.is_empty() || rhs.contains('\n') {
        return None;
    }
    Some(rhs.to_string())
}

/// The nested-any doc: "`OUTER` contains `ARG`" where ARG is the body's
/// argument itself or the RHS of the let that binds it — the doc states
/// the substituted form, the let is verified in the body.
fn nested_any_doc(rest: &str, body: &str, source: &str, name: &str) -> bool {
    let Some((outer, arg)) = nested_any_shape(body) else {
        return false;
    };
    if !rest.contains("contains") {
        return false;
    }
    let spans = fenced_spans(rest);
    if spans.len() != 2 || collapse_space(&spans[0]) != collapse_space(&outer) {
        return false;
    }
    collapse_space(&spans[1]) == collapse_space(&arg)
        || let_rhs_in(source, name, &arg)
            .is_some_and(|rhs| collapse_space(&spans[1]) == collapse_space(&rhs))
}

/// `LIST.iter().any(|cue| RECV.contains(cue))` (or `starts_with` /
/// `ends_with`) as `(list, receiver, method)`, or `None`: the closure
/// body must be exactly one such test of its own binder.
fn cue_list_shape(body: &str) -> Option<(String, String, &'static str)> {
    let (list, rest) = body.trim().split_once(".iter().any(")?;
    let closure = rest.trim().strip_suffix(')')?;
    let inner = closure.strip_prefix('|')?;
    let (params, cond) = inner.split_once('|')?;
    let binder = params.trim().trim_start_matches('&').trim();
    for method in ["contains", "starts_with", "ends_with"] {
        let needle = format!(".{method}(");
        if let Some((recv, arg)) = cond.trim().split_once(&needle) {
            let arg = arg.strip_suffix(')')?.trim();
            let arg = arg.trim_start_matches('&').trim();
            if arg != binder {
                return None;
            }
            return Some((
                list.trim().to_string(),
                recv.trim().to_string(),
                match method {
                    "contains" => "contains",
                    "starts_with" => "starts with",
                    _ => "ends with",
                },
            ));
        }
    }
    None
}

/// The first parameter name of `fn name(` in `source`.
fn first_param_name(source: &str, name: &str) -> Option<String> {
    let at = definition_offset(source, name)?;
    let open = at + source[at..].find('(')?;
    let rest = &source[open + 1..];
    let head = rest.split([',', ')']).next()?.trim();
    let param = head.split(':').next()?.trim();
    (!param.is_empty()).then(|| param.to_string())
}

/// Replace every whole-identifier occurrence of `from` in `text`.
fn substitute_ident(text: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            current.push(ch);
        } else {
            if current == from {
                out.push_str(to);
            } else {
                out.push_str(&current);
            }
            current.clear();
            out.push(ch);
        }
    }
    if current == from {
        out.push_str(to);
    } else {
        out.push_str(&current);
    }
    out
}

/// The cue-list shape of a body, resolving one sole-call delegation hop:
/// `callee(arg)` alone reads through the callee's body with its first
/// parameter replaced by the argument text.
fn cue_list_resolved(body: &str, source: &str) -> Option<(String, String, &'static str)> {
    if let Some(shape) = cue_list_shape(body) {
        return Some(shape);
    }
    let call = body.trim();
    let open = call.find('(')?;
    if !call.ends_with(')') {
        return None;
    }
    let head = &call[..open];
    if head.is_empty()
        || head.contains(|ch: char| {
            !(ch.is_ascii_alphanumeric() || ch == '_' || ch == ':' || ch == '.')
        })
    {
        return None;
    }
    let callee = head
        .rsplit("::")
        .next()
        .unwrap_or(head)
        .rsplit('.')
        .next()
        .unwrap_or(head);
    let arg = call[open + 1..call.len() - 1].trim();
    let (callee_body, _) = body_return_predicate(source, callee)?;
    let (list, recv, method) = cue_list_shape(&callee_body)?;
    let param = first_param_name(source, callee)?;
    let arg = arg.trim_start_matches('&').trim();
    Some((list, substitute_ident(&recv, &param, arg), method))
}

/// The cue-list doc: "`RECV` contains any cue from `LIST`" (or `starts
/// with` / `ends with`). The receiver is the body's receiver itself or
/// the RHS of the let binding it — the doc states the substituted form.
/// Exact span identity throughout; a wrong list, receiver, or method
/// phrase refuses.
fn cue_clause_matches(
    clause: &str,
    list: &str,
    recv: &str,
    phrase: &str,
    source: &str,
    name: &str,
) -> bool {
    if !clause.contains(phrase) {
        return false;
    }
    let spans = fenced_spans(clause);
    if spans.len() != 2 || collapse_space(&spans[1]) != collapse_space(list) {
        return false;
    }
    let recv = strip_outer_parens(recv);
    collapse_space(&spans[0]) == collapse_space(recv)
        || let_rhs_in(source, name, recv)
            .is_some_and(|rhs| collapse_space(&spans[0]) == collapse_space(&rhs))
}

fn cue_list_doc(rest: &str, body: &str, source: &str, name: &str) -> bool {
    let Some((list, recv, phrase)) = cue_list_resolved(body, source) else {
        return false;
    };
    cue_clause_matches(rest, &list, &recv, phrase, source, name)
}

/// A conjunction of cue-list tests: every conjunct is a cue shape and
/// every doc clause matches a distinct conjunct (exact spans throughout).
fn cue_conjunction_doc(rest: &str, body: &str, source: &str, name: &str) -> bool {
    let atoms = split_conjuncts(body);
    if atoms.len() < 2 {
        return false;
    }
    let mut shapes = Vec::new();
    for atom in &atoms {
        match cue_list_shape(atom) {
            Some(shape) => shapes.push(shape),
            None => return false,
        }
    }
    let clauses: Vec<&str> = rest.split(';').collect();
    if clauses.len() != shapes.len() {
        return false;
    }
    let mut used = vec![false; clauses.len()];
    for (list, recv, phrase) in &shapes {
        let mut matched = false;
        for (index, clause) in clauses.iter().enumerate() {
            if !used[index] && cue_clause_matches(clause, list, recv, phrase, source, name) {
                used[index] = true;
                matched = true;
                break;
            }
        }
        if !matched {
            return false;
        }
    }
    true
}

/// `matches!(CALL, PATTERN)` (optionally negated) as `(call, pattern,
/// negated)`: the call/pattern split is the last top-level comma.
fn match_call_shape(body: &str) -> Option<(String, String, bool)> {
    let body = body.trim();
    let (negated, core) = match body.strip_prefix('!') {
        Some(rest) if !rest.starts_with('=') => (true, rest.trim()),
        _ => (false, body),
    };
    let inner = core.strip_prefix("matches!(")?.strip_suffix(')')?;
    let mut depth = 0i32;
    let mut split_at = None;
    for (at, ch) in inner.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => split_at = Some(at),
            _ => {}
        }
    }
    let at = split_at?;
    let call = inner[..at].trim();
    let pattern = inner[at + 1..].trim();
    if call.is_empty() || pattern.is_empty() {
        return None;
    }
    Some((call.to_string(), pattern.to_string(), negated))
}

/// Every simple `let NAME = RHS;` binding in `name`'s body, in source
/// order: single-line RHS, plain identifier name.
fn simple_let_bindings(source: &str, name: &str) -> Vec<(String, String)> {
    let Some(at) = definition_offset(source, name) else {
        return Vec::new();
    };
    let Some(open) = source[at..].find('{').map(|off| at + off) else {
        return Vec::new();
    };
    let Some(close) = matching_brace_ignoring_comments(source, open) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in source[open..close].lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("let ") else {
            continue;
        };
        let Some((raw_name, rhs)) = rest.split_once('=') else {
            continue;
        };
        let binding = raw_name.trim().trim_start_matches("mut ").trim();
        if binding.is_empty()
            || binding.starts_with(|ch: char| ch.is_ascii_digit())
            || !binding
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            continue;
        }
        let rhs = rhs.trim().trim_end_matches(';').trim();
        if rhs.is_empty() || rhs.contains("else") {
            continue;
        }
        out.push((binding.to_string(), rhs.to_string()));
    }
    out
}

/// The match-on-call doc: "`CALL` is `PATTERN`" (or "is not" for a negated
/// match). The call span may state let-bound arguments by their RHS
/// expressions — every simple let in the body is substituted. Exact span
/// identity for both sides; anything else refuses.
fn match_call_doc(rest: &str, body: &str, source: &str, name: &str) -> bool {
    let Some((call, pattern, negated)) = match_call_shape(body) else {
        return false;
    };
    let phrase_ok = if negated {
        rest.contains("is not")
    } else {
        rest.contains(" is ")
    };
    if !phrase_ok {
        return false;
    }
    let spans = fenced_spans(rest);
    if spans.len() != 2 || collapse_space(&spans[1]) != collapse_space(&pattern) {
        return false;
    }
    if collapse_space(&spans[0]) == collapse_space(&call) {
        return true;
    }
    let mut substituted = call.clone();
    for (binding, rhs) in simple_let_bindings(source, name) {
        substituted = substitute_ident(&substituted, &binding, &rhs);
    }
    collapse_space(&spans[0]) == collapse_space(&substituted)
}

/// `CALL.is_some_and(|v| v.FIELD.is_some())` as `(call, field, None)`, or
/// `CALL.is_some_and(|v| v.FIELD == VALUE)` as `(call, field, Some(value))`.
fn is_some_and_field_shape(body: &str) -> Option<(String, String, Option<String>)> {
    let (call, rest) = body.trim().split_once(".is_some_and(")?;
    let closure = rest.trim().strip_suffix(')')?;
    let inner = closure.strip_prefix('|')?;
    let (params, cond) = inner.split_once('|')?;
    let binder = params.trim().trim_start_matches('&').trim();
    if binder.is_empty()
        || binder.starts_with(|ch: char| ch.is_ascii_digit())
        || !binder
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let cond = cond.trim();
    let simple_ident = |text: &str| {
        !text.is_empty()
            && !text.starts_with(|ch: char| ch.is_ascii_digit())
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    };
    if let Some(field) = cond
        .strip_prefix(binder)?
        .strip_prefix('.')
        .and_then(|rest| rest.strip_suffix(".is_some()"))
        .map(str::trim)
    {
        if !simple_ident(field) {
            return None;
        }
        return Some((call.trim().to_string(), field.to_string(), None));
    }
    let (lhs, rhs) = cond.split_once("==")?;
    let field = lhs.trim().strip_prefix(binder)?.strip_prefix('.')?.trim();
    if !simple_ident(field) {
        return None;
    }
    let value = rhs.trim();
    if value.is_empty() {
        return None;
    }
    Some((
        call.trim().to_string(),
        field.to_string(),
        Some(value.to_string()),
    ))
}

/// The is_some_and-field doc: "`CALL` is present and its `FIELD` is
/// present", or "`CALL` is present and its FIELD is `VALUE`". The call
/// span is exact; the second span is the field (presence) or the value
/// (equality, with the field named as a word in the prose).
fn is_some_and_field_doc(rest: &str, body: &str) -> bool {
    let Some((call, field, value)) = is_some_and_field_shape(body) else {
        return false;
    };
    // The body proves the call's value is present; a doc that negates a
    // presence (`A is absent and its language is present`) states the
    // opposite of the call's `is_some_and`. One polarity fact cannot carry
    // two receivers, so a negative phrase refuses the proof.
    let lower = rest.to_lowercase();
    if [
        " is absent",
        " is none",
        " is missing",
        " is not present",
        " does not contain",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
    {
        return false;
    }
    if !rest.contains("present") {
        return false;
    }
    let spans = fenced_spans(rest);
    if spans.len() != 2 || collapse_space(&spans[0]) != collapse_space(&call) {
        return false;
    }
    match &value {
        None => collapse_space(&spans[1]) == field,
        Some(value) => {
            collapse_space(&spans[1]) == collapse_space(value)
                && rest
                    .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                    .any(|word| word == field)
        }
    }
}

/// `CALL.is_some_and(|v| v.METHOD())` as `(call, method)`, or `None`: a
/// present Option's value test is the value's test, so the body reads as
/// "the value of `CALL` is METHOD". A method with arguments, or a second
/// operation in the closure, refuses.
fn option_method_shape(body: &str) -> Option<(String, String)> {
    let (call, rest) = body.trim().split_once(".is_some_and(")?;
    let closure = rest.trim().strip_suffix(')')?;
    let inner = closure.strip_prefix('|')?;
    let (params, cond) = inner.split_once('|')?;
    let binder = params.trim().trim_start_matches('&').trim();
    if binder.is_empty()
        || !binder
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let cond = cond.trim();
    if cond.contains("&&") || cond.contains("||") || cond.contains("==") {
        return None;
    }
    let method = cond
        .strip_prefix(binder)?
        .strip_prefix('.')?
        .strip_suffix("()")
        .map(str::trim)?;
    if method.is_empty()
        || !method
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    Some((call.trim().to_string(), method.to_string()))
}

/// The option-method doc: "the value of `CALL` is METHOD". One span (the
/// call), the method named as a word, so both sides are stated.
fn option_method_doc(rest: &str, body: &str) -> bool {
    let Some((call, method)) = option_method_shape(body) else {
        return false;
    };
    let spans = fenced_spans(rest);
    if spans.len() != 1 || collapse_space(&spans[0]) != collapse_space(&call) {
        return false;
    }
    // The predicate's own spelling is `is ok` for the method `is_ok`: the
    // doc states the property, not the identifier.
    let bare = method.strip_prefix("is_").unwrap_or(&method);
    rest.contains("value")
        && rest
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .any(|word| word == method || word == bare)
}

/// `LIST.iter().any(|v| v.FIELD == ARG)` (either operand order) as
/// `(list, field, arg)`, or `None`.
fn field_any_shape(body: &str) -> Option<(String, String, String)> {
    let (list, rest) = body.trim().split_once(".iter().any(")?;
    let closure = rest.trim().strip_suffix(')')?;
    let inner = closure.strip_prefix('|')?;
    let (params, cond) = inner.split_once('|')?;
    let binder = params.trim().trim_start_matches('&').trim();
    if binder.is_empty()
        || !binder
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let (lhs, rhs) = cond.split_once("==")?;
    let sides = [lhs.trim(), rhs.trim()];
    let mut found = None;
    for (index, side) in sides.iter().enumerate() {
        if let Some(field) = side
            .strip_prefix(binder)
            .and_then(|rest| rest.strip_prefix('.'))
            .map(str::trim)
        {
            if field.is_empty()
                || field.starts_with(|ch: char| ch.is_ascii_digit())
                || !field
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            {
                return None;
            }
            let arg = sides[1 - index]
                .trim()
                .trim_start_matches('*')
                .trim()
                .trim_start_matches('&')
                .trim();
            found = Some((field.to_string(), arg.to_string()));
        }
    }
    let (field, arg) = found?;
    if arg.is_empty() {
        return None;
    }
    Some((list.trim().to_string(), field, arg))
}

/// The field-any doc: "`LIST` contains an entry whose FIELD is `ARG`" —
/// the field is named as a word, both spans exact (ARG may be stated by
/// its let RHS, as in the nested-any law).
fn field_any_doc(rest: &str, body: &str, source: &str, name: &str) -> bool {
    let Some((list, field, arg)) = field_any_shape(body) else {
        return false;
    };
    if !rest.contains("contains")
        || !outside_fences(rest)
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .any(|word| word == field)
    {
        return false;
    }
    let spans = fenced_spans(rest);
    if spans.len() != 2 || collapse_space(&spans[0]) != collapse_space(&list) {
        return false;
    }
    collapse_space(&spans[1]) == collapse_space(&arg)
        || let_rhs_in(source, name, &arg)
            .is_some_and(|rhs| collapse_space(&spans[1]) == collapse_space(&rhs))
}

/// The single-membership doc: "`SET` contains `ARG`" against a body whose
/// membership fact is `(SET, ARG)` — ARG may be stated by its let RHS.
/// Exact spans (set case-insensitive, as the membership law already is).
fn membership_doc(rest: &str, body: &str, source: &str, name: &str) -> bool {
    // A compound body (any `||`/`&&` at top level) is not a single
    // membership: stating one disjunct/conjunct is not the contract.
    if split_top_disjuncts(body).len() != 1 || split_conjuncts(body).len() != 1 {
        return false;
    }
    let Some((set, member)) = body_condition_facts(body).membership else {
        return false;
    };
    if !rest.contains("contains") {
        return false;
    }
    let spans = fenced_spans(rest);
    if spans.len() != 2 || !spans[0].eq_ignore_ascii_case(&set) {
        return false;
    }
    let member = member.trim_start_matches('&').trim();
    collapse_space(&spans[1]) == collapse_space(member)
        || let_rhs_in(source, name, member)
            .is_some_and(|rhs| collapse_space(&spans[1]) == collapse_space(&rhs))
}

/// `RECV.contains(LIT) || RECV.contains(LIT) || …` (one method, one
/// receiver) as `(receiver, method phrase, literals)`, or `None`.
fn literal_disjunction_shape(body: &str) -> Option<(String, &'static str, Vec<String>)> {
    let parts = split_top_disjuncts(body.trim());
    if parts.is_empty() {
        return None;
    }
    let mut receiver: Option<String> = None;
    let mut phrase: Option<&'static str> = None;
    let mut literals = Vec::new();
    for part in &parts {
        let mut matched = false;
        for (method, word) in [
            ("contains", "contains"),
            ("starts_with", "starts with"),
            ("ends_with", "ends with"),
        ] {
            let needle = format!(".{method}(");
            if let Some((recv, arg)) = part.split_once(&needle) {
                let arg = arg.strip_suffix(')')?.trim();
                if receiver.is_none() {
                    receiver = Some(recv.trim().to_string());
                    phrase = Some(word);
                }
                if receiver.as_deref() != Some(recv.trim()) || phrase != Some(word) {
                    return None;
                }
                literals.push(arg.to_string());
                matched = true;
                break;
            }
        }
        if !matched {
            return None;
        }
    }
    Some((receiver?, phrase?, literals))
}

/// Split a doc on the top-level " or ", ignoring backticked spans (a span
/// may contain the word). Returns one alternative per disjunct.
fn split_doc_alternatives(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut in_span = false;
    let mut start = 0usize;
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        if bytes[at] == b'`' {
            in_span = !in_span;
        } else if !in_span && at + 4 <= bytes.len() && &text[at..at + 4] == " or " {
            out.push(&text[start..at]);
            start = at + 4;
            at += 3;
        }
        at += 1;
    }
    out.push(&text[start..]);
    out
}

/// A disjunction whose alternatives have **different atom kinds**: a presence
/// call and an option-method value test, in order. Each alternative is matched
/// by its own organ, so "`a.get()` is present or the value of `b.get()` is ok"
/// proves `a.get().is_some() || b.get().is_some_and(|v| v.is_ok())`.
fn mixed_atom_disjunction_doc(rest: &str, body: &str) -> bool {
    let disjuncts = split_top_disjuncts(body);
    if disjuncts.len() < 2 {
        return false;
    }
    let alternatives: Vec<&str> = split_doc_alternatives(rest);
    if alternatives.len() != disjuncts.len() {
        return false;
    }
    disjuncts
        .iter()
        .zip(alternatives.iter())
        .all(|(disjunct, alternative)| {
            presence_call_doc(alternative, disjunct) || option_method_doc(alternative, disjunct)
        })
}

/// The literal-disjunction doc: "`RECV` contains `LIT1` or `LIT2`" — the
/// receiver may be stated by its let RHS; every literal is an exact span,
/// in order.
fn literal_disjunction_doc(rest: &str, body: &str, source: &str, name: &str) -> bool {
    let Some((recv, phrase, literals)) = literal_disjunction_shape(strip_outer_parens(body.trim()))
    else {
        return false;
    };
    if !rest.contains(phrase) || (literals.len() > 1 && !rest.contains(" or ")) {
        return false;
    }
    let spans = fenced_spans(rest);
    if spans.len() != literals.len() + 1 {
        return false;
    }
    let recv = strip_outer_parens(&recv);
    let recv_ok = collapse_space(&spans[0]) == collapse_space(recv)
        || let_rhs_in(source, name, recv)
            .is_some_and(|rhs| collapse_space(&spans[0]) == collapse_space(&rhs));
    recv_ok
        && spans[1..]
            .iter()
            .zip(literals.iter())
            .all(|(span, lit)| collapse_space(span) == collapse_space(lit))
}

/// Replace whole-identifier occurrences of `from` outside string literals.
fn substitute_outside_strings(text: &str, from: &str, to: &str) -> String {
    let mut out = String::new();
    let mut current = String::new();
    let mut in_string = false;
    let mut escaped = false;
    for ch in text.chars() {
        if in_string {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        if ch == '"' {
            if current == from {
                out.push_str(to);
            } else {
                out.push_str(&current);
            }
            current.clear();
            in_string = true;
            out.push(ch);
            continue;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' {
            current.push(ch);
        } else {
            if current == from {
                out.push_str(to);
            } else {
                out.push_str(&current);
            }
            current.clear();
            out.push(ch);
        }
    }
    if current == from {
        out.push_str(to);
    } else {
        out.push_str(&current);
    }
    out
}

/// Expand simple `let` bindings of `name`'s body into the tail expression:
/// bindings in source order (multi-line RHS captured to the terminating
/// `;`), each RHS first expanded by earlier bindings, then substituted
/// parenthesized into the following text. String literals are never
/// rewritten.
fn expand_simple_lets(source: &str, name: &str, tail: &str) -> String {
    let Some(at) = definition_offset(source, name) else {
        return tail.to_string();
    };
    let Some(open) = source[at..].find('{').map(|off| at + off) else {
        return tail.to_string();
    };
    let Some(close) = matching_brace_ignoring_comments(source, open) else {
        return tail.to_string();
    };
    let slice = &source[open..close];
    // Collect (name, rhs) for simple lets: line-start declarations,
    // multi-line RHS captured to the terminating `;`.
    let mut bindings: Vec<(String, String)> = Vec::new();
    let mut line_starts: Vec<usize> = vec![0];
    for (at, ch) in slice.char_indices() {
        if ch == '\n' {
            line_starts.push(at + 1);
        }
    }
    for start in line_starts {
        let line = &slice[start..];
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("let ") else {
            continue;
        };
        let Some(eq) = rest.find('=') else {
            continue;
        };
        // The `=` must be the assignment: a `let` line whose first `=`
        // is inside a pattern/string is not a simple binding (the name
        // validation below refuses it).
        let raw_name = rest[..eq].trim().trim_start_matches("mut ").trim();
        if raw_name.is_empty()
            || raw_name.starts_with(|ch: char| ch.is_ascii_digit())
            || !raw_name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            continue;
        }
        let eq_at = start + (line.len() - trimmed.len()) + 4 + eq;
        // Capture to `;` at depth 0, skipping string literals.
        let mut depth = 0i32;
        let mut in_string = false;
        let mut escaped = false;
        let mut end = None;
        for (off, ch) in slice[eq_at + 1..].char_indices() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
                continue;
            }
            match ch {
                '"' => in_string = true,
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                ';' if depth == 0 => {
                    end = Some(eq_at + 1 + off);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else { continue };
        let rhs = slice[eq_at + 1..end].trim();
        if !rhs.is_empty() && !rhs.contains(" else ") {
            // Fold the RHS to one line: whitespace runs outside strings
            // collapse, and vanish next to `.`/`(`/`)` (continuation lines
            // join tight, as the body's own line-joining reads them).
            let mut folded = String::with_capacity(rhs.len());
            let mut in_string = false;
            let mut escaped = false;
            let mut chars = rhs.chars().peekable();
            while let Some(ch) = chars.next() {
                if in_string {
                    folded.push(ch);
                    if escaped {
                        escaped = false;
                    } else if ch == '\\' {
                        escaped = true;
                    } else if ch == '"' {
                        in_string = false;
                    }
                    continue;
                }
                if ch == '"' {
                    in_string = true;
                    folded.push(ch);
                    continue;
                }
                if ch.is_whitespace() {
                    while chars.peek().is_some_and(|next| next.is_whitespace()) {
                        chars.next();
                    }
                    let prev = folded.chars().last();
                    let next = chars.peek().copied();
                    let tight = prev.is_some_and(|p| p == '.' || p == '(')
                        || next.is_some_and(|n| n == '.' || n == ')');
                    if !tight && prev.is_some() {
                        folded.push(' ');
                    }
                    continue;
                }
                folded.push(ch);
            }
            let rhs = folded;
            let mut expanded_rhs = rhs.to_string();
            for (prev_name, prev_rhs) in &bindings {
                expanded_rhs =
                    substitute_outside_strings(&expanded_rhs, prev_name, &format!("({prev_rhs})"));
            }
            bindings.push((raw_name.to_string(), expanded_rhs));
        }
    }
    let mut expanded = tail.to_string();
    for (binding, rhs) in &bindings {
        expanded = substitute_outside_strings(&expanded, binding, &format!("({rhs})"));
    }
    expanded
}

/// A conjunction whose conjuncts are lets-expanded shapes: expand the
/// tail's simple lets, split conjuncts, and match every doc clause
/// one-to-one (literal disjunction, cue list, or single membership).
fn let_expanded_conjunction_doc(rest: &str, body: &str, source: &str, name: &str) -> bool {
    let expanded = expand_simple_lets(source, name, body);
    let conjuncts = flatten_conjuncts(split_conjuncts(&expanded));
    if conjuncts.len() < 2 {
        return false;
    }
    let clauses: Vec<&str> = rest.split(';').collect();
    clauses_match_conjuncts(&clauses, &conjuncts, source, name)
}

/// A negated literal test conjunct: `!RECV.contains(LIT)` proves
/// "`RECV` does not contain `LIT`" (receiver by let RHS as usual).
fn negated_contains_doc(clause: &str, conjunct: &str, source: &str, name: &str) -> bool {
    let stripped = strip_outer_parens(conjunct.trim());
    let Some(rest) = stripped.strip_prefix('!') else {
        return false;
    };
    let rest = strip_outer_parens(rest.trim());
    let Some((recv, phrase, literals)) = literal_disjunction_shape(rest) else {
        return false;
    };
    if literals.len() != 1 {
        return false;
    }
    let negated_phrase = match phrase {
        "contains" => "does not contain",
        "starts with" => "does not start with",
        _ => "does not end with",
    };
    if !clause.contains(negated_phrase) {
        return false;
    }
    let spans = fenced_spans(clause);
    if spans.len() != 2 {
        return false;
    }
    let recv = strip_outer_parens(&recv);
    (collapse_space(&spans[0]) == collapse_space(recv)
        || let_rhs_in(source, name, recv)
            .is_some_and(|rhs| collapse_space(&spans[0]) == collapse_space(&rhs)))
        && collapse_space(&spans[1]) == collapse_space(&literals[0])
}

/// A bare call conjunct (`is_marks(request)`) proves "`CALL` holds":
/// one span, exact call text.
fn call_holds_doc(clause: &str, conjunct: &str) -> bool {
    let conjunct = strip_outer_parens(conjunct.trim());
    if split_top_disjuncts(conjunct).len() != 1 || split_conjuncts(conjunct).len() != 1 {
        return false;
    }
    let Some(open) = conjunct.find('(') else {
        return false;
    };
    if !conjunct.ends_with(')') {
        return false;
    }
    let head = &conjunct[..open];
    if head.is_empty()
        || head.contains(|ch: char| {
            !(ch.is_ascii_alphanumeric() || ch == '_' || ch == ':' || ch == '.')
        })
    {
        return false;
    }
    if !clause.contains("holds") {
        return false;
    }
    let spans = fenced_spans(clause);
    spans.len() == 1 && collapse_space(&spans[0]) == collapse_space(conjunct)
}

/// A disjunction of literal tests with mixed methods on one receiver:
/// each literal's own method phrase must appear in the clause.
fn mixed_literal_doc(clause: &str, conjunct: &str, source: &str, name: &str) -> bool {
    let conjunct = strip_outer_parens(conjunct.trim());
    let parts = split_top_disjuncts(conjunct);
    if parts.len() < 2 {
        return false;
    }
    // One (receiver, method word, literal) per disjunct; each disjunct may
    // have its own receiver — `name.starts_with('.') || SET.contains(&name)`
    // is a real disjunction, not one collection tested twice.
    let mut shapes: Vec<(String, &'static str, String)> = Vec::new();
    for part in &parts {
        let mut matched = false;
        for (method, word) in [
            ("contains", "contains"),
            ("starts_with", "starts with"),
            ("ends_with", "ends with"),
        ] {
            let needle = format!(".{method}(");
            if let Some((recv, arg)) = part.split_once(&needle) {
                let Some(arg) = arg.strip_suffix(')') else {
                    return false;
                };
                if !clause.contains(word) {
                    return false;
                }
                // The literal's spelling, not its Rust punctuation: `&x`
                // and `'x'` are the doc's `x`.
                let literal = arg
                    .trim()
                    .trim_start_matches('&')
                    .trim_start_matches("mut ")
                    .trim()
                    .trim_matches(|ch: char| ch == '\'' || ch == '"');
                shapes.push((recv.trim().to_string(), word, literal.to_string()));
                matched = true;
                break;
            }
        }
        if !matched {
            return false;
        }
    }
    if !clause.contains(" or ") {
        return false;
    }
    // Two lawful layouts. Distinct receivers: each disjunct states its own
    // receiver and literal, in order (2 spans each). One receiver: the doc may
    // name it once and then list the literals (n + 1 spans) — the single-set
    // form the earlier matcher used.
    let spans = fenced_spans(clause);
    // The literal's spelling is symmetric: the body writes `&x` / `'x'` /
    // `"x"`, the doc writes `x`.
    let plain = |text: &str| {
        text.trim()
            .trim_start_matches('&')
            .trim_start_matches("mut ")
            .trim()
            .trim_matches(|ch: char| ch == '\'' || ch == '"')
            .trim()
            .to_string()
    };
    let recv_matches = |span: &str, recv: &str| {
        let recv = strip_outer_parens(recv);
        collapse_space(span) == collapse_space(recv)
            || let_rhs_in(source, name, recv)
                .is_some_and(|rhs| collapse_space(span) == collapse_space(&rhs))
    };
    let one_receiver = shapes
        .first()
        .is_some_and(|(first, _, _)| shapes.iter().all(|(other, _, _)| other == first));
    if one_receiver && spans.len() == shapes.len() + 1 {
        let (recv, _, _) = &shapes[0];
        return recv_matches(&spans[0], recv)
            && spans[1..]
                .iter()
                .zip(shapes.iter())
                .all(|(span, (_, _, literal))| plain(span) == plain(literal));
    }
    if spans.len() != shapes.len() * 2 {
        return false;
    }
    shapes
        .iter()
        .enumerate()
        .all(|(index, (recv, _, literal))| {
            recv_matches(&spans[index * 2], recv) && plain(&spans[index * 2 + 1]) == plain(literal)
        })
}

/// Flatten nested conjunctions: `(A && (B || C)) && D` reads as the three
/// conjuncts `A`, `(B || C)`, `D` (outer parens stripped level by level).
fn flatten_conjuncts(conjuncts: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    for conjunct in conjuncts {
        let stripped = strip_outer_parens(&conjunct).to_string();
        let subs = split_conjuncts(&stripped);
        if subs.len() > 1 {
            out.extend(flatten_conjuncts(subs));
        } else {
            out.push(stripped);
        }
    }
    out
}

/// Remove redundant parens around a reference argument: `&(EXPR)` reads
/// as `&EXPR` when EXPR has no top-level operator — the spelling a
/// let-substitution produces inside a call argument.
fn unnest_ref_parens(text: &str) -> String {
    let mut out = text.to_string();
    loop {
        let Some(at) = out.find("&(") else {
            return out;
        };
        let inner = &out[at + 2..];
        let mut depth = 1i32;
        let mut close = None;
        for (off, ch) in inner.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(at + 2 + off);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(close) = close else { return out };
        let inside = &out[at + 2..close];
        if inside.contains(" && ") || inside.contains(" || ") {
            return out;
        }
        out = format!("{}&{}{}", &out[..at], inside, &out[close + 1..]);
    }
}

/// A presence conjunct (`CALL.is_some()`) proves "`CALL` is present":
/// one span, receiver compared with ref-parens unnested.
fn presence_call_doc(clause: &str, conjunct: &str) -> bool {
    let conjunct = strip_outer_parens(conjunct.trim());
    let Some(receiver) = conjunct.strip_suffix(".is_some()") else {
        return false;
    };
    if !clause.contains("present") {
        return false;
    }
    let spans = fenced_spans(clause);
    spans.len() == 1
        && collapse_space(&spans[0]) == collapse_space(&unnest_ref_parens(receiver.trim()))
}

/// One conjunct against one doc clause, by the targeted shapes.
fn conjunct_clause_matches(clause: &str, conjunct: &str, source: &str, name: &str) -> bool {
    let conjunct = strip_outer_parens(conjunct);
    literal_disjunction_doc(clause, conjunct, source, name)
        || mixed_literal_doc(clause, conjunct, source, name)
        || cue_list_doc(clause, conjunct, source, name)
        || membership_doc(clause, conjunct, source, name)
        || negated_contains_doc(clause, conjunct, source, name)
        || call_holds_doc(clause, conjunct)
        || presence_call_doc(clause, conjunct)
}

/// Match doc clauses to body conjuncts one-to-one (order-free).
fn clauses_match_conjuncts(
    clauses: &[&str],
    conjuncts: &[String],
    source: &str,
    name: &str,
) -> bool {
    if clauses.len() != conjuncts.len() {
        return false;
    }
    let mut used = vec![false; clauses.len()];
    for conjunct in conjuncts {
        let mut matched = false;
        for (index, clause) in clauses.iter().enumerate() {
            if !used[index] && conjunct_clause_matches(clause, conjunct, source, name) {
                used[index] = true;
                matched = true;
                break;
            }
        }
        if !matched {
            return false;
        }
    }
    true
}

/// An OR-of-ANDs body (early-return-true guards plus a conjunctive tail,
/// lets expanded): each alternative is a doc sentence — clauses joined
/// by `;`, alternatives joined by ". Also returns `true` when ".
fn or_conjunction_doc(rest: &str, body: &str, source: &str, name: &str) -> bool {
    let expanded = expand_simple_lets(source, name, body);
    let alternatives = split_top_disjuncts(&expanded);
    if alternatives.len() < 2 {
        return false;
    }
    let segments: Vec<&str> = rest.split(". Also returns `true` when ").collect();
    if segments.len() != alternatives.len() {
        return false;
    }
    alternatives
        .iter()
        .zip(segments.iter())
        .all(|(alt, segment)| {
            let conjuncts = flatten_conjuncts(split_conjuncts(alt));
            let clauses: Vec<&str> = segment.split(';').collect();
            clauses_match_conjuncts(&clauses, &conjuncts, source, name)
        })
}

/// The declared return type of `name`, whitespace-collapsed, or `()` when the
/// signature has no arrow. The parameter list is matched, so an arrow inside a
/// closure type (`impl Fn() -> bool`) is not the function's return.
pub fn declared_return_type(source: &str, name: &str) -> Option<String> {
    let (signature, _) = fn_signature_and_body(source, name)?;
    let open = signature.find('(')?;
    let mut depth = 0i32;
    let mut close = None;
    for (at, ch) in signature.char_indices().skip_while(|(at, _)| *at < open) {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(at);
                    break;
                }
            }
            _ => {}
        }
    }
    let after = &signature[close? + 1..];
    let Some(arrow) = after.find("->") else {
        return Some("()".to_string());
    };
    let ret = after[arrow + 2..].trim();
    // Collapse first: a multi-line `-> bool\nwhere …` puts a newline before
    // `where`, so a pre-collapse split misses it and reads the clause as the
    // return type (measured on nalgebra's `try_inverse_mut`).
    let ret = ret.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(
        ret.split(" where ")
            .next()
            .unwrap_or(&ret)
            .trim()
            .to_string(),
    )
}

/// Whether a return type carries a boolean value: `bool`, `Result<bool, E>`,
/// or `Option<bool>`. A `Result<bool, E>` doc says "returns true when" about
/// its `Ok` value and documents the error separately; measured on
/// regex-automata, whose `util/look.rs` has seven such docs. A `Vec<bool>` is
/// not boolean-bearing.
fn boolean_bearing_return(ret: &str) -> bool {
    let ret = ret.replace(' ', "");
    ret == "bool" || ret.starts_with("Result<bool,") || ret.starts_with("Option<bool>")
}

/// A literal boolean return cue: `Returns `true`/`false` when/if/iff …`.
fn boolean_call_cue(doc: &str) -> bool {
    let lower = doc.to_lowercase();
    let cues = [
        "returns `true`",
        "returns true",
        "returns `false`",
        "returns false",
    ];
    for cue in cues {
        let mut from = 0;
        while let Some(relative) = lower[from..].find(cue) {
            let at = from + relative;
            // A cue inside a fenced span is a *mention* of the sentence
            // (`Returns true when <body>` as an example), not the function's
            // own claim. Measured: the predicate-candidate doc quoted the
            // inferred sentence and the return-type law flagged it.
            if doc[..at].matches('`').count().is_multiple_of(2) {
                return true;
            }
            from = at + cue.len();
        }
    }
    false
}

/// A worded threshold doc against a body threshold on the same subject. The
/// agreement law proves; this names the disagreement, constrained to the one
/// pair it can compare exactly: same subject, same operator, different number.
/// A paraphrase or a different subject stays a refusal.
fn worded_threshold_difference(doc: &str, body: &str) -> Option<String> {
    let (doc_op, doc_value) = doc_condition_facts(doc).compare?;
    let stated = collapse_whitespace(&doc.to_lowercase().replace('`', ""));
    // The body may be a conjunction (`guard && count > 1`); the threshold is
    // one conjunct on the doc's subject, not the left of the whole text.
    let mut candidates = vec![body.to_string()];
    candidates.extend(split_boolean(body));
    for candidate in candidates {
        let Some((lhs, body_op, body_value)) = threshold(&candidate) else {
            continue;
        };
        let subject = collapse_whitespace(&lhs);
        if !stated.contains(&subject) || doc_op != body_op || doc_value == body_value {
            continue;
        }
        return Some(format!(
            "`{subject}`: the doc says `{doc_op} {doc_value}`, the body says `{body_op} {body_value}`"
        ));
    }
    None
}

/// The worded threshold already agrees with the body's (normalized) pair.
/// `condition_agrees` reads facts, not the normalized relation, so a body
/// with the literal on the left needs this exact pair.
fn worded_threshold_agrees(doc: &str, body: &str) -> bool {
    let Some((doc_op, doc_value)) = doc_condition_facts(doc).compare else {
        return false;
    };
    let stated = collapse_whitespace(&doc.to_lowercase().replace('`', ""));
    let mut candidates = vec![body.to_string()];
    candidates.extend(split_boolean(body));
    candidates.into_iter().any(|candidate| {
        let Some((lhs, body_op, body_value)) = threshold(&candidate) else {
            return false;
        };
        stated.contains(&collapse_whitespace(&lhs)) && doc_op == body_op && doc_value == body_value
    })
}

/// Split a condition on top-level `&&`/`||`, keeping parenthesized groups.
fn split_boolean(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut at = 0usize;
    while at < bytes.len() {
        match bytes[at] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'&' | b'|' if depth == 0 && bytes.get(at + 1) == Some(&bytes[at]) => {
                out.push(text[start..at].to_string());
                at += 2;
                start = at;
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    out.push(text[start..].to_string());
    out
}

/// Presence phrases in a doc block. The fact model states one polarity, not
/// one per receiver.
fn presence_phrases(text: &str) -> usize {
    let lower = text.to_lowercase();
    [
        " is present",
        " is absent",
        " is some",
        " is none",
        " exists",
        " is missing",
    ]
    .iter()
    .map(|phrase| lower.matches(phrase).count())
    .sum()
}

fn return_guard(doc: &str, source: &str, name: &str, doc_span: &str) -> Option<Verdict> {
    // The Option form states the value's condition first and `None` second.
    // A doc that leads with `None` (`when None, or !(rest.is_empty())`) is the
    // inverse; reading it as the same pair proved a swapped doc.
    if let Some((rest, _)) = return_cue_rest(doc) {
        // `fenced_spans` drops the bare literals, so read the first token.
        let first = rest.trim_start().to_lowercase();
        if first.starts_with("`none`") || first.starts_with("none") || first.starts_with("`absent`")
        {
            return None;
        }
        // The alternative is `or None otherwise`; `and None otherwise` is a
        // conjunction, not the value's alternative, and was proved anyway.
        let lower = rest.to_lowercase();
        if let Some(at) = lower.find("`none`")
            && lower[..at].trim_end().ends_with("and")
        {
            return None;
        }
    }
    // A boolean sentence is only a contract when the function returns a bool.
    // A machine-written `Returns `true` when `Vec::new()`` on a `Vec<T>`
    // function claims a boolean the signature cannot return; the loose
    // comparator once "proved" it by matching the doc's expression to the
    // body's. This is a two-citation finding, not a proof.
    if boolean_call_cue(doc)
        && let Some(ret) = declared_return_type(source, name)
        && !boolean_bearing_return(&ret)
    {
        let line = definition_offset(source, name)
            .map(|at| source[..at].matches('\n').count() + 1)
            .unwrap_or(0);
        return Some(Verdict::Violated {
            law: "return-type",
            doc_span: doc_span.to_string(),
            source_span: format!("line {line}: fn {name} returns {ret}"),
        });
    }
    // A local class binding: `is_<noun>` over its plural set. The function's
    // name is the derived binding, so the doc's noun must be the function's.
    if let Some((rest, _)) = return_cue_rest(doc)
        && let Some((body, line)) = body_return_predicate(source, name)
    {
        if local_class_doc(&rest, &body, name) {
            return Some(Verdict::Satisfied);
        }
        if let Some(difference) = local_class_difference(&rest, &body, name) {
            return Some(Verdict::Violated {
                law: "local-class",
                doc_span: doc_span.to_string(),
                source_span: format!("line {line}: {difference}"),
            });
        }
    }
    // A value-mechanism sentence ("Returns the sum of `X`") is the value term
    // algebra's first slice; it is judged before the boolean cue path. It is
    // **authoritative**: a value sentence the law cannot match is a named
    // refusal, never a proof by the loose fact comparator (measured: a mutated
    // `let total = …sum(); total += 1` was Satisfied by the fact fallback).
    if let Some(rest) = value_return_rest(doc)
        && value_phrase_shape(&rest).is_some()
    {
        return Some(if value_mechanism_doc(&rest, source, name) {
            Verdict::Satisfied
        } else {
            Verdict::Refused("the value sentence does not match the body".to_string())
        });
    }
    let found = match doc_return_predicate(doc) {
        Ok(Some(found)) => found,
        Ok(None) => {
            // A prose condition with no fenced expression: the condition organ
            // compares the doc's facts (quantifier, methods, comparison) with
            // the body's returned expression. Only an agreement is returned —
            // every other outcome keeps the existing laws in charge, and a
            // `# Panics`/`# Safety` section is never read as a return.
            let lower = doc.to_lowercase();
            if lower.contains("# panics") || lower.contains("# safety") {
                return None;
            }
            if let Some((rest, _)) = return_cue_rest(doc)
                && let Some((body_text, body_line)) = body_return_predicate(source, name)
            {
                if condition_agrees(&rest, &body_text) || worded_threshold_agrees(&rest, &body_text)
                {
                    return Some(Verdict::Satisfied);
                }
                // Opposite presence polarity on the same receiver is a
                // finding, not a paraphrase: `text is nonempty` against
                // `text.trim().is_empty()`.
                if let Some(difference) = presence_polarity_difference(&rest, &body_text) {
                    return Some(Verdict::Violated {
                        law: "condition",
                        doc_span: doc_span.to_string(),
                        source_span: format!("line {body_line}: {difference}"),
                    });
                }
                // The agreement law is one-sided: a different number used to
                // fall through to the section law and vanish. A worded
                // threshold and a body threshold on the same subject are a
                // two-citation pair, so a different bound is a finding.
                if let Some(difference) = worded_threshold_difference(&rest, &body_text) {
                    // Cite this definition's line, not an earlier body that
                    // happens to print the same comparison.
                    let from = definition_offset(source, name).unwrap_or(0);
                    let line = source[from..]
                        .find(&body_text)
                        .map(|at| source[..from + at].matches('\n').count() + 1)
                        .unwrap_or(0);
                    return Some(Verdict::Violated {
                        law: "return-predicate",
                        doc_span: doc_span.to_string(),
                        source_span: format!("line {line}: {difference}"),
                    });
                }
            }
            return None;
        }
        Err(reason) => return Some(Verdict::Refused(reason)),
    };
    let Some((body_text, body_line)) = body_return_predicate(source, name) else {
        return Some(Verdict::Refused(
            "the body return predicate is not a single binding or expression".to_string(),
        ));
    };
    // A doc that quotes the condition as code is compared as code: the fenced
    // expression must be the body's expression, not merely agree on the fact
    // dimensions. Measured: the `wants_apply` doc (a cue list) was proved
    // against `wants_overwrite` (a different list) because the fact comparator
    // ignores the literals. A foreign body therefore refuses, never proves.
    // A doc that quotes its condition as code is compared as code: the
    // later strict comparator decides, not the fact reader (which ignores
    // literals and once proved the `wants_apply` doc against
    // `wants_overwrite`). A difference is a violation, not a refusal.
    let code_quoted = found.partial && code_shaped(&found.expr);
    // A worded conjunction is compared as a set of atoms: equal sets satisfy,
    // anything else refuses (never a finding invented from a paraphrase).
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && let Some(agrees) = conjunctive_agrees(&rest, &body_text)
    {
        if agrees {
            return Some(Verdict::Satisfied);
        }
        // A changed atom is usually a paraphrase, not a finding. The one
        // exception is a polarity flip on the same atom (`==` vs `!=`,
        // `is empty` vs `is not empty`): two citations, not a guess.
        if let Some(difference) = conjunctive_polarity_difference(&rest, &body_text) {
            return Some(Verdict::Violated {
                law: "condition",
                doc_span: doc_span.to_string(),
                source_span: format!("line {body_line}: {difference}"),
            });
        }
        return None;
    }
    // An option-membership doc ("`SET` contains the value of `CALL`") is
    // the `CALL.is_some_and(|v| SET.contains(v))` body: spans compared
    // exactly, so this path is not gated by `code_quoted`.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && option_membership_doc(&rest, &body_text)
    {
        return Some(Verdict::Satisfied);
    }
    // A cue-list doc ("`RECV` contains any cue from `LIST`") is the
    // `LIST.iter().any(|cue| RECV.contains(cue))` body, directly or
    // through one delegation hop. Exact span identity, as above.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && cue_list_doc(&rest, &body_text, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // A cue-list conjunction doc is a `LIST.iter().any` test per
    // conjunct, clauses matched one-to-one. Exact spans, as above.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && cue_conjunction_doc(&rest, &body_text, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // A literal-disjunction doc ("`RECV` contains `LIT` or `LIT`") is the
    // `RECV.contains(LIT) || …` body. Exact spans, as above.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && literal_disjunction_doc(&rest, &body_text, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // A let-expanded conjunction doc: simple lets substituted into the
    // tail, each conjunct matched clause-by-clause. Exact spans.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && let_expanded_conjunction_doc(&rest, &body_text, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // An OR-of-ANDs doc (alternatives as ". Also returns `true` when "
    // sentences) is an early-return-true guard plus a conjunctive tail.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && or_conjunction_doc(&rest, &body_text, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // A disjunction of different atom kinds (presence or value test).
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && mixed_atom_disjunction_doc(&rest, &body_text)
    {
        return Some(Verdict::Satisfied);
    }
    // A mixed-receiver disjunction doc is the `A.m(..) || B.n(..)` body.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && mixed_literal_doc(&rest, &body_text, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // A range-prefix doc ("`CALL` is present and `SRC` at its start begins
    // with `LIT`") is the `CALL.is_some_and(|(start, _)| ...)` body.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && range_prefix_doc(&rest, &body_text)
    {
        return Some(Verdict::Satisfied);
    }
    // A variant-set doc ("some element of `X` is one of `P`, `Q`") is the
    // `X.iter().any(|b| matches!(b, P | Q))` body.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && matches_set_doc(&rest, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // A digest doc ("`X` is the FNV-1a hash of `Y`") is the
    // `X == fnv1a64(Y)` body.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && digest_doc(&rest, &body_text)
    {
        return Some(Verdict::Satisfied);
    }
    // A last-segment doc ("the last dot-separated segment of `X` starts
    // with `Y`") is the `X.rsplit(SEP)…starts_with(Y)` body.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && last_segment_doc(&rest, &body_text)
    {
        return Some(Verdict::Satisfied);
    }
    // A match-on-call doc ("`CALL` is `PATTERN`") is the
    // `matches!(CALL, PATTERN)` body, with let-bound call arguments
    // stated by their RHS. Exact span identity, as above.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && match_call_doc(&rest, &body_text, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // An option-method doc ("the value of `CALL` is METHOD") is the
    // `CALL.is_some_and(|v| v.METHOD())` body. Exact span, method named.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && option_method_doc(&rest, &body_text)
    {
        return Some(Verdict::Satisfied);
    }
    // An is_some_and-field doc ("`CALL` is present and its `FIELD` …") is
    // the `CALL.is_some_and(|v| v.FIELD …)` body. Exact, as above.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && is_some_and_field_doc(&rest, &body_text)
    {
        return Some(Verdict::Satisfied);
    }
    // A single-membership doc ("`SET` contains `ARG`") is the body's
    // membership atom, exact spans (the condition organ is gated off for
    // two-span docs by `code_quoted`, so this path is ungated like the
    // other targeted shapes).
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && membership_doc(&rest, &body_text, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // A field-any doc ("`LIST` contains an entry whose FIELD is `ARG`")
    // is the `LIST.iter().any(|v| v.FIELD == ARG)` body. Exact spans.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && field_any_doc(&rest, &body_text, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // A nested-any doc ("`OUTER` contains `ARG`") is the nested
    // `iter().any` membership body, with a let-bound argument stated by
    // its RHS. Exact span identity, as above.
    if found.partial
        && let Some((rest, _)) = return_cue_rest(doc)
        && nested_any_doc(&rest, &body_text, source, name)
    {
        return Some(Verdict::Satisfied);
    }
    // A partial doc (`Returns true if <prose>`) has no closed expression to
    // compare. The condition organ reads the prose as facts; only an agreement
    // satisfies, and everything else keeps the existing refusal.
    if found.partial
        && !code_quoted
        && let Some((rest, _)) = return_cue_rest(doc)
        && condition_agrees(&rest, &body_text)
    {
        return Some(Verdict::Satisfied);
    }
    // An ok/err doc (`… when `f()` is ok`) states the body's `.is_ok()`;
    // `is err` states `.is_err()`. Same shape as presence.
    if found.partial
        && !code_quoted
        && let Some((rest, _)) = return_cue_rest(doc)
    {
        let outside = outside_fences(&rest);
        for (phrase, suffix) in [("is ok", ".is_ok()"), ("is err", ".is_err()")] {
            if outside.contains(phrase)
                && let Some(receiver) = body_text.trim().strip_suffix(suffix)
                && collapse_space(receiver) == collapse_space(&found.expr)
            {
                return Some(Verdict::Satisfied);
            }
        }
    }
    // A presence doc (`… when `f(x)` is present`) states the body's
    // `.is_some()`; `is absent`/`is missing` states `.is_none()`. The receiver
    // is the atom and the worded suffix is the relation, so the proof has two
    // sides — the same shape as `f(x) is greater than 2` for `f(x) > 2`.
    if found.partial
        && !code_quoted
        && let Some((rest, _)) = return_cue_rest(doc)
        && let Some(present) = presence_cue(&outside_fences(&rest))
    {
        let suffix = if present { ".is_some()" } else { ".is_none()" };
        if let Some(receiver) = body_text.trim().strip_suffix(suffix)
            && collapse_space(receiver) == collapse_space(&found.expr)
        {
            return Some(Verdict::Satisfied);
        }
    }
    let doc_pred = Pred::parse(&found.expr);
    let body_pred = Pred::parse(&body_text);
    // The full-predicate path delegates to the one comparison law
    // (`compare_predicates`, shared with doc-drift); the partial path keeps
    // its stricter shared-threshold-only semantics.
    // A partial doc has no closed expression: two fenced atoms in prose
    // (`Look::Start is satisfied at`) are joined into a code-shaped text, but
    // the sentence is a definition, not a predicate. The full comparison is
    // for a whole fenced expression only; a partial doc keeps the stricter
    // shared-threshold law and otherwise refuses (measured on regex-automata:
    // `is_start` was a false `guard` finding).
    let (difference, refused) = if found.partial {
        // A partial doc may still agree with the body (the worded forms above
        // prove many), but a *difference* is not a finding: two fenced atoms
        // in prose (`Look::Start is satisfied at`) are a definition, not a
        // closed predicate. Measured: regex-automata's `is_start` was a false
        // `guard` finding, while eight real proofs in `crates` used the
        // agreement path.
        // A shared threshold with a different value is the real finding
        // (`energy >= 1.8` vs `energy >= 1.75`); a prose-only difference is
        // not. An agreement proves.
        // The worded condition lives in the prose part, not in the fenced
        // `true`; a threshold pair on the same subject is still exact.
        // Measured: `contains_word_ci` with the body changed from `> 0` to
        // `> 1` refused instead of finding, and an equivalent `0 < count`
        // refused instead of holding.
        let worded = return_cue_rest(doc);
        if worded
            .as_ref()
            .is_some_and(|(rest, _)| worded_threshold_agrees(rest, &body_text))
        {
            (None, None)
        } else if let Some(difference) = worded
            .as_ref()
            .and_then(|(rest, _)| worded_threshold_difference(rest, &body_text))
        {
            (Some(difference), None)
        } else if let Some(difference) = partial_difference(&doc_pred, &body_pred) {
            (Some(difference), None)
        } else {
            match compare_predicates(&found.expr, &body_text, &|_| false) {
                PredicateComparison::Agree => (None, None),
                PredicateComparison::Differ(_) => (
                    None,
                    Some("the doc's prose part is not a closed boolean form".to_string()),
                ),
                PredicateComparison::Incomparable(reason) => (None, Some(reason)),
            }
        }
    } else {
        match compare_predicates(&found.expr, &body_text, &|_| false) {
            PredicateComparison::Agree => (None, None),
            PredicateComparison::Differ(difference) => (Some(difference), None),
            PredicateComparison::Incomparable(reason) => (None, Some(reason)),
        }
    };
    if let Some(reason) = refused {
        return Some(Verdict::Refused(reason));
    }
    match difference {
        None => Some(Verdict::Satisfied),
        Some(difference) => {
            let doc_line = found.line;
            let doc_span = if doc_span
                .rsplit(':')
                .next()
                .is_some_and(|tail| tail.parse::<u32>().is_ok())
            {
                doc_span.to_string()
            } else {
                // `documented_contract` returns the contiguous doc lines that
                // sit above the declaration; the file line is the function
                // line minus the block's height, plus the predicate's offset.
                let fn_line = source
                    .find(&format!("fn {name}"))
                    .map(|at| source[..at].matches('\n').count() + 1)
                    .unwrap_or(1);
                let block = doc.lines().count();
                let start = fn_line.saturating_sub(block);
                format!("{doc_span}:{}", start + doc_line.saturating_sub(1))
            };
            Some(Verdict::Violated {
                law: "guard",
                doc_span,
                source_span: format!("line {body_line}: {body_text} ({difference})"),
            })
        }
    }
}

fn mask_noncode(source: &str) -> String {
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
        if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'/') {
            let start = index;
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            blank(&mut out, start, index);
            continue;
        }
        if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
            let start = index;
            let mut depth = 1usize;
            index += 2;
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
        if bytes[index] == b'"' {
            let start = index;
            let mut hashes = 0usize;
            let mut prefix = index;
            while prefix > 0 && bytes[prefix - 1] == b'#' {
                hashes += 1;
                prefix -= 1;
            }
            let raw = prefix > 0 && bytes[prefix - 1] == b'r';
            index += 1;
            if raw {
                while index < bytes.len() {
                    if bytes[index] == b'"' {
                        let mut close = 0usize;
                        let mut cursor = index + 1;
                        while cursor < bytes.len() && bytes[cursor] == b'#' && close < hashes {
                            close += 1;
                            cursor += 1;
                        }
                        if close == hashes {
                            index = cursor;
                            break;
                        }
                    }
                    index += 1;
                }
            } else {
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index += 2;
                        continue;
                    }
                    if bytes[index] == b'"' {
                        index += 1;
                        break;
                    }
                    index += 1;
                }
            }
            blank(&mut out, start, index);
            continue;
        }
        if bytes[index] == b'\'' {
            let start = index;
            index += 1;
            if bytes.get(index) == Some(&b'\\') {
                index += 1;
                while index < bytes.len() && bytes[index] != b'\'' && bytes[index] != b'\n' {
                    index += 1;
                }
                if bytes.get(index) == Some(&b'\'') {
                    index += 1;
                    blank(&mut out, start, index);
                    continue;
                }
                index = start + 1;
                continue;
            }
            if bytes.get(index + 1) == Some(&b'\'') {
                index += 2;
                blank(&mut out, start, index);
                continue;
            }
            if let Some(ch) = source[index..].chars().next() {
                let width = ch.len_utf8();
                if bytes.get(index + width) == Some(&b'\'') {
                    index += width + 1;
                    blank(&mut out, start, index);
                    continue;
                }
            }
            index = start + 1;
            continue;
        }
        index += 1;
    }
    String::from_utf8(out).unwrap_or_default()
}

fn matching_brace_ignoring_comments(source: &str, open: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut depth = 0i32;
    let mut index = open;
    while index < bytes.len() {
        match bytes[index] {
            b'/' if bytes.get(index + 1) == Some(&b'/') => {
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
                continue;
            }
            b'/' if bytes.get(index + 1) == Some(&b'*') => {
                index += 2;
                let mut nest = 1usize;
                while index < bytes.len() && nest > 0 {
                    if bytes[index] == b'/' && bytes.get(index + 1) == Some(&b'*') {
                        nest += 1;
                        index += 2;
                    } else if bytes[index] == b'*' && bytes.get(index + 1) == Some(&b'/') {
                        nest -= 1;
                        index += 2;
                    } else {
                        index += 1;
                    }
                }
                continue;
            }
            b'"' => {
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index += 2;
                        continue;
                    }
                    if bytes[index] == b'"' {
                        index += 1;
                        break;
                    }
                    index += 1;
                }
                continue;
            }
            b'r' if matches!(bytes.get(index + 1), Some(b'"' | b'#')) => {
                let mut hashes = 0usize;
                let mut cursor = index + 1;
                while bytes.get(cursor) == Some(&b'#') {
                    hashes += 1;
                    cursor += 1;
                }
                if bytes.get(cursor) == Some(&b'"') {
                    cursor += 1;
                    while cursor < bytes.len() {
                        if bytes[cursor] == b'"' {
                            let mut close = cursor + 1;
                            let mut seen = 0usize;
                            while seen < hashes && bytes.get(close) == Some(&b'#') {
                                seen += 1;
                                close += 1;
                            }
                            if seen == hashes {
                                cursor = close;
                                break;
                            }
                        }
                        cursor += 1;
                    }
                    index = cursor;
                    continue;
                }
                index += 1;
                continue;
            }
            b'\'' => {
                // A char literal `'{'` or an escape; a lifetime `'a` has no
                // closing quote within two bytes.
                if bytes.get(index + 2) == Some(&b'\'') {
                    index += 3;
                    continue;
                }
                if bytes.get(index + 1) == Some(&b'\\') && bytes.get(index + 3) == Some(&b'\'') {
                    index += 4;
                    continue;
                }
                index += 1;
                continue;
            }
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

/// Whether the body indexes into a collection (`bytes[position]`), which can
/// panic with an out-of-bounds index. A bracket after an identifier, `]`, or
/// `)` is an index; a type or array literal is not.
fn index_site(body: &str) -> bool {
    let bytes = body.as_bytes();
    for index in 1..bytes.len() {
        if bytes[index] != b'[' {
            continue;
        }
        let mut previous = index - 1;
        while previous > 0 && bytes[previous].is_ascii_whitespace() {
            previous -= 1;
        }
        let byte = bytes[previous];
        if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b']' || byte == b')' {
            return true;
        }
    }
    false
}

/// A pure std accessor whose call cannot panic on a slice/str. A user method
/// with the same name is the falsifier; the table is closed and a miss is a
/// named gap, never a guess.
const PURE_STD_METHODS: [&str; 18] = [
    "len",
    "is_empty",
    "as_bytes",
    "as_str",
    "as_slice",
    "as_ptr",
    "as_mut_ptr",
    "iter",
    "into_iter",
    "copied",
    "cloned",
    "first",
    "last",
    "get",
    "chars",
    "bytes",
    "starts_with",
    "ends_with",
];

/// Count calls: an identifier followed by `(` that is not a macro or keyword.
/// A `.len()`/`.is_empty()`-style pure accessor is not counted: it cannot hide
/// a panic, and counting it made the `# Panics` law refuse a body that cannot
/// panic (measured: regex-automata's `is_end`, `at == haystack.len()`).
fn call_count(body: &str) -> usize {
    let bytes = body.as_bytes();
    let mut count = 0usize;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_alphabetic() || byte == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            let word = &body[start..index];
            let method = start > 0 && bytes[start - 1] == b'.';
            if bytes.get(index) == Some(&b'(')
                && !(method && PURE_STD_METHODS.contains(&word))
                && !matches!(
                    word,
                    "if" | "for"
                        | "while"
                        | "match"
                        | "return"
                        | "fn"
                        | "in"
                        | "as"
                        | "loop"
                        | "move"
                        | "Some"
                        | "Ok"
                        | "Err"
                )
            {
                count += 1;
            }
            continue;
        }
        index += 1;
    }
    count
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Receiver {
    Free,
    SelfType,
    Field(String),
    /// A parameter or a `let` binding, with its declared term when one is
    /// written. It never targets a workspace function by name.
    Local(String),
    /// A receiver that is itself a call expression, kept as masked text.
    Expr(String),
    Type(String),
    Unknown,
}

#[derive(Debug, Clone)]
struct Call {
    name: String,
    receiver: Receiver,
}

/// One parsed function in a file.
#[derive(Debug, Clone)]
struct FnFacts {
    unsafe_fn: bool,
    public: bool,
    panic_site: bool,
    arithmetic: bool,
    macro_site: bool,
    calls: Vec<Call>,
    /// The type whose `impl` contains this function, when there is one.
    impl_type: Option<String>,
    /// The enclosing impl is `impl Trait for Type`, or this is an enclosing
    /// trait's default method.
    trait_impl: bool,
    /// Generic parameter names of the enclosing impl or trait.
    params: Vec<String>,
    /// The declared return term, when the syntax states one.
    ret: Option<TypeTerm>,
    /// The raw return text after `->`, before term parsing.
    ret_text: Option<String>,
    /// Parameters and `let` bindings, with a declared base type when known.
    locals: BTreeMap<String, Option<LocalKind>>,
    /// The body passes a function value (`T::lt`) to a callee; that callback
    /// may panic.
    indirect: bool,
    line: usize,
}

/// Every function in one file, with a same-file call graph. A documented panic
/// in a callee is resolved here instead of refused.
#[derive(Debug, Clone, Default)]
pub struct FileFacts {
    /// The crate root this file belongs to (the directory above `src`).
    root: String,
    /// Every definition of a name. An overloaded name is resolved only when
    /// every candidate reaches a panic, so the answer is the same whichever
    /// definition the compiler chose.
    functions: BTreeMap<String, Vec<FnFacts>>,
    fields: BTreeMap<String, BTreeMap<String, TypeTerm>>,
    /// Calls in each `#[should_panic]` test in this file.
    witnesses: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnknownReason {
    NoBody,
    AmbiguousName,
    Callback,
    UnresolvedCall,
}

impl UnknownReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::NoBody => "no parsed body",
            Self::AmbiguousName => "ambiguous name",
            Self::Callback => "panic in a callback",
            Self::UnresolvedCall => "unresolved callee",
        }
    }
}

/// A pure std accessor on a declared parameter: `haystack.len()`,
/// `bytes.is_empty()`, `s.as_bytes()`. It cannot hide a panic, so the
/// `# Panics` graph must not call it unresolved.
fn pure_std_accessor(call: &Call, locals: &BTreeMap<String, Option<LocalKind>>) -> bool {
    if !PURE_STD_METHODS.contains(&call.name.as_str()) {
        return false;
    }
    let name = match &call.receiver {
        // A bare method receiver parses as a field name; a `self.field`
        // receiver is a field of the owner, whose type is not this table.
        Receiver::Field(name) | Receiver::Local(name) => name,
        _ => return false,
    };
    match locals.get(name) {
        // An untyped local is a slice/str shape in this fragment.
        Some(None) => true,
        Some(Some(LocalKind::Type(term))) => std_container(&term.name),
        _ => false,
    }
}

/// A std container type whose accessor methods cannot panic on a valid value:
/// a slice, a `str`, `Vec`, or `String`. A user type's same-named method is the
/// falsifier; the check is a type table, not a name guess.
fn std_container(name: &str) -> bool {
    let name = name.replace(' ', "");
    let name = name
        .strip_prefix('&')
        .map(|rest| rest.strip_prefix("mut").unwrap_or(rest))
        .unwrap_or(&name);
    name.starts_with('[')
        || name == "str"
        || name == "slice"
        || name.starts_with("Vec<")
        || name.starts_with("String")
        || name.starts_with('[')
}

fn identifier(text: &str) -> Option<String> {
    let text = text.trim_start();
    let name: String = text
        .chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
        .collect();
    if name.is_empty() || name.chars().next()?.is_ascii_digit() {
        return None;
    }
    Some(name)
}

/// Parameters and `let` bindings of a function, with a declared base type when
/// the syntax states one. A closure or a function value has no type here.
/// Where a local's type comes from when the syntax states it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum LocalKind {
    Type(TypeTerm),
    /// `let x = &self.field`: the type is the owner's field type.
    Field(String),
}

fn local_names(header: &str, body: &str) -> BTreeMap<String, Option<LocalKind>> {
    let mut out = BTreeMap::new();
    if let Some(open) = header.find('(')
        && let Some(close) = header[open..].find(')').map(|offset| open + offset)
    {
        for param in split_top_level(&header[open + 1..close]) {
            let param = param.trim();
            let Some((left, right)) = param.split_once(':') else {
                continue;
            };
            let left = left.trim().trim_start_matches("mut ").trim();
            if left == "self" || left.starts_with("&self") {
                continue;
            }
            if let Some(name) = identifier(left) {
                out.insert(name, parse_term(right).map(LocalKind::Type));
            }
        }
    }
    let bytes = body.as_bytes();
    let mut index = 0usize;
    while index + 3 < bytes.len() {
        if bytes[index..].starts_with(b"let")
            && (index == 0 || !is_ident_byte(bytes[index - 1]))
            && bytes
                .get(index + 3)
                .is_some_and(|byte| !is_ident_byte(*byte))
        {
            let mut cursor = index + 3;
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if bytes[cursor..].starts_with(b"mut ") {
                cursor += 4;
            }
            let start = cursor;
            if start < bytes.len() && (bytes[start].is_ascii_alphabetic() || bytes[start] == b'_') {
                while cursor < bytes.len() && is_ident_byte(bytes[cursor]) {
                    cursor += 1;
                }
                let name = &body[start..cursor];
                let mut rest = cursor;
                while rest < bytes.len() && bytes[rest].is_ascii_whitespace() {
                    rest += 1;
                }
                let kind = if bytes.get(rest) == Some(&b':') {
                    let type_start = rest + 1;
                    let mut end = type_start;
                    while end < bytes.len() && bytes[end] != b'=' && bytes[end] != b';' {
                        end += 1;
                    }
                    parse_term(&body[type_start..end]).map(LocalKind::Type)
                } else {
                    self_field_initializer(body, rest)
                };
                out.insert(name.to_string(), kind);
                index = cursor;
                continue;
            }
            // A destructuring pattern: every identifier inside the parentheses.
            if bytes.get(cursor) == Some(&b'(')
                && let Some(close) = body[cursor..].find(')')
            {
                for part in split_top_level(&body[cursor + 1..cursor + close]) {
                    if let Some(name) = identifier(part.trim().trim_start_matches("mut ")) {
                        out.insert(name, None);
                    }
                }
                index = cursor + close;
                continue;
            }
        }
        index += 1;
    }
    out
}

/// `let x = &self.field` (or `self.field`) names the owner's field type.
fn self_field_initializer(body: &str, mut cursor: usize) -> Option<LocalKind> {
    let bytes = body.as_bytes();
    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    if bytes.get(cursor) != Some(&b'=') {
        return None;
    }
    cursor += 1;
    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    if bytes.get(cursor) == Some(&b'&') {
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
            cursor += 1;
        }
        if bytes[cursor..].starts_with(b"mut ") {
            cursor += 4;
        }
    }
    let rest = &body[cursor..];
    let rest = rest.strip_prefix("self.")?;
    let field: String = rest
        .chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
        .collect();
    if field.is_empty() {
        return None;
    }
    Some(LocalKind::Field(field))
}

fn split_top_level(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (index, ch) in text.char_indices() {
        match ch {
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(&text[start..]);
    out
}

fn base_type(ty: &str) -> Option<String> {
    let mut text = ty.trim();
    loop {
        text = text.trim();
        if let Some(rest) = text.strip_prefix('&') {
            text = rest;
            continue;
        }
        if let Some(rest) = text.strip_prefix("mut ") {
            text = rest;
            continue;
        }
        if let Some(rest) = text.strip_prefix("pub ") {
            text = rest;
            continue;
        }
        if let Some(rest) = text.strip_prefix('\'') {
            // A lifetime: skip `'a` and the space after it.
            text = rest
                .split_once(char::is_whitespace)
                .map(|(_, rest)| rest)
                .unwrap_or("");
            continue;
        }
        break;
    }
    let head = text.split('<').next().unwrap_or(text).trim();
    if head.starts_with('[') {
        // `[T]` and `[T; N]`: methods live in `impl<T> [T]`.
        return Some("slice".to_string());
    }
    if head.contains("::<")
        || head.starts_with("Self::")
        || head.starts_with("fn(")
        || head.starts_with('(')
    {
        return None;
    }
    // A path may name an external or same-named type (`base::HashMap` is
    // hashbrown's, not std's). Without module resolution the last segment is
    // not a key, so the field type refuses.
    if head.contains("::") {
        return None;
    }
    identifier(head)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemKind {
    Fn,
    Impl,
    Struct,
    Trait,
}

/// One item found by the single token-aware pass. Ranges are byte offsets into
/// the masked source; a function body and an impl/trait body are inner ranges.
#[derive(Debug, Clone)]
struct Item {
    kind: ItemKind,
    name: String,
    trait_name: Option<String>,
    params: Vec<String>,
    start: usize,
    header_end: usize,
    body: Option<(usize, usize)>,
    tuple: bool,
}

fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn skip_ws(source: &str, mut cursor: usize) -> usize {
    let bytes = source.as_bytes();
    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    cursor
}

fn ident_at(source: &str, cursor: usize) -> Option<&str> {
    let bytes = source.as_bytes();
    if cursor >= bytes.len() || !is_ident_start(bytes[cursor]) {
        return None;
    }
    let mut end = cursor;
    while end < bytes.len() && is_ident_byte(bytes[end]) {
        end += 1;
    }
    Some(&source[cursor..end])
}

fn matching_delim(source: &str, open: usize, opener: u8, closer: u8) -> Option<usize> {
    let bytes = source.as_bytes();
    if bytes.get(open) != Some(&opener) {
        return None;
    }
    let mut depth = 0i32;
    for (index, byte) in bytes.iter().enumerate().skip(open) {
        if *byte == opener {
            depth += 1;
        } else if *byte == closer {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

/// The first `{` or `;` after `cursor`: a function body opener or a
/// declaration terminator.
fn body_opener(source: &str, cursor: usize) -> Option<(usize, u8)> {
    let bytes = source.as_bytes();
    let mut index = cursor;
    while index < bytes.len() {
        match bytes[index] {
            b'{' | b';' => return Some((index, bytes[index])),
            _ => index += 1,
        }
    }
    None
}

fn generic_params(generics: &str) -> Vec<String> {
    let mut params = Vec::new();
    for part in split_top_level(generics) {
        let part = part.trim();
        if part.starts_with('\'') {
            continue;
        }
        let part = part.strip_prefix("const ").unwrap_or(part).trim();
        if let Some(name) = ident_at(part, 0) {
            params.push(name.to_string());
        }
    }
    params
}

fn scan_items(source: &str) -> Vec<Item> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if !is_ident_start(bytes[index]) {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && is_ident_byte(bytes[index]) {
            index += 1;
        }
        let word = &source[start..index];
        let item = match word {
            "fn" => scan_fn(source, start, index),
            // `-> impl Trait`, `: impl Trait`, `&impl Trait` are type
            // positions; an item impl starts a statement.
            "impl" if item_context(bytes, start) => scan_impl(source, start, index),
            "struct" => scan_struct(source, start, index),
            "trait" => scan_trait(source, start, index),
            _ => None,
        };
        if let Some(item) = item {
            out.push(item);
        }
    }
    out
}

/// Whether a keyword starts a statement rather than appearing in a type
/// position.
fn item_context(bytes: &[u8], start: usize) -> bool {
    let mut cursor = start;
    while cursor > 0 && bytes[cursor - 1].is_ascii_whitespace() {
        cursor -= 1;
    }
    if cursor == 0 {
        return true;
    }
    !matches!(
        bytes[cursor - 1],
        b':' | b'=' | b',' | b'(' | b'<' | b'>' | b'&' | b'+' | b'-'
    )
}

fn scan_fn(source: &str, start: usize, after: usize) -> Option<Item> {
    let cursor = skip_ws(source, after);
    let name = ident_at(source, cursor)?.to_string();
    let open = source[cursor + name.len()..].find('(')? + cursor + name.len();
    let close = matching_delim(source, open, b'(', b')')?;
    let (header_end, opener) = body_opener(source, close + 1)?;
    let body = if opener == b'{' {
        let end = matching_brace_ignoring_comments(source, header_end)?;
        Some((header_end + 1, end))
    } else {
        None
    };
    Some(Item {
        kind: ItemKind::Fn,
        name,
        trait_name: None,
        params: Vec::new(),
        start,
        header_end,
        body,
        tuple: false,
    })
}

fn scan_impl(source: &str, start: usize, after: usize) -> Option<Item> {
    let mut cursor = skip_ws(source, after);
    let mut params = Vec::new();
    if source.as_bytes().get(cursor) == Some(&b'<') {
        let close = matching_delim(source, cursor, b'<', b'>')?;
        params = generic_params(&source[cursor + 1..close]);
        cursor = skip_ws(source, close + 1);
    }
    let open = source[cursor..].find('{')? + cursor;
    let header = &source[cursor..open];
    let (trait_part, owner_part) = match find_top(header, " for ") {
        Some(at) => (Some(&header[..at]), &header[at + " for ".len()..]),
        None => (None, header),
    };
    let owner = base_name(owner_part)?;
    let trait_name = trait_part.and_then(base_name);
    let close = matching_brace_ignoring_comments(source, open)?;
    Some(Item {
        kind: ItemKind::Impl,
        name: owner,
        trait_name,
        params,
        start,
        header_end: open,
        body: Some((open + 1, close)),
        tuple: false,
    })
}

fn scan_struct(source: &str, start: usize, after: usize) -> Option<Item> {
    let cursor = skip_ws(source, after);
    let name = ident_at(source, cursor)?.to_string();
    let mut cursor = cursor + name.len();
    if source.as_bytes().get(cursor) == Some(&b'<') {
        let close = matching_delim(source, cursor, b'<', b'>')?;
        cursor = close + 1;
    }
    let cursor = skip_ws(source, cursor);
    match source.as_bytes().get(cursor) {
        Some(b'{') => {
            let close = matching_brace_ignoring_comments(source, cursor)?;
            Some(Item {
                kind: ItemKind::Struct,
                name,
                trait_name: None,
                params: Vec::new(),
                start,
                header_end: cursor,
                body: Some((cursor + 1, close)),
                tuple: false,
            })
        }
        Some(b'(') => {
            let close = matching_delim(source, cursor, b'(', b')')?;
            Some(Item {
                kind: ItemKind::Struct,
                name,
                trait_name: None,
                params: Vec::new(),
                start,
                header_end: cursor,
                body: Some((cursor + 1, close)),
                tuple: true,
            })
        }
        _ => None,
    }
}

fn scan_trait(source: &str, start: usize, after: usize) -> Option<Item> {
    let cursor = skip_ws(source, after);
    let name = ident_at(source, cursor)?.to_string();
    let mut cursor = cursor + name.len();
    if source.as_bytes().get(cursor) == Some(&b'<') {
        let close = matching_delim(source, cursor, b'<', b'>')?;
        cursor = close + 1;
    }
    let open = source[cursor..].find('{')? + cursor;
    let close = matching_brace_ignoring_comments(source, open)?;
    Some(Item {
        kind: ItemKind::Trait,
        name,
        trait_name: None,
        params: Vec::new(),
        start,
        header_end: open,
        body: Some((open + 1, close)),
        tuple: false,
    })
}

/// Find `needle` at delimiter depth zero.
fn find_top(text: &str, needle: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut index = 0usize;
    while index + needle.len() <= bytes.len() {
        match bytes[index] {
            b'<' | b'(' | b'[' => depth += 1,
            b'>' | b')' | b']' => depth -= 1,
            _ => {}
        }
        if depth == 0 && text[index..].starts_with(needle) {
            return Some(index);
        }
        index += 1;
    }
    None
}

/// The base type name of an impl owner or trait: `&mut Foo<T>` -> `Foo`,
/// `[T]` -> `slice`, `a::B` -> `B`.
fn base_name(text: &str) -> Option<String> {
    let text = text
        .trim()
        .trim_start_matches('&')
        .trim_start_matches("mut ")
        .trim();
    let head = text.split('<').next().unwrap_or(text).trim();
    if head.starts_with('[') {
        return Some("slice".to_string());
    }
    let last = head.rsplit("::").next().unwrap_or(head).trim();
    identifier(last)
}

/// A type term: a name and its arguments. The same object is a code type, a
/// method's declared return, and the receiver of the next call.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct TypeTerm {
    name: String,
    args: Vec<TypeTerm>,
}

impl TypeTerm {
    fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            args: Vec::new(),
        }
    }

    fn unknown() -> Self {
        Self::new("?")
    }
}

/// The declared return type text after the parameter list.
pub(crate) fn return_text(header: &str) -> Option<&str> {
    let bytes = header.as_bytes();
    let mut depth = 0i32;
    let mut closed = false;
    let mut arrow = None;
    let mut index = 0usize;
    while index + 1 < bytes.len() {
        match bytes[index] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    closed = true;
                }
            }
            b'-' if closed && arrow.is_none() && bytes[index + 1] == b'>' => {
                arrow = Some(index + 2);
            }
            _ => {}
        }
        index += 1;
    }
    let rest = &header[arrow?..];
    let rest = crate::signature::before_where(rest).trim();
    (!rest.is_empty()).then_some(rest)
}

fn parse_term(text: &str) -> Option<TypeTerm> {
    let mut text = text.trim();
    loop {
        text = text.trim();
        if let Some(rest) = text.strip_prefix('&') {
            text = rest;
            continue;
        }
        if let Some(rest) = text.strip_prefix("mut ") {
            text = rest;
            continue;
        }
        if let Some(rest) = text.strip_prefix("pub ") {
            text = rest;
            continue;
        }
        if let Some(rest) = text.strip_prefix('\'') {
            text = rest
                .split_once(char::is_whitespace)
                .map(|(_, rest)| rest)
                .unwrap_or("");
            continue;
        }
        break;
    }
    if text.is_empty()
        || text.starts_with('(')
        || text.starts_with("dyn ")
        || text.starts_with("impl ")
        || text.starts_with("fn(")
        || text.starts_with('*')
        || text.starts_with('!')
    {
        return None;
    }
    if text.starts_with('[') {
        return Some(TypeTerm::new("slice"));
    }
    let (head, args) = match text.find('<') {
        Some(open) => {
            let close = matching_delim(text, open, b'<', b'>')?;
            let inner = &text[open + 1..close];
            let args = split_top_level(inner)
                .into_iter()
                .map(|part| parse_term(part).unwrap_or_else(TypeTerm::unknown))
                .collect();
            (&text[..open], args)
        }
        None => (text, Vec::new()),
    };
    let head = head.trim();
    // A path can name an external or same-named type; only a bare name is a
    // key in this workspace.
    if head.contains("::") {
        return None;
    }
    let name = identifier(head)?;
    Some(TypeTerm { name, args })
}

fn substitute(term: &TypeTerm, map: &BTreeMap<String, TypeTerm>) -> TypeTerm {
    if let Some(replacement) = map.get(&term.name) {
        return replacement.clone();
    }
    TypeTerm {
        name: term.name.clone(),
        args: term.args.iter().map(|arg| substitute(arg, map)).collect(),
    }
}

/// Split `receiver.method(args)` or `Type::method(args)` into the receiver
/// text, the method name, and whether the call is associated.
fn split_last_call(text: &str) -> Option<(&str, &str, bool)> {
    let bytes = text.as_bytes();
    if bytes.last() != Some(&b')') {
        return None;
    }
    let mut depth = 0i32;
    let mut open = None;
    let mut index = bytes.len();
    while index > 0 {
        index -= 1;
        match bytes[index] {
            b')' => depth += 1,
            b'(' => {
                depth -= 1;
                if depth == 0 {
                    open = Some(index);
                    break;
                }
            }
            _ => {}
        }
    }
    let open = open?;
    let mut name_end = open;
    while name_end > 0 && bytes[name_end - 1].is_ascii_whitespace() {
        name_end -= 1;
    }
    let mut name_start = name_end;
    while name_start > 0 && is_ident_byte(bytes[name_start - 1]) {
        name_start -= 1;
    }
    if name_start == name_end {
        return None;
    }
    let mut dot = name_start;
    while dot > 0 && bytes[dot - 1].is_ascii_whitespace() {
        dot -= 1;
    }
    if dot == 0 {
        return None;
    }
    if bytes[dot - 1] == b'.' {
        return Some((text[..dot - 1].trim(), &text[name_start..name_end], false));
    }
    if dot >= 2 && bytes[dot - 1] == b':' && bytes[dot - 2] == b':' {
        return Some((text[..dot - 2].trim(), &text[name_start..name_end], true));
    }
    None
}

/// Strip balanced outer parentheses, references, and derefs from an
/// expression. The term layer does not distinguish `&T` from `*T`.
fn strip_wrappers(text: &str) -> &str {
    let mut text = text.trim();
    loop {
        if let Some(rest) = text.strip_prefix('&') {
            text = rest.trim_start();
            if let Some(rest) = text.strip_prefix("mut ") {
                text = rest.trim_start();
            }
            continue;
        }
        if let Some(rest) = text.strip_prefix('*') {
            text = rest.trim_start();
            continue;
        }
        if text.starts_with('(')
            && text.ends_with(')')
            && matching_delim(text, 0, b'(', b')') == Some(text.len() - 1)
        {
            text = text[1..text.len() - 1].trim();
            continue;
        }
        break;
    }
    text
}

/// The receiver expression before `dot`, balanced over brackets and calls.
fn receiver_span(body: &str, dot: usize) -> Option<&str> {
    let bytes = body.as_bytes();
    let mut end = dot;
    while end > 0 && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    let mut begin = end;
    loop {
        if begin == 0 {
            break;
        }
        let byte = bytes[begin - 1];
        if is_ident_byte(byte) || byte == b'.' || byte == b':' {
            begin -= 1;
            continue;
        }
        if byte == b')' || byte == b']' {
            let (opener, closer) = if byte == b')' {
                (b'(', b')')
            } else {
                (b'[', b']')
            };
            let mut depth = 0i32;
            let mut cursor = begin;
            while cursor > 0 {
                cursor -= 1;
                if bytes[cursor] == closer {
                    depth += 1;
                } else if bytes[cursor] == opener {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            begin = cursor;
            continue;
        }
        break;
    }
    while begin < end && (bytes[begin] == b'.' || bytes[begin].is_ascii_whitespace()) {
        begin += 1;
    }
    (begin < end).then(|| &body[begin..end])
}

/// A receiver that is a single name, `self`, or `self.field`.
fn simple_receiver(text: &str) -> Option<Receiver> {
    if text == "self" || text == "Self" {
        return Some(Receiver::SelfType);
    }
    if let Some(field) = text.strip_prefix("self.") {
        return Some(Receiver::Field(field.to_string()));
    }
    if !text.is_empty() && text.bytes().all(is_ident_byte) {
        return Some(Receiver::Field(text.to_string()));
    }
    None
}

impl FileFacts {
    pub fn parse(source: &str) -> Self {
        let mut facts = FileFacts::default();
        let masked = mask_noncode(source);
        let items = scan_items(&masked);
        for item in &items {
            if item.kind != ItemKind::Fn {
                continue;
            }
            let Some((body_start, body_end)) = item.body else {
                continue;
            };
            let body = &masked[body_start..body_end];
            let line_start = masked[..item.start]
                .rfind('\n')
                .map(|index| index + 1)
                .unwrap_or(0);
            let header = &masked[line_start..item.header_end];
            let ret = return_text(header).and_then(parse_term);
            let locals = local_names(header, body);
            let mut calls = call_names(body);
            for call in &mut calls {
                let local = match &call.receiver {
                    Receiver::Free => locals.contains_key(&call.name),
                    Receiver::Field(name) => locals.contains_key(name),
                    _ => false,
                };
                if local {
                    let name = match &call.receiver {
                        Receiver::Field(name) => name.clone(),
                        _ => call.name.clone(),
                    };
                    call.receiver = Receiver::Local(name);
                }
            }
            let (mut owner, mut trait_impl, mut params) = (None, false, Vec::new());
            let mut best = usize::MAX;
            for parent in &items {
                if !matches!(parent.kind, ItemKind::Impl | ItemKind::Trait) {
                    continue;
                }
                let Some((start, end)) = parent.body else {
                    continue;
                };
                if item.start < start || item.start >= end {
                    continue;
                }
                let size = end - start;
                if size >= best {
                    continue;
                }
                best = size;
                match parent.kind {
                    ItemKind::Impl => {
                        owner = Some(parent.name.clone());
                        trait_impl = parent.trait_name.is_some();
                    }
                    ItemKind::Trait => {
                        owner = None;
                        trait_impl = false;
                    }
                    _ => {}
                }
                params = parent.params.clone();
            }
            facts
                .functions
                .entry(item.name.clone())
                .or_default()
                .push(FnFacts {
                    unsafe_fn: header.contains("unsafe "),
                    public: header.trim_start().starts_with("pub"),
                    panic_site: panic_site(body),
                    arithmetic: arithmetic_site(body),
                    macro_site: macro_call(body),
                    calls,
                    impl_type: owner,
                    trait_impl,
                    params,
                    ret,
                    ret_text: return_text(header).map(str::to_string),
                    locals,
                    indirect: indirect_ref(body),
                    line: source[..item.start].matches('\n').count() + 1,
                });
        }
        for item in &items {
            if item.kind != ItemKind::Struct {
                continue;
            }
            let Some((start, end)) = item.body else {
                continue;
            };
            let body = &masked[start..end];
            let mut fields = BTreeMap::new();
            if item.tuple {
                for (slot, part) in split_top_level(body).into_iter().enumerate() {
                    if let Some(term) = parse_term(part.trim()) {
                        fields.insert(slot.to_string(), term);
                    }
                }
            } else {
                for part in split_top_level(body) {
                    let part = part.trim();
                    let Some((field, ty)) = part.split_once(':') else {
                        continue;
                    };
                    let field = field.trim().trim_start_matches("pub ").trim();
                    if !field.chars().all(|ch| ch.is_alphanumeric() || ch == '_') {
                        continue;
                    }
                    if let Some(term) = parse_term(ty) {
                        fields.insert(field.to_string(), term);
                    }
                }
            }
            if !fields.is_empty() {
                facts.fields.insert(item.name.clone(), fields);
            }
        }
        let masked_lines: Vec<&str> = masked.lines().collect();
        let lines: Vec<&str> = source.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            if !line.trim_start().starts_with("#[should_panic") {
                continue;
            }
            let Some(fn_line) = masked_lines
                .iter()
                .skip(index + 1)
                .take(4)
                .position(|line| line.contains("fn "))
                .map(|offset| index + 1 + offset)
            else {
                continue;
            };
            let line_start = source[..]
                .lines()
                .take(fn_line)
                .map(|line| line.len() + 1)
                .sum::<usize>();
            let Some(open) = masked[line_start..]
                .find('{')
                .map(|offset| line_start + offset)
            else {
                continue;
            };
            let Some(close) = matching_brace_ignoring_comments(&masked, open) else {
                continue;
            };
            facts.witnesses.push(test_calls(&masked[open + 1..close]));
        }
        facts
    }
}

/// Check a documented contract against the same-file call graph.
/// A conditional value return stated in closed form: the doc's first
/// sentence fences a value, a comparison condition, and an otherwise-value
/// (a sentence stating a vector containing `0.0` if `rhs < self` and 1.0
/// otherwise — quoted here, not stated by this function),
/// and the body is one `select` (or `Self::select`) whose condition is that
/// comparison — spelled directly or through glam's `cmpXX` methods — and
/// whose two arms are those values (`Self::ZERO` reads as `0.0`). Satisfied
/// only on an exact match of condition and both values; every other outcome
/// is `None`, so this law can never invent a finding. Measured on glam's
/// 270-row nonboolean gold: the 15 `step` rows satisfy, the rest refuse.
/// Returns `true` when `select_doc(doc)` is present.
pub fn has_select_return(doc: &str) -> bool {
    select_doc(doc).is_some()
}

struct SelectDoc {
    condition: String,
    then_value: String,
    else_value: String,
}

fn select_doc(doc: &str) -> Option<SelectDoc> {
    let lower = doc.to_lowercase();
    if lower.contains("# panics") || lower.contains("# safety") || states_return_predicate(doc) {
        return None;
    }
    let joined: String = doc
        .lines()
        .map(|line| line.trim().trim_start_matches("///").trim())
        .collect::<Vec<_>>()
        .join(" ");
    let sentence = joined.split(". ").next()?.to_string();
    if !sentence.to_lowercase().contains("returns") {
        return None;
    }
    // Fenced spans with byte ranges in the sentence.
    let mut spans: Vec<(usize, usize, String)> = Vec::new();
    let bytes = sentence.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'`' {
            match sentence[at + 1..].find('`') {
                Some(end) => {
                    spans.push((
                        at,
                        at + 1 + end + 1,
                        sentence[at + 1..at + 1 + end].to_string(),
                    ));
                    at = at + 1 + end + 1;
                }
                None => break,
            }
        } else {
            at += 1;
        }
    }
    let is_comparison = |text: &str| {
        ["<=", ">=", "==", "!=", "<", ">"]
            .iter()
            .any(|op| text.contains(op))
    };
    let cond_at = spans.iter().position(|(_, _, text)| is_comparison(text))?;
    let (cond_start, cond_end, condition) = spans[cond_at].clone();
    if cond_at == 0 {
        return None;
    }
    let (then_start, then_end, then_value) = spans[cond_at - 1].clone();
    let between = sentence[then_end..cond_start].trim();
    if between != "if" {
        return None;
    }
    let _ = then_start;
    let after = sentence[cond_end..]
        .split("otherwise")
        .next()?
        .trim()
        .trim_start_matches("and")
        .trim()
        .trim_matches('`')
        .trim()
        .to_string();
    if after.is_empty() || after.contains(' ') {
        return None;
    }
    Some(SelectDoc {
        condition: condition.split_whitespace().collect::<Vec<_>>().join(" "),
        then_value,
        else_value: after,
    })
}

fn select_value(token: &str) -> String {
    let token = token.trim().trim_matches('`').trim();
    let token = token.strip_prefix("Self::").unwrap_or(token);
    match token {
        "ZERO" => "0.0".to_string(),
        "ONE" => "1.0".to_string(),
        "NEG_ONE" => "-1.0".to_string(),
        _ => match token
            .strip_prefix("splat(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            Some(inner) => inner.trim().to_string(),
            None => token.to_string(),
        },
    }
}

fn select_condition(token: &str) -> Option<String> {
    let token = token.trim();
    // `<recv>.<cmpXX>(<arg>)` reads as the comparison `<recv> <op> <arg>`.
    if let Some(dot) = token.find('.') {
        let rest = &token[dot + 1..];
        if let Some(open) = rest.find('(') {
            let method = &rest[..open];
            let op = match method {
                "cmplt" => Some("<"),
                "cmpgt" => Some(">"),
                "cmple" => Some("<="),
                "cmpge" => Some(">="),
                "cmpeq" => Some("=="),
                "cmpne" => Some("!="),
                _ => None,
            };
            if let Some(op) = op {
                let arg = rest[open + 1..].trim_end_matches(')').trim();
                let recv = token[..dot].trim();
                let simple = |text: &str| {
                    !text.is_empty()
                        && text
                            .chars()
                            .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
                };
                if simple(recv) && simple(arg) {
                    return Some(format!("{recv} {op} {arg}"));
                }
            }
        }
    }
    if ["<=", ">=", "==", "!=", "<", ">"]
        .iter()
        .any(|op| token.contains(op))
    {
        return Some(token.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    None
}

fn select_return(doc: &str, source: &str, name: &str) -> Option<Verdict> {
    let stated = select_doc(doc)?;
    let (body_text, _) = body_return_predicate(source, name)?;
    let open = body_text.find("select(")? + "select(".len() - 1;
    let mut depth = 0i32;
    let mut close = None;
    for (at, ch) in body_text[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + at);
                    break;
                }
            }
            _ => {}
        }
    }
    let inner = &body_text[open + 1..close?];
    let mut args: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (at, ch) in inner.char_indices() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                args.push(inner[start..at].trim().to_string());
                start = at + 1;
            }
            _ => {}
        }
    }
    args.push(inner[start..].trim().to_string());
    if args.len() != 3 {
        return None;
    }
    if select_condition(&args[0]).as_deref() == Some(stated.condition.as_str())
        && select_value(&args[1]) == stated.then_value
        && select_value(&args[2]) == stated.else_value
    {
        Some(Verdict::Satisfied)
    } else {
        None
    }
}

/// A delegated validity check: the doc states `None` under a condition
/// naming both non-invertibility and a non-finite result, the body destructures
/// `self.<callee>::<true>()` into `(value, flag)` and maps the flag to
/// `Some(value)`/`None`, and the callee — under its `const CHECKED: bool`
/// parameter, instantiated `true` at this call site — returns `(ZERO, false)`
/// exactly when the computed value is not finite, else `(value, true)`.
///
/// Lemma (stated premise, not proved by the engine): a non-invertible matrix
/// here has determinant 0, so `SIGN / det` is non-finite and the computed
/// inverse is not finite (a finite entry times infinity is infinite, and
/// `0 * inf` is NaN). The syntactic obligations — const-true turbofish, the
/// `is_finite` guard, the `(value, true)` tail — are checked; with the lemma,
/// `flag = false` iff the doc's condition holds. Measured on glam's 270-row
/// nonboolean gold: the 19 `try_inverse` rows satisfy, nothing else does.
/// Returns `true` when `delegated_doc(doc)` is present.
pub fn has_delegated_flag_return(doc: &str) -> bool {
    delegated_doc(doc).is_some()
}

fn delegated_doc(doc: &str) -> Option<()> {
    let lower = doc.to_lowercase();
    if lower.contains("# panics") || lower.contains("# safety") || states_return_predicate(doc) {
        return None;
    }
    let joined: String = doc
        .lines()
        .map(|line| line.trim().trim_start_matches("///").trim())
        .collect::<Vec<_>>()
        .join(" ");
    let sentence = joined.split(". ").next()?.to_lowercase();
    if sentence.contains("returns")
        && sentence.contains("`none`")
        && sentence.contains("not finite")
        && sentence.contains("not invertible")
    {
        Some(())
    } else {
        None
    }
}

fn fn_signature_and_body(source: &str, name: &str) -> Option<(String, String)> {
    let at = definition_offset(source, name)?;
    let open = at + source[at..].find('{')?;
    let close = matching_brace_ignoring_comments(source, open)?;
    Some((
        source[at..open].to_string(),
        source[open + 1..close].to_string(),
    ))
}

fn squashed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn read_ident(text: &str, at: usize) -> Option<(String, usize)> {
    let mut end = at;
    for (offset, ch) in text[at..].char_indices() {
        if ch.is_alphanumeric() || ch == '_' {
            end = at + offset + ch.len_utf8();
        } else {
            break;
        }
    }
    if end == at {
        None
    } else {
        Some((text[at..end].to_string(), end))
    }
}

fn delegated_flag_return(doc: &str, source: &str, name: &str) -> Option<Verdict> {
    delegated_doc(doc)?;
    let (_, delegator_raw) = fn_signature_and_body(source, name)?;
    let body = squashed(&delegator_raw);
    // `let (<v>, <flag>) = self.<callee>::<true>(<args>);`
    let let_at = body.find("let (")?;
    let (value, after_value) = read_ident(&body, let_at + "let (".len())?;
    body[after_value..].trim_start().strip_prefix(',')?;
    let comma = body[after_value..].find(',')? + after_value;
    let flag_at = body[comma + 1..]
        .find(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .map(|_| comma + 1)
        .unwrap_or(comma + 1);
    let flag_at = body[comma + 1..]
        .char_indices()
        .find(|(_, ch)| !ch.is_whitespace())
        .map(|(offset, _)| comma + 1 + offset)
        .unwrap_or(flag_at);
    let (flag, after_flag) = read_ident(&body, flag_at)?;
    let call_at = body[after_flag..].find("self.")? + after_flag;
    let (callee, after_callee) = read_ident(&body, call_at + "self.".len())?;
    if !body[after_callee..].starts_with("::<true>(") {
        return None;
    }
    // `if <flag> { Some(<v>) } else { None }`
    let if_at = body.find(&format!("if {flag} {{"))?;
    let arms = &body[if_at..];
    let some_at = arms.find(&format!("Some({value})"))?;
    let else_at = arms[some_at..].find("else")? + some_at;
    if !arms[else_at..].contains("None") {
        return None;
    }
    // The callee, with the const-true instantiation substituted: its flag is
    // false exactly when the computed value is not finite.
    let (signature, callee_raw) = fn_signature_and_body(source, &callee)?;
    let const_at = squashed(&signature).find("const ")?;
    let signature = squashed(&signature);
    let (param, after_param) = read_ident(&signature, const_at + "const ".len())?;
    if !signature[after_param..].starts_with(": bool") {
        return None;
    }
    let callee_body = squashed(&callee_raw);
    if !callee_body.contains(&format!("if {param} {{")) {
        return None;
    }
    let finite_at = callee_body.find(".is_finite()")?;
    let guard_at = callee_body[..finite_at].rfind("if !")?;
    let recv_start = callee_body[..finite_at]
        .rfind(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .map(|at| at + 1)
        .unwrap_or(guard_at);
    let computed = &callee_body[recv_start..finite_at];
    if computed.is_empty() || !callee_body[finite_at..].contains(", false)") {
        return None;
    }
    // The tail may sit inside an `unsafe { ... }` block (SSE2/NEON callees):
    // block closers after the tuple do not change the returned value.
    let tail =
        callee_body.trim_end_matches(|ch: char| ch.is_whitespace() || ch == ';' || ch == '}');
    if !tail.ends_with(&format!("({computed}, true)")) {
        return None;
    }
    Some(Verdict::Satisfied)
}

/// The contract the **body** states, cited to the body: the condition under
/// which the present/true value is returned. A candidate, never an
/// observation — it is derived from code, and it is the other side of the doc
/// comparison when the doc states facts rather than a closed expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedContract {
    /// `option` (the guard condition on presence) or `predicate` (a bool).
    pub kind: &'static str,
    pub condition: String,
    pub line: usize,
}

/// Read the operation's own return law. `None` when the body states no single
/// readable condition (a loop, a dispatch, several exits).
pub fn derived_contract(source: &str, name: &str) -> Option<DerivedContract> {
    derived_contract_cause(source, name).ok()
}

/// Why a body's contract was not derived: the denominator for widening this
/// law. `ok` carries the contract; every other cause is a named refusal.
pub fn derived_contract_cause(source: &str, name: &str) -> Result<DerivedContract, &'static str> {
    let Some(at) = definition_offset(source, name) else {
        return Err("not_found");
    };
    let Some(open) = source[at..].find('{').map(|offset| at + offset) else {
        return Err("not_found");
    };
    let signature = &source[at..open];
    let kind = if signature.contains("-> Option<") {
        "option"
    } else if signature.contains("-> bool") {
        "predicate"
    } else if signature.contains("-> Result<") {
        "result"
    } else {
        return Err("not_option_bool_or_result");
    };
    let body = fn_signature_and_body(source, name)
        .map(|(_, body)| body)
        .unwrap_or_default();
    // A loop or a dispatch is not a condition: its early returns are the
    // loop's, not the function's. This check runs **before** the condition
    // read, because the reader once mis-read a loop's `return true`/`false`
    // into a "condition" and the doc writer published a body dump (measured:
    // `contains_outside_fences`).
    if body.contains("for ") || body.contains("while ") || body.contains("loop {") {
        return Err("loop_body");
    }
    if body.contains("match ") {
        return Err("match_body");
    }
    if let Some((condition, line)) = body_return_predicate(source, name) {
        // A condition names a guard; the returned value is not a condition.
        // `fn f() -> Option<T> { Some(expr) }` states no presence condition,
        // and `fn f() -> Result<T, E> { Ok(expr) }` states no error condition.
        // Without a `return None`/`return Err` guard the derived "condition" is
        // just the value, so the contract is refused rather than published as
        // a spec (measured: the samples read `Returns Ok when Ok(false)`).
        // The reader builds an Option presence condition only in the
        // negated-guard form (`!(g1) && !(g2)`); anything else is the tail
        // value wearing a condition's name. `Result` has no guard reader yet,
        // so a `Result` body always refuses rather than publishing `Ok(expr)`.
        // A dispatch is not a condition: a `match` tail selects among arms.
        if condition.trim_start().starts_with("match ") || condition.contains("=>") {
            return Err("match_body");
        }
        // A clause is not a condition either. A body-shaped "condition"
        // (braces, statements, comments) is a dump of the body, and the loop
        // once wrote 181 such doc lines; the law refuses it at the source.
        if condition.contains('{')
            || condition.contains('}')
            || condition.contains(" return ")
            || condition.contains("let ")
            || condition.contains("fn ")
            || condition.chars().count() > 200
        {
            return Err("body_dump");
        }
        // The conjunction must *start* as a negated guard; `Some(format!("…"))`
        // also contains `!(` (the macro), which is a value, not a condition.
        // A presence conjunction may start with a `?` part (`EXPR.is_some()`
        // or `EXPR.is_ok()`) instead of a negated guard; the tail value is
        // still refused by the `Some(`/`Ok(` check. Measured: `form::request`
        // states a `?` presence before its `return None` guard.
        let presence = condition.contains(".is_some()") || condition.contains(".is_ok()");
        let guard_form = !condition.contains("Some(")
            && !condition.contains("Ok(")
            && (condition.starts_with("!(") || presence);
        if kind == "option" && !guard_form {
            return Err("value_is_not_a_condition");
        }
        // A Result tail `Ok(expr)` (or `Ok(expr?)`) is the value, not a
        // condition: a real condition is the negated-guard conjunction or a
        // `?` presence, never a bare `Ok(…)`.
        if kind == "result" && condition.trim_start().starts_with("Ok(") {
            return Err("value_is_not_a_condition");
        }
        if kind == "option" && !body.contains("return None") {
            return Err("no_guard");
        }
        return Ok(DerivedContract {
            kind,
            condition,
            line,
        });
    }
    if kind == "result" {
        return Err("result_no_readable_guard");
    }
    Err("no_readable_guard")
}

/// The offset of the **last** definition of `name` in `source`. The name must
/// end there (`fn at_least_five(`), so a longer name that starts with it
/// (`fn at_least_five_is_tested`) is a different function — a prefix is not
/// the name.
fn definition_offset(source: &str, name: &str) -> Option<usize> {
    if name.contains("::") || name.contains('.') {
        return crate::code_source::function_range(source, name).map(|(start, _)| start);
    }
    let needle = format!("fn {name}");
    let mut found = None;
    for (at, _) in source.match_indices(&needle) {
        let after = &source[at + needle.len()..];
        let next = after.chars().next();
        if matches!(next, Some('(' | '<') | None) || next.is_some_and(|ch| ch.is_whitespace()) {
            found = Some(at);
        }
    }
    found
}

/// Is the doc's fenced condition a verbatim echo of the body's expression? A
/// proof where the two sides are the same text is a tautology, not a judgment:
/// the checker labels it `echo` and the context measure excludes it.
pub fn is_echo(doc: &str, source: &str, name: &str) -> bool {
    let Some((body, _)) = body_return_predicate(source, name) else {
        return false;
    };
    let Ok(Some(found)) = doc_return_predicate(doc) else {
        return false;
    };
    let canon = |text: &str| {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    canon(&found.expr) == canon(&body)
}

/// Split a condition into top-level conjuncts. A nested `&&` inside brackets
/// stays one atom.
pub fn split_conjuncts(condition: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let bytes = condition.as_bytes();
    let mut at = 0usize;
    while at + 1 < bytes.len() {
        match bytes[at] {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            b'&' if depth == 0 && bytes[at + 1] == b'&' => {
                out.push(condition[start..at].trim().to_string());
                start = at + 2;
                at += 1;
            }
            _ => {}
        }
        at += 1;
    }
    out.push(condition[start..].trim().to_string());
    out.retain(|atom| !atom.is_empty());
    out
}

/// One atom re-expressed in words, or `None` when the atom has no worded
/// form. The vocabulary is deliberately small: a comparison or a presence
/// test, optionally negated.
fn atom_words(atom: &str) -> Option<String> {
    let atom = atom.trim();
    // A negation is either `!(expr)` or a prefix `!expr` (the body's own
    // spelling: `!tail.is_empty()`).
    let (negated, core) = match atom
        .strip_prefix("!(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        Some(core) => (true, core.trim()),
        None => match atom.strip_prefix('!') {
            Some(core) => (true, core.trim()),
            None => (false, atom),
        },
    };
    // `X.rsplit(SEP).next().unwrap_or(X).starts_with(LIT)`: the last
    // SEP-separated segment of `X` starts with LIT.
    if let Some((receiver, sep, literal)) = last_segment_shape(core)
        && let Some(word) = segment_word(sep)
    {
        let phrase =
            format!("the last {word}-separated segment of `{receiver}` starts with `{literal}`");
        return Some(if negated {
            format!("it is not the case that {phrase}")
        } else {
            phrase
        });
    }
    // `X.iter().all(|(_, found)| *found)`: every element of `X` is found.
    if let Some((receiver, field)) = all_field_shape(core) {
        let phrase = format!("every element of `{receiver}` is {field}");
        return Some(if negated {
            format!("it is not the case that {phrase}")
        } else {
            phrase
        });
    }
    // `X.split(',').all(|p| f(p.trim()))`: every comma-separated part of `X`
    // is a f-word.
    if let Some((receiver, sep, predicate)) = split_all_shape(core) {
        let word = separator_word(sep)?;
        let phrase = format!(
            "every {word}-separated part of `{receiver}` is a {}",
            predicate_words(&predicate)
        );
        return Some(if negated {
            format!("it is not the case that {phrase}")
        } else {
            phrase
        });
    }
    // `X.is_empty()` / `X.is_some()`
    for (method, positive, negative) in [
        ("is_empty()", "is empty", "is not empty"),
        ("is_some()", "is present", "is not present"),
        ("is_none()", "is absent", "is not absent"),
        ("is_ok()", "is ok", "is not ok"),
        ("is_err()", "is err", "is not err"),
    ] {
        if let Some(receiver) = core.strip_suffix(method) {
            let receiver = receiver.trim().trim_end_matches('.').trim();
            if receiver.is_empty() {
                return None;
            }
            let phrase = if negated { negative } else { positive };
            return Some(format!("`{receiver}` {phrase}"));
        }
    }
    // A call on a receiver with one argument: `X.contains("y")` and friends.
    for (method, phrase) in [
        ("contains(", "contains"),
        ("starts_with(", "starts with"),
        ("ends_with(", "ends with"),
    ] {
        if let Some(at) = core.find(method) {
            let receiver = core[..at].trim().trim_end_matches('.').trim();
            let arg = core[at + method.len()..].trim_end_matches(')').trim();
            let simple = |text: &str| {
                !text.is_empty()
                    && text.chars().all(|ch| {
                        ch.is_alphanumeric() || ch == '_' || ch == '"' || ch == '\'' || ch == '.'
                    })
            };
            if simple(receiver) && simple(arg) {
                let phrase = if negated {
                    format!("not ({phrase})")
                } else {
                    phrase.to_string()
                };
                return Some(format!("`{receiver}` {phrase} `{arg}`"));
            }
        }
    }
    // `LHS == fnv1a64(ARG)`: `LHS` is the FNV-1a hash of `ARG`.
    if let Some((lhs, arg)) = digest_shape(core) {
        let phrase = format!("`{lhs}` is the FNV-1a hash of `{arg}`");
        return Some(if negated {
            format!("it is not the case that {phrase}")
        } else {
            phrase
        });
    }
    // `CALL.is_some_and(|(start, _)| SRC[start..].starts_with("LIT"))`.
    if let Some((call, src, literal)) = range_prefix_shape(core) {
        let phrase =
            format!("`{call}` is present and `{src}` at its start begins with `{literal}`");
        return Some(if negated {
            format!("it is not the case that {phrase}")
        } else {
            phrase
        });
    }
    // A simple comparison `lhs op rhs`.
    let words: Vec<&str> = core.split_whitespace().collect();
    if words.len() == 3 {
        let op = match words[1] {
            ">=" => "greater than or equal to",
            "<=" => "less than or equal to",
            ">" => "greater than",
            "<" => "less than",
            "==" => "equal to",
            "!=" => "not equal to",
            _ => return None,
        };
        let bound = words[2].trim();
        if !bound.chars().any(|ch| ch.is_ascii_digit()) {
            return None;
        }
        let phrase = format!("{} is {op} {bound}", words[0]);
        return if negated {
            Some(format!("it is not the case that {phrase}"))
        } else {
            Some(phrase)
        };
    }
    None
}

/// Parse one worded atom back to its canonical form. The inverse of
/// `atom_words`; `None` for anything it cannot map exactly.
fn atom_canonical(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches('.').trim();
    let (negated, core) = match text.strip_prefix("it is not the case that ") {
        Some(core) => (true, core.trim().to_string()),
        None => (false, text.to_string()),
    };
    // "`X` is the FNV-1a hash of `Y`"
    if let Some(rest) = core.strip_prefix('`')
        && let Some((lhs, after)) = rest.split_once("` is the FNV-1a hash of `")
    {
        let (arg, tail) = after.split_once('`')?;
        if tail.trim().is_empty() && !lhs.is_empty() && !arg.is_empty() {
            let atom = digest_atom(lhs, arg);
            return Some(if negated { format!("!({atom})") } else { atom });
        }
        return None;
    }
    // "`X` is present and `SRC` at its start begins with `LIT`"
    if let Some(rest) = core.strip_prefix('`')
        && let Some((call, after)) = rest.split_once("` is present and `")
    {
        let (src, after) = after.split_once("` at its start begins with `")?;
        let (literal, tail) = after.split_once('`')?;
        if tail.trim().is_empty() && !call.is_empty() && !src.is_empty() && !literal.is_empty() {
            let atom = range_prefix_atom(call, src, literal);
            return Some(if negated { format!("!({atom})") } else { atom });
        }
        return None;
    }
    // "the last dot-separated segment of `X` starts with `Y`"
    if let Some(rest) = core.strip_prefix("the last ") {
        let (head, after) = rest.split_once("-separated segment of `")?;
        let sep = match head.trim() {
            "dot" => '.',
            "slash" => '/',
            "colon" => ':',
            "dash" => '-',
            "underscore" => '_',
            "space" => ' ',
            _ => return None,
        };
        let (receiver, after) = after.split_once('`')?;
        let literal = after
            .trim()
            .strip_prefix("starts with `")?
            .trim_end_matches('`')
            .trim();
        if receiver.trim().is_empty()
            || literal.is_empty()
            || !literal
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return None;
        }
        let atom = last_segment_atom(receiver.trim(), sep, literal);
        return Some(if negated { format!("!({atom})") } else { atom });
    }
    // "every element of `X` is found"
    if let Some(rest) = core.strip_prefix("every element of `") {
        let (receiver, after) = rest.split_once('`')?;
        let field = after
            .trim()
            .strip_prefix("is ")?
            .trim()
            .trim_end_matches('.');
        if receiver.trim().is_empty()
            || field.is_empty()
            || !field
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return None;
        }
        let atom = all_field_atom(receiver.trim(), field);
        return Some(if negated { format!("!({atom})") } else { atom });
    }
    // "every comma-separated part of `X` is a plain identifier"
    if let Some(rest) = core.strip_prefix("every ") {
        let (head, after) = rest.split_once(" part of `")?;
        let word = head.trim().strip_suffix("-separated")?;
        let sep = match word {
            "comma" => ',',
            "semicolon" => ';',
            "space" => ' ',
            "pipe" => '|',
            "slash" => '/',
            _ => return None,
        };
        let (receiver, after) = after.split_once('`')?;
        let predicate = after
            .trim()
            .strip_prefix("is a ")?
            .trim()
            .trim_end_matches('.');
        if receiver.trim().is_empty() || predicate.is_empty() {
            return None;
        }
        let predicate = predicate.replace(' ', "_");
        let atom = split_all_atom(receiver.trim(), sep, &predicate);
        return Some(if negated { format!("!({atom})") } else { atom });
    }
    for (phrase, method, positive) in [
        (" is not empty", "is_empty()", true),
        (" is empty", "is_empty()", false),
        (" is not present", "is_some()", true),
        (" is present", "is_some()", false),
        (" is not absent", "is_none()", true),
        (" is absent", "is_none()", false),
        (" is not ok", "is_ok()", true),
        (" is ok", "is_ok()", false),
        (" is not err", "is_err()", true),
        (" is err", "is_err()", false),
    ] {
        if let Some(receiver) = core.strip_suffix(phrase) {
            let receiver = receiver.trim().trim_matches('`').trim();
            if receiver.is_empty() {
                return None;
            }
            let atom = format!("{receiver}.{method}");
            let negate = positive ^ negated;
            return Some(if negate { format!("!({atom})") } else { atom });
        }
    }
    // `X is present in MAP` is the map-presence atom `MAP.get(X).is_some()`.
    for (phrase, method) in [
        (" is present in ", "is_some()"),
        (" is absent in ", "is_none()"),
    ] {
        if let Some((receiver, map)) = core.split_once(phrase) {
            let receiver = receiver.trim().trim_matches('`').trim();
            let map = map.trim().trim_matches('`').trim().trim_end_matches('.');
            let simple = |text: &str| {
                !text.is_empty()
                    && text
                        .chars()
                        .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
            };
            if simple(receiver) && simple(map) {
                let atom = format!("{map}.get({receiver}).{method}");
                return Some(if negated { format!("!({atom})") } else { atom });
            }
            return None;
        }
    }
    // `X contains "y"` and friends.
    for (phrase, method) in [
        (" contains ", "contains"),
        (" starts with ", "starts_with"),
        (" ends with ", "ends_with"),
    ] {
        if let Some((receiver, arg)) = core.split_once(phrase) {
            let receiver = receiver.trim().trim_matches('`').trim();
            let arg = arg.trim().trim_matches('`').trim();
            // "… any cue from `LIST`" is the cue-list organ's vocabulary,
            // not a membership argument: refusing here keeps the garbage
            // atom `recv.contains(any cue from …)` out of the conjunction
            // comparison (which would short-circuit the cue path).
            if arg.starts_with("any cue from ") {
                continue;
            }
            if !receiver.is_empty() && !arg.is_empty() {
                let atom = format!("{receiver}.{method}({arg})");
                return Some(if negated { format!("!({atom})") } else { atom });
            }
        }
    }
    // `MAP maps KEY to VAL` is the map-get equality atom.
    if let Some((receiver, rest)) = core.split_once(" maps ")
        && let Some((key, val)) = rest.split_once(" to ")
    {
        let receiver = receiver.trim().trim_matches('`').trim();
        let key = key.trim().trim_matches('`').trim();
        let val = val.trim().trim_matches('`').trim().trim_end_matches('.');
        let simple = |text: &str| {
            !text.is_empty()
                && text
                    .chars()
                    .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
        };
        if simple(receiver) && simple(key) && simple(val) {
            let atom = format!("{receiver}.get({key}) == {val}");
            return Some(if negated { format!("!({atom})") } else { atom });
        }
        return None;
    }
    // `<lhs> is <op-words> <bound>`
    let words: Vec<&str> = core.split_whitespace().collect();
    if words.len() >= 5 {
        let lhs = words[0].trim_matches('`');
        let op = match words[1..words.len() - 1].join(" ").as_str() {
            "is greater than or equal to" => ">=",
            "is less than or equal to" => "<=",
            "is greater than" => ">",
            "is less than" => "<",
            "is equal to" => "==",
            "is not equal to" => "!=",
            _ => return None,
        };
        let bound = words[words.len() - 1]
            .trim_matches('`')
            .trim_end_matches('.');
        // A bound is a number, a plain (possibly dotted) identifier, or a
        // call-shaped operand (`self.group.get(right)`).
        let bound_ok = bound.chars().any(|ch| ch.is_ascii_digit())
            || (!bound.is_empty()
                && bound.chars().all(|ch| {
                    ch.is_alphanumeric() || ch == '_' || ch == '.' || ch == '(' || ch == ')'
                }));
        if !bound_ok {
            return None;
        }
        let atom = format!("{lhs} {op} {bound}");
        return Some(if negated { format!("!({atom})") } else { atom });
    }
    None
}

/// `COLL.iter().any(|v| v == &x)` (either operand order, `&` optional on
/// either side) as the membership atom `COLL.contains(x)`, or `None` for
/// any other closure body — a compound predicate is not a membership.
fn iter_any_membership(atom: &str) -> Option<String> {
    let (receiver, rest) = atom.split_once(".iter().any(")?;
    let closure = rest.trim().strip_suffix(')')?;
    let inner = closure.strip_prefix('|')?;
    let (params, cond) = inner.split_once('|')?;
    let param = params.trim().trim_start_matches('&').trim();
    let simple = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
    };
    if !simple(receiver) || !simple(param) {
        return None;
    }
    let (left, right) = cond.split_once("==")?;
    let sides = [left.trim(), right.trim()];
    let is_param = |side: &str| side.trim_start_matches('&').trim() == param;
    if !sides.iter().any(|side| is_param(side)) {
        return None;
    }
    let arg = sides.iter().find(|side| !is_param(side))?;
    let arg = arg.trim_start_matches('&').trim();
    if !simple(arg) {
        return None;
    }
    Some(format!("{receiver}.contains({arg})"))
}

/// `MAP.get(&KEY).is_some_and(|v| *v == VAL)` as the map-get equality atom
/// `MAP.get(KEY) == VAL`, or `None` for any other shape.
fn map_get_equality(atom: &str) -> Option<String> {
    let simple = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
    };
    let (map, rest) = atom.split_once(".get(")?;
    let close = rest.find(')')?;
    let key = rest[..close].trim().trim_start_matches('&').trim();
    let closure = rest[close + 1..]
        .trim()
        .strip_prefix(".is_some_and(")?
        .strip_suffix(')')?;
    let inner = closure.strip_prefix('|')?;
    let (params, cond) = inner.split_once('|')?;
    let param = params.trim().trim_start_matches('&').trim();
    let (lhs, rhs) = cond.split_once("==")?;
    let lhs = lhs.trim().trim_start_matches('*').trim();
    let lhs = lhs.trim_start_matches('&').trim();
    if lhs != param {
        return None;
    }
    let val = rhs.trim().trim_start_matches('&').trim();
    if !simple(map) || !simple(key) || !simple(val) {
        return None;
    }
    Some(format!("{map}.get({key}) == {val}"))
}

/// Normalize a presence atom so `is_some` and `!is_none` are one distinction.
/// `X.iter().all(|(_, NAME)| *NAME)` as `(receiver, NAME)`, or `None`: every
/// element's named bool field holds. Tuple destructuring is the only accepted
/// pattern; a call, a comparison, or a second operation refuses.
fn all_field_shape(atom: &str) -> Option<(String, String)> {
    let (receiver, rest) = atom.split_once(".iter().all(")?;
    let rest = rest.trim().strip_suffix(')')?;
    let inner = rest.strip_prefix('|')?;
    let (params, cond) = inner.split_once('|')?;
    let params = params.trim();
    let binder = params
        .strip_prefix("(_,")
        .and_then(|rest| rest.strip_suffix(')'))?
        .trim();
    if binder.is_empty()
        || !binder
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    if cond.trim() != format!("*{binder}") {
        return None;
    }
    Some((receiver.trim().to_string(), binder.to_string()))
}

/// The all-field atom's canonical spelling, binder de-duplicated.
fn all_field_atom(receiver: &str, field: &str) -> String {
    format!("{receiver}.iter().all(|(_, {field})| *{field})")
}

/// `X.rsplit(SEP).next().unwrap_or(X).starts_with(LIT)` as
/// `(receiver, separator, literal)`: the last SEP-separated segment of `X`
/// (or `X` when there is no SEP) starts with `LIT`. The receiver must repeat
/// exactly and the literal must be plain, or the atom refuses.
fn last_segment_shape(atom: &str) -> Option<(String, char, String)> {
    let (receiver, rest) = atom.trim().split_once(".rsplit('")?;
    let receiver = receiver.trim();
    if receiver.is_empty() {
        return None;
    }
    let mut chars = rest.chars();
    let sep = chars.next()?;
    if sep == '\'' || sep == '\\' {
        return None;
    }
    let rest = chars.as_str().strip_prefix("').next().unwrap_or(")?;
    let (inner, rest) = rest.split_once(')')?;
    if inner.trim() != receiver {
        return None;
    }
    let literal = rest.strip_prefix(".starts_with(\"")?.strip_suffix("\")")?;
    if literal.is_empty()
        || !literal
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    Some((receiver.to_string(), sep, literal.to_string()))
}

fn last_segment_atom(receiver: &str, sep: char, literal: &str) -> String {
    format!("{receiver}.rsplit('{sep}').next().unwrap_or({receiver}).starts_with(\"{literal}\")")
}

/// The word for an element separator in a "last segment" phrase.
fn segment_word(sep: char) -> Option<&'static str> {
    match sep {
        '.' => Some("dot"),
        '/' => Some("slash"),
        ':' => Some("colon"),
        '-' => Some("dash"),
        '_' => Some("underscore"),
        ' ' => Some("space"),
        _ => None,
    }
}

/// `LHS == fnv1a64(ARG)` as `(lhs, arg)`: a digest identity. The digest name
/// is the fixed `fnv1a64`; any other call, a different comparison, or a tail
/// after the call refuses.
fn digest_shape(atom: &str) -> Option<(String, String)> {
    let (lhs, rhs) = atom.split_once(" == ")?;
    let lhs = lhs.trim();
    if lhs.is_empty()
        || !lhs
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
    {
        return None;
    }
    let open = rhs.find("fnv1a64(")?;
    let rest = &rhs[open + "fnv1a64(".len()..];
    let mut depth = 1i32;
    let mut end = None;
    for (at, ch) in rest.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(at);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end?;
    if !rest[end + 1..].trim().is_empty() {
        return None;
    }
    let arg = rest[..end].trim();
    if arg.is_empty() {
        return None;
    }
    Some((lhs.to_string(), arg.to_string()))
}

fn digest_atom(lhs: &str, arg: &str) -> String {
    format!("{lhs} == fnv1a64({arg})")
}

/// `CALL.is_some_and(|(start, _)| SRC[start..].starts_with("LIT"))` as
/// `(call, src, literal)`: the call is present and at its start the source
/// begins with the literal. Only the `start` binder and a plain source name
/// are admitted; any other closure shape refuses.
fn range_prefix_shape(atom: &str) -> Option<(String, String, String)> {
    let (call, rest) = atom.split_once(".is_some_and(|(start, _)| ")?;
    let call = call.trim();
    let src_end = rest.find("[start..].starts_with(")?;
    let src = rest[..src_end].trim();
    if call.is_empty() || src.is_empty() || !src.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
    {
        return None;
    }
    let tail = &rest[src_end + "[start..].starts_with(".len()..];
    let inner = tail.trim().strip_prefix('"')?;
    let (literal, after) = inner.split_once('"')?;
    if literal.is_empty() || !after.trim().chars().all(|ch| ch == ')') {
        return None;
    }
    Some((call.to_string(), src.to_string(), literal.to_string()))
}

fn range_prefix_atom(call: &str, src: &str, literal: &str) -> String {
    format!("{call}.is_some_and(|(start, _)| {src}[start..].starts_with(\"{literal}\"))")
}

/// `X.split(SEP).all(|p| FN(p.trim()))` as `(receiver, separator char, FN)`,
/// or `None`: every part of a split must satisfy one named predicate. The
/// binder may be any identifier; `.trim()` on the argument is the only
/// allowed call on it, so a compound body refuses.
fn split_all_shape(atom: &str) -> Option<(String, char, String)> {
    let (receiver, rest) = atom.split_once(".split(")?;
    let rest = rest.trim();
    let (sep_text, rest) = rest.split_once(')')?;
    // `.all(|p| f(p.trim()))` — the trailing `)` closes `.all(`, so it is
    // dropped before the closure body is parsed (the call's own parens then
    // balance).
    let rest = rest.trim().strip_prefix(".all(")?;
    let rest = rest.trim().strip_suffix(')')?;
    let inner = rest.strip_prefix('|')?;
    let (params, cond) = inner.split_once('|')?;
    let binder = params.trim().trim_start_matches('&').trim();
    if binder.is_empty()
        || !binder
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let cond = cond.trim();
    let (call, arg) = cond.split_once('(')?;
    let arg = arg.strip_suffix(')')?.trim();
    let fn_name = call.trim();
    if fn_name.is_empty()
        || !fn_name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    // The argument is the binder, optionally `.trim()`ed: nothing else.
    let expected = |text: &str| text.trim() == binder || text.trim() == format!("{binder}.trim()");
    if !expected(arg) {
        return None;
    }
    // The separator is one character literal or a one-character string.
    let sep = sep_text.trim();
    let sep = sep
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''));
    let sep = sep.or_else(|| {
        sep_text
            .trim()
            .strip_prefix('"')
            .and_then(|r| r.strip_suffix('"'))
    });
    let sep = sep?;
    let mut chars = sep.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some((receiver.trim().to_string(), first, fn_name.to_string()))
}

/// The separator's word: `,` is "comma", `;` "semicolon", a space "space".
fn separator_word(sep: char) -> Option<&'static str> {
    match sep {
        ',' => Some("comma"),
        ';' => Some("semicolon"),
        ' ' => Some("space"),
        '|' => Some("pipe"),
        '/' => Some("slash"),
        _ => None,
    }
}

/// `plain_identifier` as the doc's words: underscores become spaces.
fn predicate_words(name: &str) -> String {
    name.replace('_', " ")
}

/// The split-all atom's canonical spelling, de-duplicated across binders.
fn split_all_atom(receiver: &str, sep: char, predicate: &str) -> String {
    format!("{receiver}.split('{sep}').all(|p| {predicate}(p.trim()))")
}

fn normalize_atom(atom: &str) -> String {
    let atom = atom.trim();
    // `MAP.get(&k)` and `MAP.get(k)` are one key identity.
    let derefed = atom.replace(".get(&", ".get(");
    let atom = derefed.as_str();
    // Every element's named bool field holds: one identity, whatever binder.
    if let Some((receiver, field)) = all_field_shape(atom) {
        return all_field_atom(&receiver, &field);
    }
    // The last SEP-separated segment of `X` starts with LIT: one identity.
    if let Some((receiver, sep, literal)) = last_segment_shape(atom) {
        return last_segment_atom(&receiver, sep, &literal);
    }
    // The digest identity, whatever the spacing.
    if let Some((lhs, arg)) = digest_shape(atom) {
        return digest_atom(&lhs, &arg);
    }
    // The range-prefix identity, whatever the spacing.
    if let Some((call, src, literal)) = range_prefix_shape(atom) {
        return range_prefix_atom(&call, &src, &literal);
    }
    // Every part of a split satisfies one predicate: one identity, whatever
    // binder the body chose.
    if let Some((receiver, sep, predicate)) = split_all_shape(atom) {
        return split_all_atom(&receiver, sep, &predicate);
    }
    // `COLL.iter().any(|v| v == &x)` is the membership spelling for a
    // collection whose element comparison the body spells out: one
    // distinction with `COLL.contains(x)`, so the conjunction compares
    // identities, not spellings.
    if let Some(membership) = iter_any_membership(atom) {
        return membership;
    }
    if let Some(equality) = map_get_equality(atom) {
        return equality;
    }
    // `!(a == b)` and `a != b` are one atom.
    if let Some(inner) = atom
        .strip_prefix("!(")
        .and_then(|rest| rest.strip_suffix(')'))
        && !inner.contains("&&")
        && !inner.contains("||")
    {
        if let Some((left, right)) = inner.split_once(" == ") {
            return format!("{} != {}", left.trim(), right.trim());
        }
        if let Some((left, right)) = inner.split_once(" != ") {
            return format!("{} == {}", left.trim(), right.trim());
        }
    }
    if let Some(inner) = atom
        .strip_prefix("!(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        if let Some(receiver) = inner.trim().strip_suffix(".is_none()") {
            return format!("{}.is_some()", receiver.trim());
        }
        if let Some(receiver) = inner.trim().strip_suffix(".is_some()") {
            return format!("!({}.is_some())", receiver.trim());
        }
        return atom.to_string();
    }
    if let Some(receiver) = atom.strip_suffix(".is_none()") {
        return format!("!({}.is_some())", receiver.trim());
    }
    // `left != right` and `right != left` are one atom: equality and
    // inequality are symmetric, and a refactor that exchanges the operands
    // must not lose the contract. Parenthesized operands keep their spelling.
    if !atom.contains('(') && !atom.contains(')') {
        for op in [" == ", " != "] {
            if let Some((left, right)) = atom.split_once(op) {
                let (left, right) = if left.trim() <= right.trim() {
                    (left.trim(), right.trim())
                } else {
                    (right.trim(), left.trim())
                };
                return format!("{left}{op}{right}");
            }
        }
    }
    atom.to_string()
}

/// A worded conjunction agrees with the body's condition when the canonical
/// atom sets are equal. Equality, not subset: a doc that omits or adds a
/// conjunct is not the same contract.
/// Returns the value when !(clauses.len() is less than 2), or `None` otherwise.
pub fn conjunctive_agrees(rest: &str, condition: &str) -> Option<bool> {
    let (mut doc_atoms, mut body_atoms) = conjunction_atoms(rest, condition)?;
    doc_atoms.sort();
    body_atoms.sort();
    doc_atoms.dedup();
    body_atoms.dedup();
    Some(doc_atoms == body_atoms)
}

/// The doc clauses and the body conjuncts as canonical atoms, unsorted.
fn conjunction_atoms(rest: &str, condition: &str) -> Option<(Vec<String>, Vec<String>)> {
    // The condition sentence ends at its first sentence period; `Otherwise …`
    // is the value's alternative, not an atom. A period inside an identifier
    // (`self.start`) is not a sentence end — cut at period+space, or trim
    // the final period.
    let rest = match rest.find(". ") {
        Some(at) => &rest[..at],
        None => rest.trim_end_matches('.').trim_end(),
    };
    let clauses: Vec<&str> = rest.split(';').collect();
    if clauses.len() < 2 {
        return None;
    }
    // A clause carrying a top-level `or` is a disjunction, not an atom:
    // the disjunction organs own it, so the conjunction law abstains
    // rather than comparing garbage atoms.
    let has_top_or = |clause: &str| {
        let bytes = clause.as_bytes();
        let mut in_string = false;
        let mut escaped = false;
        let mut at = 0usize;
        while at < bytes.len() {
            let ch = bytes[at] as char;
            if in_string {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '"' {
                    in_string = false;
                }
            } else if ch == '"' {
                in_string = true;
            } else if clause[at..].starts_with(" or ") && !clause[..at].trim_end().ends_with("than")
            {
                // `than or equal` is the comparison phrase, not a disjunction.
                return true;
            }
            at += 1;
        }
        false
    };
    if clauses.iter().any(|clause| has_top_or(clause)) {
        return None;
    }
    let mut doc_atoms = Vec::new();
    for clause in clauses {
        doc_atoms.push(normalize_atom(&atom_canonical(clause)?));
    }
    let body_atoms: Vec<String> = split_conjuncts(condition)
        .into_iter()
        .map(|atom| {
            let atom = atom.trim();
            let expanded = match atom.strip_prefix('!') {
                Some(inner) if !atom.starts_with("!(") => format!("!({})", inner.trim()),
                _ => atom.to_string(),
            };
            normalize_atom(&expanded)
        })
        .collect();
    Some((doc_atoms, body_atoms))
}

/// The same atom on both sides with the opposite polarity. Restricted to the
/// exact pairs the canonicalizer already produces; everything else abstains.
fn negation_pair(left: &str, right: &str) -> bool {
    if left == format!("!({right})") || right == format!("!({left})") {
        return true;
    }
    for (one, other) in [(left, right), (right, left)] {
        if let Some((l, r)) = one.split_once(" == ")
            && other == format!("{} != {}", l, r)
        {
            return true;
        }
        for (positive, negative) in [
            (" is empty", " is not empty"),
            (" is present", " is not present"),
        ] {
            if let Some(stem) = one.strip_suffix(positive)
                && other == format!("{stem}{negative}")
            {
                return true;
            }
        }
    }
    false
}

/// The first atom pair that differs only by polarity. Equal sets are handled
/// by `conjunctive_agrees`; a different count is a paraphrase or a missing
/// conjunct, not a contradiction.
fn conjunctive_polarity_difference(rest: &str, condition: &str) -> Option<String> {
    let (doc, body) = conjunction_atoms(rest, condition)?;
    let mut unused: Vec<usize> = (0..body.len()).collect();
    let mut doc_left = Vec::new();
    for atom in &doc {
        if let Some(at) = unused.iter().position(|&index| &body[index] == atom) {
            unused.remove(at);
        } else {
            doc_left.push(atom.clone());
        }
    }
    let body_left: Vec<&String> = unused.iter().map(|&index| &body[index]).collect();
    if doc_left.is_empty() || doc_left.len() != body_left.len() {
        return None;
    }
    doc_left.iter().find_map(|left| {
        let right = body_left.iter().find(|right| negation_pair(left, right))?;
        Some(format!("the doc says `{left}`, the body says `{right}`"))
    })
}

/// The conjunction as a doc sentence, when every atom has a worded form.
/// Returns the value when !(atoms.len() is less than 2), or `None` otherwise.
pub fn conjunction_sentence(condition: &str) -> Option<String> {
    let atoms = split_conjuncts(condition);
    if atoms.len() < 2 {
        return None;
    }
    let mut words = Vec::new();
    for atom in &atoms {
        words.push(atom_words(atom)?);
    }
    Some(words.join("; "))
}

/// Re-express a simple comparison in the doc's own vocabulary, so the proof
/// has two independent sides. Anything else keeps its code quote and is
/// labelled `echo` when it matches the body exactly.
fn worded_comparison(condition: &str) -> Option<String> {
    let words: Vec<&str> = condition.split_whitespace().collect();
    if words.len() != 3 {
        return None;
    }
    // The phrases are the doc fact reader's own comparison table: the words
    // must be the ones the reader knows, or the re-expression is unreadable.
    let op = match words[1] {
        ">=" => "greater than or equal to",
        "<=" => "less than or equal to",
        ">" => "greater than",
        "<" => "less than",
        "==" => "equal to",
        "!=" => "not equal to",
        _ => return None,
    };
    let bound = words[2].trim();
    if bound.is_empty() || !bound.chars().any(|ch| ch.is_ascii_digit()) {
        return None;
    }
    // No backticks around the lhs or the bound: two fenced spans would be
    // joined with `||` by the reader, which is not the comparison.
    Some(format!("{} is {op} {bound}", words[0]))
}

/// Does the doc carry a return cue at all? A doc with none states nothing
/// about the returned value, so a derived contract adds a new claim rather
/// than repairing an existing one.
/// Returns `true` when `return_cue_rest(doc)` is present.
pub fn has_return_cue(doc: &str) -> bool {
    return_cue_rest(doc).is_some()
}

/// The derived contract as one doc-ready sentence: the spec an operation
/// states about itself, for `ask`/report and for a doc-repair proposal. The
/// condition is quoted, so a code-shaped predicate stays code-shaped.
pub fn derived_sentence(contract: &DerivedContract) -> String {
    let condition = contract.condition.trim();
    // A conjunction is stated as its atoms, separated by `;`, when every atom
    // has a worded form: two independent sides, not an echo.
    if let Some(worded) = conjunction_sentence(condition) {
        return match contract.kind {
            // The condition ends at the period, so the atom list stays clean;
            // the otherwise-value is its own sentence.
            "option" => format!("Returns the value when {worded}. Otherwise `None`."),
            "result" => format!("Returns `Ok` when {worded}."),
            _ => format!("Returns `true` when {worded}."),
        };
    }
    // A simple comparison is stated in words: the doc's side must be its own
    // expression, or the proof is an echo (the anti-tautology law).
    if let Some(worded) = worded_comparison(condition) {
        return match contract.kind {
            "option" => format!("Returns the value when {worded}. Otherwise `None`."),
            "result" => format!("Returns `Ok` when {worded}."),
            _ => format!("Returns `true` when {worded}."),
        };
    }
    match contract.kind {
        "option" => format!("Returns the value when `{condition}`, or `None` otherwise."),
        "predicate" => format!("Returns `true` when `{condition}`."),
        "result" => format!("Returns `Ok` when `{condition}`."),
        _ => format!("Returns a value when `{condition}`."),
    }
}

/// Does the doc's stated facts agree with the body's derived condition? `None`
/// when either side states nothing comparable — a refusal, not a verdict. This
/// is the one comparison law: the same `condition_agrees` the organ uses, with
/// the body side read from the body rather than from a doc predicate.
pub fn doc_matches_derived(doc: &str, source: &str, name: &str) -> Option<bool> {
    // One law: the checker decides. A derived contract is the precondition
    // (the body must state one), and the verdict is the checker's — the same
    // verdict judged-in-context counts. The old fact-comparator disagreed with
    // the checker on docs the checker proves (measured: 20 "repairs" whose
    // text was already correct), so it is retired here rather than kept as a
    // second opinion.
    derived_contract(source, name)?;
    // An echo is not a judgment: the two sides are the same text.
    if is_echo(doc, source, name) {
        return None;
    }
    match check_in_file(doc, source, name, "<derived>") {
        Verdict::Satisfied => Some(true),
        Verdict::Violated { .. } => Some(false),
        Verdict::Refused(_) => None,
    }
}

/// The section law found no `# Panics`/`# Safety`/`# Errors` section: there is
/// no claimed obligation to refuse, only a doc with nothing to check.
pub const NO_SECTION: &str = "no # Panics, # Safety, or # Errors section";

pub fn check_in_file(doc: &str, source: &str, name: &str, doc_span: &str) -> Verdict {
    if let Some(verdict) = delegated_flag_return(doc, source, name) {
        return verdict;
    }
    if let Some(verdict) = select_return(doc, source, name) {
        return verdict;
    }
    if let Some(verdict) = return_guard(doc, source, name, doc_span) {
        return verdict;
    }
    let path = std::path::PathBuf::from("<memory>");
    let workspace = WorkspaceFacts::build([(path.clone(), source.to_string())]);
    workspace.check(&path, doc, name, doc_span)
}

/// A **value** contract declared by the pack: the doc states "returns the
/// <prose>" and the pack binds that prose noun to a symbol (`canonical name`
/// -> `canonical_name`); the body's tail is a call to exactly that symbol.
/// Two independent sides: the noun-to-symbol binding is domain data with its
/// own span, so a wrong symbol or a missing pack refuses. This is the value
/// analogue of the bound membership proof, and it never guesses a noun.
fn bound_value_proof(
    doc: &str,
    source: &str,
    name: &str,
    pack: &crate::domain_pack::DomainPack,
) -> bool {
    let lower = doc.to_lowercase();
    if !lower.contains("return") {
        return false;
    }
    let Some((body_text, _)) = body_return_predicate(source, name) else {
        return false;
    };
    let body = body_text.trim().trim_end_matches(';').trim();
    for (prose, symbol) in pack.bindings() {
        let prose = prose.trim().to_lowercase();
        if prose.is_empty() {
            continue;
        }
        // The prose noun must be the *whole* object of the return cue: the
        // text after "returns the <prose>" is empty up to the sentence end.
        // A compound ("the canonical name and the token") states more than
        // the body returns, so it refuses.
        let Some(at) = lower.find(&format!("returns the {prose}")) else {
            continue;
        };
        let after = &lower[at + format!("returns the {prose}").len()..];
        let tail = after.split(['.', ';', '\n']).next().unwrap_or("");
        if !tail.trim().is_empty() {
            continue;
        }
        // The body's tail is exactly the bound call: the balanced parentheses
        // close the value and nothing follows. A suffix or a tuple refuses.
        let call = format!("{symbol}(");
        let Some(rest) = body.strip_prefix(&call) else {
            continue;
        };
        let mut depth = 1i32;
        let mut close = None;
        for (index, ch) in rest.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(index);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(end) = close else {
            continue;
        };
        if rest[end + 1..].trim().is_empty() {
            return true;
        }
    }
    false
}

/// A domain-pack proof: the doc names the set in words ("the token is a
/// pronoun"), the pack binds that prose term to the code symbol (`PRONOUNS`),
/// and the body is the membership test over that symbol. Two independent
/// sides: the binding is domain data, never guessed from the body.
fn bound_membership_proof(
    doc: &str,
    source: &str,
    name: &str,
    pack: &crate::domain_pack::DomainPack,
) -> bool {
    let Some((body_text, _)) = body_return_predicate(source, name) else {
        return false;
    };
    let Some((set, member)) = body_condition_facts(&body_text).membership else {
        return false;
    };
    let member = member
        .trim_start_matches('&')
        .trim_start_matches("mut ")
        .trim();
    if member.is_empty() {
        return false;
    }
    let words = |text: &str| {
        text.to_lowercase()
            .split(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '-'))
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let doc_words = words(doc);
    if !doc_words.iter().any(|word| word.starts_with("return")) {
        return false;
    }
    if !doc_words
        .iter()
        .any(|word| word.eq_ignore_ascii_case(member))
    {
        return false;
    }
    let doc_phrase = doc_words.join(" ");
    pack.bindings().iter().any(|(prose, symbol)| {
        symbol.eq_ignore_ascii_case(&set) && {
            let phrase = words(prose).join(" ");
            !phrase.is_empty() && doc_phrase.contains(&phrase)
        }
    })
}

/// A disjunctive pack proof: the body is `p1(token) || p2(token) || …`
/// where every disjunct resolves (directly or one call deep) to a set
/// membership over the same member, and the doc names a bound prose term
/// for **every** disjunct set. A missing term refuses — partial
/// disjunctions are not the contract.
fn bound_disjunction_proof(
    doc: &str,
    source: &str,
    name: &str,
    pack: &crate::domain_pack::DomainPack,
) -> bool {
    let Some((body_text, _)) = body_return_predicate(source, name) else {
        return false;
    };
    let Some(memberships) = body_disjunct_memberships(source, &body_text) else {
        return false;
    };
    let member = memberships[0]
        .1
        .trim_start_matches('&')
        .trim_start_matches("mut ")
        .trim();
    if member.is_empty()
        || memberships.iter().any(|(_, other)| {
            other
                .trim_start_matches('&')
                .trim_start_matches("mut ")
                .trim()
                != member
        })
    {
        return false;
    }
    let words = |text: &str| {
        text.to_lowercase()
            .split(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '-'))
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let doc_words = words(doc);
    if !doc_words.iter().any(|word| word.starts_with("return")) {
        return false;
    }
    if !doc_words
        .iter()
        .any(|word| word.eq_ignore_ascii_case(member))
    {
        return false;
    }
    let doc_phrase = doc_words.join(" ");
    memberships.iter().all(|(set, _)| {
        pack.bindings().iter().any(|(prose, symbol)| {
            symbol.eq_ignore_ascii_case(set) && {
                let phrase = words(prose).join(" ");
                !phrase.is_empty() && doc_phrase.contains(&phrase)
            }
        })
    })
}

/// The memberships a disjunctive body admits: each `||` disjunct is either
/// a direct membership or one call to a predicate whose body is (possibly
/// itself a disjunction of) memberships over the same member.
fn body_disjunct_memberships(source: &str, body_text: &str) -> Option<Vec<(String, String)>> {
    fn resolve(source: &str, part: &str, depth: usize) -> Option<Vec<(String, String)>> {
        let part = part.trim();
        if let Some(membership) = body_condition_facts(part).membership {
            return Some(vec![membership]);
        }
        if depth > 1 {
            return None;
        }
        let callee = part.split('(').next()?.trim().rsplit("::").next()?;
        if callee.is_empty() || callee.contains(|ch: char| !(ch.is_alphanumeric() || ch == '_')) {
            return None;
        }
        let (callee_body, _) = body_return_predicate(source, callee)?;
        if let Some(membership) = body_condition_facts(&callee_body).membership {
            return Some(vec![membership]);
        }
        let mut out = Vec::new();
        for sub in callee_body.split("||") {
            out.extend(resolve(source, sub, depth + 1)?);
        }
        (!out.is_empty()).then_some(out)
    }
    let parts: Vec<&str> = body_text.split("||").collect();
    if parts.len() < 2 {
        return None;
    }
    let mut out = Vec::new();
    for part in parts {
        out.extend(resolve(source, part, 0)?);
    }
    (!out.is_empty()).then_some(out)
}

/// `check_in_file` with an optional domain pack. The pack is consulted only
/// where every existing path refuses, so a pack can convert a refusal into a
/// proof but never mask a finding.
pub fn check_in_file_with_pack(
    doc: &str,
    source: &str,
    name: &str,
    doc_span: &str,
    pack: Option<&crate::domain_pack::DomainPack>,
) -> Verdict {
    let verdict = check_in_file(doc, source, name, doc_span);
    if !matches!(verdict, Verdict::Refused(_)) {
        return verdict;
    }
    match pack {
        Some(pack)
            if bound_membership_proof(doc, source, name, pack)
                || bound_disjunction_proof(doc, source, name, pack)
                || bound_value_proof(doc, source, name, pack) =>
        {
            Verdict::Satisfied
        }
        _ => verdict,
    }
}

/// Arithmetic is a conditional panic site: an integer `+`, `-`, `*`, `/` or a
/// compound assignment panics when overflow checks are on. The check does not
/// type-test, so the presence of arithmetic makes a `# Panics` claim `Unknown`,
/// never a violation.
fn arithmetic_site(body: &str) -> bool {
    ["+=", "-=", "*=", "/=", "+", "-", "*", "/"]
        .iter()
        .any(|marker| body.contains(marker))
}

/// A macro invocation (`name!(…)`, `name![…]`, `name!{…}`) whose expansion is
/// not read. The panic macros are explicit sites and already counted; every
/// other macro may hide a panic.
fn macro_call(body: &str) -> bool {
    let bytes = body.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            if bytes.get(index) == Some(&b'!') {
                let name = &body[start..index];
                if !matches!(
                    name,
                    "panic"
                        | "assert"
                        | "assert_eq"
                        | "assert_ne"
                        | "unreachable"
                        | "debug_assert"
                        | "write"
                        | "writeln"
                ) {
                    return true;
                }
            }
            continue;
        }
        index += 1;
    }
    false
}

fn panic_site(body: &str) -> bool {
    [
        "panic!",
        "assert!",
        "assert_eq!",
        "assert_ne!",
        "unreachable!",
        "unwrap(",
        "expect(",
        "debug_assert!",
    ]
    .iter()
    .any(|marker| body.contains(marker))
        || index_site(body)
}

fn call_names(body: &str) -> Vec<Call> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_alphabetic() || byte == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            let word = &body[start..index];
            if bytes.get(index) != Some(&b'(')
                || matches!(
                    word,
                    "if" | "for"
                        | "while"
                        | "match"
                        | "return"
                        | "fn"
                        | "in"
                        | "as"
                        | "loop"
                        | "move"
                        | "Some"
                        | "Ok"
                        | "Err"
                )
            {
                continue;
            }
            // A method through a field or a type-qualified path may leave this
            // file. It resolves only by a unique workspace name.
            let mut before = start;
            while before > 0 && bytes[before - 1].is_ascii_whitespace() {
                before -= 1;
            }
            let receiver = if before > 0 && bytes[before - 1] == b'.' {
                match receiver_span(body, before - 1) {
                    Some(text) => {
                        simple_receiver(text).unwrap_or_else(|| Receiver::Expr(text.to_string()))
                    }
                    None => Receiver::Unknown,
                }
            } else if before >= 2 && bytes[before - 1] == b':' && bytes[before - 2] == b':' {
                let type_end = before - 2;
                let type_start = body[..type_end]
                    .rfind(|ch: char| !ch.is_alphanumeric() && ch != '_')
                    .map(|at| at + 1)
                    .unwrap_or(0);
                let owner = &body[type_start..type_end];
                if owner == "Self" {
                    Receiver::SelfType
                } else if !owner.is_empty() {
                    Receiver::Type(owner.to_string())
                } else {
                    Receiver::Unknown
                }
            } else {
                Receiver::Free
            };
            out.push(Call {
                name: word.to_string(),
                receiver,
            });
            continue;
        }
        index += 1;
    }
    out.sort_by(|left, right| left.name.cmp(&right.name));
    out.dedup_by(|left, right| left.name == right.name && left.receiver == right.receiver);
    out
}
/// Whether the body passes a path value (`T::lt`, `Self::cmp`) to another
/// function. A callback may panic; the body scan cannot see it.
fn indirect_ref(body: &str) -> bool {
    // A call of a parenthesized expression (`(self.0.apply)(entity, component)`)
    // targets a *value*, not a name. The panic fragment cannot resolve it, so
    // the claim refuses rather than reading the body as quiet. Measured on
    // bevy_ecs: two false `# Panics` findings came from exactly this shape.
    if body.contains(")(") {
        return true;
    }
    // A turbofish call (`self.replace_related_with_difference::<ChildOf>(…)`)
    // is a call the name parser misses: the name is followed by `::`, not `(`.
    // Reading it as quiet would turn an unresolved target into a violation.
    if body.contains("::<") {
        return true;
    }
    let bytes = body.as_bytes();
    let mut index = 0usize;
    while index + 2 < bytes.len() {
        if bytes[index] == b':' && bytes[index + 1] == b':' {
            let mut cursor = index + 2;
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            let start = cursor;
            while cursor < bytes.len()
                && (bytes[cursor].is_ascii_alphanumeric() || bytes[cursor] == b'_')
            {
                cursor += 1;
            }
            if cursor > start {
                let mut next = cursor;
                while next < bytes.len() && bytes[next].is_ascii_whitespace() {
                    next += 1;
                }
                if bytes.get(next) != Some(&b'(') {
                    return true;
                }
            }
            index = cursor;
            continue;
        }
        index += 1;
    }
    false
}

/// Every callee name in a test body, regardless of receiver; a witness is
/// evidence, not a resolved edge.
fn test_calls(body: &str) -> Vec<String> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            if bytes.get(index) == Some(&b'(') {
                out.push(body[start..index].to_string());
            }
            continue;
        }
        index += 1;
    }
    out.sort();
    out.dedup();
    out
}

/// `type Alias = Target;` pairs in one file.
fn type_aliases(source: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        let Some(at) = trimmed.find("type ") else {
            continue;
        };
        let rest = &trimmed[at + "type ".len()..];
        let Some((left, right)) = rest.split_once('=') else {
            continue;
        };
        let Some(alias) = identifier(left.trim()) else {
            continue;
        };
        let target = right.split(';').next().unwrap_or(right);
        if let Some(target) = base_type(target) {
            out.push((alias, target));
        }
    }
    out
}

/// Every file in a workspace, with a typed call graph. An overloaded name is
/// resolved only when every candidate reaches a panic; a callback value still
/// refuses.
#[derive(Debug, Clone, Default)]
pub struct WorkspaceFacts {
    files: Vec<FileFacts>,
    index: BTreeMap<std::path::PathBuf, usize>,
    /// Files that define this free-function name.
    by_name: BTreeMap<String, Vec<usize>>,
    /// Files that define `impl Owner { fn name }`.
    by_type_method: BTreeMap<(String, String), Vec<usize>>,
    structs: BTreeMap<String, BTreeMap<String, TypeTerm>>,
    /// `type Alias = Target;` across the workspace.
    aliases: BTreeMap<String, String>,
    /// Calls made by every `#[should_panic]` test in the workspace.
    witness_calls: BTreeSet<String>,
    /// Every definition that reaches a panic site. A definition is here when
    /// it has a panic site, or a call whose every possible target is here.
    panic_nodes: BTreeSet<NodeKey>,
}

type NodeKey = (usize, String, usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Panics,
    No,
    Unknown(UnknownReason),
}

/// One candidate definition: a free function or a method on `owner`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Node {
    file: usize,
    name: String,
    index: usize,
    owner: Option<String>,
}

/// A file's crate root: the directory above its `src`, else its parent.
fn crate_root(path: &std::path::Path) -> String {
    let text = path.to_string_lossy();
    if let Some(at) = text.rfind("/src/") {
        return text[..at].to_string();
    }
    path.parent()
        .map(|parent| parent.to_string_lossy().to_string())
        .unwrap_or_default()
}

impl WorkspaceFacts {
    pub fn build(files: impl IntoIterator<Item = (std::path::PathBuf, String)>) -> Self {
        let mut workspace = WorkspaceFacts::default();
        for (path, source) in files {
            let mut file = FileFacts::parse(&source);
            file.root = crate_root(&path);
            let index = workspace.files.len();
            for (name, entries) in &file.functions {
                workspace
                    .by_name
                    .entry(name.clone())
                    .or_default()
                    .push(index);
                for entry in entries {
                    if let Some(owner) = &entry.impl_type {
                        let listed = workspace
                            .by_type_method
                            .entry((owner.clone(), name.clone()))
                            .or_default();
                        if listed.last().copied() != Some(index) {
                            listed.push(index);
                        }
                    }
                }
            }
            for (owner, fields) in &file.fields {
                workspace
                    .structs
                    .entry(owner.clone())
                    .or_default()
                    .extend(fields.clone());
            }
            for (alias, target) in type_aliases(&source) {
                workspace.aliases.entry(alias).or_insert(target);
            }
            for calls in &file.witnesses {
                for call in calls {
                    workspace.witness_calls.insert(call.clone());
                }
            }
            workspace.index.insert(path, index);
            workspace.files.push(file);
        }
        workspace.index_panics();
        workspace
    }

    fn node(&self, key: &NodeKey) -> Node {
        let owner = self
            .files
            .get(key.0)
            .and_then(|facts| facts.functions.get(&key.1))
            .and_then(|entries| entries.get(key.2))
            .and_then(|entry| entry.impl_type.clone());
        Node {
            file: key.0,
            name: key.1.clone(),
            index: key.2,
            owner,
        }
    }

    /// Least fixpoint of `panics`. A call whose targets are not all known to
    /// panic is not evidence: the compiler may pick the quiet one.
    fn index_panics(&mut self) {
        let mut edges: BTreeMap<NodeKey, Vec<Vec<NodeKey>>> = BTreeMap::new();
        let mut direct = BTreeSet::new();
        for (file, facts) in self.files.iter().enumerate() {
            for (name, entries) in &facts.functions {
                for (index, entry) in entries.iter().enumerate() {
                    let key = (file, name.clone(), index);
                    if entry.panic_site {
                        direct.insert(key.clone());
                    }
                    let calls = entry
                        .calls
                        .iter()
                        .map(|call| {
                            self.resolve_all(
                                file,
                                entry.impl_type.as_deref(),
                                &entry.locals,
                                &entry.params,
                                call,
                            )
                            .iter()
                            .map(|target| (target.file, target.name.clone(), target.index))
                            .collect::<Vec<_>>()
                        })
                        .collect();
                    edges.insert(key, calls);
                }
            }
        }
        let mut dependents: BTreeMap<NodeKey, Vec<(NodeKey, usize)>> = BTreeMap::new();
        let mut remaining: BTreeMap<(NodeKey, usize), usize> = BTreeMap::new();
        for (node, calls) in &edges {
            for (index, targets) in calls.iter().enumerate() {
                remaining.insert((node.clone(), index), targets.len());
                for target in targets {
                    dependents
                        .entry(target.clone())
                        .or_default()
                        .push((node.clone(), index));
                }
            }
        }
        let mut panic = direct.clone();
        let mut queue: Vec<NodeKey> = direct.into_iter().collect();
        while let Some(done) = queue.pop() {
            for (node, call) in dependents.get(&done).cloned().unwrap_or_default() {
                let Some(count) = remaining.get_mut(&(node.clone(), call)) else {
                    continue;
                };
                *count -= 1;
                if *count == 0 && panic.insert(node.clone()) {
                    queue.push(node);
                }
            }
        }
        self.panic_nodes = panic;
    }

    /// Why a definition is not known to panic: `No` when every call is quiet,
    /// `Unknown` when a callee is unresolved or the choice of overload matters.
    fn explain(
        &self,
        key: &NodeKey,
        memo: &mut BTreeMap<NodeKey, State>,
        claim_root: &str,
    ) -> State {
        if self.panic_nodes.contains(key) {
            return State::Panics;
        }
        if let Some(state) = memo.get(key) {
            return *state;
        }
        // A cycle with no panic site anywhere is quiet.
        memo.insert(key.clone(), State::No);
        let node = self.node(key);
        let Some(entry) = self.entry(&node) else {
            return State::Unknown(UnknownReason::NoBody);
        };
        let mut unresolved: Option<UnknownReason> = None;
        let mut choice = false;
        for call in &entry.calls {
            // A pure std accessor on a parameter is not a panic path:
            // `at == haystack.len()` cannot panic. A user method that panics
            // is the falsifier; the table is closed and a miss is a gap.
            if pure_std_accessor(call, &entry.locals) {
                continue;
            }
            let targets = self.resolve_all(
                node.file,
                node.owner.as_deref(),
                &entry.locals,
                &entry.params,
                call,
            );
            if targets.is_empty() {
                unresolved.get_or_insert(UnknownReason::UnresolvedCall);
                continue;
            }
            let mut any = false;
            let mut quiet = false;
            for target in &targets {
                // The panic fragment is closed at the claim's crate root. A
                // callee in another crate (allocation, ffi, a stranger's
                // `Windows::new`) is not visible, so the claim refuses.
                if self.files[target.file].root != claim_root {
                    unresolved.get_or_insert(UnknownReason::UnresolvedCall);
                    continue;
                }
                let target_key = (target.file, target.name.clone(), target.index);
                match self.explain(&target_key, memo, claim_root) {
                    State::Panics => any = true,
                    State::No => quiet = true,
                    State::Unknown(reason) => {
                        quiet = true;
                        unresolved.get_or_insert(reason);
                    }
                }
            }
            if any && !quiet {
                memo.insert(key.clone(), State::Panics);
                return State::Panics;
            }
            choice |= any && quiet;
        }
        let state = if choice {
            State::Unknown(UnknownReason::AmbiguousName)
        } else if entry.indirect {
            State::Unknown(UnknownReason::Callback)
        } else if let Some(reason) = unresolved {
            State::Unknown(reason)
        } else {
            State::No
        };
        memo.insert(key.clone(), state);
        state
    }

    pub fn check(&self, path: &std::path::Path, doc: &str, name: &str, doc_span: &str) -> Verdict {
        let contract = contract_from_doc(doc);
        if !contract.panics && !contract.safety && !contract.errors {
            return Verdict::Refused(NO_SECTION.to_string());
        }
        let Some(&file) = self.index.get(path) else {
            return Verdict::Refused("file not indexed".to_string());
        };
        let facts = &self.files[file];
        let Some(entries) = facts.functions.get(name) else {
            return Verdict::Refused("no parsed function body (declaration only)".to_string());
        };
        // The span names the documented definition. A same-named overload
        // elsewhere in the file is not this contract's subject.
        let span_line = doc_span
            .rsplit(':')
            .next()
            .and_then(|text| text.parse::<usize>().ok());
        let selected = span_line.and_then(|line| {
            entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.line >= line)
                .min_by_key(|(_, entry)| entry.line)
                .map(|(index, _)| index)
        });
        let entry = &entries[selected.unwrap_or(0)];
        if contract.safety && !contract.safety_result && !entry.unsafe_fn {
            if !entry.public {
                return Verdict::Refused(format!(
                    "line {}: a private helper's # Safety is an internal invariant",
                    entry.line
                ));
            }
            return Verdict::Violated {
                law: "safety",
                doc_span: doc_span.to_string(),
                source_span: format!("line {}: fn {name} is safe", entry.line),
            };
        }
        if contract.errors {
            match entry.ret.as_ref() {
                Some(term) => {
                    let resolved = self.canonical(&term.name);
                    if resolved == "Result" {
                        // The declared return is a Result, directly or by alias.
                    } else if term.name.ends_with("Result") {
                        return Verdict::Refused(format!(
                            "line {}: return type `{}` names an unresolved Result alias",
                            entry.line, term.name
                        ));
                    } else {
                        return Verdict::Violated {
                            law: "errors",
                            doc_span: doc_span.to_string(),
                            source_span: format!(
                                "line {}: fn {name} returns {}",
                                entry.line, term.name
                            ),
                        };
                    }
                }
                None => {
                    let Some(text) = entry.ret_text.as_deref() else {
                        return Verdict::Refused(format!(
                            "line {}: return type is not parsed",
                            entry.line
                        ));
                    };
                    let Some(path) = return_path_head(text) else {
                        return Verdict::Refused(format!(
                            "line {}: return type is not parsed",
                            entry.line
                        ));
                    };
                    if known_result_path(&path) {
                        // A declared std alias such as `io::Result`.
                    } else if path.ends_with("Result") {
                        return Verdict::Refused(format!(
                            "line {}: return type `{path}` names an unresolved Result alias",
                            entry.line
                        ));
                    } else {
                        return Verdict::Refused(format!(
                            "line {}: return path `{path}` is not a known Result alias",
                            entry.line
                        ));
                    }
                }
            }
        }
        if !contract.panics {
            return Verdict::Satisfied;
        }
        let unique =
            self.by_name.get(name).is_some_and(|files| files.len() == 1) && entries.len() == 1;
        if facts
            .witnesses
            .iter()
            .any(|calls| calls.iter().any(|call| call == name))
            || (unique && self.witness_calls.contains(name))
        {
            return Verdict::Satisfied;
        }
        let keys: Vec<NodeKey> = match selected {
            Some(index) => vec![(file, name.to_string(), index)],
            None => (0..entries.len())
                .map(|index| (file, name.to_string(), index))
                .collect(),
        };
        if keys.iter().all(|key| self.panic_nodes.contains(key)) {
            return Verdict::Satisfied;
        }
        let mut memo = BTreeMap::new();
        let claim_root = self.files[file].root.clone();
        let states: Vec<State> = keys
            .iter()
            .map(|key| self.explain(key, &mut memo, &claim_root))
            .collect();
        let line = entries.first().map(|entry| entry.line).unwrap_or(0);
        if states.iter().all(|state| *state == State::No) {
            // A macro expansion or an arithmetic overflow can panic where the
            // single-file graph cannot see it. A resolved call that is quiet is
            // evidence; an unresolved one is already `Unknown`.
            if entries
                .iter()
                .any(|entry| entry.macro_site || entry.arithmetic)
            {
                return Verdict::Refused(format!("line {line}: a macro or an overflow may panic"));
            }
            return Verdict::Violated {
                law: "panics",
                doc_span: doc_span.to_string(),
                source_span: format!("line {line}: no panic site in the body or callees"),
            };
        }
        if states.len() > 1 {
            return Verdict::Refused(format!(
                "line {line}: ambiguous name ({} definitions)",
                states.len()
            ));
        }
        match states.first() {
            Some(State::Unknown(reason)) => {
                Verdict::Refused(format!("line {line}: {}", reason.label()))
            }
            Some(State::Panics) | Some(State::No) => {
                Verdict::Refused(format!("line {line}: ambiguous name"))
            }
            None => Verdict::Refused("no parsed function body (declaration only)".to_string()),
        }
    }

    fn canonical(&self, ty: &str) -> String {
        let mut current = ty.to_string();
        for _ in 0..8 {
            match self.aliases.get(&current) {
                Some(next) if next != &current => current = next.clone(),
                _ => break,
            }
        }
        current
    }

    fn entry(&self, node: &Node) -> Option<&FnFacts> {
        self.files
            .get(node.file)
            .and_then(|facts| facts.functions.get(&node.name))
            .and_then(|entries| entries.get(node.index))
    }

    fn method(&self, owner: &str, name: &str, prefer_inherent: bool) -> Vec<Node> {
        let mut out = Vec::new();
        let Some(files) = self
            .by_type_method
            .get(&(owner.to_string(), name.to_string()))
        else {
            return out;
        };
        for file in files {
            let Some(entries) = self.files[*file].functions.get(name) else {
                continue;
            };
            for (index, entry) in entries.iter().enumerate() {
                if entry.impl_type.as_deref() == Some(owner) {
                    out.push(Node {
                        file: *file,
                        name: name.to_string(),
                        index,
                        owner: Some(owner.to_string()),
                    });
                }
            }
        }
        // Method syntax prefers an inherent method over a trait method. A
        // type-qualified call has no receiver, so it does not.
        if !prefer_inherent {
            return out;
        }
        let inherent: Vec<Node> = out
            .iter()
            .filter(|node| self.entry(node).is_some_and(|entry| !entry.trait_impl))
            .cloned()
            .collect();
        if inherent.len() == 1 {
            return inherent;
        }
        out
    }

    fn workspace_name(&self, name: &str) -> Vec<Node> {
        let mut out = Vec::new();
        let Some(files) = self.by_name.get(name) else {
            return out;
        };
        for file in files {
            let Some(entries) = self.files[*file].functions.get(name) else {
                continue;
            };
            for (index, entry) in entries.iter().enumerate() {
                out.push(Node {
                    file: *file,
                    name: name.to_string(),
                    index,
                    owner: entry.impl_type.clone(),
                });
            }
        }
        out
    }

    /// The term of a receiver expression: `self`, `self.field`, a local, or a
    /// call whose single target has a declared return term (generic
    /// substitution applied).
    fn expr_term(
        &self,
        owner: Option<&str>,
        locals: &BTreeMap<String, Option<LocalKind>>,
        params: &[String],
        expr: &str,
        depth: usize,
    ) -> Option<TypeTerm> {
        if depth > 4 {
            return None;
        }
        let text = strip_wrappers(expr);
        if text == "self" || text == "Self" {
            let owner = owner?;
            return Some(TypeTerm {
                name: owner.to_string(),
                args: params.iter().map(|param| TypeTerm::new(param)).collect(),
            });
        }
        if let Some(rest) = text.strip_prefix("self.") {
            let field: String = rest
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                .collect();
            let owner = owner?;
            return self
                .structs
                .get(owner)
                .and_then(|fields| fields.get(&field))
                .cloned();
        }
        if let Some((head, field)) = text.split_once('.')
            && !field.contains('.')
            && field.bytes().all(is_ident_byte)
            && let Some(Some(LocalKind::Type(term))) = locals.get(head)
        {
            let name = self.canonical(&term.name);
            return self
                .structs
                .get(&name)
                .and_then(|fields| fields.get(field))
                .cloned();
        }
        if text.ends_with(')') {
            let (receiver, method, associated) = split_last_call(text)?;
            let receiver = if associated {
                let name = strip_wrappers(receiver);
                if name == "Self" {
                    let owner = owner?;
                    TypeTerm {
                        name: owner.to_string(),
                        args: params.iter().map(|param| TypeTerm::new(param)).collect(),
                    }
                } else {
                    TypeTerm::new(base_name(name).as_deref()?)
                }
            } else {
                self.expr_term(owner, locals, params, receiver, depth + 1)?
            };
            let nodes = self.method(&self.canonical(&receiver.name), method, true);
            if nodes.len() != 1 {
                return None;
            }
            let entry = self.entry(&nodes[0])?;
            let ret = entry.ret.clone()?;
            let map: BTreeMap<String, TypeTerm> = entry
                .params
                .iter()
                .cloned()
                .zip(receiver.args.iter().cloned())
                .collect();
            let mut ret = substitute(&ret, &map);
            if ret.name == "Self" {
                ret = receiver.clone();
            }
            return Some(ret);
        }
        match locals.get(text) {
            Some(Some(LocalKind::Type(term))) => Some(term.clone()),
            _ => None,
        }
    }

    /// Every definition a call may target. A field or a type selects the typed
    /// impl; otherwise the same file wins, then the rest of the workspace.
    fn resolve_all(
        &self,
        file: usize,
        owner: Option<&str>,
        locals: &BTreeMap<String, Option<LocalKind>>,
        params: &[String],
        call: &Call,
    ) -> Vec<Node> {
        let facts = &self.files[file];
        let local = |name: &str| -> Vec<Node> {
            facts
                .functions
                .get(name)
                .map(|entries| {
                    entries
                        .iter()
                        .enumerate()
                        .map(|(index, _)| Node {
                            file,
                            name: name.to_string(),
                            index,
                            owner: None,
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        match &call.receiver {
            Receiver::Free => {
                let same = local(&call.name);
                if same.is_empty() {
                    self.workspace_name(&call.name)
                } else {
                    same
                }
            }
            Receiver::SelfType => {
                if let Some(owner) = owner {
                    let typed = self.method(owner, &call.name, true);
                    if !typed.is_empty() {
                        return typed;
                    }
                }
                // `self.` names a method, never a free function.
                let same: Vec<Node> = local(&call.name)
                    .into_iter()
                    .filter(|node| {
                        self.entry(node)
                            .is_some_and(|entry| entry.impl_type.is_some())
                    })
                    .collect();
                if same.is_empty() {
                    // A `self` method that is not the owner's is not another
                    // type's method with the same name.
                    Vec::new()
                } else {
                    same
                }
            }
            Receiver::Field(field) => {
                if let Some(owner) = owner
                    && let Some(field_type) =
                        self.structs.get(owner).and_then(|fields| fields.get(field))
                {
                    let field_type = self.canonical(&field_type.name);
                    let typed = self.method(&field_type, &call.name, true);
                    if !typed.is_empty() {
                        return typed;
                    }
                }
                // A field's method name is not a global name: a `Vec` method
                // in another file is not evidence for `self.vec.reserve`.
                Vec::new()
            }
            Receiver::Type(ty) => {
                // `slice::range(..)` names a module, not a type.
                if ty.chars().next().is_some_and(|ch| ch.is_ascii_lowercase()) {
                    return self.workspace_name(&call.name);
                }
                let typed = self.method(&self.canonical(ty), &call.name, false);
                if !typed.is_empty() {
                    return typed;
                }
                // `Vec::with_capacity` is not `String::with_capacity`; a
                // same-named method on another type is not evidence.
                Vec::new()
            }
            Receiver::Local(name) => match locals.get(name).and_then(|kind| kind.as_ref()) {
                Some(LocalKind::Type(ty)) => {
                    self.method(&self.canonical(&ty.name), &call.name, true)
                }
                Some(LocalKind::Field(field)) => {
                    let ty = owner
                        .and_then(|owner| self.structs.get(owner))
                        .and_then(|fields| fields.get(field));
                    match ty {
                        Some(ty) => self.method(&self.canonical(&ty.name), &call.name, true),
                        None => Vec::new(),
                    }
                }
                None => Vec::new(),
            },
            Receiver::Expr(expr) => {
                let term = self.expr_term(owner, locals, params, expr, 0);
                match term {
                    Some(term) => self.method(&self.canonical(&term.name), &call.name, true),
                    None => Vec::new(),
                }
            }
            Receiver::Unknown => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    /// A set membership is one atom in two spellings: the doc names the set,
    /// the body borrows the member, and the proof stays independent (not an
    /// echo).
    #[test]
    fn a_set_membership_is_one_atom_in_words() {
        let source = "static PRONOUNS: &[&str] = &[\"he\", \"she\"];\npub fn mentions_pronoun(token: &str) -> bool {\n    PRONOUNS.contains(&token)\n}\n";
        let doc = "Returns `true` when `PRONOUNS` contains the token.";
        assert!(
            matches!(
                super::check(doc, source, "mentions_pronoun", "t"),
                super::Verdict::Satisfied
            ),
            "{:?}",
            super::check(doc, source, "mentions_pronoun", "t")
        );
        assert!(!super::is_echo(doc, source, "mentions_pronoun"));
        // The code-spelled doc is still the echo it was.
        let quoted = "Returns `true` when `PRONOUNS.contains(&token)`.";
        assert!(super::is_echo(quoted, source, "mentions_pronoun"));
    }

    /// A domain-pack binding lets the doc name the set in words: the prose
    /// term is the pack's, the symbol is the body's, and neither side quotes
    /// the other. Without the pack the same doc refuses; with the wrong
    /// member or the wrong symbol it still refuses.
    #[test]
    fn a_bound_prose_term_proves_a_membership_without_quoting_the_body() {
        let source = "static PRONOUNS: &[&str] = &[\"he\", \"she\"];\npub fn mentions_pronoun(token: &str) -> bool {\n    PRONOUNS.contains(&token)\n}\n";
        let doc = "Returns `true` when the token is a pronoun.";
        let bindings = [crate::domain_pack::Binding {
            prose: "pronoun".to_string(),
            symbol: "PRONOUNS".to_string(),
            span: "test:1".to_string(),
        }];
        let pack = crate::domain_pack::DomainPack::compile_parts(
            "test",
            &crate::domain_pack::PackParts {
                bindings: &bindings,
                ..Default::default()
            },
        )
        .expect("the pack compiles");
        assert!(
            matches!(
                super::check_in_file_with_pack(doc, source, "mentions_pronoun", "t", Some(&pack)),
                super::Verdict::Satisfied
            ),
            "{:?}",
            super::check_in_file_with_pack(doc, source, "mentions_pronoun", "t", Some(&pack))
        );
        assert!(!super::is_echo(doc, source, "mentions_pronoun"));
        // No pack: the worded doc has no mapped atom and refuses as before.
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "mentions_pronoun", "t", None),
            super::Verdict::Refused(_)
        ));
        // Wrong member: the doc talks about a different parameter.
        let wrong_member = "Returns `true` when the word is a pronoun.";
        assert!(matches!(
            super::check_in_file_with_pack(
                wrong_member,
                source,
                "mentions_pronoun",
                "t",
                Some(&pack)
            ),
            super::Verdict::Refused(_)
        ));
        // Wrong symbol: the pack binds the prose term elsewhere.
        let wrong_bindings = [crate::domain_pack::Binding {
            prose: "pronoun".to_string(),
            symbol: "DETERMINERS".to_string(),
            span: "test:1".to_string(),
        }];
        let wrong_pack = crate::domain_pack::DomainPack::compile_parts(
            "test",
            &crate::domain_pack::PackParts {
                bindings: &wrong_bindings,
                ..Default::default()
            },
        )
        .expect("the wrong pack compiles");
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "mentions_pronoun", "t", Some(&wrong_pack)),
            super::Verdict::Refused(_)
        ));
    }

    /// A quoted literal membership proves from an unquoted worded doc: the
    /// quotes are syntax on both sides and are stripped symmetrically, so
    /// the literal's words — not its punctuation — are the identity.
    #[test]
    fn a_quoted_literal_membership_proves_from_a_worded_doc() {
        let source = "pub fn is_scan_clause(text: &str) -> bool {\n    text.contains(\" and returns the index of the last \")\n}\n";
        let doc = "Returns `true` when `text` contains \" and returns the index of the last \".";
        assert!(
            matches!(
                super::check_in_file_with_pack(doc, source, "is_scan_clause", "t", None),
                super::Verdict::Satisfied
            ),
            "{:?}",
            super::check_in_file_with_pack(doc, source, "is_scan_clause", "t", None)
        );
        assert!(!super::is_echo(doc, source, "is_scan_clause"));
        let wrong = "Returns `true` when `text` contains \" and returns the first \".";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong, source, "is_scan_clause", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A disjunctive pack proof: every disjunct set must be bound and named
    /// in the doc; dropping one term refuses the whole conjunction of sets.
    #[test]
    fn a_bound_disjunction_proves_only_when_every_term_is_named() {
        let source = "static INTERROGATIVES: &[&str] = &[\"who\"];\nstatic DETERMINERS: &[&str] = &[\"the\"];\nstatic PREPOSITIONS: &[&str] = &[\"by\"];\nstatic AUXILIARIES: &[&str] = &[\"am\"];\npub fn is_interrogative(token: &str) -> bool { INTERROGATIVES.contains(&token) }\npub fn is_determiner(token: &str) -> bool { DETERMINERS.contains(&token) }\npub fn is_preposition(token: &str) -> bool { PREPOSITIONS.contains(&token) }\npub fn is_auxiliary(token: &str) -> bool { AUXILIARIES.contains(&token) }\npub fn is_function_word(token: &str) -> bool { is_interrogative(token) || is_determiner(token) || is_preposition(token) || is_auxiliary(token) }\n";
        let bindings = [
            crate::domain_pack::Binding {
                prose: "interrogative".to_string(),
                symbol: "INTERROGATIVES".to_string(),
                span: "test:1".to_string(),
            },
            crate::domain_pack::Binding {
                prose: "determiner".to_string(),
                symbol: "DETERMINERS".to_string(),
                span: "test:1".to_string(),
            },
            crate::domain_pack::Binding {
                prose: "preposition".to_string(),
                symbol: "PREPOSITIONS".to_string(),
                span: "test:1".to_string(),
            },
            crate::domain_pack::Binding {
                prose: "auxiliary".to_string(),
                symbol: "AUXILIARIES".to_string(),
                span: "test:1".to_string(),
            },
        ];
        let pack = crate::domain_pack::DomainPack::compile_parts(
            "test",
            &crate::domain_pack::PackParts {
                bindings: &bindings,
                ..Default::default()
            },
        )
        .expect("the pack compiles");
        let doc = "Returns `true` when the token is an interrogative or a determiner or a preposition or an auxiliary.";
        assert!(
            matches!(
                super::check_in_file_with_pack(doc, source, "is_function_word", "t", Some(&pack)),
                super::Verdict::Satisfied
            ),
            "{:?}",
            super::check_in_file_with_pack(doc, source, "is_function_word", "t", Some(&pack))
        );
        assert!(!super::is_echo(doc, source, "is_function_word"));
        let partial = "Returns `true` when the token is an interrogative or a determiner.";
        assert!(!matches!(
            super::check_in_file_with_pack(partial, source, "is_function_word", "t", Some(&pack)),
            super::Verdict::Satisfied
        ));
    }

    /// A map `contains_key` is the same membership over a key: the doc names
    /// the normalized surface, the body normalizes the argument — one member.
    #[test]
    fn a_contains_key_membership_proves_from_a_worded_doc() {
        let source = "pub fn declares(&self, surface: &str) -> bool {\n    self.canonical.contains_key(&crate::index::normalize(surface))\n}\n";
        let doc = "Returns `true` when `canonical` contains the surface.";
        assert!(
            matches!(
                super::check_in_file_with_pack(doc, source, "declares", "t", None),
                super::Verdict::Satisfied
            ),
            "{:?}",
            super::check_in_file_with_pack(doc, source, "declares", "t", None)
        );
        assert!(!super::is_echo(doc, source, "declares"));
        let wrong = "Returns `true` when `canonical` contains the adjective.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong, source, "declares", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A `Result`/`Option` presence is the same worded atom as the body's
    /// `.is_some()`; the polar opposite is refused (never a finding, because
    /// the doc spells the relation differently, not the bound).
    #[test]
    fn a_present_result_is_a_worded_some_and_the_opposite_refuses() {
        let source = "pub fn is_consistency_question(question: &str) -> bool {\n    consistency_question(&question.to_lowercase()).is_some()\n}\n";
        let doc =
            "Returns `true` when `consistency_question(&question.to_lowercase())` is present.";
        assert!(
            matches!(
                super::check(doc, source, "is_consistency_question", "t"),
                super::Verdict::Satisfied
            ),
            "{:?}",
            super::check(doc, source, "is_consistency_question", "t")
        );
        assert!(!super::is_echo(doc, source, "is_consistency_question"));
        let wrong =
            "Returns `true` when `consistency_question(&question.to_lowercase())` is absent.";
        assert!(
            !matches!(
                super::check(wrong, source, "is_consistency_question", "t"),
                super::Verdict::Satisfied
            ),
            "{wrong}"
        );
    }

    /// Polarity-aware presence: \"not empty\" proves a negated `is_empty`
    /// body and refuses the plain polarity, and vice versa. Without the
    /// polarity the two docs are indistinguishable to the fact reader.
    #[test]
    fn a_negated_emptiness_is_present_not_absent() {
        let negated =
            "pub fn is_searchable(rec: &Rec) -> bool {\n    !rec.embedding.is_empty()\n}\n";
        let positive =
            "pub fn is_searchable(rec: &Rec) -> bool {\n    rec.embedding.is_empty()\n}\n";
        let not_empty = "Returns `true` when the embedding is not empty.";
        let empty = "Returns `true` when the embedding is empty.";
        assert!(matches!(
            super::check_in_file_with_pack(not_empty, negated, "is_searchable", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!matches!(
            super::check_in_file_with_pack(empty, negated, "is_searchable", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!matches!(
            super::check_in_file_with_pack(not_empty, positive, "is_searchable", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(matches!(
            super::check_in_file_with_pack(empty, positive, "is_searchable", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// Differential witness (mutation n01): the cue reader itself, on the
    /// clause shapes the doc path strips. The end-to-end test above passes
    /// through a second path, so it cannot see a broken `when` strip.
    #[test]
    fn presence_cue_reads_a_present_when_clause() {
        assert_eq!(super::presence_cue(" when is present."), Some(true));
        assert_eq!(super::presence_cue(" when is absent."), Some(false));
        assert_eq!(super::presence_cue(" is present."), Some(true));
        assert_eq!(super::presence_cue(" is missing."), Some(false));
        assert_eq!(super::presence_cue(" when it rains."), None);
    }

    /// The natural phrasings are the same comparison: a worded doc proves
    /// against the same body the operator spelling would.
    #[test]
    fn worded_comparisons_are_the_same_relation() {
        let source = "pub fn above(n: i64) -> bool {\n    n > 2\n}\n";
        for doc in [
            "Returns `true` when `n` is greater than 2.",
            "Returns `true` when `n` is more than 2.",
        ] {
            assert!(
                matches!(
                    super::check(doc, source, "above", "t"),
                    super::Verdict::Satisfied
                ),
                "{doc}"
            );
        }
        let source = "pub fn at_least(n: i64) -> bool {\n    n >= 2\n}\n";
        assert!(matches!(
            super::check(
                "Returns `true` when `n` is at least 2.",
                source,
                "at_least",
                "t"
            ),
            super::Verdict::Satisfied
        ));
    }

    /// A dotted or pathed bound is its last segment on both sides: the
    /// doc's `self.original_checks` and the body's bound are one identity,
    /// and `Self::PURE` names the doc's `pure`. A reversed bound refuses.
    #[test]
    fn worded_comparisons_with_dotted_and_pathed_bounds_prove() {
        let source =
            "pub fn saves(&self) -> bool {\n    self.optimized_checks < self.original_checks\n}\n";
        let doc = "Returns `true` when `self.optimized_checks` is less than self.original_checks.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "saves", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "saves"));
        let reversed =
            "Returns `true` when `self.optimized_checks` is less than self.optimized_checks.";
        assert!(!matches!(
            super::check_in_file_with_pack(reversed, source, "saves", "t", None),
            super::Verdict::Satisfied
        ));
        let source = "pub fn is_pure(&self) -> bool {\n    self == Self::PURE\n}\n";
        let doc = "Returns `true` when `self` is equal to Self::PURE.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_pure", "t", None),
            super::Verdict::Satisfied
        ));
        let other = "Returns `true` when `self` is equal to Self::IMPURE.";
        assert!(!matches!(
            super::check_in_file_with_pack(other, source, "is_pure", "t", None),
            super::Verdict::Satisfied
        ));
    }

    use super::*;

    /// Dotted field bounds are identifiers, not sentence ends: the
    /// conjunction reader must not cut `self.start` at its dot, and a
    /// non-numeric bound still canonicalizes exactly.
    #[test]
    fn a_worded_interval_with_dotted_bounds_proves() {
        let source = "pub fn contains(&self, page: usize) -> bool {\n    self.start <= page && page <= self.end\n}\n";
        let doc = "Returns `true` when `self.start` is less than or equal to `page`; `page` is less than or equal to `self.end`.";
        assert!(
            matches!(
                super::check_in_file_with_pack(doc, source, "contains", "t", None),
                super::Verdict::Satisfied
            ),
            "{:?}",
            super::check_in_file_with_pack(doc, source, "contains", "t", None)
        );
        let reversed = "Returns `true` when `page` is less than or equal to `self.start`; `page` is less than or equal to `self.end`.";
        assert!(!matches!(
            super::check_in_file_with_pack(reversed, source, "contains", "t", None),
            super::Verdict::Satisfied
        ));
    }

    #[test]
    fn a_worded_conjunction_is_proved_and_a_changed_atom_refuses() {
        let source = "pub fn ready(cache: Option<i32>, tail: &str) -> bool {\n    let ok = cache.is_some() && !tail.is_empty();\n    ok\n}\n";
        // The derived condition is the body's own conjunction; the sentence
        // states its atoms in words (two independent sides).
        let contract = derived_contract(source, "ready").expect("a contract");
        let sentence = derived_sentence(&contract);
        assert!(!is_echo(&sentence, source, "ready"), "{sentence}");
        assert!(
            matches!(
                check_in_file(&sentence, source, "ready", "src.rs:1"),
                Verdict::Satisfied
            ),
            "{sentence}"
        );
        // One atom changed is a different contract: refused, not proved.
        let changed = sentence.replace("is not empty", "is empty");
        assert!(
            !matches!(
                check_in_file(&changed, source, "ready", "src.rs:1"),
                Verdict::Satisfied
            ),
            "{changed}"
        );
    }

    /// `COLL.iter().any(|v| v == &x)` is the membership spelling the body
    /// uses for a collection of owned values: the worded conjunction
    /// `values contains x` is the same atom. A different member refuses.
    #[test]
    fn an_iter_any_equality_is_a_membership_atom() {
        let source = "pub fn contains(&self, left: &str, right: &str) -> bool {\n    left != right && self.values.iter().any(|value| value == &left) && self.values.iter().any(|value| value == &right)\n}\n";
        let doc = "Returns `true` when `left` is not equal to `right`; `self.values` contains `left`; `self.values` contains `right`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "contains", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "contains"));
        let wrong = "Returns `true` when `left` is not equal to `right`; `self.values` contains `left`; `self.values` contains `middle`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong, source, "contains", "t", None),
            super::Verdict::Satisfied
        ));
        // A compound closure body is not a membership.
        assert_eq!(
            super::conjunctive_agrees(
                "`values` contains `left`; `left` is not equal to `right`",
                "values.iter().any(|value| value == &left && value.len() > 1) && left != right"
            ),
            Some(false)
        );
    }

    /// `CALL.is_some_and(|v| SET.contains(v))` is the option-membership
    /// doc "`SET` contains the value of `CALL`". A wrong set refuses.
    #[test]
    fn an_option_membership_doc_proves_only_with_its_set_and_call() {
        let source = "pub fn functional_subject(subject: &str, functional: &BTreeSet<String>) -> bool {\n    relation_noun(subject).is_some_and(|noun| functional.contains(noun))\n}\n";
        let doc =
            "Returns `true` when `functional` contains the value of `relation_noun(subject)`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "functional_subject", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "functional_subject"));
        let wrong_set =
            "Returns `true` when `other` contains the value of `relation_noun(subject)`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_set, source, "functional_subject", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_call =
            "Returns `true` when `functional` contains the value of `other_noun(subject)`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_call, source, "functional_subject", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A guarded map-get tail reads as the conjunction of the negated
    /// guard and the map-get equality atom: dropping either conjunct from
    /// the doc refuses.
    #[test]
    fn a_guarded_map_get_conjunction_proves_and_a_missing_conjunct_refuses() {
        let source = "pub fn complementary(&self, left: &str, right: &str) -> bool {\n    if left == right {\n        return false;\n    }\n    self.complementary.get(&left).is_some_and(|antonym| *antonym == right)\n}\n";
        let doc = "Returns `true` when `left` is not equal to `right`; `self.complementary` maps `left` to `right`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "complementary", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "complementary"));
        let no_guard = "Returns `true` when `self.complementary` maps `left` to `right`.";
        assert!(!matches!(
            super::check_in_file_with_pack(no_guard, source, "complementary", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_value = "Returns `true` when `left` is not equal to `right`; `self.complementary` maps `left` to `middle`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_value, source, "complementary", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A nested `any` over alias tokens is the membership "`OUTER` contains
    /// `ARG`", with a let-bound argument stated by its RHS. A wrong outer,
    /// a wrong argument expression, or a compound inner body refuses.
    #[test]
    fn a_nested_any_doc_proves_with_its_let_rhs_and_refuses_otherwise() {
        let source = "pub fn alias_token(index: &IndexReport, word: &str) -> bool {\n    let stem = possessive_stem(word);\n    aliases(index).iter().any(|(_, alias)| alias.iter().any(|token| token.as_str() == stem))\n}\n";
        let doc = "Returns `true` when `aliases(index)` contains `possessive_stem(word)`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "alias_token", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "alias_token"));
        let wrong_outer = "Returns `true` when `entities(index)` contains `possessive_stem(word)`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_outer, source, "alias_token", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_arg = "Returns `true` when `aliases(index)` contains `other_stem(word)`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_arg, source, "alias_token", "t", None),
            super::Verdict::Satisfied
        ));
        // A compound inner body is not a membership.
        let compound = "pub fn alias_token(index: &IndexReport, word: &str) -> bool {\n    let stem = possessive_stem(word);\n    aliases(index).iter().any(|(_, alias)| alias.iter().any(|token| token.as_str() == stem && token.len() > 1))\n}\n";
        assert!(!matches!(
            super::check_in_file_with_pack(doc, compound, "alias_token", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A let-else tuple guard reads as presence conjuncts plus the tail
    /// with bindings substituted — the rebound names are the get values,
    /// never the parameters they shadow. Dropping a presence conjunct, or
    /// stating the tail equality on the parameters, refuses.
    #[test]
    fn a_let_else_guarded_equality_proves_only_with_its_bindings() {
        let source = "pub fn same_group(&self, left: &str, right: &str) -> bool {\n    if left == right {\n        return false;\n    }\n    let (Some(left), Some(right)) = (self.group.get(&left), self.group.get(&right)) else {\n        return false;\n    };\n    left == right\n}\n";
        let doc = "Returns `true` when `left` is not equal to `right`; `left` is present in `self.group`; `right` is present in `self.group`; `self.group.get(left)` is equal to `self.group.get(right)`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "same_group", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "same_group"));
        let no_presence = "Returns `true` when `left` is not equal to `right`; `self.group.get(left)` is equal to `self.group.get(right)`.";
        assert!(!matches!(
            super::check_in_file_with_pack(no_presence, source, "same_group", "t", None),
            super::Verdict::Satisfied
        ));
        let param_equality = "Returns `true` when `left` is not equal to `right`; `left` is present in `self.group`; `right` is present in `self.group`; `left` is equal to `right`.";
        assert!(!matches!(
            super::check_in_file_with_pack(param_equality, source, "same_group", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A cue-list body proves the "`RECV` contains any cue from `LIST`"
    /// doc — directly, with a let-bound receiver stated by its RHS, and
    /// through one delegation hop. A wrong list or method phrase refuses.
    #[test]
    fn a_cue_list_doc_proves_directly_and_through_one_delegation() {
        let source = "const PROPERTY_CUES: &[&str] = &[\"definition of \"];\npub fn is_property_question(question: &str) -> bool {\n    let lower = question.trim().to_ascii_lowercase();\n    PROPERTY_CUES.iter().any(|cue| lower.contains(cue))\n}\n";
        let doc = "Returns `true` when `question.trim().to_ascii_lowercase()` contains any cue from `PROPERTY_CUES`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_property_question", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_property_question"));
        let wrong_list = "Returns `true` when `question.trim().to_ascii_lowercase()` contains any cue from `OTHER_CUES`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_list, source, "is_property_question", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_method = "Returns `true` when `question.trim().to_ascii_lowercase()` starts with any cue from `PROPERTY_CUES`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_method, source, "is_property_question", "t", None),
            super::Verdict::Satisfied
        ));
        // starts_with over an inline list.
        let source = "pub fn asks_definition(question: &str) -> bool {\n    let lower = question.trim().to_ascii_lowercase();\n    [\"what is \", \"define \"].iter().any(|cue| lower.starts_with(cue))\n}\n";
        let doc = "Returns `true` when `question.trim().to_ascii_lowercase()` starts with any cue from `[\"what is \", \"define \"]`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "asks_definition", "t", None),
            super::Verdict::Satisfied
        ));
        // One delegation hop: the callee's parameter is the call argument.
        let source = "pub fn is_profile_match_question(question: &str) -> bool {\n    profile_cue(&question.to_lowercase())\n}\nfn profile_cue(lower: &str) -> bool {\n    [\"differential\"].iter().any(|cue| lower.contains(cue))\n}\n";
        let doc = "Returns `true` when `question.to_lowercase()` contains any cue from `[\"differential\"]`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_profile_match_question", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_arg = "Returns `true` when `question.to_uppercase()` contains any cue from `[\"differential\"]`.";
        assert!(!matches!(
            super::check_in_file_with_pack(
                wrong_arg,
                source,
                "is_profile_match_question",
                "t",
                None
            ),
            super::Verdict::Satisfied
        ));
    }

    /// A match-on-call body proves "`CALL` is `PATTERN`" (negated: "is
    /// not"), with let-bound call arguments stated by their RHS. A wrong
    /// pattern or call refuses.
    #[test]
    fn a_match_on_call_doc_proves_with_let_substitution() {
        let source = "pub fn is_yes_no_question(question: &str) -> bool {\n    let lower = question.trim().to_lowercase();\n    matches!(classify(&lower, &tokenize(&lower)), Shape::YesNo)\n}\n";
        let doc = "Returns `true` when `classify(&question.trim().to_lowercase(), &tokenize(&question.trim().to_lowercase()))` is `Shape::YesNo`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_yes_no_question", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_yes_no_question"));
        let wrong_pattern = "Returns `true` when `classify(&question.trim().to_lowercase(), &tokenize(&question.trim().to_lowercase()))` is `Shape::Definition`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_pattern, source, "is_yes_no_question", "t", None),
            super::Verdict::Satisfied
        ));
        let source = "pub fn recognizes(question: &str) -> bool {\n    !matches!(classify(question), Request::NotMine)\n}\n";
        let doc = "Returns `true` when `classify(question)` is not `Request::NotMine`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "recognizes", "t", None),
            super::Verdict::Satisfied
        ));
        // The positive form against a negated body refuses.
        let positive = "Returns `true` when `classify(question)` is `Request::NotMine`.";
        assert!(!matches!(
            super::check_in_file_with_pack(positive, source, "recognizes", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// An is_some_and-field body proves "`CALL` is present and its
    /// `FIELD` is present" / "its FIELD is `VALUE`". A wrong field or
    /// value refuses.
    #[test]
    fn an_is_some_and_field_doc_proves_presence_and_equality() {
        let source = "pub fn is_code_path(path: &Path) -> bool {\n    adapter_for(path).is_some_and(|adapter| adapter.language.is_some())\n}\n";
        let doc =
            "Returns `true` when `adapter_for(path)` is present and its `language` is present.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_code_path", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_code_path"));
        let wrong_field =
            "Returns `true` when `adapter_for(path)` is present and its `dialect` is present.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_field, source, "is_code_path", "t", None),
            super::Verdict::Satisfied
        ));
        let source = "pub fn is_state(&self, kind: &str) -> bool {\n    self.lookup(kind).is_some_and(|definition| definition.class == RenderClass::State)\n}\n";
        let doc = "Returns `true` when `self.lookup(kind)` is present and its class is `RenderClass::State`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_state", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_value = "Returns `true` when `self.lookup(kind)` is present and its class is `RenderClass::Event`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_value, source, "is_state", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// An `Option` body whose guards return `None` and whose tail
    /// constructs `Some` (even via a loop assignment) reads as the
    /// conjunction of the negated guards: worded presence conjuncts
    /// prove, a missing conjunct refuses.
    #[test]
    fn an_option_guarded_body_reads_as_its_presence_conjunction() {
        let source = "pub fn region_view(text: &str, question: &str) -> Option<String> {\n    let lines = parse(text);\n    if lines.is_empty() {\n        return None;\n    }\n    let keywords = question_keywords(question);\n    if keywords.is_empty() {\n        return None;\n    }\n    let mut best: Option<String> = None;\n    for region in regions(&lines) {\n        if title_matches(region, &keywords) {\n            best = Some(region.to_string());\n        }\n    }\n    let region = best?;\n    Some(format!(\"region: {region}\"))\n}\n";
        let doc = "Returns the value when `lines` is not empty; `keywords` is not empty. Otherwise `None`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "region_view", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "region_view"));
        let partial = "Returns the value when `lines` is not empty. Otherwise `None`.";
        assert!(!matches!(
            super::check_in_file_with_pack(partial, source, "region_view", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// An `is_ok` doc states the body's `.is_ok()`; a wrong suffix refuses.
    /// A disjunction body is proved only by a doc stating every disjunct:
    /// the method half alone, or the comparison half alone, refuses.
    #[test]
    fn a_disjunction_body_requires_every_disjunct_stated() {
        let source =
            "pub fn is_word_char(ch: char) -> bool {\n    ch.is_alphanumeric() || ch == '_'\n}\n";
        let full = "Returns `true` when `ch.is_alphanumeric()` or ch is equal to _.";
        assert!(matches!(
            super::check_in_file_with_pack(full, source, "is_word_char", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(full, source, "is_word_char"));
        let half_compare = "Returns `true` when `ch` is equal to `_`.";
        assert!(!matches!(
            super::check_in_file_with_pack(half_compare, source, "is_word_char", "t", None),
            super::Verdict::Satisfied
        ));
        let half_method = "Returns `true` when `ch.is_alphanumeric()`.";
        assert!(!matches!(
            super::check_in_file_with_pack(half_method, source, "is_word_char", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A membership disjunction is proved only by stating every disjunct:
    /// the full form agrees, either half refuses — on the condition organ
    /// and on the exact-span membership path alike.
    #[test]
    fn a_membership_disjunction_requires_every_disjunct_stated() {
        let body = "A.contains(&x) || B.contains(&x)";
        assert!(super::condition_agrees(
            "`A` contains `x` or `B` contains `x`",
            body
        ));
        assert!(!super::condition_agrees("`A` contains `x`", body));
        assert!(!super::condition_agrees("`B` contains `x`", body));
        let source = "pub fn either(x: &str) -> bool {\n    A.contains(&x) || B.contains(&x)\n}\n";
        let half = "Returns `true` when `A` contains `x`.";
        assert!(!matches!(
            super::check_in_file_with_pack(half, source, "either", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// Simple lets expanded into the tail: a conjunction of derived-bool
    /// lets proves clause-by-clause in substituted form; dropping a
    /// conjunct or swapping a literal refuses.
    #[test]
    fn a_let_expanded_conjunction_proves_clause_by_clause() {
        let source = "pub fn is_counting(request: &str) -> bool {\n    let lower = request.to_lowercase();\n    let words = lower.contains(\"word\") || lower.contains(\"token\");\n    let ranked = lower.contains(\"most common\") || lower.contains(\"frequency\");\n    words && ranked\n}\n";
        let doc = "Returns `true` when `request.to_lowercase()` contains `\"word\"` or `\"token\"`; `request.to_lowercase()` contains `\"most common\"` or `\"frequency\"`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_counting", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_counting"));
        let partial =
            "Returns `true` when `request.to_lowercase()` contains `\"word\"` or `\"token\"`.";
        assert!(!matches!(
            super::check_in_file_with_pack(partial, source, "is_counting", "t", None),
            super::Verdict::Satisfied
        ));
        let swapped = "Returns `true` when `request.to_lowercase()` contains `\"word\"` or `\"token\"`; `request.to_lowercase()` contains `\"most common\"` or `\"rarest\"`.";
        assert!(!matches!(
            super::check_in_file_with_pack(swapped, source, "is_counting", "t", None),
            super::Verdict::Satisfied
        ));
    }

    #[test]
    fn a_let_expanded_conjunction_with_cue_and_single_contains() {
        let source = "pub fn is_word_count(request: &str) -> bool {\n    let lower = request\n        .to_lowercase()\n        .replace(\"command line\", \"cli\")\n        .replace(\"command-line\", \"cli\");\n    let unit = lower.contains(\"word\") || lower.contains(\"token\");\n    let counting = lower.contains(\"count\");\n    let stream = [\"file\", \"stdin\"].iter().any(|cue| lower.contains(cue));\n    unit && counting && stream\n}\n";
        let chain = "request.to_lowercase().replace(\"command line\", \"cli\").replace(\"command-line\", \"cli\")";
        let doc = format!(
            "Returns `true` when `{chain}` contains `\"word\"` or `\"token\"`; `{chain}` contains `\"count\"`; `{chain}` contains any cue from `[\"file\", \"stdin\"]`."
        );
        assert!(matches!(
            super::check_in_file_with_pack(&doc, source, "is_word_count", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// Flattened conjuncts, negated contains, and a call conjunct each
    /// match their clause; dropping the negated conjunct refuses.
    #[test]
    fn a_flattened_expanded_conjunction_proves_and_a_missing_negated_refuses() {
        let source = "pub fn is_retry(request: &str) -> bool {\n    let lower = request.to_lowercase();\n    let connects = lower.contains(\"connect\") && (lower.contains(\"server\") || lower.contains(\"tcp\"));\n    let retries = lower.contains(\"retry\") || lower.contains(\"retries\");\n    connects && retries && !lower.contains(\"word\")\n}\n";
        let doc = "Returns `true` when `request.to_lowercase()` contains `\"connect\"`; `request.to_lowercase()` contains `\"server\"` or `\"tcp\"`; `request.to_lowercase()` contains `\"retry\"` or `\"retries\"`; `request.to_lowercase()` does not contain `\"word\"`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_retry", "t", None),
            super::Verdict::Satisfied
        ));
        let missing = "Returns `true` when `request.to_lowercase()` contains `\"connect\"`; `request.to_lowercase()` contains `\"server\"` or `\"tcp\"`; `request.to_lowercase()` contains `\"retry\"` or `\"retries\"`.";
        assert!(!matches!(
            super::check_in_file_with_pack(missing, source, "is_retry", "t", None),
            super::Verdict::Satisfied
        ));
        // A bare call conjunct proves by name (`holds`).
        let source = "pub fn is_marks_ts(request: &str) -> bool {\n    let lower = request.to_lowercase();\n    is_marks(request) && (lower.contains(\"typescript\") || lower.ends_with(\" ts\"))\n}\n";
        let doc = "Returns `true` when `is_marks(request)` holds; `request.to_lowercase()` contains `\"typescript\"` or ends with `\" ts\"`.";
        let bt = super::body_return_predicate(source, "is_marks_ts")
            .unwrap()
            .0;
        let _rest = super::return_cue_rest(doc).unwrap().0;
        let _expanded = super::expand_simple_lets(source, "is_marks_ts", &bt);
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_marks_ts", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A presence call conjunct proves "`CALL` is present", with the
    /// substituted reference argument unnested (`grid(&(lower))` reads as
    /// `grid(&lower)`); a wrong receiver refuses.
    #[test]
    fn a_presence_call_conjunct_proves_with_unnested_reference() {
        let source = "pub fn is_neighbour_count(request: &str) -> bool {\n    let lower = request.to_lowercase();\n    (lower.contains(\"neighbour\") || lower.contains(\"neighbor\")) && lower.contains(\"count\") && rheo_reason::program_plan::grid(&lower).is_some()\n}\n";
        let doc = "Returns `true` when `request.to_lowercase()` contains `\"neighbour\"` or `\"neighbor\"`; `request.to_lowercase()` contains `\"count\"`; `rheo_reason::program_plan::grid(&request.to_lowercase())` is present.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_neighbour_count", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong = "Returns `true` when `request.to_lowercase()` contains `\"neighbour\"` or `\"neighbor\"`; `request.to_lowercase()` contains `\"count\"`; `rheo_reason::program_plan::grid(&other)` is present.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong, source, "is_neighbour_count", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// An early-return-true guard makes the body an OR of conjunctions:
    /// each alternative is its own doc sentence. Omitting an alternative
    /// refuses.
    #[test]
    fn an_or_of_ands_doc_proves_each_alternative() {
        let source = "pub fn is_marks(request: &str) -> bool {\n    let lower = request.to_lowercase();\n    let named = lower.contains(\"tic tac toe\") || lower.contains(\"tictactoe\");\n    if named && (lower.contains(\"3x3\") || lower.contains(\"3 x 3\")) {\n        return true;\n    }\n    lower.contains(\"places marks\") && board_grid(&lower).is_some()\n}\n";
        let doc = "Returns `true` when `request.to_lowercase()` contains `\"tic tac toe\"` or `\"tictactoe\"`; `request.to_lowercase()` contains `\"3x3\"` or `\"3 x 3\"`. Also returns `true` when `request.to_lowercase()` contains `\"places marks\"`; `board_grid(&request.to_lowercase())` is present.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_marks", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_marks"));
        let missing = "Returns `true` when `request.to_lowercase()` contains `\"places marks\"`; `board_grid(&request.to_lowercase())` is present.";
        assert!(!matches!(
            super::check_in_file_with_pack(missing, source, "is_marks", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A present Option's method test is its value's test: the body
    /// `CALL.is_some_and(|v| v.is_ok())` proves "the value of `CALL` is ok".
    /// A wrong method, a missing value phrase, or a compound closure refuses.
    /// Two disjuncts with different receivers: `name` starts with `.` or
    /// `SKIP_DIRS` contains `name`. A swapped receiver or a missing clause
    /// refuses; every disjunct must be stated.
    #[test]
    fn a_mixed_receiver_disjunction_proves_each_disjunct() {
        let source = "pub fn skipped_dir(name: &str) -> bool {\n    name.starts_with('.') || SKIP_DIRS.contains(&name)\n}\n";
        let doc = "Returns `true` when `name` starts with `.` or `SKIP_DIRS` contains `name`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "skipped_dir", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "skipped_dir"));
        let swapped = "Returns `true` when `SKIP_DIRS` starts with `.` or `name` contains `name`.";
        assert!(!matches!(
            super::check_in_file_with_pack(swapped, source, "skipped_dir", "t", None),
            super::Verdict::Satisfied
        ));
        let half = "Returns `true` when `name` starts with `.`.";
        assert!(!matches!(
            super::check_in_file_with_pack(half, source, "skipped_dir", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// Every part of a split must satisfy one predicate: `text.split(',').all(|p|
    /// plain_ident(p.trim()))` proves the worded "every comma-separated part";
    /// a wrong separator, a wrong predicate, or a missing conjunct refuses.
    /// A disjunction of different atom kinds: `a.get().is_some() || b.get()
    /// .is_some_and(|v| v.is_ok())` proves "`a.get()` is present or the value
    /// of `b.get()` is ok". A wrong alternative, a swapped order, or a missing
    /// alternative refuses.
    #[test]
    fn a_mixed_atom_disjunction_proves_each_alternative() {
        let source = "pub fn is_materialized(&self) -> bool {\n    self.materialized.get().is_some()\n        || self.shared.get().is_some_and(|overlay| overlay.is_ok())\n}\n";
        let doc = "Returns `true` when `self.materialized.get()` is present or the value of `self.shared.get()` is ok.";
        let _bt = super::body_return_predicate(source, "is_materialized")
            .unwrap()
            .0;
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_materialized", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_materialized"));
        let swapped = "Returns `true` when the value of `self.shared.get()` is ok or `self.materialized.get()` is present.";
        assert!(!matches!(
            super::check_in_file_with_pack(swapped, source, "is_materialized", "t", None),
            super::Verdict::Satisfied
        ));
        let half = "Returns `true` when `self.materialized.get()` is present.";
        assert!(!matches!(
            super::check_in_file_with_pack(half, source, "is_materialized", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong = "Returns `true` when `self.other.get()` is present or the value of `self.shared.get()` is ok.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong, source, "is_materialized", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// An Option `?` presence is a condition: `let x = EXPR?;` contributes
    /// `EXPR.is_some()`, and a `return None` guard adds its negation. A
    /// `Some(expr)` tail with no guard is a value, not a condition; a wrong
    /// presence refuses.
    #[test]
    fn an_option_question_presence_is_a_condition() {
        let source = "pub fn find(values: &[i32], name: &str) -> Option<i32> {\n    let first = values.first()?;\n    if name.is_empty() {\n        return None;\n    }\n    Some(*first)\n}\n";
        let contract = super::derived_contract(source, "find").expect("a ? presence condition");
        let sentence = super::derived_sentence(&contract);
        assert!(sentence.contains("is present"), "{sentence}");
        assert!(!super::is_echo(&sentence, source, "find"));
        assert!(
            matches!(
                super::check_in_file_with_pack(&sentence, source, "find", "t", None),
                super::Verdict::Satisfied
            ),
            "{sentence}"
        );
        let tail = "pub fn find(values: &[i32]) -> Option<i32> {\n    Some(values[0])\n}\n";
        assert!(super::derived_contract(tail, "find").is_none());
        let wrong = "Returns the value when `values` is present; it is not the case that `name` is empty. Otherwise `None`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong, source, "find", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A sequence tail: `let total = <chain>; total` proves the chain's value
    /// sentence. A mutation after the binding, a second binding, and a
    /// different tail refuse.
    #[test]
    fn a_let_bound_chain_is_a_value_term() {
        let source = "pub fn balance(entries: &[Entry]) -> i64 {\n    let total = entries.iter().map(|entry| entry.cents).sum();\n    total\n}\n";
        let doc = "Returns the sum of the cents of `entries`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "balance", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "balance"));
        let mutated = "pub fn balance(entries: &[Entry]) -> i64 {\n    let total = entries.iter().map(|entry| entry.cents).sum();\n    total += 1;\n    total\n}\n";
        assert!(!matches!(
            super::check_in_file_with_pack(doc, mutated, "balance", "t", None),
            super::Verdict::Satisfied
        ));
        let shadowed = "pub fn balance(entries: &[Entry]) -> i64 {\n    let total = entries.iter().map(|entry| entry.cents).sum();\n    let total = total + 1;\n    total\n}\n";
        assert!(!matches!(
            super::check_in_file_with_pack(doc, shadowed, "balance", "t", None),
            super::Verdict::Satisfied
        ));
        let other = "pub fn balance(entries: &[Entry]) -> i64 {\n    let total = entries.iter().map(|entry| entry.cents).count() as i64;\n    total\n}\n";
        assert!(!matches!(
            super::check_in_file_with_pack(doc, other, "balance", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// Two fenced atoms in prose are a definition, not a closed expression:
    /// the guard law must refuse, never report a finding (measured on
    /// regex-automata's `is_start`).
    #[test]
    fn a_partial_prose_doc_is_refused_not_a_guard_finding() {
        let source =
            "pub fn is_start(&self, _haystack: &[u8], at: usize) -> bool {\n    at == 0\n}\n";
        let doc =
            "Returns true when [`Look::Start`] is satisfied `at` the given position in `haystack`.";
        let verdict = super::check_in_file_with_pack(doc, source, "is_start", "t", None);
        assert!(matches!(verdict, super::Verdict::Refused(_)), "{verdict:?}");
    }

    /// A multi-line `where` clause is not part of the return type; a bool
    /// function with a boolean sentence must not be a return-type finding.
    #[test]
    fn a_multiline_where_does_not_make_a_bool_return_a_finding() {
        let source = "pub fn ok(x: i32) -> bool\nwhere i32: Copy {\n    x > 0\n}\n";
        let doc = "Returns `true` when `x > 0`.";
        assert!(!matches!(
            super::check_in_file_with_pack(doc, source, "ok", "t", None),
            super::Verdict::Violated {
                law: "return-type",
                ..
            }
        ));
    }

    /// A boolean sentence on a non-boolean return is a two-citation finding:
    /// the doc claims a boolean, the signature returns a value. A bool
    /// function with the same sentence stays a proof.
    #[test]
    fn a_boolean_sentence_on_a_value_return_is_a_finding() {
        let bool_src = "pub fn is_odd(n: u32) -> bool {\n    n % 2 == 1\n}\n";
        assert!(matches!(
            super::check_in_file_with_pack(
                "Returns `true` when `n % 2 == 1`.",
                bool_src,
                "is_odd",
                "t",
                None
            ),
            super::Verdict::Satisfied
        ));
        let vec_src =
            "pub fn collect(xs: &[u8]) -> Vec<u8> {\n    let mut out = Vec::new();\n    out\n}\n";
        match super::check_in_file_with_pack(
            "Returns `true` when `Vec::new()`.",
            vec_src,
            "collect",
            "t",
            None,
        ) {
            super::Verdict::Violated {
                law, source_span, ..
            } => {
                assert_eq!(law, "return-type");
                assert!(source_span.contains("Vec<u8>"), "{source_span}");
            }
            other => panic!("expected a finding, got {other:?}"),
        }
        let result_src = "pub fn tag() -> Result<u8, ()> {\n    Ok(1)\n}\n";
        assert!(matches!(
            super::check_in_file_with_pack(
                "Returns `true` when `Ok(1)`.",
                result_src,
                "tag",
                "t",
                None
            ),
            super::Verdict::Violated { .. }
        ));
        // A boolean cue *inside* a fenced span is a mention of the sentence
        // (an example), not the function's claim.
        let quoted_doc =
            "The inferred sentence is `Returns true when <body>.` \u{2014} a Hypothesis.";
        let quoted_fn = "pub fn candidates() -> Vec<String> {\n    Vec::new()\n}\n";
        assert!(!matches!(
            super::check_in_file_with_pack(quoted_doc, quoted_fn, "candidates", "t", None),
            super::Verdict::Violated {
                law: "return-type",
                ..
            }
        ));
        // A `Result<bool, E>` carries a boolean in its Ok value; the sentence
        // is a legitimate doc, not a return-type finding.
        let bool_result = "pub fn ok_when(x: i32) -> Result<bool, ()> {\n    Ok(x > 0)\n}\n";
        assert!(!matches!(
            super::check_in_file_with_pack(
                "Returns `true` when `x > 0`.",
                bool_result,
                "ok_when",
                "t",
                None
            ),
            super::Verdict::Violated { .. }
        ));
        // A closure-returning signature is not a bool return.
        let closure_src = "pub fn make() -> impl Fn() -> bool {\n    || true\n}\n";
        assert!(matches!(
            super::check_in_file_with_pack(
                "Returns `true` when `true`.",
                closure_src,
                "make",
                "t",
                None
            ),
            super::Verdict::Violated { .. }
        ));
    }

    /// The value writer builds a sentence, but returns it only when the
    /// checker proves it. A composite tail, a tuple, and an unknown shape
    /// refuse; the sentence is not a text echo.
    #[test]
    fn the_value_writer_states_only_a_proved_sentence() {
        let len = "pub fn len(&self) -> usize {\n    self.facts.len()\n}\n";
        assert_eq!(
            super::derived_value_sentence(len, "len").as_deref(),
            Some("Returns the count of `self.facts`.")
        );
        let sum = "pub fn total(&self) -> i64 {\n    self.faces.iter().sum()\n}\n";
        assert_eq!(
            super::derived_value_sentence(sum, "total").as_deref(),
            Some("Returns the sum of `self.faces`.")
        );
        let field =
            "pub fn cents(&self) -> i64 {\n    self.rows.iter().map(|r| r.cents).sum()\n}\n";
        assert_eq!(
            super::derived_value_sentence(field, "cents").as_deref(),
            Some("Returns the sum of the cents of `self.rows`.")
        );
        let composite = "pub fn f(&self) -> usize {\n    self.a.len() + self.b.len()\n}\n";
        assert_eq!(super::derived_value_sentence(composite, "f"), None);
        let tuple = "pub fn f(&self) -> (usize, usize) {\n    (self.a.len(), self.b.len())\n}\n";
        assert_eq!(super::derived_value_sentence(tuple, "f"), None);
        let call = "pub fn f(&self) -> usize {\n    tokenizer.tokenize(&self.text).len()\n}\n";
        assert_eq!(super::derived_value_sentence(call, "f"), None);
        assert!(!super::is_echo(
            "Returns the count of `self.facts`.",
            len,
            "len"
        ));
    }

    /// A local class binding: `is_determiner` over `DETERMINERS` proves "the
    /// token is a determiner"; a different doc noun, a set not derived from
    /// the noun, and a name/set mismatch refuse. `auxiliary` exercises the
    /// `y -> ies` plural.
    #[test]
    fn a_local_class_binding_proves_and_a_mismatch_refuses() {
        let source =
            "pub fn is_determiner(token: &str) -> bool {\n    DETERMINERS.contains(&token)\n}\n";
        let doc = "Returns `true` when the token is a determiner.";
        assert!(super::has_judgeable_doc_in(doc, source, "is_determiner"));
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_determiner", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_determiner"));
        let auxiliary =
            "pub fn is_auxiliary(token: &str) -> bool {\n    AUXILIARIES.contains(&token)\n}\n";
        assert!(matches!(
            super::check_in_file_with_pack(
                "Returns `true` when the token is an auxiliary.",
                auxiliary,
                "is_auxiliary",
                "t",
                None
            ),
            super::Verdict::Satisfied
        ));
        for (wrong_doc, wrong_src, name) in [
            (
                "Returns `true` when the token is a pronoun.",
                source,
                "is_determiner",
            ),
            (
                doc,
                "pub fn is_determiner(token: &str) -> bool {\n    STOPWORDS.contains(&token)\n}\n",
                "is_determiner",
            ),
            (doc, source, "is_interrogative"),
        ] {
            assert!(
                !matches!(
                    super::check_in_file_with_pack(wrong_doc, wrong_src, name, "t", None),
                    super::Verdict::Satisfied
                ),
                "{wrong_doc} / {name}"
            );
        }
    }

    /// A field sum: `X.iter().map(|b| b.<field>).sum()` is "the sum of the
    /// <field> of `X`". A wrong field, collection, or mechanism refuses.
    #[test]
    fn a_field_sum_is_a_value_term() {
        let source = "pub fn rows(&self) -> usize {\n    self.operations.iter().map(|op| op.attestations).sum()\n}\n";
        let doc = "Returns the sum of the attestations of `self.operations`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "rows", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "rows"));
        for (wrong_doc, wrong_src) in [
            ("Returns the sum of the rows of `self.operations`.", source),
            (
                "Returns the sum of the attestations of `self.items`.",
                source,
            ),
            (
                "Returns the count of the attestations of `self.operations`.",
                source,
            ),
        ] {
            assert!(
                !matches!(
                    super::check_in_file_with_pack(wrong_doc, wrong_src, "rows", "t", None),
                    super::Verdict::Satisfied
                ),
                "{wrong_doc}"
            );
        }
    }

    /// A map-values sum and a collection length are value terms: `m.values()
    /// .sum()` is "the sum of `m`" and `xs.len()` is "the count of `xs`". A
    /// wrong mechanism or collection refuses.
    #[test]
    fn a_map_sum_and_a_length_are_value_terms() {
        let map = "pub fn total(m: &BTreeMap<i64, usize>) -> usize {\n    m.values().sum()\n}\n";
        let map_doc = "Returns the sum of `m`.";
        assert!(matches!(
            super::check_in_file_with_pack(map_doc, map, "total", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(map_doc, map, "total"));
        let len = "pub fn distinct(xs: &BTreeSet<i64>) -> usize {\n    xs.len()\n}\n";
        let len_doc = "Returns the count of `xs`.";
        assert!(matches!(
            super::check_in_file_with_pack(len_doc, len, "distinct", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(len_doc, len, "distinct"));
        for (wrong_doc, wrong_src, name) in [
            ("Returns the count of `m`.", map, "total"),
            ("Returns the sum of `xs`.", len, "distinct"),
            ("Returns the sum of `items`.", map, "total"),
        ] {
            assert!(
                !matches!(
                    super::check_in_file_with_pack(wrong_doc, wrong_src, name, "t", None),
                    super::Verdict::Satisfied
                ),
                "{wrong_doc} / {wrong_src}"
            );
        }
    }

    /// A value composition: "Returns the sum of the squares of `X`" is the
    /// two-operation term `sum ∘ square` over `X`. A wrong outer mechanism,
    /// a wrong collection, a missing map, or a cube body refuses.
    #[test]
    fn a_sum_of_squares_composes_the_map_and_the_reduce() {
        let source =
            "pub fn norm_sq(values: &[i64]) -> i64 {\n    values.iter().map(|v| v * v).sum()\n}\n";
        let doc = "Returns the sum of the squares of `values`.";
        assert!(super::has_value_return_cue(doc));
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "norm_sq", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "norm_sq"));
        let cube = "pub fn norm_sq(values: &[i64]) -> i64 {\n    values.iter().map(|v| v * v * v).sum()\n}\n";
        for (wrong_doc, wrong_src) in [
            ("Returns the count of the squares of `values`.", source),
            ("Returns the sum of the squares of `items`.", source),
            ("Returns the sum of `values`.", source),
            (doc, cube),
        ] {
            assert!(
                !matches!(
                    super::check_in_file_with_pack(wrong_doc, wrong_src, "norm_sq", "t", None),
                    super::Verdict::Satisfied
                ),
                "{wrong_doc} / {wrong_src}"
            );
        }
    }

    /// A value-mechanism sentence: "Returns the sum of `X`" states the body's
    /// `X.iter().sum()` chain. A different mechanism or collection refuses; a
    /// non-mechanism value description is not this law's.
    #[test]
    fn a_value_mechanism_phrase_proves_the_returned_fold() {
        let source = "pub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n";
        let doc = "The total of the values.\nReturns the sum of `values`.";
        assert!(super::has_value_return_cue(doc));
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "total", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "total"));
        assert!(
            !super::has_value_return_cue("A filter: `keeps the xs and\nreturns the sum of them`."),
            "a lowercase example line is not the function's contract"
        );
        for wrong in [
            "Returns the count of `values`.",
            "Returns the sum of `items`.",
            "Returns the merged source.",
            "Returns the sum of `values` and `items`.",
        ] {
            assert!(
                !matches!(
                    super::check_in_file_with_pack(wrong, source, "total", "t", None),
                    super::Verdict::Satisfied
                ),
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_loop_reduction_doc_proves_the_accumulating_loop() {
        let sum = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += *value;\n    }\n    sum\n}\n";
        let doc = "Returns the sum of values.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, sum, "total", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!matches!(
            super::check_in_file_with_pack("Returns the sum of `items`.", sum, "total", "t", None),
            super::Verdict::Satisfied
        ));
        let product = "pub fn product(values: &[i64]) -> i64 {\n    let mut result = 1;\n    for value in values {\n        result *= *value;\n    }\n    result\n}\n";
        assert!(matches!(
            super::check_in_file_with_pack(
                "Returns the product of values.",
                product,
                "product",
                "t",
                None
            ),
            super::Verdict::Satisfied
        ));
    }

    /// A variant-set membership: `X.iter().any(|b| matches!(b, P | Q))`
    /// proves "some element of `X` is one of `P`, `Q`". The set compares
    /// order-insensitively; a wrong or missing variant refuses.
    #[test]
    fn a_variant_set_membership_proves_its_worded_set() {
        let source = "pub fn contradicts(&self) -> bool {\n    self.findings.iter().any(|finding| {\n        matches!(\n            finding,\n            Finding::Overrun(_) | Finding::DimensionError { .. }\n        )\n    })\n}\n";
        let doc = "Returns `true` when some element of `self.findings` is one of `Finding::Overrun`, `Finding::DimensionError`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "contradicts", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "contradicts"));
        for wrong in [
            "Returns `true` when some element of `self.findings` is one of `Finding::Overrun`, `Finding::BoundError`.",
            "Returns `true` when some element of `self.findings` is one of `Finding::Overrun`.",
            "Returns `true` when some element of `self.claims` is one of `Finding::Overrun`, `Finding::DimensionError`.",
        ] {
            assert!(
                !matches!(
                    super::check_in_file_with_pack(wrong, source, "contradicts", "t", None),
                    super::Verdict::Satisfied
                ),
                "{wrong}"
            );
        }
    }

    /// A Result `?` states its Ok condition: `let n = EXPR?;` contributes
    /// `EXPR.is_ok()`, worded "`EXPR` is ok". A single `?` wordifies to one
    /// atom, so its sentence is the body's own expression (echo); an
    /// `Ok(expr?)` tail is not the `let` form and states no condition.
    #[test]
    fn a_result_question_states_its_ok_condition() {
        let source = "pub fn parse(text: &str, limit: i32) -> Result<usize, String> {\n    let n = text.parse::<i32>()?;\n    if limit < 0 {\n        return Err(\"negative\".to_string());\n    }\n    Ok(n as usize)\n}\n";
        let contract = super::derived_contract(source, "parse").expect("a ? condition");
        assert_eq!(contract.kind, "result");
        let sentence = super::derived_sentence(&contract);
        assert!(sentence.contains("is ok"), "{sentence}");
        assert!(!super::is_echo(&sentence, source, "parse"));
        assert!(
            matches!(
                super::check_in_file_with_pack(&sentence, source, "parse", "t", None),
                super::Verdict::Satisfied
            ),
            "{sentence}"
        );
        let one = "pub fn parse(text: &str) -> Result<usize, String> {\n    let n = text.parse::<i32>()?;\n    Ok(n as usize)\n}\n";
        let contract = super::derived_contract(one, "parse").expect("one question");
        let sentence = super::derived_sentence(&contract);
        assert!(super::is_echo(&sentence, one, "parse"), "{sentence}");
        let tail = "pub fn parse(text: &str) -> Result<usize, String> {\n    Ok(text.parse::<i32>()? as usize)\n}\n";
        assert!(super::derived_contract(tail, "parse").is_none());
    }

    /// A Result guard-exit states its Ok condition: two method guards give a
    /// worded, non-echo sentence the checker proves. A one-guard body
    /// wordifies to the body's own expression, so the writer refuses it as an
    /// echo; the `?` body is its own law (`a_result_question_…`).
    #[test]
    fn a_result_guard_exit_states_its_ok_condition() {
        let source = "pub fn parse(values: &[i32], name: &str) -> Result<usize, String> {\n    if values.is_empty() {\n        return Err(\"no values\".to_string());\n    }\n    if name.is_empty() {\n        return Err(\"no name\".to_string());\n    }\n    Ok(values.len())\n}\n";
        let contract = super::derived_contract(source, "parse").expect("a Result condition");
        assert_eq!(contract.kind, "result");
        let sentence = super::derived_sentence(&contract);
        assert!(sentence.contains("Returns `Ok` when"), "{sentence}");
        assert!(super::has_judgeable_return_predicate(&sentence));
        assert!(!super::is_echo(&sentence, source, "parse"));
        assert!(
            matches!(
                super::check_in_file_with_pack(&sentence, source, "parse", "t", None),
                super::Verdict::Satisfied
            ),
            "{sentence}"
        );
        let question = "pub fn parse(values: &[i32]) -> Result<usize, String> {\n    let first = values.first().ok_or(\"empty\".to_string())?;\n    Ok(*first as usize)\n}\n";
        let contract = super::derived_contract(question, "parse").expect("the ? condition");
        assert!(super::is_echo(
            &super::derived_sentence(&contract),
            question,
            "parse"
        ));
        let one = "pub fn parse(values: &[i32]) -> Result<usize, String> {\n    if values.is_empty() {\n        return Err(\"no values\".to_string());\n    }\n    Ok(values.len())\n}\n";
        let contract = super::derived_contract(one, "parse").expect("one guard");
        let sentence = super::derived_sentence(&contract);
        assert!(super::is_echo(&sentence, one, "parse"), "{sentence}");
    }

    /// A range prefix: `CALL.is_some_and(|(start, _)| SRC[start..]
    /// .starts_with("LIT"))` proves "`CALL` is present and `SRC` at its start
    /// begins with `LIT`". A different call, source, or literal refuses.
    #[test]
    fn a_range_prefix_reads_the_header_keyword() {
        let source = "pub fn is_async(source: &str, name: &str) -> bool {\n    function_range(source, name).is_some_and(|(start, _)| source[start..].starts_with(\"async \"))\n}\n";
        let doc = "Returns `true` when `function_range(source, name)` is present and `source` at its start begins with `async `.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_async", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_async"));
        let atom = "function_range(source, name).is_some_and(|(start, _)| source[start..].starts_with(\"async \"))";
        assert_eq!(
            super::atom_words(atom),
            Some(
                "`function_range(source, name)` is present and `source` at its start begins with `async `"
                    .to_string()
            )
        );
        assert_eq!(
            super::atom_canonical(
                "`function_range(source, name)` is present and `source` at its start begins with `async `"
            ),
            Some(atom.to_string())
        );
        for wrong in [
            "Returns `true` when `function_range(source, name)` is present and `source` at its start begins with `def `.",
            "Returns `true` when `function_range(source, name)` is present and `other` at its start begins with `async `.",
            "Returns `true` when `function_range(text, name)` is present and `source` at its start begins with `async `.",
        ] {
            assert!(
                !matches!(
                    super::check_in_file_with_pack(wrong, source, "is_async", "t", None),
                    super::Verdict::Satisfied
                ),
                "{wrong}"
            );
        }
    }

    /// A digest identity: `self.hash == fnv1a64(self.body.as_bytes())` proves
    /// "`self.hash` is the FNV-1a hash of `self.body.as_bytes()`". A different
    /// digest, field, or argument refuses; the words round-trip both ways.
    #[test]
    fn a_digest_identity_is_the_hash_of_its_body() {
        let source =
            "pub fn check(&self) -> bool {\n    self.hash == fnv1a64(self.body.as_bytes())\n}\n";
        let doc = "Returns `true` when `self.hash` is the FNV-1a hash of `self.body.as_bytes()`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "check", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "check"));
        assert_eq!(
            super::atom_words("self.hash == fnv1a64(self.body.as_bytes())"),
            Some("`self.hash` is the FNV-1a hash of `self.body.as_bytes()`".to_string())
        );
        assert_eq!(
            super::atom_canonical("`self.hash` is the FNV-1a hash of `self.body.as_bytes()`"),
            Some("self.hash == fnv1a64(self.body.as_bytes())".to_string())
        );
        for wrong in [
            "Returns `true` when `self.hash` is the FNV-1a hash of `self.body`.",
            "Returns `true` when `self.hash` is the FNV-1a hash of `self.name.as_bytes()`.",
            "Returns `true` when `self.hash` is `self.body.as_bytes()`.",
        ] {
            assert!(
                !matches!(
                    super::check_in_file_with_pack(wrong, source, "check", "t", None),
                    super::Verdict::Satisfied
                ),
                "{wrong}"
            );
        }
    }

    /// The last dot-separated segment of a name: `name.rsplit('.').next()
    /// .unwrap_or(name).starts_with("test_")` proves "the last dot-separated
    /// segment of `name` starts with `test_`". A different separator,
    /// receiver, or literal refuses; the words round-trip both ways.
    #[test]
    fn a_last_segment_starts_with_its_prefix() {
        let source = "pub fn entry_point(_source: &str, name: &str) -> bool {\n    name.rsplit('.').next().unwrap_or(name).starts_with(\"test_\")\n}\n";
        let doc =
            "Returns `true` when the last dot-separated segment of `name` starts with `test_`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "entry_point", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "entry_point"));
        assert_eq!(
            super::atom_words("name.rsplit('.').next().unwrap_or(name).starts_with(\"test_\")"),
            Some("the last dot-separated segment of `name` starts with `test_`".to_string())
        );
        assert_eq!(
            super::atom_canonical("the last dot-separated segment of `name` starts with `test_`"),
            Some("name.rsplit('.').next().unwrap_or(name).starts_with(\"test_\")".to_string())
        );
        let wrong_sep =
            "Returns `true` when the last slash-separated segment of `name` starts with `test_`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_sep, source, "entry_point", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_lit =
            "Returns `true` when the last dot-separated segment of `name` starts with `test`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_lit, source, "entry_point", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_receiver =
            "Returns `true` when the last dot-separated segment of `other` starts with `test_`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_receiver, source, "entry_point", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// Every element's named field holds: `X.iter().all(|(_, found)| *found)`
    /// proves "every element of `X` is found". A wrong field, an untrimmed
    /// binder, or a compound body refuses.
    #[test]
    fn an_all_over_field_proves_every_element() {
        let source = "pub fn supported(&self) -> bool {\n    !self.surfaces.is_empty()\n        && self.surfaces.iter().all(|(_, found)| *found)\n}\n";
        let doc = "Returns `true` when `self.surfaces` is not empty; every element of `self.surfaces` is found.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "supported", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "supported"));
        let wrong_field = "Returns `true` when `self.surfaces` is not empty; every element of `self.surfaces` is visible.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_field, source, "supported", "t", None),
            super::Verdict::Satisfied
        ));
        assert_eq!(
            super::atom_canonical("every element of `self.surfaces` is found"),
            Some("self.surfaces.iter().all(|(_, found)| *found)".to_string())
        );
        assert_eq!(
            super::atom_words("self.surfaces.iter().all(|(_, found)| *found)"),
            Some("every element of `self.surfaces` is found".to_string())
        );
    }

    #[test]
    fn an_all_over_a_split_proves_every_part() {
        let source = "pub fn is_binder_pattern(text: &str) -> bool {\n    !text.is_empty()\n        && text.split(',').all(|part| plain_ident(part.trim()))\n}\n";
        let doc = "Returns `true` when `text` is not empty; every comma-separated part of `text` is a plain ident.";
        let _bt = super::body_return_predicate(source, "is_binder_pattern")
            .unwrap()
            .0;
        eprintln!(
            "ATOM2 {:?}",
            super::atom_canonical("every comma-separated part of `text` is a plain ident")
        );
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_binder_pattern", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_binder_pattern"));
        let wrong_separator = "Returns `true` when `text` is not empty; every semicolon-separated part of `text` is a plain ident.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_separator, source, "is_binder_pattern", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_predicate = "Returns `true` when `text` is not empty; every comma-separated part of `text` is a number.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_predicate, source, "is_binder_pattern", "t", None),
            super::Verdict::Satisfied
        ));
        // The words round-trip through the writer's own spelling.
        assert_eq!(
            super::atom_canonical("every comma-separated part of `text` is a plain ident"),
            Some("text.split(',').all(|p| plain_ident(p.trim()))".to_string())
        );
        assert_eq!(
            super::atom_words("text.split(',').all(|part| plain_ident(part.trim()))"),
            Some("every comma-separated part of `text` is a plain ident".to_string())
        );
    }

    #[test]
    fn an_option_method_doc_proves_the_value_test() {
        let source = "pub fn is_shared(&self) -> bool {\n    self.shared.get().is_some_and(|overlay| overlay.is_ok())\n}\n";
        let doc = "Returns `true` when the value of `self.shared.get()` is ok.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_shared", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_shared"));
        let wrong_method = "Returns `true` when the value of `self.shared.get()` is absent.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_method, source, "is_shared", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_call = "Returns `true` when the value of `self.other.get()` is ok.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_call, source, "is_shared", "t", None),
            super::Verdict::Satisfied
        ));
        // A compound closure is not one method test.
        let compound = "pub fn is_shared(&self) -> bool {\n    self.shared.get().is_some_and(|overlay| overlay.is_ok() && overlay.is_empty())\n}\n";
        assert!(!matches!(
            super::check_in_file_with_pack(doc, compound, "is_shared", "t", None),
            super::Verdict::Satisfied
        ));
    }

    #[test]
    fn an_is_ok_doc_proves_against_the_is_ok_body() {
        let source =
            "pub fn install(kind: OracleKind) -> bool {\n    slot(kind).set(oracle).is_ok()\n}\n";
        let doc = "Returns `true` when `slot(kind).set(oracle)` is ok.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "install", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong = "Returns `true` when `slot(kind).set(oracle)` is present.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong, source, "install", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A conjunction of two cue-list tests proves clause-by-clause; a
    /// swapped list or a missing clause refuses.
    /// A literal disjunction on one receiver proves "`RECV` contains
    /// `LIT` or `LIT`", receiver stated by its let RHS. A wrong literal
    /// or a missing disjunct refuses.
    #[test]
    fn a_literal_disjunction_doc_proves_with_its_literals() {
        let source = "pub fn is_connect(request: &str) -> bool {\n    let lower = request.to_lowercase();\n    lower.contains(\"connect four\") || lower.contains(\"connect 4\")\n}\n";
        let doc = "Returns `true` when `request.to_lowercase()` contains `\"connect four\"` or `\"connect 4\"`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_connect", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_connect"));
        let wrong = "Returns `true` when `request.to_lowercase()` contains `\"connect four\"` or `\"connect 5\"`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong, source, "is_connect", "t", None),
            super::Verdict::Satisfied
        ));
        let partial = "Returns `true` when `request.to_lowercase()` contains `\"connect four\"`.";
        assert!(!matches!(
            super::check_in_file_with_pack(partial, source, "is_connect", "t", None),
            super::Verdict::Satisfied
        ));
    }

    #[test]
    fn a_cue_list_conjunction_proves_and_a_swapped_list_refuses() {
        let source = "pub fn is_generation(prompt: &str) -> bool {\n    let lower = prompt.trim().to_ascii_lowercase();\n    CUES.iter().any(|cue| lower.starts_with(cue)) && GENERATION.iter().any(|cue| lower.contains(cue))\n}\n";
        let doc = "Returns `true` when `prompt.trim().to_ascii_lowercase()` starts with any cue from `CUES`; `prompt.trim().to_ascii_lowercase()` contains any cue from `GENERATION`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_generation", "t", None),
            super::Verdict::Satisfied
        ));
        let swapped = "Returns `true` when `prompt.trim().to_ascii_lowercase()` starts with any cue from `GENERATION`; `prompt.trim().to_ascii_lowercase()` contains any cue from `CUES`.";
        assert!(!matches!(
            super::check_in_file_with_pack(swapped, source, "is_generation", "t", None),
            super::Verdict::Satisfied
        ));
        let partial = "Returns `true` when `prompt.trim().to_ascii_lowercase()` starts with any cue from `CUES`.";
        assert!(!matches!(
            super::check_in_file_with_pack(partial, source, "is_generation", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A `let x = EXPR?;` before the tail is a presence conjunct of the
    /// synthesized predicate; a doc stating only the if-guard is refused
    /// as incomplete, and the full worded conjunction proves.
    #[test]
    fn a_question_mark_guard_is_a_presence_conjunct() {
        let source = "pub fn tail_of(p: &str) -> Option<String> {\n    let rest = p.strip_prefix(\"a\")?;\n    if p.is_empty() {\n        return None;\n    }\n    Some(rest.to_string())\n}\n";
        let (predicate, _) = super::returned_predicate(source, "tail_of").expect("a predicate");
        assert_eq!(
            predicate, "p.strip_prefix(\"a\").is_some() && !(p.is_empty())",
            "{predicate}"
        );
        let doc = "Returns the value when `p.strip_prefix(\"a\")` is present; `p` is not empty. Otherwise `None`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "tail_of", "t", None),
            super::Verdict::Satisfied
        ));
        let partial = "Returns the value when `p` is not empty. Otherwise `None`.";
        assert!(!matches!(
            super::check_in_file_with_pack(partial, source, "tail_of", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// A call argument to `contains` keeps its own closing paren: the
    /// member is balanced-paren content, not a naive trim.
    #[test]
    fn a_contains_call_argument_keeps_its_closing_paren() {
        let source = "pub fn auxiliary_initial(text: &str) -> bool {\n    AUXILIARIES.contains(&first_word(text).as_str())\n}\n";
        let doc = "Returns `true` when `AUXILIARIES` contains `first_word(text).as_str()`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "auxiliary_initial", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong = "Returns `true` when `AUXILIARIES` contains `last_word(text).as_str()`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong, source, "auxiliary_initial", "t", None),
            super::Verdict::Satisfied
        ));
    }

    /// `LIST.iter().any(|v| v.FIELD == ARG)` proves "`LIST` contains an
    /// entry whose FIELD is `ARG`". A wrong field word or argument refuses.
    #[test]
    fn a_field_any_doc_proves_with_its_field_and_argument() {
        let source = "pub fn is_declared(name: &str) -> bool {\n    OBLIGATIONS.iter().any(|obligation| obligation.name == name)\n}\n";
        let doc = "Returns `true` when `OBLIGATIONS` contains an entry whose name is `name`.";
        assert!(matches!(
            super::check_in_file_with_pack(doc, source, "is_declared", "t", None),
            super::Verdict::Satisfied
        ));
        assert!(!super::is_echo(doc, source, "is_declared"));
        let wrong_field =
            "Returns `true` when `OBLIGATIONS` contains an entry whose title is `name`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_field, source, "is_declared", "t", None),
            super::Verdict::Satisfied
        ));
        let wrong_arg =
            "Returns `true` when `OBLIGATIONS` contains an entry whose name is `other`.";
        assert!(!matches!(
            super::check_in_file_with_pack(wrong_arg, source, "is_declared", "t", None),
            super::Verdict::Satisfied
        ));
    }

    #[test]
    fn an_echoed_condition_is_not_a_judgment_and_a_worded_one_is() {
        let source = "pub fn looks_like(lower: &str) -> bool {\n    count_numbers(lower) >= 2\n}\n";
        let echoed = "Returns `true` when `count_numbers(lower) >= 2`.";
        assert!(
            is_echo(echoed, source, "looks_like"),
            "same text is an echo"
        );
        let worded = derived_sentence(&derived_contract(source, "looks_like").unwrap());
        assert!(worded.contains("greater than or equal to"), "{worded}");
        assert!(!is_echo(&worded, source, "looks_like"), "{worded}");
        assert!(matches!(
            check_in_file(&worded, source, "looks_like", "src.rs:1"),
            Verdict::Satisfied
        ));
    }

    #[test]
    fn delegated_flag_return_satisfies_only_with_the_const_true_check() {
        let doc = "Returns the inverse of `self` or `None` if the matrix is not invertible, or if the inverse is not finite.";
        let source = "pub fn try_inverse(&self) -> Option<Self> {\n    let (m, is_valid) = self.inverse_checked::<true>();\n    if is_valid { Some(m) } else { None }\n}\nfn inverse_checked<const CHECKED: bool>(&self) -> (Self, bool) {\n    let m = Self::ZERO;\n    if CHECKED {\n        if !m.is_finite() { return (Self::ZERO, false); }\n    }\n    (m, true)\n}\n";
        assert!(
            matches!(
                check_in_file(doc, source, "try_inverse", "src.rs:1"),
                Verdict::Satisfied
            ),
            "const-true call + is_finite guard + (m, true) tail"
        );
        // CHECKED=false: the guard compiles away, so the flag proves nothing.
        let unchecked = source.replace("::<true>", "::<false>");
        assert!(!matches!(
            check_in_file(doc, &unchecked, "try_inverse", "src.rs:1"),
            Verdict::Satisfied
        ));
        // No is_finite guard: the flag's meaning is unstated.
        let unguarded = source.replace("if !m.is_finite() { return (Self::ZERO, false); }", "");
        assert!(!matches!(
            check_in_file(doc, &unguarded, "try_inverse", "src.rs:1"),
            Verdict::Satisfied
        ));
        assert!(has_delegated_flag_return(doc));
    }

    #[test]
    fn a_worded_threshold_with_a_different_bound_is_a_two_citation_finding() {
        let doc = "Returns `true` when count(x) is greater than or equal to 7.";
        let body = "pub fn wrong(x: i32) -> bool {\n    count(x) >= 5\n}\n";
        match check_in_file(doc, body, "wrong", "src.rs:1") {
            Verdict::Violated {
                law,
                doc_span,
                source_span,
            } => {
                assert_eq!(law, "return-predicate");
                assert_eq!(doc_span, "src.rs:1");
                assert!(source_span.contains("the doc says `>= 7`"), "{source_span}");
                assert!(
                    source_span.contains("the body says `>= 5`"),
                    "{source_span}"
                );
            }
            other => panic!("expected a finding, got {other:?}"),
        }
        // A different subject is a different claim: no finding invented.
        let other_subject = "pub fn wrong(x: i32) -> bool {\n    other(x) >= 5\n}\n";
        assert!(!matches!(
            check_in_file(doc, other_subject, "wrong", "src.rs:1"),
            Verdict::Violated { .. }
        ));
        // The same bound is the agreement law.
        let agreed = "pub fn wrong(x: i32) -> bool {\n    count(x) >= 7\n}\n";
        assert!(matches!(
            check_in_file(doc, agreed, "wrong", "src.rs:1"),
            Verdict::Satisfied
        ));
    }

    #[test]
    fn an_equivalent_comparison_swap_still_holds() {
        let doc = "Returns `true` when count is greater than 0.";
        let body = "pub fn positive(count: i32) -> bool {\n    0 < count\n}\n";
        assert!(matches!(
            check_in_file(doc, body, "positive", "src.rs:1"),
            Verdict::Satisfied
        ));
        assert_eq!(
            normalize_atom("left != right"),
            normalize_atom("right != left")
        );
        assert_eq!(normalize_atom("a == b"), normalize_atom("b == a"));
    }

    #[test]
    fn an_option_doc_that_leads_with_none_is_the_inverse() {
        let doc = "Returns the value when `None`, or `!(rest.is_empty())` otherwise.";
        let body = "pub fn cluster(terms: &[i32]) -> Option<i32> {\n    let (first, rest) = terms.split_first()?;\n    if rest.is_empty() {\n        return None;\n    }\n    Some(*first)\n}\n";
        assert!(!matches!(
            check_in_file(doc, body, "cluster", "src.rs:1"),
            Verdict::Satisfied
        ));
    }

    #[test]
    fn a_decimal_bound_is_one_token() {
        assert_eq!(bound_segment("1.8"), "1.8");
        assert_eq!(bound_segment("1.80"), "1.8");
        assert_eq!(bound_segment("0."), "0");
        assert_eq!(bound_segment("self.start"), "start");
    }

    #[test]
    fn a_threshold_with_the_literal_on_the_left_normalizes() {
        assert_eq!(
            threshold("0 < count"),
            Some(("count".to_string(), ">".to_string(), "0".to_string()))
        );
        assert_eq!(
            threshold("1.8 >= energy"),
            Some(("energy".to_string(), "<=".to_string(), "1.8".to_string()))
        );
    }

    #[test]
    fn a_local_class_with_a_different_set_is_a_finding() {
        let doc = "Returns `true` when the token is a determiner.";
        let body =
            "pub fn is_determiner(token: &str) -> bool {\n    INTERROGATIVES.contains(&token)\n}\n";
        match check_in_file(doc, body, "is_determiner", "src.rs:1") {
            Verdict::Violated {
                law, source_span, ..
            } => {
                assert_eq!(law, "local-class");
                assert!(source_span.contains("`determiners`"), "{source_span}");
                assert!(source_span.contains("INTERROGATIVES"), "{source_span}");
            }
            other => panic!("expected a finding, got {other:?}"),
        }
        // The matching set still proves.
        let good =
            "pub fn is_determiner(token: &str) -> bool {\n    DETERMINERS.contains(&token)\n}\n";
        assert!(matches!(
            check_in_file(doc, good, "is_determiner", "src.rs:1"),
            Verdict::Satisfied
        ));
    }

    #[test]
    fn a_partial_doc_threshold_with_a_changed_bound_is_a_finding() {
        // A prose preamble makes the doc partial; the worded condition is in
        // the prose part, not the fenced `true`. Real row:
        // `contains_word_ci` with the body changed from `> 0` to `> 1`.
        let doc = "Case-insensitive word-boundary search.\nReturns `true` when `count` is greater than 0.";
        let body = "pub fn scan(haystack: &str, needle: &str) -> bool {\n    if needle.is_empty() {\n        return false;\n    }\n    let (_, count) = replace(haystack, needle);\n    count > 1\n}\n";
        match check_in_file(doc, body, "scan", "src.rs:1") {
            Verdict::Violated { source_span, .. } => {
                assert!(source_span.contains("the doc says `> 0`"), "{source_span}");
                assert!(source_span.contains("the body says `> 1`"), "{source_span}");
            }
            other => panic!("expected a finding, got {other:?}"),
        }
    }

    #[test]
    fn select_return_satisfies_only_on_an_exact_lexicon_match() {
        let doc = "Returns a vector containing `0.0` if `rhs < self` and 1.0 otherwise.";
        let step = "pub fn step(self, rhs: Self) -> Self {\n    Self::select(rhs.cmplt(self), Self::ZERO, Self::ONE)\n}\n";
        assert!(
            matches!(
                check_in_file(doc, step, "step", "src.rs:1"),
                Verdict::Satisfied
            ),
            "cmplt maps to <, ZERO to 0.0, ONE to 1.0"
        );
        // Swapped arms are a different law: no satisfaction, no finding.
        let swapped = "pub fn step(self, rhs: Self) -> Self {\n    Self::select(rhs.cmplt(self), Self::ONE, Self::ZERO)\n}\n";
        assert!(!matches!(
            check_in_file(doc, swapped, "step", "src.rs:1"),
            Verdict::Satisfied
        ));
        // A flipped comparison is a different condition.
        let flipped = "pub fn step(self, rhs: Self) -> Self {\n    Self::select(rhs.cmpgt(self), Self::ZERO, Self::ONE)\n}\n";
        assert!(!matches!(
            check_in_file(doc, flipped, "step", "src.rs:1"),
            Verdict::Satisfied
        ));
        assert!(has_select_return(doc));
        assert!(!has_select_return(
            "Returns the normalized value, or None if the input is zero."
        ));
    }

    #[test]
    fn early_return_guards_read_as_negated_conjunction() {
        // Pre-loop guards only; the loop body's own check is not read.
        let source = "pub fn ready(cache: Option<i32>) -> bool {\n    if cache.is_none() {\n        return false;\n    }\n    true\n}\n";
        let (pred, _) = returned_predicate(source, "ready").expect("early-return guards read");
        assert!(pred.contains("!(cache.is_none())"), "{pred}");
        // A loop before any guard keeps its loop semantics: no read.
        let looping = "pub fn scan(xs: &[i32]) -> bool {\n    for x in xs {\n        if *x < 0 {\n            return false;\n        }\n    }\n    true\n}\n";
        assert!(
            returned_predicate(looping, "scan")
                .map(|(p, _)| p)
                .is_none_or(|p| !p.contains("return false"))
        );
    }

    #[test]
    fn an_errors_section_needs_a_return_obligation() {
        assert!(errors_contract(&["# Errors", "Returns an error if empty."]));
        assert!(errors_contract(&[
            "# Errors",
            "This function returns Err on I/O."
        ]));
        assert!(!errors_contract(&[
            "# Errors",
            "Calling open will fail with InvalidInput.",
        ]));
        assert!(!errors_contract(&[
            "# Errors",
            "Each connection yielded by the iterator can fail.",
        ]));
        assert!(!errors_contract(&["# Panics", "Panics if empty."]));
    }

    #[test]
    fn a_multiline_where_clause_is_not_the_return_type() {
        let header =
            "pub fn summarise<T>(rows: &[T]) -> String\nwhere\n    T: Restock + fmt::Debug,";
        assert_eq!(return_text(header), Some("String"));
    }

    #[test]
    fn unwrap_or_is_not_a_failing_unwrap() {
        assert!(!panic_site("v.first().unwrap_or(&0)"));
        assert!(panic_site("v.first().unwrap()"));
    }

    #[test]
    fn a_safety_section_requires_an_unsafe_fn() {
        let doc = "# Safety\n\n`p` must be valid.";
        let source = "pub unsafe fn read(p: *const u8) -> u8 {\n    *p\n}\n";
        assert_eq!(check(doc, source, "read", "doc:1"), Verdict::Satisfied);
        let source = "pub fn read(p: *const u8) -> u8 {\n    *p\n}\n";
        assert!(matches!(
            check(doc, source, "read", "doc:1"),
            Verdict::Violated { law: "safety", .. }
        ));
    }

    #[test]
    fn a_private_helper_safety_section_is_an_internal_invariant() {
        let doc = "# Safety\n\n`n` must be nonzero.";
        let source = "const fn stages(n: u16) -> u16 {\n    n\n}\n";
        assert!(matches!(
            check(doc, source, "stages", "doc:1"),
            Verdict::Refused(_)
        ));
    }

    #[test]
    fn a_panic_section_with_only_arithmetic_is_unknown() {
        let doc = "# Panics\n\nMight panic if the index overflows a `usize`.";
        let source = "pub fn next(x: usize) -> usize {\n    x + 1\n}\n";
        assert!(matches!(
            check(doc, source, "next", "doc:1"),
            Verdict::Refused(_)
        ));
    }

    #[test]
    fn a_safe_call_with_the_obligation_on_the_result_holds() {
        let doc = "# Safety\n\nThis operation itself is always safe, but using the resulting pointer is not.\n\nThe resulting pointer must not be used to read other allocations.";
        let source = "pub const fn wrapping_offset(self, count: isize) -> *const T {\n    unsafe { intrinsics::arith_offset(self, count) }\n}\n";
        assert_eq!(
            check(doc, source, "wrapping_offset", "doc:1"),
            Verdict::Satisfied
        );
    }

    #[test]
    fn a_panics_section_needs_a_body_site_or_refuses_for_a_callee() {
        let doc = "# Panics\n\nPanics if `x` is zero.";
        let direct = "pub fn half(x: u32) -> u32 {\n    assert!(x != 0);\n    x / 2\n}\n";
        assert_eq!(check(doc, direct, "half", "doc:1"), Verdict::Satisfied);
        let callee = "pub fn half(x: u32) -> u32 {\n    checked(x)\n}\n";
        assert!(matches!(
            check(doc, callee, "half", "doc:1"),
            Verdict::Refused(_)
        ));
        let neither = "pub fn half(x: u32) -> u32 {\n    x\n}\n";
        assert!(matches!(
            check(doc, neither, "half", "doc:1"),
            Verdict::Violated { law: "panics", .. }
        ));
        // A pure accessor is not a callee that may panic: a false `# Panics`
        // on `at == haystack.len()` is a finding, not a refusal.
        let pure_doc = "# Panics\n\nPanics if `at > haystack.len()`.";
        let pure =
            "pub fn is_end(haystack: &[u8], at: usize) -> bool {\n    at == haystack.len()\n}\n";
        assert!(matches!(
            check(pure_doc, pure, "is_end", "doc:1"),
            Verdict::Violated { law: "panics", .. }
        ));
    }

    #[test]
    fn unsafety_prose_is_not_a_safety_section_and_indexing_is_a_panic_site() {
        let contract = contract_from_doc("A race without the possibility of unsafety: it is fine.");
        assert!(!contract.safety, "{contract:?}");
        let source = "pub fn at(&self, i: usize) -> u8 {\n    self.bytes[i]\n}\n";
        let (facts, _line) = body_facts(source, "at").expect("body");
        assert!(facts.panic_site, "{facts:?}");
    }

    #[test]
    fn a_same_file_callee_resolves_a_documented_panic() {
        let source = "fn checked(x: u32) -> u32 {\n    assert!(x != 0);\n    x\n}\npub fn half(x: u32) -> u32 {\n    checked(x) / 2\n}\n";
        let verdict = check_in_file(
            "# Panics\n\nPanics if `x` is zero.",
            source,
            "half",
            "doc:1",
        );
        assert_eq!(verdict, Verdict::Satisfied);
        // A call to a non-panicking callee is still `Unknown`: the single-file
        // graph cannot see trait dispatch, a macro, or a field's method in
        // another file. Only a leaf body is a violation.
        let pure =
            "fn pure(x: u32) -> u32 {\n    x\n}\npub fn half(x: u32) -> u32 {\n    pure(x)\n}\n";
        assert!(matches!(
            check_in_file("# Panics\n\nPanics if `x` is zero.", pure, "half", "doc:1"),
            Verdict::Violated { law: "panics", .. }
        ));
    }

    #[test]
    fn a_unique_cross_file_callee_and_a_should_panic_witness_resolve() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub fn half(x: u32) -> u32 {\n    checked(x) / 2\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "pub fn checked(x: u32) -> u32 {\n    assert!(x != 0);\n    x\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("c.rs"),
                "#[should_panic]\nfn zero_panics() {\n    crate::half(0);\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        let verdict = workspace.check(
            std::path::Path::new("a.rs"),
            "# Panics\n\nPanics if `x` is zero.",
            "half",
            "doc:1",
        );
        assert_eq!(verdict, Verdict::Satisfied, "{verdict:?}");
    }

    #[test]
    fn a_callback_value_in_the_body_refuses() {
        let files = vec![(
            std::path::PathBuf::from("a.rs"),
            "pub fn sort(&mut self) {\n    stable_sort(self, T::lt);\n}\n".to_string(),
        )];
        let workspace = WorkspaceFacts::build(files);
        let verdict = workspace.check(
            std::path::Path::new("a.rs"),
            "# Panics\n\nThe comparator may panic.",
            "sort",
            "doc:1",
        );
        assert!(matches!(verdict, Verdict::Refused(_)), "{verdict:?}");
    }

    #[test]
    fn an_overloaded_name_needs_every_definition_to_panic() {
        let doc = "# Panics\n\nPanics on overflow.";
        let both = "impl A {\n    fn f(&self) {\n        panic!(\"a\");\n    }\n}\nimpl B {\n    fn f(&self) {\n        panic!(\"b\");\n    }\n}\npub fn g(&self) {\n    self.f();\n}\n";
        let files = vec![(std::path::PathBuf::from("a.rs"), both.to_string())];
        let workspace = WorkspaceFacts::build(files);
        assert_eq!(
            workspace.check(std::path::Path::new("a.rs"), doc, "g", "doc:1"),
            Verdict::Satisfied
        );
        let mixed = "impl A {\n    fn f(&self) {\n        panic!(\"a\");\n    }\n}\nimpl B {\n    fn f(&self) {}\n}\npub fn g(&self) {\n    self.f();\n}\n";
        let files = vec![(std::path::PathBuf::from("a.rs"), mixed.to_string())];
        let workspace = WorkspaceFacts::build(files);
        assert!(matches!(
            workspace.check(std::path::Path::new("a.rs"), doc, "g", "doc:1"),
            Verdict::Refused(_)
        ));
    }

    #[test]
    fn a_type_alias_resolves_a_field_method() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub struct Heap {\n    data: Buffer,\n}\nimpl Heap {\n    pub fn reserve(&mut self) {\n        self.data.reserve();\n    }\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "pub type Buffer = Inner;\npub struct Inner {\n    cap: usize,\n}\nimpl Inner {\n    pub fn reserve(&mut self) {\n        panic!(\"capacity\");\n    }\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        let verdict = workspace.check(
            std::path::Path::new("a.rs"),
            "# Panics\n\nPanics if capacity overflows.",
            "reserve",
            "doc:1",
        );
        assert_eq!(verdict, Verdict::Satisfied);
    }

    #[test]
    fn the_span_selects_the_documented_overload() {
        let source = "impl A {\n    fn f(&self) {\n        panic!(\"a\");\n    }\n}\nimpl A {\n    fn f(&self) {}\n}\n";
        let files = vec![(std::path::PathBuf::from("a.rs"), source.to_string())];
        let workspace = WorkspaceFacts::build(files);
        let path = std::path::Path::new("a.rs");
        let doc = "# Panics\n\nPanics always.";
        assert_eq!(
            workspace.check(path, doc, "f", "a.rs:2"),
            Verdict::Satisfied
        );
        assert!(matches!(
            workspace.check(path, doc, "f", "a.rs:7"),
            Verdict::Violated { law: "panics", .. }
        ));
    }

    #[test]
    fn a_self_call_never_targets_a_free_function() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub struct S;\nimpl S {\n    pub fn run(&self) {\n        self.missing();\n    }\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "pub fn missing(&self) {\n    panic!(\"free\");\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        assert!(matches!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics.",
                "run",
                "a.rs:3"
            ),
            Verdict::Refused(_)
        ));
    }

    #[test]
    fn an_inherent_method_wins_over_a_trait_method() {
        let source = "pub struct S;\nimpl S {\n    pub fn go(&self) {\n        self.f();\n    }\n}\nimpl S {\n    pub fn f(&self) {\n        panic!(\"inherent\");\n    }\n}\ntrait T {\n    fn f(&self);\n}\nimpl T for S {\n    fn f(&self) {}\n}\n";
        let files = vec![(std::path::PathBuf::from("a.rs"), source.to_string())];
        let workspace = WorkspaceFacts::build(files);
        assert_eq!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics.",
                "go",
                "a.rs:3"
            ),
            Verdict::Satisfied
        );
    }

    #[test]
    fn a_local_name_is_not_a_workspace_function() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub fn run() {\n    let f = |x: u32| x;\n    f(1);\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "pub fn f(x: u32) {\n    panic!(\"free\");\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        assert!(matches!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics.",
                "run",
                "a.rs:1"
            ),
            Verdict::Refused(_)
        ));
    }

    #[test]
    fn a_typed_parameter_and_local_resolve_to_their_type() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub struct S;\nimpl S {\n    pub fn run(&self, buf: Buffer) {\n        buf.reserve();\n        let inner: Buffer = Buffer;\n        inner.reserve();\n    }\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "pub struct Buffer;\nimpl Buffer {\n    pub fn reserve(&self) {\n        panic!(\"capacity\");\n    }\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        assert_eq!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics if capacity overflows.",
                "run",
                "a.rs:2"
            ),
            Verdict::Satisfied
        );
    }

    #[test]
    fn a_local_field_initializer_infers_the_field_type() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub struct S {\n    inner: Inner,\n}\nimpl S {\n    pub fn run(&mut self) {\n        let inner = &mut self.inner;\n        inner.reserve();\n    }\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "pub struct Inner;\nimpl Inner {\n    pub fn reserve(&mut self) {\n        panic!(\"capacity\");\n    }\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        assert_eq!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics if capacity overflows.",
                "run",
                "a.rs:4"
            ),
            Verdict::Satisfied
        );
    }

    #[test]
    fn a_type_term_keeps_arguments_and_rejects_paths() {
        let term = parse_term("Option<&'a Guard>").expect("option");
        assert_eq!(term.name, "Option");
        assert_eq!(term.args[0].name, "Guard");
        assert_eq!(parse_term("&[u8]").expect("slice").name, "slice");
        assert!(parse_term("base::HashMap<K, V>").is_none());
        let result = parse_term("Result<(), Error>").expect("result");
        assert_eq!(result.name, "Result");
        assert_eq!(result.args[0].name, "?");
    }

    #[test]
    fn a_deref_and_an_associated_call_are_terms() {
        let deref = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub struct Wrap<T> {\n    value: T,\n}\nimpl<T> Wrap<T> {\n    pub fn get(&self) -> T {\n        todo!()\n    }\n}\npub struct Guard;\nimpl Guard {\n    pub fn reserve(&self) {\n        panic!(\"capacity\");\n    }\n}\npub fn run(w: &Wrap<Guard>) {\n    (*w).get().reserve();\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(deref);
        assert_eq!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics if capacity overflows.",
                "run",
                "a.rs:15"
            ),
            Verdict::Satisfied
        );
        let associated = vec![(
            std::path::PathBuf::from("a.rs"),
            "pub struct Guard;\nimpl Guard {\n    pub fn new() -> Self {\n        Guard\n    }\n    pub fn reserve(&self) {\n        panic!(\"capacity\");\n    }\n}\npub fn run() {\n    Guard::new().reserve();\n}\n".to_string(),
        )];
        let workspace = WorkspaceFacts::build(associated);
        assert_eq!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics if capacity overflows.",
                "run",
                "a.rs:9"
            ),
            Verdict::Satisfied
        );
    }

    #[test]
    fn a_chained_receiver_uses_the_declared_return_term() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub struct Wrap<T> {\n    value: T,\n}\nimpl<T> Wrap<T> {\n    pub fn get(&self) -> T {\n        todo!()\n    }\n}\npub struct Guard;\nimpl Guard {\n    pub fn reserve(&self) {\n        panic!(\"capacity\");\n    }\n}\npub fn run(w: Wrap<Guard>) {\n    w.get().reserve();\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        assert_eq!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics if capacity overflows.",
                "run",
                "a.rs:15"
            ),
            Verdict::Satisfied
        );
    }

    #[test]
    fn a_tuple_struct_field_has_a_type() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub struct Wrapper(Inner);\nimpl Wrapper {\n    pub fn run(&mut self) {\n        self.0.reserve();\n    }\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "pub struct Inner;\nimpl Inner {\n    pub fn reserve(&mut self) {\n        panic!(\"capacity\");\n    }\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        assert_eq!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics if capacity overflows.",
                "run",
                "a.rs:2"
            ),
            Verdict::Satisfied
        );
    }

    #[test]
    fn a_local_method_resolves_on_the_local_type_only() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub struct S;\nimpl S {\n    pub fn run(string: &str) {\n        string.as_bytes();\n    }\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "impl str {\n    pub fn as_bytes(&self) {}\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("c.rs"),
                "pub struct Decoy;\nimpl Decoy {\n    pub fn as_bytes(&self) {\n        panic!(\"decoy\");\n    }\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        // `str::as_bytes` is quiet; `Decoy::as_bytes` is not evidence.
        assert!(matches!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics.",
                "run",
                "a.rs:2"
            ),
            Verdict::Violated { law: "panics", .. }
        ));
    }

    #[test]
    fn a_slice_receiver_resolves_slice_methods() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub struct S {\n    buf: &'static [u8],\n}\nimpl S {\n    pub fn run(&self) {\n        self.buf.iter();\n    }\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "impl<T> [T] {\n    pub fn iter(&self) {}\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        // The slice method is quiet, so the documented panic is not witnessed.
        assert!(matches!(
            workspace.check(
                std::path::Path::new("a.rs"),
                "# Panics\n\nPanics.",
                "run",
                "a.rs:4"
            ),
            Verdict::Violated { law: "panics", .. }
        ));
    }

    #[test]
    fn the_classifier_maps_each_receiver_to_its_own_candidates() {
        let files = vec![
            (
                std::path::PathBuf::from("a.rs"),
                "pub struct S {\n    inner: Inner,\n}\nimpl S {\n    pub fn run(&self, value: Inner) {\n        self.inner.reserve();\n        value.reserve();\n        value.missing();\n        helper();\n    }\n}\nfn helper() {}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("b.rs"),
                "pub struct Inner;\nimpl Inner {\n    pub fn reserve(&self) {}\n}\n".to_string(),
            ),
            (
                std::path::PathBuf::from("c.rs"),
                "pub struct Decoy;\nimpl Decoy {\n    pub fn reserve(&self) {\n        panic!(\"decoy\");\n    }\n    pub fn missing(&self) {}\n}\n".to_string(),
            ),
        ];
        let workspace = WorkspaceFacts::build(files);
        let entry = &workspace.files[0].functions["run"][0];
        assert_eq!(
            entry.locals["value"],
            Some(LocalKind::Type(TypeTerm::new("Inner")))
        );
        let call = |name: &str, receiver: &Receiver| {
            entry
                .calls
                .iter()
                .find(|call| call.name == name && call.receiver == *receiver)
                .unwrap_or_else(|| panic!("no {name} on {receiver:?}"))
        };
        let owners = |call: &Call| {
            workspace
                .resolve_all(
                    0,
                    entry.impl_type.as_deref(),
                    &entry.locals,
                    &entry.params,
                    call,
                )
                .into_iter()
                .map(|node| node.owner)
                .collect::<Vec<_>>()
        };
        let inner = Receiver::Field("inner".to_string());
        let value = Receiver::Local("value".to_string());
        assert_eq!(
            owners(call("reserve", &inner)),
            vec![Some("Inner".to_string())]
        );
        assert_eq!(
            owners(call("reserve", &value)),
            vec![Some("Inner".to_string())]
        );
        assert!(owners(call("missing", &value)).is_empty());
        assert_eq!(owners(call("helper", &Receiver::Free)), vec![None]);
        assert_eq!(owners(call("reserve", &value)).len(), 1);
    }

    #[test]
    fn one_scanner_separates_items_from_type_positions() {
        let source = "pub fn f() -> impl Iterator<Item = u8> { todo!() }\npub struct S {\n    x: u8,\n}\nimpl S {\n    pub fn g(&self) -> u8 {\n        1\n    }\n}\ntrait T {\n    fn h(&self);\n}\nimpl T for S {\n    fn h(&self) {}\n}\n";
        let items = scan_items(source);
        let impls: Vec<&Item> = items
            .iter()
            .filter(|item| item.kind == ItemKind::Impl)
            .collect();
        assert_eq!(impls.len(), 2, "{items:#?}");
        assert!(
            impls
                .iter()
                .any(|item| item.name == "S" && item.trait_name.is_none())
        );
        assert!(
            impls
                .iter()
                .any(|item| item.name == "S" && item.trait_name.as_deref() == Some("T"))
        );
        assert!(!impls.iter().any(|item| item.name == "Iterator"));
        assert_eq!(
            items
                .iter()
                .filter(|item| item.kind == ItemKind::Fn)
                .count(),
            4
        );
        assert_eq!(
            items
                .iter()
                .filter(|item| item.kind == ItemKind::Struct)
                .count(),
            1
        );
        assert_eq!(
            items
                .iter()
                .filter(|item| item.kind == ItemKind::Trait)
                .count(),
            1
        );
    }

    #[test]
    fn a_doc_example_is_not_a_function() {
        let facts = FileFacts::parse("/// fn ghost() {}\n/// panic!(\"x\");\npub fn real() {}\n");
        assert!(facts.functions.contains_key("real"));
        assert!(!facts.functions.contains_key("ghost"));
        assert!(!facts.functions["real"][0].panic_site);
    }

    #[test]
    fn a_literal_is_not_a_panic_site_and_the_mask_keeps_offsets() {
        let body = "let s = \"panic!()\";\nlet c = '\\n';\n";
        let masked = mask_noncode(body);
        assert_eq!(masked.len(), body.len());
        assert!(!panic_site(&masked));
        assert!(panic_site(&mask_noncode("panic!()")));
    }

    #[test]
    fn strings_and_comments_do_not_break_the_body_scan() {
        let source =
            "pub fn f() {\n    let _ = \"}{\";\n    // }\n    /* } */\n    panic!(\"x\");\n}\n";
        let (facts, _line) = body_facts(source, "f").expect("body");
        assert!(facts.panic_site);
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    const SOURCE: &str = "/// Returns `true` if `hit || energy >= 1.8`.\npub fn cleave(hit: bool, energy: f64) -> bool {\n    let full = hit || energy >= 1.75;\n    full\n}\n";

    #[test]
    fn a_documented_guard_and_a_narrower_body_are_a_finding() {
        let doc = "Returns `true` if `hit || energy >= 1.8`.";
        match check(doc, SOURCE, "cleave", "src.rs") {
            Verdict::Violated {
                law,
                doc_span,
                source_span,
            } => {
                assert_eq!(law, "guard");
                assert!(doc_span.contains("src.rs"), "{doc_span}");
                assert!(source_span.contains("1.75"), "{source_span}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_threshold_spelling_is_not_a_finding() {
        let source = "/// Returns `true` if `energy >= 1.8`.\npub fn cleave(energy: f64) -> bool {\n    let full = energy >= 1.80;\n    full\n}\n";
        assert_eq!(
            check(
                "Returns `true` if `energy >= 1.8`.",
                source,
                "cleave",
                "src.rs"
            ),
            Verdict::Satisfied
        );
    }

    #[test]
    fn a_body_extra_clause_is_missing_from_the_doc() {
        let source = "/// Returns `true` if `hit`.\npub fn cleave(hit: bool, energy: f64) -> bool {\n    let full = hit || energy >= 1.75;\n    full\n}\n";
        match check("Returns `true` if `hit`.", source, "cleave", "src.rs") {
            Verdict::Violated { source_span, .. } => {
                assert!(source_span.contains("the body states"), "{source_span}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_documented_threshold_inside_prose_is_compared() {
        let doc = "Returns `true` if this strike triggered a **Resonance Crit** (striking an already-cracked vein\nor using an overcharged bolt (`energy >= 1.8`) to cleave the crystal).";
        let source = "/// Returns `true` if this strike triggered a **Resonance Crit** (striking an already-cracked vein\n/// or using an overcharged bolt (`energy >= 1.8`) to cleave the crystal).\npub fn cleave(energy: f64) -> bool {\n    let full = energy >= 1.75;\n    full\n}\n";
        match check(doc, source, "cleave", "src.rs") {
            Verdict::Violated {
                law, source_span, ..
            } => {
                assert_eq!(law, "guard");
                assert!(source_span.contains("1.75"), "{source_span}");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_prose_predicate_is_unknown() {
        // A prose condition behind the cue is out of fragment: the
        // predicate parse abstains, so the check refuses at the section
        // gate instead of judging a predicate it cannot read. Scans
        // disengage such docs entirely (`has_judgeable_return_predicate`).
        let source = "/// Returns `true` if the strike is bad.\npub fn cleave(hit: bool) -> bool {\n    hit\n}\n";
        match check(
            "Returns `true` if the strike is bad.",
            source,
            "cleave",
            "src.rs",
        ) {
            Verdict::Refused(_) => {}
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn judgeable_predicate_shapes_are_fenced_or_code_shaped() {
        assert!(has_judgeable_return_predicate(
            "Returns `true` when `energy > 1.0`."
        ));
        assert!(has_judgeable_return_predicate(
            "Returns true when energy > 1.0."
        ));
        assert!(!has_judgeable_return_predicate(
            "Returns true when the complex changed."
        ));
        assert!(!has_judgeable_return_predicate("Returns the changed flag."));
    }
}

#[cfg(test)]
mod condition_organ_tests {
    use super::*;

    #[test]
    fn a_quantified_predicate_matches_its_fieldwise_code() {
        // The organ the C4 matrix isolated: `any elements are NaN` and
        // `x.is_nan() || y.is_nan()` are one condition.
        assert!(condition_agrees(
            "Returns true if any elements are `NaN`.",
            "self.x.is_nan() || self.y.is_nan()"
        ));
        assert!(condition_agrees(
            "Returns true if all elements are finite",
            "self.x.is_finite() && self.y.is_finite()"
        ));
        // A method comparison is the operator it spells.
        assert!(condition_agrees(
            "the absolute difference is less than or equal to `max_abs_diff`",
            "self.sub(rhs).abs().cmple(Self::splat(max_abs_diff)).all()"
        ));
        // A doc with no method, quantifier, or comparison never agrees.
        assert!(!condition_agrees("Returns the plan", "Some(self.plan)"));
        // A different quantifier or a different method does not agree.
        assert!(!condition_agrees(
            "any elements are NaN",
            "self.x.is_finite() && self.y.is_finite()"
        ));
    }

    #[test]
    fn a_prose_return_condition_is_proved_by_the_organ() {
        let source = "/// Returns `true` if any elements are `NaN`.\npub fn any_nan(&self) -> bool {\n    self.x.is_nan() || self.y.is_nan()\n}\n";
        let verdict = check_in_file(
            "Returns `true` if any elements are `NaN`.",
            source,
            "any_nan",
            "f.rs:1",
        );
        assert_eq!(verdict, Verdict::Satisfied);
    }
}
