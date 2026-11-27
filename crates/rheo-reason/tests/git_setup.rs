//! Git setup reuses the project-setup action schema with a different tool.

use rheo_reason::plan::Catalog;
use rheo_reason::{evaluate, parse_program};
use std::path::Path;

#[test]
fn git_repo_uses_the_same_schema() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/git-setup.rhl");
    let source = std::fs::read_to_string(path).expect("git fixture reads");
    let program = parse_program(&source).expect("git fixture parses");
    let knowledge = evaluate(&program).expect("git fixture evaluates");
    let catalog = Catalog::from_knowledge(&knowledge).expect("git catalog");
    let plan = catalog.plan("init_git_repo", 4).expect("git plan");
    assert_eq!(plan.steps.len(), 3);
    assert_eq!(plan.steps[0].action, "mkdir_git");
    assert_eq!(plan.steps[1].action, "cd_git");
    assert_eq!(plan.steps[2].action, "git_init_git");
    plan.verify(&catalog.initial, &catalog.goals["init_git_repo"])
        .expect("git plan verifies");
    print!("{}", plan.render());
}
