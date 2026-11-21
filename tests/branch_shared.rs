//! Shared branch pages: a positive assumption is a small delta over the base.

use rheo_llm::{
    Answer, BranchDelta, BranchView, GroundAtom, Tier, evaluate, parse_atom, parse_program,
};

fn atom(pred: &str, args: &[&str]) -> GroundAtom {
    GroundAtom::new(pred, args.iter().map(|arg| arg.to_string()).collect())
}

fn workload(facts: usize) -> String {
    let mut input = String::from(
        "sort agent.\n\
         pred edge(agent, agent).\n\
         pred two_hop(agent, agent).\n\
         pred label(agent).\n\
         fact @src(\"label\") label(n0).\n",
    );
    for index in 0..facts {
        input.push_str(&format!(
            "fact @src(\"s{index}\") edge(n{index}, n{}).\n",
            index + 1
        ));
    }
    input.push_str("rule @src(\"r\") two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).\n");
    input
}

const NEGATIVE: &str = r#"
    sort agent.
    pred p(agent).
    pred q(agent).
    pred allowed(agent).
    fact @src("p") p(bob).
    rule @src("r") allowed(?x) :- p(?x), !q(?x).
"#;

#[test]
fn shared_assumption_matches_the_full_branch_for_many_branches() {
    let base = evaluate(&parse_program(&workload(200)).unwrap()).unwrap();
    let base_state = base.state_hash();
    let base_proof = base.proof_hash();

    for index in 0..60 {
        let span = base.fresh_span(format!("branch{index}"));
        let delta = BranchDelta::new().assume(atom("edge", &[&format!("x{index}"), "n0"]), span);
        let view = BranchView::new(&base, delta.clone());
        assert!(!view.is_shared());

        let query = atom("two_hop", &[&format!("x{index}"), "n1"]);
        let root = match view.answer(&query).unwrap() {
            Answer::Proven {
                tier: Tier::Predicted,
                root,
            } => root,
            other => panic!("{}: {other:?}", query.key()),
        };
        assert!(view.is_shared(), "branch {index} did not share");
        assert!(view.is_materialized());

        let full = base.branch(&delta).unwrap();
        assert_eq!(view.state_hash().unwrap(), full.state_hash());
        assert_eq!(view.pointwise_hash().unwrap(), full.pointwise_hash());
        assert_eq!(view.proof_hash().unwrap(), full.proof_hash());
        assert_eq!(view.fact_count().unwrap(), full.complex.len());
        assert_eq!(view.proof_count().unwrap(), full.proofs.len());
        view.verify_shared().unwrap();

        let rendered = view.render(root);
        assert!(rendered.contains(&query.key()), "{rendered}");
        assert!(
            rendered.contains(&format!("edge(x{index},n0)")),
            "{rendered}"
        );
    }

    assert_eq!(base.state_hash(), base_state);
    assert_eq!(base.proof_hash(), base_proof);
}

#[test]
fn shared_view_reuses_a_base_proof_for_an_unchanged_fact() {
    let base = evaluate(&parse_program(&workload(20)).unwrap()).unwrap();
    let span = base.fresh_span("branch0");
    let delta = BranchDelta::new().assume(atom("edge", &["x0", "n0"]), span);
    let view = BranchView::new(&base, delta);

    let existing = atom("two_hop", &["n0", "n2"]);
    let root = match view.answer(&existing).unwrap() {
        Answer::Proven {
            tier: Tier::Inferred,
            root,
        } => root,
        other => panic!("{}: {other:?}", existing.key()),
    };
    assert!(root < base.proofs.len());
    assert_eq!(view.render(root), base.proofs.render(root));
}

#[test]
fn shared_duplicate_assumption_matches_the_full_branch() {
    let input = r#"
        sort agent.
        pred p(agent).
        pred h(agent).
        fact @src("a") p(bob).
        rule @src("r") h(?x) :- p(?x).
    "#;
    let base = evaluate(&parse_program(input).unwrap()).unwrap();
    let span = base.fresh_span("branch");
    let delta = BranchDelta::new().assume(atom("p", &["bob"]), span);
    let view = BranchView::new(&base, delta.clone());

    assert!(matches!(
        view.answer(&atom("p", &["bob"])).unwrap(),
        Answer::Proven {
            tier: Tier::Observed,
            ..
        }
    ));
    assert!(view.is_shared());
    let full = base.branch(&delta).unwrap();
    assert_eq!(view.state_hash().unwrap(), full.state_hash());
    assert_eq!(view.pointwise_hash().unwrap(), full.pointwise_hash());
    assert_eq!(view.proof_hash().unwrap(), full.proof_hash());
}

#[test]
fn retraction_and_negation_stay_on_the_snapshot_path() {
    let base = evaluate(&parse_program(&workload(10)).unwrap()).unwrap();
    let retract = BranchDelta::new().retract(atom("edge", &["n0", "n1"]));
    let view = BranchView::new(&base, retract);
    assert!(!view.is_shared());
    assert!(matches!(
        view.answer(&atom("edge", &["n0", "n1"])).unwrap(),
        Answer::Unknown { .. }
    ));
    assert!(!view.is_shared());

    let negative = evaluate(&parse_program(NEGATIVE).unwrap()).unwrap();
    let delta = BranchDelta::new().assume(atom("q", &["bob"]), negative.fresh_span("branch"));
    let view = BranchView::new(&negative, delta);
    assert!(!view.is_shared());
    assert!(view.query(&parse_atom("allowed(?x)").unwrap()).is_ok());
    assert!(!view.is_shared());
}

#[test]
fn shared_open_query_and_contradiction_match_the_full_branch() {
    let base = evaluate(&parse_program(&workload(20)).unwrap()).unwrap();
    let span = base.fresh_span("branch0");
    let delta = BranchDelta::new().assume(atom("edge", &["x0", "n0"]), span);
    let view = BranchView::new(&base, delta.clone());
    let open = parse_atom("two_hop(x0, ?z)").unwrap();
    let shared = view.query(&open).unwrap();
    let full = base.branch(&delta).unwrap();
    let rebuilt = full.query(&open).unwrap();
    assert_eq!(shared.len(), rebuilt.len());
    for (left, right) in shared.iter().zip(&rebuilt) {
        assert_eq!(left.atom.key(), right.atom.key());
        assert_eq!(left.tier, right.tier);
        assert_eq!(left.binding, right.binding);
    }
    assert!(view.is_shared());

    let contradiction_input = r#"
        sort agent.
        pred p(agent).
        fact @src("neg") !p(a).
    "#;
    let negative = evaluate(&parse_program(contradiction_input).unwrap()).unwrap();
    let span = negative.fresh_span("branch");
    let delta = BranchDelta::new().assume(atom("p", &["a"]), span);
    let view = BranchView::new(&negative, delta.clone());
    assert!(matches!(
        view.answer(&atom("p", &["a"])).unwrap(),
        Answer::Contradiction { .. }
    ));
    assert!(view.is_shared());
    let full = negative.branch(&delta).unwrap();
    assert_eq!(view.state_hash().unwrap(), full.state_hash());
    assert_eq!(view.proof_hash().unwrap(), full.proof_hash());
}

#[test]
fn a_shared_view_over_a_branch_matches_the_nested_rebuild() {
    let base = evaluate(&parse_program(&workload(20)).unwrap()).unwrap();
    let first_span = base.fresh_span("branch0");
    let first = base
        .branch(&BranchDelta::new().assume(atom("edge", &["x0", "n0"]), first_span))
        .unwrap();
    let second_span = first.fresh_span("branch1");
    let delta = BranchDelta::new().assume(atom("edge", &["x1", "n0"]), second_span);
    let view = BranchView::new(&first, delta.clone());
    let query = atom("two_hop", &["x1", "n1"]);
    assert!(matches!(
        view.answer(&query).unwrap(),
        Answer::Proven {
            tier: Tier::Predicted,
            ..
        }
    ));
    assert!(view.is_shared());
    let full = first.branch(&delta).unwrap();
    assert_eq!(view.state_hash().unwrap(), full.state_hash());
    assert_eq!(view.pointwise_hash().unwrap(), full.pointwise_hash());
    assert_eq!(view.proof_hash().unwrap(), full.proof_hash());
}
