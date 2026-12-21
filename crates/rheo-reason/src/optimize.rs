//! The optimizer's rewrites over emitted text. A law is stated on the
//! statement sequence, not on a language: a binding immediately returned is
//! the expression, and the name was only a detour.
//!
//! The recognizers here read Rust source (`let`, `for`, a struct literal).
//! That is the Rust optimizer's lexicon; another adapter spells the same law
//! in its own syntax, as `optimize_ts` already does for its own path.
//!
//! Both laws are one algebra: a write is dead when nothing between it and the
//! next write reads the place. That is the prose plan's merge test
//! (`prose_plan::simplify`) with one consumer here and one there.

use crate::block::mentions_word;
use crate::cegis::{Certificate as CegisCertificate, EGraphWitness, Obligation};
use crate::core_ir::CoreIR;
use crate::egraph;

/// The formatter's width (`rustfmt` default). A substitution that overflows it
/// is refused: the rewrite's claim is a smaller sequence, never a longer line.
const MAX_LINE_WIDTH: usize = 100;

/// A rewrite's proof obligation: it must not erase a binding that names a
/// computation. `let x = 1;` is a literal and may be folded away; `let program
/// = parse(&input)?;` is a step the source named, and collapsing it into one
/// 179-character line is not a simplification. Returns the first erased name.
///
/// `declarations` is the adapter's spelling of a binding — `["let ", "const "]`
/// in Rust, the same plus `var ` in TypeScript, and an empty slice for Python's
/// bare `name = value`. The law is one; only the spelling is the adapter's.
pub fn erased_binding(before: &str, after: &str, declarations: &[&str]) -> Option<String> {
    erased_binding_with_locals(before, after, declarations, declarations)
}

/// The same guard, with the declarations that are **locals**: only a local can
/// be replaced by its single value. A `const` in Rust is a named item the
/// sentence carries, so it may not be substituted away; in TypeScript a
/// `const` is an ordinary local and stays in the substitutable set.
pub fn erased_binding_with_locals(
    before: &str,
    after: &str,
    declarations: &[&str],
    locals: &[&str],
) -> Option<String> {
    // The caller's body may begin or end with the brace's newline; the
    // rewrite is trimmed. Both sides read the same lines.
    let mut lines: Vec<&str> = before.trim_matches('\n').lines().collect();
    // A body may end with an indented blank line. It is layout, not a
    // statement: the rewrite's trailing newline is already trimmed, so leaving
    // it in makes the proof fail on a line neither side changed.
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    // Every declaration the rewrite removes, with its one read and its value.
    let mut removals: Vec<(usize, String, Option<String>)> = Vec::new();
    let mut has_step = false;
    let mut invalid: Option<String> = None;
    for (at, line) in lines.iter().enumerate() {
        let line = line.trim();
        let Some((pattern, value)) = declared_binding(line, declarations) else {
            continue;
        };
        let keyword = declared_keyword(line, declarations).unwrap_or_default();
        let name = pattern
            .trim()
            .trim_start_matches("mut ")
            .split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
            .next()
            .unwrap_or("")
            .to_string();
        // A destructuring pattern is several names in one place; one slot's
        // value is not the initializer, so the law cannot prove it.
        if name.is_empty() {
            continue;
        }
        if binding_pattern(pattern).contains(',') {
            return Some(name);
        }
        // Any identifier token in the rewrite counts as a reference -- a
        // field label, an argument, a lone name. The match is by token, not
        // by substring: `owner_lower =` never keeps `lower` alive, and a name
        // inside a quoted span is data, not a use.
        if after.lines().any(|other| mentions(other, &name)) {
            continue;
        }
        // A named item is not a local: a const the sentence carries keeps its
        // name even when a rewrite would substitute its value.
        if !locals.contains(&keyword) {
            return Some(name);
        }
        // The single-read substitution: a binding used exactly once, on the
        // immediately following line, is inlined when the rewrite carries the
        // initializer. The name disappeared because its one use did; the value
        // is evaluated once at the same point in the sequence. A second read,
        // an intervening statement, or an initializer absent from the rewrite
        // is still an erasure.
        let Some(use_line) = lines.get(at + 1) else {
            // The last line has no read of its own; a chain's earlier binding
            // is the better refusal, so record it and let the guard decide.
            if !literal_value(value) {
                has_step = true;
            }
            if invalid.is_none() {
                invalid = Some(name.clone());
            }
            removals.push((at, name, None));
            continue;
        };
        let uses: usize = lines
            .iter()
            .enumerate()
            .filter(|(index, _other)| *index != at)
            .map(|(_, other)| mention_count(other, &name))
            .sum();
        let initializer = value.trim().trim_end_matches(';').trim();
        let deferred = deferred_use(use_line);
        // A literal or an alias (a cast, a field path) computes nothing:
        // removing it is a deletion, or a one-read substitution when the
        // rewrite carries it. The old law skipped such names entirely; when a
        // rewrite also removes a step, the exact splice still accounts for
        // these lines. A non-literal absent name must be the one-read
        // substitution, or it is an erasure.
        let literal = literal_value(value);
        if !literal {
            has_step = true;
        }
        if uses == 1 && mention_count(use_line, &name) == 1 && !deferred {
            removals.push((at, name, Some(initializer.to_string())));
        } else {
            // A chain's later half has no read of its own (the earlier read
            // line is this declaration); keep its index so the chain check
            // names the earlier binding, then refuse the invalid one.
            if !literal && invalid.is_none() {
                invalid = Some(name.clone());
            }
            removals.push((at, name, None));
        }
    }
    // A rewrite whose every absent name is a literal or an alias is the old
    // literal deletion: there is no step to prove.
    if removals.is_empty() || !has_step {
        return None;
    }
    // Two removals are independent when each read survives as its own line.
    // If one removal's read is another removal's declaration, the intermediate
    // step disappears with it: that is a chain, and the source named it.
    if let Some((_, name, _)) = removals
        .iter()
        .find(|(at, _, _)| removals.iter().any(|(next, _, _)| *next == at + 1))
    {
        return Some(name.clone());
    }
    if let Some(name) = invalid {
        return Some(name);
    }
    // The exact splice proves **all** the removals together: every declaration
    // line goes, every read is replaced by its initializer, and no other line
    // changes. A cascade (one removed initializer names another) is
    // substituted to a fixed point, and a rewrite may parenthesise a value; a
    // small mask enumerates those choices.
    let after_lines = squeezed_lines(after);
    let substituted: Vec<(usize, &str, &str)> = removals
        .iter()
        .enumerate()
        .filter_map(|(position, (_, name, value))| {
            value
                .as_deref()
                .map(|value| (position, name.as_str(), value))
        })
        .collect();
    let limit = substituted.len().min(6);
    for mask in 0..(1usize << limit) {
        let chosen: Vec<(&str, String)> = substituted
            .iter()
            .enumerate()
            .map(|(index, (_, name, value))| {
                let paren = index < limit && mask & (1 << index) != 0;
                (
                    *name,
                    if paren {
                        format!("({value})")
                    } else {
                        value.to_string()
                    },
                )
            })
            .collect();
        let mut work: Vec<String> = lines
            .iter()
            .enumerate()
            .filter(|(at, _)| !removals.iter().any(|(remove, _, _)| remove == at))
            .map(|(_, line)| line.to_string())
            .collect();
        // A chain: a removed initializer may name another removed binding.
        for _ in 0..removals.len() {
            let mut changed = false;
            for line in &mut work {
                for (name, value) in &chosen {
                    if let Some(next) = substitute_token(line, name, value)
                        && next != *line
                    {
                        *line = next;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let made: Vec<String> = work.iter().map(|line| squeeze_line(line)).collect();
        if made == after_lines {
            // The splice is exact, so the rewrite is the same sequence. Telos:
            // a substitution that overflows the formatter's width buys a
            // removed line with a line no one would keep. Measured on
            // `docdrift::body_edges`, where inlining `offset` produced a
            // 106-character index; the law's job is a smaller program, not a
            // longer line.
            if let Some(wide) = made
                .iter()
                .find(|line| line.chars().count() > MAX_LINE_WIDTH)
            {
                let culprit = chosen
                    .iter()
                    .find(|(_, value)| wide.contains(value.as_str()))
                    .map(|(name, _)| (*name).to_string());
                return culprit.or_else(|| removals.first().map(|(_, name, _)| name.clone()));
            }
            return None;
        }
    }
    // A removal the splice does not account for is an erasure; name the first
    // one, in source order.
    removals.first().map(|(_, name, _)| name.clone())
}

/// A rewrite's lines, without terminators or whitespace-only lines.
fn squeezed_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text.trim_matches('\n').lines().map(squeeze_line).collect();
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines
}

/// A read inside a closure or lambda may run later, so moving the initializer
/// into it would change when the value is evaluated. A single pipe is a
/// closure; a `||` whose operands precede the name is the boolean operator,
/// not a deferred capture. A `||` before the name may run later.
fn deferred_use(use_line: &str) -> bool {
    let single_pipe = use_line.as_bytes().iter().enumerate().any(|(at, ch)| {
        *ch == b'|'
            && use_line.as_bytes().get(at.wrapping_sub(1)) != Some(&b'|')
            && use_line.as_bytes().get(at + 1) != Some(&b'|')
    });
    // A `||` is a no-parameter closure only in a value position: after
    // `=`, `(`, `,`, `{`, `;`, or a `move`/`async` keyword. After an operand
    // (`x || y`, `f() || y`) it is the boolean operator, and the name on
    // either side is a read, not a capture.
    let deferred_pipe = use_line.match_indices("||").any(|(at, _)| {
        let before = use_line[..at].trim_end();
        before.is_empty()
            || before.ends_with(['=', '(', ',', '{', ';', ':', '!', '&', '|', '?'])
            || before.ends_with("move")
            || before.ends_with("async")
    });
    single_pipe
        || deferred_pipe
        || use_line.contains("=>")
        || use_line.contains("lambda ")
        || use_line.contains("function ")
        || use_line.contains("def ")
}
/// A binding whose single use takes a reference (`&name`): substituting a
/// computed initializer there makes a temporary the result may outlive, so the
/// binding keeps its owner. A place initializer (a name or field path) already
/// has the owner its reference needs.
pub fn borrowed_initializer(before: &str, after: &str, declarations: &[&str]) -> Option<String> {
    let lines: Vec<&str> = before.trim_matches('\n').lines().collect();
    for (at, line) in lines.iter().enumerate() {
        let line = line.trim();
        let Some((pattern, value)) = declared_binding(line, declarations) else {
            continue;
        };
        let name = pattern
            .trim()
            .trim_start_matches("mut ")
            .split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
            .next()
            .unwrap_or("")
            .to_string();
        if name.is_empty() || binding_pattern(pattern).contains(',') {
            continue;
        }
        // A computed value is a temporary; a place is not.
        if !value.contains('(') && !value.contains('?') {
            continue;
        }
        if lines.get(at + 1).is_none() {
            continue;
        }
        let uses: usize = lines
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != at)
            .map(|(_, other)| mention_count(other, &name))
            .sum();
        let kept = after.lines().any(|other| mentions(other, &name));
        if uses == 1
            && !kept
            && lines[at + 1..]
                .iter()
                .any(|line| referenced_token(line, &name))
        {
            return Some(name);
        }
    }
    None
}

/// Whether the line takes a reference to the token `name` (`&name`, `&mut name`).
fn referenced_token(line: &str, name: &str) -> bool {
    // A direct borrow of a computed binding is the same temporary.
    if line.contains(&format!("&{name}")) {
        return true;
    }
    // A conversion method borrows its receiver: `name.as_str()` is a
    // reference into the temporary a substitution would create.
    const CONVERSIONS: [&str; 4] = [".as_str(", ".as_ref(", ".borrow(", ".to_str("];
    for method in CONVERSIONS {
        let mut search = line;
        while let Some(at) = search.find(method) {
            let before = search[..at].trim_end();
            if let Some(prefix) = before.strip_suffix(name)
                && prefix
                    .chars()
                    .next_back()
                    .is_none_or(|ch| !(ch.is_alphanumeric() || ch == '_'))
            {
                return true;
            }
            search = &search[at + method.len()..];
        }
    }
    let chars: Vec<char> = line.chars().collect();
    let mut at = 0usize;
    while at < chars.len() {
        if chars[at] != '&' {
            at += 1;
            continue;
        }
        let mut next = at + 1;
        while next < chars.len() && chars[next].is_whitespace() {
            next += 1;
        }
        // `&mut name` and a plain `&name`.
        let rest: String = chars[next..].iter().take(name.len() + 4).collect();
        let rest = rest.strip_prefix("mut ").unwrap_or(&rest);
        if rest.starts_with(name)
            && rest[name.len()..]
                .chars()
                .next()
                .is_none_or(|ch| !(ch.is_alphanumeric() || ch == '_'))
        {
            return true;
        }
        at = next;
    }
    false
}

/// The declaration keyword the line matched (`let `, `const `, …).
fn declared_keyword<'a>(line: &'a str, declarations: &[&'a str]) -> Option<&'a str> {
    if declarations.is_empty() {
        return Some("");
    }
    declarations.iter().copied().find(|declaration| {
        line.strip_prefix(declaration.trim_end())
            .is_some_and(|rest| rest.starts_with(char::is_whitespace))
    })
}

/// One binding's `(pattern, value)` in the adapter's spelling.
fn declared_binding<'a>(line: &'a str, declarations: &[&str]) -> Option<(&'a str, &'a str)> {
    if declarations.is_empty() {
        // Python: `name = value`, with spaces; a comparison is `==`/`!=`.
        let (name, value) = line.split_once(" = ")?;
        let name = name.trim();
        if name.is_empty()
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ',' | ' '))
        {
            return None;
        }
        return Some((name, value));
    }
    // A keyword is followed by whitespace, however the source spells it
    // (a tab, a non-breaking space): `let\tx` is a binding.
    let rest = declarations.iter().find_map(|declaration| {
        let keyword = declaration.trim_end();
        line.strip_prefix(keyword)
            .filter(|rest| rest.starts_with(char::is_whitespace))
    })?;
    let (pattern, value) = rest.split_once('=')?;
    if value.starts_with(['=', '>']) {
        return None;
    }
    Some((pattern, value))
}

/// The binding pattern before its type annotation. A comma inside a type
/// (`Plugin<[], Root>`, `Map<K, V>`) is not a destructuring slot; a comma in
/// the pattern itself (`(a, b)`, `{ a, b }`) is.
fn binding_pattern(pattern: &str) -> &str {
    let bytes = pattern.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    for (at, byte) in bytes.iter().enumerate() {
        if let Some(close) = quote {
            if *byte == close {
                quote = None;
            }
            continue;
        }
        match byte {
            b'"' | b'\'' => quote = Some(*byte),
            b'(' | b'[' | b'{' | b'<' => depth += 1,
            b')' | b']' | b'}' | b'>' => depth = (depth - 1).max(0),
            b':' if depth == 0 => return &pattern[..at],
            _ => {}
        }
    }
    pattern
}

/// Whether `name` occurs as an identifier token, outside a quoted span.
fn mentions(line: &str, name: &str) -> bool {
    mention_count(line, name) > 0
}

/// Replace the one identifier-token occurrence of `name` with `value`.
fn substitute_token(line: &str, name: &str, value: &str) -> Option<String> {
    let mut out = String::new();
    let mut token = String::new();
    let mut quote: Option<char> = None;
    let mut replaced = false;
    for ch in line.chars() {
        if let Some(close) = quote {
            out.push(ch);
            if ch == close {
                quote = None;
            }
            continue;
        }
        if matches!(ch, '"' | '\'') {
            quote = Some(ch);
            out.push_str(&token);
            token.clear();
            out.push(ch);
            continue;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' {
            token.push(ch);
            continue;
        }
        if token == name && !replaced {
            out.push_str(value);
            replaced = true;
        } else {
            out.push_str(&token);
        }
        token.clear();
        out.push(ch);
    }
    if token == name && !replaced {
        out.push_str(value);
        replaced = true;
    } else {
        out.push_str(&token);
    }
    replaced.then_some(out)
}

/// A line with its whitespace collapsed, so a law's re-spacing is not a
/// different substitution.
fn squeeze_line(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How many times `name` occurs as an identifier token, outside a quoted span
/// and outside a line comment. A name in a comment is data, not a use.
fn mention_count(line: &str, name: &str) -> usize {
    mention_count_with(line, name, &RUST_LINE)
}

fn mention_count_with(line: &str, name: &str, syntax: &LineSyntax) -> usize {
    use crate::line::TokenKind;
    let tokens = crate::line::lex(syntax.language, line);
    let text = |token: &crate::line::Token| &line[token.start..token.end];
    let mut count = 0usize;
    for (at, token) in tokens.iter().enumerate() {
        match token.kind {
            TokenKind::Ident if text(token) == name => {
                let prev = tokens[..at]
                    .iter()
                    .rev()
                    .find(|token| token.kind != TokenKind::Comment);
                let next = tokens[at + 1..]
                    .iter()
                    .find(|token| token.kind != TokenKind::Comment);
                let prev_text = prev.map(text).unwrap_or("");
                let next_text = next.map(text).unwrap_or("");
                // A member (`obj.name`, `#name`, `Type::name`) is not the
                // local; a struct key (`{ name: value }`) is a name, not a
                // read. A shorthand (`Type { name }`) is a read.
                let property = matches!(prev_text, "." | "?." | "#" | "::");
                let key = next_text == ":" && matches!(prev_text, "{" | ",");
                if !property && !key {
                    count += 1;
                }
            }
            TokenKind::Literal if syntax.language == crate::line::Language::Rust => {
                // A formatting macro's first string is code: `{name}` and
                // `{name:?}` read the name; a plain string is data.
                let literal = text(token);
                let needle = format!("{{{name}");
                if let Some(pos) = literal.find(&needle) {
                    let after = literal[pos + needle.len()..].chars().next();
                    if matches!(after, Some('}') | Some(':'))
                        && format_macro_string(&tokens, at, line)
                    {
                        count += 1;
                    }
                }
            }
            _ => {}
        }
    }
    count
}

fn format_macro_string(tokens: &[crate::line::Token], at: usize, line: &str) -> bool {
    use crate::line::TokenKind;
    let text = |token: &crate::line::Token| &line[token.start..token.end];
    let mut previous = tokens[..at]
        .iter()
        .rev()
        .filter(|token| token.kind != TokenKind::Comment);
    let open = previous.next();
    let bang = previous.next();
    open.is_some_and(|token| token.kind == TokenKind::Delim && matches!(text(token), "(" | "["))
        && bang.is_some_and(|token| token.kind == TokenKind::Op && text(token) == "!")
}
/// A value that carries no computation.
fn literal_value(value: &str) -> bool {
    let value = value.trim().trim_end_matches(';').trim();
    if value.is_empty() {
        return true;
    }
    if matches!(value, "true" | "false" | "True" | "False" | "None") {
        return true;
    }
    if value.trim_start_matches(['-', '+']).parse::<f64>().is_ok() {
        return true;
    }
    let first = value.chars().next().unwrap_or(' ');
    if matches!(first, '"' | '\'') {
        return true;
    }
    // A structure the source names once and reads as documentation
    // (`String::new()`, `Vec::new()`, `0.0`) is a default, not a step.
    if matches!(
        value,
        "String::new()" | "Vec::new()" | "None" | "Default::default()"
    ) {
        return true;
    }
    // No call and no `?`: the value computes nothing, whatever its shape
    // (`[0; 4]`, `width`, `self.width`). A call -- `read(path)?` -- is a step.
    if !value.contains('(') && !value.contains('?') {
        return true;
    }
    // A bare name or a field path (`width`, `self.width`) is an alias: inlining
    // it changes nothing but the name. A call is a step.
    value.split('.').all(|part| {
        part.chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            && part
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    })
}

/// `let x = e;` (or `const x = e;`) followed by `return x;` becomes
/// `return e;`, and a whole single-interpolation template takes the value at
/// its one interpolation. Any wider return expression is refused. A name used
/// anywhere else in the body is left alone, so the rewrite cannot drop a use.
/// The adapter's local table decides which declarations may disappear; a named
/// item keeps its name.
pub fn inline_returns(text: &str) -> (String, usize) {
    inline_returns_with_locals(text, ALL_LOCAL_DECLARATIONS)
}

/// The line-level spelling of one language for the shared inline law. The
/// law is the same; the row names how this adapter writes a binding, a
/// return, and a comment. A bare tail expression is a return only where the
/// language says so (Rust), never in TypeScript or Python.
#[derive(Clone, Copy)]
pub struct LineSyntax {
    /// The adapter's token language; the mask and interpolation are tokens.
    pub language: crate::line::Language,
}

pub const RUST_LINE: LineSyntax = LineSyntax {
    language: crate::line::Language::Rust,
};
pub const TS_LINE: LineSyntax = LineSyntax {
    language: crate::line::Language::Ts,
};
pub const PY_LINE: LineSyntax = LineSyntax {
    language: crate::line::Language::Python,
};
/// Go is the fourth-language seam test, not a wired adapter: `x := v` is a
/// fresh local, `x = v` is a reassignment.
pub const GO_LINE: LineSyntax = LineSyntax {
    language: crate::line::Language::Go,
};

/// The same law over an adapter's local declarations only. The Rust row is the
/// default for the line law's original callers; a TypeScript or Python caller
/// names its row explicitly.
pub fn inline_returns_with_locals(text: &str, locals: &[&str]) -> (String, usize) {
    inline_returns_with_syntax(text, locals, &RUST_LINE)
}

pub fn inline_returns_with_syntax(
    text: &str,
    locals: &[&str],
    syntax: &LineSyntax,
) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut inlined = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        let line = lines[at];
        // The line's own leading whitespace: a tab-indented file keeps its
        // tabs, and rebuilding the indent as spaces would miss every binding.
        let indent = &line[..line.len() - line.trim_start().len()];
        if let Some(b) = local_binding_with(line, locals, syntax)
            && let Some(next) = lines.get(at + 1)
            // A comment is content: moving a binding line would move or drop
            // it, so a line with a comment token refuses. A `//` inside a
            // literal is data, not a comment.
            && !has_line_comment(line, syntax)
            && !has_line_comment(next, syntax)
            && !uses_elsewhere(&lines, &b.name, at, syntax)
            && form_allows(&lines, at, &b)
        {
            let next = next.trim_end();
            use crate::line::TokenKind;
            let tokens = crate::line::lex(syntax.language, next);
            // Two shapes only: the return is exactly the name, or the whole
            // expression is one template whose only interpolation is the name.
            // A wider expression can reorder a call, short-circuit it, defer
            // it, or rewrite a store target; it is not this law.
            let explicit = tokens
                .iter()
                .find(|token| token.kind == TokenKind::ReturnKw)
                .and_then(|ret| {
                    let term = tokens
                        .iter()
                        .rev()
                        .find(|token| token.kind == TokenKind::Terminator);
                    let end = term.map(|token| token.start).unwrap_or(next.len());
                    let rest = next[ret.end..end].trim();
                    let terminator = term
                        .map(|token| &next[token.start..token.end])
                        .unwrap_or("");
                    let replaced = if rest == b.name {
                        b.value.clone()
                    } else {
                        substituted_template(rest, &b.name, &b.value, syntax)?
                    };
                    Some((terminator, replaced))
                });
            let tail = syntax.language.implicit_tail() && next == format!("{indent}{}", b.name);
            if let Some((term, replaced)) = explicit {
                out.push(format!("{indent}return {replaced}{term}"));
                inlined += 1;
                at += 2;
                continue;
            }
            if tail {
                out.push(format!("{indent}{}", b.value));
                inlined += 1;
                at += 2;
                continue;
            }
        }
        out.push(line.to_string());
        at += 1;
    }
    (out.join("\n"), inlined)
}

/// The whole return expression is one template literal with exactly one
/// interpolation, and that interpolation is exactly the binding name. The
/// value is substituted inside. A second interpolation, a format spec, a
/// conversion, a debug `=`, or any wider expression is refused: it may run
/// zero or many times, change a rendered spelling, or reorder an effect.
fn substituted_template(
    text: &str,
    name: &str,
    value: &str,
    syntax: &LineSyntax,
) -> Option<String> {
    let text = text.trim();
    // The insert must not change the literal's delimiter or open a second
    // interpolation.
    if value.contains(['{', '}', '"', '\'', '`', '\\']) {
        return None;
    }
    let tokens = crate::line::lex(syntax.language, text);
    let opens: Vec<_> = tokens
        .iter()
        .filter(|token| token.kind == crate::line::TokenKind::InterpOpen)
        .collect();
    let closes: Vec<_> = tokens
        .iter()
        .filter(|token| token.kind == crate::line::TokenKind::InterpClose)
        .collect();
    if opens.len() != 1 || closes.len() != 1 {
        return None;
    }
    if tokens.iter().any(|token| {
        matches!(
            token.kind,
            crate::line::TokenKind::InterpSpec | crate::line::TokenKind::InterpDebug
        )
    }) {
        return None;
    }
    let open = opens[0];
    let close = closes[0];
    if open.start >= close.start {
        return None;
    }
    let inner: Vec<_> = tokens
        .iter()
        .filter(|token| token.start >= open.end && token.end <= close.start)
        .collect();
    if inner.len() != 1
        || inner[0].kind != crate::line::TokenKind::Ident
        || &text[inner[0].start..inner[0].end] != name
    {
        return None;
    }
    // Everything outside the one interpolation is the literal's own text.
    if tokens.iter().any(|token| {
        (token.end <= open.start || token.start >= close.end)
            && !matches!(
                token.kind,
                crate::line::TokenKind::Literal
                    | crate::line::TokenKind::InterpOpen
                    | crate::line::TokenKind::InterpClose
            )
    }) {
        return None;
    }
    let mut out = String::with_capacity(text.len() + value.len());
    out.push_str(&text[..inner[0].start]);
    out.push_str(value);
    out.push_str(&text[inner[0].end..]);
    Some(out)
}

/// `return await value;` → `return value;` outside a `try` block. The function
/// is async, so the caller sees the same result; inside a `try` the await is
/// the rejection route (and it orders `finally`), so it stays. A one-line law:
/// the splice is the source's own text.
pub fn drop_return_await(text: &str) -> (String, usize) {
    // A regex literal is data: a `/^https?:\/\//i` before the `try` must not
    // start a line comment and truncate the protected range.
    let mask = crate::code_source::code_mask_ts(text);
    let ranges = try_ranges(text, &mask);
    let mut out = String::with_capacity(text.len());
    let mut dropped = 0usize;
    let mut offset = 0usize;
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let leading = line.len() - line.trim_start().len();
        let trimmed = &line[leading..];
        let in_try = ranges
            .iter()
            .any(|(start, end)| offset > *start && offset < *end);
        if !in_try
            && let Some(after) = trimmed.strip_prefix("return await ")
            && !after.trim().is_empty()
        {
            out.push_str(&line[..leading]);
            out.push_str("return ");
            out.push_str(after);
            dropped += 1;
        } else {
            out.push_str(line);
        }
        offset += line.len() + 1;
    }
    (out, dropped)
}

/// The byte ranges of `try` statements, brace to brace. A `try` inside a
/// string or comment is data; the mask decides.
fn try_ranges(text: &str, mask: &[bool]) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut ranges = Vec::new();
    let mut at = 0usize;
    while at + 3 <= bytes.len() {
        let starts = mask.get(at).copied().unwrap_or(false)
            && text[at..].starts_with("try")
            && (at == 0 || !(bytes[at - 1] as char).is_alphanumeric() && bytes[at - 1] != b'_')
            && !(bytes
                .get(at + 3)
                .is_some_and(|byte| (*byte as char).is_alphanumeric() || *byte == b'_'));
        if starts {
            let open = text[at + 3..].find('{').map(|found| at + 3 + found);
            if let Some(open) = open
                && let Some(close) = matching_code_brace(text, mask, open)
            {
                ranges.push((at, close));
                at = close + 1;
                continue;
            }
        }
        at += 1;
    }
    ranges
}

fn matching_code_brace(text: &str, mask: &[bool], open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (at, ch) in text.char_indices() {
        if at < open || !mask.get(at).copied().unwrap_or(true) {
            continue;
        }
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// A run of local bindings whose names are each read once on the following
/// `return` line folds into it: a template tail, a call argument, a tuple. A
/// computed value (a call or `?`) is not duplicated; a name read twice or
/// elsewhere keeps its binding. The shape is the same in every adapter; only
/// the terminator differs (ASI or `;`). A named item is not a local: the
/// adapter's table stops the run at it.
pub fn fold_return_locals(text: &str) -> (String, usize) {
    fold_return_locals_with_locals(text, ALL_LOCAL_DECLARATIONS)
}

/// The same law over an adapter's local declarations only.
pub fn fold_return_locals_with_locals(text: &str, locals: &[&str]) -> (String, usize) {
    fold_return_locals_with_syntax(text, locals, &RUST_LINE)
}

/// The same law with the adapter's line row: a bare binding, its comment
/// prefix, and the mask that says whether a read is code. The row is syntax;
/// the fold law is the same.
pub fn fold_return_locals_with_syntax(
    text: &str,
    locals: &[&str],
    syntax: &LineSyntax,
) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut folded = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        let start = at;
        // A comment is content: a commented line is not part of a run the law
        // may move, and the return line must be comment-free too.
        while at < lines.len()
            && local_binding_with(lines[at], locals, syntax).is_some()
            && !has_line_comment(lines[at], syntax)
        {
            at += 1;
        }
        if at > start
            && let Some(ret) = lines.get(at)
            && ret.trim_start().starts_with("return ")
            && !has_line_comment(ret, syntax)
        {
            let mut ret = ret.to_string();
            let mut keep: Vec<usize> = Vec::new();
            let mut folded_here = 0usize;
            for index in start..at {
                let b = local_binding_with(lines[index], locals, syntax).expect("binding");
                let uses: usize = lines
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| *other != index)
                    .map(|(_, line)| mention_count_with(line, &b.name, syntax))
                    .sum();
                let pure = literal_value(&b.value) && !b.value.contains(&b.name);
                if uses == 1
                    && mention_count_with(&ret, &b.name, syntax) == 1
                    && !later_shadows(&lines, index + 1, at, &b.value, locals, syntax)
                    && pure
                    && let Some(replaced) = replace_word_with(&ret, &b.name, &b.value, syntax)
                {
                    ret = replaced;
                    folded_here += 1;
                } else {
                    keep.push(index);
                }
            }
            if folded_here > 0 {
                folded += folded_here;
                for index in keep {
                    out.push(lines[index].to_string());
                }
                out.push(ret);
                // The return line was consumed with the run.
                at += 1;
                continue;
            }
        }
        if at > start {
            for line in &lines[start..at] {
                out.push((*line).to_string());
            }
            continue;
        }
        out.push(lines[at].to_string());
        at += 1;
    }
    (out.join("\n"), folded)
}

/// `let x = value;` immediately followed by a call that reads `x` once
/// becomes the call with the value in its place. The value is evaluated once
/// at the same point; a later read, a self-reference, a mutable borrow, or a
/// write to the name keeps the binding. Only a local may move; a named item is
/// the sentence's, not the call's.
pub fn inline_call_argument(text: &str) -> (String, usize) {
    inline_call_argument_with_locals(text, ALL_LOCAL_DECLARATIONS)
}

/// The same law over an adapter's local declarations only.
pub fn inline_call_argument_with_locals(text: &str, locals: &[&str]) -> (String, usize) {
    inline_call_argument_with_syntax(text, locals, &RUST_LINE)
}

/// The same law with the adapter's line row: a bare binding, its comment
/// prefix, and the mask that says whether a read is code. The row is syntax;
/// the inline law is the same.
pub fn inline_call_argument_with_syntax(
    text: &str,
    locals: &[&str],
    syntax: &LineSyntax,
) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut inlined = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        if let Some(b) = local_binding_with(lines[at], locals, syntax)
            && let Some(next) = lines.get(at + 1)
            && !has_line_comment(lines[at], syntax)
            && !has_line_comment(next, syntax)
            && whole_value(&b.value, syntax)
            && !step_value(&b.value)
            // A computed value behind `&name` is a borrow of a temporary; the
            // block form is the same. This is the E0716 guard at the law, not
            // only at the write gate.
            && !(next.contains(&format!("&{}", b.name))
                && (b.value.contains('(') || b.value.contains('?')))
            && call_reads_once(next, &b.name)
            // A value may not move into a position evaluated zero or many
            // times: a short-circuit, a closure/lambda body, a comprehension
            // or generator, or a conditional arm (§14.6).
            && !argument_is_deferred(next, &b.name, syntax)
            // A value that reads a collection the receiving line consumes
            // (`samples.into_iter()` before `samples.len()`) is a use after
            // move once inlined.
            && !consumes_a_read(next, &b.value, syntax)
            && effect_free_in_call(&b.value, next, &b.name)
            && !reads(&b.value, &b.name)
            && !uses_elsewhere(&lines, &b.name, at, syntax)
            && form_allows(&lines, at, &b)
            && let Some(replaced) = replace_word_with(next, &b.name, &b.value, syntax)
            // Telos: an inlined argument that overflows the formatter's width
            // buys a removed line with a line no one would keep. Measured on
            // `docdrift::body_edges`, where inlining `offset` produced a
            // 106-character index.
            && replaced.chars().count() <= MAX_LINE_WIDTH
        {
            out.push(replaced);
            inlined += 1;
            at += 2;
            continue;
        }
        out.push(lines[at].to_string());
        at += 1;
    }
    (out.join("\n"), inlined)
}

/// A line carries a comment token. The token stream distinguishes a real
/// comment from `//` inside a URL or a regex, and sees `/* … */`; the old
/// substring test did neither (it refused a safe rewrite and accepted a
/// comment it could move).
fn has_line_comment(line: &str, syntax: &LineSyntax) -> bool {
    crate::line::lex(syntax.language, line)
        .iter()
        .any(|token| token.kind == crate::line::TokenKind::Comment)
}

/// The argument that reads `name` is in a deferred or conditional position.
/// The call's arguments are split at top-level commas from the token stream,
/// so a comma inside a literal, a comprehension, or a nested call does not
/// split the list.
fn argument_is_deferred(next: &str, name: &str, syntax: &LineSyntax) -> bool {
    use crate::line::TokenKind;
    let tokens = crate::line::lex(syntax.language, next);
    let text = |token: &crate::line::Token| &next[token.start..token.end];
    // Every call's argument list is checked, not only the first. A line like
    // `times.iter().map(|value| value - t0)` starts with `iter()`, whose
    // argument list is empty; the closure is the `map` argument and would be
    // missed by a first-call-only guard.
    let mut index = 0usize;
    while index < tokens.len() {
        if !(tokens[index].kind == TokenKind::Delim && text(&tokens[index]) == "(") {
            index += 1;
            continue;
        }
        let mut depth = 0i32;
        let mut close = None;
        for (at, token) in tokens.iter().enumerate().skip(index) {
            if token.kind != TokenKind::Delim {
                continue;
            }
            match text(token) {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(at);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(close) = close else {
            return false;
        };
        let mut depth = 0i32;
        let mut start = tokens[index].end;
        for token in &tokens[index + 1..close] {
            if token.kind != TokenKind::Delim {
                continue;
            }
            match text(token) {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth -= 1,
                "," if depth == 0 => {
                    let argument = &next[start..token.start];
                    if mention_count_with(argument, name, syntax) > 0
                        && deferred(argument, name, syntax)
                    {
                        return true;
                    }
                    start = token.end;
                }
                _ => {}
            }
        }
        let argument = &next[start..tokens[close].start];
        if mention_count_with(argument, name, syntax) > 0 && deferred(argument, name, syntax) {
            return true;
        }
        index = close + 1;
    }
    false
}

/// Whether `next` consumes a collection that `value` reads (`samples` read by
/// `samples.len()` and moved by `samples.into_iter()` on the same line).
fn consumes_a_read(next: &str, value: &str, syntax: &LineSyntax) -> bool {
    for (at, _) in next.match_indices(".into_iter()") {
        let receiver: String = next[..at]
            .chars()
            .rev()
            .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '.')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let receiver = receiver.rsplit('.').next().unwrap_or("");
        if !receiver.is_empty() && mention_count_with(value, receiver, syntax) > 0 {
            return true;
        }
    }
    false
}

/// A Rust closure, a Python lambda, a JS arrow, a comprehension/generator, a
/// short-circuit, a conditional arm, or a store target is not evaluated
/// exactly once at the call's own point.
fn deferred(argument: &str, name: &str, syntax: &LineSyntax) -> bool {
    use crate::line::TokenKind;
    let tokens = crate::line::lex(syntax.language, argument);
    let significant: Vec<&crate::line::Token> = tokens
        .iter()
        .filter(|token| token.kind != TokenKind::Comment)
        .collect();
    let text = |token: &crate::line::Token| &argument[token.start..token.end];
    let leading_closure = significant.first().is_some_and(|token| {
        (token.kind == TokenKind::Op && text(token) == "|")
            || (token.kind == TokenKind::Ident
                && text(token) == "move"
                && significant
                    .get(1)
                    .is_some_and(|next| next.kind == TokenKind::Op && text(next) == "|"))
    });
    if leading_closure {
        return true;
    }
    for (at, token) in significant.iter().enumerate() {
        match token.kind {
            TokenKind::Op if matches!(text(token), "=>" | "&&" | "||" | "??") => return true,
            TokenKind::Ident
                if matches!(
                    text(token),
                    "lambda" | "for" | "if" | "yield" | "or" | "and"
                ) =>
            {
                return true;
            }
            TokenKind::Assign | TokenKind::DeclAssign | TokenKind::CompoundAssign
                if significant[..at]
                    .last()
                    .is_some_and(|prev| prev.kind == TokenKind::Ident && text(prev) == name) =>
            {
                return true;
            }
            _ => {}
        }
    }
    let question = significant
        .iter()
        .any(|token| token.kind == TokenKind::Op && text(token) == "?");
    let colon = significant
        .iter()
        .any(|token| token.kind == TokenKind::Delim && text(token) == ":");
    question && colon
}

/// A value that closes every bracket it opens and does not end mid-operator:
/// a split binding is not a value the law may move.
fn whole_value(value: &str, syntax: &LineSyntax) -> bool {
    use crate::line::TokenKind;
    let tokens = crate::line::lex(syntax.language, value);
    let mut depth = 0i32;
    for token in &tokens {
        match token.kind {
            TokenKind::Delim => match &value[token.start..token.end] {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth -= 1;
                    if depth < 0 {
                        return false;
                    }
                }
                _ => {}
            },
            // A `;` inside `[0; 4]` is an array repetition, not a statement
            // end; a top-level one is a split value.
            TokenKind::Terminator if depth == 0 => return false,
            _ => {}
        }
    }
    if depth != 0 {
        return false;
    }
    let Some(last) = tokens
        .iter()
        .rev()
        .find(|token| !matches!(token.kind, TokenKind::Comment | TokenKind::Terminator))
    else {
        return false;
    };
    match last.kind {
        TokenKind::Assign | TokenKind::CompoundAssign | TokenKind::DeclAssign | TokenKind::Op => {
            false
        }
        TokenKind::Delim => matches!(&value[last.start..last.end], ")" | "]" | "}"),
        _ => true,
    }
}

/// A fallible step or a macro expansion is not a value to move: the failure
/// point and the expansion site stay where the source put them.
fn step_value(value: &str) -> bool {
    let value = value.trim();
    value.ends_with('?')
        || value.contains(")?")
        || value.contains("!(")
        || value.contains("![")
        || value.contains("!{")
}

/// The next line is a call statement that reads `name` once, and not as a
/// mutable borrow or a write target.
fn call_reads_once(line: &str, name: &str) -> bool {
    let trimmed = line.trim_start();
    if ["return ", "if ", "while ", "for ", "match ", "loop "]
        .iter()
        .any(|head| trimmed.starts_with(head))
    {
        return false;
    }
    if !trimmed.contains('(') || word_count(trimmed, name) != 1 {
        return false;
    }
    if trimmed.contains(&format!("&mut {name}")) {
        return false;
    }
    !mutates(trimmed, name)
}

/// The occurrence is a mutation target (`i++`, `++i`, `i += 1`), not a read:
/// substituting an expression there would write to it (`(size | 0)--`) or
/// assign to it, which is not a value position.
fn mutates(text: &str, name: &str) -> bool {
    const COMPOUND: &[&str] = &[
        "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<=", ">>=", ">>>=",
    ];
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at + name.len() <= text.len() {
        let Some(found) = text[at..].find(name).map(|found| found + at) else {
            return false;
        };
        let before_ok = found == 0 || !is_word(bytes[found - 1] as char);
        let after_ok =
            found + name.len() == bytes.len() || !is_word(bytes[found + name.len()] as char);
        if before_ok && after_ok {
            let before = text[..found].trim_end();
            let after = text[found + name.len()..].trim_start();
            let postfix = after.starts_with("++") || after.starts_with("--");
            let prefix = before.ends_with("++") || before.ends_with("--");
            // `=` alone is assignment; `==`, `===`, and `=>` are not.
            let assign =
                after.starts_with('=') && !after.starts_with("==") && !after.starts_with("=>");
            let compound = COMPOUND.iter().any(|op| after.starts_with(op));
            if postfix || prefix || assign || compound {
                return true;
            }
        }
        at = found + name.len();
    }
    false
}

/// The constructor spelling an adapter supplies for the sole-field law.
///
/// The law is neutral: a binding read once, by a sole shorthand slot, at the
/// same point, with a value that does not name itself. Rust spells the slot as
/// `Type { field }`; TypeScript spells it as `return { field }`. The adapter
/// supplies only those two surface facts.
pub trait Lexicon {
    /// The slot a line offers for `name`, or `None` when the line is not a
    /// sole shorthand slot for it.
    fn sole_slot(&self, line: &str, name: &str) -> Option<String>;
    /// The line that writes the slot with the value.
    fn build(&self, slot: &str, name: &str, value: &str) -> String;
}

/// `let x = value;` immediately followed by an `if`/`while` condition that
/// reads `x` once becomes the condition with the value in its place. The value
/// is evaluated once at the same point; a later read keeps the binding. Only a
/// local may move; a named item stays in the sentence.
pub fn inline_condition_binding(text: &str) -> (String, usize) {
    inline_condition_binding_with_locals(text, ALL_LOCAL_DECLARATIONS)
}

/// The same law over an adapter's local declarations only.
pub fn inline_condition_binding_with_locals(text: &str, locals: &[&str]) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut inlined = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        if let Some(b) = local_binding(lines[at], locals)
            && let Some(next) = lines.get(at + 1)
            && condition_reads_once(next, &b.name)
            && (effect_free(&b.value)
                || (header_runs_once(next)
                    && no_mutation(&b.value)
                    && same_point_read(next, &b.name)
                    && pure_prior_arguments(next, &b.name)))
            && !reads(&b.value, &b.name)
            && !uses_elsewhere(&lines, &b.name, at, &RUST_LINE)
            && form_allows(&lines, at, &b)
            && let Some(replaced) = replace_word(next, &b.name, &b.value)
        {
            out.push(replaced);
            inlined += 1;
            at += 2;
            continue;
        }
        out.push(lines[at].to_string());
        at += 1;
    }
    (out.join("\n"), inlined)
}

/// Whether the line is an `if`/`while` condition that names `name` exactly once.
fn condition_reads_once(line: &str, name: &str) -> bool {
    let trimmed = line.trim_start();
    let header = trimmed.starts_with("if ")
        || trimmed.starts_with("while ")
        // A `for … of` iterable is evaluated once, before the first trip; a
        // C-style `for` condition is evaluated every trip and is not a header.
        || (trimmed.starts_with("for ") && trimmed.contains(" of "));
    header && word_count(trimmed, name) == 1 && !mutates(trimmed, name)
}

/// A `while` header is evaluated every trip, so a call-bearing value may not
/// move into it: its effects would repeat. An `if` or `for … of` header runs
/// once, at the binding's point. A pure value is safe in either.
fn header_runs_once(line: &str) -> bool {
    !line.trim_start().starts_with("while ")
}

/// The read is evaluated once, at the binding's original point: a header runs
/// before its body. A read behind `&&`, `||`, `??`, a ternary, or an arrow is
/// lazy or deferred and keeps the binding.
fn same_point_read(line: &str, name: &str) -> bool {
    let bytes = line.as_bytes();
    let mut at = 0usize;
    while at + name.len() <= line.len() {
        let Some(found) = line[at..].find(name).map(|found| found + at) else {
            return false;
        };
        let before_ok = found == 0 || !is_word(bytes[found - 1] as char);
        let after_ok =
            found + name.len() == bytes.len() || !is_word(bytes[found + name.len()] as char);
        let property = found > 0 && matches!(bytes[found - 1], b'.' | b'#');
        if before_ok && after_ok && !property {
            let prefix = &line[..found];
            return !["&&", "||", "??", "=>", " ? "]
                .iter()
                .any(|operator| prefix.contains(operator));
        }
        at = found + name.len();
    }
    false
}

/// Every argument before the read is a name or literal: moving a call-bearing
/// value into an earlier argument keeps the evaluation order. A call or a
/// comparison before the read could observe the move.
fn pure_prior_arguments(line: &str, name: &str) -> bool {
    let Some(found) = line.find(name) else {
        return false;
    };
    // The innermost open call parentheses; its text before the read must hold
    // no completed call and no assignment, or moving the value reorders them.
    let mut open: Vec<usize> = Vec::new();
    for (at, ch) in line[..found].char_indices() {
        match ch {
            '(' => open.push(at),
            ')' => {
                open.pop();
            }
            _ => {}
        }
    }
    let Some(&call_open) = open.last() else {
        return false;
    };
    let prior = line[call_open + 1..found].trim();
    !prior.contains(['(', ')', '='])
}

/// Count a name as a whole word.
fn word_count(text: &str, name: &str) -> usize {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .filter(|word| *word == name)
        .count()
}

/// Replace the one eligible identifier token `name` with `value`. A property
/// (`obj.name`, `#name`, `Type::name`), an object key or shorthand, a string,
/// a comment, or a Rust format literal is not a read; a plain template/f-string
/// interpolation is. A format spec or debug spelling changes the rendered
/// text, so it refuses. A value that is not a primary expression is
/// parenthesized where a tighter operator or member access would rebind it.
fn replace_word(text: &str, name: &str, value: &str) -> Option<String> {
    replace_word_with(text, name, value, &RUST_LINE)
}

fn replace_word_with(text: &str, name: &str, value: &str, syntax: &LineSyntax) -> Option<String> {
    use crate::line::TokenKind;
    let tokens = crate::line::lex(syntax.language, text);
    let mut brace_depth = 0i32;
    let mut found: Option<(usize, usize)> = None;
    for (at, token) in tokens.iter().enumerate() {
        let token_text = &text[token.start..token.end];
        if token.kind == TokenKind::Delim {
            match token_text {
                "{" => {
                    brace_depth += 1;
                    continue;
                }
                "}" => {
                    brace_depth -= 1;
                    continue;
                }
                _ => {}
            }
        }
        if token.kind != TokenKind::Ident || token_text != name {
            continue;
        }
        let prev = tokens[..at]
            .iter()
            .rev()
            .find(|token| token.kind != TokenKind::Comment);
        let next = tokens[at + 1..]
            .iter()
            .find(|token| token.kind != TokenKind::Comment);
        let prev_text = prev
            .map(|token| &text[token.start..token.end])
            .unwrap_or("");
        let next_text = next
            .map(|token| &text[token.start..token.end])
            .unwrap_or("");
        let property = matches!(prev_text, "." | "?." | "#" | "::");
        let key = next_text == ":" && brace_depth > 0;
        let shorthand =
            brace_depth > 0 && matches!(prev_text, "{" | ",") && matches!(next_text, "}" | ",");
        if property || key || shorthand {
            continue;
        }
        // A format spec (`{x:x}`) or debug spelling (`{x=}`) is content; the
        // substitution would change the rendered text, so it refuses.
        if next.is_some_and(|token| {
            matches!(token.kind, TokenKind::InterpSpec | TokenKind::InterpDebug)
        }) {
            return None;
        }
        if found.is_some() {
            return None;
        }
        found = Some((token.start, token.end));
    }
    let (start, end) = found?;
    let insert = if text.trim() == name
        || primary(value)
        || whole_condition(text, name)
        || whole_assignment_rhs(text, name, start, value)
        || sole_argument(text, name)
        || argument_position(text, start, name)
    {
        value.to_string()
    } else {
        format!("({value})")
    };
    let mut out = String::with_capacity(text.len() + insert.len());
    out.push_str(&text[..start]);
    out.push_str(&insert);
    out.push_str(&text[end..]);
    Some(out)
}

/// A value that writes nothing: no assignment, mutation, allocation, async,
/// or arrow. Its calls are judged separately by the read's position.
fn no_mutation(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && ![
            " = ", " += ", " -= ", " *= ", " /= ", " %=", "++", "--", "new ", "await ", "yield ",
            "=>",
        ]
        .iter()
        .any(|cue| value.contains(cue))
}

/// A value whose evaluation has no effect: no call, assignment, mutation,
/// allocation, or async/iterator operator. A ternary or comparison of such
/// values is still effect-free; the law may move it within one evaluation.
fn effect_free(value: &str) -> bool {
    let value = value.trim();
    if !no_mutation(value) {
        return false;
    }
    // An identifier immediately before `(` is a call; a grouping `(` is not.
    for (at, ch) in value.char_indices() {
        if ch == '(' {
            let before = value[..at].trim_end();
            if before
                .chars()
                .last()
                .is_some_and(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ')' | ']'))
            {
                return false;
            }
        }
    }
    true
}

/// A value may carry a call when the next call cannot observe a different
/// order: the callee is a path and every other argument is pure. The binding
/// already evaluated the value before the call; inlining keeps that order.
fn effect_free_in_call(value: &str, next: &str, name: &str) -> bool {
    if effect_free(value) {
        return true;
    }
    if [
        " = ", " += ", " -= ", " *= ", " /= ", " %=", "++", "--", "new ", "await ", "yield ", "=>",
    ]
    .iter()
    .any(|cue| value.contains(cue))
    {
        return false;
    }
    let Some(open) = next.find('(') else {
        return false;
    };
    // The call may be the right side of a `let`: `let n = cmp::min(…)`.
    let before = next[..open].trim();
    let callee = before
        .rsplit_once(" = ")
        .map(|(_, rhs)| rhs.trim())
        .unwrap_or(before);
    if callee.is_empty() || callee.contains('(') || callee.contains(' ') {
        return false;
    }
    let Some(close) = paren_close(next, open) else {
        return false;
    };
    // Every *other* argument must be pure: a name, literal, or member chain.
    // A nested call or a grouped expression there would observe a different
    // evaluation order after the inline.
    next[open + 1..close]
        .split(',')
        .filter(|argument| argument.trim() != name)
        .all(|argument| {
            !argument.contains('(')
                && !argument.contains(')')
                && !argument.contains('=')
                && !argument.contains(' ')
                || argument
                    .split_whitespace()
                    .all(|word| !word.contains(['(', ')', '=']))
        })
}

fn paren_close(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (at, ch) in text.char_indices().skip_while(|(at, _)| *at < open) {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether an operator at depth zero binds looser than member access. A
/// quote masks its contents; brackets mask their own levels. A word operator
/// (`or`, `and`, `not`, `in`, `is`, `if`, `else`, `instanceof`) is an
/// operator too: without this, `a or f()` would read as a primary and lose
/// its parentheses before a member access.
fn top_level_operator(value: &str) -> bool {
    const WORDS: &[&str] = &["or", "and", "not", "in", "is", "if", "else", "instanceof"];
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut word = String::new();
    let mut word_depth = 0i32;
    for ch in value.chars() {
        if let Some(open) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == open {
                quote = None;
            }
            continue;
        }
        if ch.is_alphanumeric() || ch == '_' {
            if word.is_empty() {
                word_depth = depth;
            }
            word.push(ch);
            continue;
        }
        if !word.is_empty() {
            if word_depth == 0 && WORDS.contains(&word.as_str()) {
                return true;
            }
            word.clear();
        }
        match ch {
            '"' | '\'' | '`' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '?' | ':' | ',' | '+' | '-' | '*' | '/' | '%' | '<' | '>' | '=' | '!' | '&' | '|'
            | '^'
                if depth == 0 =>
            {
                return true;
            }
            _ => {}
        }
    }
    !word.is_empty() && word_depth == 0 && WORDS.contains(&word.as_str())
}

/// A value that binds tighter than any operator: a name, a member chain, a
/// literal, a call, an index, or a parenthesized group.
fn primary(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() {
        return false;
    }
    // Member access binds tighter than every binary and the ternary, so a
    // value that carries a top-level operator must be parenthesized even when
    // it ends in `)` (`a ? b : f()` is not a primary).
    if top_level_operator(value) {
        return false;
    }
    if value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$' | '.'))
    {
        return true;
    }
    if value.len() >= 2 {
        let first = value.chars().next().unwrap_or(' ');
        let last = value.chars().last().unwrap_or(' ');
        let quoted = (first == '"' && last == '"')
            || (first == '\'' && last == '\'')
            || (first == '`' && last == '`');
        if quoted {
            return true;
        }
        if (first == '(' && last == ')') || (first == '[' && last == ']') {
            return true;
        }
    }
    value.ends_with(')') || value.ends_with(']')
}

/// Whether the occurrence is the condition of an `if`/`while`, whole.
fn whole_condition(text: &str, name: &str) -> bool {
    let trimmed = text.trim();
    let Some(rest) = trimmed
        .strip_prefix("if ")
        .or_else(|| trimmed.strip_prefix("while "))
    else {
        return false;
    };
    let condition = rest.split_once('{').map(|(head, _)| head).unwrap_or(rest);
    condition.trim() == name
}

/// Whether the occurrence sits between a call's `(` or a comma and the next
/// `,` or `)`. The delimiter bounds the expression, so a non-primary value
/// needs no parentheses there (`cmp::min(a - b, c)`).
fn argument_position(text: &str, at: usize, name: &str) -> bool {
    let before = text[..at].trim_end();
    let after = text[at + name.len()..].trim_start();
    let left = before.ends_with('(') || before.ends_with(',');
    let right = after.starts_with(',') || after.starts_with(')');
    left && right
}

/// The occurrence fills an assignment's whole right-hand side
/// (`acc += coeff;`): arithmetic in the value binds tighter than the
/// assignment, so no parentheses are needed — and emitting them is a
/// warning (`-D unused-parens`) in strict crates. A value carrying a
/// ternary, comparison, or assignment of its own still parenthesizes.
fn whole_assignment_rhs(text: &str, name: &str, start: usize, value: &str) -> bool {
    let after = text[start + name.len()..].trim_start();
    if !(after.is_empty() || after.starts_with(';')) {
        return false;
    }
    let before = text[..start].trim_end();
    let assign = ["+=", "-=", "*=", "/=", "%=", "&&=", "||=", "="]
        .iter()
        .any(|op| before.ends_with(op));
    if !assign || before.ends_with("==") || before.ends_with("<=") || before.ends_with(">=") {
        return false;
    }
    let value = value.trim();
    !value.is_empty()
        && !value.contains('?')
        && !value.contains("=>")
        && !value.contains("==")
        && !value.contains("<=")
        && !value.contains(">=")
        && !value.contains("&&")
        && !value.contains("||")
        && no_mutation(value)
}

/// Whether the occurrence is the sole argument of a call.
fn sole_argument(text: &str, name: &str) -> bool {
    let Some(open) = text.find('(') else {
        return false;
    };
    let Some(close) = text.rfind(')') else {
        return false;
    };
    open < close && text[open + 1..close].trim() == name
}

fn is_word(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

/// `let x = value;` immediately followed by a sole shorthand slot for `x`
/// becomes the slot holding `value`. The value is evaluated once, at the same
/// point, and moved into the only slot, so no effect is reordered and no
/// destructor is skipped. A second read, a second slot, or a value that names
/// its own binding keeps the source. Only a local may move; a named item stays.
pub fn inline_sole_field(text: &str, lex: &dyn Lexicon) -> (String, usize) {
    inline_sole_field_with_locals(text, lex, ALL_LOCAL_DECLARATIONS)
}

/// The same law over an adapter's local declarations only.
pub fn inline_sole_field_with_locals(
    text: &str,
    lex: &dyn Lexicon,
    locals: &[&str],
) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut inlined = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        if let Some(b) = local_binding(lines[at], locals)
            && let Some(next) = lines.get(at + 1)
            && let Some(slot) = lex.sole_slot(next, &b.name)
            && !uses_elsewhere(&lines, &b.name, at, &RUST_LINE)
            && !reads(&b.value, &b.name)
            && form_allows(&lines, at, &b)
        {
            let indent = &lines[at][..lines[at].len() - lines[at].trim_start().len()];
            out.push(format!("{indent}{}", lex.build(&slot, &b.name, &b.value)));
            inlined += 1;
            at += 2;
            continue;
        }
        out.push(lines[at].to_string());
        at += 1;
    }
    (out.join("\n"), inlined)
}

/// A binding whose value nothing reads before the name is bound again is dead:
/// the first value never reaches an observer. The dependency test is declared,
/// not guessed — the same test the prose plan's merge uses. A line between the
/// writes that names the binding blocks the drop, and so does any control flow,
/// because the read test is only total over a straight-line run.
///
/// The value must be a literal or a name. `let x = f();` is kept: dropping it
/// would drop the call, and a call has effects the law cannot see.
/// The same law, with the callee classes the adapter declared. A statement
/// that is one discarded call is dead by definition (nobody reads its value);
/// it is removable only when the callee is **pure**. An `Unknown` callee is
/// kept: dropping it could drop a log, a write, or a failure.
pub fn drop_dead_calls(text: &str, classes: &dyn crate::effect::CalleeClass) -> (String, usize) {
    let mut out = Vec::new();
    let mut dropped = 0usize;
    for line in text.lines() {
        if let Some(callee) = discarded_call(line)
            && classes.class(&callee).is_pure()
        {
            dropped += 1;
            continue;
        }
        out.push(line.to_string());
    }
    (out.join("\n"), dropped)
}

/// Collapse a finite numeric-range loop to one trip when the body is one call
/// of a pure or idempotent callee, the call does not read the index, and the
/// trip count is a literal. `repeat(S, n) = repeat(S, 1)` holds only for a
/// body that repeats without a new observation; an observable or fallible body
/// is N observations or N failure opportunities and keeps the loop. A literal
/// zero-trip loop is removed whatever the class: its body never runs.
pub fn collapse_loops(text: &str, classes: &dyn crate::effect::CalleeClass) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut collapsed = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        if let Some((trips, variable)) = range_loop(lines[at])
            && at + 2 < lines.len()
            && lines[at + 2].trim() == "}"
        {
            let body = lines[at + 1].trim();
            let header = &lines[at][..lines[at].len() - lines[at].trim_start().len()];
            if trips == 0 {
                collapsed += 1;
                at += 3;
                continue;
            }
            let single =
                !body.contains(['{', '}']) && body.ends_with(';') && body.matches(';').count() == 1;
            if single
                && !reads_word(body, variable)
                && let Some(callee) = call_callee(body.trim_end_matches(';').trim())
                && {
                    let class = classes.class(&callee);
                    class.is_pure() || class.is_idempotent()
                }
            {
                out.push(format!("{header}{body}"));
                collapsed += 1;
                at += 3;
                continue;
            }
        }
        out.push(lines[at].to_string());
        at += 1;
    }
    (out.join("\n"), collapsed)
}

/// The trip count and index variable of a literal numeric-range header:
/// `for (let i = 0; i < N; i++) {` or `for _ in 0..N {`. A bound that is a
/// name, an expression, or a `..=` is unproven.
fn range_loop(line: &str) -> Option<(usize, &str)> {
    let header = line.trim();
    if let Some(rest) = header
        .strip_prefix("for (")
        .and_then(|rest| rest.strip_suffix(") {"))
    {
        let mut parts = rest.split(';');
        let init = parts.next()?.trim();
        let condition = parts.next()?.trim();
        let step = parts.next()?.trim();
        let (variable, start) = init.split_once(" = ")?;
        let variable = variable.strip_prefix("let ")?.trim();
        if start.trim() != "0" || step != format!("{variable}++") {
            return None;
        }
        let (left, bound) = condition.split_once(" < ")?;
        if left.trim() != variable {
            return None;
        }
        return Some((bound.trim().parse().ok()?, variable));
    }
    if let Some(rest) = header
        .strip_prefix("for ")
        .and_then(|rest| rest.strip_suffix(" {"))
    {
        let (variable, range) = rest.split_once(" in ")?;
        let (start, bound) = range.split_once("..")?;
        if start.trim() != "0" || bound.contains('=') {
            return None;
        }
        return Some((bound.trim().parse().ok()?, variable.trim()));
    }
    None
}

/// Whether `word` occurs as a whole word in `text`.
fn reads_word(text: &str, word: &str) -> bool {
    !word.is_empty()
        && word != "_"
        && text
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .any(|part| part == word)
}

/// Remove a discarded value whose **callee** is pure: `let _ = f();` and
/// Rust's `drop(f());`. The wildcard binding reads nothing, so the value is
/// `Dead` by construction; the value's own destructor is the boundary the
/// textual law cannot see, and the covering test is the oracle.
///
/// `drop(name);` is kept: dropping a named value may run a destructor, which
/// is an effect. An `Unknown` callee is kept for the same reason a call is.
pub fn drop_dead_discards(text: &str, classes: &dyn crate::effect::CalleeClass) -> (String, usize) {
    let mut out = Vec::new();
    let mut dropped = 0usize;
    for line in text.lines() {
        let callee = wildcard_call(line).or_else(|| drop_call(line));
        if callee.is_some_and(|callee| classes.class(&callee).is_pure()) {
            dropped += 1;
            continue;
        }
        out.push(line.to_string());
    }
    (out.join("\n"), dropped)
}

/// `let _ = f(…);` or `const _ = f(…);`: the wildcard reads nothing.
fn wildcard_call(line: &str) -> Option<String> {
    let statement = line.trim().strip_suffix(';')?.trim_end();
    let rest = statement
        .strip_prefix("let ")
        .or_else(|| statement.strip_prefix("const "))?;
    let (lhs, rhs) = rest.split_once('=')?;
    (lhs.trim() == "_").then(|| call_callee(rhs.trim()))?
}

/// `drop(f(…));` with a call inside. `drop(name);` is not this shape.
fn drop_call(line: &str) -> Option<String> {
    let statement = line.trim().strip_suffix(';')?.trim_end();
    let inner = statement.strip_prefix("drop(")?.strip_suffix(')')?;
    call_callee(inner)
}

/// The callee of a whole expression that is one call.
fn call_callee(text: &str) -> Option<String> {
    let text = text.trim();
    if text.starts_with("await ") || text.starts_with("new ") || text.starts_with("return ") {
        return None;
    }
    if !text.ends_with(')') {
        return None;
    }
    let open = text.find('(')?;
    let callee = text[..open].trim();
    if callee.is_empty()
        || callee.contains(' ')
        || callee.contains('!')
        || callee.chars().next().is_some_and(|ch| ch.is_ascii_digit())
    {
        return None;
    }
    let mut depth = 0usize;
    for (at, ch) in text.char_indices().skip_while(|(at, _)| *at < open) {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 && at + 1 != text.len() {
                    return None;
                }
            }
            _ => {}
        }
    }
    Some(callee.to_string())
}

/// The callee of a statement that is exactly one discarded call, if any.
/// A macro, an assignment, a return, an await, a constructor, or a control
/// header is not this shape.
fn discarded_call(line: &str) -> Option<String> {
    let statement = line.trim().strip_suffix(';')?.trim_end();
    if [
        "return ", "await ", "new ", "throw ", "yield ", "if ", "for ", "while ", "switch ",
    ]
    .iter()
    .any(|head| statement.starts_with(head))
    {
        return None;
    }
    if statement.contains('=') {
        return None;
    }
    call_callee(statement)
}

pub fn drop_dead_stores(text: &str) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut dropped = 0usize;
    for (at, line) in lines.iter().enumerate() {
        if let Some((name, _)) = dead_candidate(line)
            && dead(&lines, at, &name)
        {
            dropped += 1;
            continue;
        }
        out.push(line.to_string());
    }
    (out.join("\n"), dropped)
}

/// `let name = value;` on one line, with a value that carries no effect.
fn dead_candidate(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("let ")?;
    let rest = rest.trim_end().strip_suffix(';')?;
    let (name, value) = rest.split_once(" = ")?;
    let name = name.trim();
    // `let _ = value;` is a deliberate discard, not a dead store: dropping it
    // makes the value's binding unused and, for a computation, leaves the work
    // with no reader.
    if name == "_" {
        return None;
    }
    let value = value.trim();
    let named = !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$');
    (named && pure(value)).then(|| (name.to_string(), value.to_string()))
}

/// A value whose evaluation has no effect: a name, a number, a string, a
/// boolean, `null`, `undefined`, or an empty literal.
fn pure(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() {
        return false;
    }
    if value
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$' || ch == '.' || ch == '-')
    {
        return true;
    }
    let quoted = value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')));
    quoted || matches!(value, "[]" | "{}" | "null" | "undefined" | "true" | "false")
}

/// Whether the binding at `at` is written again before anything reads it, with
/// only straight-line statements between the two writes.
fn dead(lines: &[&str], at: usize, name: &str) -> bool {
    for line in &lines[at + 1..] {
        let trimmed = line.trim();
        if dead_candidate(line).is_some_and(|(binding, _)| binding == name) {
            return true;
        }
        if reads(trimmed, name) || !straight_line(trimmed) {
            return false;
        }
    }
    false
}

/// Whether a line is one plain statement: no branch, loop, block, or return.
fn straight_line(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('}')
        && ![
            "if ", "if(", "else", "for ", "for(", "while ", "while(", "switch ", "try ", "do ",
            "return ", "throw ", "{",
        ]
        .iter()
        .any(|cue| text.starts_with(cue))
}

/// Whether `text` names `name` as a whole word.
fn reads(text: &str, name: &str) -> bool {
    crate::code_source::mentions(text, name)
}

/// A parsed binding: a single-line declaration and the form that declares it.
struct Binding {
    name: String,
    value: String,
    /// `let`, `const`, or `var`.
    keyword: &'static str,
    /// The declaration carries a type annotation (`x: T = e`).
    annotation: bool,
}

/// `  let x = e;`, `  const x = e;`, `  var x = e;`, or an annotated
/// declaration (`x: T = e`) with a single-line value.
fn binding(line: &str) -> Option<Binding> {
    binding_with(line, &RUST_LINE)
}

fn binding_with(line: &str, syntax: &LineSyntax) -> Option<Binding> {
    use crate::line::{Language, TokenKind};
    let tokens = crate::line::lex(syntax.language, line);
    let code: Vec<&crate::line::Token> = tokens
        .iter()
        .filter(|token| !matches!(token.kind, TokenKind::Comment))
        .collect();
    // Exactly one write: a second `=` is a chained assignment, a type's
    // associated equality, or a store in the value; none is this binding.
    let mut assign_at = None;
    for (at, token) in code.iter().enumerate() {
        match token.kind {
            TokenKind::Assign | TokenKind::DeclAssign => {
                if assign_at.is_some() {
                    return None;
                }
                assign_at = Some(at);
            }
            TokenKind::CompoundAssign => return None,
            _ => {}
        }
    }
    let at = assign_at?;
    let assignment = code[at];
    // The statement terminator is the line's trailing `;`, not the `;` of an
    // array repetition (`[0; 4]`) or an inner block.
    let value_text = line[assignment.end..].trim_end();
    let value = value_text
        .strip_suffix(';')
        .unwrap_or(value_text)
        .trim()
        .to_string();
    if value.is_empty() {
        return None;
    }
    fn word<'a>(line: &'a str, token: &crate::line::Token) -> &'a str {
        &line[token.start..token.end]
    }

    // Go: `x := v` declares; `x = v` is a reassignment and refuses. The name
    // is the sole token before the declaration assignment.
    if syntax.language == Language::Go {
        if assignment.kind != TokenKind::DeclAssign || at != 1 {
            return None;
        }
        let name = code[0];
        if name.kind != TokenKind::Ident
            || !word(line, name)
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return None;
        }
        return Some(Binding {
            name: word(line, name).to_string(),
            value,
            keyword: "go",
            annotation: false,
        });
    }
    if assignment.kind == TokenKind::DeclAssign {
        return None;
    }

    // A bare `name = value` has no declaration keyword; the caller's locals
    // table decides whether `""` is a local (Python) or a reassignment.
    if code
        .first()
        .is_some_and(|token| token.kind == TokenKind::Ident)
    {
        if at != 1 {
            return None;
        }
        let name = code[0];
        if name.kind != TokenKind::Ident
            || !word(line, name)
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return None;
        }
        return Some(Binding {
            name: word(line, name).to_string(),
            value,
            keyword: "",
            annotation: false,
        });
    }

    // Rust/TypeScript: a declaration keyword, one name, an optional type
    // annotation, then the assignment. A `let mut` or tuple pattern is not a
    // single name this law may substitute.
    let first = *code.first()?;
    if first.kind != TokenKind::DeclKw {
        return None;
    }
    let keyword = match word(line, first) {
        "let" => "let",
        "const" => "const",
        "var" => "var",
        _ => return None,
    };
    let name = *code.get(1)?;
    if name.kind != TokenKind::Ident
        || !word(line, name)
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    let mut annotation = false;
    if at > 2 {
        // The only extra tokens between the name and the assign are one type
        // annotation (`: T`); anything else (`mut`, a pattern) refuses.
        if code[2].kind != TokenKind::Delim || word(line, code[2]) != ":" {
            return None;
        }
        annotation = true;
    }
    Some(Binding {
        name: word(line, name).to_string(),
        value,
        keyword,
        annotation,
    })
}

/// Every declaration the parser spells without an adapter table. The
/// compatibility wrappers use it; the optimizer always passes its adapter's
/// local set, where a Rust `const` is a named item, not a local.
const ALL_LOCAL_DECLARATIONS: &[&str] = &["let", "const", "var"];

/// A binding the adapter counts as a local. A named item (`const`, `static`,
/// `type`, `fn`, `struct`) is not substitutable even when it is read once:
/// the sentence carries its name.
fn local_binding(line: &str, locals: &[&str]) -> Option<Binding> {
    let binding = binding(line)?;
    locals.contains(&binding.keyword).then_some(binding)
}

fn local_binding_with(line: &str, locals: &[&str], syntax: &LineSyntax) -> Option<Binding> {
    let binding = binding_with(line, syntax)?;
    locals.contains(&binding.keyword).then_some(binding)
}

/// A later binding in the same run declares a name the value reads. The value
/// is the earlier binding's, so folding it past the declaration would read the
/// new one: `a = x; x = x + 1; return a + x` is not `return x + x`.
fn later_shadows(
    lines: &[&str],
    from: usize,
    to: usize,
    value: &str,
    locals: &[&str],
    syntax: &LineSyntax,
) -> bool {
    lines[from..to].iter().any(|line| {
        local_binding_with(line, locals, syntax)
            .is_some_and(|later| mention_count_with(value, &later.name, syntax) > 0)
    })
}

/// The declaration form's own obligations. `var` is function-scoped: a read
/// before it is hoisted, so moving the value would change meaning. A type
/// annotation may pin the value's type by inference; dropping it then changes
/// the program. Every other form is the older law's.
fn form_allows(lines: &[&str], at: usize, binding: &Binding) -> bool {
    if binding.keyword == "var" && lines[..at].iter().any(|line| reads(line, &binding.name)) {
        return false;
    }
    !(binding.annotation && annotation_pins(&binding.value))
}

/// A type annotation is a check unless the value's type comes from it: a
/// numeric literal, an empty collection, or a factory whose element type is
/// only in the annotation. Dropping that annotation can change inference.
fn annotation_pins(value: &str) -> bool {
    let value = value.trim();
    value.parse::<f64>().is_ok()
        || value.starts_with("0x")
        || value.starts_with("0b")
        || value.starts_with("0o")
        || matches!(
            value,
            "[]" | "{}"
                | "vec![]"
                | "None"
                | "Default::default()"
                | "Vec::new()"
                | "HashMap::new()"
                | "BTreeMap::new()"
                | "HashSet::new()"
                | "BTreeSet::new()"
        )
        || value.ends_with(".into()")
        // A generic factory takes its target type from the annotation.
        || value.contains(".collect()")
        || value.contains(".parse()")
}

/// Whether the name appears anywhere except the binding line and its return.
fn uses_elsewhere(lines: &[&str], name: &str, skip: usize, syntax: &LineSyntax) -> bool {
    // A name cannot be read before its own binding: an earlier line with the
    // same spelling is a different binding. Scanning from the binding onward
    // also keeps a function header's return type (`{ n: number }`) out of the
    // count.
    //
    // A format macro placeholder is a read even when the macro's `!(` and its
    // literal sit on different lines: the line lexer sees one line, so
    // `println!(\n "{path}"\n)` looked like no use and the inline removed a
    // binding the macro still reads.
    let placeholder = format!("{{{name}");
    let placeholder_colon = format!("{{{name}:");
    lines.iter().enumerate().any(|(at, line)| {
        at > skip
            && at != skip + 1
            && (mention_count_with(line, name, syntax) > 0
                || line.contains(&placeholder)
                || line.contains(&placeholder_colon))
    })
}

/// An accumulator loop is the fold its identity spells. A numeric identity is
/// the operator's (`0` for `+=`, `1` for `*=`) and gives `sum`/`product`; a
/// collection constructor is the identity and its method is the operator
/// (`Vec::new()` + `push`, `String::new()` + `push_str`) and gives `collect`.
/// One monoid per law. The shape is matched on the source lines, so the
/// rewrite is the law's, not the writer's.
pub fn fold_loops(text: &str) -> (String, usize) {
    fold_loops_with(text, fold_certificate)
}

/// The same law with an injected numeric-fold certificate. The no-bypass test
/// passes `|| None`: a numeric fold that cannot be proved must not rewrite.
pub fn fold_loops_with(
    text: &str,
    certify: impl Fn() -> Option<FoldCertificate>,
) -> (String, usize) {
    rewrite_folds(text, &certify)
}

fn rewrite_folds(text: &str, certify: &dyn Fn() -> Option<FoldCertificate>) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut at = 0usize;
    let mut folded = 0usize;
    while at < lines.len() {
        // A guarded accumulation of a computed element is a filter, a map and
        // a reduction: `for x in xs { if c { sum += f(x); } } sum` is
        // `xs.iter().filter(c).map(f).sum()`. The guard and the projection are
        // independent; either may be absent. The collection append is its own
        // identity and refuses the numeric shape.
        if let Some((consumed, line)) = fold_loop(&lines[at..])
            .filter(|_| certify().is_some())
            .or_else(|| append_loop(&lines[at..]))
            .or_else(|| boolean_loop(&lines[at..]))
        {
            out.push(line);
            folded += 1;
            at += consumed;
            continue;
        }
        out.push(lines[at].to_string());
        at += 1;
    }
    (out.join("\n"), folded)
}

/// An accumulator loop is the fold it spells. The step may be guarded and may
/// compute its element: `let mut acc = identity; for x in xs { if c { acc +=
/// f(x); } } acc` is `xs.iter()[.copied()][.filter(c)][.map(f)].sum()`. The
/// operator fixes the identity (`0` for a sum, `1` for a product), and the
/// accumulator must be written only by the step and read only as the tail.
/// Returns the lines consumed and the emitted chain.
/// The operator's identity as the source spells it: `0`, `0.0`, `0usize`,
/// `0.0f32`. A numeric type suffix is a spelling, not a different seed.
fn is_identity(init: &str, identity: &str) -> bool {
    const TYPES: &[&str] = &[
        "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize",
        "f32", "f64",
    ];
    let cut = init
        .find(|ch: char| !(ch.is_ascii_digit() || ch == '.'))
        .unwrap_or(init.len());
    let (mantissa, suffix) = init.split_at(cut);
    (suffix.is_empty() || TYPES.contains(&suffix))
        && mantissa.strip_prefix(identity).is_some_and(|rest| {
            rest.is_empty()
                || rest
                    .strip_prefix('.')
                    .is_some_and(|fraction| fraction.chars().all(|ch| ch == '0'))
        })
}

/// One identifier, which is one binding: a name, not a pattern and not a path.
fn identifier(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// A stable sort followed by `first` is a minimum: `xs.sort_by_key(k);
/// let Some(x) = xs.first().map(f) else …` is `xs.iter().min_by_key(k)`. The
/// sort is not observed after the first when the only later use is a chain
/// that filters on `x`; the stable sort's first minimum equals the first
/// minimum in source order, and the filtered rows keep their relative order.
/// A second use of the collection, an unstable sort, or a missing filter
/// refuses.
pub fn sort_then_first(
    text: &str,
    spell: impl FnMut(&CoreIR) -> Option<String>,
) -> (String, usize) {
    let (text, rewritten, _) = sort_then_first_certified(text, spell);
    (text, rewritten)
}

/// The same law returning the site's proof certificate.
pub fn sort_then_first_certified(
    text: &str,
    spell: impl FnMut(&CoreIR) -> Option<String>,
) -> (String, usize, Option<CegisCertificate>) {
    sort_then_first_with(text, egraph::sort_then_first_site, spell)
}

/// The site's argmin term. The engine builds and proves it; the adapter's
/// injected `spell` owns the source spelling, so the engine names no language.
pub fn sort_then_first_term(collection: &str, key: &str) -> CoreIR {
    egraph::sort_then_first_terms(collection, key).1
}

/// The law with an injected prover and writer. The no-bypass test passes
/// `|_, _, _| None`: a site that cannot prove must not rewrite. A writer that
/// refuses leaves the site unchanged.
pub fn sort_then_first_with(
    text: &str,
    mut prove: impl FnMut(&str, &str, egraph::Guards) -> Option<egraph::Certificate>,
    mut spell: impl FnMut(&CoreIR) -> Option<String>,
) -> (String, usize, Option<CegisCertificate>) {
    let mut certificate_at = None;
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut rewritten = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        let line = lines[at];
        let Some(next) = lines.get(at + 1) else {
            out.push(line.to_string());
            at += 1;
            continue;
        };
        let Some((coll, key)) = parse_sort_key(line) else {
            out.push(line.to_string());
            at += 1;
            continue;
        };
        if line.contains("//") || next.contains("//") {
            out.push(line.to_string());
            at += 1;
            continue;
        }
        let trimmed = next.trim();
        // A `let Some(x) = coll.first() … else` keeps a later filter; an
        // `if let Some(x) = coll.first()` has no later use. Both are the same
        // first-minimum law.
        let (pat, after, filtered) = if let Some(rest) = trimmed.strip_prefix("let Some(") {
            let Some((pat, rest)) = rest.split_once(") = ") else {
                out.push(line.to_string());
                at += 1;
                continue;
            };
            let Some(after) = rest.strip_prefix(&format!("{coll}.first()")) else {
                out.push(line.to_string());
                at += 1;
                continue;
            };
            (pat, after, true)
        } else if let Some(rest) = trimmed.strip_prefix("if let Some(") {
            let Some((pat, rest)) = rest.split_once(") = ") else {
                out.push(line.to_string());
                at += 1;
                continue;
            };
            let Some(after) = rest.strip_prefix(&format!("{coll}.first()")) else {
                out.push(line.to_string());
                at += 1;
                continue;
            };
            (pat, after, false)
        } else {
            out.push(line.to_string());
            at += 1;
            continue;
        };
        if filtered && !after.contains("else") || !filtered && !after.contains('{') {
            out.push(line.to_string());
            at += 1;
            continue;
        }
        let later = &lines[at + 2..];
        let uses = later
            .iter()
            .filter(|other| mentions_word(other, &coll))
            .count();
        // The facts the law observes at this site, not flags: an unobserved
        // order or a second reader refuses the certificate.
        let mut order_unobserved = uses == 0;
        if filtered {
            if uses != 1 {
                out.push(line.to_string());
                at += 1;
                continue;
            }
            let Some(chain_at) = later.iter().position(|other| mentions_word(other, &coll)) else {
                out.push(line.to_string());
                at += 1;
                continue;
            };
            let chain = later[chain_at..]
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
            let sensitive = order_sensitive(&chain);
            if !chain.contains("filter(") || !chain.contains(&format!("== {pat}")) || sensitive {
                out.push(line.to_string());
                at += 1;
                continue;
            }
            order_unobserved = !sensitive;
        } else if uses != 0 {
            out.push(line.to_string());
            at += 1;
            continue;
        }
        // The e-graph proof is load-bearing: the site's own terms must join
        // under the site's obligations, and the extraction chooses the form the
        // writer emits. A disabled prover refuses every site.
        let guards = crate::egraph::Guards {
            stable_sort: !line.contains("unstable"),
            pure_key: pure_key(&key),
            order_unobserved,
            pure_source: true,
        };
        let Some(certificate) = prove(&coll, &key, guards) else {
            out.push(line.to_string());
            at += 1;
            continue;
        };
        // The extraction's operation is the form; the injected writer spells
        // it. Only the argmin realization is this law's target.
        if !certificate.realization.starts_with("\"argmin\"(") {
            out.push(line.to_string());
            at += 1;
            continue;
        }
        let Some(spelled) = spell(&sort_then_first_term(&coll, &key)) else {
            out.push(line.to_string());
            at += 1;
            continue;
        };
        let replaced = next.replace(&format!("{coll}.first()"), &spelled);
        out.push(replaced);
        rewritten += 1;
        certificate_at = Some(CegisCertificate::EGraph(EGraphWitness {
            site: format!("{coll} sort_by {key}"),
            proof_steps: certificate.proof_steps,
            checked: certificate.checked,
            realization: certificate.realization,
            obligations: vec![
                Obligation {
                    name: "stable_sort",
                    proved: guards.stable_sort,
                },
                Obligation {
                    name: "pure_key",
                    proved: guards.pure_key,
                },
                Obligation {
                    name: "order_unobserved",
                    proved: guards.order_unobserved,
                },
            ],
        }));
        at += 2;
    }
    (out.join("\n"), rewritten, certificate_at)
}

/// The obligations a `sort_by(...).first()` site proves, or `None` when the
/// slice is not that site. This captures the text law's own fact set for a
/// caller that will rebuild the site's e-graph terms.
pub fn proven_guards(text: &str) -> Option<egraph::Guards> {
    let mut seen = None;
    // A scan-only writer: this caller reads the guards, not the source.
    let _ = sort_then_first_with(
        text,
        |coll, key, guards| {
            seen = Some(guards);
            egraph::sort_then_first_site(coll, key, guards)
        },
        |_| None,
    );
    seen
}

/// The e-graph site term a `sort_by(...).first()` slice projects to, with the
/// obligations that prove it. The census uses this term instead of the quoted
/// statement `CoreIR`, so the e-graph axiom can fire.
pub fn site_term(text: &str) -> Option<(crate::core_ir::CoreIR, egraph::Guards)> {
    let guards = proven_guards(text)?;
    let (collection, key) = text.lines().find_map(parse_sort_key)?;
    let term = crate::core_ir::CoreIR::app(
        "first",
        vec![crate::core_ir::CoreIR::app(
            "sort_by",
            vec![
                crate::core_ir::CoreIR::place(collection),
                crate::core_ir::CoreIR::lit(key),
            ],
        )],
    );
    Some((term, guards))
}

/// The e-graph proof of one mapped count: the map is pure and the count's
/// source reduces to the bare collection.
fn map_count_guards() -> egraph::Guards {
    egraph::Guards {
        stable_sort: true,
        pure_key: true,
        order_unobserved: true,
        pure_source: true,
    }
}

fn is_pure_map_expr(expr: &str) -> bool {
    if expr.trim().is_empty() || expr.contains([';', '{', '}', '=', '"', '\'']) {
        return false;
    }
    let bytes = expr.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte == b'('
            && index > 0
            && (bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_')
        {
            // An identifier followed by a parenthesis is a call; a call may
            // have effects, so the map is not pure.
            return false;
        }
        if !(byte.is_ascii_alphanumeric()
            || matches!(
                *byte,
                b'_' | b' ' | b'+' | b'-' | b'*' | b'/' | b'%' | b'.' | b'(' | b')'
            ))
        {
            return false;
        }
    }
    true
}

struct MapCountLine<'a> {
    name: &'a str,
    coll: &'a str,
    pattern: &'a str,
    expr: &'a str,
}

fn map_count_scan(line: &str) -> Option<MapCountLine<'_>> {
    let line = line.trim();
    let (name, rest) = line.strip_prefix("let ")?.split_once(" = ")?;
    let (coll, rest) = rest.split_once(".iter().map(|")?;
    let (pattern, rest) = rest.split_once("| ")?;
    let expr = rest.strip_suffix(").count();")?;
    if !identifier(name) || !is_path(coll) || !identifier(pattern) || !is_pure_map_expr(expr) {
        return None;
    }
    Some(MapCountLine {
        name,
        coll,
        pattern,
        expr,
    })
}

fn map_count_term(line: &MapCountLine<'_>) -> crate::core_ir::CoreIR {
    use crate::core_ir::{CoreIR, Fold, Node};
    CoreIR {
        node: Node::Fold(Fold {
            init: Some(Box::new(CoreIR::lit("0"))),
            source: Box::new(CoreIR::app(
                "source",
                vec![
                    CoreIR::place(line.coll),
                    CoreIR::app(
                        "map",
                        vec![
                            CoreIR::place(line.coll),
                            CoreIR::var(line.pattern),
                            CoreIR::lit(line.expr),
                        ],
                    ),
                ],
            )),
            step: "count".to_string(),
            params: vec![CoreIR::var(line.name)],
            guard: None,
        }),
        span: None,
    }
}

fn map_count_bare(line: &MapCountLine<'_>) -> crate::core_ir::CoreIR {
    use crate::core_ir::{CoreIR, Fold, Node};
    CoreIR {
        node: Node::Fold(Fold {
            init: Some(Box::new(CoreIR::lit("0"))),
            source: Box::new(CoreIR::app(
                "source",
                vec![CoreIR::place(line.coll), CoreIR::place(line.coll)],
            )),
            step: "count".to_string(),
            params: vec![CoreIR::var(line.name)],
            guard: None,
        }),
        span: None,
    }
}

/// The count ignores its map: a pure map is a wasted traversal.
/// Returns `true` when `graph.saturate(map_count_guards(), 8) > 0 && graph.verify(mapped, bare).is_ok()`.
pub fn map_count_proved(text: &str) -> bool {
    let Some(line) = map_count_scan(text) else {
        return false;
    };
    let mut graph = egraph::EGraph::new();
    let mapped = graph.add(&map_count_term(&line));
    let bare = graph.add(&map_count_bare(&line));
    graph.saturate(map_count_guards(), 8) > 0 && graph.verify(mapped, bare).is_ok()
}

/// The law's live certificate: the bare count and the mapped count agree over
/// a grid, and a skipped-count mutant is refuted.
#[derive(Debug, Clone, Copy)]
pub struct MapCountCertificate {
    pub cases: usize,
    pub mutants: usize,
}

fn map_count_certificate() -> Option<MapCountCertificate> {
    static CERT: std::sync::OnceLock<Option<MapCountCertificate>> = std::sync::OnceLock::new();
    *CERT.get_or_init(prove_map_count)
}

fn prove_map_count() -> Option<MapCountCertificate> {
    const FIXTURE: &str = "let n = xs.iter().map(|x| x + 1).count();";
    let (_, count) = rewrite_map_count(
        FIXTURE,
        &|| {
            Some(MapCountCertificate {
                cases: 0,
                mutants: 0,
            })
        },
        &map_count_proved,
    );
    if count != 1 {
        return None;
    }
    let reference = "x.iter().map(|x| x + 1).count()";
    let candidate = "x.iter().count()";
    let cases: Vec<String> = vec![
        "&[]".to_string(),
        "&[1]".to_string(),
        "&[0, 1, -1]".to_string(),
        "&[1, 2, 3]".to_string(),
    ];
    let live = crate::text_oracle::judge(
        crate::text_oracle::OracleKind::Rust,
        &crate::text_oracle::Differential {
            reference,
            candidate,
            input: "&[i32]",
            output: "usize",
            cases: &cases,
        },
    );
    let cases_checked = match live {
        crate::text_oracle::Verdict::Live { cases } => cases,
        _ => return None,
    };
    let mutant = crate::text_oracle::judge(
        crate::text_oracle::OracleKind::Rust,
        &crate::text_oracle::Differential {
            reference,
            candidate: "x.iter().skip(1).count()",
            input: "&[i32]",
            output: "usize",
            cases: &cases,
        },
    );
    let mutants = matches!(
        mutant,
        crate::text_oracle::Verdict::UnknownWeakOracle { .. }
    ) as usize;
    (cases_checked > 0 && mutants >= 1).then_some(MapCountCertificate {
        cases: cases_checked,
        mutants,
    })
}

/// Rewrite a mapped count to the bare count. Both the differential certificate
/// and the e-graph proof are required; the emission is one line.
pub fn map_count(text: &str) -> (String, usize) {
    rewrite_map_count(text, &map_count_certificate, &map_count_proved)
}

/// The same law with both gates injected.
pub fn map_count_with(
    text: &str,
    certify: impl Fn() -> Option<MapCountCertificate>,
    prove: impl Fn(&str) -> bool,
) -> (String, usize) {
    rewrite_map_count(text, &certify, &prove)
}

fn rewrite_map_count(
    text: &str,
    certify: &dyn Fn() -> Option<MapCountCertificate>,
    prove: &dyn Fn(&str) -> bool,
) -> (String, usize) {
    let mut out = Vec::new();
    let mut rewritten = 0usize;
    for line in text.lines() {
        let Some(scan) = map_count_scan(line) else {
            out.push(line.to_string());
            continue;
        };
        if certify().is_none() || !prove(line) {
            out.push(line.to_string());
            continue;
        }
        let indent = &line[..line.len() - line.trim_start().len()];
        out.push(format!(
            "{indent}let {} = {}.iter().count();",
            scan.name, scan.coll
        ));
        rewritten += 1;
    }
    (out.join("\n"), rewritten)
}

/// The e-graph site term a two-adjacent-count run projects to: two folds over
/// one collection, paired. The census lowers such a run to a glue `Seq` of
/// quoted `stmt.let` statements, where no fold axiom can fire; this projection
/// makes the pair explicit so the Banana-Split axiom can prove the 2 -> 1
/// traversal.
pub fn fold_pair_site(text: &str) -> Option<(crate::core_ir::CoreIR, egraph::FusionGuards)> {
    let lines: Vec<&str> = text.lines().collect();
    for window in lines.windows(2) {
        let (Some(a), Some(b)) = (count_scan(window[0]), count_scan(window[1])) else {
            continue;
        };
        if a.coll != b.coll || a.param != b.param || a.name == b.name {
            continue;
        }
        let term = crate::core_ir::CoreIR::app("pair", vec![count_fold(&a), count_fold(&b)]);
        return Some((term, fusion_guards()));
    }
    None
}

/// One filtered count as the lowering builds it: `fold(0, source(coll,
/// filter(coll, filter_expr(pred, binder))), "count")`.
fn count_fold(scan: &CountScan<'_>) -> crate::core_ir::CoreIR {
    use crate::core_ir::{CoreIR, Fold, Node};
    CoreIR {
        node: Node::Fold(Fold {
            init: Some(Box::new(CoreIR::lit("0"))),
            source: Box::new(CoreIR::app(
                "source",
                vec![
                    CoreIR::place(scan.coll),
                    CoreIR::app(
                        "filter",
                        vec![
                            CoreIR::place(scan.coll),
                            CoreIR::app(
                                "filter_expr",
                                vec![CoreIR::lit(scan.pred), CoreIR::var(loop_binder(scan.param))],
                            ),
                        ],
                    ),
                ],
            )),
            step: "count".to_string(),
            // The first param is the binding name the writer must reuse. It is
            // data, not a spelling: the term carries it so the writer never
            // invents a name.
            params: vec![CoreIR::var(scan.name)],
            guard: None,
        }),
        span: None,
    }
}

/// The e-graph site term a two-adjacent-mapped-sum run projects to: two sum
/// folds over one collection, paired. A tuple pattern with consistent field
/// names is required, exactly as the text law rewrites it.
pub fn sum_pair_site(text: &str) -> Option<(crate::core_ir::CoreIR, egraph::FusionGuards)> {
    let lines: Vec<&str> = text.lines().collect();
    for window in lines.windows(2) {
        let (Some(a), Some(b)) = (sum_line(window[0]), sum_line(window[1])) else {
            continue;
        };
        if a.coll != b.coll || a.name == b.name || !same_fields(&a, &b) {
            continue;
        }
        let term = crate::core_ir::CoreIR::app("pair", vec![sum_fold(&a), sum_fold(&b)]);
        return Some((term, fusion_guards()));
    }
    None
}

/// The fusion site of a run, whichever step it accumulates. The term is the
/// whole run: a left-nested pair chain, so the chained axiom proves every
/// component, not only the first pair.
pub fn fusion_site(text: &str) -> Option<(crate::core_ir::CoreIR, egraph::FusionGuards)> {
    count_run_site(text).or_else(|| sum_run_site(text))
}

/// A maximal adjacent count run as a left-nested pair chain.
pub fn count_run_site(text: &str) -> Option<(crate::core_ir::CoreIR, egraph::FusionGuards)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut at = 0;
    while at < lines.len() {
        let Some(first) = count_scan(lines[at]) else {
            at += 1;
            continue;
        };
        let mut run = vec![first];
        let mut next = at + 1;
        while next < lines.len() {
            let Some(scan) = count_scan(lines[next]) else {
                break;
            };
            if scan.coll != run[0].coll
                || scan.param != run[0].param
                || run.iter().any(|other| other.name == scan.name)
            {
                break;
            }
            run.push(scan);
            next += 1;
        }
        if run.len() >= 2 {
            let folds = run.iter().map(count_fold).collect();
            return Some((pair_chain(folds), fusion_guards()));
        }
        at = next;
    }
    None
}

/// A maximal adjacent mapped-sum run as a left-nested pair chain. A field-name
/// conflict stops the run, exactly as the text law refuses it.
pub fn sum_run_site(text: &str) -> Option<(crate::core_ir::CoreIR, egraph::FusionGuards)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut at = 0;
    while at < lines.len() {
        let Some(first) = sum_line(lines[at]) else {
            at += 1;
            continue;
        };
        let mut run = vec![first];
        let mut next = at + 1;
        while next < lines.len() {
            let Some(scan) = sum_line(lines[next]) else {
                break;
            };
            if scan.coll != run[0].coll
                || run.iter().any(|other| other.name == scan.name)
                || !same_fields(&run[0], &scan)
            {
                break;
            }
            run.push(scan);
            next += 1;
        }
        if run.len() >= 2 {
            let folds = run.iter().map(sum_fold).collect();
            return Some((pair_chain(folds), fusion_guards()));
        }
        at = next;
    }
    None
}

fn pair_chain(folds: Vec<crate::core_ir::CoreIR>) -> crate::core_ir::CoreIR {
    let mut terms = folds.into_iter();
    let first = terms.next().expect("a chain has two folds");
    let second = terms.next().expect("a chain has two folds");
    let mut term = crate::core_ir::CoreIR::app("pair", vec![first, second]);
    for next in terms {
        term = crate::core_ir::CoreIR::app("pair", vec![term, next]);
    }
    term
}

/// The e-graph proof a run must carry: the pair projects, the fusion axiom
/// fires, and the extraction is the fused form. A run without this
/// proof may not be rewritten, however its text reads.
pub fn fusion_proved(text: &str) -> bool {
    let Some((term, guards)) = fusion_site(text) else {
        return false;
    };
    let mut graph = egraph::EGraph::new();
    let root = graph.add(&term);
    graph.saturate_fusion(guards, 8) > 0
        && graph.extract(root).is_some_and(
            |term| matches!(term.node, crate::core_ir::Node::App { ref op, .. } if op == "fused"),
        )
}

fn fusion_guards() -> egraph::FusionGuards {
    egraph::FusionGuards {
        same_source: true,
        pure_steps: true,
        no_mutation: true,
        order_preserved: true,
    }
}

/// Slot-wise compatible tuple fields: equal, or one side ignores the slot.
fn same_fields(a: &SumLine<'_>, b: &SumLine<'_>) -> bool {
    [(a.f0, b.f0), (a.f1, b.f1)]
        .iter()
        .all(|(left, right)| left == right || *left == "_" || *right == "_")
}

/// One mapped sum as the lowering builds it: `fold(0, source(coll,
/// map(coll, (f0, f1), expr)), "sum")`.
fn sum_fold(sum: &SumLine<'_>) -> crate::core_ir::CoreIR {
    use crate::core_ir::{CoreIR, Fold, Node};
    CoreIR {
        node: Node::Fold(Fold {
            init: Some(Box::new(CoreIR::lit("0"))),
            source: Box::new(CoreIR::app(
                "source",
                vec![
                    CoreIR::place(sum.coll),
                    CoreIR::app(
                        "map",
                        vec![
                            CoreIR::place(sum.coll),
                            CoreIR::var(format!("({}, {})", sum.f0, sum.f1)),
                            CoreIR::lit(sum.expr),
                        ],
                    ),
                ],
            )),
            step: "sum".to_string(),
            params: vec![CoreIR::var(sum.name)],
            guard: None,
        }),
        span: None,
    }
}

/// Render a proved fused count pair from its term: one loop, one counter per
/// component, each predicate evaluated in source order. The binding names ride
/// in the folds' params, so the writer reuses them instead of guessing.
fn emit_fused_counts(term: &crate::core_ir::CoreIR, indent: &str) -> Option<String> {
    use crate::core_ir::{Atom, Node};
    let Node::App { op, args } = &term.node else {
        return None;
    };
    if op != "fused" || args.len() < 3 {
        return None;
    }
    let Node::Atom(Atom::Place(collection)) = &args[0].node else {
        return None;
    };
    let mut counters = Vec::new();
    let mut guards = Vec::new();
    let mut binder = None;
    for component in &args[1..] {
        let Node::Fold(fold) = &component.node else {
            return None;
        };
        if fold.step != "count" {
            return None;
        }
        let Some(Node::Atom(Atom::Var(name))) = fold.params.first().map(|param| &param.node) else {
            return None;
        };
        let Node::App {
            op: source_op,
            args: source,
        } = &fold.source.node
        else {
            return None;
        };
        if source_op != "source" || source.len() != 2 {
            return None;
        }
        if !matches!(&source[0].node, Node::Atom(Atom::Place(place)) if place == collection) {
            return None;
        }
        let Node::App {
            op: filter_op,
            args: filter,
        } = &source[1].node
        else {
            return None;
        };
        if filter_op != "filter" || filter.len() != 2 {
            return None;
        }
        if !matches!(&filter[0].node, Node::Atom(Atom::Place(place)) if place == collection) {
            return None;
        }
        let Node::App {
            op: expr_op,
            args: expr,
        } = &filter[1].node
        else {
            return None;
        };
        if expr_op != "filter_expr" || expr.len() != 2 {
            return None;
        }
        let Node::Atom(Atom::Lit(predicate)) = &expr[0].node else {
            return None;
        };
        let Node::Atom(Atom::Var(step_binder)) = &expr[1].node else {
            return None;
        };
        if let Some(existing) = &binder {
            if existing != step_binder {
                return None;
            }
        } else {
            binder = Some(step_binder.clone());
        }
        counters.push(format!("{indent}let mut {name} = 0usize;"));
        guards.push(format!("{indent}    if {predicate} {{ {name} += 1; }}"));
    }
    let binder = binder?;
    let mut out = counters;
    out.push(format!("{indent}for {binder} in {collection}.iter() {{"));
    out.extend(guards);
    out.push(format!("{indent}}}"));
    Some(out.join("\n"))
}

/// Render a proved fused sum run from its term. Each component's tuple pattern
/// contributes its live fields; a slot filled by two different names refuses.
/// The counters, the merged binder, and the adds come from the term.
fn emit_fused_sums(term: &crate::core_ir::CoreIR, indent: &str) -> Option<String> {
    use crate::core_ir::{Atom, Node};
    let Node::App { op, args } = &term.node else {
        return None;
    };
    if op != "fused" || args.len() < 3 {
        return None;
    }
    let Node::Atom(Atom::Place(collection)) = &args[0].node else {
        return None;
    };
    let mut fields: Option<Vec<String>> = None;
    let mut counters = Vec::new();
    let mut adds = Vec::new();
    for component in &args[1..] {
        let Node::Fold(fold) = &component.node else {
            return None;
        };
        if fold.step != "sum" {
            return None;
        }
        let Some(Node::Atom(Atom::Var(name))) = fold.params.first().map(|param| &param.node) else {
            return None;
        };
        let Node::App {
            op: source_op,
            args: source,
        } = &fold.source.node
        else {
            return None;
        };
        if source_op != "source" || source.len() != 2 {
            return None;
        }
        if !matches!(&source[0].node, Node::Atom(Atom::Place(place)) if place == collection) {
            return None;
        }
        let Node::App {
            op: map_op,
            args: map,
        } = &source[1].node
        else {
            return None;
        };
        if map_op != "map" || map.len() != 3 {
            return None;
        }
        if !matches!(&map[0].node, Node::Atom(Atom::Place(place)) if place == collection) {
            return None;
        }
        let Node::Atom(Atom::Var(pattern)) = &map[1].node else {
            return None;
        };
        let Node::Atom(Atom::Lit(expr)) = &map[2].node else {
            return None;
        };
        let slots: Vec<String> = pattern
            .trim_start_matches('(')
            .trim_end_matches(')')
            .split(',')
            .map(|slot| slot.trim().to_string())
            .collect();
        if slots.len() != 2 {
            return None;
        }
        match &mut fields {
            None => fields = Some(slots),
            Some(existing) => {
                if existing.len() != slots.len() {
                    return None;
                }
                for (slot, incoming) in existing.iter_mut().zip(&slots) {
                    if *slot == "_" {
                        *slot = incoming.clone();
                    } else if incoming != "_" && slot != incoming {
                        return None;
                    }
                }
            }
        }
        counters.push(format!("{indent}let mut {name} = 0.0;"));
        adds.push(format!("{indent}    {name} += {expr};"));
    }
    let fields = fields?;
    let mut out = counters;
    out.push(format!(
        "{indent}for ({}, {}) in {collection}.iter() {{",
        fields[0], fields[1]
    ));
    out.extend(adds);
    out.push(format!("{indent}}}"));
    Some(out.join("\n"))
}

/// The count fusion's live certificate: the law's own emitted body, compiled
/// and compared with the two-pass reference over every pair vector. A law
/// whose output does not compile, disagrees on one case, or lets a seeded
/// mutant live is not this law.
#[derive(Debug, Clone, Copy)]
pub struct CountCertificate {
    pub cases: usize,
    pub mutants: usize,
}

fn count_certificate() -> Option<CountCertificate> {
    static CERT: std::sync::OnceLock<Option<CountCertificate>> = std::sync::OnceLock::new();
    *CERT.get_or_init(prove_counts)
}

fn prove_counts() -> Option<CountCertificate> {
    const SOURCE: &str = "let field = x.iter().filter(|row| row[0] != 0).count();\nlet stale = x.iter().filter(|row| row[1] != 0).count();\nlet edge = x.iter().filter(|row| row[0] == 0 && row[1] != 0).count();";
    let (emitted, count) = rewrite_counts(
        SOURCE,
        &|| {
            Some(CountCertificate {
                cases: 0,
                mutants: 0,
            })
        },
        &fusion_proved,
    );
    if count != 1 {
        return None;
    }
    let candidate = format!("{emitted}\n(field, stale, edge)");
    let reference = "(x.iter().filter(|row| row[0] != 0).count(), x.iter().filter(|row| row[1] != 0).count(), x.iter().filter(|row| row[0] == 0 && row[1] != 0).count())";
    let mut cases = Vec::new();
    for len in 0..=3usize {
        for code in 0..4usize.pow(len as u32) {
            let rows: Vec<String> = (0..len)
                .map(|i| {
                    let pair = (code >> (2 * i)) & 3;
                    format!("[{}, {}]", pair & 1, (pair >> 1) & 1)
                })
                .collect();
            cases.push(format!("&[{}]", rows.join(", ")));
        }
    }
    let live = crate::text_oracle::judge(
        crate::text_oracle::OracleKind::Rust,
        &crate::text_oracle::Differential {
            reference,
            candidate: &candidate,
            input: "&[[i32; 2]]",
            output: "(usize, usize, usize)",
            cases: &cases,
        },
    );
    let cases_checked = match live {
        crate::text_oracle::Verdict::Live { cases } => cases,
        _ => return None,
    };
    let mut mutants = 0usize;
    for mutant in [
        emitted.replace("stale += 1;", "stale += 2;"),
        emitted.replace("row[1] != 0", "row[0] != 0"),
    ] {
        let candidate = format!("{mutant}\n(field, stale, edge)");
        if matches!(
            crate::text_oracle::judge(
                crate::text_oracle::OracleKind::Rust,
                &crate::text_oracle::Differential {
                    reference,
                    candidate: &candidate,
                    input: "&[[i32; 2]]",
                    output: "(usize, usize, usize)",
                    cases: &cases,
                }
            ),
            crate::text_oracle::Verdict::UnknownWeakOracle { .. }
        ) {
            mutants += 1;
        }
    }
    (mutants >= 2).then_some(CountCertificate {
        cases: cases_checked,
        mutants,
    })
}

/// The numeric fold's live certificate: the emitted chain, compiled and
/// compared with the source loop over a grid. A law whose chain does not
/// compile, disagrees on one value, or lets a mutant live is not this law.
#[derive(Debug, Clone, Copy)]
pub struct FoldCertificate {
    pub cases: usize,
    pub mutants: usize,
}

fn fold_certificate() -> Option<FoldCertificate> {
    static CERT: std::sync::OnceLock<Option<FoldCertificate>> = std::sync::OnceLock::new();
    *CERT.get_or_init(prove_fold)
}

fn prove_fold() -> Option<FoldCertificate> {
    const FIXTURE: &str = "let mut sum = 0.0f32;\nfor &v in &x {\n    sum += v * v;\n}\nsum";
    let (emitted, count) = rewrite_folds(FIXTURE, &|| {
        Some(FoldCertificate {
            cases: 0,
            mutants: 0,
        })
    });
    if count != 1 {
        return None;
    }
    let reference = "let mut sum = 0.0f32;\nfor &v in x {\n    sum += v * v;\n}\nsum";
    let cases: Vec<String> = vec![
        "&[]".to_string(),
        "&[1.0]".to_string(),
        "&[-2.0, 3.0]".to_string(),
        "&[0.5, -0.25, 1.5]".to_string(),
        "&[1.0e-3, 2.0, -3.0, 4.0, -0.5]".to_string(),
    ];
    let live = crate::text_oracle::judge(
        crate::text_oracle::OracleKind::Rust,
        &crate::text_oracle::Differential {
            reference,
            candidate: &emitted,
            input: "&[f32]",
            output: "f32",
            cases: &cases,
        },
    );
    let cases_checked = match live {
        crate::text_oracle::Verdict::Live { cases } => cases,
        _ => return None,
    };
    let mut mutants = 0usize;
    for mutant in [
        emitted.replace("v * v", "v"),
        emitted.replace("v * v", "v * v * 2.0"),
    ] {
        if matches!(
            crate::text_oracle::judge(
                crate::text_oracle::OracleKind::Rust,
                &crate::text_oracle::Differential {
                    reference,
                    candidate: &mutant,
                    input: "&[f32]",
                    output: "f32",
                    cases: &cases,
                }
            ),
            crate::text_oracle::Verdict::UnknownWeakOracle { .. }
        ) {
            mutants += 1;
        }
    }
    (mutants >= 2).then_some(FoldCertificate {
        cases: cases_checked,
        mutants,
    })
}

/// The sum-run's live certificate: the emitted loop, compiled and compared
/// with the separate sums over a grid. A law whose loop does not compile,
/// disagrees on one value, or lets a mutant live is not this law.
#[derive(Debug, Clone, Copy)]
pub struct SumCertificate {
    pub cases: usize,
    pub mutants: usize,
}

fn fused_sums_certificate() -> Option<SumCertificate> {
    static CERT: std::sync::OnceLock<Option<SumCertificate>> = std::sync::OnceLock::new();
    *CERT.get_or_init(prove_sums)
}

/// The sum law's own witness width: the compiled case count and the mutants
/// the grid killed. `None` when no oracle is installed, so a feature selection
/// can refuse instead of claiming a vacuous proof.
pub fn sum_evidence() -> Option<(usize, usize)> {
    fused_sums_certificate().map(|cert| (cert.cases, cert.mutants))
}

fn prove_sums() -> Option<SumCertificate> {
    const FIXTURE: &str = "let sf: f64 = x.iter().map(|(f, _)| *f).sum();\nlet sr: f64 = x.iter().map(|(_, r)| *r).sum();\nlet sfr: f64 = x.iter().map(|(f, r)| *f * *r).sum();\nlet srr: f64 = x.iter().map(|(_, r)| *r * *r).sum();\nlet sff: f64 = x.iter().map(|(f, _)| *f * *f).sum();\nlet raw: f64 = x.iter().map(|(f, r)| (f - r).abs()).sum();";
    let (emitted, count) = rewrite_sums(
        FIXTURE,
        &|| {
            Some(SumCertificate {
                cases: 0,
                mutants: 0,
            })
        },
        &fusion_proved,
    );
    if count != 1 {
        return None;
    }
    let candidate = format!("{emitted}\n(sf, sr, sfr, srr, sff, raw)");
    let reference = "(x.iter().map(|(f, _)| *f).sum(), x.iter().map(|(_, r)| *r).sum(), x.iter().map(|(f, r)| *f * *r).sum(), x.iter().map(|(_, r)| *r * *r).sum(), x.iter().map(|(f, _)| *f * *f).sum(), x.iter().map(|(f, r)| (f - r).abs()).sum())";
    let cases: Vec<String> = vec![
        "&[]".to_string(),
        "&[(1.0, 2.0)]".to_string(),
        "&[(-1.5, 0.5), (3.0, -2.0)]".to_string(),
        "&[(0.1, 0.2), (0.3, 0.4), (0.5, 0.6)]".to_string(),
    ];
    let live = crate::text_oracle::judge(
        crate::text_oracle::OracleKind::Rust,
        &crate::text_oracle::Differential {
            reference,
            candidate: &candidate,
            input: "&[(f64, f64)]",
            output: "(f64, f64, f64, f64, f64, f64)",
            cases: &cases,
        },
    );
    let cases_checked = match live {
        crate::text_oracle::Verdict::Live { cases } => cases,
        _ => return None,
    };
    let mut mutants = 0usize;
    for mutant in [
        emitted.replace("sr += *r;", "sr += *f;"),
        emitted.replace("sff += *f * *f;", "sff += *f;"),
    ] {
        let candidate = format!("{mutant}\n(sf, sr, sfr, srr, sff, raw)");
        if matches!(
            crate::text_oracle::judge(
                crate::text_oracle::OracleKind::Rust,
                &crate::text_oracle::Differential {
                    reference,
                    candidate: &candidate,
                    input: "&[(f64, f64)]",
                    output: "(f64, f64, f64, f64, f64, f64)",
                    cases: &cases,
                }
            ),
            crate::text_oracle::Verdict::UnknownWeakOracle { .. }
        ) {
            mutants += 1;
        }
    }
    (mutants >= 2).then_some(SumCertificate {
        cases: cases_checked,
        mutants,
    })
}

/// The rescan's live certificate: the emitted histogram, compiled and compared
/// with the per-class loop over a label grid, on the `(sum, used)` pair.
#[derive(Debug, Clone, Copy)]
pub struct RescanCertificate {
    pub cases: usize,
    pub mutants: usize,
}

fn rescan_certificate() -> Option<RescanCertificate> {
    static CERT: std::sync::OnceLock<Option<RescanCertificate>> = std::sync::OnceLock::new();
    *CERT.get_or_init(prove_rescan)
}

/// The rescan law's own witness width (cases, mutants), or `None` without an
/// oracle. The same accessor shape as `sum_evidence`.
pub fn rescan_evidence() -> Option<(usize, usize)> {
    rescan_certificate().map(|cert| (cert.cases, cert.mutants))
}

fn prove_rescan() -> Option<RescanCertificate> {
    const FIXTURE: &str = "let (a, b, classes) = x;\nlet mut sum = 0.0;\nlet mut used = 0;\nfor class in 0..classes {\n    let intersection = a\n        .iter()\n        .zip(b.iter())\n        .filter(|(a, b)| **a == class && **b == class)\n        .count();\n    let union = a\n        .iter()\n        .zip(b.iter())\n        .filter(|(a, b)| **a == class || **b == class)\n        .count();\n    if union > 0 {\n        sum += intersection as f64 / union as f64;\n        used += 1;\n    }\n}";
    let (emitted, count) = rewrite_rescan(FIXTURE, &|| {
        Some(RescanCertificate {
            cases: 0,
            mutants: 0,
        })
    });
    if count != 1 {
        return None;
    }
    let reference = format!("{FIXTURE}\n(sum, used)");
    let candidate = format!("{emitted}\n(sum, used)");
    let cases: Vec<String> = vec![
        "(&[], &[], 1usize)".to_string(),
        "(&[0usize], &[0usize], 2usize)".to_string(),
        "(&[0, 1, 1], &[0, 0, 1], 3usize)".to_string(),
        "(&[0, 1, 2, 1], &[1, 1, 2, 0], 3usize)".to_string(),
    ];
    let live = crate::text_oracle::judge(
        crate::text_oracle::OracleKind::Rust,
        &crate::text_oracle::Differential {
            reference: &reference,
            candidate: &candidate,
            input: "(&[usize], &[usize], usize)",
            output: "(f64, i32)",
            cases: &cases,
        },
    );
    let cases_checked = match live {
        crate::text_oracle::Verdict::Live { cases } => cases,
        _ => return None,
    };
    let mut mutants = 0usize;
    for mutant in [
        emitted.replacen("*slot += 1;", "*slot += 2;", 1),
        emitted.replace("if right != left {", "if right == left {"),
    ] {
        let candidate = format!("{mutant}\n(sum, used)");
        if matches!(
            crate::text_oracle::judge(
                crate::text_oracle::OracleKind::Rust,
                &crate::text_oracle::Differential {
                    reference: &reference,
                    candidate: &candidate,
                    input: "(&[usize], &[usize], usize)",
                    output: "(f64, i32)",
                    cases: &cases,
                }
            ),
            crate::text_oracle::Verdict::UnknownWeakOracle { .. }
        ) {
            mutants += 1;
        }
    }
    (mutants >= 2).then_some(RescanCertificate {
        cases: cases_checked,
        mutants,
    })
}

/// One key-count histogram, with the compiled cases and mutants that proved it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyHistogramCertificate {
    pub cases: usize,
    pub mutants: usize,
}

fn key_histogram_certificate() -> Option<KeyHistogramCertificate> {
    static CERT: std::sync::OnceLock<Option<KeyHistogramCertificate>> = std::sync::OnceLock::new();
    *CERT.get_or_init(prove_key_histogram)
}

/// A per-key count rescan is one pass into a histogram. The fixture is the
/// same shape the law emits; the compiled differential and two mutants are the
/// proof. A shape that does not read as the law refuses before the oracle.
fn prove_key_histogram() -> Option<KeyHistogramCertificate> {
    const FIXTURE: &str = "let (blades, grades) = x;\nlet mut total = 0usize;\nfor &grade in grades {\n    let actual_count = blades.iter().filter(|b| b.count_ones() as usize == grade).count();\n    total += actual_count;\n}\ntotal";
    let (emitted, count) = rewrite_key_histogram(FIXTURE, &|| {
        Some(KeyHistogramCertificate {
            cases: 0,
            mutants: 0,
        })
    });
    if count != 1 {
        return None;
    }
    let cases: Vec<String> = vec![
        "(&[], &[])".to_string(),
        "(&[0usize], &[0usize])".to_string(),
        "(&[0, 1, 1], &[0, 1, 2])".to_string(),
        "(&[3, 7, 1, 7], &[0, 1, 2, 3])".to_string(),
    ];
    let live = crate::text_oracle::judge(
        crate::text_oracle::OracleKind::Rust,
        &crate::text_oracle::Differential {
            reference: FIXTURE,
            candidate: &emitted,
            input: "(&[usize], &[usize])",
            output: "usize",
            cases: &cases,
        },
    );
    let cases_checked = match live {
        crate::text_oracle::Verdict::Live { cases } => cases,
        _ => return None,
    };
    let mut mutants = 0usize;
    for mutant in [
        emitted.replacen("+= 1;", "+= 2;", 1),
        emitted.replacen(".or_insert(0usize)", ".or_insert(1usize)", 1),
    ] {
        if matches!(
            crate::text_oracle::judge(
                crate::text_oracle::OracleKind::Rust,
                &crate::text_oracle::Differential {
                    reference: FIXTURE,
                    candidate: &mutant,
                    input: "(&[usize], &[usize])",
                    output: "usize",
                    cases: &cases,
                },
            ),
            crate::text_oracle::Verdict::UnknownWeakOracle { .. }
        ) {
            mutants += 1;
        }
    }
    (mutants >= 2).then_some(KeyHistogramCertificate {
        cases: cases_checked,
        mutants,
    })
}

/// A per-key count rescan in one function body: replace
/// `for k in keys { let n = coll.iter().filter(|x| f(x) == k).count(); ... }`
/// with one histogram pass and a lookup per key.
pub fn key_count_histogram(text: &str) -> (String, usize) {
    rewrite_key_histogram(text, &key_histogram_certificate)
}

/// The same law with an injected certificate. The no-bypass test passes
/// `|| None`: a rescan that cannot be proved must not rewrite.
pub fn key_count_histogram_with(
    text: &str,
    certify: impl Fn() -> Option<KeyHistogramCertificate>,
) -> (String, usize) {
    rewrite_key_histogram(text, &certify)
}

fn rewrite_key_histogram(
    text: &str,
    certify: &dyn Fn() -> Option<KeyHistogramCertificate>,
) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut rewritten = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        if let Some((consumed, block)) =
            key_histogram_at(&lines[at..]).filter(|_| certify().is_some())
        {
            out.push(block);
            rewritten += 1;
            at += consumed;
        } else {
            out.push(lines[at].to_string());
            at += 1;
        }
    }
    (out.join("\n"), rewritten)
}

/// One loop whose body counts a filtered collection per key. The loop must be
/// a `for &k in keys` over a path, the count a single `let n = coll.iter()
/// .filter(|x| key == k).count()`, and the key a pure expression of the
/// binder. Anything else refuses by returning `None`.
fn key_histogram_at(window: &[&str]) -> Option<(usize, String)> {
    let first = *window.first()?;
    let indent = &first[..first.len() - first.trim_start().len()];
    let header = first.trim().strip_prefix("for ")?;
    let (pattern, keys) = header.split_once(" in ")?;
    let keys = keys.strip_suffix(" {")?;
    let binding = pattern.strip_prefix('&')?;
    if !identifier(binding) || !is_path(keys) {
        return None;
    }
    let mut depth = 1usize;
    let mut end = None;
    for (index, line) in window.iter().enumerate().skip(1) {
        depth += line.matches('{').count();
        depth -= line.matches('}').count();
        if depth == 0 {
            end = Some(index);
            break;
        }
    }
    let end = end?;
    let mut at = 1usize;
    while at < end {
        if window[at].trim_start().starts_with("let ") {
            let mut last = at;
            let mut statement = String::new();
            while last < end {
                statement.push_str(window[last].trim());
                if window[last].trim_end().ends_with(';') {
                    break;
                }
                last += 1;
            }
            if last < end
                && let Some((name, coll, binder, key)) = parse_key_count(&statement, binding)
            {
                let hist = format!("by_{binding}");
                if window[..=end].iter().any(|line| {
                    line.contains(&format!("{hist}.")) || line.contains(&format!("{hist} "))
                }) {
                    return None;
                }
                let mut block = String::new();
                block.push_str(&format!(
                    "{indent}let mut {hist} = std::collections::BTreeMap::new();\n"
                ));
                block.push_str(&format!("{indent}for &{binder} in {coll}.iter() {{\n"));
                block.push_str(&format!(
                    "{indent}    *{hist}.entry({key}).or_insert(0usize) += 1;\n"
                ));
                block.push_str(&format!("{indent}}}\n"));
                let mut index = 0usize;
                while index <= end {
                    if index == at {
                        block.push_str(&format!(
                            "{indent}    let {name} = {hist}.get(&{binding}).copied().unwrap_or(0);\n"
                        ));
                        index = last + 1;
                        continue;
                    }
                    block.push_str(window[index]);
                    block.push('\n');
                    index += 1;
                }
                return Some((end + 1, block.trim_end_matches('\n').to_string()));
            }
        }
        at += 1;
    }
    None
}

/// The count statement's `(name, collection, binder, key)` when it is the one
/// shape the histogram law owns.
fn parse_key_count(statement: &str, binding: &str) -> Option<(String, String, String, String)> {
    let (name, rest) = statement.strip_prefix("let ")?.split_once(" = ")?;
    let (coll, rest) = rest.split_once(".iter().filter(|")?;
    let (binder, rest) = rest.split_once("| ")?;
    let (condition, rest) = rest.split_once(").count();")?;
    if !rest.is_empty() {
        return None;
    }
    let (key, seen) = condition.rsplit_once(" == ")?;
    if seen.trim() != binding
        || !identifier(name)
        || !is_path(coll)
        || !identifier(binder)
        || !key.contains(binder)
        || !pure_hist_key(key)
    {
        return None;
    }
    Some((
        name.to_string(),
        coll.to_string(),
        binder.to_string(),
        key.to_string(),
    ))
}

/// A key expression is data over the binder: no comparison, call separator,
/// assignment, block, closure, or statement. A method call is admitted (the
/// key itself is pure), unlike a count predicate.
fn pure_hist_key(expr: &str) -> bool {
    !expr.is_empty()
        && !expr.contains("==")
        && !expr.contains(';')
        && !expr.contains('{')
        && !expr.contains('}')
        && !expr.contains('|')
        && !expr.contains(',')
        && !expr.contains('?')
        && expr.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(
                    ch,
                    '_' | '.'
                        | '('
                        | ')'
                        | '['
                        | ']'
                        | ' '
                        | '+'
                        | '-'
                        | '*'
                        | '/'
                        | '%'
                        | '&'
                        | '<'
                        | '>'
                        | '!'
                        | '\''
                        | '"'
                        | ':'
                )
        })
}

/// A later op that observes the removed sort's order.
fn order_sensitive(chain: &str) -> bool {
    [
        "take(", "last(", "dedup(", "windows(", "rev(", "sort(", "sort_by", "nth(", "skip(",
        "step_by(",
    ]
    .iter()
    .any(|method| chain.contains(method))
}

/// The collection and key of a stable `sort_by_key` line. An unstable sort is
/// not this law: its first element is not the first minimum in source order.
fn parse_sort_key(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    let (coll, rest) = trimmed.split_once(".sort_by_key(")?;
    let key = rest.strip_suffix(");")?;
    let coll = coll.trim();
    // A stable sort only; `sort_unstable_by_key` ends before the suffix. The
    // key must be a pure path or a tuple-field path: a call or an operator is
    // evaluated a different number of times by the sort and by `min_by_key`.
    if !identifier(coll) || !pure_key(key.trim()) {
        return None;
    }
    Some((coll.to_string(), key.trim().to_string()))
}

fn pure_key(key: &str) -> bool {
    let Some(rest) = key.strip_prefix('|') else {
        return false;
    };
    let Some((params, body)) = rest.split_once('|') else {
        return false;
    };
    let params = params.trim();
    let body = body.trim();
    let body = body.strip_prefix('&').unwrap_or(body).trim();
    if params.is_empty() || body.is_empty() {
        return false;
    }
    let params_ok = params
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | ',' | '(' | ')' | ' '));
    params_ok && pure_key_body(body)
}

/// A field path (`a.b.c`) or a tuple of field paths, optionally wrapped in
/// `Reverse(...)`. A tuple of pure terms is pure; a call of any other function
/// is not, because the sort evaluates it a different number of times.
fn pure_key_body(body: &str) -> bool {
    let body = body.trim();
    let body = body.strip_prefix('&').unwrap_or(body).trim();
    if let Some(inner) = body
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return inner
            .split(',')
            .filter(|term| !term.trim().is_empty())
            .all(pure_key_term);
    }
    pure_key_term(body)
}

fn pure_key_term(term: &str) -> bool {
    let term = term.trim();
    let term = term.strip_prefix('*').unwrap_or(term).trim();
    let term = term
        .strip_prefix("std::cmp::Reverse(")
        .or_else(|| term.strip_prefix("Reverse("))
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(term);
    !term.is_empty()
        && term
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.'))
}

/// An argmin loop is the index it spells: `let mut best = 0usize; let mut
/// distance = f64::INFINITY; for (index, sample) in xs.iter().enumerate() {
/// let d = key(sample); if d < distance { distance = d; best = index; } }` is
/// `xs.iter().enumerate().map(|(i, x)| (i, key(x))).filter(|(_, d)| *d < INFINITY)
/// .min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())…`.
///
/// The seed is `+INFINITY`, so the loop's domain is exactly `d < +INFINITY`:
/// NaN and an overflowed `+INFINITY` key never win. Filtering that domain is
/// what makes the comparator total; `partial_cmp().unwrap()` is then sound and
/// keeps `-0.0 == +0.0`. The key is evaluated **once per element**, as the
/// source evaluates `d` once, and the map binds the source's own `index` and
/// `sample`, so a free `a`/`b` in the key is never captured. `min_by` keeps the
/// first minimum, which is the source's strict `<`. All-filtered (all-NaN or
/// all-`+INFINITY`) yields `unwrap_or(0)`, the loop's unmoved `best = 0`. The
/// tail (`xs[best]`, `xs.get(best)`) is untouched: `best` is still a `usize`.
pub fn argmin_loop(text: &str) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut rewritten = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        if at + 8 < lines.len()
            && let Some((consumed, line)) = argmin_at(&lines[at..])
        {
            out.push(line);
            rewritten += 1;
            at += consumed;
            continue;
        }
        out.push(lines[at].to_string());
        at += 1;
    }
    (out.join("\n"), rewritten)
}

fn argmin_at(window: &[&str]) -> Option<(usize, String)> {
    let init = window.first()?.trim();
    let best = init.strip_prefix("let mut ")?.strip_suffix(" = 0usize;")?;
    let seed = window.get(1)?.trim();
    let accum = seed
        .strip_prefix("let mut ")?
        .strip_suffix(" = f64::INFINITY;")?;
    if accum.is_empty() {
        return None;
    }
    let for_line = window.get(2)?.trim().strip_prefix("for ")?;
    let (pattern, iter) = for_line.split_once(" in ")?;
    let iter = iter.strip_suffix(".enumerate() {")?;
    let pattern = pattern.trim().strip_prefix('(')?.strip_suffix(')')?;
    let (index, sample) = pattern.split_once(',')?;
    let (index, sample) = (index.trim(), sample.trim());
    if !identifier(index) || !identifier(sample) || iter.is_empty() {
        return None;
    }
    let key_line = window.get(3)?.trim().strip_prefix("let ")?;
    let (distance, key) = key_line.split_once(" = ")?;
    let key = key.strip_suffix(';')?.trim();
    let distance = distance.trim();
    if window.get(4)?.trim() != format!("if {distance} < {accum} {{") {
        return None;
    }
    if window.get(5)?.trim() != format!("{accum} = {distance};")
        || window.get(6)?.trim() != format!("best = {index};")
        || window.get(7)?.trim() != "}"
        || window.get(8)?.trim() != "}"
        || key.is_empty()
    {
        return None;
    }
    // The rewrite removes the `distance` binding and drops `mut` from `best`.
    // A later read of `distance` or a later write to `best` would change the
    // body, so both refuse.
    let rest = &window[9..];
    if rest.iter().any(|line| mentions_word(line, accum))
        || rest.iter().any(|line| assigns_word(line, best))
    {
        return None;
    }
    // The key is evaluated once, in the map, so a side effect keeps its count
    // and order; an assignment or borrow in the key would still escape the law.
    // The map has no `accum`/`best` binding (both are removed or defined after
    // the key), so a key that reads either would not mean the same thing.
    if !pure_argmin_key(key) || mentions_word(key, accum) || mentions_word(key, best) {
        return None;
    }
    let facts = crate::refine::ArgMinFacts {
        domain_below_pos_inf: true,
        first_tie: true,
        single_key_eval: true,
        no_capture: true,
        sentinel_dead: true,
    };
    if !crate::refine::argmin_certificate(iter, sample, key, facts).accepted_normalization() {
        return None;
    }
    let indent = &window[0][..window[0].len() - window[0].trim_start().len()];
    let line = format!(
        "{indent}let {best} = {iter}.enumerate().map(|({index}, {sample})| ({index}, {key})).filter(|(_, d)| *d < f64::INFINITY).min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap()).map(|(index, _)| index).unwrap_or(0);"
    );
    Some((9, line))
}

/// A per-class rescan of two zipped masks is one histogram: the two
/// `a.iter().zip(b.iter()).filter(...).count()` scans for `class`, then a
/// mean over the classes, become one pass that increments an intersection and
/// a union slot. The rewrite is the same operation — the counts, the sum order,
/// and the out-of-range labels are unchanged — and it is `O(n + classes)`
/// instead of `O(classes * n)`.
///
/// The guard is the whole shape: the body must declare `sum = 0.0` and
/// `used = 0`, loop `class in 0..classes`, compute the intersection with
/// `== class && == class` and the union with `== class || == class` over the
/// same zipped pair, and accumulate `intersection as f64 / union as f64` when
/// `union > 0`. A different predicate, collection, or accumulator refuses.
pub fn rescan_to_histogram(text: &str) -> (String, usize) {
    rescan_with(text, rescan_certificate)
}

/// The same law with an injected certificate. The no-bypass test passes
/// `|| None`: a rescan that cannot be proved must not rewrite.
pub fn rescan_with(text: &str, certify: impl Fn() -> Option<RescanCertificate>) -> (String, usize) {
    rewrite_rescan(text, &certify)
}

fn rewrite_rescan(text: &str, certify: &dyn Fn() -> Option<RescanCertificate>) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut rewritten = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        if let Some((consumed, block)) = histogram_at(&lines[at..]).filter(|_| certify().is_some())
        {
            out.push(block);
            rewritten += 1;
            at += consumed;
        } else {
            out.push(lines[at].to_string());
            at += 1;
        }
    }
    (out.join("\n"), rewritten)
}

/// One 18-line window: the two seed bindings and the class loop.
fn histogram_at(window: &[&str]) -> Option<(usize, String)> {
    let line = window.first()?;
    let indent = &line[..line.len() - line.trim_start().len()];
    let sum = window
        .first()?
        .trim()
        .strip_prefix("let mut ")?
        .strip_suffix(" = 0.0;")?;
    let used = window
        .get(1)?
        .trim()
        .strip_prefix("let mut ")?
        .strip_suffix(" = 0;")?;
    let for_line = window.get(2)?.trim().strip_prefix("for ")?;
    let (class, rest) = for_line.split_once(" in 0..")?;
    let classes = rest.strip_suffix(" {")?;
    let (inter, first) = window
        .get(3)?
        .trim()
        .strip_prefix("let ")?
        .split_once(" = ")?;
    if window.get(4)?.trim() != ".iter()" {
        return None;
    }
    let arr_b = window
        .get(5)?
        .trim()
        .strip_prefix(".zip(")?
        .strip_suffix(".iter())")?;
    let (p1, after) = window
        .get(6)?
        .trim()
        .strip_prefix(".filter(|(")?
        .split_once(", ")?;
    let (p2, tail) = after.split_once(")| ")?;
    if tail.trim() != format!("**{p1} == {class} && **{p2} == {class})") {
        return None;
    }
    if window.get(7)?.trim() != ".count();" {
        return None;
    }
    let (union, second) = window
        .get(8)?
        .trim()
        .strip_prefix("let ")?
        .split_once(" = ")?;
    if window.get(9)?.trim() != ".iter()"
        || window.get(10)?.trim() != format!(".zip({arr_b}.iter())")
        || window.get(11)?.trim()
            != format!(".filter(|({p1}, {p2})| **{p1} == {class} || **{p2} == {class})")
        || window.get(12)?.trim() != ".count();"
    {
        return None;
    }
    if first != second {
        return None;
    }
    let arr_a = first;
    if window.get(13)?.trim() != format!("if {union} > 0 {{") {
        return None;
    }
    if window.get(14)?.trim() != format!("{sum} += {inter} as f64 / {union} as f64;")
        || window.get(15)?.trim() != format!("{used} += 1;")
        || window.get(16)?.trim() != "}"
        || window.get(17)?.trim() != "}"
    {
        return None;
    }
    let names = [sum, used, inter, union, class, classes, arr_a, arr_b];
    if !names.iter().all(|name| identifier(name))
        || !names
            .iter()
            .enumerate()
            .all(|(i, name)| names.iter().skip(i + 1).all(|other| other != name))
        || arr_a == "left"
        || arr_b == "right"
    {
        return None;
    }
    let block = histogram_block(
        indent,
        &HistogramNames {
            sum,
            used,
            inter,
            union,
            class,
            classes,
            arr_a,
            arr_b,
        },
    );
    Some((18, block))
}

/// The names one histogram realization needs. The emitter is one law with two
/// recognizers: the source-line law (`histogram_at`) and the contract
/// synthesizer (`feature::histogram_body_from_spec`), so an alternative can be
/// generated from the Spec even when the source layout differs.
pub(crate) struct HistogramNames<'a> {
    pub sum: &'a str,
    pub used: &'a str,
    pub inter: &'a str,
    pub union: &'a str,
    pub class: &'a str,
    pub classes: &'a str,
    pub arr_a: &'a str,
    pub arr_b: &'a str,
}

/// Emit the one-pass histogram block for the given names, at `indent`.
pub(crate) fn histogram_block(indent: &str, n: &HistogramNames<'_>) -> String {
    let HistogramNames {
        sum,
        used,
        inter,
        union,
        class,
        classes,
        arr_a,
        arr_b,
    } = *n;
    let mut block = String::new();
    for (depth, text) in [
        (
            0,
            format!("let mut {inter} = vec![0usize; {classes} as usize];"),
        ),
        (
            0,
            format!("let mut {union} = vec![0usize; {classes} as usize];"),
        ),
        (
            0,
            format!("for (left, right) in {arr_a}.iter().zip({arr_b}.iter()) {{"),
        ),
        (
            1,
            format!("if let Some(slot) = {union}.get_mut(*left as usize) {{"),
        ),
        (2, "*slot += 1;".to_string()),
        (1, "}".to_string()),
        (1, "if right != left {".to_string()),
        (
            2,
            format!("if let Some(slot) = {union}.get_mut(*right as usize) {{"),
        ),
        (3, "*slot += 1;".to_string()),
        (2, "}".to_string()),
        (1, "}".to_string()),
        (1, "if left == right {".to_string()),
        (
            2,
            format!("if let Some(slot) = {inter}.get_mut(*left as usize) {{"),
        ),
        (3, "*slot += 1;".to_string()),
        (2, "}".to_string()),
        (1, "}".to_string()),
        (0, "}".to_string()),
        (0, format!("let mut {sum} = 0.0;")),
        (0, format!("let mut {used} = 0;")),
        (0, format!("for {class} in 0..{classes} as usize {{")),
        (1, format!("if {union}[{class}] > 0 {{")),
        (
            2,
            format!("{sum} += {inter}[{class}] as f64 / {union}[{class}] as f64;"),
        ),
        (2, format!("{used} += 1;")),
        (1, "}".to_string()),
        (0, "}".to_string()),
    ] {
        block.push_str(indent);
        block.push_str(&"    ".repeat(depth));
        block.push_str(&text);
        block.push('\n');
    }
    block.pop();
    block
}

/// Consecutive `let x: f64 = pairs.iter().map(|(a, b)| expr).sum();` runs over
/// the same collection are one pass: each sum accumulates in source order, so
/// every accumulator is bit-identical, and the collection is traversed once
/// instead of once per sum. The guard is narrow: the same collection, the same
/// `f64` annotation and `sum()`, a tuple pattern with consistent field names,
/// and a pure arithmetic expression (deref, `+ - * /`, parentheses, `.abs()`).
/// A different collection, a name conflict, or a side effect refuses.
pub fn fused_sums(text: &str) -> (String, usize) {
    fused_sums_with(text, fused_sums_certificate)
}

/// The same law with an injected certificate. The no-bypass test passes
/// `|| None`: a sum run that cannot be proved must not fuse.
pub fn fused_sums_with(
    text: &str,
    certify: impl Fn() -> Option<SumCertificate>,
) -> (String, usize) {
    rewrite_sums(text, &certify, &fusion_proved)
}

/// The law with both gates injected: the differential certificate and the
/// e-graph fusion proof.
pub fn fused_sums_with_proof(
    text: &str,
    certify: impl Fn() -> Option<SumCertificate>,
    prove: impl Fn(&str) -> bool,
) -> (String, usize) {
    rewrite_sums(text, &certify, &prove)
}

fn rewrite_sums(
    text: &str,
    certify: &dyn Fn() -> Option<SumCertificate>,
    prove: &dyn Fn(&str) -> bool,
) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut rewritten = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        let Some(first) = sum_line(lines[at]) else {
            out.push(lines[at].to_string());
            at += 1;
            continue;
        };
        let mut run = vec![first];
        let mut next = at + 1;
        while next < lines.len() {
            let Some(sum) = sum_line(lines[next]) else {
                break;
            };
            if sum.coll != run[0].coll {
                break;
            }
            run.push(sum);
            next += 1;
        }
        if run.len() < 2 || certify().is_none() || !prove(&lines[at..next].join("\n")) {
            out.push(lines[at].to_string());
            at += 1;
            continue;
        }
        let names: Vec<&str> = run.iter().map(|sum| sum.name).collect();
        let mut field = ["_"; 2];
        let mut conflict = false;
        for sum in &run {
            for (slot, name) in [(0usize, sum.f0), (1usize, sum.f1)] {
                if name == "_" {
                    continue;
                }
                if field[slot] == "_" {
                    field[slot] = name;
                } else if field[slot] != name {
                    conflict = true;
                }
            }
        }
        let duplicate = names
            .iter()
            .enumerate()
            .any(|(i, name)| names.iter().skip(i + 1).any(|other| other == name));
        if conflict || duplicate || sum_line(lines[at]).is_none() {
            for line in &lines[at..next] {
                out.push(line.to_string());
            }
            at = next;
            continue;
        }
        // The emission is the e-graph's, as for counts: build the run's sum
        // pair, prove the fusion, extract the fused term, and render the
        // merged tuple, counters, and adds from it.
        let indent = &lines[at][..lines[at].len() - lines[at].trim_start().len()];
        let run_text = lines[at..next].join("\n");
        let Some((term, guards)) = sum_run_site(&run_text) else {
            for line in &lines[at..next] {
                out.push(line.to_string());
            }
            at = next;
            continue;
        };
        let mut graph = egraph::EGraph::new();
        let root = graph.add(&term);
        if graph.saturate_fusion(guards, 8) == 0 {
            for line in &lines[at..next] {
                out.push(line.to_string());
            }
            at = next;
            continue;
        }
        let Some(extracted) = graph.extract(root) else {
            for line in &lines[at..next] {
                out.push(line.to_string());
            }
            at = next;
            continue;
        };
        let Some(emitted) = emit_fused_sums(&extracted, indent) else {
            for line in &lines[at..next] {
                out.push(line.to_string());
            }
            at = next;
            continue;
        };
        out.push(emitted);
        rewritten += 1;
        at = next;
    }
    (out.join("\n"), rewritten)
}

struct SumLine<'a> {
    name: &'a str,
    coll: &'a str,
    f0: &'a str,
    f1: &'a str,
    expr: &'a str,
}

fn sum_line(line: &str) -> Option<SumLine<'_>> {
    let line = line.trim();
    let (name, rest) = line.strip_prefix("let ")?.split_once(": f64 = ")?;
    let (coll, rest) = rest.split_once(".iter().map(|")?;
    let (pattern, rest) = rest.split_once("| ")?;
    let expr = rest.strip_suffix(").sum();")?;
    let pattern = pattern.trim().strip_prefix('(')?.strip_suffix(')')?;
    let (f0, f1) = pattern.split_once(',')?;
    let (f0, f1) = (f0.trim(), f1.trim());
    let named = |name: &str| name == "_" || identifier(name);
    if !identifier(name)
        || !is_path(coll)
        || !named(f0)
        || !named(f1)
        || !pure_sum_expr(expr)
        || f0 == f1 && f0 != "_"
    {
        return None;
    }
    Some(SumLine {
        name,
        coll,
        f0,
        f1,
        expr,
    })
}

fn is_path(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
}

/// A sum expression of dereferences, fields, `+ - * /`, parentheses, and the
/// exact `.abs()` method. No assignment, call, borrow, index, or comma.
fn pure_sum_expr(expr: &str) -> bool {
    if expr.is_empty() || expr.contains("..") {
        return false;
    }
    let mut rest = expr;
    while let Some(at) = rest.find(".abs()") {
        rest = &rest[..at];
    }
    let chars: Vec<char> = rest.chars().collect();
    for (i, ch) in chars.iter().enumerate() {
        if *ch == '.'
            && chars
                .get(i + 1)
                .is_some_and(|next| next.is_ascii_alphabetic() || *next == '_')
        {
            // A method other than the stripped `.abs()` could have a side
            // effect; a tuple field (`.0`) is data.
            return false;
        }
        if !(ch.is_ascii_alphanumeric()
            || matches!(ch, '_' | '*' | '+' | '-' | '/' | '(' | ')' | '.' | ' '))
        {
            return false;
        }
    }
    true
}

/// Two or more adjacent `let n = coll.iter().filter(|x| p).count();` runs over
/// the same collection are one pass: each counter increments in source order,
/// so every count is identical, and the collection is traversed once instead
/// of once per count. The guard is narrow: the same collection and closure
/// parameter, a simple predicate (no call, assignment, or block), and a run of
/// at least two.
pub fn two_pass_counts(text: &str) -> (String, usize) {
    rewrite_counts(text, &count_certificate, &fusion_proved)
}

/// The same law with an injected certificate. The no-bypass test passes
/// `|| None`: a run that cannot be proved must not rewrite.
pub fn two_pass_counts_with(
    text: &str,
    certify: impl Fn() -> Option<CountCertificate>,
) -> (String, usize) {
    rewrite_counts(text, &certify, &fusion_proved)
}

/// The law with both gates injected: the differential certificate and the
/// e-graph fusion proof. A run rewrites only when both say yes.
pub fn two_pass_counts_with_proof(
    text: &str,
    certify: impl Fn() -> Option<CountCertificate>,
    prove: impl Fn(&str) -> bool,
) -> (String, usize) {
    rewrite_counts(text, &certify, &prove)
}

fn rewrite_counts(
    text: &str,
    certify: &dyn Fn() -> Option<CountCertificate>,
    prove: &dyn Fn(&str) -> bool,
) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut rewritten = 0usize;
    let mut at = 0usize;
    while at < lines.len() {
        let Some(first) = count_scan(lines[at]) else {
            out.push(lines[at].to_string());
            at += 1;
            continue;
        };
        let indent = &lines[at][..lines[at].len() - lines[at].trim_start().len()];
        let mut run = vec![first];
        let mut next = at + 1;
        while next < lines.len() {
            let Some(scan) = count_scan(lines[next]) else {
                break;
            };
            if scan.coll != run[0].coll || scan.param != run[0].param {
                break;
            }
            run.push(scan);
            next += 1;
        }
        if run.len() < 2
            || run
                .iter()
                .enumerate()
                .any(|(i, scan)| run.iter().skip(i + 1).any(|other| other.name == scan.name))
            || certify().is_none()
            || !prove(&lines[at..next].join("\n"))
        {
            for line in &lines[at..next] {
                out.push(line.to_string());
            }
            at = next;
            continue;
        }
        // The emission is the e-graph's: build the run's fold pair, prove the
        // fusion, extract the fused term, and render its counters and loop.
        // The text no longer spells the loop.
        let run_text = lines[at..next].join("\n");
        let Some((term, guards)) = count_run_site(&run_text) else {
            for line in &lines[at..next] {
                out.push(line.to_string());
            }
            at = next;
            continue;
        };
        let mut graph = egraph::EGraph::new();
        let root = graph.add(&term);
        if graph.saturate_fusion(guards, 8) == 0 {
            for line in &lines[at..next] {
                out.push(line.to_string());
            }
            at = next;
            continue;
        }
        let Some(extracted) = graph.extract(root) else {
            for line in &lines[at..next] {
                out.push(line.to_string());
            }
            at = next;
            continue;
        };
        let Some(emitted) = emit_fused_counts(&extracted, indent) else {
            for line in &lines[at..next] {
                out.push(line.to_string());
            }
            at = next;
            continue;
        };
        out.push(emitted);
        rewritten += 1;
        at = next;
    }
    (out.join("\n"), rewritten)
}

struct CountScan<'a> {
    name: &'a str,
    coll: &'a str,
    param: &'a str,
    pred: &'a str,
}

/// A filter closure parameter may destructure references: `|m|`, `|&m|`, and
/// `|&&m|` all name the item. The prefix is syntax; the binder is the name.
fn count_pattern(text: &str) -> bool {
    let mut rest = text;
    while let Some(stripped) = rest.strip_prefix('&') {
        rest = stripped;
    }
    identifier(rest)
}

/// The filter closure sees `&Item`, the fused loop binds `Item`, so one
/// leading reference is the closure's own and is not part of the loop pattern.
fn loop_binder(param: &str) -> &str {
    param.strip_prefix('&').unwrap_or(param)
}

fn count_scan(line: &str) -> Option<CountScan<'_>> {
    let line = line.trim();
    let (name, rest) = line.strip_prefix("let ")?.split_once(" = ")?;
    let (coll, rest) = rest.split_once(".iter().filter(|")?;
    let (param, rest) = rest.split_once("| ")?;
    let pred = rest.strip_suffix(").count();")?;
    if !identifier(name) || !is_path(coll) || !count_pattern(param) || !pure_count_pred(pred) {
        return None;
    }
    Some(CountScan {
        name,
        coll,
        param,
        pred,
    })
}

/// A count predicate is data over the item: no call, assignment, block, or
/// statement. A method call (`x.is_some()`) is refused because it may have a
/// side effect and the one pass would call it once, not once per scan.
fn pure_count_pred(pred: &str) -> bool {
    !pred.is_empty()
        && !pred.contains('(')
        && !pred.contains(')')
        && !pred.contains(';')
        && !pred.contains('{')
        && !pred.contains('}')
        && pred.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(
                    ch,
                    '_' | '.'
                        | '['
                        | ']'
                        | '"'
                        | '\''
                        | '!'
                        | '='
                        | '<'
                        | '>'
                        | '&'
                        | '|'
                        | '+'
                        | '-'
                        | '*'
                        | '/'
                        | ' '
                )
        })
}

/// A key that is only arithmetic, a field path, and a pure method call: no
/// assignment, borrow, index, closure, or statement can hide in it.
fn pure_argmin_key(key: &str) -> bool {
    !key.is_empty()
        && key.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(
                    ch,
                    '_' | '.' | '+' | '-' | '*' | '/' | '%' | '(' | ')' | ' '
                )
        })
}

/// `name` is written by an assignment (not compared) on `line`.
fn assigns_word(line: &str, name: &str) -> bool {
    let mut rest = line;
    while let Some(at) = rest.find(name) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + name.len()..].chars().next();
        let standalone = !before.is_some_and(is_word) && !after.is_some_and(is_word);
        if standalone {
            let tail = rest[at + name.len()..].trim_start();
            if tail.starts_with("+=")
                || tail.starts_with("-=")
                || tail.starts_with("*=")
                || tail.starts_with("/=")
                || (tail.starts_with('=') && !tail.starts_with("==") && !tail.starts_with("=>"))
            {
                return true;
            }
        }
        rest = &rest[at + name.len()..];
    }
    false
}

/// A boolean accumulator is the quantifier it spells: `let mut found =
/// false; for x in xs { if p(x) { found = true; break; } } found` is
/// `xs.into_iter().any(|x| p(x))`. The source's `break` is the short-circuit;
/// a scan without it is a different body and refuses. `all` is the dual
/// (`true`, `= false`, `!p`).
fn boolean_loop(window: &[&str]) -> Option<(usize, String)> {
    let first = window.first()?.trim();
    let rest = first.strip_prefix("let mut ")?;
    let (acc, init) = rest.split_once(" = ")?;
    let init = init.strip_suffix(';')?.trim();
    let any = match init {
        "false" => true,
        "true" => false,
        _ => return None,
    };
    let acc = acc.trim();
    if !identifier(acc) {
        return None;
    }
    let loop_rest = window.get(1)?.trim().strip_prefix("for ")?;
    let (pattern, iter) = loop_rest.split_once(" in ")?;
    let iter = iter.strip_suffix('{')?.trim();
    let pattern = pattern.trim();
    if !identifier(pattern)
        || iter.contains("&mut")
        || iter.contains("iter_mut")
        || mentions_word(iter, acc)
    {
        return None;
    }
    let condition = window
        .get(2)?
        .trim()
        .strip_prefix("if ")?
        .strip_suffix('{')?
        .trim();
    if condition.is_empty() || mentions_word(condition, acc) {
        return None;
    }
    let step = if any {
        format!("{acc} = true;")
    } else {
        format!("{acc} = false;")
    };
    let tail = window.get(7)?;
    if window.get(3)?.trim() != step
        || window.get(4)?.trim() != "break;"
        || window.get(5)?.trim() != "}"
        || window.get(6)?.trim() != "}"
        // The accumulator is read once in the tail, or the tail is the
        // accumulator itself. A second read keeps the binding.
        || !mentions_word(tail, acc)
        || word_count(tail, acc) != 1
        // A comment in the consumed lines would be moved or dropped.
        || window[..8].iter().any(|line| line.contains("//") || line.contains("/*"))
        // A use after the tail keeps the binding.
        || window
            .get(8..)
            .is_some_and(|rest| rest.iter().any(|line| mentions_word(line, acc)))
    {
        return None;
    }
    let method = if any { "any" } else { "all" };
    let condition = if any {
        condition.to_string()
    } else if let Some(inner) = condition.strip_prefix('!') {
        inner.trim().to_string()
    } else {
        format!("!({condition})")
    };
    // A range or a member path binds tighter than `.`: parenthesize a
    // non-identifier receiver, or `a..b.into_iter()` iterates `b`.
    let receiver = if identifier(iter) {
        iter.to_string()
    } else {
        format!("({iter})")
    };
    let value = format!("{receiver}.into_iter().{method}(|{pattern}| {condition})");
    let replaced = replace_word(tail, acc, &value)?;
    Some((8, replaced))
}

/// A place path: an identifier with field segments (`xs`, `self.dx`). A call,
/// an index, a range, or a method chain is an expression, not a place.
fn is_place_path(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty()
        && text.split('.').all(|segment| {
            !segment.is_empty() && segment.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
        })
}

fn fold_loop(window: &[&str]) -> Option<(usize, String)> {
    let (acc, init) = window
        .first()?
        .trim()
        .strip_prefix("let mut ")?
        .split_once(" = ")?;
    let init = init.strip_suffix(';')?.trim();
    let loop_rest = window.get(1)?.trim().strip_prefix("for ")?;
    let (pattern, iter) = loop_rest.split_once(" in ")?;
    let iter = iter.strip_suffix('{')?.trim();
    // The guard is optional: `if c {` adds a line and closes with `}`.
    let (guard, step_at) = match window.get(2)?.trim().strip_prefix("if ") {
        Some(condition) => {
            let condition = condition.strip_suffix('{')?.trim();
            if window.get(4)?.trim() != "}" {
                return None;
            }
            (Some(condition), 3)
        }
        None => (None, 2),
    };
    let step = window.get(step_at)?.trim().strip_suffix(';')?.trim();
    let (op, value) = if let Some(rest) = step.strip_prefix(&format!("{acc} += ")) {
        ("sum", rest.trim())
    } else {
        let rest = step.strip_prefix(&format!("{acc} *= "))?;
        ("product", rest.trim())
    };
    let identity = if op == "sum" { "0" } else { "1" };
    let (pattern, acc, value) = (pattern.trim(), acc.trim(), value);
    // A reference pattern (`&v`) is a copied element and proves `Copy`. A
    // reference iterable is accepted only with that pattern; a bare binding
    // over `&xs` has no `Copy` proof, so it refuses.
    let (pattern, copied) = match pattern.strip_prefix('&') {
        Some(rest) => {
            let rest = rest.trim();
            if !identifier(rest) {
                return None;
            }
            (rest, true)
        }
        None => (pattern, false),
    };
    let (iter, ref_iter) = match iter.strip_prefix('&') {
        Some(rest) => {
            let rest = rest.trim();
            if rest.is_empty()
                || rest.starts_with('&')
                || rest.starts_with('*')
                || rest.starts_with("mut ")
            {
                return None;
            }
            (rest, true)
        }
        None => (iter, false),
    };
    if ref_iter && !copied || iter.starts_with('*') || iter.is_empty() {
        return None;
    }
    // A guard adds a closing brace; the loop's own brace and the tail follow.
    let (close_at, tail_at, consumed) = if guard.is_some() {
        (step_at + 2, step_at + 3, step_at + 4)
    } else {
        (step_at + 1, step_at + 2, step_at + 3)
    };
    if !identifier(pattern)
        || !identifier(acc)
        || !is_identity(init, identity)
        || window.get(step_at + 1)?.trim() != "}"
        || window.get(close_at)?.trim() != "}"
        || window.get(tail_at)?.trim() != acc
        || value.is_empty()
        // A multi-statement branch or a self-referential step is not a fold.
        || guard.is_some_and(|condition| condition.is_empty())
        || value.contains('?')
        || value.contains("await")
        || value.contains("!(")
        || std::iter::once(value)
            .chain(guard)
            .any(|part| part.contains([';', '{', '}']))
        || std::iter::once(value)
            .chain(guard)
            .any(|part| {
                part.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
                    .any(|word| word == acc)
            })
    {
        return None;
    }
    let width = window[0].len() - window[0].trim_start().len();
    let indent = &window[0][..width];
    let reduce = if op == "sum" { "sum" } else { "product" };
    let identity_value = value == pattern || value == format!("*{pattern}");
    // A collection place is iterated; a range or an iterator expression is
    // already an iterator, so a second `.iter()` is not a method on it
    // (`0..3.iter()`, `take(..).iter()`). The source's own iterator stands.
    let mut chain = if is_place_path(iter) {
        format!("{iter}.iter()")
    } else {
        format!("({iter})")
    };
    if identity_value || copied {
        chain.push_str(".copied()");
    }
    if let Some(condition) = guard {
        // A `.copied()` chain still hands `filter` a `&Item`, so a loop
        // binding destructured from `&value` keeps that pattern in the
        // closure; a loop binding from `for value in values` already has the
        // source's `*value` spelling and must not lose it.
        let closure = if copied {
            format!("&{pattern}")
        } else {
            pattern.to_string()
        };
        chain.push_str(&format!(".filter(|{closure}| {condition})"));
    }
    if !identity_value {
        chain.push_str(&format!(".map(|{pattern}| {value})"));
    }
    chain.push_str(&format!(".{reduce}()"));
    Some((consumed, format!("{indent}{chain}")))
}

/// The collection constructor is the identity and the method is the operator:
/// `let mut out = Vec::new(); for x in xs { out.push(f(x)); } out` is
/// `xs.into_iter().map(|x| f(x)).collect::<Vec<_>>()`; `String::new()` with
/// `push_str` is the same monoid with `collect::<String>()`. A `for` loop *is*
/// `IntoIterator::into_iter`, so the projection emits the loop's own iterator:
/// `iter()` would bind the closure to a reference the source never read.
/// One write per iteration is the monoid proof. A second append, a step that is
/// fallible, opaque, or spans lines, a read of the accumulator, or a different
/// constructor is not this law.
fn append_loop(window: &[&str]) -> Option<(usize, String)> {
    let (acc, init) = window
        .first()?
        .trim()
        .strip_prefix("let mut ")?
        .split_once(" = ")?;
    // The identity is the constructor; the operator is the method. A capacity
    // or a different collection is a different monoid.
    let (method, collect) = match init.strip_suffix(';')?.trim() {
        "Vec::new()" => ("push", ".collect::<Vec<_>>()"),
        "String::new()" => ("push_str", ".collect::<String>()"),
        _ => return None,
    };
    let (pattern, iter) = window
        .get(1)?
        .trim()
        .strip_prefix("for ")?
        .split_once(" in ")?;
    let (acc, pattern, iter) = (acc.trim(), pattern.trim(), iter.strip_suffix('{')?.trim());
    // One append, closed on its own line, and the accumulator is the tail.
    let value = window
        .get(2)?
        .trim()
        .strip_prefix(&format!("{acc}.{method}("))?
        .strip_suffix(");")?
        .trim();
    // `push_str` takes the piece by reference; the collect takes the piece. A
    // place (an index, a cast) cannot be moved out, so it refuses rather than
    // keep a borrow the collect cannot take.
    let value = if method == "push_str" {
        match value.strip_prefix('&') {
            Some(piece) => {
                let piece = piece.trim();
                if piece.starts_with(['&', '*'])
                    || piece.starts_with("mut ")
                    || unquoted(piece).contains(['[', ']'])
                    || mentions(piece, "as")
                {
                    return None;
                }
                piece
            }
            None => value,
        }
    } else {
        value
    };
    if window.get(3)?.trim() != "}"
        || window.get(4)?.trim() != acc
        || !identifier(acc)
        || !identifier(pattern)
        // A pattern that shadows the accumulator writes the element, not the
        // collection.
        || pattern == acc
        // The loop iterates the collection itself: a reference, a deref, a
        // method, or the accumulator as the iterable is not this law.
        || !identifier(iter)
        || iter == acc
        || value.is_empty()
        // A name in a quoted span may be a capture, so it still counts.
        || value
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .any(|word| word == acc)
        || opaque_step(value)
    {
        return None;
    }
    let width = window[0].len() - window[0].trim_start().len();
    let indent = &window[0][..width];
    // A step that appends the element unchanged needs no map.
    let map = if value == pattern {
        String::new()
    } else {
        format!(".map(|{pattern}| {value})")
    };
    Some((5, format!("{indent}{iter}.into_iter(){map}{collect}")))
}

/// Whether a step value is more than one pure expression: a fallible `?`, an
/// `await`, a statement or a block, or a macro other than `format!`, the pure
/// prelude formatter an element is built from. A quoted span is data, so a `?`
/// or a brace inside a string is not one. `vec!` and every other macro are
/// opaque until a law measures them.
fn opaque_step(value: &str) -> bool {
    let text = unquoted(value);
    // A hash left outside the quotes is a raw string's or an attribute's;
    // neither is in this scanner's model.
    if text.contains(['?', ';', '{', '}', '#']) || mentions(&text, "await") {
        return true;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut name = String::new();
    for (at, ch) in chars.iter().enumerate() {
        if ch.is_ascii_alphanumeric() || *ch == '_' {
            name.push(*ch);
            continue;
        }
        if *ch == '!'
            && chars
                .get(at + 1)
                .is_some_and(|next| matches!(*next, '(' | '[' | '{'))
            && name != "format"
        {
            return true;
        }
        name.clear();
    }
    false
}

/// A value with quoted spans blanked, so a `?`, a `;`, or a brace inside a
/// string is data. A lifetime (`'a`) is not a quote; a char literal closes
/// within two characters.
fn unquoted(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    let mut out = String::with_capacity(value.len());
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        let close = match ch {
            '"' => Some(ch),
            '\'' if chars.get(at + 2) == Some(&'\'') || chars.get(at + 1) == Some(&'\\') => {
                Some('\'')
            }
            _ => None,
        };
        let Some(close) = close else {
            out.push(ch);
            at += 1;
            continue;
        };
        out.push(ch);
        at += 1;
        while at < chars.len() {
            if chars[at] == '\\' {
                at += 2;
                continue;
            }
            let done = chars[at] == close;
            at += 1;
            if done {
                out.push(close);
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod proof_obligation_tests {
    use super::*;

    #[test]
    fn a_rewrite_may_not_erase_a_step() {
        // Two named fallible steps collapsed into one line: the source named
        // them, so the rewrite loses the structure it was reading.
        let before = "let input = read(path)?;\nlet program = parse(&input)?;\npaint(program);";
        assert_eq!(
            erased_binding(before, "paint(parse(&read(path)?)?);", &["let ", "const "]),
            Some("input".to_string())
        );
        // A name is a token, not a substring: `owner_lower =` does not keep
        // `lower` alive, and a name inside a string is data, not a use.
        let lower = "let lower = text.to_lowercase();\nlet owner_lower = lower.trim();";
        assert_eq!(
            erased_binding(lower, "let owner_lower = text.trim();", &["let "]),
            Some("lower".to_string())
        );
        assert_eq!(
            erased_binding(lower, "println!(\"lower\");", &["let "]),
            Some("lower".to_string())
        );
        // A bare-name alias may inline: the name was the only thing it added.
        assert_eq!(
            erased_binding("let w = width;\npaint(w);", "paint(width);", &["let "]),
            None
        );
        // A literal may go.
        assert_eq!(
            erased_binding("let n = 1;\npaint(n);", "paint(1);", &["let "]),
            None
        );
        // A field path is an alias too.
        assert_eq!(
            erased_binding(
                "let w = self.width;\npaint(w);",
                "paint(self.width);",
                &["let "]
            ),
            None
        );
    }

    #[test]
    fn a_substitution_that_overflows_the_formatter_width_is_refused() {
        // The real `docdrift::body_edges` finding: inlining `offset` produced a
        // 106-character index. The splice is exact, so only the telos guard
        // refuses it, and the refusal names the binding.
        let before = "let offset = slice.as_ptr() as usize - text.as_ptr() as usize;\n    let start_line = text[..offset].matches('\\n').count() + 1;";
        let after = "    let start_line = text[..(slice.as_ptr() as usize - text.as_ptr() as usize)].matches('\\n').count() + 1;";
        assert_eq!(
            erased_binding(before, after, &["let "]).as_deref(),
            Some("offset")
        );
        // Under the width the same law substitutes: one rule, not two.
        let before =
            "let days = ts.div_euclid(86_400);\n        let (y, m, d) = civil_from_days(days);";
        let after = "        let (y, m, d) = civil_from_days(ts.div_euclid(86_400));";
        assert_eq!(erased_binding(before, after, &["let "]), None);
    }

    #[test]
    fn a_single_read_substitution_is_not_an_erasure() {
        // The one use is the next line, and the rewrite carries that line with
        // the initializer in place of the name: the name went because its use
        // did, at the same point in the sequence.
        let before = "let params = signature.split_once('(')?.1.split_once(')')?.0;\n    let first = params.split(',').next()?.trim();";
        let after = "    let first = signature.split_once('(')?.1.split_once(')')?.0.split(',').next()?.trim();";
        assert_eq!(erased_binding(before, after, &["let "]), None);
        // An intervening statement is not adjacency.
        assert_eq!(
            erased_binding(
                "let params = split(sig)?.0;\npaint(1);\nlet first = params.split(',')?;",
                "paint(1);\nlet first = split(sig)?.0.split(',')?;",
                &["let "]
            ),
            Some("params".to_string())
        );
        // Two reads are two uses.
        assert_eq!(
            erased_binding(
                "let params = split(sig)?.0;\npaint(params, params);",
                "paint(split(sig)?.0, split(sig)?.0);",
                &["let "]
            ),
            Some("params".to_string())
        );
        // A global collapse is not a substitution: the covered use line was
        // not carried, even though the initializer appears in the rewrite.
        assert_eq!(
            erased_binding(
                "let a = read(p)?;\nlet b = parse(&a)?;\npaint(b);",
                "paint(parse(&read(p)?)?);",
                &["let "]
            ),
            Some("a".to_string())
        );
        // A closure may run later: moving the initializer inside changes when
        // the value is evaluated, so the binding stays.
        assert_eq!(
            erased_binding(
                "let x = read(p)?;\nlet f = || x + 1;",
                "let f = || (read(p)?) + 1;",
                &["let "]
            ),
            Some("x".to_string())
        );
    }

    #[test]
    fn a_return_await_outside_a_try_is_one_step() {
        let (out, dropped) = drop_return_await("async function f(p) {\n  return await p;\n}\n");
        assert_eq!(dropped, 1);
        assert!(out.contains("return p;"), "{out}");
        // Inside a try the await routes the rejection to the catch (and
        // orders finally): it stays.
        let (out, dropped) = drop_return_await(
            "async function f(p) {\n  try {\n    return await p;\n  } catch (e) {\n    return null;\n  }\n}\n",
        );
        assert_eq!(dropped, 0, "{out}");
        // A `try` in a string is data.
        let (out, dropped) = drop_return_await(
            "async function f(p) {\n  const s = \"try {\";\n  return await p;\n}\n",
        );
        assert_eq!(dropped, 1, "{out}");
    }

    #[test]
    fn a_run_of_pure_locals_folds_into_the_return() {
        // ASI: no semicolons; the pure index values fold into the template,
        // and the return line is consumed exactly once.
        let source = "if (a) {\n  const first = xs[0]\n  const last = xs[xs.length - 1]\n  return `${first}-${last}`\n}";
        let (out, folded) = fold_return_locals_with_syntax(source, &["const"], &TS_LINE);
        assert_eq!(folded, 2);
        assert_eq!(out, "if (a) {\n  return `${xs[0]}-${xs[xs.length - 1]}`\n}");
        assert_eq!(out.matches("return ").count(), 1);
        // A call value is a step, not a duplicate.
        let (out, folded) = fold_return_locals_with_syntax(
            "const p = xs.slice(0, 1)\nreturn `${p}!`",
            &["const"],
            &TS_LINE,
        );
        assert_eq!(folded, 0);
        assert!(out.contains("const p"), "{out}");
    }

    #[test]
    fn a_regex_slash_is_not_a_comment_before_try() {
        let source = "const url = /^https?:\\/\\//i;\ntry {\n  return await fetch(url);\n} catch (e) {\n  return null;\n}\n";
        let (out, dropped) = drop_return_await(source);
        assert_eq!(dropped, 0, "{out}");
    }

    #[test]
    fn a_computed_binding_borrowed_as_an_argument_is_not_moved() {
        let direct = "let view = slice.get_mapped_range().unwrap();\ncast_slice(&view)";
        assert_eq!(
            inline_call_argument_with_syntax(direct, &["let"], &RUST_LINE).1,
            0
        );
        let block = "let view = slice.get_mapped_range().unwrap();\n{\n    cast_slice(&view)\n}";
        assert_eq!(
            inline_call_argument_with_syntax(block, &["let"], &RUST_LINE).1,
            0
        );
        // A place value behind `&` is still a legal move.
        let place = "let view = self.buffer;\nuse_it(&view)";
        assert_eq!(
            inline_call_argument_with_syntax(place, &["let"], &RUST_LINE).1,
            1
        );
    }

    #[test]
    fn a_computed_binding_borrowed_in_a_block_keeps_its_owner() {
        let direct = "let view = slice.get_mapped_range().unwrap();\ncast_slice(&view)\n";
        assert_eq!(
            borrowed_initializer(
                direct,
                "cast_slice(&slice.get_mapped_range().unwrap())\n",
                &["let "]
            ),
            Some("view".to_string())
        );
        let block = "let view = slice.get_mapped_range().unwrap();\n{\n    cast_slice(&view)\n}\n";
        assert_eq!(
            borrowed_initializer(
                block,
                "{\n    cast_slice(&slice.get_mapped_range().unwrap())\n}\n",
                &["let "]
            ),
            Some("view".to_string())
        );
        // A place is not a temporary.
        let place = "let view = self.buffer;\nuse_it(&view)\n";
        assert_eq!(
            borrowed_initializer(place, "use_it(&self.buffer)\n", &["let "]),
            None
        );
    }

    #[test]
    fn a_conversion_borrow_keeps_its_owner() {
        assert_eq!(
            borrowed_initializer(
                "let attributes = format!(\"{above} {slice}\");\n    let mut rest = attributes.as_str();",
                "let mut rest = (format!(\"{above} {slice}\")).as_str();",
                &["let "]
            ),
            Some("attributes".to_string())
        );
    }

    #[test]
    fn a_logical_or_does_not_defer_the_substitution() {
        // `||` here is the boolean operator: the binding is its left operand,
        // not a capture inside a closure. It was read as a closure pipe and the
        // rewrite refused.
        let before = "let last_removed_bit = (m2 >> (shift - 1)) & 1;\n    let round_up = last_removed_bit != 0 && (!trailing_zeros || ((m2 >> shift) & 1) != 0);";
        let after = "let round_up = ((m2 >> (shift - 1)) & 1) != 0 && (!trailing_zeros || ((m2 >> shift) & 1) != 0);";
        assert_eq!(
            erased_binding_with_locals(before, after, &["let "], &["let "]),
            None
        );
    }

    #[test]
    fn a_cascade_proves_all_substitutions_together() {
        // Two removals in one splice: the non-literal step and the cast alias
        // that reads it. Each is single-use and adjacent.
        let before = "let carry = (a * b) >> 64;\n    let m = c + carry;\n    let m_lo = m as u64;\n    high2(m_lo)";
        let after = "let m = c + ((a * b) >> 64);\n    high2(m as u64)";
        assert_eq!(
            erased_binding_with_locals(before, after, &["let "], &["let "]),
            None
        );
        // A second read is still an erasure.
        let before = "let carry = (a * b) >> 64;\n    let m = c + carry;\n    high2(carry)";
        let after = "let m = c + ((a * b) >> 64);\n    high2((a * b) >> 64)";
        assert_eq!(
            erased_binding_with_locals(before, after, &["let "], &["let "]),
            Some("carry".to_string())
        );
    }

    #[test]
    fn a_logical_or_right_operand_is_not_a_capture() {
        // The name is the right operand of the boolean OR, not inside a
        // closure: substituting it is the evaluated-once move the law proves.
        let before = "let isNews = q.includes(\"news\");\n    let isLatest = q.includes(\"latest\") || isNews;";
        let after = "let isLatest = q.includes(\"latest\") || q.includes(\"news\");";
        assert_eq!(
            erased_binding_with_locals(before, after, &["let "], &["let "]),
            None
        );
    }

    #[test]
    fn a_move_closure_still_defers() {
        let before = "let value = f();\n    let g = move || value;";
        let after = "let g = move || f();";
        assert_eq!(
            erased_binding_with_locals(before, after, &["let "], &["let "]),
            Some("value".to_string())
        );
    }

    #[test]
    fn a_closure_pipe_still_defers() {
        let before = "let value = f();\n    let g = |x| x + value;";
        let after = "let g = |x| x + f();";
        assert_eq!(
            erased_binding_with_locals(before, after, &["let "], &["let "]),
            Some("value".to_string())
        );
    }

    #[test]
    fn a_trailing_blank_line_is_layout_not_a_statement() {
        let before = "let value = f();\n    let g = value + 1;\n    ";
        let after = "let g = f() + 1;";
        assert_eq!(
            erased_binding_with_locals(before, after, &["let "], &["let "]),
            None
        );
    }

    #[test]
    fn a_type_comma_is_not_a_destructuring_pattern() {
        // `Plugin<[], Root>` is a type annotation, not two slots: the binding
        // is the name before the colon, and its one read may inline.
        let before = "const f: Plugin<[], Root> = make();\nconst g = f();";
        let after = "const g = make()();";
        assert_eq!(
            erased_binding_with_locals(before, after, &["const "], &["const "]),
            None
        );
        // A struct pattern with a leading name still refuses: `Foo { a, b }`
        // is several slots, not one binding.
        let before = "let Foo { a, b } = pair();\nuse(a, b);";
        let after = "use(Foo { a, b });";
        assert_eq!(
            erased_binding_with_locals(before, after, &["let "], &["let "]),
            Some("Foo".to_string())
        );
    }

    #[test]
    fn a_const_is_a_named_item_not_a_local() {
        let before = "const SIG: u32 = (1 << 19) / 100 + 1;\nlet div = (value * SIG) >> 19;";
        let after = "let div = (value * ((1 << 19) / 100 + 1)) >> 19;";
        // Rust: only `let` is a local, so the const's name stays.
        assert_eq!(
            erased_binding_with_locals(before, after, &["let ", "const "], &["let "]),
            Some("SIG".to_string())
        );
        // TypeScript: a `const` is an ordinary local.
        assert_eq!(
            erased_binding_with_locals(before, after, &["let ", "const "], &["let ", "const "]),
            None
        );
    }

    #[test]
    fn a_named_item_is_not_substituted_by_a_line_law() {
        // The law that reads the next statement as a call must not move a
        // Rust `const`, even though its value is pure and read once.
        let before = "const SIG: u32 = (1 << 19) / 100 + 1;\nlet div = (value * SIG) >> 19;";
        assert_eq!(
            inline_call_argument_with_locals(before, &["let"]),
            (before.to_string(), 0)
        );
        // A Rust local with the same shape still moves; only the keyword set
        // is the adapter's.
        let local = "let sig = (1 << 19) / 100 + 1;\nlet div = (value * sig) >> 19;";
        assert_eq!(inline_call_argument_with_locals(local, &["let"]).1, 1);
        // The return law reads the same table.
        let ret = "const SIG = 4;\nreturn SIG;";
        assert_eq!(
            inline_returns_with_locals(ret, &["let"]),
            (ret.to_string(), 0)
        );
        assert_eq!(
            inline_returns_with_locals("let sig = 4;\nreturn sig;", &["let"]).1,
            1
        );
        // The tail-fold and condition laws read the same table.
        assert_eq!(
            fold_return_locals_with_locals("const SIG = 4;\nreturn SIG", &["let"]).1,
            0
        );
        assert_eq!(
            fold_return_locals_with_locals("let sig = 4;\nreturn sig", &["let"]).1,
            1
        );
        assert_eq!(
            inline_condition_binding_with_locals("const SIG = 4;\nif SIG > 0 {", &["let"]).1,
            0
        );
        assert_eq!(
            inline_condition_binding_with_locals("let sig = 4;\nif sig > 0 {", &["let"]).1,
            1
        );
        // TypeScript counts a const as a local.
        assert_eq!(
            inline_returns_with_locals("const SIG = 4\nreturn SIG;", &["let", "const", "var"]).1,
            1
        );
    }

    #[test]
    fn a_computed_binding_borrowed_by_its_use_keeps_its_owner() {
        // `&(expr?)` makes a temporary the returned `&str` outlives.
        assert_eq!(
            borrowed_initializer(
                "let value_text = explain_after_bindings(name, value)?;\n    let value_tail = strip_lead(name, &value_text)?;",
                "let value_tail = strip_lead(name, &(explain_after_bindings(name, value)?))?;",
                &["let ", "const "]
            ),
            Some("value_text".to_string())
        );
        // A place initializer already owns its value.
        assert_eq!(
            borrowed_initializer(
                "let text = self.text;\nlet head = strip_lead(name, &text)?;",
                "let head = strip_lead(name, &(self.text))?;",
                &["let "]
            ),
            None
        );
        // A plain value use is the ordinary substitution.
        assert_eq!(
            borrowed_initializer(
                "let value = read(p)?;\nprint(value);",
                "print(read(p)?);",
                &["let "]
            ),
            None
        );
    }

    #[test]
    fn the_guard_refuses_a_rewrite_that_is_not_the_substitution() {
        // A trailing binding is a refusal, never an index panic.
        assert_eq!(
            erased_binding("let x = read(p)?;", "paint(1);", &["let "]),
            Some("x".to_string())
        );
        // A name in a comment is not a use.
        assert_eq!(
            erased_binding("let n = read();\npaint(n);", "paint(1); // n", &["let "]),
            Some("n".to_string())
        );
        // A reordered call is not the same point in the sequence.
        assert_eq!(
            erased_binding("let x = g();\nf(x);", "h();\nf(g());", &["let "]),
            Some("x".to_string())
        );
        // A duplicated call is not one use.
        assert_eq!(
            erased_binding(
                "let x = compute();\nuse_it(x);",
                "use_it(compute());\nuse_it(compute());",
                &["let "]
            ),
            Some("x".to_string())
        );
        // A use moved under a guard is not the same point.
        assert_eq!(
            erased_binding(
                "let v = compute();\n    consume(v);",
                "if debug {\n    consume(compute());\n}",
                &["let "]
            ),
            Some("v".to_string())
        );
        // A destructuring pattern is several names in one place.
        assert_eq!(
            erased_binding("a, b = pair()\nuse(a, b)", "use(pair(), b)", &[]),
            Some("a".to_string())
        );
        // A tab after the keyword is still a binding.
        assert_eq!(
            erased_binding(
                "let\tx = read(p)?;\n    paint(1);",
                "    paint(1);",
                &["let "]
            ),
            Some("x".to_string())
        );
        // A non-ASCII suffix is a different token.
        assert_eq!(
            erased_binding("let x = read();\nuse(xé);", "use(xé);", &["let "]),
            Some("x".to_string())
        );
    }
}

/// The engine's own tests are Rust-shaped. Production callers inject their
/// adapter's writer; this is the test caller, not a default in the law.
#[cfg(test)]
pub(crate) fn rust_spell(term: &CoreIR) -> Option<String> {
    let crate::core_ir::Node::App { op, args } = &term.node else {
        return None;
    };
    if op != "argmin" || args.len() != 2 {
        return None;
    }
    let crate::core_ir::Node::Atom(crate::core_ir::Atom::Place(collection)) = &args[0].node else {
        return None;
    };
    let crate::core_ir::Node::Atom(crate::core_ir::Atom::Lit(key)) = &args[1].node else {
        return None;
    };
    Some(format!("{collection}.iter().min_by_key({key})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pure_tuple_key_is_a_pure_key() {
        assert!(pure_key(
            "|acc| (acc.disabled, std::cmp::Reverse(acc.last_used))"
        ));
        assert!(pure_key("|(_, length)| *length"));
        assert!(!pure_key("|acc| f(acc)"));
        assert!(!pure_key("|acc| acc.a + acc.b"));
    }

    /// The Rust spelling, kept here so the driver's guards are tested without
    /// making the engine depend on the adapter.
    struct TestLex;

    impl Lexicon for TestLex {
        fn sole_slot(&self, line: &str, name: &str) -> Option<String> {
            let text = line.trim();
            let (ty, rest) = text.split_once(" {")?;
            let ty = ty.trim();
            if ty.is_empty()
                || !ty
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == ':')
            {
                return None;
            }
            let inner = rest.trim_start().strip_suffix('}')?.trim();
            (inner == name).then(|| ty.to_string())
        }

        fn build(&self, slot: &str, name: &str, value: &str) -> String {
            format!("{slot} {{ {name}: {value} }}")
        }
    }

    #[test]
    fn an_intermediate_binding_is_inlined() {
        let (text, n) = inline_returns("  const x = f();\n  return x;");
        assert_eq!(text, "  return f();");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_tail_binding_is_inlined_without_the_keyword() {
        // The modern Rust form: the result is the tail expression, not a
        // `return`. One law, both spellings.
        let (text, n) = inline_returns("    let out = value * 2;\n    out");
        assert_eq!(text, "    value * 2");
        assert_eq!(n, 1);
        // A returned expression that is not the binding stays.
        let (_, n) = inline_returns("    let out = value * 2;\n    out + 1");
        assert_eq!(n, 0);
    }

    #[test]
    fn a_python_binding_inlines_into_its_return() {
        let (text, n) = inline_returns_with_syntax("    y = x * 2\n    return y", &[""], &PY_LINE);
        assert_eq!(text, "    return x * 2");
        assert_eq!(n, 1);
        // A bare tail is a statement in Python, not a return.
        let (_, n) = inline_returns_with_syntax("    y = x * 2\n    y", &[""], &PY_LINE);
        assert_eq!(n, 0);
    }

    #[test]
    fn a_go_declaration_inlines_and_a_reassignment_refuses() {
        let (text, n) = inline_returns_with_syntax("x := a + 1\nreturn x", &["go"], &GO_LINE);
        assert_eq!(n, 1);
        assert_eq!(text, "return a + 1");
        let (_, n) = inline_returns_with_syntax("x = a + 1\nreturn x", &["go"], &GO_LINE);
        assert_eq!(n, 0);
    }

    #[test]
    fn a_python_fstring_read_is_code_and_a_plain_string_is_data() {
        let (text, n) = inline_returns_with_syntax(
            "    name = user.name\n    return f\"Hello {name}\"",
            &[""],
            &PY_LINE,
        );
        assert_eq!(n, 1);
        assert_eq!(text, "    return f\"Hello {user.name}\"");
        let (_, n) = inline_returns_with_syntax(
            "    name = user.name\n    return \"Hello name\"",
            &[""],
            &PY_LINE,
        );
        assert_eq!(n, 0);
    }

    #[test]
    fn a_rust_format_string_is_not_an_interpolation() {
        let source = "    let name = user.name;\n    return format!(\"Hello {name}\");";
        let (_, n) = inline_returns_with_locals(source, &["let"]);
        assert_eq!(n, 0);
    }

    #[test]
    fn a_typescript_template_read_is_code() {
        let (text, n) = inline_returns_with_syntax(
            "  const name = user.name;\n  return `Hello ${name}`;",
            &["let", "const", "var"],
            &TS_LINE,
        );
        assert_eq!(n, 1);
        assert_eq!(text, "  return `Hello ${user.name}`;");
    }

    #[test]
    fn a_url_is_not_a_comment_and_a_block_comment_is() {
        let source = "    let url = \"http://a\";\n    return url;";
        let (out, n) = inline_returns(source);
        assert_eq!(n, 1, "{out}");
        assert_eq!(out, "    return \"http://a\";");
        // A real line comment and a block comment both keep the binding.
        let source = "    let url = \"http://a\"; // note\n    return url;";
        assert_eq!(inline_returns(source).1, 0);
        let source = "    let x = 1; /* note */\n    return x;";
        assert_eq!(inline_returns(source).1, 0);
    }

    #[test]
    fn a_call_argument_is_not_a_deferred_position() {
        for next in [
            "    g([n for _ in xs])",
            "    g(n for _ in xs)",
            "    g(lambda: n)",
            "    g(x if c else n)",
            "    g(a && n)",
            "    g(a || n)",
        ] {
            let source = format!("def use():\n    n = read()\n{next}");
            let (text, laws) = inline_call_argument_with_syntax(&source, &[""], &PY_LINE);
            assert_eq!(text, source, "{next}");
            assert_eq!(laws, 0, "{next}");
        }
        // A plain argument still moves.
        let source = "def use():\n    n = 3\n    g(n)";
        let (text, laws) = inline_call_argument_with_syntax(source, &[""], &PY_LINE);
        assert_eq!(text, "def use():\n    g(3)");
        assert_eq!(laws, 1);
    }

    #[test]
    fn a_python_comment_is_not_moved() {
        for source in [
            "    y = x * 2  # note\n    return y",
            "    y = x * 2\n    return y  # note",
        ] {
            let (_, n) = inline_returns_with_syntax(source, &[""], &PY_LINE);
            assert_eq!(n, 0, "{source}");
        }
    }

    #[test]
    fn a_python_two_use_or_annotated_binding_is_kept() {
        let (_, n) =
            inline_returns_with_syntax("    y = x * 2\n    z = y\n    return y", &[""], &PY_LINE);
        assert_eq!(n, 0);
        let (_, n) =
            inline_returns_with_syntax("    y: int = x * 2\n    return y", &[""], &PY_LINE);
        assert_eq!(n, 0);
        let (_, n) =
            inline_returns_with_syntax("    y = (x\n        * 2)\n    return y", &[""], &PY_LINE);
        assert_eq!(n, 0);
    }

    #[test]
    fn a_run_of_bindings_folds_through_the_line_row() {
        // Rust: the row supplies the keyword, the terminator, and the mask.
        let rust = "    let a = 1;\n    let b = 2;\n    return a + b;";
        assert_eq!(
            fold_return_locals_with_syntax(rust, &["let"], &RUST_LINE),
            ("    return 1 + 2;".to_string(), 2)
        );
        // Python: a bare binding with no terminator; the fold law is unchanged.
        let py = "    a = 1\n    b = 2\n    return a + b";
        assert_eq!(
            fold_return_locals_with_syntax(py, &[""], &PY_LINE),
            ("    return 1 + 2".to_string(), 2)
        );
        // A second use, an annotation, a comment, or a split value keeps the run.
        for source in [
            "    a = 1\n    z = a\n    return a",
            "    a: int = 1\n    return a",
            "    a = 1  # note\n    return a",
            "    a = (1\n        + 2)\n    return a",
        ] {
            assert_eq!(
                fold_return_locals_with_syntax(source, &[""], &PY_LINE).1,
                0,
                "{source}"
            );
        }
    }

    #[test]
    fn a_call_argument_moves_through_the_line_row() {
        let rust = "  let width = 3;\n  draw(width);";
        assert_eq!(
            inline_call_argument_with_syntax(rust, &["let"], &RUST_LINE),
            ("  draw(3);".to_string(), 1)
        );
        // Python: a bare binding, one read by a call statement.
        let py = "    x = f()\n    g(x)";
        assert_eq!(
            inline_call_argument_with_syntax(py, &[""], &PY_LINE),
            ("    g(f())".to_string(), 1)
        );
        // A second use, a comment, a split value, a loop header, and a fallible
        // step keep the binding.
        for source in [
            "    x = f()\n    y = x + 1\n    g(x)",
            "    x = f()  # note\n    g(x)",
            "    x = f(\n    )\n    g(x)",
            "    x = items\n    for v in x:",
        ] {
            assert_eq!(
                inline_call_argument_with_syntax(source, &[""], &PY_LINE).1,
                0,
                "{source}"
            );
        }
        let fallible = "  let x = f()?;\n  g(x);";
        assert_eq!(
            inline_call_argument_with_syntax(fallible, &["let"], &RUST_LINE).1,
            0
        );
        // A macro expands at its own site; moving it moves the expansion.
        let macro_step = "  let x = vec![1];\n  g(x);";
        assert_eq!(
            inline_call_argument_with_syntax(macro_step, &["let"], &RUST_LINE).1,
            0
        );
    }

    #[test]
    fn fold_does_not_cross_a_later_binding_that_shadows_its_value() {
        // `a` is the old x: folding it past `x = x + 1` would read the new x.
        for (source, locals, syntax) in [
            (
                "    a = x\n    x = x + 1\n    return a + x",
                &[""][..],
                &PY_LINE,
            ),
            (
                "    let a = x;\n    let x = x + 1;\n    return a + x;",
                &["let"][..],
                &RUST_LINE,
            ),
        ] {
            assert_eq!(
                fold_return_locals_with_syntax(source, locals, syntax).1,
                0,
                "{source}"
            );
        }
    }

    #[test]
    fn a_return_wider_than_the_name_or_one_template_is_kept() {
        // A call, a short-circuit, or a nullish read after the binding would
        // move the binding's effect after, or skip it.
        for source in [
            "  let b = g();\n  return f() + b;",
            "  let b = g();\n  return a && b;",
            "  const b = g();\n  return a ?? b;",
        ] {
            assert_eq!(
                inline_returns_with_locals(source, &["let", "const"]).1,
                0,
                "{source}"
            );
        }
        // The Python shapes that the old broad substitution corrupted: a
        // repeated call, a conditional, a generator, a store target, a
        // comprehension target, a debug spelling, a conversion, a format spec.
        for source in [
            "    y = xs.pop()\n    return [y for _ in range(3)]",
            "    y = v\n    return y if cond else 0",
            "    y = v\n    return (y for _ in range(3))",
            "    y = 1\n    return (y := x + 1)",
            "    y = 1\n    return [z for y in xs]",
            "    y = 'v'\n    return f\"{y=}\"",
            "    item = 'v'\n    return f\"...item={item!r}\"",
            "    y = v\n    return f\"{y:>10}\"",
            "    y = v\n    return f\"{y}{y}\"",
            "    y = v\n    return f\"{y}{other}\"",
            "    y = a or f()\n    return y.strip()",
        ] {
            assert_eq!(
                inline_returns_with_syntax(source, &[""], &PY_LINE).1,
                0,
                "{source}"
            );
        }
    }

    #[test]
    fn a_word_operator_binds_looser_than_member_access() {
        for value in [
            "a or f()",
            "a and f()",
            "not a",
            "a in xs",
            "a is b",
            "a if c else b",
            "a instanceof B",
        ] {
            assert!(top_level_operator(value), "{value}");
            assert!(!primary(value), "{value}");
        }
        // The substitution parenthesizes the value before a member access.
        assert_eq!(
            replace_word_with("y.strip()", "y", "a or f()", &super::PY_LINE),
            Some("(a or f()).strip()".to_string())
        );
        // A value filling a whole assignment RHS needs no parentheses:
        // arithmetic binds tighter than `+=` (emitting them is an
        // unused-parens warning under -D warnings).
        assert_eq!(
            replace_word_with(
                "result.coeffs[k] += coeff;",
                "coeff",
                "T::from_i8(sign) * self.coeffs[i] * other.coeffs[j]",
                &super::RUST_LINE,
            ),
            Some(
                "result.coeffs[k] += T::from_i8(sign) * self.coeffs[i] * other.coeffs[j];"
                    .to_string()
            )
        );
    }

    #[test]
    fn a_python_await_is_carried_not_dropped() {
        let (text, n) =
            inline_returns_with_syntax("    y = await f()\n    return y", &[""], &PY_LINE);
        assert_eq!(text, "    return await f()");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_typescript_tail_is_not_a_return() {
        let (text, n) = inline_returns_with_syntax(
            "  const y = x * 2\n  y",
            &["let", "const", "var"],
            &TS_LINE,
        );
        assert_eq!(n, 0);
        assert!(text.contains("const y"));
        // The explicit TS return still inlines, with or without the semicolon.
        for source in [
            "  const y = x * 2;\n  return y;",
            "  const y = x * 2\n  return y",
        ] {
            let (text, n) = inline_returns_with_syntax(source, &["let", "const", "var"], &TS_LINE);
            assert_eq!(n, 1, "{source}");
            assert!(text.contains("return x * 2"), "{text}");
        }
    }

    #[test]
    fn a_binding_used_twice_is_kept() {
        let (text, n) = inline_returns("  const x = f();\n  g(x);\n  return x;");
        assert_eq!(n, 0);
        assert!(text.contains("const x = f();"));
    }

    #[test]
    fn a_dead_binding_is_dropped() {
        let (text, n) = drop_dead_stores("  let x = 1;\n  let x = 2;\n  return x;");
        assert_eq!(text, "  let x = 2;\n  return x;");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_ternary_value_in_a_member_position_is_parenthesized() {
        // `a ? b : f()` ends in `)`, but it is not a primary: without parens
        // the member access binds to the false branch only.
        let (text, n) = inline_call_argument("  const n = a ? b : f();\n  n.replace(/x/g, \"\");");
        assert_eq!(n, 1, "{text}");
        assert!(text.contains("(a ? b : f()).replace"), "{text}");
    }

    #[test]
    fn a_binary_value_in_a_member_position_is_parenthesized() {
        let (text, n) = inline_call_argument("  const n = a || f();\n  n.g();");
        assert_eq!(n, 1, "{text}");
        assert!(text.contains("(a || f()).g()"), "{text}");
    }

    #[test]
    fn a_qualified_declaration_is_a_binding() {
        // `var` moves when nothing reads the name before it.
        let (text, n) = inline_returns("  var x = f();\n  return x;");
        assert_eq!(n, 1);
        assert_eq!(text, "  return f();");
        // `var` is function-scoped: an earlier read is hoisted.
        let (_, n) = inline_returns("  x = 1;\n  var x = f();\n  return x;");
        assert_eq!(n, 0);
        // A type annotation is a check when the value is already typed.
        let (_, n) = inline_returns("  let x: u64 = value;\n  return x;");
        assert_eq!(n, 1);
        // A numeric literal takes its type from the annotation.
        let (_, n) = inline_returns("  let x: u64 = 5;\n  return x;");
        assert_eq!(n, 0);
        // An empty collection takes its element type from the annotation.
        let (_, n) = inline_returns("  const x: Vec<u8> = vec![];\n  return x;");
        assert_eq!(n, 0);
        // A generic factory's target type is the annotation's.
        let (_, n) = inline_returns("  let x: Vec<u8> = values.collect();\n  return x;");
        assert_eq!(n, 0);
        let (_, n) = inline_returns("  let x: u64 = text.parse()?;\n  return x;");
        assert_eq!(n, 0);
    }

    #[test]
    fn a_call_in_a_while_header_keeps_the_binding() {
        // The header runs every trip: moving `tick(n)` in would repeat it.
        let (_, n) = inline_condition_binding("  const m = tick(n);\n  while (j < m) {");
        assert_eq!(n, 0);
        // A pure value is safe in either header.
        let (_, n) = inline_condition_binding("  const m = n + 1;\n  while (j < m) {");
        assert_eq!(n, 1);
        // An `if` header runs once, so the call may move there.
        let (_, n) = inline_condition_binding("  const m = tick(n);\n  if (j < m) {");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_mutating_read_keeps_the_binding() {
        // `i--` writes to the name; substituting `size | 0` would write to a
        // temporary (`(size | 0)--`), which is not a value position.
        let (text, n) = inline_condition_binding("  let i = size | 0;\n  while (i-- > 0) {");
        assert_eq!(n, 0, "{text}");
        let (text, n) = inline_condition_binding("  let i = 0;\n  while (++i < n) {");
        assert_eq!(n, 0, "{text}");
        let (text, n) = inline_condition_binding("  let i = 0;\n  while (i += 1 < n) {");
        assert_eq!(n, 0, "{text}");
    }

    #[test]
    fn a_read_between_the_writes_keeps_the_binding() {
        let (_, n) = drop_dead_stores("  let x = 1;\n  log(x);\n  let x = 2;");
        assert_eq!(n, 0);
    }

    #[test]
    fn control_flow_between_the_writes_keeps_the_binding() {
        let (_, n) = drop_dead_stores("  let x = 1;\n  if (c) {\n    f();\n  }\n  let x = 2;");
        assert_eq!(n, 0);
    }

    #[test]
    fn a_binding_that_calls_is_kept() {
        // Dropping it would drop the call.
        let (_, n) = drop_dead_stores("  let x = f();\n  let x = 2;");
        assert_eq!(n, 0);
    }

    #[test]
    fn a_different_return_is_kept() {
        let (_, n) = inline_returns("  const x = f();\n  return y;");
        assert_eq!(n, 0);
    }

    #[test]
    fn a_binding_built_into_its_only_field_is_inlined() {
        let (text, n) =
            inline_sole_field("    let bytes = [0; 4];\n    Buffer { bytes }", &TestLex);
        assert_eq!(text, "    Buffer { bytes: [0; 4] }");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_binding_read_once_in_the_next_condition_is_inlined() {
        let (text, n) =
            inline_condition_binding("  let inside = a > 0;\n  if inside { 1 } else { 0 }");
        assert_eq!(text, "  if a > 0 { 1 } else { 0 }");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_condition_name_read_again_is_kept() {
        let (_, n) = inline_condition_binding("  let inside = a > 0;\n  if inside { inside }");
        assert_eq!(n, 0);
    }

    #[test]
    fn the_call_law_inlines_a_single_read() {
        let (text, n) = inline_call_argument("  let width = 3;\n  draw(width);");
        assert_eq!(n, 1);
        assert_eq!(text, "  draw(3);");
        let (_, n) = inline_call_argument("  let width = 3;\n  draw(width, width);");
        assert_eq!(n, 0);
        let (_, n) = inline_call_argument("  let width = 3;\n  width = 4;");
        assert_eq!(n, 0);
        let (_, n) = inline_call_argument("  let width = 3;\n  draw(&mut width);");
        assert_eq!(n, 0);
    }

    #[test]
    fn a_second_read_keeps_the_binding() {
        let (_, n) = inline_sole_field(
            "  let bytes = [0; 4];\n  log(bytes);\n  Buffer { bytes }",
            &TestLex,
        );
        assert_eq!(n, 0);
    }

    #[test]
    fn a_second_field_keeps_the_binding() {
        let (_, n) = inline_sole_field("  let bytes = [0; 4];\n  Buffer { bytes, len }", &TestLex);
        assert_eq!(n, 0);
    }

    #[test]
    fn a_named_field_keeps_the_binding() {
        let (_, n) =
            inline_sole_field("  let bytes = [0; 4];\n  Buffer { bytes: other }", &TestLex);
        assert_eq!(n, 0);
    }

    #[test]
    fn a_ternary_moved_under_a_member_is_parenthesized() {
        let (text, n) =
            inline_condition_binding("  const _alias = a ? b : c;\n  if (path[_alias.length]) {");
        assert_eq!(n, 1);
        assert!(text.contains("path[(a ? b : c).length]"), "{text}");
    }

    #[test]
    fn a_call_moves_only_to_the_same_evaluation_point() {
        // `const n = f(); if (n)` is `if (f())`: one evaluation, same point.
        let (text, n) = inline_condition_binding("  const n = f();\n  if (n) {");
        assert_eq!(n, 1, "{text}");
        assert!(text.contains("if (f())"), "{text}");
        // A short-circuit right side may not run at all.
        let (_, n) = inline_condition_binding("  const n = f();\n  if (a && n) {");
        assert_eq!(n, 0);
        // An arrow defers the read.
        let (_, n) = inline_condition_binding("  const n = f();\n  if (xs.some(v => v > n)) {");
        assert_eq!(n, 0);
        // A call before the read would be reordered.
        let (_, n) = inline_condition_binding("  const n = f();\n  if (g(h(), n)) {");
        assert_eq!(n, 0);
        // A `for … of` iterable is a header: evaluated once, before the loop.
        let (_, n) = inline_condition_binding("  const xs = build();\n  for (const x of xs) {");
        assert_eq!(n, 1);
    }

    #[test]
    fn a_finite_idempotent_loop_collapses_to_one_trip() {
        let mut classes = crate::effect::Declared::new();
        classes.insert("reset", crate::effect::Class::IDEMPOTENT);
        let (text, n) = collapse_loops(
            "  for (let i = 0; i < 4; i++) {\n    reset(x);\n  }\n  return x;",
            &classes,
        );
        assert_eq!(n, 1, "{text}");
        assert_eq!(text, "  reset(x);\n  return x;");
    }

    #[test]
    fn a_zero_trip_loop_is_removed_and_an_unproven_bound_keeps_it() {
        let classes = crate::effect::Declared::new();
        let (text, n) = collapse_loops(
            "  for (let i = 0; i < 0; i++) {\n    reset(x);\n  }\n  return x;",
            &classes,
        );
        assert_eq!(n, 1, "{text}");
        assert_eq!(text, "  return x;");
        // A name is not a trip count.
        let (_, n) = collapse_loops(
            "  for (let i = 0; i < n; i++) {\n    reset(x);\n  }",
            &classes,
        );
        assert_eq!(n, 0);
    }

    #[test]
    fn a_loop_is_kept_when_the_body_reads_the_index_or_observes() {
        let mut classes = crate::effect::Declared::new();
        classes.insert("reset", crate::effect::Class::IDEMPOTENT);
        let (_, n) = collapse_loops(
            "  for (let i = 0; i < 4; i++) {\n    reset(i);\n  }",
            &classes,
        );
        assert_eq!(n, 0);
        classes.insert(
            "log",
            crate::effect::Class::Known(crate::effect::EffectSet {
                idempotent: true,
                observable: true,
                fallible: false,
            }),
        );
        let (_, n) = collapse_loops(
            "  for (let i = 0; i < 4; i++) {\n    log(x);\n  }",
            &classes,
        );
        assert_eq!(n, 0);
    }

    #[test]
    fn a_rust_range_loop_collapses() {
        let mut classes = crate::effect::Declared::new();
        classes.insert("reset", crate::effect::Class::IDEMPOTENT);
        let (text, n) = collapse_loops("    for _ in 0..3 {\n        reset(x);\n    }", &classes);
        assert_eq!(n, 1, "{text}");
        assert_eq!(text, "    reset(x);");
    }

    #[test]
    fn a_discarded_pure_value_is_dead() {
        let mut classes = crate::effect::Declared::new();
        classes.insert("double", crate::effect::Class::PURE);
        let (text, n) = drop_dead_discards("  let _ = double(3);\n  return x;", &classes);
        assert_eq!(n, 1, "{text}");
        assert_eq!(text, "  return x;");
        // A wildcard of an unknown callee is kept.
        let (_, n) = drop_dead_discards("  let _ = other(3);", &classes);
        assert_eq!(n, 0);
        // A used binding is not a discard.
        let (_, n) = drop_dead_discards("  let y = double(3);", &classes);
        assert_eq!(n, 0);
    }

    #[test]
    fn drop_of_a_pure_call_is_dead_but_a_name_is_kept() {
        let mut classes = crate::effect::Declared::new();
        classes.insert("double", crate::effect::Class::PURE);
        let (text, n) = drop_dead_discards("  drop(double(3));", &classes);
        assert_eq!(n, 1, "{text}");
        assert_eq!(text, "");
        // Dropping a name may run a destructor: an effect the law cannot see.
        let (_, n) = drop_dead_discards("  drop(value);", &classes);
        assert_eq!(n, 0);
        let (_, n) = drop_dead_discards("  drop(other(3));", &classes);
        assert_eq!(n, 0);
    }

    #[test]
    fn a_dead_pure_call_is_dropped() {
        let mut classes = crate::effect::Declared::new();
        classes.insert("double", crate::effect::Class::PURE);
        let (text, n) = drop_dead_calls("  double(3);\n  return x;", &classes);
        assert_eq!(n, 1);
        assert_eq!(text, "  return x;");
    }

    #[test]
    fn a_dead_unknown_call_is_kept() {
        // Absence of a class is never purity: the call may log or write.
        let classes = crate::effect::Declared::new();
        let (text, n) = drop_dead_calls("  double(3);", &classes);
        assert_eq!(n, 0);
        assert!(text.contains("double(3);"));
    }

    #[test]
    fn a_used_pure_call_is_kept() {
        let mut classes = crate::effect::Declared::new();
        classes.insert("double", crate::effect::Class::PURE);
        let (_, n) = drop_dead_calls("  let y = double(3);", &classes);
        assert_eq!(n, 0);
    }

    #[test]
    fn a_property_name_is_not_a_binding_read() {
        let (_, n) = inline_condition_binding("  const x = 1;\n  if (obj.x) {");
        assert_eq!(n, 0);
    }

    #[test]
    fn a_non_primary_argument_is_parenthesized() {
        let (text, n) = inline_call_argument("  const n = 1 + 2;\n  draw(n * 3);");
        assert_eq!(n, 1);
        assert_eq!(text, "  draw((1 + 2) * 3);");
    }

    #[test]
    fn a_call_inline_that_overflows_the_line_is_refused() {
        // Two measured shapes, one law: base64 0.22.1 binds a descriptive
        // length and reads it in `cmp::min`, and `docdrift::body_edges` binds
        // `offset` and reads it in an index. Both splices are exact, and both
        // inlined lines overflow the formatter's width. A de-binding that buys
        // no pass and lengthens a line is not a simplification (rules 131/317).
        let body = "        let input_complete_chunks_len = input.len() - (input.len() % MIN_ENCODE_CHUNK_SIZE);\n        let input_chunks_to_encode_len = cmp::min(input_complete_chunks_len, max_input_len);\n";
        let (text, n) = inline_call_argument(body);
        assert_eq!(n, 0);
        assert!(text.contains("let input_complete_chunks_len"), "{text}");
        // Another argument that is a call is an order change: keep the binding.
        let (_, n) = inline_call_argument("  let x = a();\n  g(x, b());");
        assert_eq!(n, 0);
    }

    #[test]
    fn a_value_that_names_its_binding_keeps_it() {
        let (_, n) = inline_sole_field("  let bytes = bytes + 1;\n  Buffer { bytes }", &TestLex);
        assert_eq!(n, 0);
    }
}

/// A search loop is the search it spells: `for x in xs { if c { return
/// Some(x); } } None` is `xs.iter().find(|x| c)`. The returned element keeps
/// the reference its own `Some(x)` names; only an explicit `Some(*x)` copies.
/// The condition must mention no accumulator, and the function's tail is
/// `None` (the search's identity).
pub fn find_loops(text: &str) -> (String, usize) {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let mut at = 0usize;
    let mut found = 0usize;
    while at < lines.len() {
        if let Some((consumed, line)) = find_loop(&lines[at..]) {
            out.push(line);
            found += 1;
            at += consumed;
            continue;
        }
        out.push(lines[at].to_string());
        at += 1;
    }
    (out.join("\n"), found)
}

fn find_loop(window: &[&str]) -> Option<(usize, String)> {
    let loop_rest = window.first()?.trim().strip_prefix("for ")?;
    let (pattern, iter) = loop_rest.split_once(" in ")?;
    let iter = iter.strip_suffix('{')?.trim();
    let condition = window
        .get(1)?
        .trim()
        .strip_prefix("if ")?
        .strip_suffix('{')?
        .trim();
    let step = window.get(2)?.trim().strip_suffix(';')?.trim();
    let pattern = pattern.trim();
    let identifier = |name: &str| {
        !name.is_empty()
            && name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    };
    if !identifier(pattern)
        || condition.is_empty()
        || window.get(3)?.trim() != "}"
        || window.get(4)?.trim() != "}"
        || window.get(5)?.trim() != "None"
        || [condition, step]
            .iter()
            .any(|part| part.contains([';', '{', '}']))
    {
        return None;
    }
    // The returned element: `Some(x)` keeps the reference, `Some(*x)` copies.
    let copied = if step == format!("return Some({pattern})") {
        false
    } else if step == format!("return Some(*{pattern})") {
        true
    } else {
        return None;
    };
    let width = window[0].len() - window[0].trim_start().len();
    let indent = &window[0][..width];
    let copy = if copied { ".copied()" } else { "" };
    Some((
        6,
        format!("{indent}{iter}.iter(){copy}.find(|{pattern}| {condition})"),
    ))
}

#[cfg(test)]
mod inline_soundness_tests {
    use super::replace_word;

    #[test]
    fn a_binding_read_inside_a_closure_argument_is_not_inlined() {
        // The first `(` is `iter()`, whose argument list is empty; the closure
        // is the later `map` argument. Inlining `t0` there recomputes the sum
        // per element.
        let source = "    let t0 = times.iter().sum::<f32>() / n as f32;\n    times.iter().map(|value| value - t0).collect()\n";
        let (_, count) = super::inline_call_argument(source);
        assert_eq!(count, 0, "{source}");
    }

    #[test]
    fn a_binding_read_by_a_later_format_placeholder_is_not_inlined() {
        // `println!(` and its literal are on different lines; the placeholder
        // is a read of `path`.
        let source = "    let path = \"out/x.png\";\n    image::save_buffer(path, &last, w, h);\n    println!(\n        \"saved {path}\",\n        n\n    );\n";
        let (_, count) = super::inline_call_argument(source);
        assert_eq!(count, 0, "{source}");
    }

    #[test]
    fn a_binding_read_after_a_range_is_not_inlined() {
        // The real dzog3d shape: `0..dims[1]` is a range, and the lexer used
        // to swallow `dims` into the number, so the later read was invisible.
        let source = "    let dims = [20usize, 15, 20];\n    let mut complex = f(HolonSupport::new(dims, min, cell)?);\n    for y in 0..dims[1] {\n        complex.insert(y);\n    }\n";
        let (_, count) = super::inline_call_argument(source);
        assert_eq!(count, 0, "{source}");
    }

    #[test]
    fn a_binding_that_reads_a_moved_collection_is_not_inlined() {
        // `samples.into_iter()` moves the collection before the inlined
        // `samples.len()` is read.
        let source = "    let stride = samples.len().div_ceil(max_points);\n    samples = samples.into_iter().step_by(stride).collect();\n";
        let (_, count) = super::inline_call_argument(source);
        assert_eq!(count, 0, "{source}");
    }

    #[test]
    fn a_name_inside_a_format_literal_is_not_a_use() {
        // A substitution inside a string rewrites the text, not the program:
        // `format!("…{verb}…")` is not a read of `verb`.
        assert_eq!(replace_word("format!(\"{verb}\")", "verb", "any"), None);
        // A code position still rewrites.
        assert_eq!(
            replace_word("let x = verb;", "verb", "any").as_deref(),
            Some("let x = any;")
        );
    }
}

#[cfg(test)]
mod dead_store_tests {
    #[test]
    fn a_deliberate_discard_is_not_a_dead_store() {
        let source = "    let largest = windows.iter().max_by_key(|w| w.area).copied();\n    let _ = largest;\n    return 0;\n";
        let (out, count) = super::drop_dead_stores(source);
        assert_eq!(count, 0, "{out}");
        assert!(out.contains("let _ = largest;"), "{out}");
    }

    #[test]
    fn a_shadowed_binding_is_still_a_dead_store() {
        let source = "    let width = 1;\n    let width = 2;\n    return width;\n";
        let (out, count) = super::drop_dead_stores(source);
        assert_eq!(count, 1, "{out}");
        assert_eq!(
            out.lines()
                .filter(|line| line.contains("let width"))
                .count(),
            1,
            "{out}"
        );
    }
}

#[cfg(test)]
mod fold_tests {
    use super::{
        CountCertificate, FoldCertificate, KeyHistogramCertificate, MapCountCertificate,
        RescanCertificate, SumCertificate,
    };

    // The engine is process-free. These engine tests exercise the guards and
    // the emission with a fixture certificate; the compiled proof and the
    // mutant kill live at the adapter boundary (`rheo-rust/tests/text_oracle.rs`).
    fn fold_loops(text: &str) -> (String, usize) {
        super::fold_loops_with(text, || {
            Some(FoldCertificate {
                cases: 1,
                mutants: 1,
            })
        })
    }
    fn two_pass_counts(text: &str) -> (String, usize) {
        super::two_pass_counts_with(text, || {
            Some(CountCertificate {
                cases: 1,
                mutants: 1,
            })
        })
    }
    fn fused_sums(text: &str) -> (String, usize) {
        super::fused_sums_with(text, || {
            Some(SumCertificate {
                cases: 1,
                mutants: 1,
            })
        })
    }
    fn rescan_to_histogram(text: &str) -> (String, usize) {
        super::rescan_with(text, || {
            Some(RescanCertificate {
                cases: 1,
                mutants: 1,
            })
        })
    }
    fn map_count(text: &str) -> (String, usize) {
        super::map_count_with(
            text,
            || {
                Some(MapCountCertificate {
                    cases: 1,
                    mutants: 1,
                })
            },
            super::map_count_proved,
        )
    }
    #[test]
    fn a_disabled_fold_certificate_refuses_the_numeric_fold() {
        let source = "    let mut sum = 0.0f32;\n    for &v in &values {\n        sum += v * v;\n    }\n    sum\n";
        let (out, count) = super::fold_loops_with(source, || None);
        assert_eq!(count, 0, "{out}");
        assert!(out.contains("for &v in"), "{out}");
        let (_, count) = fold_loops(source);
        assert_eq!(count, 1);
    }

    #[test]
    fn a_guarded_projected_accumulation_is_the_reduction_it_spells() {
        let source = "    let mut sum = 0;\n    for item in items {\n        if item.cents > 0 {\n            sum += item.cents;\n        }\n    }\n    sum\n";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert_eq!(
            folded,
            "    items.iter().filter(|item| item.cents > 0).map(|item| item.cents).sum()"
        );
    }

    #[test]
    fn a_guarded_copy_sum_keeps_the_copied_element() {
        let source = "    let mut sum = 0;\n    for value in values {\n        if *value > 0 {\n            sum += value;\n        }\n    }\n    sum\n";
        let (folded, _) = fold_loops(source);
        assert_eq!(
            folded,
            "    values.iter().copied().filter(|value| *value > 0).sum()"
        );
    }

    #[test]
    fn a_guarded_destructured_sum_binds_the_filter_reference() {
        let source = "    let mut sum = 0;\n    for &value in values {\n        if value > 0 {\n            sum += value;\n        }\n    }\n    sum\n";
        let (folded, _) = fold_loops(source);
        assert_eq!(
            folded,
            "    values.iter().copied().filter(|&value| value > 0).sum()"
        );
    }

    #[test]
    fn an_unguarded_projection_is_a_map_then_a_reduction() {
        let source = "    let mut total = 0;\n    for item in items {\n        total += item.abs();\n    }\n    total\n";
        let (folded, _) = fold_loops(source);
        assert_eq!(folded, "    items.iter().map(|item| item.abs()).sum()");
    }

    #[test]
    fn a_plain_accumulator_keeps_its_copied_form() {
        let source = "    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n";
        let (folded, _) = fold_loops(source);
        assert_eq!(folded, "    values.iter().copied().sum()");
    }

    #[test]
    fn a_fold_over_an_iterator_expression_is_not_reiterated() {
        let source = "    let mut volume = 1.0;\n    for axis in self.dx.iter().take(self.rank as usize) {\n        volume *= *axis;\n    }\n    volume\n";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert!(
            !folded.contains(".take(self.rank as usize).iter()"),
            "{folded}"
        );
        assert!(
            folded.contains("(self.dx.iter().take(self.rank as usize))"),
            "{folded}"
        );
    }

    #[test]
    fn a_fold_over_a_range_keeps_the_range_binding() {
        let source = "    let mut volume = 1;\n    for axis in 0..3 {\n        if self.dims[axis] > 1 {\n            volume *= self.dims[axis];\n        }\n    }\n    volume\n";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert!(folded.contains("(0..3)"), "{folded}");
        assert!(!folded.contains("0..3.iter()"), "{folded}");
    }

    #[test]
    fn a_search_loop_is_the_search_it_spells() {
        let source = "    for item in items {\n        if item.cents < 0 {\n            return Some(item);\n        }\n    }\n    None\n";
        let (found, count) = super::find_loops(source);
        assert_eq!(count, 1, "{found}");
        assert_eq!(found, "    items.iter().find(|item| item.cents < 0)");
    }

    #[test]
    fn a_copied_search_copies_the_element() {
        let source = "    for value in values {\n        if *value > 2 {\n            return Some(*value);\n        }\n    }\n    None\n";
        let (found, _) = super::find_loops(source);
        assert_eq!(found, "    values.iter().copied().find(|value| *value > 2)");
    }

    #[test]
    fn a_search_that_returns_a_different_value_is_not_the_law() {
        let source = "    for item in items {\n        if item.cents < 0 {\n            return Some(item.cents);\n        }\n    }\n    None\n";
        assert_eq!(super::find_loops(source).1, 0);
    }

    #[test]
    fn a_seed_that_is_not_the_identity_is_not_a_fold() {
        let source = "    let mut sum = 1;\n    for item in items {\n        if item.cents > 0 {\n            sum += item.cents;\n        }\n    }\n    sum\n";
        assert_eq!(fold_loops(source).1, 0);
    }

    /// The law's output is the C7.129 histogram, whose bit-identical result the
    /// dzog3d differential grid proves. The guard is exact: a different
    /// predicate or accumulator refuses.
    #[test]
    fn a_per_class_rescan_is_one_histogram() {
        let source = concat!(
            "    let mut sum = 0.0;\n",
            "    let mut used = 0;\n",
            "    for class in 0..classes {\n",
            "        let intersection = a\n",
            "            .iter()\n",
            "            .zip(b.iter())\n",
            "            .filter(|(a, b)| **a == class && **b == class)\n",
            "            .count();\n",
            "        let union = a\n",
            "            .iter()\n",
            "            .zip(b.iter())\n",
            "            .filter(|(a, b)| **a == class || **b == class)\n",
            "            .count();\n",
            "        if union > 0 {\n",
            "            sum += intersection as f64 / union as f64;\n",
            "            used += 1;\n",
            "        }\n",
            "    }",
        );
        let expected = concat!(
            "    let mut intersection = vec![0usize; classes as usize];\n",
            "    let mut union = vec![0usize; classes as usize];\n",
            "    for (left, right) in a.iter().zip(b.iter()) {\n",
            "        if let Some(slot) = union.get_mut(*left as usize) {\n",
            "            *slot += 1;\n",
            "        }\n",
            "        if right != left {\n",
            "            if let Some(slot) = union.get_mut(*right as usize) {\n",
            "                *slot += 1;\n",
            "            }\n",
            "        }\n",
            "        if left == right {\n",
            "            if let Some(slot) = intersection.get_mut(*left as usize) {\n",
            "                *slot += 1;\n",
            "            }\n",
            "        }\n",
            "    }\n",
            "    let mut sum = 0.0;\n",
            "    let mut used = 0;\n",
            "    for class in 0..classes as usize {\n",
            "        if union[class] > 0 {\n",
            "            sum += intersection[class] as f64 / union[class] as f64;\n",
            "            used += 1;\n",
            "        }\n",
            "    }",
        );
        let (out, n) = rescan_to_histogram(source);
        assert_eq!(n, 1);
        assert_eq!(out, expected);
    }

    #[test]
    fn a_rescan_with_a_different_predicate_is_refused() {
        let source = concat!(
            "    let mut sum = 0.0;\n",
            "    let mut used = 0;\n",
            "    for class in 0..classes {\n",
            "        let intersection = a\n",
            "            .iter()\n",
            "            .zip(b.iter())\n",
            "            .filter(|(a, b)| **a == class || **b == class)\n",
            "            .count();\n",
            "        let union = a\n",
            "            .iter()\n",
            "            .zip(b.iter())\n",
            "            .filter(|(a, b)| **a == class || **b == class)\n",
            "            .count();\n",
            "        if union > 0 {\n",
            "            sum += intersection as f64 / union as f64;\n",
            "            used += 1;\n",
            "        }\n",
            "    }",
        );
        assert_eq!(rescan_to_histogram(source).1, 0);
    }

    /// The six sums over `pairs` in `dzog3d/.../combined_gate.rs` are one
    /// pass. Each accumulator keeps its source order, so every value is
    /// bit-identical; only the number of traversals changes.
    #[test]
    fn a_sum_run_is_one_pass() {
        let source = concat!(
            "let sf: f64 = pairs.iter().map(|(f, _)| *f).sum();\n",
            "let sr: f64 = pairs.iter().map(|(_, r)| *r).sum();\n",
            "let sfr: f64 = pairs.iter().map(|(f, r)| *f * *r).sum();\n",
            "let srr: f64 = pairs.iter().map(|(_, r)| *r * *r).sum();\n",
            "let sff: f64 = pairs.iter().map(|(f, _)| *f * *f).sum();\n",
            "let raw: f64 = pairs.iter().map(|(f, r)| (f - r).abs()).sum();",
        );
        let expected = concat!(
            "let mut sf = 0.0;\n",
            "let mut sr = 0.0;\n",
            "let mut sfr = 0.0;\n",
            "let mut srr = 0.0;\n",
            "let mut sff = 0.0;\n",
            "let mut raw = 0.0;\n",
            "for (f, r) in pairs.iter() {\n",
            "    sf += *f;\n",
            "    sr += *r;\n",
            "    sfr += *f * *r;\n",
            "    srr += *r * *r;\n",
            "    sff += *f * *f;\n",
            "    raw += (f - r).abs();\n",
            "}",
        );
        let (out, n) = fused_sums(source);
        assert_eq!(n, 1);
        assert_eq!(out, expected);
    }

    #[test]
    fn a_disabled_sum_certificate_refuses_the_fusion() {
        let source = concat!(
            "let sf: f64 = pairs.iter().map(|(f, _)| *f).sum();\n",
            "let sr: f64 = pairs.iter().map(|(_, r)| *r).sum();",
        );
        let (out, count) = super::fused_sums_with(source, || None);
        assert_eq!(count, 0, "{out}");
        assert!(out.contains("let sf"), "{out}");
        let (_, count) = fused_sums(source);
        assert_eq!(count, 1);
    }

    #[test]
    fn a_sum_run_over_different_collections_is_refused() {
        let source = concat!(
            "let a: f64 = xs.iter().map(|(x, _)| *x).sum();\n",
            "let b: f64 = ys.iter().map(|(_, y)| *y).sum();",
        );
        assert_eq!(fused_sums(source).1, 0);
    }

    #[test]
    fn a_sum_run_with_a_field_name_conflict_is_refused() {
        let source = concat!(
            "let a: f64 = pairs.iter().map(|(f, _)| *f).sum();\n",
            "let b: f64 = pairs.iter().map(|(g, _)| *g).sum();",
        );
        assert_eq!(fused_sums(source).1, 0);
    }

    #[test]
    fn adjacent_counts_are_one_pass() {
        let source = concat!(
            "let accepted = rows.iter().filter(|row| row.status == \"accepted\").count();\n",
            "let rejected = rows.iter().filter(|row| row.status == \"rejected\").count();",
        );
        let (out, n) = two_pass_counts(source);
        assert_eq!(n, 1);
        assert_eq!(
            out,
            concat!(
                "let mut accepted = 0usize;\n",
                "let mut rejected = 0usize;\n",
                "for row in rows.iter() {\n",
                "    if row.status == \"accepted\" { accepted += 1; }\n",
                "    if row.status == \"rejected\" { rejected += 1; }\n",
                "}",
            )
        );
    }

    /// A per-key count rescan is one histogram pass, not one scan per key.
    #[test]
    fn a_per_key_count_rescan_is_one_histogram() {
        let source = "    for &grade in grades {\n        let expected_count = expected(grade);\n        let actual_count = blades\n            .iter()\n            .filter(|b| b.count_ones() as usize == grade)\n            .count();\n        if actual_count != expected_count {\n            return false;\n        }\n    }\n    true";
        let (out, n) = super::key_count_histogram_with(source, || {
            Some(KeyHistogramCertificate {
                cases: 1,
                mutants: 1,
            })
        });
        assert_eq!(n, 1, "{out}");
        assert!(
            out.contains("let mut by_grade = std::collections::BTreeMap::new();"),
            "{out}"
        );
        assert!(out.contains("for &b in blades.iter()"), "{out}");
        assert!(
            out.contains("*by_grade.entry(b.count_ones() as usize).or_insert(0usize) += 1;"),
            "{out}"
        );
        assert!(
            out.contains("let actual_count = by_grade.get(&grade).copied().unwrap_or(0);"),
            "{out}"
        );
        assert!(
            out.contains("let expected_count = expected(grade);"),
            "{out}"
        );
        assert!(out.contains("return false;"), "{out}");
    }

    #[test]
    fn a_disabled_key_histogram_certificate_refuses_the_rescan() {
        let source = "    for &grade in grades {\n        let actual_count = blades.iter().filter(|b| b.count_ones() as usize == grade).count();\n        total += actual_count;\n    }\n    total";
        let (out, n) = super::key_count_histogram_with(source, || None);
        assert_eq!(n, 0, "{out}");
        assert!(out.contains("let actual_count = blades.iter()"), "{out}");
    }

    /// A filter over `iter()` passes `&Item`, so `|&&m|` is the common
    /// destructuring spelling. The fused loop binds `Item`, so one reference
    /// belongs to the closure; the emitted binder keeps the destructured name.
    #[test]
    fn a_reference_pattern_count_run_fuses() {
        let source = concat!(
            "let p = self.metrics.iter().filter(|&&m| m == 1).count();\n",
            "let q = self.metrics.iter().filter(|&&m| m == -1).count();\n",
            "let r = self.metrics.iter().filter(|&&m| m == 0).count();",
        );
        let (out, n) = two_pass_counts(source);
        assert_eq!(n, 1, "{out}");
        assert!(out.contains("for &m in self.metrics.iter()"), "{out}");
        assert!(out.contains("if m == 1 { p += 1; }"), "{out}");
        assert!(out.contains("if m == -1 { q += 1; }"), "{out}");
        assert!(out.contains("if m == 0 { r += 1; }"), "{out}");
    }

    /// The identity the count fusion states: every bit vector of length 0..=6
    /// gives the same two counts in one loop as in two filtered passes. This
    /// is the live oracle for the law class; the text test pins the spelling
    /// and the crate check proves the emitted text compiles.

    #[test]
    fn the_fused_emitter_reuses_the_binding_names() {
        let source = "let accepted = rows.iter().filter(|row| row.ok).count();\nlet rejected = rows.iter().filter(|row| !row.ok).count();";
        let (term, guards) = super::count_run_site(source).expect("site");
        let mut graph = super::egraph::EGraph::new();
        let root = graph.add(&term);
        assert_eq!(graph.saturate_fusion(guards, 8), 1);
        let extracted = graph.extract(root).expect("extract");
        assert_eq!(
            super::emit_fused_counts(&extracted, "").expect("the fused term emits"),
            concat!(
                "let mut accepted = 0usize;\n",
                "let mut rejected = 0usize;\n",
                "for row in rows.iter() {\n",
                "    if row.ok { accepted += 1; }\n",
                "    if !row.ok { rejected += 1; }\n",
                "}",
            )
        );
    }

    #[test]
    fn a_mapped_count_is_the_bare_count() {
        let source = "let n = xs.iter().map(|x| x + 1).count();";
        let (out, count) = map_count(source);
        assert_eq!(count, 1, "{out}");
        assert_eq!(out, "let n = xs.iter().count();");
        let (out, count) = super::map_count_with(source, super::map_count_certificate, |_| false);
        assert_eq!(count, 0, "the proof is load-bearing: {out}");
        let impure = "let n = xs.iter().map(|x| f(x)).count();";
        assert_eq!(map_count(impure).1, 0, "a call is not a pure map");
    }

    #[test]
    fn a_two_count_run_projects_to_a_fold_pair() {
        let source = "let accepted = rows.iter().filter(|row| row.ok).count();\nlet rejected = rows.iter().filter(|row| !row.ok).count();";
        let (term, guards) =
            crate::optimize::fold_pair_site(source).expect("the run is a fold pair");
        let key = term.key();
        assert!(key.starts_with("\"pair\"("), "{key}");
        assert_eq!(key.matches("fold(").count(), 2, "{key}");
        assert_eq!(key.matches("filter_expr").count(), 2, "{key}");
        assert!(guards.all());
    }

    #[test]
    fn a_fold_pair_needs_adjacency_and_one_collection() {
        let apart = "let accepted = rows.iter().filter(|row| row.ok).count();\nlet n = rows.len();\nlet rejected = rows.iter().filter(|row| !row.ok).count();";
        assert!(crate::optimize::fold_pair_site(apart).is_none());
        let other = "let accepted = rows.iter().filter(|row| row.ok).count();\nlet rejected = other.iter().filter(|row| !row.ok).count();";
        assert!(crate::optimize::fold_pair_site(other).is_none());
    }

    #[test]
    fn a_two_sum_run_projects_to_a_fold_pair() {
        let source = "let sf: f64 = pairs.iter().map(|(f, _)| *f).sum();\nlet sr: f64 = pairs.iter().map(|(_, r)| *r).sum();";
        let (term, guards) =
            crate::optimize::sum_pair_site(source).expect("the run is a fold pair");
        let key = term.key();
        assert!(key.starts_with("\"pair\"("), "{key}");
        assert_eq!(key.matches("fold(").count(), 2, "{key}");
        assert_eq!(key.matches("\"sum\"").count(), 2, "{key}");
        assert!(guards.all());
    }

    #[test]
    fn a_sum_pair_needs_one_collection_and_compatible_fields() {
        let other = "let sf: f64 = pairs.iter().map(|(f, _)| *f).sum();\nlet sr: f64 = other.iter().map(|(_, r)| *r).sum();";
        assert!(crate::optimize::sum_pair_site(other).is_none());
        let conflict = "let a: f64 = pairs.iter().map(|(f, _)| *f).sum();\nlet b: f64 = pairs.iter().map(|(g, _)| *g).sum();";
        assert!(crate::optimize::sum_pair_site(conflict).is_none());
    }

    #[test]
    fn a_run_without_the_fusion_proof_refuses() {
        let counts = "let accepted = rows.iter().filter(|row| row.ok).count();\nlet rejected = rows.iter().filter(|row| !row.ok).count();";
        let certify = || {
            Some(CountCertificate {
                cases: 1,
                mutants: 1,
            })
        };
        let (_, count) = super::two_pass_counts_with_proof(counts, certify, |_| false);
        assert_eq!(count, 0, "a text-only certificate is not the fusion proof");
        let (_, count) = super::two_pass_counts_with_proof(counts, certify, |_| true);
        assert_eq!(count, 1);

        let sums = "let sf: f64 = pairs.iter().map(|(f, _)| *f).sum();\nlet sr: f64 = pairs.iter().map(|(_, r)| *r).sum();";
        let certify = || {
            Some(SumCertificate {
                cases: 1,
                mutants: 1,
            })
        };
        let (_, count) = super::fused_sums_with_proof(sums, certify, |_| false);
        assert_eq!(count, 0);
        let (_, count) = super::fused_sums_with_proof(sums, certify, |_| true);
        assert_eq!(count, 1);
    }

    #[test]
    fn the_fusion_proof_covers_an_adjacent_pair_in_a_longer_run() {
        let source = "let accepted = rows.iter().filter(|row| row.ok).count();\nlet rejected = rows.iter().filter(|row| !row.ok).count();\nlet pending = rows.iter().filter(|row| row.pending).count();";
        assert!(super::fusion_proved(source));
        assert!(!super::fusion_proved(
            "let accepted = rows.iter().filter(|row| row.ok).count();\nlet n = rows.len();"
        ));
    }

    #[test]
    fn the_count_fusion_is_a_differential_identity() {
        for len in 0..=6u32 {
            for mask in 0..(1u32 << len) {
                let bits: Vec<(bool, bool)> = (0..len)
                    .map(|i| {
                        (
                            mask & (1 << i) != 0,
                            mask & (1 << (len - 1 - (i % len.max(1)))) != 0,
                        )
                    })
                    .collect();
                let field = bits.iter().filter(|(a, _)| *a).count();
                let stale = bits.iter().filter(|(_, b)| *b).count();
                let (mut fused_field, mut fused_stale) = (0usize, 0usize);
                for (a, b) in &bits {
                    if *a {
                        fused_field += 1;
                    }
                    if *b {
                        fused_stale += 1;
                    }
                }
                assert_eq!((field, stale), (fused_field, fused_stale));
            }
        }
    }

    #[test]
    fn a_disabled_count_certificate_refuses_the_fusion() {
        let source = concat!(
            "let accepted = rows.iter().filter(|row| row.status == \"accepted\").count();\n",
            "let rejected = rows.iter().filter(|row| row.status == \"rejected\").count();",
        );
        // No certificate, no fusion: the live oracle is load-bearing.
        let (out, count) = super::two_pass_counts_with(source, || None);
        assert_eq!(count, 0, "{out}");
        assert!(out.contains("let accepted"), "{out}");
        // The production certificate fuses.
        let (_, count) = two_pass_counts(source);
        assert_eq!(count, 1);
    }

    #[test]
    fn counts_over_different_collections_are_refused() {
        let source = concat!(
            "let a = xs.iter().filter(|x| *x > 0).count();\n",
            "let b = ys.iter().filter(|y| *y < 0).count();",
        );
        assert_eq!(two_pass_counts(source).1, 0);
    }

    #[test]
    fn a_disabled_rescan_certificate_refuses_the_histogram() {
        let source = concat!(
            "    let mut sum = 0.0;\n",
            "    let mut used = 0;\n",
            "    for class in 0..classes {\n",
            "        let intersection = a\n",
            "            .iter()\n",
            "            .zip(b.iter())\n",
            "            .filter(|(a, b)| **a == class && **b == class)\n",
            "            .count();\n",
            "        let union = a\n",
            "            .iter()\n",
            "            .zip(b.iter())\n",
            "            .filter(|(a, b)| **a == class || **b == class)\n",
            "            .count();\n",
            "        if union > 0 {\n",
            "            sum += intersection as f64 / union as f64;\n",
            "            used += 1;\n",
            "        }\n",
            "    }",
        );
        let (out, count) = super::rescan_with(source, || None);
        assert_eq!(count, 0, "{out}");
        assert!(out.contains("for class in 0..classes"), "{out}");
        let (_, count) = rescan_to_histogram(source);
        assert_eq!(count, 1);
    }

    #[test]
    fn a_method_count_predicate_is_refused() {
        let source = concat!(
            "let a = xs.iter().filter(|x| x.is_some()).count();\n",
            "let b = xs.iter().filter(|x| x.is_none()).count();",
        );
        assert_eq!(two_pass_counts(source).1, 0);
    }

    #[test]
    fn an_argmin_loop_is_a_min_by() {
        let source = "        let mut best = 0usize;\n        let mut distance = f64::INFINITY;\n        for (index, sample) in self.times.iter().enumerate() {\n            let d = (sample - time).abs();\n            if d < distance {\n                distance = d;\n                best = index;\n            }\n        }\n        self.offsets[best]";
        let (out, n) = super::argmin_loop(source);
        assert_eq!(n, 1, "{out}");
        assert!(out.contains(".min_by("), "{out}");
        assert!(
            out.contains(".map(|(index, sample)| (index, (sample - time).abs()))"),
            "{out}"
        );
        assert!(
            out.contains(".filter(|(_, d)| *d < f64::INFINITY)"),
            "{out}"
        );
        assert!(out.contains("partial_cmp(b).unwrap()"), "{out}");
        assert!(out.contains("self.offsets[best]"), "{out}");
        assert!(!out.contains("for ("), "{out}");
    }

    #[test]
    fn an_argmin_keeps_the_first_tie_and_a_nan_never_wins() {
        // The law's comparator must equal the loop on ties, NaN, and empty.
        fn original(times: &[f64], time: f64) -> usize {
            let mut best = 0usize;
            let mut distance = f64::INFINITY;
            for (index, sample) in times.iter().enumerate() {
                let d = (sample - time).abs();
                if d < distance {
                    distance = d;
                    best = index;
                }
            }
            best
        }
        fn rewritten(times: &[f64], time: f64) -> usize {
            times
                .iter()
                .enumerate()
                .map(|(index, sample)| (index, (sample - time).abs()))
                .filter(|(_, d)| *d < f64::INFINITY)
                .min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap())
                .map(|(index, _)| index)
                .unwrap_or(0)
        }
        let nan = f64::NAN;
        let inf = f64::INFINITY;
        let cases: &[&[f64]] = &[
            &[],
            &[0.0],
            &[2.0, 1.0, 1.0],
            &[1.0, 1.0, 1.0],
            &[nan, 0.0],
            &[0.0, nan],
            &[0.0, nan, 0.5],
            &[nan, nan],
            &[nan, 1.0, nan, 1.0],
            &[-0.0, 0.0],
            &[0.0, -0.0],
            // The seed is `+INFINITY`, so `d == +INFINITY` never wins:
            // `[NaN, 1e308]` at `time = -1e308` stays at `best = 0`.
            &[nan, inf],
            &[inf, nan],
            &[nan, 1.0e308],
            &[inf, inf],
        ];
        for times in cases {
            for time in [0.0, 0.5, 1.0, -1.0, -1.0e308, nan, inf] {
                assert_eq!(
                    original(times, time),
                    rewritten(times, time),
                    "times={times:?} time={time}"
                );
            }
        }
    }

    #[test]
    fn an_argmin_that_keeps_its_sentinel_is_not_rewritten() {
        let prefix = "        let mut best = 0usize;\n        let mut distance = f64::INFINITY;\n        for (index, sample) in self.times.iter().enumerate() {\n            let d = (sample - time).abs();\n            if d < distance {\n                distance = d;\n                best = index;\n            }\n        }\n";
        // The removed binding is read after the loop.
        assert_eq!(
            super::argmin_loop(&format!("{prefix}        return distance;")).1,
            0
        );
        // `best` loses its `mut`, so a later write would not compile.
        assert_eq!(
            super::argmin_loop(&format!("{prefix}        best = 7;")).1,
            0
        );
        // An assignment inside the key is not a pure key.
        let keyed = "        let mut best = 0usize;\n        let mut distance = f64::INFINITY;\n        for (index, sample) in self.times.iter().enumerate() {\n            let d = {{ total = total + 1; sample.abs() }};\n            if d < distance {\n                distance = d;\n                best = index;\n            }\n        }\n        self.offsets[best]";
        assert_eq!(super::argmin_loop(keyed).1, 0);
    }

    #[test]
    fn an_argmin_key_cannot_read_the_removed_sentinel() {
        // `distance` is the running minimum; the rewrite removes the binding,
        // so a key that reads it is a different body and refuses.
        let source = "        let mut best = 0usize;\n        let mut distance = f64::INFINITY;\n        for (index, sample) in self.times.iter().enumerate() {\n            let d = (sample - distance).abs();\n            if d < distance {\n                distance = d;\n                best = index;\n            }\n        }\n        self.offsets[best]";
        assert_eq!(super::argmin_loop(source).1, 0);
    }

    #[test]
    fn an_argmin_does_not_capture_a_free_key_name() {
        // The key reads an outer `a`; the map binds only the source's own
        // `index`/`sample`, and the comparator binds only the precomputed
        // distances, so `a` is never shadowed.
        let source = "        let mut best = 0usize;\n        let mut distance = f64::INFINITY;\n        for (index, sample) in self.times.iter().enumerate() {\n            let d = (sample - a).abs();\n            if d < distance {\n                distance = d;\n                best = index;\n            }\n        }\n        self.offsets[best]";
        let (out, n) = super::argmin_loop(source);
        assert_eq!(n, 1, "{out}");
        assert!(out.contains("(sample - a).abs()"), "{out}");
    }

    #[test]
    fn a_return_and_binding_row_is_token_derived() {
        let (out, n) =
            super::inline_returns_with_syntax("let x = 1;\nreturn x;", &["let"], &super::RUST_LINE);
        assert_eq!((out.as_str(), n), ("return 1;", 1));
        let (out, n) =
            super::inline_returns_with_syntax("let x = 1\nreturn x", &["let"], &super::TS_LINE);
        assert_eq!((out.as_str(), n), ("return 1", 1));
        let (out, n) = super::inline_returns_with_syntax("x = 1\nreturn x", &[""], &super::PY_LINE);
        assert_eq!((out.as_str(), n), ("return 1", 1));
        let (_, n) = super::inline_returns_with_syntax(
            "x = 1\nreturn x",
            &["let", "const", "var"],
            &super::TS_LINE,
        );
        assert_eq!(n, 0, "a bare assignment is not a TS local");
        let (out, n) =
            super::inline_returns_with_syntax("let x = 1;\nx", &["let"], &super::RUST_LINE);
        assert_eq!((out.as_str(), n), ("1", 1), "a Rust bare tail is a return");
        let (_, n) = super::inline_returns_with_syntax("let x = 1\nx", &["let"], &super::TS_LINE);
        assert_eq!(n, 0, "a TS bare tail is not a return");
    }

    #[test]
    fn a_deferred_argument_is_a_token_not_a_substring() {
        let deferred = |line, name, syntax| super::argument_is_deferred(line, name, syntax);
        assert!(!deferred("g(n)", "n", &super::RUST_LINE));
        assert!(deferred("g([n for _ in xs])", "n", &super::PY_LINE));
        assert!(deferred("g(lambda: n)", "n", &super::PY_LINE));
        assert!(deferred("g(a && n)", "n", &super::RUST_LINE));
        assert!(deferred("g(a or n)", "n", &super::PY_LINE));
        assert!(deferred("g(x if c else n)", "n", &super::PY_LINE));
        assert!(deferred("g((n := read()))", "n", &super::PY_LINE));
        assert!(!deferred("g(f(\"n\"))", "n", &super::RUST_LINE));
        assert!(!deferred("g(obj.n)", "n", &super::RUST_LINE));
        assert!(deferred("g(|x| n)", "n", &super::RUST_LINE));
    }

    #[test]
    fn a_substitution_respects_interpolation_tokens() {
        let replace =
            |text, name, value, syntax| super::replace_word_with(text, name, value, syntax);
        assert_eq!(
            replace("g(name)", "name", "1", &super::RUST_LINE),
            Some("g(1)".to_string())
        );
        assert_eq!(replace("g(\"name\")", "name", "1", &super::RUST_LINE), None);
        assert_eq!(replace("g(obj.name)", "name", "1", &super::RUST_LINE), None);
        assert_eq!(
            replace("g(format!(\"{name}\"))", "name", "1", &super::RUST_LINE),
            None
        );
        assert_eq!(
            replace("g(f\"{name}\")", "name", "1", &super::PY_LINE),
            Some("g(f\"{1}\")".to_string())
        );
        assert_eq!(
            replace("g(f\"{name:x}\")", "name", "1", &super::PY_LINE),
            None
        );
        assert_eq!(
            replace("g(f\"{name=}\")", "name", "1", &super::PY_LINE),
            None
        );
        assert_eq!(
            replace("g(`x${name}`)", "name", "1", &super::TS_LINE),
            Some("g(`x${1}`)".to_string())
        );
        assert_eq!(
            replace("g({ name: 1 })", "name", "1", &super::TS_LINE),
            None
        );
        assert_eq!(replace("g({ name })", "name", "1", &super::TS_LINE), None);
    }

    #[test]
    fn a_whole_value_is_delimited_by_tokens() {
        let whole = |value, syntax| super::whole_value(value, syntax);
        assert!(whole("(a + b)", &super::RUST_LINE));
        assert!(!whole("(a + b", &super::RUST_LINE));
        assert!(!whole("a)", &super::RUST_LINE));
        assert!(whole("f(\")\")", &super::RUST_LINE));
        assert!(whole("[0; 4]", &super::RUST_LINE));
        assert!(!whole("a +", &super::RUST_LINE));
        assert!(!whole("a,", &super::RUST_LINE));
        assert!(whole(r#"`${f(")")}`"#, &super::TS_LINE));
        assert!(!whole(r#"`${(}`"#, &super::TS_LINE));
    }

    #[test]
    fn a_mention_is_a_token_not_a_substring() {
        let count = |line, name, syntax| super::mention_count_with(line, name, syntax);
        assert_eq!(count("let s = \"name\";", "name", &super::RUST_LINE), 0);
        assert_eq!(count("format!(\"{name}\")", "name", &super::RUST_LINE), 1);
        assert_eq!(count("format!(\"{}\", name)", "name", &super::RUST_LINE), 1);
        assert_eq!(count("obj.name", "name", &super::RUST_LINE), 0);
        assert_eq!(count("// name", "name", &super::RUST_LINE), 0);
        assert_eq!(count("name + 1", "name", &super::RUST_LINE), 1);
        assert_eq!(count("f\"{name}\"", "name", &super::PY_LINE), 1);
        assert_eq!(count("\"name\"", "name", &super::PY_LINE), 0);
        assert_eq!(count("`${name}`", "name", &super::TS_LINE), 1);
        assert_eq!(count("{ name: 1 }", "name", &super::RUST_LINE), 0);
        assert_eq!(count("Type { name }", "name", &super::RUST_LINE), 1);
    }

    #[test]
    fn a_go_declaration_without_spaces_inlines() {
        let (out, laws) =
            super::inline_returns_with_syntax("x:=a+1\nreturn x", &["go"], &super::GO_LINE);
        assert_eq!(laws, 1, "{out}");
        assert_eq!(out, "return a+1", "{out}");
    }

    #[test]
    fn a_string_equals_is_not_a_binding_split() {
        let (out, laws) = super::inline_returns_with_syntax(
            "let s = \"a = b\";\nreturn s;",
            &["let"],
            &super::RUST_LINE,
        );
        assert_eq!(laws, 1, "{out}");
        assert_eq!(out, "return \"a = b\";", "{out}");
    }

    #[test]
    fn a_tuple_pattern_and_a_mut_binding_refuse() {
        for line in ["let (a, b) = pair;", "let mut x = 1;"] {
            let source = format!("{line}\nreturn x;");
            assert_eq!(
                super::inline_returns_with_syntax(&source, &["let"], &super::RUST_LINE).1,
                0,
                "{line}"
            );
        }
    }

    #[test]
    fn a_stable_sort_then_first_is_a_minimum() {
        let source = "    events.sort_by_key(|event| event.page);\n    let Some(min) = events.first().map(|event| event.page) else {\n        return;\n    };\n    let rows = events\n        .into_iter()\n        .filter(|event| event.page == min)\n        .collect();";
        let (out, n) = super::sort_then_first(source, super::rust_spell);
        assert_eq!(n, 1, "{out}");
        assert!(
            out.contains("events.iter().min_by_key(|event| event.page).map(|event| event.page)"),
            "{out}"
        );
        assert!(!out.contains("sort_by_key"), "{out}");
    }

    #[test]
    fn a_disabled_prover_refuses_the_rewrite() {
        let source = "    events.sort_by_key(|event| event.page);\n    let Some(min) = events.first().map(|event| event.page) else {\n        return;\n    };\n    let rows = events\n        .into_iter()\n        .filter(|event| event.page == min)\n        .collect();";
        // No proof, no rewrite: the e-graph is load-bearing, not decoration.
        let (out, count, certificate) =
            super::sort_then_first_with(source, |_, _, _| None, super::rust_spell);
        assert_eq!(count, 0, "{out}");
        assert!(certificate.is_none());
        assert!(out.contains("sort_by_key"), "{out}");
        // The production prover rewrites and returns the site's certificate.
        let (_, count, certificate) = super::sort_then_first_certified(source, super::rust_spell);
        assert_eq!(count, 1);
        let certificate = certificate.expect("a site certificate");
        let super::CegisCertificate::EGraph(witness) = certificate else {
            panic!("the sort law carries an e-graph certificate");
        };
        assert!(witness.realization.contains("argmin"), "{witness:?}");
    }

    #[test]
    fn a_sort_then_first_without_a_filter_is_min_by_key() {
        let source = "        candidates.sort_by_key(|(_, length)| *length);\n        if let Some((action, _)) = candidates.first() {\n            return Some(*action);\n        }";
        let (out, n) = super::sort_then_first(source, super::rust_spell);
        assert_eq!(n, 1, "{out}");
        assert!(
            out.contains("candidates.iter().min_by_key(|(_, length)| *length)"),
            "{out}"
        );
        assert!(!out.contains("sort_by_key"), "{out}");
    }

    #[test]
    fn a_call_key_is_not_a_minimum() {
        let source = "    events.sort_by_key(|event| key(event));\n    let Some(min) = events.first().map(|event| event.page) else {\n        return;\n    };";
        assert_eq!(super::sort_then_first(source, super::rust_spell).1, 0);
    }

    #[test]
    fn a_take_after_the_filter_is_not_a_minimum() {
        let source = "    events.sort_by_key(|event| event.page);\n    let Some(min) = events.first().map(|event| event.page) else {\n        return;\n    };\n    let rows = events\n        .into_iter()\n        .filter(|event| event.page == min)\n        .take(1)\n        .collect();";
        assert_eq!(super::sort_then_first(source, super::rust_spell).1, 0);
    }

    #[test]
    fn an_unstable_sort_is_not_a_minimum() {
        let source = "    events.sort_unstable_by_key(|event| event.page);\n    let Some(min) = events.first().map(|event| event.page) else {\n        return;\n    };";
        assert_eq!(super::sort_then_first(source, super::rust_spell).1, 0);
    }

    #[test]
    fn a_sort_for_overlap_is_not_a_minimum() {
        let source = "    spans.sort_by_key(|(start, end, _)| (*start, *end));\n    for pair in spans.windows(2) {";
        assert_eq!(super::sort_then_first(source, super::rust_spell).1, 0);
    }

    #[test]
    fn a_second_use_after_first_is_not_a_minimum() {
        let source = "    events.sort_by_key(|event| event.page);\n    let Some(min) = events.first().map(|event| event.page) else {\n        return;\n    };\n    events.push(min);\n    let rows = events\n        .into_iter()\n        .filter(|event| event.page == min)\n        .collect();";
        assert_eq!(super::sort_then_first(source, super::rust_spell).1, 0);
    }

    #[test]
    fn a_boolean_accumulator_is_any() {
        let source = "    let mut found = false;\n    for r in 0..n {\n        if p(r) {\n            found = true;\n            break;\n        }\n    }\n    found";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert_eq!(folded, "    (0..n).into_iter().any(|r| p(r))");
    }

    #[test]
    fn a_boolean_accumulator_in_a_tail_projection_is_any() {
        let source = "    let mut below = false;\n    for r in row..rows {\n        if solid_at(level, column as usize, r as usize) {\n            below = true;\n            break;\n        }\n    }\n    json!({\"supported\": below, \"provenance\": \"observed\"})";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert!(folded.contains("any(|r| solid_at"), "{folded}");
    }

    #[test]
    fn an_all_accumulator_is_all() {
        let source = "    let mut all = true;\n    for x in xs {\n        if !p(x) {\n            all = false;\n            break;\n        }\n    }\n    all";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert_eq!(folded, "    xs.into_iter().all(|x| p(x))");
    }

    #[test]
    fn a_boolean_scan_without_break_is_not_any() {
        let source = "    let mut found = false;\n    for r in 0..n {\n        if p(r) {\n            found = true;\n        }\n    }\n    found";
        assert_eq!(fold_loops(source).1, 0);
    }

    #[test]
    fn a_boolean_accumulator_with_a_comment_is_kept() {
        let source = "    let mut found = false;\n    for r in 0..n {\n        // a note\n        if p(r) {\n            found = true;\n            break;\n        }\n    }\n    found";
        assert_eq!(fold_loops(source).1, 0);
    }

    #[test]
    fn a_typed_float_identity_is_a_sum() {
        let source = "    let mut sum = 0.0f32;\n    for &v in &self.blades {\n        sum += v * v;\n    }\n    sum\n";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert_eq!(
            folded,
            "    self.blades.iter().copied().map(|v| v * v).sum()"
        );
    }

    #[test]
    fn a_typed_integer_identity_is_a_sum() {
        let source = "    let mut total = 0usize;\n    for &v in values {\n        total += v;\n    }\n    total\n";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert_eq!(folded, "    values.iter().copied().sum()");
    }

    #[test]
    fn a_typed_integer_product_keeps_its_identity() {
        let source = "    let mut product = 1u64;\n    for &v in values {\n        product *= v;\n    }\n    product\n";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert_eq!(folded, "    values.iter().copied().product()");
    }

    #[test]
    fn a_suffix_is_a_spelling_not_a_seed() {
        assert!(super::is_identity("0.0f32", "0"));
        assert!(super::is_identity("0usize", "0"));
        assert!(super::is_identity("0.0", "0"));
        assert!(super::is_identity("1u64", "1"));
        assert!(!super::is_identity("0", "1"));
        assert!(!super::is_identity("1", "0"));
        assert!(!super::is_identity("2", "0"));
        assert!(!super::is_identity("0x0", "0"));
        assert!(!super::is_identity("-0.0", "0"));
        assert!(!super::is_identity("0e0", "0"));
    }

    #[test]
    fn a_mutable_iteration_is_not_a_fold() {
        let source = "    let mut sum = 0;\n    for &v in &mut self.blades {\n        sum += v;\n    }\n    sum\n";
        assert_eq!(fold_loops(source).1, 0);
    }

    #[test]
    fn a_fallible_or_macro_step_is_not_a_fold() {
        let fallible = "    let mut sum = 0;\n    for &v in values {\n        sum += read(v)?;\n    }\n    sum\n";
        assert_eq!(fold_loops(fallible).1, 0);
        let macro_step = "    let mut sum = 0;\n    for &v in values {\n        sum += dbg!(v);\n    }\n    sum\n";
        assert_eq!(fold_loops(macro_step).1, 0);
    }

    #[test]
    fn an_unguarded_wrong_seed_is_not_a_fold() {
        // The deleted fast path never read the seed and emitted a sum for a
        // seed of 1. A wrong rewrite is worse than no rewrite.
        let source = "    let mut sum = 1;\n    for value in values {\n        sum += value;\n    }\n    sum\n";
        assert_eq!(fold_loops(source).1, 0);
    }

    #[test]
    fn an_unguarded_reference_iterable_is_not_a_double_borrow() {
        // The fast path emitted `&values.iter().copied().sum()`; the fold now
        // refuses a reference iterable until the `&v` pattern proves `Copy`.
        let source = "    let mut sum = 0;\n    for value in &values {\n        sum += value;\n    }\n    sum\n";
        let (out, count) = fold_loops(source);
        assert_eq!(count, 0, "{out}");
        assert!(!out.contains(".iter().copied().sum()"), "{out}");
    }

    #[test]
    fn a_step_that_reads_the_accumulator_is_not_a_fold() {
        let source = "    let mut sum = 0;\n    for item in items {\n        if item.cents > 0 {\n            sum += item.cents + sum;\n        }\n    }\n    sum\n";
        assert_eq!(fold_loops(source).1, 0);
    }

    #[test]
    fn a_vec_push_loop_is_a_collect() {
        let source = "    let mut out = Vec::new();\n    for x in xs {\n        out.push(f(x));\n    }\n    out\n";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert_eq!(
            folded,
            "    xs.into_iter().map(|x| f(x)).collect::<Vec<_>>()"
        );
    }

    #[test]
    fn a_string_push_str_loop_is_a_collect() {
        let source = "    let mut out = String::new();\n    for x in xs {\n        out.push_str(&format!(\"{x} \"));\n    }\n    out\n";
        let (folded, count) = fold_loops(source);
        assert_eq!(count, 1, "{folded}");
        assert_eq!(
            folded,
            "    xs.into_iter().map(|x| format!(\"{x} \")).collect::<String>()"
        );
    }

    #[test]
    fn two_appends_are_not_a_collect() {
        // The monoid proof is one write per iteration. `room.rs:2338` appends
        // twice; concatenation would drop the second write.
        let source = "    let mut out = Vec::new();\n    for x in xs {\n        out.push(f(x));\n        out.push(g(x));\n    }\n    out\n";
        assert_eq!(fold_loops(source).1, 0);
        // Two appends on one line are still two writes.
        let one_line = "    let mut out = Vec::new();\n    for x in xs {\n        out.push(f(x)); out.push(g(x));\n    }\n    out\n";
        assert_eq!(fold_loops(one_line).1, 0);
    }

    #[test]
    fn a_mutated_iterable_is_not_a_collect() {
        let source = "    let mut out = Vec::new();\n    for x in &mut xs {\n        out.push(f(x));\n    }\n    out\n";
        assert_eq!(fold_loops(source).1, 0);
        let method = "    let mut out = Vec::new();\n    for x in xs.iter_mut() {\n        out.push(f(x));\n    }\n    out\n";
        assert_eq!(fold_loops(method).1, 0);
        // A capacity constructor is not the identity this law reads.
        let capacity = "    let mut out = Vec::with_capacity(xs.len());\n    for x in xs {\n        out.push(f(x));\n    }\n    out\n";
        assert_eq!(fold_loops(capacity).1, 0);
        // `HashMap::new()` + `insert` is a duplicate-key law, not an append.
        let map = "    let mut out = HashMap::new();\n    for x in xs {\n        out.insert(x.key, x);\n    }\n    out\n";
        assert_eq!(fold_loops(map).1, 0);
    }

    #[test]
    fn an_accumulator_read_is_not_a_collect() {
        let source = "    let mut out = Vec::new();\n    for x in xs {\n        out.push(format!(\"{}{}\", out.len(), x));\n    }\n    out\n";
        assert_eq!(fold_loops(source).1, 0);
        // A capture in a format string is a read too.
        let capture = "    let mut out = String::new();\n    for x in xs {\n        out.push_str(&format!(\"{out}{x}\"));\n    }\n    out\n";
        assert_eq!(fold_loops(capture).1, 0);
        // A pattern that shadows the accumulator writes the element, not the
        // collection, so the tail is a different binding.
        let shadow = "    let mut out = Vec::new();\n    for out in outs {\n        out.push(1);\n    }\n    out\n";
        assert_eq!(fold_loops(shadow).1, 0);
    }

    #[test]
    fn a_borrowed_place_is_not_a_piece() {
        // `s.push_str(&x[..])` appends a slice; the collect takes a value. A
        // strip that would leave `str` is a different type, so it refuses.
        let slice = "    let mut out = String::new();\n    for x in xs {\n        out.push_str(&x[..]);\n    }\n    out\n";
        assert_eq!(fold_loops(slice).1, 0);
        let cast = "    let mut out = String::new();\n    for x in xs {\n        out.push_str(&x as &str);\n    }\n    out\n";
        assert_eq!(fold_loops(cast).1, 0);
    }

    #[test]
    fn a_fallible_or_macro_append_is_not_a_collect() {
        let fallible = "    let mut out = Vec::new();\n    for x in xs {\n        out.push(read(x)?);\n    }\n    out\n";
        assert_eq!(fold_loops(fallible).1, 0);
        let opaque_macro = "    let mut out = Vec::new();\n    for x in xs {\n        out.push(dbg!(x));\n    }\n    out\n";
        assert_eq!(fold_loops(opaque_macro).1, 0);
        // The step must close on its own line (`play.rs:6530`).
        let spans_lines = "    let mut out = String::new();\n    for x in xs {\n        out.push_str(&format!(\n            \"{x}\"\n        ));\n    }\n    out\n";
        assert_eq!(fold_loops(spans_lines).1, 0);
    }
}
