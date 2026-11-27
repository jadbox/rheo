//! Hypothesis labels: branch assumptions are `Hypothesized`, their rule
//! consequences are `Hypothetical`, and `Predicted` is reserved for forecasts.

use rheo_reason::{
    Answer, BranchDelta, GroundAtom, Knowledge, Span, Tier, evaluate, parse_program,
};

const BASE: &str = r#"
    sort agent.
    pred p(agent).
    pred q(agent).
    pred h(agent).
    fact @src("p") p(a).
    rule @src("rq") h(?x) :- q(?x).
"#;

fn atom(pred: &str, arg: &str) -> GroundAtom {
    GroundAtom::new(pred, vec![arg.to_string()])
}

fn tier(knowledge: &Knowledge, query: &GroundAtom) -> Tier {
    match knowledge.answer(query) {
        Answer::Proven { tier, .. } => tier,
        other => panic!("{}: {other:?}", query.key()),
    }
}

#[test]
fn branch_assumption_and_consequence_are_labelled() {
    let base = evaluate(&parse_program(BASE).unwrap()).unwrap();
    let span = base.fresh_span("branch");
    let branch = base
        .branch(&BranchDelta::new().assume(atom("q", "a"), span))
        .unwrap();

    assert_eq!(tier(&branch, &atom("q", "a")), Tier::Hypothesized);
    assert_eq!(tier(&branch, &atom("h", "a")), Tier::Hypothetical);
    assert_eq!(branch.stats.predicted, 0);
    assert_eq!(branch.stats.hypothesized, 1);
    assert_eq!(branch.stats.hypothetical, 1);
    assert_eq!(branch.stats.inferred, 0);
}

#[test]
fn an_inferred_fact_keeps_its_tier_when_assumed() {
    let input = r#"
        sort agent.
        pred p(agent).
        pred h(agent).
        fact @src("p") p(a).
        rule @src("r") h(?x) :- p(?x).
    "#;
    let base = evaluate(&parse_program(input).unwrap()).unwrap();
    let span = base.fresh_span("branch");
    let branch = base
        .branch(&BranchDelta::new().assume(atom("h", "a"), span))
        .unwrap();
    assert_eq!(tier(&branch, &atom("h", "a")), Tier::Inferred);
    assert_eq!(branch.stats.hypothesized, 0);
    assert_eq!(branch.stats.hypothetical, 0);
    assert_eq!(branch.stats.inferred, 1);
}

#[test]
fn hypothesis_labels_round_trip_through_rheom() {
    let base = evaluate(&parse_program(BASE).unwrap()).unwrap();
    let span = Span::at("branch", base.fresh_span("branch").order);
    let branch = base
        .branch(&BranchDelta::new().assume(atom("q", "a"), span))
        .unwrap();
    let encoded = branch.to_rheom().unwrap();
    assert!(encoded.contains("hypothesized"));
    assert!(encoded.contains("hypothetical"));
    let decoded = Knowledge::from_rheom(&encoded).unwrap();
    assert_eq!(decoded.state_hash(), branch.state_hash());
    assert_eq!(decoded.proof_hash(), branch.proof_hash());
    assert_eq!(tier(&decoded, &atom("q", "a")), Tier::Hypothesized);
    assert_eq!(tier(&decoded, &atom("h", "a")), Tier::Hypothetical);
    assert_eq!(decoded.stats.hypothesized, 1);
    assert_eq!(decoded.stats.hypothetical, 1);
    assert_eq!(decoded.stats.predicted, 0);
}

#[test]
fn forecast_is_a_distinct_label() {
    assert_eq!(Tier::from_label("predicted"), Some(Tier::Predicted));
    assert_eq!(Tier::from_label("hypothesized"), Some(Tier::Hypothesized));
    assert_eq!(Tier::from_label("hypothetical"), Some(Tier::Hypothetical));
    assert_ne!(Tier::Predicted, Tier::Hypothesized);
    assert_ne!(Tier::Predicted, Tier::Hypothetical);
}
