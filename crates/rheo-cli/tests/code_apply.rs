//! Code compaction apply: preview, save a copy, never touch the original.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rheo-llm"))
}

fn temp_crate(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-code-apply-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"scratch\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        "use std::collections::HashMap;\n\nfn dead_helper() {}\n\npub fn live() -> u32 {\n    1\n}\n",
    )
    .unwrap();
    dir
}

#[test]
fn code_compaction_previews_then_saves_a_copy() {
    if Command::new("cargo").arg("--version").output().is_err() {
        eprintln!("skip: cargo not found");
        return;
    }
    let dir = temp_crate("copy");
    let original = dir.join("src/lib.rs");
    let before = fs::read_to_string(&original).unwrap();

    // 1. Preview only: a save option is printed, no copy exists.
    let preview = Command::new(bin())
        .args(["ask", "--root", dir.to_str().unwrap(), "compact dead code"])
        .output()
        .expect("preview");
    let stdout = String::from_utf8_lossy(&preview.stdout);
    assert!(preview.status.success(), "{stdout}");
    assert!(stdout.contains("--- proposed changes ---"), "{stdout}");
    assert!(
        stdout.contains("- use std::collections::HashMap;"),
        "{stdout}"
    );
    assert!(stdout.contains("save options: copy"), "{stdout}");
    assert!(!dir.join("src/lib.condensed.rs").exists());

    // 2. "and save" writes a copy; the original is byte-identical.
    let saved = Command::new(bin())
        .args([
            "ask",
            "--root",
            dir.to_str().unwrap(),
            "compact dead code and save",
        ])
        .output()
        .expect("save");
    let stdout = String::from_utf8_lossy(&saved.stdout);
    assert!(saved.status.success(), "{stdout}");
    assert!(stdout.contains("saved copy:"), "{stdout}");
    let copy = dir.join("src/lib.condensed.rs");
    assert!(copy.is_file(), "copy should exist");
    let copied = fs::read_to_string(&copy).unwrap();
    assert!(
        !copied.contains("use std::collections::HashMap;"),
        "{copied}"
    );
    assert!(copied.contains("pub fn live"), "{copied}");
    assert_eq!(fs::read_to_string(&original).unwrap(), before);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn code_compaction_overwrite_is_reversible_with_undo() {
    if Command::new("cargo").arg("--version").output().is_err() {
        eprintln!("skip: cargo not found");
        return;
    }
    let dir = temp_crate("overwrite");
    let original = dir.join("src/lib.rs");
    let before = fs::read_to_string(&original).unwrap();

    let applied = Command::new(bin())
        .args([
            "ask",
            "--root",
            dir.to_str().unwrap(),
            "compact dead code and overwrite",
        ])
        .output()
        .expect("overwrite");
    let stdout = String::from_utf8_lossy(&applied.stdout);
    assert!(applied.status.success(), "{stdout}");
    assert!(stdout.contains("applied:"), "{stdout}");
    let after = fs::read_to_string(&original).unwrap();
    assert!(!after.contains("use std::collections::HashMap;"), "{after}");

    let undo = Command::new(bin())
        .args([
            "undo",
            "--root",
            dir.to_str().unwrap(),
            "--session",
            "default",
        ])
        .output()
        .expect("undo");
    let undo_out = String::from_utf8_lossy(&undo.stdout);
    assert!(undo.status.success(), "{undo_out}");
    assert_eq!(fs::read_to_string(&original).unwrap(), before);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_failing_test_rolls_back_an_in_place_edit() {
    if Command::new("cargo").arg("--version").output().is_err() {
        eprintln!("skip: cargo not found");
        return;
    }
    let dir = temp_crate("rollback");
    let original = dir.join("src/lib.rs");
    let before = fs::read_to_string(&original).unwrap();
    let mut broken = before.clone();
    broken.push_str("\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn fails() {\n        assert!(false);\n    }\n}\n");
    fs::write(&original, &broken).unwrap();

    let applied = Command::new(bin())
        .args([
            "ask",
            "--root",
            dir.to_str().unwrap(),
            "compact dead code and overwrite",
        ])
        .output()
        .expect("overwrite");
    let stderr = String::from_utf8_lossy(&applied.stderr);
    assert!(
        !applied.status.success(),
        "{}",
        String::from_utf8_lossy(&applied.stdout)
    );
    assert!(stderr.contains("cargo test failed"), "{stderr}");
    assert_eq!(fs::read_to_string(&original).unwrap(), broken);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn code_compaction_json_reports_the_proposed_edits() {
    if Command::new("cargo").arg("--version").output().is_err() {
        eprintln!("skip: cargo not found");
        return;
    }
    let dir = temp_crate("json");
    let output = Command::new(bin())
        .args([
            "ask",
            "--root",
            dir.to_str().unwrap(),
            "compact dead code",
            "--json",
        ])
        .output()
        .expect("json");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid json");
    assert_eq!(parsed["intent"], "Compact");
    assert!(
        parsed["proposed_edits"].as_u64().unwrap_or(0) >= 1,
        "{stdout}"
    );
    assert!(
        parsed["preview"].as_str().unwrap_or("").contains("HashMap"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}
