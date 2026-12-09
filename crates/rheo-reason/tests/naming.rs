//! Healer 1: a naming test generated from the doc's threshold, accepted only
//! when it separates the body from a seeded mutant.

use rheo_reason::naming::from_contract;

const AT_LEAST_FIVE: &str = r#"
/// Returns true when the count is at least 5.
pub fn at_least_five(x: i64) -> bool {
    x >= 5
}
"#;

#[test]
fn a_threshold_doc_yields_a_boundary_test_that_kills_its_mutant() {
    let doc = "/// Returns true when the count is at least 5.";
    let test = from_contract(AT_LEAST_FIVE, doc, "at_least_five").expect("a generated test");
    assert_eq!(test.cases, vec![(4, false), (5, true), (6, true)]);
    assert!(test.source.contains("fn at_least_five_states_its_contract()"));
    assert!(test.source.contains("assert_eq!(at_least_five(4), false"));
    assert!(test.source.contains("assert_eq!(at_least_five(5), true"));
}

#[test]
fn a_doc_and_a_body_that_disagree_generate_no_test() {
    // The doc says `at least 5`, the body `> 5`: the contract checker reports
    // a finding; a test would codify the body instead of the contract.
    let doc = "/// Returns true when the count is at least 5.";
    let body = r#"
pub fn above_five(x: i64) -> bool {
    x > 5
}
"#;
    assert!(from_contract(body, doc, "above_five").is_none());
}

#[test]
fn a_doc_without_a_threshold_generates_no_test() {
    let doc = "/// Returns true when the input is a word.";
    assert!(from_contract(AT_LEAST_FIVE, doc, "at_least_five").is_none());
}

#[test]
fn a_doc_that_names_the_literal_yields_its_three_cases() {
    let slice = r#"
fn is_scan_clause(text: &str) -> bool {
    text.contains(" and returns the index of the last ")
}
"#;
    let doc = "/// A delimiter scan: `counts the D and returns the index of the last …`.";
    let test = from_contract(slice, doc, "is_scan_clause").expect("a string-relation test");
    assert!(test.source.contains(r#"is_scan_clause(" and returns the index of the last "), true"#));
    assert!(test.source.contains(r#"is_scan_clause("x and returns the index of the last "), true"#));
    // A trailing suffix still contains the literal: the third case is true,
    // and the starts-with mutant is what it kills.
    assert!(test.source.contains(r#"is_scan_clause(" and returns the index of the last x"), true"#));
}

/// The generator's workspace denominator: how many documented one-argument
/// boolean functions state a numeric threshold the law can project.
#[test]
fn the_workspace_denominator_is_named() {
    use std::path::Path;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates");
    let mut files = Vec::new();
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
    }
    let mut documented = 0usize;
    let mut generated = 0usize;
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            let rest = trimmed
                .strip_prefix("pub fn ")
                .or_else(|| trimmed.strip_prefix("fn "))
                .or_else(|| trimmed.strip_prefix("pub(crate) fn "));
            let Some(rest) = rest else {
                continue;
            };
            let Some(name) = rest.split('(').next() else {
                continue;
            };
            if rest.contains("-> bool") {
                documented += 1;
                let doc: Vec<&str> = lines[..at]
                    .iter()
                    .rev()
                    .take_while(|line| line.trim_start().starts_with("///"))
                    .copied()
                    .collect();
                if doc.is_empty() {
                    continue;
                }
                let doc = doc.into_iter().rev().collect::<Vec<_>>().join("\n");
                if let Some(slice) = rheo_reason::code_source::function_slice(&text, name)
                    && from_contract(slice, &doc, name).is_some()
                {
                    generated += 1;
                }
            }
        }
    }
    println!("naming: {generated} generated / {documented} documented boolean functions");
    assert!(
        documented >= generated,
        "the denominator is a superset of the generated set"
    );
}
