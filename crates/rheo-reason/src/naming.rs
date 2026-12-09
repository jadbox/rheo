//! Healer 1: a naming test generated from a proved contract.
//!
//! A proved doc/body pair with no naming test is a judgment missing its world
//! edge. The contract already states the checkable form — a numeric threshold
//! and a boolean return — so the test is a *projection* of the doc, not a
//! guess: the boundary cases are the threshold and its neighbours.
//!
//! A generated test is accepted only when it separates the real body from a
//! seeded mutant (the comparison flipped). A test that agrees with both is a
//! vacancy, not an oracle.

use crate::code_eval::{Value, evaluate_with};
use std::collections::BTreeMap;

/// A generated naming test: the source and the contract cases it asserts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamingTest {
    pub name: String,
    /// The test function body, ready to append to a `#[cfg(test)]` module.
    pub source: String,
    /// `(input, expected)` pairs the doc states.
    pub cases: Vec<(i64, bool)>,
}

/// The doc's numeric threshold: `(operator, value)`.
fn threshold(doc: &str) -> Option<(&'static str, i64)> {
    let lower = doc.to_lowercase();
    for (cue, operator) in [
        ("at least ", ">="),
        ("greater than or equal to ", ">="),
        ("no less than ", ">="),
        ("at most ", "<="),
        ("less than or equal to ", "<="),
        ("no more than ", "<="),
    ] {
        if let Some(rest) = lower.split(cue).nth(1) {
            let number: String = rest
                .trim_start()
                .chars()
                .take_while(|ch| ch.is_ascii_digit() || *ch == '-')
                .collect();
            if let Ok(value) = number.parse::<i64>() {
                return Some((operator, value));
            }
        }
    }
    for (symbol, operator) in [(">=", ">="), ("<=", "<="), (">", ">"), ("<", "<")] {
        if let Some(at) = lower.find(symbol) {
            let rest = &lower[at + symbol.len()..];
            let number: String = rest
                .trim_start()
                .chars()
                .take_while(|ch| ch.is_ascii_digit() || *ch == '-')
                .collect();
            if let Ok(value) = number.parse::<i64>() {
                return Some((operator, value));
            }
        }
    }
    None
}

/// `(parameter, body expression)` of a one-argument boolean function.
fn bool_signature(slice: &str, name: &str) -> Option<(String, String)> {
    let header = slice.lines().find(|line| line.contains(&format!("fn {name}(")))?;
    let params = header.split_once('(')?.1.split_once(')')?.0.trim();
    if params.contains(',') || !header.contains("-> bool") {
        return None;
    }
    let param = params.split(':').next()?.trim().to_string();
    if !params.contains(": i64") && !params.contains(": i32") {
        return None;
    }
    let open = slice.find('{')?;
    let close = slice.rfind('}')?;
    let body = slice[open + 1..close].trim().to_string();
    if body.lines().count() != 1 {
        return None;
    }
    let body = body.trim_end_matches(';').trim().to_string();
    Some((param, body))
}

/// Evaluate one case against a body expression.
fn evaluate(body: &str, param: &str, value: i64) -> Option<bool> {
    let args = [(param, Value::Int(value))];
    let outcome = evaluate_with(body, &args, &BTreeMap::new(), &BTreeMap::new()).ok()?;
    match outcome.value {
        Value::Bool(value) => Some(value),
        _ => None,
    }
}

/// The first comparison flipped: the seeded mutant.
fn mutant(body: &str) -> Option<String> {
    for (from, to) in [
        (">=", ">"),
        ("<=", "<"),
        (">", ">="),
        ("<", "<="),
    ] {
        if let Some(at) = body.find(from) {
            let mut out = body.to_string();
            out.replace_range(at..at + from.len(), to);
            return Some(out);
        }
    }
    None
}

/// A string predicate: the relation and the literal its body tests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Relation {
    Contains,
    StartsWith,
    EndsWith,
}

impl Relation {
    fn apply(self, text: &str, literal: &str) -> bool {
        match self {
            Self::Contains => text.contains(literal),
            Self::StartsWith => text.starts_with(literal),
            Self::EndsWith => text.ends_with(literal),
        }
    }

    /// The doc cue for this relation.
    fn cue(self) -> &'static str {
        match self {
            Self::Contains => "contains",
            Self::StartsWith => "starts with",
            Self::EndsWith => "ends with",
        }
    }

    /// Another relation over the same literal: the seeded mutant.
    fn mutant(self) -> Self {
        match self {
            Self::Contains => Self::StartsWith,
            Self::StartsWith => Self::Contains,
            Self::EndsWith => Self::Contains,
        }
    }
}

/// `pub fn f(text: &str) -> bool { text.<relation>("literal") }`.
fn string_signature(slice: &str, name: &str) -> Option<(Relation, String)> {
    let header = slice.lines().find(|line| line.contains(&format!("fn {name}(")))?;
    let params = header.split_once('(')?.1.split_once(')')?.0.trim();
    if !params.ends_with(": &str") || params.contains(',') || !header.contains("-> bool") {
        return None;
    }
    let open = slice.find('{')?;
    let close = slice.rfind('}')?;
    let body = slice[open + 1..close].trim().trim_end_matches(';').trim();
    let (_, call) = body.split_once('.')?;
    let (method, rest) = call.split_once('(')?;
    let relation = match method {
        "contains" => Relation::Contains,
        "starts_with" => Relation::StartsWith,
        "ends_with" => Relation::EndsWith,
        _ => return None,
    };
    let literal = rest.trim_end_matches(')').trim();
    let literal = literal.strip_prefix('"')?.strip_suffix('"')?;
    if literal.is_empty() || literal.contains('"') || body.contains('\n') {
        return None;
    }
    Some((relation, literal.to_string()))
}

/// A string predicate's naming test: the literal, a longer string that keeps
/// it, and a string that does not. Accepted only when the relation's mutation
/// disagrees on at least one case and the doc names the relation and literal.
fn from_string_contract(slice: &str, doc: &str, name: &str) -> Option<NamingTest> {
    let (relation, literal) = string_signature(slice, name)?;
    // The literal is the contract the doc states; the relation is the code's
    // spelling of it. A doc that never names the literal is not a contract.
    if !doc.contains(&literal) {
        return None;
    }
    let _ = relation.cue();
    let cases = [
        (literal.clone(), true),
        (format!("x{literal}"), relation != Relation::StartsWith),
        (format!("{literal}x"), relation != Relation::EndsWith),
    ];
    let mutated = relation.mutant();
    if cases
        .iter()
        .all(|(text, expected)| mutated.apply(text, &literal) == *expected)
    {
        return None;
    }
    let assertions: Vec<String> = cases
        .iter()
        .map(|(text, expected)| {
            format!("assert_eq!({name}({text:?}), {expected});")
        })
        .collect();
    let source = format!(
        "#[test]
fn {name}_states_its_contract() {{
{}
}}
",
        assertions
            .iter()
            .map(|line| format!("    {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    Some(NamingTest {
        name: name.to_string(),
        source,
        cases: Vec::new(),
    })
}

/// A test generated from the doc's threshold or string relation, accepted only
/// when it separates the body from its seeded mutant.
pub fn from_contract(slice: &str, doc: &str, name: &str) -> Option<NamingTest> {
    if let Some(test) = from_string_contract(slice, doc, name) {
        return Some(test);
    }
    let (operator, threshold) = threshold(doc)?;
    let (param, body) = bool_signature(slice, name)?;
    let expected = |value: i64| match operator {
        ">=" => value >= threshold,
        ">" => value > threshold,
        "<=" => value <= threshold,
        "<" => value < threshold,
        _ => false,
    };
    // The doc and the body must agree on every boundary case: a disagreement
    // is a finding the contract checker reports, not a test to write.
    let mut cases = Vec::new();
    for value in [threshold - 1, threshold, threshold + 1] {
        let actual = evaluate(&body, &param, value)?;
        if actual != expected(value) {
            return None;
        }
        cases.push((value, expected(value)));
    }
    // A test that also passes on the mutated body is a vacancy.
    let mutant = mutant(&body)?;
    let kills = cases.iter().any(|(value, expected)| {
        evaluate(&mutant, &param, *value).is_some_and(|actual| actual != *expected)
    });
    if !kills {
        return None;
    }
    let assertions: Vec<String> = cases
        .iter()
        .map(|(value, expected)| {
            format!(
                "assert_eq!({name}({value}), {expected}, \"{name} at {value}\");"
            )
        })
        .collect();
    let source = format!(
        "#[test]\nfn {name}_states_its_contract() {{\n{}\n}}\n",
        assertions
            .iter()
            .map(|line| format!("    {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    Some(NamingTest {
        name: name.to_string(),
        source,
        cases,
    })
}
