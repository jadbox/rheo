//! The sentences code→prose emits, in one place.
//!
//! A language adapter parses syntax; it does not invent wording. Every law
//! (loop, guard, reduction, filter, map, arithmetic) has one sentence here,
//! and Rust and TypeScript share it.

/// The parts of an accumulator loop sentence.
pub(crate) struct Loop<'a> {
    pub name: &'a str,
    pub prefix: &'a str,
    pub pattern: &'a str,
    pub iter: &'a str,
    pub verb: &'a str,
    pub target: &'a str,
    pub value: &'a str,
    pub tail: &'a str,
}

/// A code span. A span that contains a backtick uses a double-backtick fence,
/// so a template literal is quoted without splitting the sentence.
pub(crate) fn fence(text: &str) -> String {
    // A span that itself contains a backtick is double-fenced with a space on
    // each side, so the closing run is unambiguous to a reader.
    if text.contains('`') {
        format!("`` {text} ``")
    } else {
        format!("`{text}`")
    }
}

/// `X binds a to 0; for each x in xs, adds x to a; returns a.`
pub(crate) fn loop_sentence(parts: Loop<'_>) -> String {
    let Loop {
        name,
        prefix,
        pattern,
        iter,
        verb,
        target,
        value,
        tail,
    } = parts;
    let lead = if prefix.is_empty() {
        fence(name)
    } else {
        format!("{} {prefix}", fence(name))
    };
    let clause = loop_clause(verb, target, value);
    format!(
        "{lead}; for each {} in {}, {clause}; returns {}.",
        fence(pattern),
        fence(iter),
        fence(tail)
    )
}

/// The clause for an accumulator update. Addition and appending read
/// `value to target`; multiplication and subtraction read their own way.
pub(crate) fn loop_clause(verb: &str, target: &str, value: &str) -> String {
    let (target, value) = (fence(target), fence(value));
    match verb {
        "multiplies" => format!("multiplies {target} by {value}"),
        "subtracts" => format!("subtracts {value} from {target}"),
        _ => format!("{verb} {value} to {target}"),
    }
}

pub(crate) fn guard_sentence(name: &str, condition: &str, then: &str, otherwise: &str) -> String {
    format!(
        "{} returns {} when {}; otherwise {}.",
        fence(name),
        fence(then),
        fence(condition),
        fence(otherwise)
    )
}

pub(crate) fn reduce_sentence(name: &str, noun: &str, collection: &str) -> String {
    format!(
        "{} returns the {noun} of {}.",
        fence(name),
        fence(collection)
    )
}

pub(crate) fn filter_sentence(name: &str, collection: &str, predicate: &str) -> String {
    format!(
        "{} keeps the {} when {}.",
        fence(name),
        fence(collection),
        fence(predicate)
    )
}

pub(crate) fn map_sentence(name: &str, collection: &str, param: &str, value: &str) -> String {
    format!(
        "{} maps each {} in {} to {}.",
        fence(name),
        fence(param),
        fence(collection),
        fence(value)
    )
}

pub(crate) fn composition_sentence(
    name: &str,
    collection: &str,
    predicate: &str,
    param: &str,
    value: &str,
) -> String {
    format!(
        "{} keeps the {} when {} and maps each {} to {}.",
        fence(name),
        fence(collection),
        fence(predicate),
        fence(param),
        fence(value)
    )
}

/// `xs.map(...).join(sep)`: each element mapped, then the results joined.
/// The params are one tuple: `each (`color`, `index`)`. The join is a second
/// clause over the results, never a second verb under `each`.
pub(crate) fn render_sentence(
    name: &str,
    params: &[String],
    collection: &str,
    value: &str,
    separator: &str,
) -> String {
    let params = params
        .iter()
        .map(|param| fence(param))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{} maps each ({params}) in {} to {}, then joins the results with {}.",
        fence(name),
        fence(collection),
        fence(value),
        fence(separator)
    )
}

/// One state mutation clause: a collection changes by one element.
pub(crate) fn state_clause(relation: &str, collection: &str, value: &str) -> String {
    match relation {
        "insert_front" => format!(
            "inserts {} at the front of {}",
            fence(value),
            fence(collection)
        ),
        "append" => format!("appends {} to {}", fence(value), fence(collection)),
        "drop_last" => format!("drops the last {} element", fence(collection)),
        "drop_first" => format!("drops the first {} element", fence(collection)),
        _ => format!("changes {}", fence(collection)),
    }
}

pub(crate) fn arithmetic_sentence(name: &str, left: &str, op: &str, right: &str) -> String {
    format!(
        "{} returns {}.",
        fence(name),
        fence(&format!("{left} {op} {right}"))
    )
}

/// One line of a span. Whitespace outside a string collapses; inside a
/// string it is data, and a line continuation needs its newline.
pub(crate) fn flatten(text: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut space = false;
    for ch in text.chars() {
        if let Some(open) = quote {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == BACKSLASH {
                escaped = true;
            } else if ch == open {
                quote = None;
            }
            continue;
        }
        if ch.is_whitespace() {
            space = true;
            continue;
        }
        // A token that binds to the left (a method call, a closing delimiter,
        // a postfix `?`) continues the line it came from: `slice[..open]` then
        // `.split_whitespace()`, never ` .split_whitespace()`.
        if space && !out.is_empty() && !matches!(ch, '.' | ',' | ')' | ']' | '?' | ':') {
            out.push(' ');
        }
        space = false;
        if ch == '"' || ch == APOSTROPHE {
            quote = Some(ch);
        }
        out.push(ch);
    }
    out
}

const BACKSLASH: char = '\\';
const APOSTROPHE: char = '\'';
