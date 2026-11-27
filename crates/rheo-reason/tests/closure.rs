//! Explicit closure: NAF requires `closed predicate/arity.`; strong negative
//! facts do not.

use rheo_reason::rheom::{parse_rheom, verify_certificate};
use rheo_reason::{Answer, Knowledge, Tier, evaluate, parse_program};

const CLOSED: &str = r#"
    sort agent.
    pred blocked(agent).
    pred user(agent).
    pred allowed(agent).
    closed blocked/1.
    fact @src("b") blocked(bob).
    fact @src("u") user(alice).
    fact @src("u") user(bob).
    rule @src("r") allowed(?x) :- user(?x), !blocked(?x).
"#;

fn atom(pred: &str, arg: &str) -> rheo_reason::GroundAtom {
    rheo_reason::GroundAtom::new(pred, vec![arg.to_string()])
}

#[test]
fn closed_naf_is_inferred_and_open_absence_is_unknown() {
    let knowledge = evaluate(&parse_program(CLOSED).unwrap()).unwrap();
    assert!(matches!(
        knowledge.answer(&atom("allowed", "alice")),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer(&atom("allowed", "bob")),
        Answer::Unknown { .. }
    ));
}

#[test]
fn naf_without_closed_is_refused_at_the_rule_line() {
    let input = r#"
        sort agent.
        pred blocked(agent).
        pred user(agent).
        pred allowed(agent).
        fact @src("u") user(alice).
        rule @src("r") allowed(?x) :- user(?x), !blocked(?x).
    "#;
    let error = parse_program(input).unwrap_err();
    assert_eq!(error.line, 7);
    assert!(
        error.message.contains("requires `closed blocked/1.`"),
        "{error}"
    );
}

#[test]
fn strong_negative_facts_do_not_require_closure() {
    let input = r#"
        sort agent.
        pred p(agent).
        fact @src("neg") !p(a).
    "#;
    let knowledge = evaluate(&parse_program(input).unwrap()).unwrap();
    assert!(matches!(
        knowledge.answer(&atom("p", "a")),
        Answer::Unknown { .. }
    ));
    let negative = atom("p", "a").negated();
    assert!(matches!(
        knowledge.answer(&negative),
        Answer::Proven {
            tier: Tier::Observed,
            ..
        }
    ));
}

#[test]
fn certificate_requires_the_closure_declaration() {
    let knowledge = evaluate(&parse_program(CLOSED).unwrap()).unwrap();
    let encoded = knowledge.to_rheom().unwrap();
    assert!(encoded.contains("closures 1"));
    assert!(encoded.contains("closed blocked/1"));

    let tampered = encoded
        .replace("closures 1", "closures 0")
        .replace("closed blocked/1\n", "");
    let parsed = parse_rheom(&tampered).unwrap();
    let error = verify_certificate(&parsed.knowledge).unwrap_err();
    assert!(error.contains("has no closed declaration"), "{error}");

    let decoded = Knowledge::from_rheom(&encoded).unwrap();
    verify_certificate(&decoded).unwrap();
}
