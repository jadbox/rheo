//! Every machine answer carries the project snapshot and policy digest it
//! was derived from.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-snapshots-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::create_dir_all(dir.join("docs")).expect("docs");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"snapshot_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    fs::write(
        dir.join("src/lib.rs"),
        "/// Adds one.\npub fn add_one(x: i64) -> i64 {\n    x + 1\n}\n",
    )
    .expect("source");
    fs::write(
        dir.join("docs/whitepaper.md"),
        "# Spec\n\nEvery public function must have a test.\n",
    )
    .expect("spec");
    fs::write(
        dir.join("feature.md"),
        "Feature: `add_one` adds one\nInputs: a number\nOutputs: the sum\nAcceptance: `add_one` returns one more\n",
    )
    .expect("feature");
    fs::write(dir.join("data.json"), "{\"a\":1}\n").expect("json");
    dir
}

fn run(dir: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("not json ({error}) for {args:?}: {stdout}"))
}

#[test]
fn cli_json_answers_pin_the_same_project_snapshot_and_policy() {
    let dir = scratch("pin");
    let session = rheo_host::session::ProjectSession::open(&dir).expect("session");
    let expected_snapshot = session.snapshot_id().to_string();
    let expected_policy = session.policy_digest().to_string();

    let cases: Vec<(&str, Vec<String>)> = vec![
        (
            "summarize",
            vec![
                "summarize".into(),
                dir.join("src/lib.rs").display().to_string(),
                "--json".into(),
            ],
        ),
        (
            "report",
            vec![
                "ask".into(),
                "--json".into(),
                format!("report {}", dir.display()),
            ],
        ),
        (
            "feature_review",
            vec![
                "generate".into(),
                "--review".into(),
                dir.join("feature.md").display().to_string(),
                "--root".into(),
                dir.display().to_string(),
                "--json".into(),
            ],
        ),
        (
            "spec",
            vec![
                "ask".into(),
                "--root".into(),
                dir.display().to_string(),
                "--json".into(),
                "Does the code match whitepaper?".into(),
            ],
        ),
        (
            "generate",
            vec![
                "generate".into(),
                "--prompt".into(),
                "Feature: a 20x20 maze with ghosts, pellets, walls, score, and arrows; Inputs: arrows; Outputs: a maze game; Acceptance: `maze` runs and the suite passes".into(),
                "--root".into(),
                dir.display().to_string(),
                "--json".into(),
            ],
        ),
        (
            "content_gate",
            vec![
                "heal".into(),
                dir.join("data.json").display().to_string(),
                "--content".into(),
                "{\"a\":2}".into(),
                "--json".into(),
            ],
        ),
        (
            "core",
            vec![
                "ask".into(),
                format!("core {}", dir.display()),
            ],
        ),
    ];
    for (name, args) in cases {
        let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
        let value = run(&dir, &borrowed);
        assert_eq!(
            value["snapshot"], expected_snapshot,
            "{name}: {value}"
        );
        assert_eq!(
            value["policy_digest"], expected_policy,
            "{name}: {value}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}
