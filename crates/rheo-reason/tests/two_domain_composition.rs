//! Phase 2: Rust ownership and the Dzogchen corpus share one complex.
//!
//! This tests namespace isolation, not analogy. The Rust predicates stay Rust;
//! the Dzogchen scopes stay Dzogchen; neither domain derives the other's claims.
#![cfg(feature = "derived-gold")]

mod common;

use common::gold::atom;
use rheo_reason::{Answer, Tier, evaluate, parse_program};
use std::collections::BTreeSet;
use std::path::Path;

const SLICES: &[(&str, &str)] = &[
    ("argument", "tests/gold/argument.rhl"),
    ("intro", "tests/gold/dzogchen-introduction.rhl"),
    ("continuum", "tests/gold/dzogchen-continuum.rhl"),
    ("outer_inner", "tests/gold/dzogchen-outer-inner.rhl"),
    ("inner", "tests/gold/dzogchen-inner.rhl"),
    ("mengagde", "tests/gold/dzogchen-mengagde.rhl"),
    ("paths", "tests/gold/dzogchen-paths.rhl"),
    ("rust", "tests/gold/rust-ownership.rhl"),
];

fn namespace(line: &str, label: &str) -> String {
    if label == "rust" {
        return line.to_string();
    }
    let arg = format!("a_{label}");
    line.replace("(?a,", &format!("(?{arg},"))
        .replace("(a,", &format!("({arg},"))
        .replace("(?a)", &format!("(?{arg})"))
        .replace("(a)", &format!("({arg})"))
}

fn compose(root: &Path) -> String {
    let mut sorts = BTreeSet::new();
    let mut preds = BTreeSet::new();
    let mut body = Vec::new();
    for (label, file) in SLICES {
        let text = std::fs::read_to_string(root.join(file)).expect("slice reads");
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('%') || line.starts_with("query ") {
                continue;
            }
            if line.starts_with("sort ") {
                sorts.insert(line.to_string());
            } else if line.starts_with("pred ") || line.starts_with("closed ") {
                preds.insert(line.to_string());
            } else if line.starts_with("fact ") || line.starts_with("rule ") {
                body.push(namespace(line, label));
            } else {
                panic!("unexpected line in {file}: {line}");
            }
        }
    }
    let mut program = String::new();
    for line in sorts.into_iter().chain(preds) {
        program.push_str(&line);
        program.push('\n');
    }
    for line in body {
        program.push_str(&line);
        program.push('\n');
    }
    program
}

#[test]
fn two_domains_share_one_complex_without_cross_derivation() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let program = parse_program(&compose(root)).expect("two-domain program parses");
    assert_eq!(program.facts.len(), 331, "declared facts");
    assert_eq!(program.rules.len(), 29, "raw rules");

    let knowledge = evaluate(&program).expect("two-domain program evaluates");
    let stats = &knowledge.stats;
    assert_eq!(stats.rules, 11, "canonical rules");
    assert_eq!(stats.raw_rules, 29, "raw rules");
    assert!(
        knowledge.complex.contradictions().is_empty(),
        "no cross-domain contradiction"
    );

    let proven = |query: &str, tier: Tier| match knowledge.answer(&atom(query)) {
        Answer::Proven { tier: actual, .. } => assert_eq!(actual, tier, "{query}"),
        other => panic!("{query} expected {tier:?}, got {other:?}"),
    };
    let unknown = |query: &str| match knowledge.answer(&atom(query)) {
        Answer::Unknown { .. } => {}
        other => panic!("{query} expected Unknown, got {other:?}"),
    };

    // Each domain still answers in the union.
    proven("accepted(s2)", Tier::Inferred);
    proven("rejected(s1, e_use_after_move)", Tier::Inferred);
    proven(
        "scoped_claim(a_paths, c_five_paths, s_dzogchen)",
        Tier::Inferred,
    );
    proven("holds(s_dzogchen, c_five_paths)", Tier::Observed);

    // No cross-domain derivation.
    unknown("accepted(s1)");
    unknown("has_error(s2)");
    unknown("scoped_claim(a_paths, s1, s_dzogchen)");
    unknown("rejected(s1, e_outlives)");
    unknown("holds(s_dzogchen, e_use_after_move)");

    println!(
        "two-domain composition: declared_facts={} facts={} observed={} inferred={} \
         raw_rules={} canonical_rules={} contradictions=0 cross_derivations=0",
        program.facts.len(),
        stats.facts,
        stats.observed,
        stats.inferred,
        stats.raw_rules,
        stats.rules
    );
}
