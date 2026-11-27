//! Stratified negation-as-failure in rule bodies.
//!
//! A negative literal holds only when its positive atom has no support in the
//! completed lower stratum. Negative dependency cycles are rejected. The same
//! rules drive evaluation, retraction, branches, and `.rheom` verification.

use rheo_reason::rheom::verify_certificate;
use rheo_reason::{Answer, BranchDelta, GroundAtom, Knowledge, Tier, evaluate, parse_program};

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

const CYCLE: &str = include_str!("gold/naf-cycle.rhl");

const CLOSED_WITHOUT_BLOCKED: &str = r#"
    sort agent.
    pred blocked(agent).
    pred user(agent).
    pred allowed(agent).
    closed blocked/1.
    fact @src("u") user(alice).
    fact @src("u") user(bob).
    rule @src("r") allowed(?x) :- user(?x), !blocked(?x).
"#;

fn atom(pred: &str, args: &[&str]) -> GroundAtom {
    GroundAtom::new(pred, args.iter().map(|arg| arg.to_string()).collect())
}

#[test]
fn stratified_negation_fails_closed() {
    let knowledge = evaluate(&parse_program(CLOSED).unwrap()).unwrap();
    assert!(matches!(
        knowledge.answer(&atom("allowed", &["alice"])),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer(&atom("allowed", &["bob"])),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("blocked", &["bob"])),
        Answer::Proven {
            tier: Tier::Observed,
            ..
        }
    ));
    let proof = match knowledge.answer(&atom("allowed", &["alice"])) {
        Answer::Proven { root, .. } => knowledge.proofs.render(root),
        other => panic!("expected proof, got {other:?}"),
    };
    assert!(proof.contains("user(alice)"));
    assert!(!proof.contains("blocked(bob)"));
}

#[test]
fn negative_dependency_cycles_are_rejected() {
    let error = evaluate(&parse_program(CYCLE).unwrap()).unwrap_err();
    assert!(
        error.to_string().contains("negative dependency cycle"),
        "{error}"
    );

    let self_cycle = r#"
        sort agent.
        pred q(agent).
        pred p(agent).
        closed p/1.
        fact @src("q") q(a).
        rule @src("rp") p(?x) :- q(?x), !p(?x).
    "#;
    let error = evaluate(&parse_program(self_cycle).unwrap()).unwrap_err();
    assert!(
        error.to_string().contains("negative dependency cycle"),
        "{error}"
    );
}

#[test]
fn negative_variables_must_be_bound_by_a_positive_literal() {
    let unbound = r#"
        sort agent.
        pred q(agent).
        pred r(agent).
        pred p(agent).
        closed r/1.
        fact @src("q") q(a).
        rule @src("rp") p(?x) :- q(?x), !r(?y).
    "#;
    let error = parse_program(unbound).unwrap_err();
    assert!(
        error.to_string().contains("negative body variable"),
        "{error}"
    );

    let no_positive = r#"
        sort agent.
        pred r(agent).
        pred p(agent).
        closed r/1.
        rule @src("rp") p(?x) :- !r(?x).
    "#;
    let error = parse_program(no_positive).unwrap_err();
    assert!(
        error.to_string().contains("at least one positive literal"),
        "{error}"
    );
}

#[test]
fn negation_waits_for_the_completed_lower_stratum() {
    let input = r#"
        sort agent.
        pred seed(agent).
        pred flag(agent).
        pred p(agent).
        pred q(agent).
        closed p/1.
        fact @src("s1") seed(a).
        fact @src("s2") seed(b).
        fact @src("f") flag(a).
        rule @src("p") p(?x) :- seed(?x), flag(?x).
        rule @src("q") q(?x) :- seed(?x), !p(?x).
    "#;
    let knowledge = evaluate(&parse_program(input).unwrap()).unwrap();
    assert!(matches!(
        knowledge.answer(&atom("p", &["a"])),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("q", &["a"])),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        knowledge.answer(&atom("q", &["b"])),
        Answer::Proven { .. }
    ));
}

#[test]
fn negation_survives_retraction_branching_and_the_certificate() {
    let mut knowledge = evaluate(&parse_program(CLOSED).unwrap()).unwrap();
    assert!(matches!(
        knowledge.answer(&atom("allowed", &["bob"])),
        Answer::Unknown { .. }
    ));

    let retraction = knowledge.retract_span("b").unwrap();
    assert_eq!(retraction.retracted, 1);
    assert!(matches!(
        knowledge.answer(&atom("allowed", &["bob"])),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    let rebuilt = evaluate(&parse_program(CLOSED_WITHOUT_BLOCKED).unwrap()).unwrap();
    assert_eq!(knowledge.state_hash(), rebuilt.state_hash());
    assert_eq!(knowledge.pointwise_hash(), rebuilt.pointwise_hash());
    assert_eq!(knowledge.proof_hash(), rebuilt.proof_hash());

    let base = evaluate(&parse_program(CLOSED).unwrap()).unwrap();
    let branch = base
        .branch(&BranchDelta::new().retract(atom("blocked", &["bob"])))
        .unwrap();
    assert!(matches!(
        branch.answer(&atom("allowed", &["bob"])),
        Answer::Proven { .. }
    ));
    assert!(matches!(
        base.answer(&atom("allowed", &["bob"])),
        Answer::Unknown { .. }
    ));

    let encoded = knowledge.to_rheom().unwrap();
    let decoded = Knowledge::from_rheom(&encoded).unwrap();
    verify_certificate(&decoded).unwrap();
    assert_eq!(decoded.state_hash(), knowledge.state_hash());
    assert_eq!(decoded.pointwise_hash(), knowledge.pointwise_hash());
    assert_eq!(decoded.proof_hash(), knowledge.proof_hash());
}

#[test]
fn negative_variable_bound_only_in_a_positive_body_round_trips() {
    let input = r#"
        sort agent.
        pred q(agent, agent).
        pred r(agent, agent).
        pred p(agent).
        closed r/2.
        fact @src("q") q(a, b).
        rule @src("rp") p(?x) :- q(?x, ?y), !r(?x, ?y).
    "#;
    let knowledge = evaluate(&parse_program(input).unwrap()).unwrap();
    assert!(matches!(
        knowledge.answer(&atom("p", &["a"])),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    let encoded = knowledge.to_rheom().unwrap();
    let decoded = Knowledge::from_rheom(&encoded).unwrap();
    verify_certificate(&decoded).unwrap();
    assert_eq!(decoded.proof_hash(), knowledge.proof_hash());
}
