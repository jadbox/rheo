//! S2.2a — the near-duplicate sketch scan.
//!
//! The exact duplicate quotient is exhausted. The scan is the `census`
//! projection (`census::sketch_scan`): it groups the workspace's bodies by their
//! `Spec` effect-kind sketch (spans, subjects, and literals dropped) from the
//! same explain pass as the census, and `op_coverage --sketch` prints it.
//!
//! The fixed pairs are the hermetic proofs: a sum and a count loop share one
//! `fold` with the step as a parameter; the three predicate totals share one
//! `fold` with the predicate; `error_count`/`warn_count` share one `count` with
//! the level. The scan is a diagnostic; a reusable function is warranted only
//! when the differing parts are 1-3 parameters, and the glue clusters are
//! `let/return` boilerplate.

use std::path::Path;

use rheo_reason::core_ir::{CoreIR, Node};

#[test]
fn a_sum_and_a_count_loop_share_the_fold_and_specialize_back() {
    let sum = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";
    let count = "pub fn count_values(values: &[i64]) -> i64 {\n    let mut n = 0;\n    for value in values {\n        n += 1;\n    }\n    n\n}\n";
    let a = rheo_rust::code_prose::core_of(sum).expect("core");
    let b = rheo_rust::code_prose::core_of(count).expect("core");
    let g = rheo_reason::anti_unify::generalize(&a, &b).expect("the two folds share a skeleton");
    assert!(
        matches!(g.term.node, Node::Fold(_)),
        "the shared term is the fold, not a variable: {:?}",
        g.term
    );
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.left), a);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.right), b);
    println!("LGG fold shared; left and right specialize back");
}

#[test]
fn a_predicate_total_triad_generalizes_to_one_fold() {
    // A controlled S2.2a corpus: three domain totals that differ only in the
    // predicate. Each pair shares one `Fold` and leaves the predicate as a
    // metavariable; the reusable `total_where` is the specialization's target.
    let sources = [
        "pub fn europe_total(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.region == \"EU\").map(|o| o.amount).sum()\n}\n",
        "pub fn priority_total(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.priority >= 3).map(|o| o.amount).sum()\n}\n",
        "pub fn big_total(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.amount > 100).map(|o| o.amount).sum()\n}\n",
    ];
    let cores: Vec<CoreIR> = sources
        .iter()
        .map(|source| rheo_rust::code_prose::core_of(source).expect("core"))
        .collect();
    for i in 0..cores.len() {
        for j in (i + 1)..cores.len() {
            let g = rheo_reason::anti_unify::generalize(&cores[i], &cores[j])
                .expect("the three totals share one fold");
            assert!(matches!(g.term.node, Node::Fold(_)), "{:?}", g.term);
            assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.left), cores[i]);
            assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.right), cores[j]);
            let term = format!("{:?}", g.term);
            assert!(term.contains("filter_expr"), "{term}");
            assert!(term.contains("?0"), "the predicate is a parameter: {term}");
        }
    }
}

#[test]
fn a_count_level_pair_generalizes_to_one_fold() {
    // The real `rate-log` pair: `error_count` and `warn_count` differ only in
    // the level. One `count_level` replaces both; the predicate is the
    // parameter the LGG leaves behind.
    let error = "pub fn error_count(lines: &[Line]) -> usize {\n    lines.iter().filter(|line| line.level == Level::Error).count()\n}\n";
    let warn = "pub fn warn_count(lines: &[Line]) -> usize {\n    lines.iter().filter(|line| line.level == Level::Warn).count()\n}\n";
    let a = rheo_rust::code_prose::core_of(error).expect("core");
    let b = rheo_rust::code_prose::core_of(warn).expect("core");
    let g = rheo_reason::anti_unify::generalize(&a, &b).expect("the two counts share one fold");
    assert!(matches!(g.term.node, Node::Fold(_)), "{:?}", g.term);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.left), a);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.right), b);
    let term = format!("{:?}", g.term);
    assert!(term.contains("step: \"count\""), "{term}");
    assert!(term.contains("?0"), "the level is a parameter: {term}");
}

#[test]
fn a_predicate_and_value_pair_generalizes_to_one_fold() {
    // The 12-site order corpus: the predicate and the value column can differ
    // independently. A pair that differs in both leaves two metavariables and
    // specializes back; `total_by(orders, keep, value)` is the target.
    let eu = "pub fn eu_total(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.region == \"EU\").map(|o| o.amount).sum()\n}\n";
    let enterprise = "pub fn enterprise_eur_total(orders: &[Order]) -> i64 {\n    orders.iter().filter(|o| o.tier == \"enterprise\").map(|o| o.amount_eur).sum()\n}\n";
    let a = rheo_rust::code_prose::core_of(eu).expect("core");
    let b = rheo_rust::code_prose::core_of(enterprise).expect("core");
    let g = rheo_reason::anti_unify::generalize(&a, &b).expect("one fold, two parameters");
    assert!(matches!(g.term.node, Node::Fold(_)), "{:?}", g.term);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.left), a);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.right), b);
    let term = format!("{:?}", g.term);
    assert!(term.contains("?0"), "{term}");
    assert!(term.contains("?1"), "the value is the second parameter: {term}");
}

#[test]
fn the_workspace_sketch_scan_reports_its_clusters() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates");
    let facts = rheo_rust::census::bodies(&root);
    let clusters = rheo_rust::census::sketch_scan(&facts);
    for cluster in clusters.iter().take(8) {
        let names: Vec<&str> = cluster
            .members
            .iter()
            .take(3)
            .map(|fact| fact.name.as_str())
            .collect();
        println!(
            "SCAN {} {} :: {:?}",
            cluster.members.len(),
            cluster.sketch,
            names
        );
    }
    assert!(
        clusters
            .iter()
            .any(|cluster| cluster.sketch.split(',').count() >= 2),
        "at least one multi-clause glue cluster"
    );
    assert!(
        clusters.iter().any(|cluster| cluster.operation),
        "at least one single-operation cluster"
    );
}
