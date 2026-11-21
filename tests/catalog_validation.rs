//! Catalog admission: one value per command, observation, and probe key.

use rheo_reason::plan::{Catalog, PlanError};
use rheo_reason::{evaluate, parse_program};

const HEADER: &str = r#"
sort action.
sort condition.
sort goal.
sort command.
sort kind.
sort value.
pred action(action).
pred command(action, command).
pred requires(action, condition).
pred creates(action, condition).
pred deletes(action, condition).
pred initial(condition).
pred goal(goal, condition).
pred observe(condition, kind, value).
pred probe(condition, kind, value).
"#;

fn build(facts: &str) -> Result<Catalog, PlanError> {
    let source = format!("{HEADER}\n{facts}");
    let program = parse_program(&source).expect("catalog parses");
    let knowledge = evaluate(&program).expect("catalog evaluates");
    Catalog::from_knowledge(&knowledge)
}

#[test]
fn two_commands_for_one_action_refuse() {
    let error = build(
        r#"
fact @src("test") action(make).
fact @src("test") command(make, "true").
fact @src("test") command(make, "false").
fact @src("test") goal(done, c_done).
"#,
    )
    .expect_err("conflicting commands refuse");
    assert_eq!(error, PlanError::DuplicateCommand("make".to_string()));
}

#[test]
fn two_observations_for_one_condition_refuse() {
    let error = build(
        r#"
fact @src("test") action(make).
fact @src("test") command(make, "true").
fact @src("test") creates(make, c_done).
fact @src("test") observe(c_done, dir, "site").
fact @src("test") observe(c_done, file, "site").
fact @src("test") goal(done, c_done).
"#,
    )
    .expect_err("conflicting observations refuse");
    assert_eq!(error, PlanError::DuplicateObservation("c_done".to_string()));
}

#[test]
fn two_probes_for_one_condition_refuse() {
    let error = build(
        r#"
fact @src("test") action(make).
fact @src("test") command(make, "true").
fact @src("test") creates(make, c_done).
fact @src("test") probe(c_done, dir, "site").
fact @src("test") probe(c_done, file, "site").
fact @src("test") goal(done, c_done).
"#,
    )
    .expect_err("conflicting probes refuse");
    assert_eq!(error, PlanError::DuplicateProbe("c_done".to_string()));
}
