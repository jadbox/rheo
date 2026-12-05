//! S2.4: an unknown query derives its candidate premises from the rule that
//! could prove it, without a caller-supplied list.

use rheo_reason::abduction::{Action, classify};
use rheo_reason::{Abduction, Answer, GroundAtom, Tier, evaluate, parse_program};
use std::time::Duration;

const BASE: &str = r#"
sort agent.
pred p(agent).
pred q(agent).
pred r(agent).
pred h(agent).
rule @src("r") h(?x) :- q(?x), r(?x).
"#;

fn atom(pred: &str, arg: &str) -> GroundAtom {
    GroundAtom::new(pred, vec![arg.to_string()])
}

#[test]
fn an_unknown_query_derives_its_premises_from_the_rule() {
    let knowledge = evaluate(&parse_program(BASE).expect("program")).expect("evaluate");
    let before = knowledge.state_hash();
    let query = atom("h", "a");
    assert!(matches!(knowledge.answer(&query), Answer::Unknown { .. }));

    let start = std::time::Instant::now();
    let result = knowledge.abduce_unknown(&query, 2).expect("inquiry");
    let elapsed = start.elapsed();
    match result {
        Abduction::Found {
            missing,
            consequence,
            ..
        } => {
            assert_eq!(missing, vec![atom("q", "a"), atom("r", "a")]);
            assert_eq!(consequence, Tier::Hypothetical);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(knowledge.state_hash(), before, "the base is immutable");
    assert!(
        matches!(knowledge.answer(&query), Answer::Unknown { .. }),
        "the assumption is never admitted"
    );
    assert!(elapsed < Duration::from_millis(5), "{elapsed:?}");
}

#[test]
fn a_ground_premise_is_a_lookup() {
    let knowledge = evaluate(&parse_program(BASE).expect("program")).expect("evaluate");
    let query = GroundAtom::new("h", vec!["a".to_string()]);
    let action = knowledge
        .abduce_action(&query, 2)
        .expect("inquiry")
        .expect("an action");
    assert_eq!(action.kind(), "lookup");
    match action {
        Action::Lookup { missing } => {
            assert_eq!(
                missing.iter().map(GroundAtom::key).collect::<Vec<_>>(),
                vec!["q(a)".to_string(), "r(a)".to_string()]
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_algebraic_obligation_is_a_probe() {
    let source = "pred assoc(entity).\npred associative(entity).\nrule @src(\"t\") assoc(?op) :- associative(?op).";
    let knowledge = evaluate(&parse_program(source).expect("program")).expect("evaluate");
    let query = GroundAtom::new("assoc", vec!["add".to_string()]);
    let action = knowledge
        .abduce_action(&query, 2)
        .expect("inquiry")
        .expect("an action");
    assert_eq!(
        action,
        Action::Probe {
            property: "associative".to_string()
        }
    );
}

#[test]
fn a_premise_with_a_variable_is_a_question() {
    let missing = vec![GroundAtom::new("calls", vec!["?f".to_string(), "g".to_string()])];
    assert_eq!(classify(&missing).kind(), "question");
}

#[test]
fn a_query_with_no_rule_is_not_derived() {
    let knowledge = evaluate(&parse_program(BASE).expect("program")).expect("evaluate");
    assert_eq!(
        knowledge
            .abduce_unknown(&atom("p", "a"), 2)
            .expect("inquiry"),
        Abduction::NoPremiseSet {
            tried: 0,
            depth: 2
        }
    );
}
