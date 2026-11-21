//! FizzBuzz decision logic: the naive branch order is wrong; the obvious
//! reorder is correct but not cheaper; nesting is correct and cheaper.
//!
//! The code is hand-lowered to residue facts. This tests reachability,
//! equivalence, and check counts, not a Rust parser.

use rheo_reason::{Answer, Tier, evaluate, ground, parse_atom, parse_program};
use std::collections::BTreeMap;
use std::path::Path;

fn atom(text: &str) -> rheo_reason::GroundAtom {
    ground(&parse_atom(text).expect("atom parses"), &BTreeMap::new()).expect("atom is ground")
}

fn proven(knowledge: &rheo_reason::Knowledge, query: &str) -> Tier {
    match knowledge.answer(&atom(query)) {
        Answer::Proven { tier, .. } => tier,
        other => panic!("{query}: expected Proven, got {other:?}"),
    }
}

fn unknown(knowledge: &rheo_reason::Knowledge, query: &str) {
    assert!(
        matches!(knowledge.answer(&atom(query)), Answer::Unknown { .. }),
        "{query} should be Unknown"
    );
}

#[test]
fn fizzbuzz_naive_is_dead_and_nested_is_cheaper() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/fizzbuzz.rhl");
    let source = std::fs::read_to_string(path).expect("fizzbuzz fixture reads");
    let program = parse_program(&source).expect("fizzbuzz fixture parses");
    let knowledge = evaluate(&program).expect("fizzbuzz fixture evaluates");
    assert_eq!(program.facts.len(), 91, "declared facts");
    assert_eq!(program.rules.len(), 19, "rules");
    assert_eq!(program.queries.len(), 16, "queries");
    assert!(
        knowledge.complex.contradictions().is_empty(),
        "no contradiction"
    );

    // The naive order checks 3 and 5 before 15, so the FizzBuzz branch is dead.
    assert_eq!(
        proven(&knowledge, "dead(naive, b_fizzbuzz)"),
        Tier::Inferred
    );
    unknown(&knowledge, "dead(reordered, b_fizzbuzz)");
    unknown(&knowledge, "dead(nested, b_fizzbuzz)");

    // The naive version emits Fizz for r0; the reordered and nested versions
    // emit FizzBuzz.
    assert_eq!(
        proven(&knowledge, "selected(naive, r0, o_fizz)"),
        Tier::Inferred
    );
    unknown(&knowledge, "selected(naive, r0, o_fizzbuzz)");
    assert_eq!(
        proven(&knowledge, "selected(reordered, r0, o_fizzbuzz)"),
        Tier::Inferred
    );
    assert_eq!(
        proven(&knowledge, "selected(nested, r0, o_fizzbuzz)"),
        Tier::Inferred
    );

    // Representative ordinary cases.
    assert_eq!(
        proven(&knowledge, "selected(naive, r3, o_fizz)"),
        Tier::Inferred
    );
    assert_eq!(
        proven(&knowledge, "selected(nested, r3, o_fizz)"),
        Tier::Inferred
    );
    assert_eq!(
        proven(&knowledge, "selected(naive, r5, o_buzz)"),
        Tier::Inferred
    );
    assert_eq!(
        proven(&knowledge, "selected(nested, r5, o_buzz)"),
        Tier::Inferred
    );
    assert_eq!(
        proven(&knowledge, "selected(naive, r1, o_number)"),
        Tier::Inferred
    );
    assert_eq!(
        proven(&knowledge, "selected(nested, r1, o_number)"),
        Tier::Inferred
    );

    // All 15 residue classes agree between the reordered and nested versions.
    for i in 0..15 {
        assert_eq!(
            proven(&knowledge, &format!("equivalent(r{i})")),
            Tier::Inferred
        );
        unknown(&knowledge, &format!("diff(r{i})"));
    }

    // The naive order uses 41 checks, the flat reorder 47, the nested version 30.
    assert_eq!(
        proven(&knowledge, "total_checks(naive, n41)"),
        Tier::Observed
    );
    assert_eq!(
        proven(&knowledge, "total_checks(reordered, n47)"),
        Tier::Observed
    );
    assert_eq!(
        proven(&knowledge, "total_checks(nested, n30)"),
        Tier::Observed
    );

    println!(
        "fizzbuzz: residues=15 naive_total=41 reordered_total=47 nested_total=30 \
         dead_naive_fizzbuzz=yes equivalent=15/15 contradictions=0"
    );
}
