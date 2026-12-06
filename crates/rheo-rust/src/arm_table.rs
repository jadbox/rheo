//! The Rust spelling of the arm-inversion law.
//!
//! A value-flag `match` repeats one operation: take the next argument, refuse
//! when it is absent, bind it to a place, and advance the cursor. This adapter
//! reads that spelling into the engine's `ArmRow`, asks `enfold_arms` for the
//! one template and its row table, and emits one helper plus one row per flag.
//!
//! The four spellings are the whole Rust table: set/push, `String`/`PathBuf`.
//! Anything else is a named refusal (the arm is simply not in a group); the
//! reader never guesses a fifth shape.

use rheo_reason::adapter::{ArmRow, ArmTable, enfold_arms, function_slice, matching_brace};

/// How a value-flag arm binds its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValueKind {
    Set,
    Push,
    SetPath,
    PushPath,
    /// A deferred set: `let value = fetch?; target = Some(value.clone());`.
    /// The emitted operation is the same `Set`; the `let` is a spelling.
    SetDeferred,
    /// Parse the next token, refuse zero, and bind the parsed value.
    Number,
}

/// The operation a spelling emits. A deferred set and a direct set are one
/// operation; the group is keyed by the operation, not the spelling.
fn canonical(kind: ValueKind) -> ValueKind {
    match kind {
        ValueKind::SetDeferred => ValueKind::Set,
        other => other,
    }
}

/// One arm's byte range in the source, with its match pattern.
#[derive(Debug, Clone)]
pub struct ArmSpan {
    pub start: usize,
    pub end: usize,
    pub pattern: String,
}

/// A homogeneous run of value-flag arms: one kind, one collection, one cursor.
#[derive(Debug, Clone)]
pub struct Group {
    pub kind: ValueKind,
    pub coll: String,
    pub index: String,
    pub rows: Vec<ArmRow>,
    pub spans: Vec<ArmSpan>,
}

impl Group {
    /// The engine's table: one `CoreIR` template and the row substitutions.
    pub fn table(&self) -> Option<ArmTable> {
        enfold_arms(&self.coll, &self.index, self.rows.clone())
    }
}

/// Every value-flag group with at least two arms in the named function.
pub fn find(source: &str, function: &str) -> Vec<Group> {
    let slice = match function_slice(source, function) {
        Some(slice) => slice,
        None => return Vec::new(),
    };
    let Some(offset) = source.find(slice) else {
        return Vec::new();
    };
    let end = offset + slice.len();
    let mut groups: Vec<Group> = Vec::new();
    for (start, span_end, pattern) in arms(source, offset, end) {
        let body = &source[start..span_end];
        let Some((kind, coll, index, row)) = read_arm(&pattern, body) else {
            continue;
        };
        if let Some(group) = groups
            .iter_mut()
            .find(|g| g.kind == canonical(kind) && g.coll == coll && g.index == index)
        {
            group.rows.push(row);
            group.spans.push(ArmSpan {
                start,
                end: span_end,
                pattern,
            });
        } else {
            groups.push(Group {
                kind: canonical(kind),
                coll,
                index,
                rows: vec![row],
                spans: vec![ArmSpan {
                    start,
                    end: span_end,
                    pattern,
                }],
            });
        }
    }
    groups.retain(|group| group.table().is_some());
    groups
}

/// Emit the fold: the helper before the function, one row per arm.
pub fn emit(source: &str, function: &str, groups: &[Group]) -> String {
    emit_at(source, function, groups).0
}

/// The same emission, with the byte offset where the helper was inserted, so a
/// preview can show the new item as well as the rows.
pub fn emit_at(source: &str, function: &str, groups: &[Group]) -> (String, usize) {
    let Some(function_slice) = function_slice(source, function) else {
        return (source.to_string(), 0);
    };
    let Some(fn_at) = source.find(function_slice) else {
        return (source.to_string(), 0);
    };
    let text_name = choose_helper_name(source, "value", "next_value", text_helper);
    let number_name = choose_helper_name(source, "number", "next_number", number_helper);

    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for group in groups {
        for (row, span) in group.rows.iter().zip(&group.spans) {
            let line_start = source[..span.start]
                .rfind('\n')
                .map(|at| at + 1)
                .unwrap_or(0);
            let indent: String = source[line_start..span.start]
                .chars()
                .take_while(|c| c.is_whitespace())
                .collect();
            let helper = if group.kind == ValueKind::Number {
                &number_name
            } else {
                &text_name
            };
            let call = call(group, row, helper);
            edits.push((
                line_start,
                span.end,
                format!("{indent}{} => {call},", span.pattern),
            ));
        }
    }
    edits.sort_by_key(|(start, _, _)| *start);

    let mut out = String::with_capacity(source.len());
    let mut at = 0;
    for (start, end, text) in &edits {
        if *start < at {
            continue;
        }
        out.push_str(&source[at..*start]);
        out.push_str(text);
        at = *end;
    }
    out.push_str(&source[at..]);

    let fn_line = out[..fn_at].rfind('\n').map(|at| at + 1).unwrap_or(0);
    let insert = doc_block_start(&out, fn_line);
    let mut helpers = String::new();
    if groups.iter().any(|group| group.kind != ValueKind::Number) {
        let helper = text_helper(&text_name);
        if !out.contains(&helper) {
            helpers.push_str(&helper);
        }
    }
    if groups.iter().any(|group| group.kind == ValueKind::Number) {
        let helper = number_helper(&number_name);
        if !out.contains(&helper) {
            helpers.push_str(&helper);
        }
    }
    if !helpers.is_empty() {
        out.insert_str(insert, &helpers);
    }
    (out, insert)
}

/// A free helper name: reuse the **exact** helper when the file already carries
/// it (one operation, one helper), otherwise take the base name, then the next
/// spelling. A different `fn value` is not reused: the exact body is the test.
fn choose_helper_name(source: &str, base: &str, next: &str, helper: fn(&str) -> String) -> String {
    let mut name = base.to_string();
    let mut suffix = 0;
    loop {
        if source.contains(&helper(&name)) {
            return name;
        }
        if !source.contains(&format!("fn {name}(")) {
            return name;
        }
        suffix += 1;
        name = if suffix == 1 {
            next.to_string()
        } else {
            format!("{next}_{suffix}")
        };
    }
}

/// Walk back over a doc comment or attribute block so the helper is inserted
/// before it, never between the doc and its function.
fn doc_block_start(source: &str, fn_line: usize) -> usize {
    let mut at = fn_line;
    loop {
        let Some(prev_end) = at.checked_sub(1) else {
            return at;
        };
        let prev_start = source[..prev_end].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let prev = source[prev_start..prev_end].trim_start();
        if prev.starts_with("///") || prev.starts_with("//!") || prev.starts_with("#[") {
            at = prev_start;
        } else {
            return at;
        }
    }
}

fn call(group: &Group, row: &ArmRow, helper: &str) -> String {
    let place = if group.coll.contains('.') {
        format!("&{}", group.coll)
    } else {
        group.coll.clone()
    };
    match group.kind {
        ValueKind::Set | ValueKind::SetDeferred => format!(
            "{} = Some({helper}({place}, &mut {}, \"{}\")?)",
            row.target, group.index, row.message
        ),
        ValueKind::Push => format!(
            "{}.push({helper}({place}, &mut {}, \"{}\")?)",
            row.target, group.index, row.message
        ),
        ValueKind::SetPath => format!(
            "{} = Some(PathBuf::from({helper}({place}, &mut {}, \"{}\")?))",
            row.target, group.index, row.message
        ),
        ValueKind::PushPath => format!(
            "{}.push(PathBuf::from({helper}({place}, &mut {}, \"{}\")?))",
            row.target, group.index, row.message
        ),
        ValueKind::Number => format!(
            "{} = Some({helper}({place}, &mut {}, \"{}\", \"{}\")?)",
            row.target,
            group.index,
            row.message,
            row.positive.as_deref().unwrap_or("")
        ),
    }
}

fn text_helper(name: &str) -> String {
    format!(
        "/// The next argument, its message, and the two-step advance (the arm inversion).\n\
         fn {name}(args: &[String], index: &mut usize, msg: &str) -> Result<String, String> {{\n\
         \x20   let value = args\n\
         \x20       .get(*index + 1)\n\
         \x20       .ok_or_else(|| msg.to_string())?\n\
         \x20       .clone();\n\
         \x20   *index += 2;\n\
         \x20   Ok(value)\n\
         }}\n\n"
    )
}

fn number_helper(name: &str) -> String {
    format!(
        "/// Parse the next argument, refuse zero, and advance two (the arm inversion).\n\
         fn {name}<T>(args: &[String], index: &mut usize, msg: &str, pos: &str) -> Result<T, String>\n\
         where\n\
         \x20   T: std::str::FromStr + Default + PartialEq,\n\
         {{\n\
         \x20   let value = args\n\
         \x20       .get(*index + 1)\n\
         \x20       .ok_or_else(|| msg.to_string())?;\n\
         \x20   let parsed: T = value\n\
         \x20       .parse()\n\
         \x20       .map_err(|_| pos.to_string())?;\n\
         \x20   if parsed == T::default() {{\n\
         \x20       return Err(pos.to_string());\n\
         \x20   }}\n\
         \x20   *index += 2;\n\
         \x20   Ok(parsed)\n\
         }}\n\n"
    )
}

fn arms(source: &str, from: usize, to: usize) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    let Some(rel) = source[from..to].find("match ") else {
        return out;
    };
    let at = from + rel;
    let Some(open_rel) = source[at..to].find('{') else {
        return out;
    };
    let open = at + open_rel;
    let Some(close) = matching_brace(source, open) else {
        return out;
    };
    let mut pos = open + 1;
    while pos < close {
        while pos < close
            && (source.as_bytes()[pos].is_ascii_whitespace() || source.as_bytes()[pos] == b',')
        {
            pos += 1;
        }
        if pos >= close {
            break;
        }
        let Some(arrow_rel) = source[pos..close].find("=>") else {
            break;
        };
        let arrow = pos + arrow_rel;
        let pattern = source[pos..arrow].trim().to_string();
        let mut body = arrow + 2;
        while body < close && source.as_bytes()[body].is_ascii_whitespace() {
            body += 1;
        }
        if source.as_bytes()[body] == b'{' {
            let Some(body_close) = matching_brace(source, body) else {
                break;
            };
            out.push((pos, body_close + 1, pattern));
            pos = body_close + 1;
        } else {
            let mut p = arrow + 2;
            let mut depth = 0i32;
            while p < close {
                match source.as_bytes()[p] {
                    b'{' | b'(' | b'[' => depth += 1,
                    b'}' | b')' | b']' => depth -= 1,
                    b',' if depth == 0 => break,
                    _ => {}
                }
                p += 1;
            }
            pos = p + 1;
        }
    }
    out
}

/// A flag arm's pattern is one or more quoted literals (`"--x"`, `"-x" |
/// "--x"`). A binding or guard (`value if ...`, `other`) is not a flag row: it
/// has no flag to name, and emitting it as a row produces invalid code.
fn is_flag_pattern(pattern: &str) -> bool {
    let pattern = pattern.trim();
    !pattern.is_empty()
        && pattern.split('|').all(|alt| {
            let alt = alt.trim();
            alt.len() >= 2 && alt.starts_with('"') && alt.ends_with('"')
        })
}

/// Read one arm: its kind, the collection and cursor, and its row.
fn read_arm(pattern: &str, body: &str) -> Option<(ValueKind, String, String, ArmRow)> {
    if !is_flag_pattern(pattern) {
        return None;
    }
    let squeezed = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let body = squeezed
        .split_once("=>")
        .map(|(_, rest)| rest)
        .unwrap_or(&squeezed);
    let text = body
        .trim()
        .trim_start_matches('{')
        .trim_end_matches('}')
        .trim()
        .to_string();
    let get = text.find(".get(")?;
    let before = text[..get].trim_end();
    // The collection may be a chain split across lines (`common\n.rest`), so
    // squeeze already made it `common .rest`; join the dotted suffix back into
    // one place. `args` and `Some(args` end the walk immediately.
    let mut coll = String::new();
    for token in before.split_whitespace().rev() {
        if coll.is_empty() {
            coll = token.to_string();
        } else if coll.starts_with('.') {
            coll = format!("{token}{coll}");
        } else {
            break;
        }
    }
    if coll.is_empty() {
        return None;
    }
    let inside = &text[get + 5..];
    let plus = inside.find("+ 1)")?;
    let index = inside[..plus].trim().trim_start_matches('*').to_string();

    let ok = text.find("ok_or")?;
    let message = quoted(&text, ok)?;

    let flag = pattern.trim().to_string();
    if text.contains("let parsed:") && text.contains("parse()") {
        let map = text.find("map_err")?;
        let positive = quoted(&text, map)?;
        if !text.contains("if parsed == 0") || !text.contains("index += 2") {
            return None;
        }
        let target = text
            .split("= Some(parsed)")
            .next()?
            .split_whitespace()
            .last()?
            .to_string();
        return Some((
            ValueKind::Number,
            coll,
            index,
            ArmRow::number(flag, target, message, positive),
        ));
    }

    // A deferred set binds a local first, then wraps it: the target is the
    // second assignment, not `let value`. The emitted call drops the local,
    // so the guard requires the local to be read exactly once.
    if text.starts_with("let value =")
        && text.contains("= Some(value.clone())")
        && text.matches("value").count() == 2
    {
        let prefix = text.split("= Some(value.clone())").next()?;
        let target = prefix.rsplit(';').next()?.trim().to_string();
        let flag = pattern.trim().to_string();
        return Some((
            ValueKind::SetDeferred,
            coll,
            index,
            ArmRow::text(flag, target, message),
        ));
    }

    let target = match text.split_once(".push(") {
        Some((head, _)) => head.trim().to_string(),
        None => text.split('=').next()?.trim().to_string(),
    };

    let kind = if text.contains("PathBuf::from") {
        if text.starts_with(&format!("{target}.push(")) {
            ValueKind::PushPath
        } else {
            ValueKind::SetPath
        }
    } else if text.contains(".clone()") {
        if text.starts_with(&format!("{target}.push(")) {
            ValueKind::Push
        } else {
            ValueKind::Set
        }
    } else {
        return None;
    };

    // A set arm must be a `Some(...)`; a push arm must be a `.push(...)`.
    match kind {
        ValueKind::Set | ValueKind::SetPath => {
            if !text.contains("= Some(") {
                return None;
            }
        }
        ValueKind::Push | ValueKind::PushPath => {
            if !text.starts_with(&format!("{target}.push(")) {
                return None;
            }
        }
        ValueKind::Number => {}
        ValueKind::SetDeferred => {}
    }

    Some((kind, coll, index, ArmRow::text(flag, target, message)))
}

/// The first double-quoted string that starts at or after `at`.
fn quoted(text: &str, at: usize) -> Option<&str> {
    let first = text[at..].find('"')? + at;
    let second = text[first + 1..].find('"')? + first + 1;
    Some(&text[first + 1..second])
}
