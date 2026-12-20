//! Python code → prose and prose → Python for the declared shapes.
//!
//! The sentences are the shared ones in `prose`; only the syntax is Python.
//! A body outside the shapes refuses with a name. This is an adapter, not a
//! third law.

use rheo_reason::adapter::{identifier as simple, spell_argmin_key};
use std::path::{Path, PathBuf};

/// Explain the function `name` in `source` (a `.py` file).
pub mod census;
pub mod core_ast;

pub fn explain_function(source: &str, name: &str) -> Result<String, String> {
    let body = function_body(source, name)?;
    let body = strip_hash_comments(&body);
    explain_body(name, &body)
}

/// Whether the function is an entry point in Python: pytest calls `test_*` by
/// convention, so a test body is never a dead candidate.
/// Returns `true` when the last dot-separated segment of `name` starts with `test_`.
pub fn entry_point(_source: &str, name: &str) -> bool {
    name.rsplit('.').next().unwrap_or(name).starts_with("test_")
}

/// Every `def <name>(` item, once, in source order (methods included).
///
/// A method is printed with its owner, `Left.put`: Python indentation is the
/// owner, and a bare name would let one body vanish. Two definitions of one
/// attribute in the same class are named by the decorator, which is the
/// source's own spelling: the property getter `A.x` and the setter
/// `A.x.setter` (also `.deleter`). A spelling repeated at one owner with one
/// role is a redefinition: the later binding is the function.
pub fn function_names(source: &str) -> Vec<String> {
    printed_defs(source)
        .into_iter()
        .map(|(name, _, _)| name)
        .collect()
}

/// The source's own `def` spelling of a printed name: `A.x.setter` -> `x`.
pub fn bare_name(name: &str) -> &str {
    let name = name
        .strip_suffix(".setter")
        .or_else(|| name.strip_suffix(".deleter"))
        .unwrap_or(name);
    name.rsplit('.').next().unwrap_or(name)
}

/// Whether the source spells a `def`/`async def`, even one whose name cannot
/// be read (`def broken`, with no parameter list). A file that names functions
/// but yields no body must refuse, not report a clean pass.
pub fn declares_a_function(source: &str) -> bool {
    source.lines().any(|line| {
        let text = line.trim_start();
        text.strip_prefix("async def ")
            .or_else(|| text.strip_prefix("def "))
            .is_some()
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Plain,
    Setter,
    Deleter,
}

/// One `def` and its owner. `start` is the `def` keyword, so a range never
/// carries the decorator line; `end` is the block's last content byte.
struct Def {
    name: String,
    class: Option<String>,
    role: Role,
    start: usize,
    end: usize,
}

/// Every `def`, in source order. The class is the nearest `class X:` line
/// above the `def` at a smaller indent; the role is the nearest decorator
/// group, so `@x.setter` and `@x.deleter` are the source's own spelling.
fn defs(source: &str) -> Vec<Def> {
    let mut out = Vec::new();
    let mut classes: Vec<(usize, String)> = Vec::new();
    let mut decorators: Vec<(usize, String)> = Vec::new();
    let mut at = 0usize;
    // A triple-quoted span may hold a line that looks like a header: a
    // docstring's example code is text, not a definition of this module.
    let mut quoting = Quoting::None;
    for line in source.split_inclusive('\n') {
        let line_start = at;
        at += line.len();
        let text_line = line.trim_end_matches('\n');
        let continued = quoting != Quoting::None;
        let mut open = Vec::new();
        track_brackets(text_line, &mut quoting, &mut open);
        if continued {
            continue;
        }
        let indent = text_line.chars().take_while(|ch| *ch == ' ').count();
        let text = text_line.trim_start();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if text.starts_with('@') {
            if decorators
                .first()
                .is_some_and(|(outer, _)| *outer != indent)
            {
                decorators.clear();
            }
            decorators.push((indent, text.to_string()));
            continue;
        }
        if let Some(rest) = text.strip_prefix("class ") {
            let name: String = rest
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                .collect();
            if !name.is_empty() {
                classes.retain(|(outer, _)| *outer < indent);
                classes.push((indent, name));
            }
            decorators.clear();
            continue;
        }
        // The range starts at the keyword, so `async ` is inside the text the
        // reader compares and the writer must reproduce; a range starting at
        // `def` would report a body exact after dropping `async`.
        let rest = match text.strip_prefix("async def ") {
            Some(rest) => rest,
            None => match text.strip_prefix("def ") {
                Some(rest) => rest,
                None => {
                    decorators.clear();
                    continue;
                }
            },
        };
        let name: String = rest
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .collect();
        let opens = rest[name.len()..].trim_start().starts_with('(');
        let role = if decorators.iter().any(|(_, text)| text.ends_with(".setter")) {
            Role::Setter
        } else if decorators
            .iter()
            .any(|(_, text)| text.ends_with(".deleter"))
        {
            Role::Deleter
        } else {
            Role::Plain
        };
        decorators.clear();
        if name.is_empty() || !opens {
            continue;
        }
        classes.retain(|(outer, _)| *outer < indent);
        let class = classes.last().map(|(_, name)| name.clone());
        let start = line_start + (text_line.len() - text.len());
        out.push(Def {
            name,
            class,
            role,
            start,
            end: block_end(source, start),
        });
    }
    out
}

/// The last content byte of the block opened by the `def` at `at`.
fn block_end(source: &str, at: usize) -> usize {
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let indent = source[line_start..at]
        .chars()
        .take_while(|ch| *ch == ' ')
        .count();
    // A signature may span physical lines: the body starts after the colon that
    // closes the header at depth zero, not after the `def` line.
    let header = header_end(source, at);
    let Some(offset) = source[header..].find('\n').map(|offset| header + offset) else {
        return source.len();
    };
    let mut last = offset;
    let mut next = offset + 1;
    let mut quoting = Quoting::None;
    while next < source.len() {
        let rest = &source[next..];
        let line = rest.split_once('\n').map_or(rest, |(line, _)| line);
        let continued = quoting != Quoting::None;
        let mut open = Vec::new();
        track_brackets(line, &mut quoting, &mut open);
        if line.trim().is_empty() {
            next += line.len() + 1;
            continue;
        }
        // A triple-quoted span continues the block: the string's own lines
        // start at any column and are not the block's indentation.
        let line_indent = line.chars().take_while(|ch| *ch == ' ').count();
        if !continued && line_indent <= indent {
            break;
        }
        last = next + line.len();
        next += line.len() + 1;
    }
    last
}

/// Where a `def`/`class` header ends: its colon at bracket depth zero, outside
/// strings. A multi-line signature collapses to one header.
fn header_end(source: &str, at: usize) -> usize {
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut in_comment = false;
    for (index, ch) in source[at..].char_indices() {
        if in_comment {
            if ch == '\n' {
                in_comment = false;
            }
            continue;
        }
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
        match ch {
            // A comment is not syntax: an apostrophe in a comment is not a
            // string, and a colon in it is not the header's colon.
            '#' => in_comment = true,
            '"' | '\'' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => return at + index,
            _ => {}
        }
    }
    at
}

/// The printed name, start, and end of every body. A shared spelling at one
/// owner is a redefinition, so the later body replaces the earlier one.
fn printed_defs(source: &str) -> Vec<(String, usize, usize)> {
    let found = defs(source);
    let mut out: Vec<(String, usize, usize)> = Vec::new();
    for def in &found {
        let shared = found
            .iter()
            .filter(|other| other.name == def.name && other.class == def.class)
            .count()
            > 1;
        let owner = match &def.class {
            Some(class) => format!("{class}.{}", def.name),
            None => def.name.clone(),
        };
        let printed = match (shared, def.role) {
            (true, Role::Setter) => format!("{owner}.setter"),
            (true, Role::Deleter) => format!("{owner}.deleter"),
            _ => owner,
        };
        out.retain(|(name, _, _)| *name != printed);
        out.push((printed, def.start, def.end));
    }
    out
}

/// The dedented body of the function a printed name resolves to.
pub fn function_body(source: &str, name: &str) -> Result<String, String> {
    let (start, end) =
        function_range(source, name).ok_or_else(|| format!("no function `{name}` in the file"))?;
    let line_start = source[..start]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    let indent = source[line_start..start]
        .chars()
        .take_while(|ch| *ch == ' ')
        .count();
    let text = &source[start..end];
    let at = text.find('(').ok_or("the function has no parameter list")?;
    let close = close_paren(&text[at..]).ok_or("unbalanced parameters")?;
    let after = &text[at + close + 1..];
    let colon = after.find(':').ok_or("no body")?;
    let body_from = at + close + 1 + colon + 1;
    // A body may be stated on the header line (`def f(): return 1`); then the
    // rest of the line is the body, not a missing block.
    let Some(next) = text[body_from..].find('\n') else {
        let body = text[body_from..].trim();
        if body.is_empty() {
            return Err("no body".to_string());
        }
        return Ok(body.to_string());
    };
    let body_start = body_from + next + 1;
    let mut lines = Vec::new();
    let mut body_indent = None;
    // A triple-quoted span is one statement: its continuation lines may start
    // at any column (a string's content is not the block's indentation), so
    // they are the body's own text, not a line that ends it.
    let mut quoting = Quoting::None;
    for line in text[body_start..].lines() {
        let continued = quoting != Quoting::None;
        let mut open = Vec::new();
        track_brackets(line, &mut quoting, &mut open);
        let line_indent = line.chars().take_while(|ch| *ch == ' ').count();
        // A line that begins inside a triple-quoted string is the string's
        // content: its indentation is literal, not the block's, so it is kept
        // verbatim. A blank line outside one is layout.
        if continued {
            lines.push(line.to_string());
            continue;
        }
        if line.trim().is_empty() {
            lines.push(String::new());
            continue;
        }
        // Only a *statement* line at the head's indent ends the body; a
        // triple-quoted span's own line is content and continues it.
        if line_indent <= indent {
            break;
        }
        let base = *body_indent.get_or_insert(line_indent);
        let strip = base.min(line_indent);
        lines.push(line[strip..].to_string());
    }
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    Ok(lines.join("\n"))
}

fn close_paren(text: &str) -> Option<usize> {
    // A quoted run and a comment are opaque: a `)` inside a string, a triple
    // quote, or a `# constructor's` comment does not close the list.
    let chars: Vec<char> = text.chars().collect();
    let mut byte_at = Vec::with_capacity(chars.len() + 1);
    let mut byte = 0usize;
    for ch in &chars {
        byte_at.push(byte);
        byte += ch.len_utf8();
    }
    byte_at.push(byte);
    let mut depth = 0usize;
    let mut quote: Option<char> = None;
    let mut triple = false;
    let mut escaped = false;
    let mut in_comment = false;
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if in_comment {
            if ch == '\n' {
                in_comment = false;
            }
            i += 1;
            continue;
        }
        if let Some(open) = quote {
            let closes = !escaped && ch == open;
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            }
            if closes {
                if triple {
                    if chars.get(i + 1) == Some(&open) && chars.get(i + 2) == Some(&open) {
                        quote = None;
                        triple = false;
                        i += 3;
                        continue;
                    }
                } else {
                    quote = None;
                }
            }
            i += 1;
            continue;
        }
        if ch == '#' {
            in_comment = true;
            i += 1;
            continue;
        }
        if matches!(ch, '"' | '\'') {
            quote = Some(ch);
            triple = chars.get(i + 1) == Some(&ch) && chars.get(i + 2) == Some(&ch);
            i += if triple { 3 } else { 1 };
            continue;
        }
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(byte_at[i]);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// A Python body as logical lines: a physical line continues while a
/// `(`/`[`/`{` is open outside a string or a `#` comment. The first line keeps
/// its indentation; a continuation joins it with one space, so one statement is
/// one line for the clause grammar. An opener never closed refuses by name.
fn logical_lines(body: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    let mut quoting = Quoting::None;
    let mut open: Vec<char> = Vec::new();
    let mut current: Option<String> = None;
    for line in body.lines() {
        let text = line.trim();
        match current.as_mut() {
            None if text.is_empty() => out.push(String::new()),
            None => current = Some(line.trim_end().to_string()),
            Some(current) => {
                // Inside a triple quote the physical lines are the value:
                // joining them with a space would rewrite the string, and a
                // blank line is the string's own paragraph break.
                if quoting != Quoting::None {
                    current.push('\n');
                    current.push_str(line.trim_end());
                } else if !text.is_empty() {
                    // A line break before a closing bracket is not a space:
                    // the writer states `f(a)` for a call split across lines,
                    // and the reader must state the same span or its own
                    // sentence cannot be re-read.
                    if !text.starts_with([')', ']', '}']) {
                        current.push(' ');
                    }
                    current.push_str(text);
                }
            }
        }
        track_brackets(line, &mut quoting, &mut open);
        // A triple-quoted span spans physical lines: it is one logical line
        // until its closing quote, or the clause grammar sees two fragments.
        if open.is_empty()
            && quoting == Quoting::None
            && let Some(done) = current.take()
        {
            out.push(done);
        }
    }
    if let Some(done) = current.take() {
        out.push(done);
    }
    if let Some(last) = open.last() {
        return Err(format!("the body has an unterminated `{last}`"));
    }
    Ok(out)
}

/// The quote a physical line ends in. A triple quote spans lines; a comment
/// runs to the end of its line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Quoting {
    None,
    Single(char),
    Triple(char),
}

/// Advance the quote and bracket state over one physical line.
fn track_brackets(line: &str, quoting: &mut Quoting, open: &mut Vec<char>) {
    let chars: Vec<char> = line.chars().collect();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        match *quoting {
            Quoting::Single(close) => {
                if ch == '\\' {
                    at += 2;
                    continue;
                }
                if ch == close {
                    *quoting = Quoting::None;
                }
                at += 1;
                continue;
            }
            Quoting::Triple(close) => {
                let triple = chars.get(at + 1) == Some(&close) && chars.get(at + 2) == Some(&close);
                if ch == close && triple {
                    *quoting = Quoting::None;
                    at += 3;
                } else {
                    at += 1;
                }
                continue;
            }
            Quoting::None => {}
        }
        if ch == '#' {
            return;
        }
        if ch == '"' || ch == '\'' {
            let triple = chars.get(at + 1) == Some(&ch) && chars.get(at + 2) == Some(&ch);
            *quoting = if triple {
                Quoting::Triple(ch)
            } else {
                Quoting::Single(ch)
            };
            at += if triple { 3 } else { 1 };
            continue;
        }
        match ch {
            '(' | '[' | '{' => open.push(ch),
            ')' | ']' | '}' => {
                open.pop();
            }
            _ => {}
        }
        at += 1;
    }
}

fn explain_body(name: &str, body: &str) -> Result<String, String> {
    let logical = logical_lines(body)?;
    let mut lines: Vec<&str> = logical.iter().map(String::as_str).collect();
    while lines.first().is_some_and(|line| line.trim().is_empty()) {
        lines.remove(0);
    }
    let mut bindings = Vec::new();
    while let Some(line) = lines.first() {
        let line = line.trim();
        let Some((left, right)) = split_assignment(line) else {
            break;
        };
        let left = left.trim();
        if left.is_empty()
            || line.contains("==")
            || !left
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            break;
        }
        bindings.push((left.to_string(), right.trim().to_string()));
        lines.remove(0);
    }
    let rest = lines.join("\n");
    let rest = rest.trim_start();
    let prefix = bindings
        .iter()
        // A value may contain a backtick: the fence is the one that knows
        // how long its delimiter run must be.
        .map(|(binding, value)| {
            format!(
                "binds {} to {}",
                rheo_reason::adapter::fence(binding),
                rheo_reason::adapter::fence(value)
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    if rest.starts_with("for ") {
        // The flat loop sentence is one loop and the value it returns; a
        // statement after the loop that is not a returned value is a step, so
        // the body is a statement sequence and each step keeps its span.
        if one_loop_with_a_return(rest) {
            return loop_tail(name, &prefix, rest);
        }
        return statement_sequence(name, &prefix, rest);
    }
    if let Some(expr) = rest.strip_prefix("return ") {
        return expression(name, expr.trim()).map(|text| with_prefix(text, &prefix));
    }
    // A recovery: a `try` that returns a value and an `except` that returns a
    // fallback. The sentence names the attempt and the fallback, not a quote.
    if rest.starts_with("try:")
        && let Some(text) = try_except(name, rest)
    {
        return Ok(with_prefix(text, &prefix));
    }
    // A body's statements map through the syntax table and the block
    // splitter; the shared grammar judges the mechanism.
    statement_sequence(name, &prefix, rest)
}

/// A body as a run of clauses, one per top-level statement. The loop's block
/// brackets its steps; everything after it is a step of the same sequence.
fn statement_sequence(name: &str, prefix: &str, rest: &str) -> Result<String, String> {
    // `rest` is logical text: a triple-quoted value still carries its embedded
    // newlines. Splitting on `\n` would cut the value (and the arm that holds
    // it), so the splitter sees logical lines again.
    let logical = logical_lines(rest)?;
    let block: Vec<&str> = logical.iter().map(String::as_str).collect();
    let clauses = body_clauses(&block)?;
    if clauses.is_empty() {
        return Err("a Python body is outside the declared shapes".to_string());
    }
    let (lead, glue) = rheo_reason::adapter::clause_lead(name, prefix);
    Ok(format!("{lead}{glue}{}.", clauses.join("; ")))
}

/// Whether the body is one loop and nothing after it but a `return`: the flat
/// fold sentence's shape. Any other top-level statement after the loop is a
/// step of a sequence, not a returned accumulator.
fn one_loop_with_a_return(body: &str) -> bool {
    let mut lines = body.lines();
    let Some(header) = lines.next() else {
        return false;
    };
    if !header.trim_start().starts_with("for ") {
        return false;
    }
    let mut after = lines.filter(|line| {
        !line.trim().is_empty() && !line.starts_with(' ') && !line.starts_with('\t')
    });
    match (after.next(), after.next()) {
        (None, _) => true,
        (Some(tail), None) => tail.trim_start().starts_with("return "),
        (Some(_), Some(_)) => false,
    }
}

/// Attach the leading bindings to a sentence: `\`f\` returns x` becomes
/// `\`f\` binds y to 0; returns x`.
fn with_prefix(text: String, prefix: &str) -> String {
    if prefix.is_empty() {
        return text;
    }
    // The sentence starts with the fenced name.
    let Some(close) = text[1..].find('`') else {
        return text;
    };
    let close = close + 1;
    format!("{} {};{}", &text[..=close], prefix, &text[close + 1..])
}

/// One element mutation in Python spelling.
fn mutation(statement: &str) -> Option<(&'static str, String, String)> {
    let (target, call) = statement.trim().split_once('.')?;
    let (method, args) = call.split_once('(')?;
    let args = args.trim().strip_suffix(')')?.trim();
    let target = target.trim();
    if !target
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    match (method.trim(), args) {
        ("insert", args) => {
            let (at, value) = args.split_once(',')?;
            (at.trim() == "0").then_some(())?;
            Some(("insert_front", target.to_string(), value.trim().to_string()))
        }
        ("append", value) => Some(("append", target.to_string(), value.to_string())),
        ("pop", "") => Some(("drop_last", target.to_string(), String::new())),
        ("pop", "0") => Some(("drop_first", target.to_string(), String::new())),
        _ => None,
    }
}

/// `for value in values:` / `    total += value` / `return total`.
fn loop_tail(name: &str, prefix: &str, body: &str) -> Result<String, String> {
    let (header, block, tail) = first_block(body)?;
    let header = header.strip_prefix("for ").ok_or("not a for loop")?;
    let (pattern, iter) = header
        .strip_suffix(':')
        .ok_or("a for loop needs `:`")?
        .split_once(" in ")
        .ok_or("a for loop needs ` in `")?;
    // The body is a syntax map: each statement is a clause from the table,
    // and a control block is a bracketed clause of its own. The shared grammar
    // judges the mechanism; the adapter does not.
    let clauses = block_clauses(&block, true)?;
    if clauses.is_empty() {
        return Err("an empty loop body".to_string());
    }
    let tail = tail_clause(tail)?;
    let (lead, glue) = rheo_reason::adapter::clause_lead(name, prefix);
    let pattern = rheo_reason::adapter::fence(pattern.trim());
    let iter = rheo_reason::adapter::fence(iter.trim());
    // The product accumulator (`total = 1`, `total *= value`, return it) is
    // a reduction, read as one: the flat fold sentence would project to a
    // bracketed loop the certifier cannot see as the product it is.
    if clauses.len() == 1
        && let Some(rest) = clauses[0].strip_prefix("multiplies `")
        && let Some(acc) = rest.split('`').next()
        && !acc.is_empty()
        && tail.as_deref() == Some(format!("returns `{acc}`").as_str())
        && prefix.contains(&format!("binds `{acc}` to `1`"))
    {
        return Ok(rheo_reason::adapter::reduce_sentence(
            name,
            "product",
            iter.trim_matches('`'),
        ));
    }
    // One accumulator with a returned value is the canonical flat sentence
    // the fold law reads; anything else states its scope with brackets.
    let body_form = if clauses.len() == 1 && accumulator_clause(&clauses[0]) && tail.is_some() {
        format!("for each {pattern} in {iter}, {}", clauses[0])
    } else {
        format!("for each {pattern} in {iter} [{}]", clauses.join("; "))
    };
    let tail = tail.map(|clause| format!("; {clause}")).unwrap_or_default();
    Ok(format!("{lead}{glue}{body_form}{tail}."))
}

/// A chain of guard arms: the first is a `when`, each later arm is the
/// previous arm's `otherwise`, so the writer can spell `elif` at any depth.
/// `last` is the closing `else` block when the source stated one.
fn nested_otherwise(arms: &[String], last: Option<&str>) -> String {
    let mut chain = last.unwrap_or_default().to_string();
    for arm in arms.iter().rev() {
        chain = if chain.is_empty() {
            arm.clone()
        } else {
            format!("{arm}; otherwise [{chain}]")
        };
    }
    chain
}

fn chain_arms(arms: &[(String, String)]) -> String {
    let arms: Vec<String> = arms
        .iter()
        .map(|(condition, value)| {
            format!(
                "when {} [returns {}]",
                rheo_reason::adapter::fence(condition),
                rheo_reason::adapter::fence(value)
            )
        })
        .collect();
    nested_otherwise(&arms, None)
}

/// A body as clauses, one per top-level statement: the syntax table for a
/// leaf, and the splitter's form rules for a guard and a nested loop. The
/// mechanism names are the shared grammar's; this function decides only the
/// sentence form the source's block structure carries.
/// A docstring's opening quote and its offset: an optional letter prefix
/// (`r`, `b`, `rb`, `f`, `u`, …) then three quotes. A prefixed string is still
/// one literal, and its prefix is part of the value the writer reproduces.
fn docstring_quote(text: &str) -> Option<(&'static str, usize)> {
    let rest = text.trim_start_matches(|ch: char| ch.is_ascii_alphabetic());
    let at = text.len() - rest.len();
    if rest.starts_with("\"\"\"") {
        Some(("\"\"\"", at))
    } else if rest.starts_with("'''") {
        Some(("'''", at))
    } else {
        None
    }
}

/// The comment run at an arm's own level, and the index of the line after it.
///
/// A note written between an arm's body and the next arm header documents that
/// next arm (`# This is already a string.` above `else:`), so it is stated as
/// the arm's leading step rather than beside it: a clause between an arm and
/// its `otherwise` orphans the arm.
fn arm_notes(block: &[&str], mut at: usize, indent: usize) -> (Vec<String>, usize) {
    let mut notes = Vec::new();
    while let Some(line) = block.get(at) {
        let text = line.trim();
        if text.is_empty() {
            at += 1;
            continue;
        }
        if text.starts_with('#') && indent_of(line) == indent {
            notes.push(text.to_string());
            at += 1;
            continue;
        }
        break;
    }
    (notes, at)
}

/// Whether a line opens an arm: `else:`, `elif c:`, `except T:`, `finally:`.
fn is_arm_header(text: &str) -> bool {
    text == "else:" || text == "finally:" || text.starts_with("elif ") || text.starts_with("except")
}

fn body_clauses(block: &[&str]) -> Result<Vec<String>, String> {
    body_clauses_in(block, false)
}

/// A body's clauses. `nested` is true when the block is a statement inside a
/// larger body (a recovery arm, a loop body): there a `return` is a step, and
/// only the whole body's value is spelled `returns`.
/// A logical line is one statement even when a triple-quoted value inside it
/// carries physical newlines. Strip the statement's own indent from every
/// embedded code line, so the span is context-free; a line inside a
/// triple-quoted string is literal content and is never stripped, because its
/// indentation is the string, not the block's.
fn dedent_logical(text: &str, indent: usize) -> String {
    let head = text.trim_start();
    // A nested declaration owns its own span and dedents it by the block
    // indent; dedenting it here too would strip the docstring twice.
    if !text.contains('\n')
        || head.starts_with("def ")
        || head.starts_with("class ")
        || head.starts_with("async def ")
    {
        return text.to_string();
    }
    dedent_span(text.lines(), indent)
}

/// Strip `base` from each line's indentation, except inside a triple-quoted
/// string: that content is literal and keeps the column the source gave it.
/// The first line is the statement's own head, so its leading layout is not
/// content.
fn dedent_span<'a>(lines: impl IntoIterator<Item = &'a str>, base: usize) -> String {
    let mut quoting = Quoting::None;
    let mut open = Vec::new();
    let mut out = String::new();
    for (index, line) in lines.into_iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if index == 0 {
            out.push_str(line.trim_start());
        } else if quoting == Quoting::None {
            out.push_str(&strip_indent(line.trim_end(), base));
        } else {
            out.push_str(line.trim_end());
        }
        track_brackets(line, &mut quoting, &mut open);
    }
    out
}

fn body_clauses_in(block: &[&str], nested: bool) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    // A note before an arm header belongs to that arm; it is consumed when the
    // arm states its body.
    let mut pending_notes: Vec<String> = Vec::new();
    // A bracketed `elif` chain: the index of its `otherwise` clause and the
    // arms stated so far. A later `elif` or `else` nests inside the last one.
    let mut elif_chain: Option<(usize, Vec<String>)> = None;
    let mut at = 0;
    while at < block.len() {
        let chain_at = elif_chain.take();
        let line = block[at];
        if line.trim().is_empty() {
            at += 1;
            continue;
        }
        let indent = indent_of(line);
        // A logical line that carries a multi-line string keeps the string's
        // physical lines. The span is made context-free here: the statement's
        // own indent is stripped from every embedded line, so the writer's pad
        // reproduces the source instead of stacking on the string's content.
        let dedented = dedent_logical(line.trim(), indent);
        let text = dedented.as_str();
        // A comment on its own line is documentation the sentence carries as
        // its own step: dropping it would let a rewrite erase the source's
        // note, and keeping it in the body but not the sentence would make
        // every commented body unverifiable.
        if text.starts_with('#') {
            // A run of comments before an arm header documents that arm; state
            // it as the arm's leading step, never as a clause beside the arm.
            let (notes, ahead) = arm_notes(block, at, indent);
            if ahead > at
                && block
                    .get(ahead)
                    .is_some_and(|line| indent_of(line) == indent && is_arm_header(line.trim()))
            {
                pending_notes.extend(notes);
                at = ahead;
                continue;
            }
            out.push(format!("then {}", rheo_reason::adapter::fence(text)));
            at += 1;
            continue;
        }
        // A docstring is the body's documentation: a null statement with no
        // effect on the mechanism. It stays as one quoted step so `explain`
        // states the body it read; `check` marks the body unverifiable, because
        // the sentence carries the span on one line.
        // A bare string expression is a step wherever it stands: the body's
        // docstring, or an attribute docstring after the binding it documents.
        if let Some((quote, quote_at)) = docstring_quote(text) {
            let mut cursor = at;
            let mut closed = text[quote_at + quote.len()..].contains(quote);
            while !closed && cursor + 1 < block.len() {
                cursor += 1;
                closed = block[cursor].contains(quote);
            }
            // The span is one value: its physical lines stay its lines.
            let mut span: Vec<&str> = Vec::new();
            for (index, line) in block[at..=cursor].iter().enumerate() {
                span.push(if index == 0 {
                    line.trim()
                } else {
                    line.trim_end()
                });
            }
            out.push(format!(
                "then {}",
                rheo_reason::adapter::fence(&span.join("\n"))
            ));
            at = cursor + 1;
            continue;
        }
        let mut end = at + 1;
        while end < block.len() && (block[end].trim().is_empty() || indent_of(block[end]) > indent)
        {
            end += 1;
        }
        let Some(header) = text.strip_suffix(':') else {
            if let Some(value) = text.strip_prefix("return ") {
                if nested {
                    // A `return` inside a block is a statement: it ends an arm,
                    // not the body. Its spelling is the step the grammar
                    // already reads.
                    out.push(format!(
                        "then {}",
                        rheo_reason::adapter::fence(&format!("return {}", value.trim()))
                    ));
                } else {
                    out.push(format!(
                        "returns {}",
                        rheo_reason::adapter::fence(value.trim())
                    ));
                }
            } else {
                out.push(python_clause(text));
            }
            at = end;
            continue;
        };
        if header == "try" {
            let split = try_split(block, at, indent)?;
            let attempt = body_clauses_in(split.attempt, true)?;
            let handlers = split
                .handlers
                .iter()
                .map(|(error, fallback, notes)| {
                    body_clauses_in(fallback, true).map(|body| {
                        let mut lead: Vec<String> = notes
                            .iter()
                            .map(|note| format!("then {}", rheo_reason::adapter::fence(note)))
                            .collect();
                        lead.extend(body);
                        ((*error).to_string(), lead)
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let success = split
                .success
                .map(|body| body_clauses_in(body, true))
                .transpose()?;
            let finally = split
                .finally
                .map(|body| body_clauses_in(body, true))
                .transpose()?;
            out.push(try_clause(
                &attempt,
                &handlers,
                success.as_deref(),
                finally.as_deref(),
            ));
            at = split.next;
            continue;
        }
        if let Some(condition) = header
            .strip_prefix("if ")
            .or_else(|| header.strip_prefix("elif "))
        {
            // The arm chain: consecutive if/elif, each one return, closed by a
            // bare return that ends the body.
            let mut arms: Vec<(String, String)> = Vec::new();
            let mut any_elif = false;
            let mut cursor = at;
            while cursor < block.len() {
                let candidate = block[cursor];
                if candidate.trim().is_empty() || indent_of(candidate) != indent {
                    break;
                }
                let Some(candidate_header) = candidate.trim().strip_suffix(':') else {
                    break;
                };
                let Some(arm_condition) = candidate_header
                    .strip_prefix("if ")
                    .or_else(|| candidate_header.strip_prefix("elif "))
                else {
                    break;
                };
                if candidate_header.starts_with("elif ") {
                    any_elif = true;
                }
                let mut candidate_end = cursor + 1;
                while candidate_end < block.len()
                    && (block[candidate_end].trim().is_empty()
                        || indent_of(block[candidate_end]) > indent)
                {
                    candidate_end += 1;
                }
                let inner: Vec<&str> = block[cursor + 1..candidate_end]
                    .iter()
                    .map(|line| line.trim())
                    .filter(|line| !line.is_empty())
                    .collect();
                let [only] = inner.as_slice() else { break };
                let Some(value) = only.strip_prefix("return ") else {
                    break;
                };
                arms.push((arm_condition.trim().to_string(), value.trim().to_string()));
                cursor = candidate_end;
            }
            let tail: Vec<&str> = block[cursor..]
                .iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty())
                .collect();
            // A chain rebuilt from the bare lines would drop a note written
            // above an arm; with a note pending the bracket form states the arm.
            if let (false, [only]) = (arms.is_empty(), tail.as_slice())
                && pending_notes.is_empty()
                && let Some(value) = only.strip_prefix("return ")
            {
                // The chain spelling (`returns v when c; otherwise t`) is the
                // *expression* form; it is sound only when the guard is the
                // whole body, where the whole-sentence law reads the branch and
                // emits it. After a preceding statement the sentence is a
                // sequence tail, and the shared chain there is an expression in
                // Rust's syntax; a statement must state the bracket form, or the
                // writer emits `if c { … }` into Python.
                if any_elif {
                    // An `elif` is the else-if form, not a second `if`: state
                    // the nested chain so the writer can spell `elif`/`else`.
                    // A chain read from an `elif` starts *inside* the preceding
                    // arm's otherwise; stating it as a sibling `when` would
                    // make a second `if`, which runs when the first arm does.
                    let chain = chain_arms(&arms);
                    if header.starts_with("elif ") {
                        out.push(format!("otherwise [{chain}]"));
                    } else {
                        out.push(chain);
                    }
                    // A bare fallthrough is a sibling tail, not an `else:`
                    // branch: the source kept the return after the chain.
                    out.push(format!(
                        "returns {}",
                        rheo_reason::adapter::fence(value.trim())
                    ));
                } else {
                    for (condition, value) in &arms {
                        out.push(format!(
                            "when {} [returns {}]",
                            rheo_reason::adapter::fence(condition),
                            rheo_reason::adapter::fence(value)
                        ));
                    }
                    out.push(format!(
                        "returns {}",
                        rheo_reason::adapter::fence(value.trim())
                    ));
                }
                return Ok(out);
            }
            let raw: Vec<&str> = block[at + 1..end]
                .iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty())
                .collect();
            let mut inner_clauses = body_clauses(&block[at + 1..end])?;
            // A note written above this arm is the arm's first step.
            if !pending_notes.is_empty() {
                let mut lead: Vec<String> = std::mem::take(&mut pending_notes)
                    .iter()
                    .map(|note| format!("then {}", rheo_reason::adapter::fence(note)))
                    .collect();
                lead.extend(inner_clauses);
                inner_clauses = lead;
            }
            // One exit guard followed by statements is the flat form. A
            // return is quoted here rather than bracketed: the pair
            // `otherwise [when …]; otherwise …` (else-if then else) has no
            // reader yet, so an `elif` chain is canonically `if` (a named
            // form gap), never invalid Python.
            if let [only] = raw.as_slice()
                && (only.starts_with("return ") || only.starts_with("raise "))
                // An `elif` is the else-if arm; the nesting branch below
                // states it, or a second `if` is written in its place.
                && !header.starts_with("elif ")
            {
                out.push(format!(
                    "when {}, then {}",
                    rheo_reason::adapter::fence(condition.trim()),
                    rheo_reason::adapter::fence(only)
                ));
                at = end;
                continue;
            }
            // One element mutation is the postfix guard -- unless an `else`
            // follows: then the guard selects between two statements and the
            // branch form is the one that states both.
            // A following arm (`else:` or `elif …:`) means this guard selects
            // between statements: a postfix guard has no frame for the arm to
            // nest in, so the pair must be bracketed. A comment run between the
            // arm and its header belongs to the arm, so the lookahead skips it.
            let mut ahead = end;
            while ahead < block.len() {
                let text = block[ahead].trim();
                if text.is_empty() || text.starts_with('#') {
                    ahead += 1;
                    continue;
                }
                break;
            }
            let has_else = block.get(ahead).is_some_and(|line| {
                let text = line.trim();
                !text.is_empty()
                    && indent_of(line) == indent
                    && (text.strip_suffix(':') == Some("else") || text.starts_with("elif "))
            });
            if let [only] = inner_clauses.as_slice()
                && state_clause_text(only)
                && !has_else
                // An `elif` is an else arm: a postfix guard would state a second
                // independent `if`, which runs after the first arm ran.
                && !header.starts_with("elif ")
                // A clause that already carries a postfix guard cannot take a
                // second one: `X when A when B` puts both conditions in one
                // postfix, and the mutation law reads the first as the target.
                // The bracket keeps the nesting the source wrote.
                && rheo_reason::adapter::split_outside_fences(only, " when ").is_none()
            {
                let condition = match condition.trim().strip_prefix("not ") {
                    Some(negated) => {
                        format!("{} is false", rheo_reason::adapter::fence(negated.trim()))
                    }
                    None => rheo_reason::adapter::fence(condition.trim()),
                };
                out.push(format!("{only} when {condition}"));
                at = end;
                continue;
            }
            // Otherwise the guard brackets its body.
            let inner_text = inner_clauses.join("; ");
            let arm = format!(
                "when {} [{}]",
                rheo_reason::adapter::fence(condition.trim()),
                inner_text
            );
            if header.starts_with("elif ") {
                // An `elif` is the preceding arm's `otherwise`, and a run of
                // them nests, so the writer can spell `elif` at any depth.
                match chain_at {
                    Some((index, mut arms)) => {
                        arms.push(arm);
                        out[index] = format!("otherwise [{}]", nested_otherwise(&arms, None));
                        elif_chain = Some((index, arms));
                    }
                    None => {
                        out.push(format!("otherwise [{arm}]"));
                        elif_chain = Some((out.len() - 1, vec![arm]));
                    }
                }
            } else {
                out.push(arm);
            }
            at = end;
            continue;
        }
        if let Some(scrutinee) = header.strip_prefix("match ") {
            // One `match` holds `case` arms at the next level; each arm body is
            // the clause grammar's block, so a nested statement nests the same.
            let mut arms = Vec::new();
            let mut cursor = at + 1;
            // A note written above an arm documents that arm: it is the arm's
            // leading step, never a `case` header. Reading every line at arm
            // level as a header refused a real filelock function whose first
            // arm carried a note.
            let mut pending: Vec<String> = Vec::new();
            while cursor < end {
                let line = block[cursor];
                if line.trim().is_empty() {
                    cursor += 1;
                    continue;
                }
                if line.trim().starts_with('#') {
                    let (notes, ahead) = arm_notes(block, cursor, indent_of(line));
                    pending.extend(notes);
                    cursor = ahead;
                    continue;
                }
                let case_indent = indent_of(line);
                let Some(case_header) = line.trim().strip_suffix(':') else {
                    return Err("a Python `match` holds `case` arms".to_string());
                };
                let Some(pattern) = case_header.strip_prefix("case ") else {
                    return Err(format!(
                        "a Python `match` holds `case` arms, not `{}`",
                        line.trim()
                    ));
                };
                let case_end = indented_end(block, cursor, case_indent);
                let mut body = body_clauses(&block[cursor + 1..case_end])?;
                if !pending.is_empty() {
                    let mut lead: Vec<String> = std::mem::take(&mut pending)
                        .iter()
                        .map(|note| format!("then {}", rheo_reason::adapter::fence(note)))
                        .collect();
                    lead.extend(body);
                    body = lead;
                }
                if body.is_empty() {
                    return Err("a Python `case` has no body".to_string());
                }
                arms.push(format!(
                    "case {} [{}]",
                    rheo_reason::adapter::fence(pattern.trim()),
                    body.join("; ")
                ));
                cursor = case_end;
            }
            if arms.is_empty() {
                return Err("a Python `match` needs an arm".to_string());
            }
            out.push(format!(
                "match {} [{}]",
                rheo_reason::adapter::fence(scrutinee.trim()),
                arms.join("; ")
            ));
            at = end;
            continue;
        }
        let loop_header_keyword = if let Some(rest) = header.strip_prefix("async for ") {
            Some(("async for", rest))
        } else {
            header.strip_prefix("for ").map(|rest| ("for", rest))
        };
        if let Some((loop_keyword, loop_header)) = loop_header_keyword {
            let (pattern, iter) = loop_header
                .split_once(" in ")
                .ok_or("a for loop needs ` in `")?;
            let inner = body_clauses(&block[at + 1..end])?;
            // A loop may state what runs when it finished without `break`:
            // `for … else:`. The arm belongs to the loop, so it is stated on
            // the loop's own clause.
            let mut completion = String::new();
            let mut next = end;
            if let Some(line) = block.get(end)
                && indent_of(line) == indent
                && line.trim().strip_suffix(':') == Some("else")
            {
                let else_end = indented_end(block, end, indent);
                let arm = body_clauses(&block[end + 1..else_end])?;
                if arm.is_empty() {
                    return Err("a Python `else` has no body".to_string());
                }
                completion = format!(" else [{}]", arm.join("; "));
                next = else_end;
            }
            out.push(format!(
                "{loop_keyword} each {} in {} [{}]{}",
                rheo_reason::adapter::fence(pattern.trim()),
                rheo_reason::adapter::fence(iter.trim()),
                inner.join("; "),
                completion
            ));
            at = next;
            continue;
        }
        if let Some(condition) = header.strip_prefix("while ") {
            // A `while … else:` names the arm that runs when the loop ended
            // without `break`. The arm is the loop's own, exactly as a
            // `for … else:`'s is; the grammar states both with `completed`.
            let mut completion = String::new();
            let mut next = end;
            if block.get(end).is_some_and(|line| {
                indent_of(line) == indent && line.trim().strip_suffix(':') == Some("else")
            }) {
                let else_end = indented_end(block, end, indent);
                let arm = body_clauses(&block[end + 1..else_end])?;
                if arm.is_empty() {
                    return Err("a Python `else` needs a body".to_string());
                }
                completion = format!(" else [{}]", arm.join("; "));
                next = else_end;
            }
            // A conditional loop is the shared grammar's `while c [ … ]`; the
            // adapter supplies its spelling and the body's clauses.
            let inner = body_clauses(&block[at + 1..end])?;
            out.push(format!(
                "while {} [{}]{}",
                rheo_reason::adapter::fence(condition.trim()),
                inner.join("; "),
                completion
            ));
            at = next;
            continue;
        }
        if header.starts_with("def ")
            || header.starts_with("async def ")
            || header.starts_with("class ")
        {
            // A nested definition is one declaration step, quoted whole: the
            // head alone is not a body the writer could re-emit. Its own
            // function is still read under its name. The span is context-free,
            // dedented by its own block indent, exactly as a function body is:
            // the writer re-adds the pad from its own depth (`py_reindent`),
            // so a span that keeps its indent re-indents every continuation
            // line -- the string content a docstring carries. A blank line
            // inside the span is content (a paragraph break); only the trailing
            // run, which belongs to the next sibling, is dropped.
            let span_text = dedent_span(
                block[at..end].iter().flat_map(|line| line.split('\n')),
                indent,
            );
            let mut span: Vec<String> = span_text.lines().map(str::to_string).collect();
            while span.last().is_some_and(|line| line.trim().is_empty()) {
                span.pop();
            }
            out.push(format!(
                "then {}",
                rheo_reason::adapter::fence(&span.join("\n"))
            ));
            at = end;
            continue;
        }
        if header == "else" {
            let mut inner = body_clauses(&block[at + 1..end])?;
            if !pending_notes.is_empty() {
                let mut lead: Vec<String> = std::mem::take(&mut pending_notes)
                    .iter()
                    .map(|note| format!("then {}", rheo_reason::adapter::fence(note)))
                    .collect();
                lead.extend(inner);
                inner = lead;
            }
            let body = inner.join("; ");
            // An `else` closes the nearest chain: inside the last `elif`'s
            // otherwise, not beside it.
            match chain_at {
                Some((index, arms)) => {
                    out[index] = format!("otherwise [{}]", nested_otherwise(&arms, Some(&body)));
                }
                None => out.push(format!("otherwise [{body}]")),
            }
            at = end;
            continue;
        }
        if header.starts_with("with ") || header.starts_with("async with ") {
            let inner = body_clauses(&block[at + 1..end])?;
            out.push(with_clause(header, &inner)?);
            at = end;
            continue;
        }
        return Err(format!(
            "a Python control statement is not the shape: {header}"
        ));
    }
    Ok(out)
}

/// The first top-level ` = ` of a statement: one assignment, not `==`, not a
/// comparison, and not an `=` inside a string, an f-string, or a bracket. A
/// quote-blind split read `f'option: {key} = {config[key]}'` as a binding and
/// cut the call in half.
fn split_assignment(line: &str) -> Option<(&str, &str)> {
    let bytes = line.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let mut triple = false;
    let mut at = 0usize;
    while at < bytes.len() {
        let ch = bytes[at];
        if let Some(close) = quote {
            if escaped {
                escaped = false;
            } else if ch == b'\\' {
                escaped = true;
            } else if triple
                && ch == close
                && bytes.get(at + 1) == Some(&close)
                && bytes.get(at + 2) == Some(&close)
            {
                quote = None;
                triple = false;
                at += 3;
                continue;
            } else if !triple && ch == close {
                quote = None;
            }
            at += 1;
            continue;
        }
        match ch {
            b'\'' | b'"' => {
                triple = bytes.get(at + 1) == Some(&ch) && bytes.get(at + 2) == Some(&ch);
                quote = Some(ch);
                at += if triple { 3 } else { 1 };
                continue;
            }
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'=' if depth == 0
                && bytes.get(at + 1) == Some(&b' ')
                && at > 0
                && bytes[at - 1] == b' '
                && bytes.get(at.wrapping_sub(2)) != Some(&b'=') =>
            {
                return Some((&line[..at - 1], &line[at + 2..]));
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// A leaf statement's clause: the syntax table. The verbs are the clause
/// grammar's; the operands are the source's. A statement the table does not
/// name is a quoted step, so every leaf is attributed.
fn python_clause(line: &str) -> String {
    let line = line.trim();
    // `items, errors = …` binds a pattern: a comma list of names is not a
    // place, so it is a binding before the mutation law can read it. A single
    // name, an index, or a field stays a place.
    if let Some((target, value)) = split_assignment(line)
        && target.contains(',')
        && (rheo_reason::adapter::is_binder_pattern(target)
            || rheo_reason::adapter::is_target_pattern(target))
    {
        return format!(
            "binds {} to {}",
            rheo_reason::adapter::fence(target.trim()),
            rheo_reason::adapter::fence(value.trim())
        );
    }
    // `out: dict[str, int] = {}` declares a typed local: the colon is a type,
    // not a place, so it is a binding before the mutation law can read it.
    // `self.stack: list[str] = []` puts the same annotation on a *place*: the
    // annotation is stated as its own clause, so the binding keeps the place's
    // spelling and the writer re-emits `self.stack: list[str] = []`.
    if let Some((target, value)) = split_assignment(line)
        && let Some((name, ty)) = target.split_once(':')
    {
        let (name, ty) = (name.trim(), ty.trim());
        // A bare name keeps the compact spelling (`binds `out: T``); only a
        // place that is not a name needs the hint as its own clause.
        if rheo_reason::adapter::place(name) && !rheo_reason::adapter::is_binder_pattern(name) {
            return format!(
                "declares {} to be {}; binds {} to {}",
                rheo_reason::adapter::fence(name),
                rheo_reason::adapter::fence(ty),
                rheo_reason::adapter::fence(name),
                rheo_reason::adapter::fence(value.trim())
            );
        }
        return format!(
            "binds {} to {}",
            rheo_reason::adapter::fence(target.trim()),
            rheo_reason::adapter::fence(value.trim())
        );
    }
    if let Some((relation, target, value)) = mutation(line) {
        return rheo_reason::adapter::state_clause(relation, &target, &value);
    }
    for (op, verb) in [
        (" += ", "adds"),
        (" -= ", "subtracts"),
        (" *= ", "multiplies"),
        (" /= ", "divides"),
    ] {
        if let Some((target, value)) = line.split_once(op) {
            return rheo_reason::adapter::loop_clause(verb, target.trim(), value.trim());
        }
    }
    if let Some((target, value)) = split_assignment(line) {
        // A target the grammar can place is a state. One it cannot (an
        // assignment through a call's result) is a restated statement: the
        // source wrote it, the writer reproduces it, and the sentence does not
        // pretend to know a place it cannot name.
        if rheo_reason::adapter::place(target.trim()) {
            return format!(
                "sets {} to {}",
                rheo_reason::adapter::fence(target.trim()),
                rheo_reason::adapter::fence(value.trim())
            );
        }
    }
    format!("then {}", rheo_reason::adapter::fence(line))
}

/// A `with` header and its body clauses: `with `<r1>` as `b1`, `<r2>` [ … ]`.
/// One scope opens a binding list, so every manager's lifetime is the block;
/// the body is the grammar's block form. A manager that binds nothing states
/// only its resource. A bare trailing comma refuses by name; inside a
/// parenthesised group it is punctuation, not a third manager.
fn with_clause(header: &str, inner: &[String]) -> Result<String, String> {
    // The scope keyword is the source's: `with`, or `async with`. A writer that
    // dropped `async` would open the scope synchronously.
    let (keyword, rest) = if let Some(rest) = header.strip_prefix("async with ") {
        ("async with", rest)
    } else {
        (
            "with",
            header
                .strip_prefix("with ")
                .ok_or_else(|| format!("a Python control statement is not the shape: {header}"))?,
        )
    };
    // A parenthesised manager group is one scope's header list, not one
    // resource: `with (a, b as c,):` opens two managers. The parentheses are
    // surface, so unwrap the group before the top-level split. A trailing
    // comma inside the group is punctuation, not a third manager.
    let grouped = parenthesised_group(rest);
    let mut parts = split_with_managers(grouped.unwrap_or(rest));
    if grouped.is_some() && parts.last().is_some_and(|part| part.trim().is_empty()) {
        parts.pop();
    }
    let mut managers = Vec::new();
    for manager in parts {
        let manager = manager.trim();
        if manager.is_empty() {
            return Err("a Python `with` header ends with a comma".to_string());
        }
        managers.push(match manager.rsplit_once(" as ") {
            Some((resource, binder)) if !binder.trim().is_empty() => format!(
                "{} as {}",
                rheo_reason::adapter::fence(resource.trim()),
                rheo_reason::adapter::fence(binder.trim())
            ),
            // A manager that names no binding states only its resource.
            _ => rheo_reason::adapter::fence(manager),
        });
    }
    if managers.is_empty() {
        return Err("a Python `with` header needs a manager".to_string());
    }
    Ok(format!(
        "{keyword} {} [{}]",
        managers.join(", "),
        inner.join("; ")
    ))
}

/// Split a Python `with` header at top-level commas: a comma inside a call, a
/// bracket, or a quoted string is data, and a backslash escapes the next
/// character.
fn split_with_managers(text: &str) -> Vec<&str> {
    rheo_reason::adapter::split_commas(text, false)
}

/// The text inside the one pair of parentheses that wraps the whole header,
/// or nothing when they do not enclose it (`(a) + (b)`). A quote or an escape
/// inside the group is data, not a delimiter.
fn parenthesised_group(text: &str) -> Option<&str> {
    let text = text.trim();
    let rest = text.strip_prefix('(')?;
    let bytes = rest.as_bytes();
    let mut depth = 1i32;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(close) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == close {
                quote = None;
            }
            index += 1;
            continue;
        }
        match byte {
            b'"' | b'\'' => quote = Some(byte),
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return (index + 1 == bytes.len()).then(|| &rest[..index]);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// A `try` block: its attempt body, its caught error, its fallback body, and
/// the index of the next top-level line. A `try` this pass cannot read as one
/// typed handler refuses by name rather than guess a body.
struct TrySplit<'a> {
    attempt: &'a [&'a str],
    /// The handlers, in source order: a caught type, its block, and a note
    /// written above the arm.
    handlers: Vec<(&'a str, &'a [&'a str], Vec<String>)>,
    success: Option<&'a [&'a str]>,
    finally: Option<&'a [&'a str]>,
    next: usize,
}

/// The first line after `at` that is not more indented than `indent`.
fn indented_end(block: &[&str], at: usize, indent: usize) -> usize {
    let mut end = at + 1;
    while end < block.len() && (block[end].trim().is_empty() || indent_of(block[end]) > indent) {
        end += 1;
    }
    end
}

/// A caught type is a code span: `except (A, B):` is the same relation as one
/// name, emitted verbatim. It must be balanced and one expression, never a
/// second statement.
fn caught_type(error: &str) -> Result<&str, String> {
    let error = error.trim();
    if error.is_empty() {
        return Err("a Python bare `except:` is not declared; name its error type".to_string());
    }
    let mut depth = 0i32;
    for ch in error.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ':' | ';' => {
                return Err(format!("a Python `except` type is not one span: `{error}`"));
            }
            _ => {}
        }
        if depth < 0 {
            return Err(format!("a Python `except` type is not one span: `{error}`"));
        }
    }
    if depth != 0 {
        return Err(format!("a Python `except` type is not one span: `{error}`"));
    }
    Ok(error)
}

fn try_split<'a>(block: &'a [&'a str], at: usize, indent: usize) -> Result<TrySplit<'a>, String> {
    let attempt_end = indented_end(block, at, indent);
    // A comment written above the handler documents the handler, exactly as a
    // comment above `else:` documents the else arm.
    let (mut notes, handler_at) = arm_notes(block, attempt_end, indent);
    let handler = block.get(handler_at).map(|line| line.trim()).unwrap_or("");
    if handler.is_empty() {
        return Err("a Python `try` needs an `except` or a `finally`".to_string());
    }
    let Some(header) = handler.strip_suffix(':') else {
        return Err(format!(
            "a Python `try` needs an `except` or a `finally`, not `{handler}`"
        ));
    };
    // A `try`/`finally` has no caught type; the closing block is the scope.
    if header == "finally" {
        let finally_end = indented_end(block, handler_at, indent);
        return Ok(TrySplit {
            attempt: &block[at + 1..attempt_end],
            handlers: Vec::new(),
            success: None,
            finally: Some(&block[handler_at + 1..finally_end]),
            next: finally_end,
        });
    }
    if header == "except" {
        return Err("a Python bare `except:` is not declared; name its error type".to_string());
    }
    let Some(first) = header.strip_prefix("except ") else {
        return Err(format!(
            "a Python `try` is followed by `{handler}`, not an `except` or `finally`"
        ));
    };
    // One recovery may catch several types: each `except` line opens a
    // handler whose body is the indented block under it.
    let mut handlers: Vec<(&str, &[&str], Vec<String>)> = Vec::new();
    let mut next = handler_at;
    let mut error = first;
    loop {
        let error_text = caught_type(error)?;
        let end = indented_end(block, next, indent);
        handlers.push((
            error_text,
            &block[next + 1..end],
            std::mem::take(&mut notes),
        ));
        next = end;
        // A note written above a later arm documents that arm, exactly as one
        // above the first; skipping it here made the `except` a stray control
        // statement and refused the body.
        let (more, after) = arm_notes(block, next, indent);
        notes = more;
        next = after;
        let Some(line) = block.get(next) else { break };
        let text = line.trim();
        if text.is_empty() || indent_of(line) != indent {
            break;
        }
        let Some(head) = text.strip_suffix(':') else {
            break;
        };
        let Some(more) = head.strip_prefix("except ") else {
            break;
        };
        error = more;
    }
    // An `else:` runs when the attempt raised nothing.
    let mut success = None;
    if let Some(line) = block.get(next)
        && indent_of(line) == indent
        && line.trim().strip_suffix(':') == Some("else")
    {
        let else_end = indented_end(block, next, indent);
        success = Some(&block[next + 1..else_end]);
        next = else_end;
    }
    let mut finally = None;
    if let Some(line) = block.get(next) {
        let text = line.trim();
        if !text.is_empty()
            && indent_of(line) <= indent
            && text.strip_suffix(':') == Some("finally")
        {
            let finally_end = indented_end(block, next, indent);
            finally = Some(&block[next + 1..finally_end]);
            next = finally_end;
        }
    }
    Ok(TrySplit {
        attempt: &block[at + 1..attempt_end],
        handlers,
        success,
        finally,
        next,
    })
}

/// The one clause a `try` body states: the attempt, one handler per caught
/// type, and the optional success and closing blocks; each body is the
/// grammar's block form.
fn try_clause(
    attempt: &[String],
    handlers: &[(String, Vec<String>)],
    success: Option<&[String]>,
    finally: Option<&[String]>,
) -> String {
    let mut clause = format!("try [{}]", attempt.join("; "));
    for (error, fallback) in handlers {
        clause.push_str(&format!(
            " except {} [{}]",
            rheo_reason::adapter::fence(error),
            fallback.join("; ")
        ));
    }
    if let Some(body) = success {
        clause.push_str(&format!(" else [{}]", body.join("; ")));
    }
    if let Some(closing) = finally {
        clause.push_str(&format!(" finally [{}]", closing.join("; ")));
    }
    clause
}

/// A body block as clauses, one per top-level statement. A control header
/// (`if`, `elif`, `else`, `for`) brackets its indented body; the delimiter is
/// the syntax's, the mechanism is the grammar's.
fn block_clauses(block: &[&str], in_loop: bool) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    // The previous statement's header, so an `else:` can attach to the loop
    // that owns it rather than becoming a sibling conditional.
    let mut last_header = String::new();
    let mut at = 0;
    while at < block.len() {
        let line = block[at];
        if line.trim().is_empty() {
            at += 1;
            continue;
        }
        let indent = indent_of(line);
        let text = line.trim();
        // A control body is every following line that is more indented.
        let mut end = at + 1;
        while end < block.len() && (block[end].trim().is_empty() || indent_of(block[end]) > indent)
        {
            end += 1;
        }
        let Some(header) = text.strip_suffix(':') else {
            out.push(python_clause(text));
            last_header = text.to_string();
            at = end;
            continue;
        };
        if header == "try" {
            let split = try_split(block, at, indent)?;
            let attempt = block_clauses(split.attempt, in_loop)?;
            let handlers = split
                .handlers
                .iter()
                .map(|(error, fallback, notes)| {
                    block_clauses(fallback, in_loop).map(|mut body| {
                        let mut lead: Vec<String> = notes
                            .iter()
                            .map(|note| format!("then {}", rheo_reason::adapter::fence(note)))
                            .collect();
                        lead.append(&mut body);
                        ((*error).to_string(), lead)
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            let success = split
                .success
                .map(|body| block_clauses(body, in_loop))
                .transpose()?;
            let finally = split
                .finally
                .map(|closing| block_clauses(closing, in_loop))
                .transpose()?;
            out.push(try_clause(
                &attempt,
                &handlers,
                success.as_deref(),
                finally.as_deref(),
            ));
            at = split.next;
            continue;
        }
        let inner = block_clauses(&block[at + 1..end], in_loop)?;
        let inner_text = inner.join("; ");
        // `else:` after a loop is the loop's own arm (`for … else:` opens no
        // conditional), so it joins the loop clause the grammar already reads.
        if header == "else"
            && (last_header.starts_with("for ")
                || last_header.starts_with("async for ")
                || last_header.starts_with("while "))
            && let Some(last) = out.last_mut()
        {
            last.push_str(&format!(" else [{inner_text}]"));
            at = end;
            continue;
        }
        let guarded = |condition: &str| match condition.strip_prefix("not ") {
            Some(negated) => format!("{} is false", rheo_reason::adapter::fence(negated.trim())),
            None => rheo_reason::adapter::fence(condition),
        };
        let clause = if !in_loop
            && inner.len() == 1
            && header.starts_with("if ")
            && state_clause_text(&inner[0])
        {
            // In a body a guarded element mutation reads as one postfix
            // clause; inside a loop the guard brackets its body.
            format!(
                "{} when {}",
                inner[0],
                guarded(header.strip_prefix("if ").unwrap_or(""))
            )
        } else if let Some(condition) = header.strip_prefix("if ") {
            format!("when {} [{inner_text}]", guarded(condition))
        } else if let Some(condition) = header.strip_prefix("elif ") {
            format!("otherwise [when {} [{}]]", guarded(condition), inner_text)
        } else if header == "else" {
            format!("otherwise [{}]", inner_text)
        } else if header.starts_with("with ") {
            with_clause(header, &inner)?
        } else if let Some(header) = header.strip_prefix("for ") {
            let (pattern, iter) = header.split_once(" in ").ok_or("a for loop needs ` in `")?;
            format!(
                "for each {} in {} [{}]",
                rheo_reason::adapter::fence(pattern.trim()),
                rheo_reason::adapter::fence(iter.trim()),
                inner_text
            )
        } else {
            return Err(format!(
                "a Python control statement is not the shape: {header}"
            ));
        };
        out.push(clause);
        last_header = header.to_string();
        at = end;
    }
    Ok(out)
}

/// Whether a clause is an element mutation the state law owns.
fn state_clause_text(clause: &str) -> bool {
    ["inserts ", "appends ", "drops ", "changes "]
        .iter()
        .any(|cue| clause.starts_with(cue))
}

/// Whether a clause is an accumulator update: the flat loop sentence's row.
fn accumulator_clause(clause: &str) -> bool {
    ["adds ", "subtracts ", "multiplies ", "divides ", "appends "]
        .iter()
        .any(|cue| clause.starts_with(cue))
}

/// A loop's returned value, as a clause. An empty tail has none; a tail that
/// is not a `return` is not this shape.
fn tail_clause(tail: &str) -> Result<Option<String>, String> {
    let tail = tail.trim();
    if tail.is_empty() {
        return Ok(None);
    }
    let value = tail
        .strip_prefix("return ")
        .ok_or("a loop needs a returned accumulator")?
        .trim()
        .trim_end_matches(';')
        .trim();
    Ok(Some(format!(
        "returns {}",
        rheo_reason::adapter::fence(value)
    )))
}

/// `try: return A` / `except E: return B` -> `returns `A`, or `B` when the
/// attempt raises `E``. A `try` the adapter cannot read as one value refuses.
fn try_except(name: &str, body: &str) -> Option<String> {
    let mut lines = body.lines();
    if lines.next()?.trim() != "try:" {
        return None;
    }
    let mut attempt: Vec<&str> = Vec::new();
    let mut handler: Vec<&str> = Vec::new();
    let mut exception = None;
    let mut in_handler = false;
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        if !line.starts_with(' ') && !line.starts_with('\t') {
            let rest = line.trim().strip_prefix("except ")?;
            if in_handler {
                return None;
            }
            in_handler = true;
            exception = Some(rest.trim_end_matches(':').trim().to_string());
            continue;
        }
        if in_handler {
            handler.push(line.trim());
        } else {
            attempt.push(line.trim());
        }
    }
    let [attempt] = attempt.as_slice() else {
        return None;
    };
    let [handler] = handler.as_slice() else {
        return None;
    };
    let value = attempt.strip_prefix("return ")?;
    let fallback = handler.strip_prefix("return ")?;
    Some(format!(
        "`{name}` returns {}, or {} when the attempt raises {}.",
        rheo_reason::adapter::fence(value),
        rheo_reason::adapter::fence(fallback),
        rheo_reason::adapter::fence(&exception?)
    ))
}

/// The header line, its indented block, and the first line after it.
fn first_block(body: &str) -> Result<(&str, Vec<&str>, &str), String> {
    let mut lines = body.lines();
    let header = lines.next().ok_or("an empty body")?;
    let mut block = Vec::new();
    let mut tail = "";
    for line in lines {
        if line.trim().is_empty() {
            block.push(line);
            continue;
        }
        if line.starts_with(' ') || line.starts_with('\t') {
            block.push(line);
        } else {
            tail = line;
            break;
        }
    }
    Ok((header, block, tail))
}

/// A returned expression: reduction, comprehension, or arithmetic.
/// `a or b or default`: the first present value, or the default. Split at a
/// top-level ` or ` outside brackets and strings; the adapter owns `or` as its
/// presence test, the sentence is the shared one.
fn or_chain(expr: &str) -> Option<(Vec<String>, String)> {
    let bytes = expr.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let mut parts: Vec<String> = Vec::new();
    let mut start = 0usize;
    let mut at = 0usize;
    while at < bytes.len() {
        let ch = bytes[at];
        if let Some(open) = quote {
            if escaped {
                escaped = false;
            } else if ch == b'\\' {
                escaped = true;
            } else if ch == open {
                quote = None;
            }
            at += 1;
            continue;
        }
        match ch {
            b'\'' | b'"' => quote = Some(ch),
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'o' if depth == 0
                && at > 0
                && bytes[at - 1] == b' '
                && expr[at..].starts_with("or ") =>
            {
                parts.push(expr[start..at - 1].trim().to_string());
                at += 2;
                start = at;
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    parts.push(expr[start..].trim().to_string());
    if parts.len() < 2 {
        return None;
    }
    let default = parts.pop()?;
    if default.is_empty()
        || !rheo_reason::adapter::is_expression(&default)
        || parts
            .iter()
            .any(|part| part.is_empty() || !rheo_reason::adapter::is_expression(part))
    {
        return None;
    }
    Some((parts, default))
}

fn expression(name: &str, expr: &str) -> Result<String, String> {
    let expr = expr.trim();
    if let Some(inner) = expr
        .strip_prefix("sum(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let inner = inner.trim();
        if let Some((value, var, iter, pred)) = comprehension_parts(inner) {
            // The `sum` is the reduction, not decoration: `sum(E for x in xs)`
            // is a map and a reduce, and `sum(x for x in xs)` is the sum of xs.
            return Ok(match pred {
                Some(pred) if value == var => {
                    rheo_reason::adapter::filter_reduce_sentence(name, iter, var, pred, "sum")
                }
                Some(pred) => rheo_reason::adapter::filter_map_reduce_sentence(
                    name, iter, var, pred, value, "sum",
                ),
                None if value == var => rheo_reason::adapter::reduce_sentence(name, "sum", iter),
                None => rheo_reason::adapter::map_reduce_sentence(name, iter, var, value, "sum"),
            });
        }
        if simple(inner) {
            return Ok(rheo_reason::adapter::reduce_sentence(name, "sum", inner));
        }
    }
    if let Some((value, var, iter, pred)) = comprehension(expr) {
        return Ok(match pred {
            Some(pred) if value == var => {
                rheo_reason::adapter::filter_sentence(name, iter, var, pred)
            }
            Some(pred) => rheo_reason::adapter::composition_sentence(name, iter, pred, var, value),
            None => rheo_reason::adapter::map_sentence(name, iter, var, value),
        });
    }
    if let Some(inner) = expr
        .strip_prefix("math.prod(")
        .and_then(|rest| rest.strip_suffix(')'))
        .filter(|inner| simple(inner))
    {
        return Ok(rheo_reason::adapter::reduce_sentence(
            name, "product", inner,
        ));
    }
    // `max(values, default=None)` / `min((x for x in xs if c), default=None)`
    // are reductions spelled as calls, like `sum` above: the collection is
    // the first top-level argument, the `default=` is the empty policy.
    for (call, noun) in [("max(", "max"), ("min(", "min")] {
        if let Some(inner) = expr
            .strip_prefix(call)
            .and_then(|rest| rest.strip_suffix(')'))
        {
            let mut depth = 0i32;
            let mut split_at = None;
            for (at, ch) in inner.char_indices() {
                match ch {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => depth -= 1,
                    ',' if depth == 0 => {
                        split_at = Some(at);
                        break;
                    }
                    _ => {}
                }
            }
            let first = match split_at {
                Some(at) => inner[..at].trim(),
                None => inner.trim(),
            };
            let first = first
                .strip_prefix('(')
                .and_then(|rest| rest.strip_suffix(')'))
                .map(str::trim)
                .unwrap_or(first);
            if let Some((value, var, iter, pred)) = comprehension_parts(first) {
                return Ok(match pred {
                    Some(pred) if value == var => {
                        rheo_reason::adapter::filter_reduce_sentence(name, iter, var, pred, noun)
                    }
                    Some(pred) => rheo_reason::adapter::filter_map_reduce_sentence(
                        name, iter, var, pred, value, noun,
                    ),
                    None if value == var => {
                        rheo_reason::adapter::reduce_sentence(name, noun, iter)
                    }
                    None => {
                        rheo_reason::adapter::map_reduce_sentence(name, iter, var, value, noun)
                    }
                });
            }
            if simple(first) {
                return Ok(rheo_reason::adapter::reduce_sentence(name, noun, first));
            }
        }
    }
    // `len(text.splitlines())` counts the collection the expression names; the
    // collection may itself be a call, not only a parameter.
    if let Some(inner) = expr
        .strip_prefix("len(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let inner = inner.trim();
        if !inner.is_empty() && rheo_reason::adapter::is_expression(inner) {
            return Ok(rheo_reason::adapter::reduce_sentence(name, "count", inner));
        }
    }
    let literal = |text: &str| !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit());
    if let [left, op, right] = expr.split(' ').collect::<Vec<_>>().as_slice()
        && matches!(*op, "+" | "-" | "*" | "/")
        && (simple(left) || literal(left))
        && (simple(right) || literal(right))
        && (simple(left) || simple(right))
        && left != right
    {
        return Ok(rheo_reason::adapter::arithmetic_sentence(
            name, left, op, right,
        ));
    }
    // A fallback is one value: `a or b or "none"` is the first truthy value,
    // or the default. The shared sentence is the mechanism; `or` is Python's
    // spelling of the presence test.
    if let Some((values, default)) = or_chain(expr) {
        return Ok(rheo_reason::adapter::fallback_sentence(
            name, &values, &default,
        ));
    }
    // A value sentence is the shared law, not a Python mechanism: any
    // expression the grammar reads is returned as itself. The named branches
    // above are what the expression *means*; this is what it *is*.
    if rheo_reason::adapter::is_expression(expr) {
        return Ok(rheo_reason::adapter::arithmetic_sentence_right(name, expr));
    }
    // A product is one value: `return a, b` is the tuple the source wrote, and
    // the shared law accepts it wherever a returned value is accepted.
    if rheo_reason::adapter::is_value_product(expr) {
        return Ok(rheo_reason::adapter::arithmetic_sentence_right(name, expr));
    }
    Err("a Python expression is outside the declared mechanisms".to_string())
}

/// `[value * 2 for value in values if value > 0]`
///
/// The bracket must pair at the value's last character: a tuple of two
/// comprehensions (`[a for …], [b for …]`) is one product, not one
/// comprehension whose filter runs into the second.
fn comprehension(expr: &str) -> Option<(&str, &str, &str, Option<&str>)> {
    let expr = expr.trim();
    if !expr.starts_with('[') {
        return None;
    }
    let mask = rheo_reason::adapter::code_mask(expr);
    let mut depth = 0i32;
    let mut close = None;
    for (at, ch) in expr.char_indices() {
        if !mask.get(at).copied().unwrap_or(true) {
            continue;
        }
        match ch {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(at);
                    break;
                }
            }
            _ => {}
        }
    }
    if close != Some(expr.len() - 1) {
        return None;
    }
    comprehension_parts(&expr[1..expr.len() - 1])
}

fn comprehension_parts(inner: &str) -> Option<(&str, &str, &str, Option<&str>)> {
    let (value, rest) = inner.split_once(" for ")?;
    let (var, rest) = rest.split_once(" in ")?;
    let (iter, pred) = match rest.split_once(" if ") {
        Some((iter, pred)) => (iter, Some(pred)),
        None => (rest, None),
    };
    Some((value.trim(), var.trim(), iter.trim(), pred.map(str::trim)))
}

/// Remove `# …` outside strings.
fn strip_hash_comments(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut depth: usize = 0;
    // A quoted run is one string: a `#` or a bracket inside it is text. Python
    // has triple quotes, and treating one as three single quotes leaves the
    // scanner inside the docstring for the rest of the body -- an apostrophe in
    // prose (`doesn't`) then makes a real `#` look like string content.
    let mut quote: Option<char> = None;
    let mut triple = false;
    let mut escaped = false;
    let mut in_comment = false;
    let mut keep_text = false;
    let mut last_newline = 0usize;
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if in_comment {
            if ch == '\n' {
                in_comment = false;
                out.push(ch);
                last_newline = out.len();
            } else if keep_text {
                out.push(ch);
            }
            i += 1;
            continue;
        }
        if let Some(close) = quote {
            out.push(ch);
            let closes = !escaped && ch == close;
            let triples = closes
                && triple
                && i + 2 < chars.len()
                && chars[i + 1] == close
                && chars[i + 2] == close;
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            }
            if triples {
                out.push(close);
                out.push(close);
                quote = None;
                triple = false;
                i += 3;
                continue;
            }
            if closes && !triple {
                quote = None;
            }
            i += 1;
            continue;
        }
        if matches!(ch, '"' | '\'') {
            quote = Some(ch);
            let opens_triple = i + 2 < chars.len() && chars[i + 1] == ch && chars[i + 2] == ch;
            triple = opens_triple;
            if opens_triple {
                out.push(ch);
                out.push(ch);
                out.push(ch);
                i += 3;
                continue;
            }
            escaped = false;
            out.push(ch);
            i += 1;
            continue;
        }
        if ch == '#' {
            // A comment on a line of its own is documentation the body carries;
            // a comment after code annotates that statement and is dropped, and
            // one inside a bracketed expression is part of its layout.
            let own_line = out[last_newline..].trim().is_empty();
            keep_text = own_line && depth == 0;
            if keep_text {
                out.push('#');
            }
            in_comment = true;
            i += 1;
            continue;
        }
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        out.push(ch);
        if ch == '\n' {
            last_newline = out.len();
        }
        i += 1;
    }
    out
}

/// The byte range of the body the printer names: `def` line through its last
/// content byte. Every string `function_names` prints resolves; a bare member
/// name resolves when exactly one owner has it, and is `None` when it is
/// ambiguous.
pub fn function_range(source: &str, name: &str) -> Option<(usize, usize)> {
    let found = printed_defs(source);
    if let Some((_, start, end)) = found.iter().find(|(printed, _, _)| printed == name) {
        return Some((*start, *end));
    }
    if name.contains('.') {
        return None;
    }
    let suffix = format!(".{name}");
    let mut bare = found
        .iter()
        .filter(|(printed, _, _)| printed.ends_with(&suffix));
    let (_, start, end) = bare.next()?;
    if bare.next().is_some() {
        return None;
    }
    Some((*start, *end))
}

/// A Python function synthesized from the same `Spec` as Rust and TypeScript.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedPy {
    pub source: String,
    pub name: String,
    pub body: String,
}

/// Whether the function's own header spells `async`.
/// Returns `true` when `function_range(source, name)` is present and `source` at its start begins with `async `.
pub fn is_async(source: &str, name: &str) -> bool {
    function_range(source, name).is_some_and(|(start, _)| source[start..].starts_with("async "))
}

/// A code span with every comment removed: a comment inside a signature is
/// documentation, and a comment kept in a one-line head would eat the rest of
/// it (`b: int = 1,  # why` swallows `) -> int:`).
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut in_comment = false;
    for ch in text.chars() {
        if in_comment {
            if ch == '\n' {
                in_comment = false;
                out.push(ch);
            }
            continue;
        }
        if let Some(close) = quote {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == close {
                quote = None;
            }
            continue;
        }
        if ch == '#' {
            in_comment = true;
            continue;
        }
        if matches!(ch, '"' | '\'') {
            quote = Some(ch);
        }
        out.push(ch);
    }
    out
}

/// The function's header without its trailing colon: `async def f(x) -> int`.
/// Multi-line signatures collapse to their logical header text.
pub fn function_header(source: &str, name: &str) -> Option<String> {
    let (start, _) = function_range(source, name)?;
    let end = header_end(source, start);
    (end > start).then(|| source[start..end].trim().to_string())
}

/// The declared parameter list of the function a printed name resolves to:
/// the source's own spelling, between the balanced parentheses.
pub fn function_params(source: &str, name: &str) -> Option<String> {
    let (start, _) = function_range(source, name)?;
    let rest = &source[start..];
    let at = rest.find('(')?;
    let close = close_paren(&rest[at..])?;
    Some(
        without_comments(&rest[at + 1..at + close])
            .trim()
            .to_string(),
    )
}

/// The declared return annotation of `name`, without the `->` or the colon.
pub fn function_return(source: &str, name: &str) -> Option<String> {
    let (start, _) = function_range(source, name)?;
    let rest = &source[start..];
    let at = rest.find('(')?;
    let close = close_paren(&rest[at..])?;
    let after = rest[at + close + 1..].trim_start();
    let ret = after.strip_prefix("->")?.trim_start();
    let end = ret.find(':')?;
    let ret = without_comments(&ret[..end]).trim().to_string();
    (!ret.is_empty()).then_some(ret)
}

/// The body's syntax for a shared `Spec`: the same `synth_body::from_spec`
/// the Rust and TypeScript emitters consume, spelled in Python. A body the
/// emitter does not declare refuses by name.
pub fn synthesize_spec(
    name: &str,
    params: &str,
    spec: &rheo_reason::adapter::Spec,
) -> Result<GeneratedPy, String> {
    synthesize_spec_with(name, params, None, false, spec)
}

/// The writer with the function's declared annotation. A source body keeps
/// the type it declared: `def f(x) -> list[int]:`, not a stripped `def f(x):`.
pub fn synthesize_spec_with(
    name: &str,
    params: &str,
    ret: Option<&str>,
    is_async: bool,
    spec: &rheo_reason::adapter::Spec,
) -> Result<GeneratedPy, String> {
    let body = rheo_reason::adapter::from_spec(spec)?;
    let (source, body) = py_source(name, params, ret, is_async, &body)?;
    Ok(GeneratedPy {
        source,
        name: name.to_string(),
        body,
    })
}

/// Compose clause specs about one subject into one Python program (P6.2):
/// the same `ComposedSpec` the Rust adapter seats as associated functions,
/// here as `@staticmethod`s of one class, with one carried unittest per
/// clause. Clause shapes are the device shapes the composition gate admits
/// (`guard`/`action`/`period`); their spelling mirrors the Rust emitter's
/// naming law (`state_name`, the report prefix) over shared Spec effects.
pub fn synth_composed(
    composed: &rheo_reason::adapter::ComposedSpec,
) -> Result<GeneratedPy, String> {
    use rheo_reason::adapter::ident;
    let subject = ident(&composed.subject);
    let ty = rheo_reason::adapter::pascal_case(&subject);
    let mut methods: Vec<String> = Vec::new();
    let mut tests: Vec<String> = Vec::new();
    let mut bodies: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let seat = |name: &str, params: &[String], body_lines: &[String]| -> String {
        let mut out = format!(
            "    @staticmethod\n    def {name}({}):\n",
            params.join(", ")
        );
        for line in body_lines {
            out.push_str(&format!("        {line}\n"));
        }
        out
    };
    for (index, spec) in composed.clauses.iter().enumerate() {
        let clause = index + 1;
        let plan = rheo_reason::adapter::device_clause_plan(spec, &subject)
            .map_err(|error| format!("clause {clause}: {error}"))?;
        let name = plan.name.clone();
        if seen.contains(&name) {
            return Err(format!("clause {clause} repeats method `{name}`"));
        }
        seen.push(name.clone());
        let params: Vec<String> = plan.params.iter().map(|(n, _)| n.clone()).collect();
        let lit = |lit: &rheo_reason::adapter::PlanLit| match lit {
            rheo_reason::adapter::PlanLit::Bool(b) => {
                if *b { "True".to_string() } else { "False".to_string() }
            }
            rheo_reason::adapter::PlanLit::Int(n) => n.to_string(),
            rheo_reason::adapter::PlanLit::Str(text) => format!("\"{text}\""),
        };
        let body_lines: Vec<String> = match &plan.body {
            rheo_reason::adapter::DeviceBody::Identity(x) => vec![format!("return {x}")],
            rheo_reason::adapter::DeviceBody::Negated(x) => vec![format!("return not {x}")],
            rheo_reason::adapter::DeviceBody::Compare { lhs, op, rhs } => {
                vec![format!("return {lhs} {op} {rhs}")]
            }
            rheo_reason::adapter::DeviceBody::ReportIf {
                subject,
                negated,
                value,
            } => vec![
                format!(
                    "if {}:",
                    if *negated {
                        format!("not {subject}")
                    } else {
                        subject.clone()
                    }
                ),
                format!("    return \"{value}\""),
                "return \"\"".to_string(),
            ],
            rheo_reason::adapter::DeviceBody::ConstBool(b) => {
                vec![format!("return {}", if *b { "True" } else { "False" })]
            }
            rheo_reason::adapter::DeviceBody::ConstStr(text) => {
                vec![format!("return \"{text}\"")]
            }
        };
        let mut asserts: Vec<String> = plan
            .asserts
            .iter()
            .map(|(inputs, expected)| {
                let args: Vec<String> = inputs.iter().map(lit).collect();
                format!(
                    "self.assertEqual({ty}.{name}({}), {})",
                    args.join(", "),
                    lit(expected)
                )
            })
            .collect();
        methods.push(seat(&name, &params, &body_lines));
        bodies.push(body_lines.join("\n"));
        if let Some(seconds) = plan.period {
            let pname = format!("{name}_period");
            if seen.contains(&pname) {
                return Err(format!("clause {clause} repeats method `{pname}`"));
            }
            seen.push(pname.clone());
            methods.push(seat(&pname, &[], &[format!("return {seconds}")]));
            asserts.push(format!("self.assertEqual({ty}.{pname}(), {seconds})"));
        }
        tests.push(format!(
            "    def test_clause_{clause}(self):\n{}",
            asserts
                .iter()
                .map(|line| format!("        {line}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    let mut source = format!("class {ty}:\n{}\n", methods.join("\n"));
    source.push_str(&format!(
        "\nimport unittest\n\n\nclass Test{ty}Composed(unittest.TestCase):\n{}\n\n\nif __name__ == \"__main__\":\n    unittest.main()\n",
        tests.join("\n\n")
    ));
    Ok(GeneratedPy {
        source,
        name: subject,
        body: bodies.join("\n"),
    })
}


/// A function's text dedented by its head's own line indentation. Prose is
/// context-free: a method inside a class is read and written at column 0, so
/// the comparison must see its text that way too. Only the head line's prefix
/// is removed from each line, so a string's own deeper content is untouched.
pub fn own_text(source: &str, start: usize, end: usize) -> String {
    let line_start = source[..start].rfind('\n').map(|at| at + 1).unwrap_or(0);
    let head = &source[line_start..start];
    let base = if head.chars().all(|ch| ch == ' ' || ch == '\t') {
        head
    } else {
        ""
    };
    let slice = &source[start..end];
    let mut lines = slice.lines();
    let Some(first) = lines.next() else {
        return String::new();
    };
    let mut out = String::from(first.trim_start());
    for line in lines {
        out.push('\n');
        match line.strip_prefix(base) {
            Some(rest) => out.push_str(rest),
            None => out.push_str(line),
        }
    }
    if slice.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// The token stream: whitespace is layout, and so is its placement beside a
/// bracket, a comma, or a colon. A quoted span is one token, kept verbatim.
pub fn normalize_source(source: &str) -> String {
    fn flush(out: &mut Vec<String>, word: &mut String) {
        if !word.is_empty() {
            out.push(std::mem::take(word));
        }
    }
    let mut out: Vec<String> = Vec::new();
    let mut word = String::new();
    // A quoted run is one token: its interior is whitespace-sensitive, so the
    // comparison must know where it ends. Python has single and triple quotes;
    // treating a triple quote as three single ones leaves the scanner inside the
    // string for the whole body, and then comments and layout compare verbatim.
    let mut quote: Option<char> = None;
    let mut triple = false;
    let mut escaped = false;
    let mut in_comment = false;
    let chars: Vec<char> = source.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if in_comment {
            if ch == '\n' {
                in_comment = false;
            }
            i += 1;
            continue;
        }
        if let Some(close) = quote {
            word.push(ch);
            let closes = !escaped && ch == close;
            let triples = closes
                && triple
                && i + 2 < chars.len()
                && chars[i + 1] == close
                && chars[i + 2] == close;
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            }
            if triples {
                word.push(close);
                word.push(close);
                quote = None;
                triple = false;
                i += 3;
                continue;
            }
            if closes && !triple {
                quote = None;
            }
            i += 1;
            continue;
        }
        // A `#` opens a comment only outside a string: `"#"` is one character,
        // not the start of one.
        if ch == '#' {
            flush(&mut out, &mut word);
            in_comment = true;
            i += 1;
            continue;
        }
        if matches!(ch, '"' | '\'') {
            quote = Some(ch);
            let opens_triple = i + 2 < chars.len() && chars[i + 1] == ch && chars[i + 2] == ch;
            triple = opens_triple;
            if opens_triple {
                word.push(ch);
                word.push(ch);
                word.push(ch);
                i += 3;
                continue;
            }
            escaped = false;
            word.push(ch);
            i += 1;
            continue;
        }
        if ch.is_whitespace() {
            flush(&mut out, &mut word);
            i += 1;
            continue;
        }
        if matches!(ch, '(' | ')' | '[' | ']' | '{' | '}' | ',' | ':') {
            flush(&mut out, &mut word);
            out.push(ch.to_string());
            i += 1;
            continue;
        }
        word.push(ch);
        i += 1;
    }
    flush(&mut out, &mut word);
    out.join(" ")
}

/// The clause as the shared projector reads it: the translator's sentence
/// for a declared phrase (count classes spell their collection as a
/// Python expression), the clause itself otherwise. A declared refusal
/// stands — the projector must not read around it.
fn py_translated_sentence(clause: &str) -> Result<String, String> {
    match rheo_reason::adapter::translate(rheo_reason::adapter::Language::Python, clause) {
        Ok(sentence) => Ok(sentence),
        Err(rheo_reason::adapter::TranslateError::Refused(reason)) => Err(reason),
        Err(rheo_reason::adapter::TranslateError::NotAPhrase) => Ok(clause.to_string()),
    }
}

/// Synthesize a Python function from a prose request.
/// Synthesize a Python function from a prose request. The mechanism is
/// selected once by `synth_body::from_spec`; only the syntax is Python.
pub fn synthesize(request: &str) -> Result<GeneratedPy, String> {
    // The web's "code fences" is the adapter's vocabulary; the shared scan law
    // takes the delimiter as a quoted literal.
    let request = request.replace("counts the code fences in ", "counts the \"```\" in ");
    // A declared signature is the source's own types: the mechanism does not
    // re-infer them over the user's declaration. A digit count over a declared
    // int is the base-10 length of its absolute value.
    if let Ok((name, Some(signature), clause)) = rheo_reason::adapter::request_clause(&request)
        && let Some((params, ret)) = py_declared_signature(&signature, &name)
    {
        let sentence = match py_integer_digit_count(&clause, &params) {
            Some(sentence) => sentence,
            None => py_translated_sentence(&clause)?,
        };
        let spec = rheo_reason::adapter::project_prose("request", &sentence)?;
        let made = synthesize_spec_with(&name, &params, ret.as_deref(), false, &spec)?;
        certify_python(&spec, &made)?;
        return Ok(made);
    }
    // (the declared-signature path above shares the same sentence law)
    // The shared translator first (its count classes spell the collection
    // as a Python expression over the owner); a phrase it does not declare
    // falls through to the raw projector, a declared refusal stands.
    let (name, spec) = match rheo_reason::adapter::request_clause(&request) {
        Ok((name, _, clause)) => {
            match rheo_reason::adapter::translate(
                rheo_reason::adapter::Language::Python,
                &clause,
            ) {
                Ok(sentence) => (
                    name.clone(),
                    rheo_reason::adapter::project_prose("request", &sentence)?,
                ),
                Err(rheo_reason::adapter::TranslateError::Refused(reason)) => {
                    return Err(reason);
                }
                Err(rheo_reason::adapter::TranslateError::NotAPhrase) => {
                    rheo_reason::adapter::request_spec(&request)?
                }
            }
        }
        Err(_) => rheo_reason::adapter::request_spec(&request)?,
    };
    let body = rheo_reason::adapter::from_spec(&spec)?;
    let signature = rheo_reason::adapter::signature(&name, &body);
    if matches!(body, rheo_reason::adapter::Body::Restate { .. }) && signature.params.is_empty() {
        return Err("a binding body needs the declared signature of the function".to_string());
    }
    let params = signature
        .params
        .iter()
        .map(|(param, _)| param.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let (source, expression) = py_source(&name, &params, None, false, &body)?;
    let made = GeneratedPy {
        source,
        name,
        body: expression,
    };
    certify_python(&spec, &made)?;
    Ok(made)
}

/// The read-back gate, as the Rust and TypeScript request loops apply it:
/// the emitted body must explain back to the requested mechanism, or the
/// construct refuses by name instead of writing a plausible wrong body.
fn certify_python(
    spec: &rheo_reason::adapter::Spec,
    generated: &GeneratedPy,
) -> Result<(), String> {
    let sentence = explain_function(&generated.source, &generated.name)
        .map_err(|reason| format!("the generated body does not read back: {reason}"))?;
    let back = rheo_reason::adapter::project_prose("generated", &sentence)
        .map_err(|reason| format!("the generated sentence does not project: {reason}"))?;
    rheo_reason::adapter::certify_body(spec, &back, &generated.source)
}

/// A declared Rust-shaped signature (`pub fn digits(n: int) -> int`) as
/// Python's params and return annotation. None when the source is not one.
fn py_declared_signature(signature: &str, name: &str) -> Option<(String, Option<String>)> {
    let rest = signature.strip_prefix(&format!("pub fn {name}("))?;
    let close = rest.find(')')?;
    let params = rest[..close].trim().to_string();
    let after = rest[close + 1..].trim();
    let ret = after
        .strip_prefix("->")
        .map(|ret| ret.trim().to_string())
        .filter(|ret| !ret.is_empty());
    Some((params, ret))
}

/// `returns how many digits `n` has` over a declared `int`: the base-10 length
/// of the absolute value, stated as the count of its text form. A non-int
/// subject returns None and the clause refuses.
fn py_integer_digit_count(clause: &str, params: &str) -> Option<String> {
    let owner = rheo_reason::adapter::digit_count_owner(clause)?;
    let declared = params.split(',').find_map(|param| {
        let (name, ty) = param.split_once(':')?;
        (name.trim() == owner).then(|| ty.trim().to_string())
    })?;
    if declared != "int" {
        return None;
    }
    Some(format!("returns the count of `str(abs({owner}))`."))
}

/// The comment on a function's header line (`def f(x):  # noqa`), if any. It is
/// the signature's own note, not a body statement, so the sentence does not
/// carry it and the writer must keep it from the source.
pub fn header_comment(source: &str) -> Option<String> {
    let line = source.lines().next()?;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, ch) in line.char_indices() {
        if let Some(close) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == close {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '#' => return Some(line[at..].trim_end().to_string()),
            _ => {}
        }
    }
    None
}

/// A generated function with the header's own comment restored after the colon:
/// `def f(x) -> T:  # noqa`. The body is untouched.
pub fn with_header_comment(source: &str, comment: Option<&str>) -> String {
    let Some(comment) = comment else {
        return source.to_string();
    };
    let Some(newline) = source.find('\n') else {
        return source.to_string();
    };
    let (head, rest) = source.split_at(newline);
    format!("{head}  {comment}{rest}")
}

/// A collection the emitter may spell: one Python expression rooted at a
/// name (`values`, `text.split()`), never prose. `lines in text` compiles
/// as a boolean expression over an undefined name — the emitter refuses
/// it by name instead of shipping syntax that crashes at call time.
fn py_collection_expression(collection: &str) -> bool {
    let collection = collection.trim();
    !collection.is_empty()
        && !collection.chars().any(|ch| ch.is_whitespace())
        && collection
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
}

fn py_source(
    name: &str,
    params: &str,
    ret: Option<&str>,
    is_async: bool,
    body: &rheo_reason::adapter::Body,
) -> Result<(String, String), String> {
    use rheo_reason::adapter::{Body, Reduction};
    // `async` is the source's own header keyword, not decoration: a writer that
    // dropped it would turn a coroutine into a function that returns one.
    let keyword = if is_async { "async " } else { "" };
    let head = match ret {
        Some(ret) => format!("{keyword}def {name}({params}) -> {ret}:"),
        None => format!("{keyword}def {name}({params}):"),
    };
    match body {
        rheo_reason::adapter::Body::FilterMap {
            collection,
            param,
            value,
        } => {
            if !py_collection_expression(collection) {
                return Err(format!(
                    "a Python filter over `{collection}` is not declared; name the collection as one expression over the parameters"
                ));
            }
            let expression =
                format!("[v for {param} in {collection} if (v := {value}) is not None]");
            Ok((format!("{head}\n    return {expression}\n"), expression))
        }
        rheo_reason::adapter::Body::FoldBy(_) => {
            Err("a fold with a stated step is not declared for Python".to_string())
        }
        rheo_reason::adapter::Body::GroupBy { .. } => {
            Err("a group-by is not declared for Python".to_string())
        }
        rheo_reason::adapter::Body::Dedup { .. } => {
            Err("a dedup is not declared for Python".to_string())
        }
        rheo_reason::adapter::Body::ArgMin {
            transform,
            key,
            target,
            tie,
            order,
            no_winner,
        } => {
            use rheo_reason::adapter::{ArgTarget, KeyDomain, KeyOrder, NoWinner, Tie};
            if transform.filter.is_some() || transform.map.is_some() || !transform.prefix.is_empty()
            {
                return Err(
                    "an argmin with a filter, map, or prefix is not declared for Python"
                        .to_string(),
                );
            }
            let collection = &transform.collection;
            let (param, expression) = key;
            let expression = &spell_argmin_key(expression, "Python")?;
            match (target, tie, order, no_winner) {
                (
                    ArgTarget::Index,
                    Tie::First,
                    KeyOrder::Partial(KeyDomain::BelowPosInf),
                    NoWinner::FirstIndex | NoWinner::Partial,
                ) => {
                    let generator = format!(
                        "((i, d) for i, {param} in enumerate({collection}) if (d := {expression}) < float(\"inf\"))"
                    );
                    let expression = match no_winner {
                        NoWinner::FirstIndex => {
                            format!("min({generator}, key=lambda p: p[1], default=(0, 0.0))[0]")
                        }
                        NoWinner::Partial => format!(
                            "(lambda p: None if p is None else p[0])(min({generator}, key=lambda p: p[1], default=None))"
                        ),
                    };
                    Ok((format!("{head}\n    return {expression}\n"), expression))
                }
                _ => Err("an argmin policy is not declared for Python".to_string()),
            }
        }
        rheo_reason::adapter::Body::ValueDispatch { .. } => {
            Err("a value dispatch is not declared for Python".to_string())
        }
        rheo_reason::adapter::Body::ValueReturn { arms, default } => {
            // A guard chain is a branch: each arm returns, and the default is
            // the function's tail. This is Python's spelling of a value whose
            // source form is the early return.
            let mut out = format!("{head}\n");
            for (condition, value) in arms {
                out.push_str(&format!("    if {condition}:\n        return {value}\n"));
            }
            out.push_str(&format!("    return {default}\n"));
            Ok((out.clone(), out))
        }
        rheo_reason::adapter::Body::Recover {
            attempt,
            error,
            fallback,
        } => {
            // A fallible value: the attempt's value, or the fallback when the
            // attempt raises the named exception.
            let attempt = rheo_reason::adapter::unfence_code(attempt);
            let fallback = rheo_reason::adapter::unfence_code(fallback);
            let error = rheo_reason::adapter::unfence_code(error);
            let source = format!(
                "{head}\n    try:\n        return {attempt}\n    except {error}:\n        return {fallback}\n"
            );
            Ok((source.clone(), source))
        }
        rheo_reason::adapter::Body::Fold {
            iter,
            method,
            init,
            acc,
            tail,
            prefix,
        } => {
            // The reduction's identity and tail: a sum is Python's `sum`, a
            // product refuses by name (there is no import-free spelling).
            let expression = match method.as_str() {
                "sum" => format!("sum({iter})"),
                other => {
                    return Err(format!("a Python `{other}` fold is not declared"));
                }
            };
            let mut lead = String::new();
            for (keyword, name, value) in prefix {
                let _ = keyword;
                lead.push_str(&format!("    {name} = {value}\n"));
            }
            match (acc, tail) {
                (Some(acc), Some(tail)) => {
                    let source =
                        format!("{head}\n{lead}    {acc} = {expression}\n    return {tail}\n");
                    Ok((source.clone(), source))
                }
                _ => {
                    let _ = init;
                    Ok((format!("{head}\n    return {expression}\n"), expression))
                }
            }
        }
        rheo_reason::adapter::Body::First { .. } => {
            Err("a first-match is not declared for Python".to_string())
        }
        rheo_reason::adapter::Body::FirstIndex { .. } => {
            Err("a first-index is not declared for Python".to_string())
        }
        Body::Fallback { values, default } => {
            let mut expression = values[0].clone();
            for value in &values[1..] {
                expression = format!("{expression} or {value}");
            }
            expression = format!("{expression} or {default}");
            Ok((format!("{head}\n    return {expression}\n"), expression))
        }
        Body::Leaf(leaf) => py_leaf(leaf, &head),
        Body::ListJoin { .. } => Err("a literal-list join is not declared for Python".to_string()),
        Body::Join {
            collection,
            separator,
        } => {
            let separator = match separator.as_str() {
                "newline" => "\"\\n\"",
                "comma" => "\", \"",
                "space" => "\" \"",
                "empty" => "\"\"",
                other => other,
            };
            let expression = format!("{separator}.join({collection})");
            Ok((format!("{head}\n    return {expression}\n"), expression))
        }
        Body::FilterJoin {
            collection,
            param,
            condition,
            map,
            separator,
        } => {
            let separator = match separator.as_str() {
                "newline" => "\"\\n\"",
                "comma" => "\", \"",
                "space" => "\" \"",
                "empty" => "\"\"",
                other => other,
            };
            let expression = match map {
                Some((binder, value)) => {
                    format!("{separator}.join({value} for {binder} in {collection} if {condition})")
                }
                None => {
                    format!("{separator}.join({param} for {param} in {collection} if {condition})")
                }
            };
            Ok((format!("{head}\n    return {expression}\n"), expression))
        }
        Body::Render { .. } => Err("a render is not declared for Python".to_string()),
        Body::Compute { left, op, right } => {
            let expression = format!("{left} {op} {right}");
            Ok((format!("{head}\n    return {expression}\n"), expression))
        }
        Body::Transform(transform) => {
            let expression = py_comprehension(transform);
            if transform.prefix.is_empty() {
                return Ok((format!("{head}\n    return {expression}\n"), expression));
            }
            // The clauses before the mechanism are the body: a Python writer
            // that spelled only the return would drop them.
            let mut source = py_sequence(&transform.prefix, 1, None)?;
            source.push_str(&format!("    return {expression}\n"));
            Ok((source, expression))
        }
        Body::Restate { steps, tail } => {
            let mut out = format!("{head}\n");
            for (binding, value) in steps {
                out.push_str(&format!("    {binding} = {value}\n"));
            }
            out.push_str(&format!("    return {tail}\n"));
            Ok((out.clone(), out))
        }
        Body::Guards { arms, otherwise } => {
            let mut out = format!("{head}\n");
            for (condition, outcome) in arms {
                out.push_str(&format!("    if {condition}:\n        return {outcome}\n"));
            }
            out.push_str(&format!("    return {otherwise}\n"));
            Ok((out.clone(), out))
        }
        Body::State(steps) => {
            let mut out = format!("{head}\n");
            for step in steps {
                let call = match step.relation {
                    rheo_reason::adapter::StateRelation::InsertFront => {
                        format!("{}.insert(0, {})", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::Append => {
                        format!("{}.append({})", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::DropLast => {
                        format!("{}.pop()", step.collection)
                    }
                    rheo_reason::adapter::StateRelation::DropFirst => {
                        format!("{}.pop(0)", step.collection)
                    }
                    rheo_reason::adapter::StateRelation::Set => {
                        format!("{} = {}", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::Add => {
                        format!("{} += {}", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::Subtract => {
                        format!("{} -= {}", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::Multiply => {
                        format!("{} *= {}", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::Divide => {
                        format!("{} /= {}", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::AppendText => {
                        format!("{} += {}", step.collection, step.value)
                    }
                };
                match &step.guard {
                    Some(guard) => {
                        let condition = if guard.negated {
                            format!("not {}", guard.subject)
                        } else {
                            guard.subject.clone()
                        };
                        out.push_str(&format!("    if {condition}:\n        {call}\n"));
                    }
                    None => out.push_str(&format!("    {call}\n")),
                }
            }
            Ok((out.clone(), out))
        }
        Body::Reduce {
            reduction,
            transform,
            identity,
            ..
        } => {
            if !transform.prefix.is_empty() {
                return Err("a reduction after statements is not declared for Python".to_string());
            }
            let collection = &transform.collection;
            if !py_collection_expression(collection) {
                return Err(format!(
                    "a Python reduction over `{collection}` is not declared; name the collection as one expression over the parameters"
                ));
            }
            let simple = transform.filter.is_none() && transform.map.is_none();
            let expression = match (reduction, simple) {
                (Reduction::Sum, true) => format!("sum({collection})"),
                (Reduction::Sum, false) => {
                    let binder = py_binder(transform);
                    format!(
                        "sum({} for {} in {collection}{})",
                        py_item(transform, binder),
                        binder,
                        py_guard(transform, binder)
                    )
                }
                (Reduction::Product, true) => {
                    let source = format!(
                        "{head}\n    total = 1\n    for value in {collection}:\n        total *= value\n    return total\n"
                    );
                    return Ok((source, format!("loop over {collection}")));
                }
                (Reduction::Product, false) => {
                    return Err(
                        "a Python product with a filter or a map is not declared".to_string()
                    );
                }
                (Reduction::Count, true) => format!("len({collection})"),
                (Reduction::Count, false) => format!("len({})", py_comprehension(transform)),
                (Reduction::Max, true) => format!("max({collection}, default=None)"),
                (Reduction::Max, false) => {
                    let binder = py_binder(transform);
                    format!(
                        "max(({} for {} in {collection}{}), default=None)",
                        py_item(transform, binder),
                        binder,
                        py_guard(transform, binder)
                    )
                }
                (Reduction::Min, true) => format!("min({collection}, default=None)"),
                (Reduction::Min, false) => {
                    let binder = py_binder(transform);
                    format!(
                        "min(({} for {} in {collection}{}), default=None)",
                        py_item(transform, binder),
                        binder,
                        py_guard(transform, binder)
                    )
                }
                (Reduction::Average, true) => format!(
                    "({} if not {collection} else sum({collection}) / len({collection}))",
                    identity.as_deref().unwrap_or("0.0")
                ),
                (Reduction::Average, false) => format!(
                    "({} if not {comp} else sum({comp}) / len({comp}))",
                    identity.as_deref().unwrap_or("0.0"),
                    comp = py_comprehension(transform)
                ),
            };
            Ok((format!("{head}\n    return {expression}\n"), expression))
        }
        Body::Sequence { stmts, tail, .. } => {
            let mut out = format!("{head}\n");
            out.push_str(&py_sequence(stmts, 1, tail.as_deref())?);
            Ok((out.clone(), out))
        }
        Body::SequenceBody { stmts, tail } => {
            // A value tail is the expression emitter's; a statement tail has
            // no composition in this pass, and refuses by name.
            if !matches!(
                tail.as_ref(),
                rheo_reason::adapter::Body::Fallback { .. }
                    | rheo_reason::adapter::Body::Quote { .. }
            ) {
                return Err("a statement tail is not composed for Python".to_string());
            }
            let mut out = format!("{head}\n");
            out.push_str(&py_sequence(stmts, 1, None)?);
            let (_, expression) = py_source(name, params, ret, is_async, tail)?;
            out.push_str(&format!("    return {expression}\n"));
            Ok((out.clone(), out))
        }
        Body::Quote { value } => {
            // A quoted value is the source's own expression: the reader
            // attributed it, so the emitter returns it as written.
            let source = format!("{head}\n    return {value}\n");
            Ok((source, value.clone()))
        }
        Body::Quantify { .. } => {
            Err("a quantified body has no Python emitter yet; the node is declared".to_string())
        }
        Body::LoopThen { .. } => Err(
            "a loop continuation has a quoted tail; the Python emitter is not declared".to_string(),
        ),
    }
}

/// A leaf operation: a one-line effect; a Python spelling that is not declared
/// refuses by name, and a scan emits the index loop the source's body states.
fn py_leaf(leaf: &rheo_reason::adapter::Leaf, head: &str) -> Result<(String, String), String> {
    use rheo_reason::adapter::LeafOp;
    match leaf.op {
        LeafOp::QuotientRemainder | LeafOp::DigitCount => {
            Err("this row is emitted by its request writer, not the body emitter".to_string())
        }
        LeafOp::LastSegment => Err("a last path segment is not declared for Python".to_string()),
        LeafOp::PathTail => Err("a normalized path name is not declared for Python".to_string()),
        LeafOp::GuardedJoin => Err("a guarded list join is not declared for Python".to_string()),
        LeafOp::JsonPairs => {
            Err("a JSON key-value recovery is not declared for Python".to_string())
        }
        LeafOp::EmptyDefault => Err("an empty value is not declared for Python".to_string()),
        LeafOp::Utf8Slice => Err("a UTF-8 slice is not declared for Python".to_string()),
        LeafOp::WriteBackwards => {
            Err("a backwards decimal write is not declared for Python".to_string())
        }
        LeafOp::Scan => {
            let source = leaf.value(0)?;
            let delimiter = leaf.value(1)?.replace('\'', "\\\'");
            let default = leaf.value(2)?;
            let otherwise = if default == "null" { "None" } else { default };
            let expression = format!(
                "indices = []\n    start = 0\n    while True:\n        index = {source}.find('{delimiter}', start)\n        if index == -1:\n            break\n        indices.append(index)\n        start = index + 1\n    return indices[-1] if len(indices) % 2 == 1 else {otherwise}"
            );
            Ok((format!("{head}\n    {expression}\n"), expression))
        }
    }
}

/// A guard and its arms. An arm whose only statement is another guard is the
/// `elif` spelling at the same indent, whatever depth the chain reaches; any
/// other block is `else`.
/// A sentence's guard as Python code: `X is false` is `not X`, and a fenced
/// expression is the expression itself. The sentence is prose; the writer must
/// not emit a sentence fragment as code.
fn py_condition(cond: &str) -> String {
    let cond = cond.trim();
    if let Some(inner) = cond.strip_suffix(" is false") {
        let inner = inner.trim().trim_matches('`').trim();
        return format!("not {inner}");
    }
    if cond.starts_with('`') && cond.ends_with('`') && cond.len() > 2 {
        return cond.trim_matches('`').trim().to_string();
    }
    cond.to_string()
}

fn py_when(
    out: &mut String,
    cond: &str,
    then: &[rheo_reason::adapter::Stmt],
    otherwise: &[rheo_reason::adapter::Stmt],
    indent: usize,
    keyword: &str,
) -> Result<(), String> {
    use rheo_reason::adapter::Stmt;
    let pad = "    ".repeat(indent);
    let cond = py_condition(cond);
    out.push_str(&format!("{pad}{keyword} {cond}:\n"));
    out.push_str(&py_sequence(then, indent + 1, None)?);
    if otherwise.is_empty() {
        return Ok(());
    }
    if let [
        Stmt::When {
            cond,
            then,
            otherwise,
            ..
        },
    ] = otherwise
    {
        return py_when(out, cond, then, otherwise, indent, "elif");
    }
    out.push_str(&format!("{pad}else:\n"));
    out.push_str(&py_sequence(otherwise, indent + 1, None)?);
    Ok(())
}

/// A statement sequence, one `Stmt` row per statement: Python's own syntax
/// for the shared block IR. The forms are the source's; an unread row refuses.
fn py_sequence(
    stmts: &[rheo_reason::adapter::Stmt],
    indent: usize,
    tail: Option<&str>,
) -> Result<String, String> {
    let mut out = String::new();
    for stmt in stmts {
        out.push_str(&py_stmt(stmt, indent)?);
    }
    if let Some(tail) = tail {
        out.push_str(&format!(
            "{}return {tail}
",
            "    ".repeat(indent)
        ));
    }
    if stmts.is_empty() && tail.is_none() {
        out.push_str(&format!("{}pass\n", "    ".repeat(indent)));
    }
    Ok(out)
}

fn py_stmt(stmt: &rheo_reason::adapter::Stmt, indent: usize) -> Result<String, String> {
    use rheo_reason::adapter::Stmt;
    let pad = "    ".repeat(indent);
    let inner = "    ".repeat(indent + 1);
    match stmt {
        Stmt::Let { decl, value, .. } => {
            // The source's declaration is the surface: `out: dict[str, int]`
            // keeps its annotation. A `mut` is Rust's keyword, not Python's.
            let decl = decl.trim().trim_start_matches("mut ").trim();
            Ok(format!("{pad}{decl} = {}\n", py_expr(value)?))
        }
        Stmt::Store { value, .. } => {
            // `py_reindent` places the first line at the pad and each
            // continuation at the pad plus its own shift.
            let value = py_reindent(value, &pad);
            let head = value.trim_start();
            if (head.starts_with("def ")
                || head.starts_with("class ")
                || head.starts_with("async def "))
                && !value.contains('\n')
            {
                // A head without its body is not a program; the reader quotes
                // the whole declaration.
                return Err("a nested definition's body is not in its span".to_string());
            }
            Ok(format!("{value}\n"))
        }
        Stmt::Return { value, .. } => {
            if value.trim().is_empty() {
                Ok(format!("{pad}return\n"))
            } else {
                // The keyword places the first line; the continuation lines
                // keep the block's indentation.
                let value = py_reindent(value, &pad);
                Ok(format!("{pad}return {}\n", value.trim_start()))
            }
        }
        Stmt::ReturnIf { cond, value, .. } => Ok(format!("{pad}if {cond}:\n{inner}return {value}\n")),
        Stmt::Mutate {
            collection,
            op,
            value,
            guard,
            ..
        } => {
            let call = py_state_call(op, collection, value.as_ref())?;
            match guard {
                Some(guard) => {
                    let cond = if guard.negated {
                        format!("not {}", guard.text)
                    } else {
                        guard.text.clone()
                    };
                    if guard.braced {
                        Ok(format!("{pad}if {cond}:\n{inner}{call}\n"))
                    } else {
                        Ok(format!("{pad}if {cond}: {call}\n"))
                    }
                }
                None => Ok(format!("{pad}{call}\n")),
            }
        }
        Stmt::When {
            cond,
            then,
            otherwise,
            ..
        } => {
            if cond.trim_start().starts_with("let ") {
                return Err("Python has no `if let`".to_string());
            }
            let mut out = String::new();
            py_when(&mut out, cond, then, otherwise, indent, "if")?;
            Ok(out)
        }
        Stmt::While {
            cond,
            body,
            completion,
        } => {
            let mut out = format!("{pad}while {cond}:\n");
            out.push_str(&py_sequence(body, indent + 1, None)?);
            if let Some(arm) = completion {
                out.push_str(&format!("{pad}else:\n"));
                out.push_str(&py_sequence(arm, indent + 1, None)?);
            }
            Ok(out)
        }
        Stmt::With {
            keyword,
            bindings,
            body,
        } => {
            // The header is the source's own scope: every manager on one line,
            // then the body re-indented one level.
            let header = bindings
                .iter()
                .map(|(resource, binder)| match binder.is_empty() {
                    true => resource.clone(),
                    false => format!("{resource} as {binder}"),
                })
                .collect::<Vec<_>>()
                .join(", ");
            let mut out = format!("{pad}{keyword} {header}:\n");
            out.push_str(&py_sequence(body, indent + 1, None)?);
            Ok(out)
        }
        Stmt::Try {
            attempt,
            handlers,
            success,
            finally,
        } => {
            // The caught type and every body are the source's; each body is
            // re-indented one level under its header.
            let mut out = format!("{pad}try:\n");
            out.push_str(&py_sequence(attempt, indent + 1, None)?);
            for (error, fallback) in handlers {
                out.push_str(&format!("{pad}except {error}:\n"));
                out.push_str(&py_sequence(fallback, indent + 1, None)?);
            }
            if let Some(body) = success {
                out.push_str(&format!("{pad}else:\n"));
                out.push_str(&py_sequence(body, indent + 1, None)?);
            }
            if let Some(closing) = finally {
                out.push_str(&format!("{pad}finally:\n"));
                out.push_str(&py_sequence(closing, indent + 1, None)?);
            }
            Ok(out)
        }
        Stmt::Loop {
            keyword,
            pattern,
            iter,
            body,
            completion,
        } => {
            if keyword == "loop" {
                return Err("an eternal loop is not declared for Python".to_string());
            }
            let mut out = format!("{pad}{keyword} {pattern} in {iter}:\n");
            out.push_str(&py_sequence(body, indent + 1, None)?);
            if let Some(arm) = completion {
                out.push_str(&format!("{pad}else:\n"));
                out.push_str(&py_sequence(arm, indent + 1, None)?);
            }
            Ok(out)
        }
        Stmt::Fold {
            seed,
            init,
            pattern,
            iter,
            sum,
            value,
        } => {
            let op = if *sum { "+=" } else { "*=" };
            Ok(format!(
                "{pad}{seed} = {init}\n{pad}for {pattern} in {iter}:\n{inner}{seed} {op} {value}\n"
            ))
        }
        Stmt::Match { scrutinee, arms } => {
            // Python's own dispatch: one `match`, one `case` per arm, each
            // body re-indented one level under its pattern.
            let mut out = format!("{pad}match {scrutinee}:\n");
            let arm_pad = format!("{pad}    ");
            for (pattern, body, tail, _) in arms {
                out.push_str(&format!("{arm_pad}case {pattern}:\n"));
                if body.is_empty() {
                    match tail {
                        Some(tail) => out.push_str(&format!("{pad}        {tail}\n")),
                        None => out.push_str(&format!("{pad}        pass\n")),
                    }
                } else {
                    out.push_str(&py_sequence(body, indent + 2, None)?);
                }
                if let Some(tail) = tail
                    && !body.is_empty()
                {
                    out.push_str(&format!("{pad}        {tail}\n"));
                }
            }
            Ok(out)
        }
    }
}

/// A mutation's Python spelling.
fn py_state_call(
    op: &rheo_reason::adapter::StateRelation,
    collection: &str,
    value: Option<&rheo_reason::adapter::Expr>,
) -> Result<String, String> {
    use rheo_reason::adapter::StateRelation;
    let value = value.map(py_expr).transpose()?.unwrap_or_default();
    Ok(match op {
        StateRelation::InsertFront => format!("{collection}.insert(0, {value})"),
        StateRelation::Append => format!("{collection}.append({value})"),
        StateRelation::DropLast => format!("{collection}.pop()"),
        StateRelation::DropFirst => format!("{collection}.pop(0)"),
        StateRelation::Set => format!("{collection} = {value}"),
        StateRelation::Add => format!("{collection} += {value}"),
        StateRelation::Subtract => format!("{collection} -= {value}"),
        StateRelation::Multiply => format!("{collection} *= {value}"),
        StateRelation::Divide => format!("{collection} /= {value}"),
        StateRelation::AppendText => format!("{collection} += {value}"),
    })
}

fn py_expr(expr: &rheo_reason::adapter::Expr) -> Result<String, String> {
    use rheo_reason::adapter::Expr;
    match expr {
        Expr::Text(text) | Expr::Code(text) => Ok(text.clone()),
        Expr::Binary { left, op, right } => Ok(format!("{left} {op} {right}")),
        Expr::Pipeline { .. } | Expr::FoldBy(_) => {
            Err("a pipeline value in a statement is not declared for Python".to_string())
        }
    }
}

/// A quoted span at a new indentation. Code lines shift with the block; a line
/// inside a triple-quoted string is literal content, so it keeps the column the
/// source gave it (the reader preserved that column on purpose).
fn py_reindent(value: &str, pad: &str) -> String {
    let mut quoting = Quoting::None;
    let mut open = Vec::new();
    let mut lines = value.lines();
    let Some(first) = lines.next() else {
        return String::new();
    };
    let base = first.chars().take_while(|ch| *ch == ' ').count();
    let mut out = format!("{}{}", pad, first.trim_start());
    track_brackets(first, &mut quoting, &mut open);
    for line in lines {
        // A blank line inside a multi-line value is content: a docstring's
        // paragraph break is the string's own text, and dropping it rewrites
        // the source. Nothing else in a body carries a blank line.
        if quoting != Quoting::None {
            out.push('\n');
            out.push_str(line.trim_end());
            track_brackets(line, &mut quoting, &mut open);
            continue;
        }
        if line.trim().is_empty() {
            out.push('\n');
            track_brackets(line, &mut quoting, &mut open);
            continue;
        }
        let indent = line.chars().take_while(|ch| *ch == ' ').count();
        let shift = indent.saturating_sub(base);
        out.push_str(&format!(
            "\n{pad}{}{}",
            " ".repeat(shift),
            line.trim_start()
        ));
        track_brackets(line, &mut quoting, &mut open);
    }
    out
}

fn py_comprehension(transform: &rheo_reason::adapter::Transform) -> String {
    // The binder is the sentence's, not a canonical `x`: a comprehension that
    // renames its variable re-emits a different body.
    let binder = py_binder(transform);
    format!(
        "[{} for {} in {}{}]",
        py_item(transform, binder),
        binder,
        transform.collection,
        py_guard(transform, binder)
    )
}

/// The comprehension's variable: the map's parameter, else the filter's.
fn py_binder(transform: &rheo_reason::adapter::Transform) -> &str {
    if let Some((param, _)) = &transform.map {
        return param;
    }
    transform
        .filter
        .as_ref()
        .and_then(|filter| filter.variable())
        .unwrap_or("x")
}

/// The item of the comprehension: the map's expression under the binder, or
/// the binder itself for a filter alone.
fn py_item<'a>(transform: &'a rheo_reason::adapter::Transform, binder: &'a str) -> String {
    match &transform.map {
        Some((param, value)) => rename(value, param, binder),
        None => binder.to_string(),
    }
}

fn py_guard(transform: &rheo_reason::adapter::Transform, binder: &str) -> String {
    transform
        .filter
        .as_ref()
        .map(|filter| match filter.value_predicate() {
            Some(predicate) => {
                // A pattern binder (`old, new`) names its own variables: the
                // predicate is written in those names, so renaming it would
                // rewrite `old` to the whole pattern.
                if rheo_reason::adapter::is_binder_pattern(binder) {
                    return format!(" if {predicate}");
                }
                let var = filter.variable().unwrap_or(binder);
                format!(" if {}", rename(&predicate, var, binder))
            }
            None => format!(
                " if {} {} {}",
                binder,
                filter.operator(),
                filter.threshold()
            ),
        })
        .unwrap_or_default()
}

fn rename(expression: &str, from: &str, to: &str) -> String {
    if from == to {
        return expression.to_string();
    }
    let mut out = String::new();
    let mut word = String::new();
    for ch in expression.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            word.push(ch);
        } else {
            if !word.is_empty() {
                out.push_str(if word == from { to } else { &word });
                word.clear();
            }
            out.push(ch);
        }
    }
    if !word.is_empty() {
        out.push_str(if word == from { to } else { &word });
    }
    out
}

/// A Python docstring: the owner it documents, its text, and the 1-based
/// source line where its first content line sits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocString {
    /// `""` for the module, the class name, or `Class.method` / `function`.
    pub owner: String,
    pub text: String,
    /// The first non-empty content line, in source coordinates.
    pub line: usize,
}

/// The docstring attached to the function a printed name resolves to. A
/// property setter/deleter shares its getter's `Class.name` docstring.
pub fn documented_contract(source: &str, name: &str) -> Option<String> {
    let key = name
        .strip_suffix(".setter")
        .or_else(|| name.strip_suffix(".deleter"))
        .unwrap_or(name);
    docstrings(source)
        .into_iter()
        .find(|doc| doc.owner == key)
        .map(|doc| doc.text)
}

/// Every module, class and function docstring, in source order.
///
/// Only the triple-quoted forms (`"""…"""`, `'''…'''`) are read; a bytes or
/// f-string literal is not a document, and an empty docstring is not a
/// document either. The text keeps its interior indentation beyond the
/// docstring's own margin; the layout is the reader's question.
pub fn docstrings(source: &str) -> Vec<DocString> {
    let lines: Vec<&str> = source.lines().collect();
    let literals = triple_literals(source);
    let mut found: Vec<(usize, DocString)> = Vec::new();
    if let Some(literal) = module_literal(&lines, &literals)
        && let Some((text, line)) = doc_text(source, literal)
    {
        found.push((
            literal.start_line,
            DocString {
                owner: String::new(),
                text,
                line,
            },
        ));
    }
    let mut stack: Vec<(usize, bool, String)> = Vec::new();
    for header in headers(&lines, &literals) {
        while stack
            .last()
            .is_some_and(|(indent, _, _)| *indent >= header.indent)
        {
            stack.pop();
        }
        let owner = if header.is_class {
            header.name.clone()
        } else {
            stack
                .iter()
                .rev()
                .find(|(_, is_class, _)| *is_class)
                .map(|(_, _, class)| format!("{}.{}", class, header.name))
                .unwrap_or_else(|| header.name.clone())
        };
        stack.push((header.indent, header.is_class, header.name.clone()));
        let Some(literal) = doc_literal_for(&header, &lines, &literals) else {
            continue;
        };
        if let Some((text, line)) = doc_text(source, literal) {
            found.push((literal.start_line, DocString { owner, text, line }));
        }
    }
    found.sort_by_key(|(start, _)| *start);
    found.into_iter().map(|(_, doc)| doc).collect()
}

/// A triple-quoted literal found by the scanner.
struct Literal {
    start_line: usize,
    end_line: usize,
    /// Byte column where the literal's prefix (possibly empty) begins.
    prefix_col: usize,
    content_start: usize,
    close_start: usize,
    /// False for a bytes or f-string, which is not a docstring.
    doc: bool,
}

fn masked(literals: &[Literal], line: usize) -> bool {
    literals
        .iter()
        .any(|literal| line > literal.start_line && line <= literal.end_line)
}

fn literal_at(literals: &[Literal], line: usize, col: usize) -> Option<&Literal> {
    literals
        .iter()
        .find(|literal| literal.doc && literal.start_line == line && literal.prefix_col == col)
}

fn indent_of(line: &str) -> usize {
    line.chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .count()
}

fn strip_indent(line: &str, count: usize) -> String {
    let mut out = String::with_capacity(line.len());
    let mut removed = 0usize;
    for ch in line.chars() {
        if removed < count && (ch == ' ' || ch == '\t') {
            removed += 1;
            continue;
        }
        out.push(ch);
    }
    out
}

/// The triple-quoted literals, with the byte and line coordinates needed to
/// tell a docstring from an ordinary string.
fn triple_literals(source: &str) -> Vec<Literal> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut at = 0usize;
    let mut line = 1usize;
    let mut line_start = 0usize;
    while at < bytes.len() {
        match bytes[at] {
            b'\n' => {
                line += 1;
                at += 1;
                line_start = at;
            }
            b'#' => {
                while at < bytes.len() && bytes[at] != b'\n' {
                    at += 1;
                }
            }
            quote @ (b'\'' | b'"') => {
                let mut prefix_start = at;
                while prefix_start > line_start && bytes[prefix_start - 1].is_ascii_alphabetic() {
                    prefix_start -= 1;
                }
                let prefix = &source[prefix_start..at];
                let raw = prefix.chars().any(|ch| ch == 'r' || ch == 'R');
                let doc = !prefix.chars().any(|ch| matches!(ch, 'f' | 'F' | 'b' | 'B'));
                let triple =
                    at + 2 < bytes.len() && bytes[at + 1] == quote && bytes[at + 2] == quote;
                if !triple {
                    // A single-line string: skip its body so a quote inside a
                    // comment or another string cannot open a literal.
                    at += 1;
                    while at < bytes.len() {
                        match bytes[at] {
                            b'\n' => break,
                            b'\\' if !raw => at += 2,
                            ch if ch == quote => {
                                at += 1;
                                break;
                            }
                            _ => at += 1,
                        }
                    }
                    continue;
                }
                let open_line = line;
                let content_start = at + 3;
                let close = close_triple(bytes, content_start, quote, raw);
                let end = close.map_or(bytes.len(), |close| close + 3);
                if let Some(close) = close {
                    let end_line =
                        open_line + bytes[at..end].iter().filter(|b| **b == b'\n').count();
                    out.push(Literal {
                        start_line: open_line,
                        end_line,
                        prefix_col: prefix_start - line_start,
                        content_start,
                        close_start: close,
                        doc,
                    });
                }
                let mut scan = at;
                while scan < end {
                    if bytes[scan] == b'\n' {
                        line += 1;
                        line_start = scan + 1;
                    }
                    scan += 1;
                }
                at = end;
            }
            _ => at += 1,
        }
    }
    out
}

fn close_triple(bytes: &[u8], from: usize, quote: u8, raw: bool) -> Option<usize> {
    let mut at = from;
    while at + 2 < bytes.len() {
        if bytes[at] == quote
            && bytes[at + 1] == quote
            && bytes[at + 2] == quote
            && (raw || !escaped(bytes, at))
        {
            return Some(at);
        }
        at += 1;
    }
    None
}

fn escaped(bytes: &[u8], at: usize) -> bool {
    let mut backslashes = 0usize;
    while at > backslashes && bytes[at - 1 - backslashes] == b'\\' {
        backslashes += 1;
    }
    backslashes % 2 == 1
}

/// The docstring text and its first content line. The margin is the common
/// indentation of the lines after the first; the first line is its own.
/// Leading and trailing blank lines are not content and are dropped, so text
/// line 1 is the reported line and a relative claim line maps by addition.
fn doc_text(source: &str, literal: &Literal) -> Option<(String, usize)> {
    let raw = source.get(literal.content_start..literal.close_start)?;
    let mut lines: Vec<String> = raw.split('\n').map(str::to_string).collect();
    let margin = lines
        .iter()
        .skip(1)
        .filter(|line| !line.trim().is_empty())
        .map(|line| indent_of(line))
        .min()
        .unwrap_or(0);
    for (index, line) in lines.iter_mut().enumerate() {
        *line = if index == 0 {
            line.trim_start().to_string()
        } else {
            strip_indent(line, margin)
        };
        *line = line.trim_end().to_string();
    }
    let first = lines.iter().position(|line| !line.trim().is_empty())?;
    lines.drain(..first);
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    Some((lines.join("\n"), literal.start_line + first))
}

/// The first statement of the module, if it is a string literal.
fn module_literal<'a>(lines: &[&str], literals: &'a [Literal]) -> Option<&'a Literal> {
    for (index, line) in lines.iter().enumerate() {
        let number = index + 1;
        if masked(literals, number) {
            continue;
        }
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let col = line.len() - line.trim_start().len();
        return literal_at(literals, number, col);
    }
    None
}

struct Header {
    indent: usize,
    is_class: bool,
    name: String,
    colon_line: usize,
    colon_col: usize,
}

/// The `class`, `def` and `async def` headers, in source order. A header may
/// span lines while its parameter list is open or its line continues with a
/// backslash; the colon at bracket depth zero ends it.
fn headers(lines: &[&str], literals: &[Literal]) -> Vec<Header> {
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        let number = index + 1;
        if masked(literals, number) {
            index += 1;
            continue;
        }
        let raw = lines[index];
        let indent = indent_of(raw);
        let text = raw.trim_start();
        let (is_class, rest) = if let Some(rest) = text.strip_prefix("class ") {
            (true, rest)
        } else if let Some(rest) = text.strip_prefix("async def ") {
            (false, rest)
        } else if let Some(rest) = text.strip_prefix("def ") {
            (false, rest)
        } else {
            index += 1;
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .collect();
        if name.is_empty() {
            index += 1;
            continue;
        }
        let mut depth = 0isize;
        let mut found = None;
        let mut scan_line = index;
        let mut from = raw.len() - rest.len() + name.len();
        'header: while scan_line < lines.len() {
            let body = if scan_line == index {
                raw
            } else {
                lines[scan_line]
            };
            if scan_line != index && masked(literals, scan_line + 1) {
                // A continuation line inside a string literal is not the
                // header's own syntax; the shape is refused, not guessed.
                break;
            }
            let bytes = body.as_bytes();
            let mut col = from;
            let mut quote: Option<u8> = None;
            while col < bytes.len() {
                if let Some(open) = quote {
                    if bytes[col] == open {
                        quote = None;
                    }
                    col += 1;
                    continue;
                }
                match bytes[col] {
                    b'\'' | b'"' => quote = Some(bytes[col]),
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => depth -= 1,
                    b'#' => break 'header,
                    b':' if depth == 0 => {
                        found = Some((scan_line, col));
                        break 'header;
                    }
                    _ => {}
                }
                col += 1;
            }
            if depth > 0 || body.trim_end().ends_with('\\') {
                scan_line += 1;
                from = 0;
                continue;
            }
            break;
        }
        let Some((colon_line, colon_col)) = found else {
            index += 1;
            continue;
        };
        out.push(Header {
            indent,
            is_class,
            name,
            colon_line,
            colon_col,
        });
        index = colon_line + 1;
    }
    out
}

/// The docstring literal that opens a header's block, if the first statement
/// of the block is a string literal.
fn doc_literal_for<'a>(
    header: &Header,
    lines: &[&str],
    literals: &'a [Literal],
) -> Option<&'a Literal> {
    let colon = lines.get(header.colon_line)?;
    let rest = &colon[header.colon_col + 1..];
    let trimmed = rest.trim_start();
    if !trimmed.is_empty() && !trimmed.starts_with('#') {
        let col = colon.len() - trimmed.len();
        return literal_at(literals, header.colon_line + 1, col);
    }
    let mut index = header.colon_line + 1;
    while index < lines.len() {
        let number = index + 1;
        if masked(literals, number) {
            index += 1;
            continue;
        }
        let raw = lines[index];
        if raw.trim().is_empty() || raw.trim_start().starts_with('#') {
            index += 1;
            continue;
        }
        if indent_of(raw) <= header.indent {
            return None;
        }
        let col = raw.len() - raw.trim_start().len();
        return literal_at(literals, number, col);
    }
    None
}

/// The Python adapter's syntax surface for the shared engine.
pub struct PythonAdapter;

pub static ADAPTER: PythonAdapter = PythonAdapter;

/// The bare pytest-style function harness: import each `test*.py`, call every
/// `test_*` function, and report failures and the count. No pytest dependency.
pub const PY_FUNCTION_HARNESS: &str = r#"
import importlib.util, inspect, pathlib, sys
sys.path.insert(0, ".")
ran = 0
failures = 0
for path in sorted(pathlib.Path(".").rglob("test*.py")):
    if any(part in (".venv", "__pycache__", ".git") for part in path.parts):
        continue
    try:
        spec = importlib.util.spec_from_file_location(path.stem, path)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
    except Exception as error:
        failures += 1
        print(f"FAIL {path}::<import>: {type(error).__name__}: {error}")
        continue
    for name, fn in inspect.getmembers(mod, inspect.isfunction):
        if name.startswith("test"):
            ran += 1
            try:
                fn()
            except Exception as error:
                failures += 1
                print(f"FAIL {path}::{name}: {type(error).__name__}: {error}")
print(f"RAN {ran}")
sys.exit(1 if failures or ran == 0 else 0)
"#;

/// A shell oracle for Python: `unittest discover` first, then the bare
/// pytest-style harness only when unittest found no tests (exit 5).
pub fn py_test_command(start: &str) -> String {
    format!(
        "python3 -B -m unittest discover -s {start} -p 'test*.py' || {{ status=$?; if [ \"$status\" -eq 5 ]; then python3 -B -c '{PY_FUNCTION_HARNESS}'; else exit \"$status\"; fi; }}"
    )
}

/// Collect Python test files under `dir` that the derived oracle can run.
fn collect_python_test_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if matches!(
                name.as_str(),
                ".git" | ".venv" | "__pycache__" | "node_modules" | "target"
            ) {
                continue;
            }
            collect_python_test_files(&path, out);
        } else if name.starts_with("test") && name.ends_with(".py") {
            out.push(path);
        }
    }
}

fn is_python_test_name(name: &str) -> bool {
    name.starts_with("test") && name.ends_with(".py")
}

/// Whether `text` mentions `stem` as a Python identifier or path segment.
fn mentions_stem(text: &str, stem: &str) -> bool {
    text.split(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .any(|token| token == stem)
}

/// A test file covers the target if its name or source names the module.
fn test_file_references(test: &Path, target_stem: &str) -> bool {
    let named = test
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| mentions_stem(name, target_stem));
    if named {
        return true;
    }
    std::fs::read_to_string(test).is_ok_and(|text| mentions_stem(&text, target_stem))
}

fn python_relative(root: &Path, file: &Path) -> std::path::PathBuf {
    if let Ok(relative) = file.strip_prefix(root) {
        return relative.to_path_buf();
    }
    if let Ok(cwd) = std::env::current_dir() {
        let absolute = if file.is_absolute() {
            file.to_path_buf()
        } else {
            cwd.join(file)
        };
        if let Ok(relative) = absolute.strip_prefix(root) {
            return relative.to_path_buf();
        }
    }
    file.to_path_buf()
}

/// Whether the derived oracle has a test for this file. A project may carry
/// tests for other scripts; a Python file with no covering test uses the
/// short `py_compile` source check instead of the long inline test harness.
fn has_python_tests_for(root: &Path, file: &Path, start: &str) -> bool {
    let mut tests = Vec::new();
    collect_python_test_files(&root.join(start), &mut tests);
    if tests.is_empty() {
        return false;
    }
    let name = file
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    if is_python_test_name(name) {
        return true;
    }
    let relative = python_relative(root, file);
    let stem = relative
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty());
    let Some(stem) = stem else {
        return false;
    };
    tests
        .iter()
        .any(|test| test_file_references(test, stem))
}

fn py_compile_command(file: &Path) -> String {
    let display = file.to_string_lossy();
    let quoted = format!("'{}'", display.replace('\'', "'\\''"));
    format!("python3 -B -m py_compile {quoted}")
}

impl rheo_reason::adapter::CodeAdapter for PythonAdapter {
    fn name(&self) -> &'static str {
        "Python"
    }

    fn optimize_kind(&self) -> rheo_reason::adapter::OptimizeKind {
        rheo_reason::adapter::OptimizeKind::Python
    }

    fn formatter(&self) -> Option<(&'static str, &'static [&'static str])> {
        Some(("black", &["-q"]))
    }

    fn test_command(&self, root: &std::path::Path, file: &std::path::Path) -> Option<String> {
        let relative = python_relative(root, file);
        let in_tests = relative
            .components()
            .next()
            .is_some_and(|part| part.as_os_str() == "tests");
        let parent_start = relative
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty() && *parent != Path::new("."))
            .and_then(|parent| parent.to_str());
        let start = if in_tests || root.join("tests").is_dir() {
            "tests".to_string()
        } else if parent_start.is_some_and(|start| has_python_tests_for(root, file, start)) {
            parent_start.unwrap_or(".").to_string()
        } else {
            ".".to_string()
        };
        if !has_python_tests_for(root, file, &start) {
            return Some(py_compile_command(&relative));
        }
        Some(py_test_command(&start))
    }

    fn syntax_check(&self, source: &str) -> Result<(), String> {
        use std::io::Write;
        let mut child = std::process::Command::new("python3")
            .args(["-c", "import ast,sys; ast.parse(sys.stdin.read())"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|error| format!("python3 is required for the syntax gate: {error}"))?;
        child
            .stdin
            .as_mut()
            .ok_or("python3 has no stdin")?
            .write_all(source.as_bytes())
            .map_err(|error| format!("python3 stdin: {error}"))?;
        drop(child.stdin.take());
        let output = child
            .wait_with_output()
            .map_err(|error| format!("python3: {error}"))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }

    fn doc_claim(&self, source: &str, name: &str) -> Option<(String, usize)> {
        let key = name
            .strip_suffix(".setter")
            .or_else(|| name.strip_suffix(".deleter"))
            .unwrap_or(name);
        docstrings(source)
            .into_iter()
            .find(|doc| doc.owner == key)
            .map(|doc| (doc.text, doc.line))
    }

    fn function_names(&self, source: &str) -> Vec<String> {
        function_names(source)
    }

    fn function_range(&self, source: &str, name: &str) -> Option<(usize, usize)> {
        function_range(source, name)
    }

    fn defined(&self, _source: &str, _name: &str) -> bool {
        true
    }

    fn explain(&self, source: &str, name: &str) -> Result<String, String> {
        explain_function(source, name)
    }

    fn entry_point(&self, source: &str, name: &str) -> bool {
        entry_point(source, name)
    }

    fn documented_contract(&self, source: &str, name: &str) -> Option<String> {
        documented_contract(source, name)
    }

    fn contract_verdict(
        &self,
        source: &str,
        name: &str,
        path: &std::path::Path,
    ) -> Option<rheo_reason::adapter::ContractVerdict> {
        let doc = documented_contract(source, name)?;
        let bare = bare_name(name);
        let doc_span = format!("{} (doc)", path.display());
        Some(rheo_reason::adapter::py_contract::check(
            &doc, source, bare, &doc_span,
        ))
    }

    fn is_test_path(&self, path: &std::path::Path) -> bool {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
        (name.starts_with("test_") && name.ends_with(".py")) || name.ends_with("_test.py")
    }

    fn function_body(&self, source: &str, name: &str) -> Option<String> {
        function_body(source, name).ok()
    }

    fn declaration_contract(&self, source: &str, name: &str) -> Result<String, String> {
        let header =
            function_header(source, name).ok_or_else(|| format!("no source declaration for `{name}`"))?;
        let found = rheo_reason::adapter::declared(name, &header, true, false)
            .map_err(|reason| reason.label())?;
        Ok(rheo_reason::adapter::declaration_sentence(
            &found,
            rheo_reason::adapter::AbsentReturn::Unknown,
        ))
    }

    fn declaration_signature(
        &self,
        source: &str,
        name: &str,
    ) -> Result<(rheo_reason::adapter::Signature, usize), String> {
        let (start, _) = function_range(source, name)
            .ok_or_else(|| rheo_reason::adapter::SignatureRefusal::NoSource(name.to_string()).label())?;
        let header = function_header(source, name)
            .ok_or_else(|| rheo_reason::adapter::SignatureRefusal::NoSource(name.to_string()).label())?;
        let line = source[..start].matches('\n').count() + 1;
        rheo_reason::adapter::from_header(name, &header, true, false)
            .map(|signature| (signature, line))
            .map_err(|reason| reason.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_oracle_uses_py_compile_without_a_covering_test() {
        use rheo_reason::adapter::CodeAdapter;
        let dir = std::env::temp_dir().join(format!("rheo-py-oracle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("tests")).expect("tests dir");
        std::fs::write(dir.join("script.py"), "VALUE = 1\n").expect("script");
        std::fs::write(
            dir.join("tests/test_other.py"),
            "def test_other():\n    assert True\n",
        )
        .expect("other test");
        let command = ADAPTER
            .test_command(&dir, &dir.join("script.py"))
            .expect("command");
        assert_eq!(command, "python3 -B -m py_compile 'script.py'", "{command}");
        std::fs::write(
            dir.join("tests/test_script.py"),
            "import script\n\ndef test_value():\n    assert script.VALUE == 1\n",
        )
        .expect("covering test");
        let command = ADAPTER
            .test_command(&dir, &dir.join("script.py"))
            .expect("command");
        assert!(command.contains("unittest discover"), "{command}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn python_oracle_uses_the_nested_project_directory_as_start() {
        use rheo_reason::adapter::CodeAdapter;
        let root = std::env::temp_dir().join(format!("rheo-py-nested-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let app = root.join("py-app");
        std::fs::create_dir_all(&app).expect("app dir");
        std::fs::write(app.join("math_ops.py"), "def total(values):\n    return sum(values)\n")
            .expect("script");
        std::fs::write(
            app.join("test_math_ops.py"),
            "import unittest\nimport math_ops\n\nclass T(unittest.TestCase):\n    def test_total(self):\n        self.assertEqual(math_ops.total([1, 2]), 3)\n",
        )
        .expect("test");
        let command = ADAPTER
            .test_command(&root, &app.join("math_ops.py"))
            .expect("command");
        assert!(
            command.contains("unittest discover -s py-app -p 'test*.py'"),
            "{command}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_async_header_is_read() {
        let source = "async def work():\n    return 1\n";
        assert!(is_async(source, "work"));
        let plain = "def work():\n    return 1\n";
        assert!(!is_async(plain, "work"));
        assert!(!is_async(plain, "missing"));
    }

    #[test]
    fn a_pytest_name_is_an_entry_point() {
        assert!(entry_point("", "test_math"));
        assert!(entry_point("", "TestMath.test_oracle"));
        assert!(!entry_point("", "helper"));
        assert!(!entry_point("", "test"));
    }

    #[test]
    fn a_multiline_signature_has_a_body() {
        // A signature may span physical lines; the body starts after the colon
        // that closes the header, not after the `def` line.
        let source = "def f(\n    tokenizer: Any,\n) -> tuple[str, str]:\n    specifier = \"\"\n    return specifier, \"\"\n";
        let body = function_body(source, "f").expect("body");
        assert!(body.contains("return specifier"), "{body}");
        assert!(function_range(source, "f").is_some());
    }

    #[test]
    fn an_elif_after_a_bracketed_arm_is_an_else_arm() {
        // The first arm's body is a guard, so the chain reader brackets it; the
        // `elif` that follows is still an else arm. Stating it as a sibling
        // `when` would write a second `if`, which runs when the first arm did.
        let source = "def f(a, b, c):\n    if a:\n        if b:\n            c = 1\n    elif c:\n        return 2\n    return c\n";
        assert_eq!(
            explain_function(source, "f").expect("elif"),
            "`f` when `a` [when `b` [sets `c` to `1`]]; otherwise [when `c` [returns `2`]]; returns `c`."
        );
        let params = function_params(source, "f").expect("params");
        let spec =
            rheo_reason::adapter::project_prose("p", &explain_function(source, "f").unwrap())
                .expect("spec");
        let made = synthesize_spec_with("f", &params, None, false, &spec).expect("synth");
        assert_eq!(made.source, source);
        // A run of `elif`s nests, at any depth.
        let three = "def g(a, b, c, d):\n    x = 0\n    if a:\n        if b:\n            x = 1\n    elif c:\n        x = 2\n    elif d:\n        x = 3\n    return x\n";
        assert_eq!(
            explain_function(three, "g").expect("three"),
            "`g` binds `x` to `0`; when `a` [when `b` [sets `x` to `1`]]; otherwise [when `c` [sets `x` to `2`]; otherwise [when `d` [sets `x` to `3`]]]; returns `x`."
        );
        let params = function_params(three, "g").expect("params");
        let spec = rheo_reason::adapter::project_prose("p", &explain_function(three, "g").unwrap())
            .expect("spec");
        let made = synthesize_spec_with("g", &params, None, false, &spec).expect("synth");
        assert_eq!(made.source, three);
    }

    #[test]
    fn a_triple_quoted_assigned_value_re_reads() {
        // `+=` with a triple-quoted value: the string's own lines are content,
        // not the block's indentation and not a line that ends the body.
        let source = "def f(y, q):\n    if q:\n        y += \"\"\"one\ntwo\"\"\"\n    return y\n";
        let prose = explain_function(source, "f").expect("triple value");
        assert!(prose.contains("one\ntwo"), "{prose}");
        let spec = rheo_reason::adapter::project_prose("p", &prose).expect("project");
        let made = synthesize_spec_with("f", "y, q", None, false, &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_triple_quoted_nested_assignment_round_trips() {
        let source = "def f(self):\n    if self.x:\n        x = f\"\"\"\n        {self.x}\n        \"\"\"\n    return x\n";
        let prose = explain_function(source, "f").expect("nested triple");
        let spec = rheo_reason::adapter::project_prose("p", &prose).expect("project");
        let made = synthesize_spec("f", "self", &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_triple_quoted_return_round_trips() {
        let source =
            "def f(self):\n    return dedent(f\"\"\"\n        {self.x}\n        \"\"\").strip()\n";
        let prose = explain_function(source, "f").expect("return triple");
        let spec = rheo_reason::adapter::project_prose("p", &prose).expect("project");
        let made = synthesize_spec("f", "self", &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_docstring_example_is_not_a_function() {
        // A triple-quoted span may hold a line that looks like a header. It is
        // the string's text, so the module declares no `example`.
        let source =
            "def f(x):\n    \"\"\"Usage:\n\ndef example(y):\n    return y\n\"\"\"\n    return x\n";
        assert_eq!(function_names(source), vec!["f".to_string()]);
        assert!(
            explain_function(source, "f")
                .expect("docstring")
                .contains("Usage:")
        );
    }

    #[test]
    fn a_loop_completion_arm_round_trips() {
        // `for … else:` states the block that runs when the loop ended without
        // a `break`; the arm is the loop's own clause.
        let source = "def check(xs):\n    for x in xs:\n        if x < 0:\n            break\n    else:\n        return True\n    return False\n";
        assert_eq!(
            explain_function(source, "check").expect("loop else"),
            "`check` for each `x` in `xs` [when `x < 0` [then `break`]] else [returns `True`]; returns `False`."
        );
        let spec =
            rheo_reason::adapter::project_prose("p", &explain_function(source, "check").unwrap())
                .expect("project");
        let made = synthesize_spec("check", "xs", &spec).expect("emit");
        assert_eq!(made.source, source);
        // A while-loop's completion arm is the loop's own arm too.
        let spin = "def spin(n):\n    while n:\n        n -= 1\n    else:\n        return 0\n    return 1\n";
        let prose = explain_function(spin, "spin").expect("while else");
        assert!(prose.contains("else [returns `0`]"), "{prose}");
        let spec = rheo_reason::adapter::project_prose("p", &prose).expect("project");
        let made = synthesize_spec("spin", "n", &spec).expect("emit");
        assert_eq!(made.source, spin);
        // A loop nested in a loop body owns its arm the same way: the `else`
        // at the loop's indent joins that loop, never a sibling conditional.
        let nested = "def scan(xs, bs):\n    for q in xs:\n        for b in bs:\n            if b:\n                raise ValueError('a')\n        else:\n            y = 1\n    return y\n";
        assert_eq!(
            explain_function(nested, "scan").expect("nested loop else"),
            "`scan` for each `q` in `xs` [for each `b` in `bs` [when `b` [then `raise ValueError('a')`]] else [sets `y` to `1`]]; returns `y`."
        );
        let spec =
            rheo_reason::adapter::project_prose("p", &explain_function(nested, "scan").unwrap())
                .expect("project");
        let made = synthesize_spec_with("scan", "xs, bs", None, false, &spec).expect("emit");
        assert_eq!(made.source, nested);
    }

    #[test]
    fn a_guard_chain_and_a_state_body_explain() {
        let source = "def wrap(value, limit):\n    if value < 0:\n        return limit - 1\n    if value >= limit:\n        return 0\n    return value\n";
        assert_eq!(
            explain_function(source, "wrap").expect("chain"),
            "`wrap` when `value < 0` [returns `limit - 1`]; when `value >= limit` [returns `0`]; returns `value`."
        );
        let source = "def advance(body, head, grow):\n    body.insert(0, head)\n    if not grow:\n        body.pop()\n";
        assert_eq!(
            explain_function(source, "advance").expect("state"),
            "`advance` inserts `head` at the front of `body`; drops the last `body` element when `grow` is false."
        );
    }

    #[test]
    fn an_elif_chain_and_a_guarded_append_explain() {
        // `elif` is the else-if form, not a second `if`: the sentence nests
        // the arm and keeps the bare fallthrough as the tail.
        let source = "def label(kind):\n    if kind == \"a\":\n        return \"alpha\"\n    elif kind == \"b\":\n        return \"beta\"\n    return \"other\"\n";
        let text = explain_function(source, "label").expect("elif chain");
        assert_eq!(
            text,
            "`label` when `kind == \"a\"` [returns `\"alpha\"`]; otherwise [when `kind == \"b\"` [returns `\"beta\"`]]; returns `\"other\"`."
        );
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        let made = synthesize_spec("label", "kind", &spec).expect("emit");
        assert_eq!(made.source, source);
        // A guarded append is the same loop shape the Rust and TypeScript
        // readers state.
        let source = "def positive(values):\n    kept = []\n    for value in values:\n        if value > 0:\n            kept.append(value)\n    return kept\n";
        assert_eq!(
            explain_function(source, "positive").expect("guarded append"),
            "`positive` binds `kept` to `[]`; for each `value` in `values` [when `value > 0` [appends `value` to `kept`]]; returns `kept`."
        );
    }

    #[test]
    fn a_call_run_is_restated_and_a_len_is_a_count() {
        let source = "def count_lines(text):\n    return len(text.splitlines())\n";
        assert_eq!(
            explain_function(source, "count_lines").expect("count"),
            "`count_lines` returns the count of `text.splitlines()`."
        );
        let source = "def test_wrap(self):\n    self.assertEqual(wrap(-1, 10), 9)\n    self.assertEqual(wrap(3, 10), 3)\n";
        assert_eq!(
            explain_function(source, "test_wrap").expect("run"),
            "`test_wrap` then `self.assertEqual(wrap(-1, 10), 9)`; then `self.assertEqual(wrap(3, 10), 3)`."
        );
        // Both sentences project onto the shared effects: the reader's
        // explanation is recomposable, not only printable.
        for sentence in [
            "`count_lines` returns the count of `text.splitlines()`.",
            "`test_wrap` then `self.assertEqual(wrap(-1, 10), 9)`; then `self.assertEqual(wrap(3, 10), 3)`.",
        ] {
            assert!(
                rheo_reason::adapter::project_prose("p", sentence).is_ok(),
                "{sentence}"
            );
        }
    }

    #[test]
    fn a_binding_body_needs_the_declared_signature() {
        let reason = synthesize(
            "add a function named stem that binds name to file_name(file) and returns name.upper()",
        )
        .expect_err("no declared signature");
        assert!(reason.contains("declared signature"), "{reason}");
    }

    const SAMPLE: &str = r#"
def sum_of(values):
    total = 0
    for value in values:
        total += value
    return total

def positives(values):
    return [value for value in values if value > 0]

def doubled(values):
    return [value * 2 for value in values]

def kept(values):
    return [value * 2 for value in values if value > 0]

def sign(x):
    if x < 0:
        return -1
    return 1
"#;

    #[test]
    fn a_with_scope_reads_writes_and_round_trips() {
        // A scope is a clause with a block: the header is the source's own
        // resource and binding, the body is re-indented, and a binding before
        // it and a statement after it keep their places.
        let source =
            "def read(path):\n    with open(path) as handle:\n        return json.load(handle)\n";
        let prose = explain_function(source, "read").expect("explain");
        assert_eq!(
            prose,
            "`read` with `open(path)` as `handle` [returns `json.load(handle)`]."
        );
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(source, "read").expect("params");
        let made = synthesize_spec("read", &params, &spec).expect("emit");
        assert_eq!(made.source, source);

        let source = "def save(path, data):\n    with Path(path).open(\"w\") as handle:\n        json.dump(data, handle)\n";
        let prose = explain_function(source, "save").expect("explain");
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(source, "save").expect("params");
        let made = synthesize_spec("save", &params, &spec).expect("emit");
        assert_eq!(made.source, source);

        let source = "def tagged(path):\n    seen = path\n    with open(seen) as handle:\n        data = json.load(handle)\n    print(data)\n    return data\n";
        let prose = explain_function(source, "tagged").expect("explain");
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(source, "tagged").expect("params");
        let made = synthesize_spec("tagged", &params, &spec).expect("emit");
        assert_eq!(made.source, source);

        // One scope, many managers: the header is a binding list, so two and
        // three managers are the same law with a longer header.
        let two = "def pair(a, b):\n    with open(a) as left, open(b) as right:\n        return left.read() + right.read()\n";
        let prose = explain_function(two, "pair").expect("two managers");
        assert_eq!(
            prose,
            "`pair` with `open(a)` as `left`, `open(b)` as `right` [returns `left.read() + right.read()`]."
        );
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(two, "pair").expect("params");
        let made = synthesize_spec("pair", &params, &spec).expect("emit");
        assert_eq!(made.source, two);

        let three = "def trio(a, b, c):\n    with open(a) as x, open(b) as y, open(c) as z:\n        pass\n";
        let prose = explain_function(three, "trio").expect("three managers");
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(three, "trio").expect("params");
        let made = synthesize_spec("trio", &params, &spec).expect("emit");
        assert_eq!(made.source, three);

        // A manager may bind nothing: the scope still opens and closes.
        let bare = "def loose(path):\n    with open(path):\n        return path\n";
        let prose = explain_function(bare, "loose").expect("no binder");
        assert_eq!(prose, "`loose` with `open(path)` [returns `path`].");
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(bare, "loose").expect("params");
        let made = synthesize_spec("loose", &params, &spec).expect("emit");
        assert_eq!(made.source, bare);
        // One bound and one unbound manager in the same header.
        let mixed = "def mixed(path, lock):\n    with open(path) as handle, lock:\n        handle.write(\"x\")\n    return None\n";
        let prose = explain_function(mixed, "mixed").expect("mixed");
        assert_eq!(
            prose,
            "`mixed` with `open(path)` as `handle`, `lock` [then `handle.write(\"x\")`]; returns `None`."
        );
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(mixed, "mixed").expect("params");
        let made = synthesize_spec("mixed", &params, &spec).expect("emit");
        assert_eq!(made.source, mixed);
        let trailing = "def torn(path):\n    with open(path) as handle,:\n        return path\n";
        let reason = explain_function(trailing, "torn").expect_err("trailing comma");
        assert!(reason.contains("ends with a comma"), "{reason}");
    }

    #[test]
    fn a_note_before_a_later_except_documents_that_handler() {
        // The note sits at handler indent before the fourth `except`; the
        // splitter must carry it past the earlier handlers instead of reading
        // the `except` as a stray control statement.
        let source = "def f(x):\n    try:\n        a = g(x)\n    except ValueError:\n        return 1\n    # TLS 1.3 post-handshake authentication\n    except TypeError:\n        return 2\n    else:\n        return a\n";
        let text = explain_function(source, "f").expect("note before a handler");
        assert!(
            text.contains("# TLS 1.3 post-handshake authentication"),
            "{text}"
        );
        assert!(text.contains("except `TypeError`"), "{text}");
    }

    #[test]
    fn a_with_binder_may_be_a_pattern_or_a_place() {
        // A tuple binder: Python unpacks a manager into names.
        let tuple = "def unpack(ctx):\n    with ctx as (stream, color):\n        return stream\n";
        let prose = explain_function(tuple, "unpack").expect("tuple binder");
        assert_eq!(
            prose,
            "`unpack` with `ctx` as `(stream, color)` [returns `stream`]."
        );
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(tuple, "unpack").expect("params");
        let made = synthesize_spec("unpack", &params, &spec).expect("emit");
        assert_eq!(made.source, tuple);

        // A field binder: the manager binds a place, not a name.
        let field = "def scope(obj):\n    with CancelScope() as obj._accept_scope:\n        return obj._accept_scope\n";
        let prose = explain_function(field, "scope").expect("field binder");
        assert_eq!(
            prose,
            "`scope` with `CancelScope()` as `obj._accept_scope` [returns `obj._accept_scope`]."
        );
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(field, "scope").expect("params");
        let made = synthesize_spec("scope", &params, &spec).expect("emit");
        assert_eq!(made.source, field);

        // A parenthesised manager group is one scope's list: the group is
        // surface, and the trailing comma is punctuation, not a manager.
        let grouped = "def grouped(a, b):\n    with (\n        open(a),\n        open(b) as maybe,\n    ):\n        return maybe\n";
        let prose = explain_function(grouped, "grouped").expect("grouped managers");
        assert_eq!(
            prose,
            "`grouped` with `open(a)`, `open(b)` as `maybe` [returns `maybe`]."
        );
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(grouped, "grouped").expect("params");
        let made = synthesize_spec("grouped", &params, &spec).expect("emit");
        assert!(
            made.source.contains("with open(a), open(b) as maybe:"),
            "{}",
            made.source
        );
        // The plain list is the same sentence, so the writer round-trips it.
        assert_eq!(
            explain_function(&made.source, "grouped").expect("re-read"),
            prose
        );

        // A binder that is neither a pattern nor a place still refuses by name.
        let broken = "def broken(ctx):\n    with ctx as left right:\n        return left\n";
        let reason = explain_function(broken, "broken")
            .and_then(|prose| rheo_reason::adapter::project_prose("x", &prose))
            .and_then(|spec| {
                let params = function_params(broken, "broken").expect("params");
                synthesize_spec("broken", &params, &spec).map(|_| String::new())
            })
            .expect_err("malformed binder");
        assert!(reason.contains("not a scoped binding"), "{reason}");
    }

    #[test]
    fn a_sequence_body_re_emits_with_its_guard_and_tail() {
        let source = "def withdraw(self, amount):\n    if amount > self.balance:\n        return False\n    self.balance -= amount\n    return True\n";
        let prose = explain_function(source, "withdraw").expect("explain");
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(source, "withdraw").expect("params");
        let made = synthesize_spec("withdraw", &params, &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_check_seam_re_emits_a_comprehension_with_its_binder() {
        // explain -> project -> the shared body IR -> the Python emitter, the
        // same seam `check` uses.
        let source = "def squares(values):\n    return [value * value for value in values]\n";
        let prose = explain_function(source, "squares").expect("explain");
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let params = function_params(source, "squares").expect("params");
        let made = synthesize_spec("squares", &params, &spec).expect("emit");
        assert_eq!(normalize_source(&made.source), normalize_source(source));
    }

    #[test]
    fn a_guarded_generator_yields_a_filtered_step() {
        // `for x in xs:` / `if c:` / `yield x` is a filtered generator: the
        // guard is the branch, the yield is the quoted step.
        let source =
            "def evens(xs):\n    for x in xs:\n        if x % 2 == 0:\n            yield x\n";
        let text = explain_function(source, "evens").expect("guarded generator");
        assert_eq!(
            text,
            "`evens` for each `x` in `xs` [when `x % 2 == 0` [then `yield x`]]."
        );
        assert!(
            rheo_reason::adapter::project_prose("x", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_generator_loop_is_a_quoted_yield_step() {
        // A generator has no returned accumulator: the yielded expression is a
        // quoted step, and the loop is the whole body.
        let source = "def chunked(items, size):\n    for start in range(0, len(items), size):\n        yield items[start:start + size]\n";
        let text = explain_function(source, "chunked").expect("generator");
        assert_eq!(
            text,
            "`chunked` for each `start` in `range(0, len(items), size)` [then `yield items[start:start + size]`]."
        );
        let spec = rheo_reason::adapter::project_prose("x", &text).expect("project");
        let params = function_params(source, "chunked").expect("params");
        let made = synthesize_spec("chunked", &params, &spec).expect("emit");
        assert_eq!(made.source, source);
        // A binding before the loop keeps its clause, and the loop follows
        // with `; `, not an empty clause.
        let source =
            "def tagged(xs, tag):\n    out = []\n    for x in xs:\n        yield (x, tag)\n";
        let text = explain_function(source, "tagged").expect("prefixed generator");
        assert_eq!(
            text,
            "`tagged` binds `out` to `[]`; for each `x` in `xs` [then `yield (x, tag)`]."
        );
        let spec = rheo_reason::adapter::project_prose("x", &text).expect("project");
        let params = function_params(source, "tagged").expect("params");
        let made = synthesize_spec("tagged", &params, &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_python_loop_and_guard_explain() {
        assert_eq!(
            explain_function(SAMPLE, "sum_of").expect("loop"),
            "`sum_of` binds `total` to `0`; for each `value` in `values`, adds `value` to `total`; returns `total`."
        );
        assert_eq!(
            explain_function(SAMPLE, "sign").expect("guard"),
            "`sign` when `x < 0` [returns `-1`]; returns `1`."
        );
    }

    #[test]
    fn a_python_count_phrase_names_its_collection() {
        // `the number of lines in text` is a count class over `text`, not a
        // reduction over the prose phrase: the translator spells the
        // collection, the emitter counts it, and certification agrees.
        let lines = synthesize(
            "add a function named count_lines(text) that returns the number of lines in text",
        )
        .expect("lines");
        assert!(
            lines.source.contains("len(text.splitlines())"),
            "{}",
            lines.source
        );
        let words = synthesize(
            "add a function named word_total(text) that returns the number of words in text",
        )
        .expect("words");
        assert!(
            words.source.contains("len(text.split())"),
            "{}",
            words.source
        );
    }

    #[test]
    fn a_python_synthesis_emits_the_same_spec() {
        let total =
            synthesize("add a function named total that returns the sum of values").expect("sum");
        assert!(
            total.source.contains("return sum(values)"),
            "{}",
            total.source
        );
        let positives =
            synthesize("add a function named positives that keeps the values when x > 0")
                .expect("filter");
        assert!(
            positives.source.contains("[x for x in values if x > 0]"),
            "{}",
            positives.source
        );
        let doubled =
            synthesize("add a function named doubled that maps each x in values to x * 2")
                .expect("map");
        assert!(
            doubled.source.contains("[x * 2 for x in values]"),
            "{}",
            doubled.source
        );
        let kept = synthesize(
            "add a function named kept that keeps the values when x > 0 and maps each x to x * 2",
        )
        .expect("filter+map");
        assert!(
            kept.source.contains("[x * 2 for x in values if x > 0]"),
            "{}",
            kept.source
        );
        let twice = synthesize("add a function named twice that returns a + b").expect("compute");
        assert!(twice.source.contains("return a + b"), "{}", twice.source);
        let biggest = synthesize("add a function named biggest that returns the largest of values")
            .expect("max");
        assert!(
            biggest.source.contains("max(values, default=None)"),
            "{}",
            biggest.source
        );
        let smallest =
            synthesize("add a function named smallest that returns the smallest of values")
                .expect("min");
        assert!(
            smallest.source.contains("min(values, default=None)"),
            "{}",
            smallest.source
        );
        let product = synthesize("add a function named product that returns the product of values")
            .expect("product");
        assert!(
            product.source.contains("total *= value"),
            "{}",
            product.source
        );
        let sum_of =
            synthesize("add a function named sumOf that returns the sum of values").expect("case");
        assert!(sum_of.source.contains("def sumOf("), "{}", sum_of.source);
    }

    #[test]
    fn a_guard_chain_is_an_early_return_in_python() {
        let source = "def classify(score: int) -> str:\n    if score >= 90:\n        return \"A\"\n    if score >= 80:\n        return \"B\"\n    return \"C\"\n";
        let text = explain_function(source, "classify").expect("explain");
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("spec");
        let made = synthesize_spec_with("classify", "score: int", Some("str"), false, &spec)
            .expect("emit");
        assert_eq!(normalize_source(&made.source), normalize_source(source));
    }

    #[test]
    fn a_generator_sum_is_a_map_and_a_reduce() {
        let source =
            "def total(self) -> float:\n    return sum(line.amount() for line in self.lines)\n";
        let text = explain_function(source, "total").expect("explain");
        assert!(text.contains("returns the sum of them"), "{text}");
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("spec");
        let made =
            synthesize_spec_with("total", "self", Some("float"), false, &spec).expect("emit");
        assert_eq!(normalize_source(&made.source), normalize_source(source));
    }

    #[test]
    fn a_typed_local_keeps_its_annotation() {
        let source = "def total(self) -> int:\n    out: dict[str, int] = {}\n    return out\n";
        let text = explain_function(source, "total").expect("explain");
        assert!(text.contains("binds `out: dict[str, int]`"), "{text}");
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("spec");
        let made = synthesize_spec_with("total", "self", Some("int"), false, &spec).expect("emit");
        assert!(
            made.source.contains("out: dict[str, int] = {}"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_tuple_assignment_binds_a_pattern_not_a_place() {
        // `items, errors = parse_lines(text)` is a destructuring binding: the
        // comma list is a pattern, so the mutation law never reads a place.
        let source = "def split_pair(text: str) -> tuple[list[str], list[str]]:\n    items, errors = parse_lines(text)\n    return items\n";
        let text = explain_function(source, "split_pair").expect("explain");
        assert!(
            text.contains("binds `items, errors` to `parse_lines(text)`"),
            "{text}"
        );
        // One name, an index, and a field stay places.
        assert_eq!(python_clause("errors = []"), "sets `errors` to `[]`");
        assert_eq!(python_clause("items[0] = x"), "sets `items[0]` to `x`");
        assert_eq!(
            python_clause("self.label = value"),
            "sets `self.label` to `value`"
        );
    }

    #[test]
    fn an_async_def_is_enumerated() {
        let source = "async def fetch_all(xs):\n    return xs\n";
        assert_eq!(function_names(source), vec!["fetch_all".to_string()]);
    }

    #[test]
    fn two_classes_with_one_method_name_resolve_to_their_own_bodies() {
        let source = "class A:\n    def plain(self):\n        return 1\n\n\nclass B:\n    def plain(self):\n        return 2\n";
        assert_eq!(
            function_names(source),
            vec!["A.plain".to_string(), "B.plain".to_string()]
        );
        let (start, end) = function_range(source, "A.plain").expect("A.plain range");
        assert!(
            source[start..end].contains("return 1"),
            "{}",
            &source[start..end]
        );
        let (start, end) = function_range(source, "B.plain").expect("B.plain range");
        assert!(
            source[start..end].contains("return 2"),
            "{}",
            &source[start..end]
        );
    }

    #[test]
    fn a_property_setter_is_named_by_its_decorator() {
        let source = "class A:\n    @property\n    def x(self):\n        return self._x\n\n    @x.setter\n    def x(self, value):\n        try:\n            self._x = int(value)\n        except ValueError:\n            self._x = 0\n";
        assert_eq!(
            function_names(source),
            vec!["A.x".to_string(), "A.x.setter".to_string()]
        );
        let (start, end) = function_range(source, "A.x").expect("getter range");
        assert!(
            source[start..end].contains("return self._x"),
            "{}",
            &source[start..end]
        );
        let (start, end) = function_range(source, "A.x.setter").expect("setter range");
        let setter = &source[start..end];
        assert!(setter.contains("try"), "{setter}");
        assert!(setter.contains("self._x = int(value)"), "{setter}");
        assert_eq!(bare_name("A.x.setter"), "x");
        assert_eq!(bare_name("A.x"), "x");
    }

    #[test]
    fn a_multiline_call_is_one_binding_and_re_emits() {
        // A logical line continues while a bracket is open: the call's three
        // physical lines are one expression, not a binding and two steps.
        let source = "def check(x: int) -> int:\n    return x + 1\n\n\ndef run(x: int) -> int:\n    y = check(\n        x,\n    )\n    return y\n";
        assert_eq!(
            explain_function(source, "run").expect("one binding"),
            "`run` binds `y` to `check( x,)`; returns `y`."
        );
        let prose = explain_function(source, "run").expect("explain");
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let (start, end) = function_range(source, "run").expect("range");
        let params = function_params(source, "run").expect("params");
        let ret = function_return(source, "run");
        let made =
            synthesize_spec_with("run", &params, ret.as_deref(), false, &spec).expect("emit");
        assert_eq!(
            normalize_source(&made.source),
            normalize_source(&source[start..end])
        );
    }

    #[test]
    fn an_unterminated_bracket_refuses_by_name() {
        let source = "def broken(x):\n    y = check(\n        x,\n    return y\n";
        let reason = explain_function(source, "broken").expect_err("unterminated call");
        assert!(reason.contains("unterminated `(`"), "{reason}");
    }

    #[test]
    fn a_def_with_no_parameter_list_still_names_a_function() {
        let source = "def broken\n";
        assert!(function_names(source).is_empty());
        assert!(declares_a_function(source));
        assert!(!declares_a_function(""));
    }

    #[test]
    fn a_declaration_keeps_its_annotation() {
        let source = "def evens(values: list[int]) -> list[int]:\n    return [v for v in values if v % 2 == 0]\n";
        assert_eq!(
            function_return(source, "evens").as_deref(),
            Some("list[int]")
        );
        let params = function_params(source, "evens").expect("params");
        let prose = explain_function(source, "evens").expect("explain");
        let spec = rheo_reason::adapter::project_prose("p", &prose).expect("spec");
        let made = synthesize_spec_with("evens", &params, Some("list[int]"), false, &spec)
            .expect("synthesize");
        assert!(made.source.contains("-> list[int]:"), "{}", made.source);
        assert_eq!(normalize_source(&made.source), normalize_source(source));
    }

    #[test]
    fn a_try_with_a_fallback_is_one_recovery_sentence() {
        let source = "def summary(self):\n    try:\n        return f\"{self.owner}: {self.balance}\"\n    except AttributeError:\n        return \"unknown\"\n";
        let sentence = explain_function(source, "summary").expect("recovery");
        assert_eq!(
            sentence,
            "`summary` returns `f\"{self.owner}: {self.balance}\"`, or `\"unknown\"` when the attempt raises `AttributeError`."
        );
        // The sentence projects to the recovery body and the writer re-emits
        // the same try/except: the judgment runs both ways.
        let spec = rheo_reason::adapter::project_prose("p", &sentence).expect("project recovery");
        let made = synthesize_spec("summary", "self", &spec).expect("synthesize recovery");
        assert_eq!(
            normalize_source(&made.source),
            normalize_source(source),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_try_with_statement_bodies_round_trips() {
        let parse = "def parse_int(text: str) -> int:\n    try:\n        value = int(text)\n    except ValueError:\n        value = 0\n    return value\n";
        assert_eq!(
            explain_function(parse, "parse_int").expect("statement try"),
            "`parse_int` try [sets `value` to `int(text)`] except `ValueError` [sets `value` to `0`]; returns `value`."
        );
        let any = "def any_int(texts: list[str]) -> list[int]:\n    out = []\n    for text in texts:\n        try:\n            out.append(int(text))\n        except ValueError:\n            out.append(0)\n    return out\n";
        assert_eq!(
            explain_function(any, "any_int").expect("loop try"),
            "`any_int` binds `out` to `[]`; for each `text` in `texts` [try [appends `int(text)` to `out`] except `ValueError` [appends `0` to `out`]]; returns `out`."
        );
        for (source, name, ret) in [
            (parse, "parse_int", Some("int")),
            (any, "any_int", Some("list[int]")),
        ] {
            let params = function_params(source, name).expect("params");
            let sentence = explain_function(source, name).expect("explain");
            let spec = rheo_reason::adapter::project_prose("p", &sentence).expect("spec");
            let made = synthesize_spec_with(name, &params, ret, false, &spec).expect("synthesize");
            let (start, end) = function_range(source, name).expect("range");
            assert_eq!(
                normalize_source(&made.source),
                normalize_source(&source[start..end]),
                "{}",
                made.source
            );
        }
    }

    #[test]
    fn a_try_the_statement_reader_cannot_read_refuses_by_name() {
        // A caught type is a code span: a tuple reads exactly.
        let tuple = "def f(x):\n    try:\n        y = int(x)\n    except (ValueError, TypeError):\n        y = 0\n    return y\n";
        assert!(explain_function(tuple, "f").is_ok());
        // The success arm is declared: `try [A] except `E` [B] else [C]`.
        let success = "def f(x):\n    try:\n        y = int(x)\n    except ValueError:\n        y = 0\n    else:\n        y = 1\n    return y\n";
        assert!(explain_function(success, "f").is_ok());
        let bare =
            "def f(x):\n    try:\n        y = int(x)\n    except:\n        y = 0\n    return y\n";
        let error = explain_function(bare, "f").expect_err("must refuse");
        assert!(error.contains("bare `except:`"), "{error}");
    }

    #[test]
    fn an_attribute_docstring_is_a_step_after_its_binding() {
        // A bare string expression documents the binding above it; it is a
        // step wherever it stands, not only as the body's first statement.
        let source = "def parse(text):\n    source = text.strip()\n    \"\"\"The text that failed to parse.\"\"\"\n    return source\n";
        let text = explain_function(source, "parse").expect("attribute docstring");
        assert!(
            text.contains("then `\"\"\"The text that failed to parse.\"\"\"`"),
            "{text}"
        );
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        let made = synthesize_spec("parse", "text", &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_nested_docstring_keeps_its_paragraph_break() {
        // A blank line inside a quoted multi-line span is the string's content,
        // not layout: a docstring's paragraph break survives the round trip.
        // The span is also dedented by its own block, or the writer's pad
        // re-indents every continuation line the string carries.
        let source = "def outer(x, /):\n    def inner(y):\n        \"\"\"Doc line.\n\n        Second paragraph.\n        \"\"\"\n        return y\n    return inner(x)\n";
        let text = explain_function(source, "outer").expect("nested docstring");
        assert!(text.contains("Doc line.\n\n"), "{text}");
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        let made = synthesize_spec("outer", "x, /", &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_recovery_may_catch_more_than_one_type() {
        // One handler per `except`, in source order, with one success arm and
        // one closing block: the whole recovery is one clause.
        let source = "def load(path):\n    try:\n        value = read(path)\n    except OSError:\n        value = 0\n    except (ValueError, TypeError):\n        value = 1\n    else:\n        value = value + 1\n    finally:\n        close()\n    return value\n";
        assert_eq!(
            explain_function(source, "load").expect("two handlers"),
            "`load` try [sets `value` to `read(path)`] except `OSError` [sets `value` to `0`] except `(ValueError, TypeError)` [sets `value` to `1`] else [sets `value` to `value + 1`] finally [then `close()`]; returns `value`."
        );
        let spec =
            rheo_reason::adapter::project_prose("p", &explain_function(source, "load").unwrap())
                .expect("project");
        let made = synthesize_spec("load", "path", &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_try_finally_round_trips_as_one_scope() {
        // A `finally` is the recovery's guaranteed closing block, not trailing
        // steps; the attempt and the closing are each the grammar's block.
        let source =
            "def closing(f):\n    try:\n        f()\n    finally:\n        print(\"done\")\n";
        let text = explain_function(source, "closing").expect("try/finally");
        assert!(text.contains("finally"), "{text}");
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        let made = synthesize_spec("closing", "f", &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn an_exit_guard_then_a_sequence_is_one_clause_list() {
        let withdraw = "def withdraw(self, amount):\n    if amount > self.balance:\n        return False\n    self.balance -= amount\n    return True\n";
        assert_eq!(
            explain_function(withdraw, "withdraw").expect("guard then tail"),
            "`withdraw` when `amount > self.balance`, then `return False`; subtracts `amount` from `self.balance`; returns `True`."
        );
        let deposit = "def deposit(self, amount):\n    if amount <= 0:\n        raise ValueError(\"bad\")\n    self.balance += amount\n";
        assert_eq!(
            explain_function(deposit, "deposit").expect("guard raise then mutation"),
            "`deposit` when `amount <= 0`, then `raise ValueError(\"bad\")`; adds `amount` to `self.balance`."
        );
        let transfer = "def transfer_to(self, other, amount):\n    if not self.withdraw(amount):\n        return False\n    other.deposit(amount)\n    return True\n";
        assert_eq!(
            explain_function(transfer, "transfer_to").expect("guard then call"),
            "`transfer_to` when `not self.withdraw(amount)`, then `return False`; then `other.deposit(amount)`; returns `True`."
        );
    }

    #[test]
    fn a_nested_definition_is_one_step_and_the_tail_is_the_value() {
        // A decorator returning a closure: the nested function is a
        // declaration step, the tail names the value. Its body is a function
        // of its own, read under its name.
        let source = "def logged(fn):\n    def wrapper(*args, **kwargs):\n        print(\"call\", fn.__name__)\n        return fn(*args, **kwargs)\n\n    return wrapper\n";
        assert_eq!(
            explain_function(source, "logged").expect("nested declaration"),
            "`logged` then `def wrapper(*args, **kwargs):\n    print(\"call\", fn.__name__)\n    return fn(*args, **kwargs)`; returns `wrapper`."
        );
        // The nested body is a step run of its own: one statement and a value.
        assert_eq!(
            explain_function(source, "wrapper").expect("nested body"),
            "`wrapper` then `print(\"call\", fn.__name__)`; returns `fn(*args, **kwargs)`."
        );
        for sentence in [
            "`logged` then `def wrapper(*args, **kwargs):\n    print(\"call\", fn.__name__)\n    return fn(*args, **kwargs)`; returns `wrapper`.",
            "`wrapper` then `print(\"call\", fn.__name__)`; returns `fn(*args, **kwargs)`.",
        ] {
            assert!(
                rheo_reason::adapter::project_prose("p", sentence).is_ok(),
                "{sentence}"
            );
        }
        // A control block after a step is the same sequence: the quoted step,
        // then the branch in its statement form (a bracket), not the value
        // chain — the chain is an expression, and writing it after a step
        // would put an expression in a statement position.
        let source = "def f(c):\n    g()\n    if c:\n        return 1\n    return 2\n";
        let text = explain_function(source, "f").expect("step then arm");
        assert_eq!(text, "`f` then `g()`; when `c` [returns `1`]; returns `2`.");
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        let made = synthesize_spec("f", "c", &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_generator_loop_then_a_second_loop_is_a_sequence() {
        // A statement after the loop is a step of the same sequence: each loop
        // brackets its yields, and the tail is stated, not dropped.
        let source = "def pairs(xs, ys):\n    for x in xs:\n        yield (x, x)\n    for y in ys:\n        yield (y, y)\n";
        let text = explain_function(source, "pairs").expect("two loops");
        assert_eq!(
            text,
            "`pairs` for each `x` in `xs` [then `yield (x, x)`]; for each `y` in `ys` [then `yield (y, y)`]."
        );
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        let made = synthesize_spec("pairs", "xs, ys", &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_generator_loop_then_a_step_is_a_sequence() {
        // The tail is a quoted step, and the writer re-emits it as written.
        let source = "def pairs(xs):\n    for x in xs:\n        yield (x, x)\n    mark(\"done\")\n";
        let text = explain_function(source, "pairs").expect("tail step");
        assert_eq!(
            text,
            "`pairs` for each `x` in `xs` [then `yield (x, x)`]; then `mark(\"done\")`."
        );
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        let made = synthesize_spec("pairs", "xs", &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_generator_loop_then_a_yield_states_both_yields() {
        // The tail yield is a step, not a returned accumulator. The sentence is
        // the shared clause grammar's; the yielded value keeps its span.
        let source = "def pairs(xs):\n    for x in xs:\n        yield (x, x)\n    yield None\n";
        let text = explain_function(source, "pairs").expect("tail yield");
        assert_eq!(
            text,
            "`pairs` for each `x` in `xs` [then `yield (x, x)`]; then `yield None`."
        );
        assert!(
            rheo_reason::adapter::project_prose("p", &text).is_ok(),
            "{text}"
        );
    }

    #[test]
    fn a_return_inside_a_loop_block_re_emits_at_its_indent() {
        // A shared sentence may end an arm in a value (`returns `x``); inside a
        // loop that is a return statement of the loop's body, and the writer
        // places it at the block's indent, not at the keyword's.
        let text = "`find` for each `x` in `xs` [when `x < 0` [then `mark(x)`; returns `x`]]; returns `0`.";
        let spec = rheo_reason::adapter::project_prose("p", text).expect("project");
        let made = synthesize_spec("find", "xs", &spec).expect("emit");
        assert_eq!(
            made.source,
            "def find(xs):\n    for x in xs:\n        if x < 0:\n            mark(x)\n            return x\n    return 0\n"
        );
    }

    #[test]
    fn a_loop_then_a_binding_is_a_sequence() {
        // The rule is the loop's tail, not the yield: any statement after the
        // loop is a step of the same sequence, and the loop keeps its bracketed
        // steps so the fold's flat sentence stays the returned-value form.
        let source = "def summary(xs):\n    total = 0\n    for x in xs:\n        total += x\n    label = total\n    return label\n";
        let text = explain_function(source, "summary").expect("loop then bind");
        assert_eq!(
            text,
            "`summary` binds `total` to `0`; for each `x` in `xs` [adds `x` to `total`]; sets `label` to `total`; returns `label`."
        );
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        let made = synthesize_spec("summary", "xs", &spec).expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_docstring_carries_its_owner_and_its_first_content_line() {
        let source = r#"'''Module reads.'''

class Store:
    '''A Store.'''

    def read(self):
        """
        Reads a record.

        Returns it.
        """
        return None

def one(): """One."""

def empty():
    """"""
    pass

BODY = """
class NotAHeader:
"""
"#;
        let found = docstrings(source);
        assert_eq!(
            found,
            vec![
                DocString {
                    owner: String::new(),
                    text: "Module reads.".to_string(),
                    line: 1,
                },
                DocString {
                    owner: "Store".to_string(),
                    text: "A Store.".to_string(),
                    line: 4,
                },
                DocString {
                    owner: "Store.read".to_string(),
                    text: "Reads a record.\n\nReturns it.".to_string(),
                    line: 8,
                },
                DocString {
                    owner: "one".to_string(),
                    text: "One.".to_string(),
                    line: 14,
                },
            ]
        );
    }

    #[test]
    fn a_python_comprehension_explains() {
        assert_eq!(
            explain_function(SAMPLE, "positives").expect("filter"),
            "`positives` keeps each `value` in `values` when `value > 0`."
        );
        assert_eq!(
            explain_function(SAMPLE, "doubled").expect("map"),
            "`doubled` maps each `value` in `values` to `value * 2`."
        );
        assert_eq!(
            explain_function(SAMPLE, "kept").expect("composition"),
            "`kept` maps each `value` in `values` to `value * 2` when `value > 0`."
        );
    }

    #[test]
    fn an_equals_inside_a_string_is_not_an_assignment() {
        // `f'option: {key} = {config[key]}'` is one call argument; a quote-blind
        // split cut the statement at the f-string's `=` and refused the body.
        let source =
            "def f(key, config):\n    print(f'option: {key} = {config[key]}', file=sys.stderr)\n";
        let text = explain_function(source, "f").expect("f-string");
        assert!(!text.contains("binds"), "{text}");
        assert!(text.contains("print("), "{text}");
    }

    #[test]
    fn a_triple_quoted_value_in_an_else_arm_re_reads() {
        // The else arm holds a multi-line f-string. The logical line is one
        // statement; the string's physical lines keep their content, and the
        // written function re-explains to the same sentence.
        let source = "def f(self):\n    try:\n        x = 1\n    except Exception:\n        return str(self)\n    else:\n        return dedent(\n            f\"\"\"\n            {self.x}\n\n            Uncaught\n            \"\"\".strip()\n        )\n";
        let text = explain_function(source, "f").expect("triple value");
        let spec = rheo_reason::adapter::project_prose("p", &text).expect("project");
        let made = synthesize_spec("f", "self", &spec).expect("emit");
        let again = explain_function(&made.source, "f").expect("re-read");
        assert_eq!(again, text);
        // The string's own lines keep their literal column; the call around it
        // is joined to one line, a named layout gap (not a span loss).
        assert!(
            made.source.contains("            {self.x}\n"),
            "{}",
            made.source
        );
        assert!(
            made.source.contains("            \"\"\".strip()"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_note_above_a_case_is_the_arms_first_step() {
        // A whole-line note at arm level documents the arm. Reading it as a
        // `case` header refused a real filelock function; dropping it would
        // erase a source span.
        let source = r#"
        def grouped(errors):
            match errors:
                # The marker is only set on a pair.
                case (ValueError() as failure, backend):
                    _raise(failure, backend)
        "#;
        let text = explain_function(source, "grouped").expect("note above an arm");
        assert!(
            text.contains("# The marker is only set on a pair."),
            "{text}"
        );
        assert!(
            text.contains("case `(ValueError() as failure, backend)`"),
            "{text}"
        );
    }
}

#[cfg(test)]
mod argmin_tests {
    use super::py_source;

    fn index_body() -> rheo_reason::adapter::Body {
        use rheo_reason::adapter::*;
        Body::ArgMin {
            transform: Transform {
                collection: "times".to_string(),
                filter: None,
                map: None,
                map_ref: false,
                fallible: false,
                copied: false,
                cloned: false,
                prefix: Vec::new(),
                binders: None,
            },
            key: ("sample".to_string(), "(sample - time).abs()".to_string()),
            target: ArgTarget::Index,
            tie: Tie::First,
            order: KeyOrder::Partial(KeyDomain::BelowPosInf),
            no_winner: NoWinner::FirstIndex,
        }
    }

    fn last_tie_body() -> rheo_reason::adapter::Body {
        let mut body = index_body();
        if let rheo_reason::adapter::Body::ArgMin { tie, .. } = &mut body {
            *tie = rheo_reason::adapter::Tie::Last;
        }
        body
    }

    #[test]
    fn a_python_argmin_filters_the_domain_and_keeps_the_first_tie() {
        let (source, _) =
            py_source("at", "times, time", Some("int"), false, &index_body()).expect("argmin");
        assert!(
            source.contains("if (d := abs(sample - time)) < float(\"inf\")"),
            "{source}"
        );
        assert!(source.contains("default=(0, 0.0)"), "{source}");
        assert!(py_source("at", "times, time", Some("int"), false, &last_tie_body()).is_err());
    }
}
