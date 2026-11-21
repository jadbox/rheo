//! Declared-sort validation for predicate positions and constant/variable uses.

use rheo_reason::{Answer, GroundAtom, Tier, evaluate, parse_program};

const UNDECLARED: &str = include_str!("gold/sort-undeclared.rhl");
const CONSTANT: &str = include_str!("gold/sort-constant.rhl");
const VARIABLE: &str = include_str!("gold/sort-variable.rhl");
const VALID: &str = include_str!("gold/sort-valid.rhl");

#[test]
fn declared_sorts_validate_positions_and_uses() {
    let error = parse_program(UNDECLARED).unwrap_err().to_string();
    assert!(error.contains("undeclared sort `ghost`"), "{error}");

    let error = parse_program(CONSTANT).unwrap_err().to_string();
    assert!(
        error.contains("constant `bob` is used as sorts: agent, document"),
        "{error}"
    );

    let error = parse_program(VARIABLE).unwrap_err().to_string();
    assert!(
        error.contains("variable `?x` is used as sorts: agent, document"),
        "{error}"
    );

    let program = parse_program(VALID).unwrap();
    assert_eq!(program.sorts.len(), 2);
    let knowledge = evaluate(&program).unwrap();
    assert!(matches!(
        knowledge.answer(&GroundAtom::new("p", vec!["bob".to_string()])),
        Answer::Proven {
            tier: Tier::Observed | Tier::Inferred,
            ..
        }
    ));
    assert!(matches!(
        knowledge.answer(&GroundAtom::new("q", vec!["treaty".to_string()])),
        Answer::Proven {
            tier: Tier::Observed,
            ..
        }
    ));

    // `sort` lines are an optional closed vocabulary: a program without any
    // sort declaration uses the predicate argument names as implicit sorts,
    // but consistency is still checked.
    let implicit = "pred p(agent).\nfact @src(\"a\") p(bob).";
    assert!(parse_program(implicit).is_ok());
    let inconsistent =
        "pred p(agent).\npred q(document).\nfact @src(\"a\") p(bob).\nfact @src(\"b\") q(bob).";
    assert!(
        parse_program(inconsistent)
            .unwrap_err()
            .to_string()
            .contains("constant `bob`")
    );
}
