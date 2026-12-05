//! S2.3(i): a declared finite set factors into one law plus a table, and the
//! law re-derives exactly the attested claims (zero ledger diff).

use std::path::Path;

use rheo_reason::{Answer, GroundAtom, Knowledge, evaluate, factor, parse_program, rederive};

fn corpus() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent/declared-set/animals.rhl");
    std::fs::read_to_string(path).expect("declared-set corpus")
}

fn knowledge(source: &str) -> Knowledge {
    evaluate(&parse_program(source).expect("program")).expect("evaluate")
}

fn claims() -> GroundAtom {
    GroundAtom::new("def", vec!["human".to_string(), "mammal".to_string()])
}

#[test]
fn a_declared_set_factors_into_one_law_and_a_table_with_zero_ledger_diff() {
    let source = corpus();
    let knowledge = knowledge(&source);
    let factorization = factor(&knowledge, "def", "mammal", "animal").expect("factor");
    assert!(factorization.is_lossless(), "{factorization:?}");
    assert_eq!(factorization.table.len(), 6);
    assert_eq!(factorization.covered, 6);
    assert!(factorization.refusals.is_empty());

    // The law + table re-derives every attested claim: zero ledger diff.
    let rederived = rederive(&factorization).expect("rederive");
    assert_eq!(rederived.len(), 6);
    let mut original = factorization.derivations.clone();
    original.sort_by_key(GroundAtom::key);
    let mut rebuilt = rederived.clone();
    rebuilt.sort_by_key(GroundAtom::key);
    assert_eq!(rebuilt, original);
    for derivation in &rederived {
        assert!(
            matches!(knowledge.answer(derivation), Answer::Proven { .. }),
            "the original asserts {}",
            derivation.key()
        );
    }
}

#[test]
fn an_unattested_member_refuses_the_whole_law() {
    let source = corpus().replace("fact @src(\"def\") def(human, mammal).\n", "");
    let knowledge = knowledge(&source);
    let factorization = factor(&knowledge, "def", "mammal", "animal").expect("factor");
    assert!(!factorization.is_lossless());
    assert_eq!(factorization.covered, 5);
    assert_eq!(factorization.refusals, vec![claims()]);
}

#[test]
fn a_counterexample_refuses_the_whole_law() {
    let source = corpus().replace(
        "fact @src(\"def\") def(human, mammal).",
        "fact @src(\"neg\") !def(human, mammal).",
    );
    let knowledge = knowledge(&source);
    let factorization = factor(&knowledge, "def", "mammal", "animal").expect("factor");
    assert!(!factorization.is_lossless());
    assert_eq!(factorization.refusals, vec![claims()]);
}
