//! A new construct with module wiring is one change plan: verify and undo
//! restore both files.

use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn plan_receipts(root: &Path) -> Vec<Value> {
    let dir = root.join(".rheo").join("plans").join("default");
    let mut paths: Vec<_> = fs::read_dir(&dir)
        .expect("plan receipts")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            serde_json::from_str(&fs::read_to_string(&path).expect("receipt")).expect("json")
        })
        .collect()
}

#[test]
fn a_new_rust_module_is_one_plan_that_verifies_and_undoes() {
    let dir = rheo_host::test_support::temp_crate(
        "construct-plan",
        &[
            (
                "Cargo.toml",
                &rheo_host::test_support::cargo_toml("construct_plan"),
            ),
            ("src/lib.rs", "//! crate root\n"),
        ],
    );
    let prompt = "add a function named join_tags(parts: &[&str]) -> String that returns the `parts` joined by comma in src/joined.rs";
    let output = Command::new(binary())
        .args(["-y", "--root"])
        .arg(&dir)
        .args(["-p", prompt])
        .output()
        .expect("construct");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    let joined = dir.join("src/joined.rs");
    assert!(joined.is_file(), "{stdout}{stderr}");
    let lib = fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert!(lib.contains("pub mod joined;"), "{lib}");
    let receipts = plan_receipts(&dir);
    let receipt = receipts
        .iter()
        .find(|value| value["status"] == "applied")
        .unwrap_or_else(|| panic!("no applied plan receipt: {receipts:?}"));
    let paths: Vec<&str> = receipt["files"]
        .as_array()
        .expect("files")
        .iter()
        .filter_map(|file| file["path"].as_str())
        .collect();
    assert!(paths.contains(&"src/joined.rs"), "{receipt}");
    assert!(paths.contains(&"src/lib.rs"), "{receipt}");
    assert_eq!(receipt["witness"]["outcome"], "passed", "{receipt}");
    let receipt_path = dir.join(".rheo/plans/default").join(format!(
        "{}.json",
        receipt["plan_id"].as_str().expect("plan id")
    ));
    let verify = Command::new(binary())
        .args([
            "receipt",
            "--verify",
            receipt_path.to_str().expect("receipt"),
        ])
        .output()
        .expect("verify");
    assert!(
        verify.status.success(),
        "{}{}",
        String::from_utf8_lossy(&verify.stdout),
        String::from_utf8_lossy(&verify.stderr)
    );
    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("dir"),
            "--session",
            "default",
        ])
        .output()
        .expect("undo");
    assert!(
        undo.status.success(),
        "{}{}",
        String::from_utf8_lossy(&undo.stdout),
        String::from_utf8_lossy(&undo.stderr)
    );
    assert!(!joined.exists(), "undo removes the new module");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("lib restored"),
        "//! crate root\n"
    );
    let _ = fs::remove_dir_all(&dir);
}
