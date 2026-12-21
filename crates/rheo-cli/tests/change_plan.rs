//! A generated change is one `change-plan/v1` transaction: preview hash,
//! verifiable receipt, and gate witness; tampering refuses.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn pacman_document() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .join("crates/rheo-code/tests/fixtures/pacman.md")
}

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rheo-change-plan-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("root");
    root
}

fn json(output: &std::process::Output) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("not json ({error}): {stdout}"))
}

#[test]
fn generate_preview_hash_receipt_verify_and_gate_witness() {
    let root = scratch("generate");
    let document = pacman_document();
    let preview = Command::new(binary())
        .args([
            "generate",
            document.to_str().unwrap(),
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("preview");
    let preview_value = json(&preview);
    assert!(preview.status.success(), "{preview_value}");
    assert_eq!(preview_value["status"], "preview", "{preview_value}");
    assert!(
        preview_value["plan_hash"]
            .as_str()
            .is_some_and(|hash| hash.len() == 16),
        "{preview_value}"
    );
    assert!(
        preview_value["plan"]["rows"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{preview_value}"
    );
    assert_eq!(fs::read_dir(&root).expect("root").count(), 0);

    let write = Command::new(binary())
        .args([
            "generate",
            document.to_str().unwrap(),
            "--root",
            root.to_str().unwrap(),
            "--write",
            "--json",
        ])
        .output()
        .expect("write");
    let written = json(&write);
    assert!(write.status.success(), "{written}");
    assert_eq!(written["status"], "written", "{written}");
    let receipt = written["receipt"]["receipt"]
        .as_str()
        .expect("plan receipt path");
    assert!(Path::new(receipt).is_file(), "{written}");
    assert_eq!(
        written["receipt"]["plan_id"], written["plan_id"],
        "{written}"
    );
    assert_eq!(
        written["receipt"]["plan_hash"], written["plan_hash"],
        "{written}"
    );

    let verify = Command::new(binary())
        .args(["receipt", "--verify", receipt, "--json"])
        .output()
        .expect("verify");
    let verified = json(&verify);
    assert!(verify.status.success(), "{verified}");
    assert_eq!(verified["status"], "verified", "{verified}");

    let replay = Command::new(binary())
        .args(["receipt", "--verify", receipt, "--replay", "--json"])
        .output()
        .expect("replay");
    let replayed = json(&replay);
    assert!(replay.status.success(), "{replayed}");
    assert_eq!(replayed["status"], "verified", "{replayed}");

    let mut receipt_json: Value =
        serde_json::from_str(&fs::read_to_string(receipt).expect("receipt")).expect("receipt json");
    assert_eq!(receipt_json["fresh_oracle"], true, "{receipt_json}");
    assert_eq!(receipt_json["oracle_passed"], true, "{receipt_json}");
    assert!(
        receipt_json["preconditions"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{receipt_json}"
    );
    assert!(
        receipt_json["postconditions"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{receipt_json}"
    );
    assert!(receipt_json["rows"][0]["spec"]["line"].as_u64().is_some());
    assert!(receipt_json["rows"][0]["code"]["line"].as_u64().is_some());
    let witness = receipt_json.get("witness").cloned().expect("witness");
    receipt_json["witness"] = Value::Null;
    fs::write(
        receipt,
        serde_json::to_string_pretty(&receipt_json).expect("receipt write"),
    )
    .expect("tamper witness");
    let no_witness = Command::new(binary())
        .args(["receipt", "--verify", receipt])
        .output()
        .expect("verify no witness");
    assert!(!no_witness.status.success(), "missing witness must refuse");
    assert!(
        String::from_utf8_lossy(&no_witness.stderr).contains("witness"),
        "{}",
        String::from_utf8_lossy(&no_witness.stderr)
    );
    receipt_json["witness"] = witness;
    fs::write(
        receipt,
        serde_json::to_string_pretty(&receipt_json).expect("receipt restore"),
    )
    .expect("restore witness");

    let gate = Command::new(binary())
        .args(["gate", "--plan", receipt, "--json"])
        .output()
        .expect("gate plan");
    let witnessed = json(&gate);
    assert!(gate.status.success(), "{witnessed}");
    assert_eq!(witnessed["status"], "witnessed", "{witnessed}");
    assert_eq!(witnessed["source"], "plan", "{witnessed}");
    let verified_gate = Command::new(binary())
        .args(["gate", "--receipt", receipt, "--json"])
        .output()
        .expect("gate receipt");
    let verified_value = json(&verified_gate);
    assert!(verified_gate.status.success(), "{verified_value}");
    assert_eq!(verified_value["status"], "verified", "{verified_value}");

    let generated = root.join("src/main.rs");
    let original = fs::read_to_string(&generated).expect("main");
    fs::write(&generated, format!("{original}\n// tampered\n")).expect("tamper");
    let verify = Command::new(binary())
        .args(["receipt", "--verify", receipt])
        .output()
        .expect("verify tampered");
    assert!(!verify.status.success(), "tampered receipt must refuse");
    let gate = Command::new(binary())
        .args(["gate", "--plan", receipt])
        .output()
        .expect("gate tampered");
    assert!(!gate.status.success(), "tampered plan must refuse");
    fs::write(&generated, original).expect("restore");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn structured_content_heal_writes_a_plan_that_undo_restores() {
    let root = scratch("structured");
    let file = root.join("config.json");
    fs::write(&file, "{\"a\":1}\n").expect("fixture");
    let write = Command::new(binary())
        .args([
            "heal",
            file.to_str().unwrap(),
            "--content",
            "{\"a\":2}",
            "--write",
            "--json",
        ])
        .output()
        .expect("structured write");
    let value = json(&write);
    assert!(write.status.success(), "{value}");
    assert_eq!(value["status"], "written", "{value}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\"a\":2}");
    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            root.to_str().unwrap(),
            "--session",
            "default",
        ])
        .output()
        .expect("undo structured");
    assert!(
        undo.status.success(),
        "{}",
        String::from_utf8_lossy(&undo.stdout)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\"a\":1}\n");
    let _ = fs::remove_dir_all(&root);
}
