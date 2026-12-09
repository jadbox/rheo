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

/// A test generated from the doc's threshold, accepted only when it separates
/// the body from its seeded mutant.
pub fn from_contract(slice: &str, doc: &str, name: &str) -> Option<NamingTest> {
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
