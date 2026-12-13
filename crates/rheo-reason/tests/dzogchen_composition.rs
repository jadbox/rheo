//! Composition gate: the argument seed and the Dzogchen slices form one complex.
//!
//! Each fixture is authored with the local argument constant `a`. Composition
//! gives every slice its own argument id, merges sorts, predicates, facts, and
//! rules, then checks two laws:
//!
//! 1. the union closes without contradictions;
//! 2. a claim is projected into a scope only when `holds(scope, claim)` is a
//!    fact, never merely because the argument ranges over the scope.
#![cfg(feature = "derived-gold")]

mod common;

use common::gold::atom;
use rheo_reason::syntax::Term;
use rheo_reason::{Answer, Tier, evaluate, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Debug)]
struct ScopeRow {
    slice: String,
    claim: String,
    class: String,
    scope: String,
}

fn load_scope_coverage(root: &Path) -> Vec<ScopeRow> {
    let text = std::fs::read_to_string(root.join("tests/gold/scope-coverage.tsv"))
        .expect("scope-coverage manifest reads");
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 6, "bad scope-coverage row: {line}");
            ScopeRow {
                slice: fields[0].to_string(),
                claim: fields[1].to_string(),
                class: fields[3].to_string(),
                scope: fields[4].to_string(),
            }
        })
        .collect()
}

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

/// The orphaned-holds join: every held (scope, claim) is licensed by a
/// (argument, scope) in `scopes` when some argument asserts the claim.
fn count_orphaned_holds(
    holds: &BTreeSet<(String, String)>,
    asserts: &BTreeSet<(String, String)>,
    scopes: &BTreeSet<(String, String)>,
) -> usize {
    let mut index: std::collections::HashMap<&str, Vec<&str>> = std::collections::HashMap::new();
    for (argument, asserted_claim) in asserts {
        index.entry(asserted_claim.as_str()).or_default().push(argument.as_str());
    }
    let mut orphaned = 0;
    for (scope, claim) in holds {
        if let Some(arguments) = index.get(claim.as_str()) {
            for argument in arguments {
                let argument = argument.to_string();
                if !scopes.contains(&(argument.clone(), scope.clone())) {
                    orphaned += 1;
                }
            }
        }
    }

    orphaned
}

#[test]
fn dzogchen_slices_compose_without_scope_leaks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let program = parse_program(&compose(root)).expect("composed program parses");
    assert_eq!(program.facts.len(), 300, "composed fact records");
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
    let unscoped_claims: BTreeSet<String> = asserted.difference(&held).cloned().collect();
    let unscoped = unscoped_claims.len();
    assert_eq!(asserted.len(), 80, "asserted-claim ledger");
    assert_eq!(
        unscoped, 2,
        "the only unscoped claims are the two framing claims"
    );

    // Zero orphaned holds: a held claim is projected by the argument that
    // asserts it, because that argument declares the scope it ranges over.
    let orphaned = count_orphaned_holds(&holds, &asserts, &scopes);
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

    let rows = load_scope_coverage(root);
    assert_eq!(rows.len(), 41, "scope-coverage classification size");
    let framing_claims: BTreeSet<String> = rows
        .iter()
        .filter(|row| row.class == "framing")
        .map(|row| row.claim.clone())
        .collect();
    assert_eq!(
        framing_claims, unscoped_claims,
        "framing claims are exactly the unscoped claims"
    );
    let mut counts: BTreeMap<&str, (usize, usize, usize)> = BTreeMap::new();
    for row in &rows {
        assert!(
            asserted.contains(&row.claim),
            "classified claim is asserted"
        );
        let entry = counts.entry(row.slice.as_str()).or_default();
        let argument = format!("a_{}", row.slice);
        match row.class.as_str() {
            "framing" => {
                assert_eq!(row.scope, "-", "framing row has no scope");
                assert!(
                    !held.contains(&row.claim),
                    "framing claim has no holds fact"
                );
                assert!(
                    !projected.contains(&row.claim),
                    "framing claim is not projected"
                );
                entry.0 += 1;
            }
            "scoped" => {
                assert!(held.contains(&row.claim), "scoped claim has a holds fact");
                assert!(projected.contains(&row.claim), "scoped claim is projected");
                assert!(
                    scopes.contains(&(argument, row.scope.clone())),
                    "{}: intended scope {} is not declared",
                    row.claim,
                    row.scope
                );
                assert!(
                    holds.contains(&(row.scope.clone(), row.claim.clone())),
                    "{}: holds({}, {}) exists",
                    row.claim,
                    row.scope,
                    row.claim
                );
                entry.1 += 1;
            }
            "missing" => {
                assert!(
                    !held.contains(&row.claim),
                    "missing claim has no holds fact"
                );
                entry.2 += 1;
            }
            other => panic!("unknown scope class `{other}` for {}", row.claim),
        }
    }
    for (slice, expected) in [
        ("argument", (2, 0, 0)),
        ("intro", (0, 7, 0)),
        ("continuum", (0, 8, 0)),
        ("outer_inner", (0, 4, 0)),
        ("inner", (0, 6, 0)),
        ("mengagde", (0, 6, 0)),
        ("paths", (0, 8, 0)),
    ] {
        assert_eq!(
            counts.get(slice).copied().unwrap_or((0, 0, 0)),
            expected,
            "{slice} framing/scoped/missing partition"
        );
    }
    let framing = rows.iter().filter(|row| row.class == "framing").count();
    let scoped = rows.iter().filter(|row| row.class == "scoped").count();
    let missing = rows.iter().filter(|row| row.class == "missing").count();
    assert_eq!((framing, scoped, missing), (2, 39, 0));
    assert_eq!(unscoped, framing, "unscoped claims are the framing claims");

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
         orphaned_holds={orphaned} unscoped={unscoped}/{} \
         framing={framing} scoped={scoped} missing={missing}",
        program.facts.len(),
        stats.facts,
        stats.observed,
        stats.inferred,
        stats.raw_rules,
        stats.rules,
        asserted.len()
    );
}
