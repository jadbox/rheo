//! Task 6: the Pacman document is a feature corpus, not one prompt.
//!
//! The document parses into explicit `FeatureSpec` rows. One row is a
//! whole-program feature and generates the maze family through the existing
//! `ProgramPlan`/`assemble` backend; the rest are named gaps, so the feature
//! rows are never collapsed into a single prompt. The generated crate must
//! pass its own suite and demo, and its bodies/tests are counted.

use rheo_code::feature_spec::parse_document;
use rheo_code::generator::{apply_generation, generate_features};
use std::path::Path;
use std::process::Command;

const DOCUMENT: &str = include_str!("fixtures/pacman.md");

fn scratch(tag: &str) -> std::path::PathBuf {
    let root =
        std::env::temp_dir().join(format!("rheo-pacman-corpus-{tag}-{}", std::process::id()));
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

fn run_demo(root: &Path) -> String {
    let output = Command::new("cargo")
        .args(["run", "--quiet"])
        .current_dir(root)
        .env("RHEO_DEMO", "1")
        .env("CARGO_TARGET_DIR", root.join("target"))
        .output()
        .expect("cargo run");
    assert!(
        output.status.success(),
        "demo failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn the_pacman_document_keeps_its_feature_rows_and_generates_the_maze_family() {
    let features = parse_document("crates/rheo-code/tests/fixtures/pacman.md", DOCUMENT);
    assert_eq!(features.len(), 8);
    assert!(
        features.iter().all(|feature| feature.is_defined()),
        "{features:?}"
    );
    let generations = generate_features(&features);
    let ready: Vec<usize> = generations
        .iter()
        .enumerate()
        .filter(|(_, generation)| generation.ready())
        .map(|(index, _)| index)
        .collect();
    assert_eq!(
        ready,
        vec![0],
        "one program feature generates the maze family"
    );
    assert!(
        generations
            .iter()
            .skip(1)
            .all(|generation| generation.gap.is_some()),
        "the remaining feature rows are named gaps, not lost"
    );
    let root = scratch("maze");
    let applied = apply_generation(&root, &generations[0]).expect("apply maze");
    assert!(!applied.files.is_empty());
    let source = std::fs::read_to_string(root.join("src/main.rs")).expect("main.rs");
    assert!(root.join("Cargo.toml").is_file());
    assert_eq!(test_count(&source), 11);
    assert_eq!(body_count(&source), 28);
    let demo = run_demo(&root);
    assert!(demo.contains("demo: 3 frames"), "demo output:\n{demo}");
    let _ = std::fs::remove_dir_all(&root);
}
