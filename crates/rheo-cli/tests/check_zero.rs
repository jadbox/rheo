//! `rheo ask "check <dir>"`: a directory that reads no function body is not
//! a clean directory. A zero count and a directory of exact bodies used to
//! share exit 0.

use std::fs;
use std::process::Command;

#[test]
fn a_directory_with_no_read_body_refuses() {
    let dir = std::env::temp_dir().join(format!("rheo-check-zero-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // A macro-only crate: a valid Rust file that declares no function.
    fs::write(
        dir.join("lib.rs"),
        "macro_rules! pick {\n    ($a:expr) => { $a };\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("check {}", dir.display()))
        .output()
        .expect("run");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("0 function bodies"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_directory_with_read_bodies_passes() {
    let dir = std::env::temp_dir().join(format!("rheo-check-one-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("lib.rs"),
        "pub fn double(value: u32) -> u32 {\n    value * 2\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("check {}", dir.display()))
        .output()
        .expect("run");
    assert!(output.status.success(), "{output:?}");
    let _ = fs::remove_dir_all(&dir);
}
