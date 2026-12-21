//! Task 7: the paddle-ball-brick family is selected by behavior and its
//! generated core is gated by its own suite and demo.
//!
//! No manual file edits: the feature sentence goes through `plan_program`,
//! `assemble`, `generate_feature`, and `apply_generation` (the `ChangeSet`
//! oracle gate). A request that only names the game claims no motion.

use rheo_code::feature_spec::parse_document;
use rheo_code::generator::{apply_generation, generate_feature};
use std::process::Command;

fn feature(claim: &str) -> rheo_code::feature_spec::FeatureSpec {
    parse_document(
        "crates/rheo-code/tests/fixtures/breakout.md",
        &format!(
            "Feature: {claim}\nInputs: arrow keys\nOutputs: paddle, ball, bricks, score\nAcceptance: the core tests and demo pass\n"
        ),
    )
    .remove(0)
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let root =
        std::env::temp_dir().join(format!("rheo-breakout-core-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("scratch root");
    root
}

fn test_count(source: &str) -> usize {
    source
        .lines()
        .filter(|line| line.trim() == "#[test]")
        .count()
}

fn body_count(source: &str) -> usize {
    rheo_reason::code_source::function_entries(source).len() - test_count(source)
}

#[test]
fn the_paddle_ball_brick_core_is_generated_and_gated_by_its_own_tests() {
    let named = generate_feature(&feature(
        "a 20x20 breakout with a paddle, a ball, bricks, and score",
    ));
    assert!(named.ready(), "{named:?}");
    assert!(!named.templated.is_empty());
    assert!(named.templated.iter().any(|name| name == "ball_motion"));
    assert!(named.templated.iter().any(|name| name == "brick_collision"));

    let generic = generate_feature(&feature(
        "a 20x20 frobnicator with a paddle, a ball, bricks, and score",
    ));
    assert!(generic.ready(), "{generic:?}");
    assert_eq!(named.derived, generic.derived);
    assert_eq!(named.templated, generic.templated);

    let name_only = generate_feature(&feature("a 20x20 breakout with score"));
    assert!(!name_only.ready());
    assert!(
        name_only
            .gap
            .as_deref()
            .is_some_and(|gap| gap.contains("motion"))
    );

    let root = scratch("named");
    let applied = apply_generation(&root, &named).expect("apply breakout core");
    assert!(!applied.files.is_empty());
    let source = std::fs::read_to_string(root.join("src/main.rs")).expect("main.rs");
    let tests = test_count(&source);
    let bodies = body_count(&source);
    assert_eq!(tests, 8);
    assert_eq!(bodies, 11);
    let demo = Command::new("cargo")
        .args(["run", "--quiet"])
        .current_dir(&root)
        .env("RHEO_DEMO", "1")
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .expect("cargo run");
    assert!(
        demo.status.success(),
        "demo failed: {}",
        String::from_utf8_lossy(&demo.stderr)
    );
    let stdout = String::from_utf8_lossy(&demo.stdout);
    assert!(stdout.contains("demo: 3 frames"), "demo output:\n{stdout}");
    let _ = std::fs::remove_dir_all(&root);
}
