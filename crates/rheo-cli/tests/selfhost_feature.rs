//! Self-hosted feature proof: a tracked feature document in this repository
//! generates its line-count example from `FeatureSpec` through the existing
//! deterministic backend, acceptance `TestPlan`, `ChangePlan` gate, and
//! replayable receipt. The committed production body is the generated output,
//! never a hand-written copy.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rheo-selfhost-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("scratch root");
    root
}

fn json(output: &std::process::Output) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    if stdout.trim().is_empty() {
        panic!(
            "empty stdout; stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("not json ({error}): {stdout}"))
}

#[test]
fn tracked_feature_document_generates_the_example_and_replays_its_receipt() {
    let root = workspace_root();
    let document = root.join("examples/selfhost/linecount.feature.md");
    let committed = root.join("examples/selfhost/linecount");
    let out = scratch("linecount");
    let empty_models = out.join("empty-models");
    fs::create_dir_all(&empty_models).expect("empty model dir");
    let generated_root = out.join("app");

    let output = Command::new(binary())
        .args([
            "generate",
            document.to_str().expect("document"),
            "--root",
            generated_root.to_str().expect("output root"),
            "--write",
            "--json",
        ])
        .env("RHEO_MODEL_DIR", &empty_models)
        .output()
        .expect("generate");
    let value = json(&output);
    assert!(output.status.success(), "{value}");
    assert_eq!(value["status"], "written", "{value}");
    assert_eq!(value["counts"]["defined"], 1, "{value}");
    assert_eq!(value["counts"]["missing"], 1, "{value}");
    assert_eq!(value["changes"][0]["kind"], "generate", "{value}");
    assert!(value["test_plan"].is_object(), "{value}");
    assert!(value["test_report"].is_object(), "{value}");

    for file in ["Cargo.toml", "src/main.rs", "tests/run.rs"] {
        assert_eq!(
            fs::read_to_string(generated_root.join(file)).expect("generated file"),
            fs::read_to_string(committed.join(file)).expect("tracked example"),
            "{file} drifted from the tracked generated example"
        );
    }

    let receipt = value["receipt"]["receipt"]
        .as_str()
        .expect("plan receipt path");
    assert!(Path::new(receipt).is_file(), "{value}");
    for replay in [false, true] {
        let mut command = Command::new(binary());
        command.args(["receipt", "--verify", receipt, "--json"]);
        if replay {
            command.arg("--replay");
        }
        let verify = command.output().expect("verify receipt");
        let verified = json(&verify);
        assert!(verify.status.success(), "{verified}");
        assert_eq!(verified["status"], "verified", "{verified}");
    }
    let _ = fs::remove_dir_all(&out);
}
