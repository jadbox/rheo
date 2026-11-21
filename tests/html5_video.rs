//! HTML5 Cookbook Native Video recipe: a third book-backed action catalog.

use rheo_reason::plan::Catalog;
use rheo_reason::{evaluate, parse_program};
use std::path::Path;

fn catalog(name: &str) -> Catalog {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/gold/{name}.rhl"));
    let source = std::fs::read_to_string(path).expect("html5 fixture reads");
    let program = parse_program(&source).expect("html5 fixture parses");
    let knowledge = evaluate(&program).expect("html5 fixture evaluates");
    Catalog::from_knowledge(&knowledge).expect("html5 catalog")
}

#[test]
fn html5_video_recipe_plans_four_steps() {
    let catalog = catalog("html5-video-seed");
    let plan = catalog
        .plan("html5_video_page", 5)
        .expect("html5 video plan");
    assert_eq!(plan.steps.len(), 4);
    assert_eq!(plan.steps[0].action, "mkdir_site");
    assert_eq!(plan.steps[1].action, "cd_site");
    assert_eq!(plan.steps[2].action, "write_video");
    assert_eq!(plan.steps[3].action, "check_video");
    assert!(plan.steps.iter().all(|step| step.span == "cookbook:p103"));
    plan.verify(&catalog.initial, &catalog.goals["html5_video_page"])
        .expect("html5 plan verifies");
    print!("{}", plan.render());
}

#[test]
fn html5_base_refuses_without_the_learned_action() {
    let catalog = catalog("html5-video-base");
    assert!(catalog.plan("html5_video_page", 5).is_err());
}
