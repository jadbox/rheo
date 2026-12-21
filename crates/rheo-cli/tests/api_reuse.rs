//! `heal` reuses a live project utility instead of emitting a custom body, and
//! records the reused API, import edit, and custom line count.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-api-reuse-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"api_reuse_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    dir
}

fn rust_analyzer_available() -> bool {
    Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn live_enabled() -> bool {
    if rust_analyzer_available() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but rust-analyzer is not installed");
    }
    eprintln!("skip: rust-analyzer not installed");
    false
}

fn utility_crate(dir: &Path) {
    fs::write(
        dir.join("src/util.rs"),
        "/// Sums values.\npub fn values_sum(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n",
    )
    .expect("util");
    fs::write(
        dir.join("src/lib.rs"),
        "mod util;\n\n/// Returns the sum of values.\npub fn total(values: &[i64]) -> i64 {\n    0\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sums() {\n        assert_eq!(total(&[1, 2, 3]), 6);\n    }\n}\n",
    )
    .expect("lib");
}

#[test]
fn heal_reuses_a_project_utility_and_records_the_edit() {
    if !live_enabled() {
        return;
    }
    let dir = scratch("project");
    utility_crate(&dir);
    let target = format!("{}:total", dir.join("src/lib.rs").display());
    let preview = Command::new(binary())
        .args([
            "heal",
            &target,
            "--goal",
            "returns the sum of values",
            "--json",
        ])
        .output()
        .expect("heal preview");
    let stdout = String::from_utf8_lossy(&preview.stdout);
    assert!(preview.status.success(), "{stdout}");
    let value: Value = serde_json::from_str(stdout.trim()).expect("json preview");
    assert_eq!(
        value["reused_apis"].as_array().expect("reused").len(),
        1,
        "{value}"
    );
    assert!(
        value["reused_apis"][0]
            .as_str()
            .is_some_and(|api| api.contains("crate::util::values_sum")),
        "{value}"
    );
    assert!(
        value["imports_added"]
            .as_array()
            .expect("imports")
            .iter()
            .any(|import| import == "use crate::util::values_sum;"),
        "{value}"
    );
    assert_eq!(value["custom_lines"], 1, "{value}");

    let write = Command::new(binary())
        .args([
            "heal",
            &target,
            "--goal",
            "returns the sum of values",
            "--write",
            "--json",
        ])
        .output()
        .expect("heal write");
    let stdout = String::from_utf8_lossy(&write.stdout);
    assert!(write.status.success(), "{stdout}");
    let value: Value = stdout
        .lines()
        .collect::<Vec<_>>()
        .join("\n")
        .split("}\n{")
        .last()
        .map(|tail| format!("{{{tail}"))
        .and_then(|tail| serde_json::from_str(&tail).ok())
        .unwrap_or_else(|| serde_json::from_str(stdout.trim()).expect("json write"));
    assert_eq!(value["status"], "admitted", "{value}");
    assert_eq!(
        value["reused_apis"].as_array().expect("reused").len(),
        1,
        "{value}"
    );
    let source = fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert!(source.contains("use crate::util::values_sum;"), "{source}");
    assert!(source.contains("values_sum(values)"), "{source}");
    assert!(source.contains("#[cfg(test)]"), "{source}");
    let test = Command::new("cargo")
        .arg("test")
        .arg("-q")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    assert!(
        test.status.success(),
        "{}",
        String::from_utf8_lossy(&test.stderr)
    );
    let receipt = fs::read_to_string(value["receipt"].as_str().expect("receipt")).expect("receipt");
    assert!(receipt.contains("\"reused_apis\""), "{receipt}");
    assert!(receipt.contains("\"imports_added\""), "{receipt}");
    assert!(receipt.contains("\"custom_lines\": 1"), "{receipt}");
    let verify = Command::new(binary())
        .args([
            "receipt",
            "--ledger",
            value["receipt"].as_str().expect("receipt"),
        ])
        .output()
        .expect("verify");
    assert!(
        verify.status.success(),
        "{}",
        String::from_utf8_lossy(&verify.stderr)
    );
    let plan_receipt = value["plan_receipt"].as_str().expect("plan receipt");
    assert!(
        std::path::Path::new(plan_receipt).is_file(),
        "{plan_receipt}"
    );
    let verify_plan = Command::new(binary())
        .args(["receipt", "--verify", plan_receipt])
        .output()
        .expect("verify plan");
    assert!(
        verify_plan.status.success(),
        "{}",
        String::from_utf8_lossy(&verify_plan.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn generate_updates_a_broken_row_to_reuse_a_project_utility() {
    if !live_enabled() {
        return;
    }
    let dir = scratch("generate");
    fs::write(
        dir.join("src/util.rs"),
        "/// Sums values.\npub fn values_sum(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n",
    )
    .expect("util");
    fs::write(
        dir.join("src/lib.rs"),
        "mod util;\n\n/// Returns the sum of values.\npub fn total(values: &[i64]) -> i64 {\n    0\n}\n",
    )
    .expect("lib");
    let document = dir.join("doc.md");
    fs::write(
        &document,
        "Feature: `total` sums values\nInputs: values\nOutputs: the sum of values\nAcceptance: `total` returns the sum of values\n",
    )
    .expect("doc");
    let preview = Command::new(binary())
        .args([
            "generate",
            document.to_str().unwrap(),
            "--root",
            dir.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("generate preview");
    let stdout = String::from_utf8_lossy(&preview.stdout);
    assert!(preview.status.success(), "{stdout}");
    let value: Value = serde_json::from_str(stdout.trim()).expect("json preview");
    assert_eq!(value["changes"][0]["kind"], "update", "{value}");
    assert!(
        value["features"][0]["generation"]["reused_apis"]
            .as_array()
            .is_some_and(|apis| !apis.is_empty()),
        "{value}"
    );

    let write = Command::new(binary())
        .args([
            "generate",
            document.to_str().unwrap(),
            "--root",
            dir.to_str().unwrap(),
            "--write",
            "--json",
        ])
        .output()
        .expect("generate write");
    let stdout = String::from_utf8_lossy(&write.stdout);
    assert!(write.status.success(), "{stdout}");
    let value: Value = serde_json::from_str(stdout.trim()).expect("json write");
    assert_eq!(value["status"], "written", "{value}");
    let source = fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert!(source.contains("use crate::util::values_sum;"), "{source}");
    assert!(source.contains("values_sum(values)"), "{source}");
    assert!(
        source.contains("/// Returns the sum of values."),
        "{source}"
    );
    let _ = fs::remove_dir_all(&dir);
}
