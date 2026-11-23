use rheo_reason::{Answer, GroundAtom, evaluate, parse_program};
use std::process::Command;

const BASE: &str = r#"
    sort agent.
    pred p(agent).
    fact @src("a") p(bob).
"#;

const ALIASED: &str = r#"
    sort agent.
    pred p(agent).
    fact @src("a") p(robert).
    alias @src("x") bob robert.
"#;

const DIRECT: &str = r#"
    sort agent.
    pred p(agent).
    fact @src("a") p(bob).
"#;

fn query(name: &str) -> GroundAtom {
    GroundAtom::new("p", vec![name.to_string()])
}

#[test]
fn alias_merges_terms_and_matches_the_direct_program() {
    let aliased = evaluate(&parse_program(ALIASED).unwrap()).unwrap();
    let direct = evaluate(&parse_program(DIRECT).unwrap()).unwrap();
    assert_eq!(aliased.state_hash(), direct.state_hash());

    assert!(matches!(
        aliased.answer(&query("bob")),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        aliased.answer(&query("robert")),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        aliased.answer(&query("alice")),
        Answer::Unknown { .. }
    ));
}

#[test]
fn self_alias_is_identity() {
    let plain = evaluate(&parse_program(BASE).unwrap()).unwrap();
    let self_aliased =
        evaluate(&parse_program(&format!("{BASE}\nalias @src(\"x\") bob bob.")).unwrap()).unwrap();
    assert_eq!(plain.state_hash(), self_aliased.state_hash());
    assert_eq!(self_aliased.stats.merged_terms, 0);
}

#[test]
fn merge_order_does_not_change_the_state() {
    let left = r#"
        sort agent.
        pred p(agent).
        fact @src("a") p(a).
        fact @src("b") p(b).
        fact @src("c") p(c).
        alias @src("x") a b.
        alias @src("y") b c.
    "#;
    let right = r#"
        sort agent.
        pred p(agent).
        fact @src("a") p(a).
        fact @src("b") p(b).
        fact @src("c") p(c).
        alias @src("y") b c.
        alias @src("x") a b.
    "#;
    let left = evaluate(&parse_program(left).unwrap()).unwrap();
    let right = evaluate(&parse_program(right).unwrap()).unwrap();
    assert_eq!(left.state_hash(), right.state_hash());
    assert_eq!(left.stats.merged_terms, 2);
    for term in ["a", "b", "c"] {
        assert!(matches!(left.answer(&query(term)), Answer::Proven { .. }));
    }
    assert_eq!(left.stats.observed_atoms, 1);
}

#[test]
fn rule_constants_are_substituted() {
    let input = r#"
        sort agent.
        pred p(agent).
        pred q(agent).
        fact @src("a") p(robert).
        alias @src("x") bob robert.
        rule @src("r") q(robert) :- p(robert).
    "#;
    let knowledge = evaluate(&parse_program(input).unwrap()).unwrap();
    assert!(matches!(
        knowledge.answer(&GroundAtom::new("q", vec!["bob".to_string()])),
        Answer::Proven { .. }
    ));
}

#[test]
fn audit_prints_alias_provenance() {
    let path = std::env::temp_dir().join(format!(
        "rheo-llm-alias-{}-{}.rhl",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::write(&path, ALIASED).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-llm"))
        .arg("audit")
        .arg(&path)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("aliases: 1 (merged terms 1)"));
    assert!(stdout.contains("alias: bob ~ robert  [@src(\"x\")]"));
    let _ = std::fs::remove_file(path);
}

const CROSS_SORT: &str = include_str!("../../../tests/gold/alias-cross-sort.rhl");
const SAME_SORT: &str = include_str!("../../../tests/gold/alias-same-sort.rhl");

#[test]
fn alias_sorts_are_rejected_and_same_sort_aliases_merge() {
    let error = parse_program(CROSS_SORT).unwrap_err();
    let text = error.to_string();
    assert!(text.contains("crosses sorts"), "{text}");
    assert!(text.contains("a ~ b"), "{text}");

    let program = parse_program(SAME_SORT).unwrap();
    assert_eq!(program.aliases.len(), 1);
    let knowledge = evaluate(&program).unwrap();
    assert_eq!(knowledge.stats.merged_terms, 1);
    for name in ["a", "c"] {
        let query = GroundAtom::new("element", vec![name.to_string()]);
        assert!(matches!(knowledge.answer(&query), Answer::Proven { .. }));
    }
}
