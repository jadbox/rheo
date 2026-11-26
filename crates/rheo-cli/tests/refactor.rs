//! LSP-assisted refactoring: a rename must update the definition and every
//! reference, then compile. The plan comes from rust-analyzer, not from string
//! matching, so a missed or extra edit is a real failure.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn rust_analyzer_available() -> bool {
    Command::new("rust-analyzer")
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-refactor-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"refactor\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    std::fs::write(
        dir.join("src/lib.rs"),
        "pub fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n\npub fn call_it() -> i32 {\n    let x = add(1, 2);\n    add(x, 3)\n}\n",
    )
    .expect("lib");
    dir
}

fn check(dir: &Path) -> bool {
    Command::new("cargo")
        .arg("check")
        .arg("--quiet")
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[test]
fn rename_updates_the_definition_and_every_reference() {
    if !rust_analyzer_available() {
        eprintln!("skip: rust-analyzer not found");
        return;
    }
    let dir = scratch("rename");
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let mut child = Command::new(binary)
        .arg("-p")
        .arg("rename add to sum in src/lib.rs")
        .arg("--root")
        .arg(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(b"y\n")
        .expect("approve");
    let output = child.wait_with_output().expect("wait");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let source = std::fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert!(source.contains("pub fn sum(a: i32, b: i32)"), "{source}");
    assert!(!source.contains("add(1, 2)"), "{source}");
    assert!(
        source.contains("sum(1, 2)") && source.contains("sum(x, 3)"),
        "{source}"
    );
    assert!(check(&dir), "renamed crate must compile");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn extract_splits_a_block_into_a_function() {
    if !rust_analyzer_available() {
        eprintln!("skip: rust-analyzer not found");
        return;
    }
    let dir = scratch("extract");
    std::fs::write(
        dir.join("src/lib.rs"),
        "pub fn total(items: &[i32]) -> i32 {\n    let mut sum = 0;\n    for item in items {\n        sum += *item;\n    }\n    sum\n}\n",
    )
    .expect("lib");
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let mut child = Command::new(binary)
        .arg("-p")
        .arg("extract lines 3-5 of src/lib.rs into a function")
        .arg("--root")
        .arg(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child
        .stdin
        .as_mut()
        .expect("stdin")
        .write_all(b"y\n")
        .expect("approve");
    let output = child.wait_with_output().expect("wait");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let source = std::fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    assert_eq!(
        source.matches("fn ").count(),
        2,
        "one definition and one extracted function: {source}"
    );
    assert!(check(&dir), "split crate must compile");
    let _ = std::fs::remove_dir_all(&dir);
}
