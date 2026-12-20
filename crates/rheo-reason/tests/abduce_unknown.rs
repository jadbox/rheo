//! S2.4: an unknown query derives its candidate premises from the rule that
//! could prove it, without a caller-supplied list.

use rheo_reason::abduction::{
    AbductiveProbe, AbductiveProbes, Action, ProbeKind, classify,
};
use rheo_reason::field::Field;
use rheo_reason::field_views::FieldProjection;
use rheo_reason::{Abduction, Answer, GroundAtom, Tier, evaluate, first_order, parse_program, propositional};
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

#[test]
fn an_unknown_query_probe_projects_into_the_field_without_promotion() {
    let knowledge = evaluate(&parse_program(BASE).expect("program")).expect("evaluate");
    let mut field = Field::new();
    let probe = knowledge
        .abduce_probe_into_field(&atom("h", "a"), 2, &mut field)
        .expect("inquiry")
        .expect("a probe");
    assert_eq!(probe.kind, ProbeKind::Lookup);
    assert_eq!(probe.tier, Tier::Hypothetical);
    assert!(probe.missing.iter().any(|item| item == "q(a)"), "{probe:?}");
    assert!(probe.missing.iter().any(|item| item == "r(a)"), "{probe:?}");
    assert_eq!(
        AbductiveProbe::from_field(&Field::replay(field.events())).expect("probe replay"),
        probe
    );
    assert!(
        field
            .cells()
            .all(|(_, cell)| !cell.contact && cell.tier == Tier::Hypothetical),
        "probe cells are hypothetical distinctions, not facts"
    );
    let key = field.cells().next().map(|(key, _)| key.clone()).expect("probe cell");
    let mut retracted = field;
    assert!(retracted.retract(&key, "probe withdrawn"));
    assert!(AbductiveProbe::from_field(&retracted).is_err());

    let source = "pred assoc(entity).\npred associative(entity).\nrule @src(\"t\") assoc(?op) :- associative(?op).";
    let knowledge = evaluate(&parse_program(source).expect("program")).expect("evaluate");
    let mut algebra = Field::new();
    let probe = knowledge
        .abduce_probe_into_field(&atom("assoc", "add"), 2, &mut algebra)
        .expect("inquiry")
        .expect("probe");
    assert_eq!(probe.kind, ProbeKind::Probe);
    assert_eq!(probe.property.as_deref(), Some("associative"));
    assert_eq!(
        AbductiveProbe::from_field(&Field::replay(algebra.events())).expect("probe replay"),
        probe
    );
}

#[test]
fn unknown_reader_outcomes_carry_hypothetical_field_probes() {
    let outcome = first_order::evaluate_document(
        "All rabbits are cute.\nSome turtles exist.\nRock is still.\n",
        "Rock is a turtle.",
    )
    .expect("open query");
    assert!(!outcome.missing_links.is_empty());
    assert!(!outcome.probes.is_empty(), "{outcome:?}");
    assert!(
        outcome
            .probes
            .probes
            .iter()
            .all(|probe| probe.tier == Tier::Hypothetical),
        "{outcome:?}"
    );
    assert!(outcome.proof_witness.verify(&outcome.field));
    assert!(
        outcome
            .field
            .cells()
            .any(|(_, cell)| cell.path.first().map(String::as_str) == Some("abduction")),
        "first-order probe cells are in the same field movement"
    );
    let mut projected = Field::new();
    outcome.probes.project_into(&mut projected);
    let replayed = AbductiveProbes::from_field(&Field::replay(projected.events()))
        .expect("probe aggregate replay");
    assert_eq!(replayed, outcome.probes);
    let gap = projected
        .cells()
        .find(|(_, cell)| cell.path.len() >= 4 && cell.path[3] == "gap")
        .map(|(key, _)| key.clone())
        .expect("probe gap cell");
    let mut retracted = projected;
    assert!(retracted.retract(&gap, "gap withdrawn"));
    assert!(AbductiveProbes::from_field(&retracted).is_err());

    let propositional = propositional::evaluate_document("It is raining.", "The lamp is on.")
        .expect("open propositional");
    assert_eq!(propositional.truth, propositional::Truth::Uncertain);
    assert_eq!(propositional.probes.len(), 1);
    assert_eq!(propositional.probes[0].kind, ProbeKind::Question);
    assert_eq!(propositional.probes[0].tier, Tier::Hypothetical);
}
