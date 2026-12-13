use rheo_reason::{Answer, BranchDelta, BranchView, GroundAtom, Tier, evaluate, parse_atom};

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

fn view_tier(view: &BranchView<'_>, query: &GroundAtom) -> Tier {
    match view.answer(query).expect("view answers") {
        Answer::Proven { tier, .. } => tier,
        other => panic!("expected `{}` to be proven, got {other:?}", query.key()),
    }
}

fn tier(knowledge: &rheo_reason::Knowledge, query: &GroundAtom) -> Tier {
    match knowledge.answer(query) {
        Answer::Proven { tier, .. } => tier,
        other => panic!("expected `{}` to be proven, got {other:?}", query.key()),
    }
}

#[test]
fn branch_matches_rebuild_and_leaves_the_base_alone() {
    let base = evaluate(&rheo_reason::parse_program(BASE).unwrap()).unwrap();
    let base_hash = base.state_hash();
    let branch_span = base.fresh_span("branch");
    let branch = base
        .branch(
            &BranchDelta::new()
                .assume(atom("q", "bob"), branch_span)
                .retract(atom("p", "bob")),
        )
        .unwrap();
    let rebuilt = evaluate(&rheo_reason::parse_program(BRANCH_REBUILD).unwrap()).unwrap();

    assert_eq!(base.state_hash(), base_hash);
    assert_eq!(tier(&base, &atom("p", "bob")), Tier::Observed);
    assert_eq!(tier(&base, &atom("h", "bob")), Tier::Inferred);

    assert_eq!(branch.state_hash(), rebuilt.state_hash());
    assert_eq!(branch.pointwise_hash(), rebuilt.pointwise_hash());
    assert_eq!(branch.stats.observed, 0);
    assert_eq!(branch.stats.inferred, 0);
    assert_eq!(branch.stats.predicted, 0);
    assert_eq!(branch.stats.hypothesized, 1);
    assert_eq!(branch.stats.hypothetical, 1);
    assert_eq!(tier(&branch, &atom("q", "bob")), Tier::Hypothesized);
    assert_eq!(tier(&branch, &atom("h", "bob")), Tier::Hypothetical);
    assert!(matches!(
        branch.answer(&atom("p", "bob")),
        Answer::Unknown { .. }
    ));
}

#[test]
fn branch_assumption_cannot_downgrade_observed() {
    let base = evaluate(&rheo_reason::parse_program(BASE).unwrap()).unwrap();
    let base_hash = base.state_hash();
    let branch_span = base.fresh_span("branch");
    let branch = base
        .branch(&BranchDelta::new().assume(atom("p", "bob"), branch_span))
        .unwrap();

    assert_eq!(base.state_hash(), base_hash);
    assert_eq!(tier(&branch, &atom("p", "bob")), Tier::Observed);
    assert_eq!(tier(&branch, &atom("h", "bob")), Tier::Inferred);
    assert_eq!(branch.stats.predicted, 0);
    assert_eq!(branch.stats.hypothesized, 0);
    assert_eq!(branch.stats.hypothetical, 0);
}

#[cfg(feature = "derived-gold")]
#[test]
fn html5_anchor_cannot_contain_itself() {
    let html5_a = include_str!("gold/html5-a.rhl");
    let base = evaluate(&rheo_reason::parse_program(html5_a).unwrap()).unwrap();
    let base_hash = base.state_hash();
    let contains = GroundAtom::new("contains", vec!["a".to_string(), "a".to_string()]);
    let violation = GroundAtom::new("violates", vec!["a".to_string(), "a".to_string()]);
    assert!(matches!(base.answer(&violation), Answer::Unknown { .. }));

    let branch_span = base.fresh_span("branch");
    let branch = base
        .branch(&BranchDelta::new().assume(contains, branch_span))
        .unwrap();
    let rebuild_input = format!("{html5_a}\nassume @src(\"branch\") contains(a, a).\n");
    let rebuilt = evaluate(&rheo_reason::parse_program(&rebuild_input).unwrap()).unwrap();

    assert_eq!(base.state_hash(), base_hash);
    assert_eq!(branch.state_hash(), rebuilt.state_hash());
    assert_eq!(branch.pointwise_hash(), rebuilt.pointwise_hash());
    assert_eq!(tier(&branch, &violation), Tier::Hypothetical);
    assert_eq!(
        tier(&branch, &atom("interactive_element", "a")),
        Tier::Inferred
    );
    assert!(matches!(base.answer(&violation), Answer::Unknown { .. }));
}

#[test]
fn branch_retraction_matches_rebuild() {
    let base = evaluate(&rheo_reason::parse_program(BASE).unwrap()).unwrap();
    let base_hash = base.state_hash();
    let branch = base
        .branch(&BranchDelta::new().retract(atom("p", "bob")))
        .unwrap();
    let rebuilt = evaluate(&rheo_reason::parse_program(RETRACT_REBUILD).unwrap()).unwrap();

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

#[test]
fn branch_view_defers_unaffected_queries_and_matches_the_snapshot() {
    let base = evaluate(&rheo_reason::parse_program(BASE).unwrap()).unwrap();
    let base_hash = base.state_hash();
    let delta = BranchDelta::new().assume(atom("q", "bob"), base.fresh_span("branch"));
    let view = BranchView::new(&base, delta.clone());

    assert!(!view.is_materialized());
    assert!(view.affected().contains("q"));
    assert!(view.affected().contains("h"));
    assert!(!view.affected().contains("p"));

    // `p` cannot depend on `q`, so this is a base answer with no allocation.
    assert_eq!(view_tier(&view, &atom("p", "bob")), Tier::Observed);
    let open = parse_atom("p(?x)").unwrap();
    assert_eq!(view.query(&open).unwrap().len(), 1);
    assert!(!view.is_materialized());

    // `q` and `h` are affected; the first such query materializes.
    assert_eq!(view_tier(&view, &atom("q", "bob")), Tier::Hypothesized);
    assert!(view.is_materialized());
    // `h` already has an inferred root from `p`; the hypothetical assumption adds
    // support but does not lower the tier.
    assert_eq!(view_tier(&view, &atom("h", "bob")), Tier::Inferred);

    let snapshot = base.branch(&delta).unwrap();
    assert_eq!(view.state_hash().unwrap(), snapshot.state_hash());
    assert_eq!(view.pointwise_hash().unwrap(), snapshot.pointwise_hash());
    assert_eq!(view.proof_hash().unwrap(), snapshot.proof_hash());
    assert_eq!(base.state_hash(), base_hash);
}

#[test]
fn branch_view_retraction_masks_and_matches_the_snapshot() {
    let base = evaluate(&rheo_reason::parse_program(BASE).unwrap()).unwrap();
    let delta = BranchDelta::new().retract(atom("p", "bob"));
    let view = BranchView::new(&base, delta.clone());

    assert!(view.affected().contains("p"));
    assert!(view.affected().contains("h"));
    // `q` is unaffected and absent from the base: Unknown without materializing.
    assert!(matches!(
        view.answer(&atom("q", "bob")).unwrap(),
        Answer::Unknown { .. }
    ));
    assert!(!view.is_materialized());

    assert!(matches!(
        view.answer(&atom("p", "bob")).unwrap(),
        Answer::Unknown { .. }
    ));
    assert!(view.is_materialized());

    let snapshot = base.branch(&delta).unwrap();
    assert_eq!(view.state_hash().unwrap(), snapshot.state_hash());
    assert_eq!(view.pointwise_hash().unwrap(), snapshot.pointwise_hash());
    assert_eq!(view.proof_hash().unwrap(), snapshot.proof_hash());

    // The base is untouched.
    assert_eq!(tier(&base, &atom("p", "bob")), Tier::Observed);
    assert_eq!(tier(&base, &atom("h", "bob")), Tier::Inferred);
}

const CHAIN: &str = r#"
    sort agent.
    pred p(agent).
    pred q(agent).
    pred h(agent).
    pred g(agent).
    fact @src("a") p(bob).
    rule @src("r0") h(?x) :- q(?x).
    rule @src("r1") h(?x) :- p(?x).
    rule @src("r2") g(?x) :- h(?x).
"#;

#[test]
fn branch_view_marks_transitive_consequences() {
    let base = evaluate(&rheo_reason::parse_program(CHAIN).unwrap()).unwrap();
    let delta = BranchDelta::new().assume(atom("q", "bob"), base.fresh_span("branch"));
    let view = BranchView::new(&base, delta);

    // q -> h -> g is transitive; p is not downstream of q.
    assert!(view.affected().contains("q"));
    assert!(view.affected().contains("h"));
    assert!(view.affected().contains("g"));
    assert!(!view.affected().contains("p"));

    assert_eq!(view_tier(&view, &atom("p", "bob")), Tier::Observed);
    assert!(!view.is_materialized());
    assert_eq!(view_tier(&view, &atom("g", "bob")), Tier::Inferred);
    assert!(view.is_materialized());
}
