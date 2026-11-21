use rheo_llm::{Answer, BranchDelta, GroundAtom, Tier, evaluate};

const BASE: &str = r#"
    sort agent.
    pred p(agent).
    pred q(agent).
    pred h(agent).
    fact @src("a") p(bob).
    rule @src("r-p") h(?x) :- p(?x).
    rule @src("r-q") h(?x) :- q(?x).
"#;

const BRANCH_REBUILD: &str = r#"
    sort agent.
    pred p(agent).
    pred q(agent).
    pred h(agent).
    assume @src("branch") q(bob).
    rule @src("r-p") h(?x) :- p(?x).
    rule @src("r-q") h(?x) :- q(?x).
"#;

const HTML5_A: &str = include_str!("gold/html5-a.rhl");

const RETRACT_REBUILD: &str = r#"
    sort agent.
    pred p(agent).
    pred q(agent).
    pred h(agent).
    rule @src("r-p") h(?x) :- p(?x).
    rule @src("r-q") h(?x) :- q(?x).
"#;

fn atom(pred: &str, arg: &str) -> GroundAtom {
    GroundAtom::new(pred, vec![arg.to_string()])
}

fn tier(knowledge: &rheo_llm::Knowledge, query: &GroundAtom) -> Tier {
    match knowledge.answer(query) {
        Answer::Proven { tier, .. } => tier,
        other => panic!("expected `{}` to be proven, got {other:?}", query.key()),
    }
}

#[test]
fn branch_matches_rebuild_and_leaves_the_base_alone() {
    let base = evaluate(&rheo_llm::parse_program(BASE).unwrap()).unwrap();
    let base_hash = base.state_hash();
    let branch_span = base.fresh_span("branch");
    let branch = base
        .branch(
            &BranchDelta::new()
                .assume(atom("q", "bob"), branch_span)
                .retract(atom("p", "bob")),
        )
        .unwrap();
    let rebuilt = evaluate(&rheo_llm::parse_program(BRANCH_REBUILD).unwrap()).unwrap();

    assert_eq!(base.state_hash(), base_hash);
    assert_eq!(tier(&base, &atom("p", "bob")), Tier::Observed);
    assert_eq!(tier(&base, &atom("h", "bob")), Tier::Inferred);

    assert_eq!(branch.state_hash(), rebuilt.state_hash());
    assert_eq!(branch.pointwise_hash(), rebuilt.pointwise_hash());
    assert_eq!(branch.stats.observed, 0);
    assert_eq!(branch.stats.inferred, 0);
    assert_eq!(branch.stats.predicted, 2);
    assert_eq!(tier(&branch, &atom("q", "bob")), Tier::Predicted);
    assert_eq!(tier(&branch, &atom("h", "bob")), Tier::Predicted);
    assert!(matches!(
        branch.answer(&atom("p", "bob")),
        Answer::Unknown { .. }
    ));
}

#[test]
fn branch_assumption_cannot_downgrade_observed() {
    let base = evaluate(&rheo_llm::parse_program(BASE).unwrap()).unwrap();
    let base_hash = base.state_hash();
    let branch_span = base.fresh_span("branch");
    let branch = base
        .branch(&BranchDelta::new().assume(atom("p", "bob"), branch_span))
        .unwrap();

    assert_eq!(base.state_hash(), base_hash);
    assert_eq!(tier(&branch, &atom("p", "bob")), Tier::Observed);
    assert_eq!(tier(&branch, &atom("h", "bob")), Tier::Inferred);
    assert_eq!(branch.stats.predicted, 0);
}

#[test]
fn html5_anchor_cannot_contain_itself() {
    let base = evaluate(&rheo_llm::parse_program(HTML5_A).unwrap()).unwrap();
    let base_hash = base.state_hash();
    let contains = GroundAtom::new("contains", vec!["a".to_string(), "a".to_string()]);
    let violation = GroundAtom::new("violates", vec!["a".to_string(), "a".to_string()]);
    assert!(matches!(base.answer(&violation), Answer::Unknown { .. }));

    let branch_span = base.fresh_span("branch");
    let branch = base
        .branch(&BranchDelta::new().assume(contains, branch_span))
        .unwrap();
    let rebuild_input = format!("{HTML5_A}\nassume @src(\"branch\") contains(a, a).\n");
    let rebuilt = evaluate(&rheo_llm::parse_program(&rebuild_input).unwrap()).unwrap();

    assert_eq!(base.state_hash(), base_hash);
    assert_eq!(branch.state_hash(), rebuilt.state_hash());
    assert_eq!(branch.pointwise_hash(), rebuilt.pointwise_hash());
    assert_eq!(tier(&branch, &violation), Tier::Predicted);
    assert_eq!(
        tier(&branch, &atom("interactive_element", "a")),
        Tier::Inferred
    );
    assert!(matches!(base.answer(&violation), Answer::Unknown { .. }));
}

#[test]
fn branch_retraction_matches_rebuild() {
    let base = evaluate(&rheo_llm::parse_program(BASE).unwrap()).unwrap();
    let base_hash = base.state_hash();
    let branch = base
        .branch(&BranchDelta::new().retract(atom("p", "bob")))
        .unwrap();
    let rebuilt = evaluate(&rheo_llm::parse_program(RETRACT_REBUILD).unwrap()).unwrap();

    assert_eq!(base.state_hash(), base_hash);
    assert_eq!(branch.state_hash(), rebuilt.state_hash());
    assert!(matches!(
        branch.answer(&atom("p", "bob")),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        branch.answer(&atom("h", "bob")),
        Answer::Unknown { .. }
    ));
}
