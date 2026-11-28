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
        format!("`{name}`")
    } else {
        format!("`{name}` {prefix}")
    };
    let clause = loop_clause(verb, target, value);
    format!("{lead}; for each `{pattern}` in `{iter}`, {clause}; returns `{tail}`.")
}

/// The clause for an accumulator update. Addition and appending read
/// `value to target`; multiplication and subtraction read their own way.
pub(crate) fn loop_clause(verb: &str, target: &str, value: &str) -> String {
    match verb {
        "multiplies" => format!("multiplies `{target}` by `{value}`"),
        "subtracts" => format!("subtracts `{value}` from `{target}`"),
        _ => format!("{verb} `{value}` to `{target}`"),
    }
}

pub(crate) fn guard_sentence(name: &str, condition: &str, then: &str, otherwise: &str) -> String {
    format!("`{name}` returns `{then}` when `{condition}`; otherwise `{otherwise}`.")
}

pub(crate) fn reduce_sentence(name: &str, noun: &str, collection: &str) -> String {
    format!("`{name}` returns the {noun} of `{collection}`.")
}

pub(crate) fn filter_sentence(name: &str, collection: &str, predicate: &str) -> String {
    format!("`{name}` keeps the `{collection}` when `{predicate}`.")
}

pub(crate) fn map_sentence(name: &str, collection: &str, param: &str, value: &str) -> String {
    format!("`{name}` maps each `{param}` in `{collection}` to `{value}`.")
}

pub(crate) fn composition_sentence(
    name: &str,
    collection: &str,
    predicate: &str,
    param: &str,
    value: &str,
) -> String {
    format!(
        "`{name}` keeps the `{collection}` when `{predicate}` and maps each `{param}` to `{value}`."
    )
}

pub(crate) fn arithmetic_sentence(name: &str, left: &str, op: &str, right: &str) -> String {
    format!("`{name}` returns `{left} {op} {right}`.")
}
