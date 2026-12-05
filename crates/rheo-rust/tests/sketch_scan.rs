//! S2.2a — the near-duplicate sketch scan.
//!
//! The exact duplicate quotient is exhausted. This scan groups the workspace's
//! bodies by their `Spec` effect-kind sketch (spans, subjects, and literals
//! dropped), prints the k >= 2 clusters, and proves the Plotkin LGG on the one
//! genuine near-duplicate operation pair: a sum loop and a count loop share the
//! `fold` skeleton and differ in the accumulator step.
//!
//! The scan is a diagnostic; the fixed pair is the hermetic proof. A reusable
//! function is warranted only when the differing parts are 1-3 parameters; the
//! glue clusters are `let/return` boilerplate and are not a function.

use std::collections::BTreeMap;
use std::path::Path;

use rheo_reason::core_ir::{CoreIR, Node};
use rheo_reason::synth_body::Body;

fn core(source: &str) -> CoreIR {
    let prose = rheo_rust::code_prose::explain_function(source).expect("explain");
    let spec = rheo_reason::spec::project_prose("p", &prose).expect("project");
    let body: Body = rheo_reason::synth_body::body_from_spec(&spec).expect("body");
    body.lower()
}

#[test]
fn a_sum_and_a_count_loop_share_the_fold_and_specialize_back() {
    let sum = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";
    let count = "pub fn count_values(values: &[i64]) -> i64 {\n    let mut n = 0;\n    for value in values {\n        n += 1;\n    }\n    n\n}\n";
    let a = core(sum);
    let b = core(count);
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
    let cores: Vec<CoreIR> = sources.iter().map(|source| core(source)).collect();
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
    let a = core(error);
    let b = core(warn);
    let g = rheo_reason::anti_unify::generalize(&a, &b).expect("the two counts share one fold");
    assert!(matches!(g.term.node, Node::Fold(_)), "{:?}", g.term);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.left), a);
    assert_eq!(rheo_reason::anti_unify::apply(&g.term, &g.right), b);
    let term = format!("{:?}", g.term);
    assert!(term.contains("step: \"count\""), "{term}");
    assert!(term.contains("?0"), "the level is a parameter: {term}");
}

#[test]
fn the_workspace_sketch_scan_reports_its_clusters() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates");
    let facts = rheo_rust::census::bodies(&root);
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for fact in &facts {
        let Ok(source) = std::fs::read_to_string(&fact.file) else {
            continue;
        };
        let bare = fact.name.split('<').next().unwrap_or(&fact.name);
        let Some(slice) = rheo_reason::code_source::function_slice(&source, bare) else {
            continue;
        };
        let Ok(prose) = rheo_rust::code_prose::explain_function(slice) else {
            continue;
        };
        let Ok(spec) = rheo_reason::spec::project_prose("p", &prose) else {
            continue;
        };
        let kinds: Vec<&str> = spec.effects.iter().map(|e| e.kind).collect();
        let key = kinds.join(",");
        if key == "quote" {
            continue;
        }
        let operation = kinds.len() == 1
            && matches!(
                key.as_str(),
                "reduce"
                    | "transform"
                    | "map"
                    | "filter"
                    | "quantify"
                    | "render"
                    | "first"
                    | "empty_default"
            );
        if kinds.len() < 2 && !operation {
            continue;
        }
        groups.entry(key).or_default().push(fact.name.clone());
    }
    let mut ranked: Vec<(&String, &Vec<String>)> =
        groups.iter().filter(|(_, v)| v.len() >= 2).collect();
    ranked.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    for (key, members) in ranked.iter().take(8) {
        println!(
            "SCAN {} {} :: {:?}",
            members.len(),
            key,
            members.iter().take(3).collect::<Vec<_>>()
        );
    }
    assert!(
        ranked.iter().any(|(key, _)| key.split(',').count() >= 2),
        "at least one multi-clause glue cluster"
    );
    assert!(
        ranked.iter().any(|(key, _)| key.split(',').count() == 1),
        "at least one single-operation cluster"
    );
}
