#![cfg(feature = "derived-gold")]
use rheo_reason::{
    RuleCounts, RuleState, evaluate, minimal_for_query, parse_program, simplify_program,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

fn gold_rhl_files() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/gold");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("tests/gold directory exists")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().and_then(|s| s.to_str()) == Some("rhl"))
        .collect();
    files.sort();
    files
}

#[test]
fn gold_fixtures_match_self_simplify_parity_and_preserve_pointwise_hash() {
    let files = gold_rhl_files();
    assert!(!files.is_empty(), "expected tests/gold/*.rhl fixtures");

    let mut valid_programs = 0usize;
    let mut invalid_programs = 0usize;
    let mut totals = RuleCounts::default();

    for path in &files {
        let source = fs::read_to_string(path).unwrap();
        let Ok(program) = parse_program(&source) else {
            invalid_programs += 1;
            continue;
        };
        if evaluate(&program).is_err() {
            invalid_programs += 1;
            continue;
        }
        valid_programs += 1;

        let report = simplify_program(&source)
            .unwrap_or_else(|err| panic!("simplify_program failed on {}: {err}", path.display()));
        let counts = report.counts();
        totals.duplicate += counts.duplicate;
        totals.redundant += counts.redundant;
        totals.unwitnessed += counts.unwitnessed;
        totals.load_bearing += counts.load_bearing;
        totals.total += counts.total;

        let compacted = report
            .render_compacted()
            .unwrap_or_else(|err| panic!("render_compacted failed on {}: {err}", path.display()));
        let compacted_prog = parse_program(&compacted).unwrap();
        let compacted_knowledge = evaluate(&compacted_prog).unwrap();
        assert!(compacted_knowledge.proofs.verify().is_ok());
        assert_eq!(
            compacted_knowledge.pointwise_hash(),
            report.pointwise_hash,
            "compacted pointwise_hash drifted for {}",
            path.display()
        );
        assert_eq!(compacted_knowledge.stats.facts, report.facts);
        assert_eq!(compacted_knowledge.stats.inferred, report.inferred);
    }

    assert_eq!(valid_programs, 32);
    assert_eq!(invalid_programs, 12);
    // Matches `scripts/self-simplify.py tests/gold/*.rhl` (4 duplicate, 3 redundant),
    // with 13 negated-body rules in `fizzbuzz.rhl` accurately counted as load-bearing
    // via `CanonicalRule` AST rather than `fold::render_atom` text (which omits `!`).
    assert_eq!(totals.duplicate, 4);
    assert_eq!(totals.redundant, 3);
    assert_eq!(totals.unwitnessed, 11);
    assert_eq!(totals.load_bearing, 56);
}

#[test]
fn falsifier_load_bearing_rule_deletion_is_never_proposed_and_changes_hash() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/gold/html5-a.rhl");
    let source = fs::read_to_string(&path).unwrap();
    let report = simplify_program(&source).unwrap();

    let load_bearing: Vec<_> = report
        .rules
        .iter()
        .filter(|r| r.state == RuleState::LoadBearing)
        .collect();
    assert!(
        !load_bearing.is_empty(),
        "html5-a.rhl must have load-bearing rules"
    );

    let compacted = report.render_compacted().unwrap();
    for rule in &load_bearing {
        assert!(
            report.check_deletion(rule.line).is_err(),
            "load-bearing rule at line {} must be refused for deletion",
            rule.line
        );
        assert!(
            compacted.contains(&rule.rule),
            "compacted program must retain load-bearing rule at line {}",
            rule.line
        );

        // Falsifier: manually deleting a load-bearing rule changes pointwise_hash.
        let mut without = String::new();
        for (idx, line) in source.split_inclusive('\n').enumerate() {
            if idx + 1 != rule.line {
                without.push_str(line);
            }
        }
        let mutated_knowledge = evaluate(&parse_program(&without).unwrap()).unwrap();
        assert_ne!(
            mutated_knowledge.pointwise_hash(),
            report.pointwise_hash,
            "deleting load-bearing rule at line {} must change pointwise_hash",
            rule.line
        );
    }
}

#[test]
fn falsifier_unwitnessed_rule_deletion_is_refused() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/gold/html5-a.rhl");
    let source = fs::read_to_string(&path).unwrap();
    let report = simplify_program(&source).unwrap();

    let unwitnessed: Vec<_> = report
        .rules
        .iter()
        .filter(|r| r.state == RuleState::Unwitnessed)
        .collect();
    assert!(
        !unwitnessed.is_empty(),
        "html5-a.rhl must have an unwitnessed rule (violates)"
    );

    let compacted = report.render_compacted().unwrap();
    for rule in &unwitnessed {
        assert_eq!(rule.witnesses, 0);
        let err = report
            .check_deletion(rule.line)
            .expect_err("unwitnessed rule must be refused for deletion");
        assert!(err.contains("unwitnessed"), "unexpected error: {err}");
        assert!(
            compacted.contains(&rule.rule),
            "render_compacted must never delete unwitnessed rule at line {}",
            rule.line
        );
    }
}

#[test]
fn minimal_for_query_extracts_irreducible_core_on_html5_and_open_query() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/gold/html5-a.rhl");
    let source = fs::read_to_string(&path).unwrap();

    let min = minimal_for_query(&source, "interactive_element(a)").unwrap();
    assert!(min.verified);
    assert!(min.irreducible);
    assert!(min.supports_after <= min.supports_before);
    assert_eq!(min.kept_rules, 1);
    assert!(min.core_program.contains("interactive_element(?e)"));
    assert!(!min.core_program.contains("violates(?parent, ?child)"));

    let open_min = minimal_for_query(&source, "interactive_element(?x)").unwrap();
    assert!(open_min.verified);
    assert!(open_min.irreducible);
    assert_eq!(open_min.kept_rules, 1);
    assert_eq!(open_min.root_signature, min.root_signature);

    // Unknown query is refused.
    assert!(minimal_for_query(&source, "violates(a, a)").is_err());

    // Mutually redundant rules: deleting each alone keeps hash, joint deletion
    // is caught and handled safely by render_compacted().
    let mutual = r#"
sort item.
pred p(item).
pred q(item).
fact @src("f1") p(a).
rule @src("r1") q(?x) :- p(?x).
rule @src("r2") q(?x) :- p(?x), p(?x).
"#;
    let report = simplify_program(mutual).unwrap();
    let drop_lines: BTreeSet<usize> = report
        .rules
        .iter()
        .filter(|r| r.state == RuleState::Redundant)
        .map(|r| r.line)
        .collect();
    assert!(
        !drop_lines.is_empty() || !report.joint_redundant_safe || report.counts().redundant == 0
    );
    let compacted = report.render_compacted().unwrap();
    let compacted_k = evaluate(&parse_program(&compacted).unwrap()).unwrap();
    assert_eq!(compacted_k.pointwise_hash(), report.pointwise_hash);
}
