//! Project setup plan: one small action law, two goals, exact steps.

use rheo_reason::plan::{Catalog, PlanError};
use rheo_reason::{evaluate, parse_program};
use std::collections::BTreeSet;
use std::path::Path;

fn catalog() -> Catalog {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/project-setup.rhl");
    let source = std::fs::read_to_string(path).expect("project setup fixture reads");
    let program = parse_program(&source).expect("project setup fixture parses");
    let knowledge = evaluate(&program).expect("project setup fixture evaluates");
    Catalog::from_knowledge(&knowledge).expect("catalog reads")
}

#[test]
fn init_rust_project_is_one_cited_step() {
    let catalog = catalog();
    let plan = catalog.plan("init_rust_project", 4).expect("init plan");
    assert_eq!(plan.steps.len(), 1);
    assert_eq!(plan.steps[0].action, "cargo_new_hello");
    assert_eq!(plan.steps[0].command, "cargo new hello_world");
    assert_eq!(plan.steps[0].span, "rust:p12");
    plan.verify(&catalog.initial, &catalog.goals["init_rust_project"])
        .expect("plan verifies");
    print!("{}", plan.render());
}

#[test]
fn run_rust_project_is_three_cited_steps() {
    let catalog = catalog();
    let plan = catalog.plan("run_rust_project", 4).expect("run plan");
    assert_eq!(plan.steps.len(), 3);
    assert_eq!(plan.steps[0].action, "cargo_new_hello");
    assert_eq!(plan.steps[1].action, "cd_hello");
    assert_eq!(plan.steps[2].action, "cargo_run_hello");
    assert!(
        plan.steps
            .iter()
            .all(|step| step.span.starts_with("rust:") || step.span.starts_with("bash:"))
    );
    plan.verify(&catalog.initial, &catalog.goals["run_rust_project"])
        .expect("run plan verifies");
    print!("{}", plan.render());
}

#[test]
fn existing_directory_uses_cargo_init() {
    let catalog = catalog();
    let initial: BTreeSet<String> = ["c_tool_cargo", "c_cwd_hello", "c_dir_hello"]
        .into_iter()
        .map(str::to_string)
        .collect();
    let plan = catalog
        .plan_from("init_rust_project", &initial, 4)
        .expect("init plan in existing directory");
    assert_eq!(plan.steps.len(), 1);
    assert_eq!(plan.steps[0].action, "cargo_init_hello");
    assert_eq!(plan.steps[0].command, "cargo init");
}

#[test]
fn missing_tool_and_unknown_goal_refuse() {
    let catalog = catalog();
    let initial: BTreeSet<String> = ["c_cwd_root", "c_absent_hello"]
        .into_iter()
        .map(str::to_string)
        .collect();
    assert_eq!(
        catalog.plan_from("init_rust_project", &initial, 4),
        Err(PlanError::NoPlan)
    );
    assert_eq!(
        catalog.plan("missing_goal", 4),
        Err(PlanError::MissingGoal("missing_goal".to_string()))
    );
}
