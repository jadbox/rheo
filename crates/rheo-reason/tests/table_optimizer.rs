//! Proof-carrying decision-table optimizer.
//!
//! FizzBuzz: the optimizer must find a 30-check correct table.
//! Access: a 4-condition, 16-class table measures search growth.

use rheo_reason::table::{Decision, Options, Table, optimize};

fn run(name: &str, source: &str) -> (Table, rheo_reason::table::Candidate) {
    let table = Table::parse(source).expect("table parses");
    let candidate = optimize(&table, Options::default()).expect("optimizer finds a table");
    candidate
        .proof
        .verify_decision(&table, &candidate.decision)
        .expect("candidate proof verifies");
    println!(
        "table optimizer: {name} classes={} total={} max={} candidates={} decision={}",
        table.classes.len(),
        candidate.proof.total_checks,
        candidate.proof.max_checks,
        candidate.candidates,
        candidate.decision.render()
    );
    (table, candidate)
}

#[test]
fn fizzbuzz_optimizer_finds_nested_thirty_check_table() {
    let (table, candidate) = run("fizzbuzz", include_str!("gold/fizzbuzz.table"));
    assert_eq!(table.classes.len(), 15);
    assert_eq!(candidate.proof.rows.len(), 15);
    assert_eq!(candidate.proof.total_checks, 30);
    assert_eq!(candidate.proof.max_checks, 2);
    assert!(matches!(candidate.decision, Decision::Tree(_)));
    // The nested tree uses c3 and c5; c15 is redundant.
    let paths = candidate.decision.paths();
    assert_eq!(paths.len(), 4, "four leaves");
}

#[test]
fn access_optimizer_is_bounded_and_proven() {
    let (_table, candidate) = run("access", include_str!("gold/access.table"));
    assert_eq!(candidate.proof.rows.len(), 16);
    assert_eq!(candidate.proof.total_checks, 30);
    assert_eq!(candidate.proof.max_checks, 4);
    assert!(matches!(candidate.decision, Decision::Tree(_)));
}

#[test]
fn incomplete_table_refuses() {
    let source = "conditions\ta\tb\na0\tallow\t1\n";
    assert!(Table::parse(source).is_err());
}

#[test]
fn search_bound_refuses() {
    let table = Table::parse(include_str!("gold/access.table")).expect("table parses");
    let result = optimize(&table, Options { max_candidates: 1 });
    assert!(matches!(
        result,
        Err(rheo_reason::table::OptimizeError::BoundExceeded)
    ));
}
