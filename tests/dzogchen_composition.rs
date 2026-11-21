//! Composition gate: the argument seed and the Dzogchen slices form one complex.
//!
//! Each fixture is authored with the local argument constant `a`. Composition
//! gives every slice its own argument id, merges sorts, predicates, facts, and
//! rules, then checks two laws:
//!
//! 1. the union closes without contradictions;
//! 2. a claim is projected into a scope only when `holds(scope, claim)` is a
//!    fact, never merely because the argument ranges over the scope.

mod common;

use common::gold::atom;
use rheo_reason::syntax::Term;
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
];

/// Rename the fixture-local argument constant `a` and its rule variable.
fn namespace(line: &str, label: &str) -> String {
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
fn dzogchen_slices_compose_without_scope_leaks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let program = parse_program(&compose(root)).expect("composed program parses");
    assert_eq!(program.facts.len(), 261, "composed fact records");
    assert_eq!(program.rules.len(), 21, "composed raw rules");

    let mut asserts = BTreeSet::new();
    let mut scopes = BTreeSet::new();
    let mut holds = BTreeSet::new();
    for fact in &program.facts {
        let args: Vec<&str> = fact
            .atom
            .args
            .iter()
            .filter_map(|term| match term {
                Term::Const(value) => Some(value.as_str()),
                Term::Var(_) => None,
            })
            .collect();
        if args.len() != 2 {
            continue;
        }
        match fact.atom.pred.as_str() {
            "asserts" => {
                asserts.insert((args[0].to_string(), args[1].to_string()));
            }
            "scopes" => {
                scopes.insert((args[0].to_string(), args[1].to_string()));
            }
            "holds" => {
                holds.insert((args[0].to_string(), args[1].to_string()));
            }
            _ => {}
        }
    }
    let asserted: BTreeSet<String> = asserts.iter().map(|(_, claim)| claim.clone()).collect();
    let held: BTreeSet<String> = holds.iter().map(|(_, claim)| claim.clone()).collect();
    let unscoped = asserted.difference(&held).count();
    assert_eq!(asserted.len(), 80, "asserted-claim ledger");
    assert_eq!(
        unscoped, 41,
        "scope-coverage ledger: lower is better; update 0041 when a slice gains a holds fact"
    );

    // Zero orphaned holds: a held claim is projected by the argument that
    // asserts it, because that argument declares the scope it ranges over.
    let mut orphaned = 0;
    for (scope, claim) in &holds {
        for (argument, asserted_claim) in &asserts {
            if asserted_claim == claim && !scopes.contains(&(argument.clone(), scope.clone())) {
                orphaned += 1;
            }
        }
    }
    assert_eq!(orphaned, 0, "every holds fact is licensed by a scopes fact");

    let knowledge = evaluate(&program).expect("composed program evaluates");
    let mut projected = BTreeSet::new();
    for (atom, _) in knowledge.complex.iter() {
        if atom.pred == "scoped_claim" {
            projected.insert(atom.args[1].clone());
        }
    }
    assert_eq!(
        projected, held,
        "every held claim is projected and every projected claim is held"
    );
    let stats = &knowledge.stats;
    assert_eq!(stats.rules, 3, "three canonical projection rules");
    assert_eq!(stats.raw_rules, 21, "seven copies of three rules");
    assert!(
        knowledge.complex.contradictions().is_empty(),
        "composed complex has no contradictions"
    );

    let proven = |query: &str, tier: Tier| match knowledge.answer(&atom(query)) {
        Answer::Proven { tier: actual, .. } => assert_eq!(actual, tier, "{query}"),
        other => panic!("{query} expected {tier:?}, got {other:?}"),
    };
    let unknown = |query: &str| match knowledge.answer(&atom(query)) {
        Answer::Unknown { .. } => {}
        other => panic!("{query} expected Unknown, got {other:?}"),
    };

    // A claim held in a scope still projects in that scope.
    proven(
        "scoped_claim(a_outer_inner, c_outer_stages_separate, s_outer)",
        Tier::Inferred,
    );
    proven(
        "scoped_claim(a_paths, c_five_paths, s_dzogchen)",
        Tier::Inferred,
    );
    proven(
        "scoped_claim(reconstruction, c_metric_not_scene, s_definitive)",
        Tier::Inferred,
    );
    proven("supported_claim(a_paths, c_five_paths)", Tier::Inferred);

    // Scope is a relation on the claim, not a property of the argument.
    // An argument that ranges over two scopes must not project every claim
    // into both.
    unknown("scoped_claim(a_outer_inner, c_outer_stages_separate, s_inner)");
    unknown("scoped_claim(a_paths, c_five_paths, s_outer)");
    unknown("scoped_claim(reconstruction, c_metric_not_scene, s_provisional)");
    unknown("scoped_claim(a_inner, c_maha_gradual, s_outer)");
    unknown("supported_claim(a_paths, c_thregchod_essence)");
    unknown("holds(s_outer, c_five_paths)");

    println!(
        "composition: declared_facts={} facts={} observed={} inferred={} \
         raw_rules={} canonical_rules={} contradictions=0 scope_leaks=0 \
         orphaned_holds={orphaned} unscoped={unscoped}/{}",
        program.facts.len(),
        stats.facts,
        stats.observed,
        stats.inferred,
        stats.raw_rules,
        stats.rules,
        asserted.len()
    );
}
