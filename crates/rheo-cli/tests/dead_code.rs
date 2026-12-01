//! `audit --dead-code`: a read-only, evidence-bearing candidate report.

use std::fs;
use std::process::Command;

#[test]
fn dead_code_names_an_unreferenced_function() {
    let dir = std::env::temp_dir().join(format!("rheo-dead-code-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("lib.rs"),
        // `pub` is the crate's API surface, a test attribute is the harness, and
        // a proc-macro test is the harness too: none is a dead candidate. A
        // private function nobody calls is.
        "pub fn used() -> i64 {\n    1\n}\n\npub fn api_only() -> i64 {\n    9\n}\n\nfn unused() -> i64 {\n    2\n}\n\nfn caller() -> i64 {\n    used()\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("audit --dead-code {}", dir.display()))
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("lib.rs:unused  candidate"), "{stdout}");
    assert!(!stdout.contains("lib.rs:used  candidate"), "{stdout}");
    assert!(!stdout.contains("lib.rs:api_only  candidate"), "{stdout}");
    assert!(stdout.contains("unreferenced candidate"), "{stdout}");
    // No manifest above a temp dir: the report says it is the name scan.
    assert!(stdout.contains("name scan"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn compact_over_a_code_path_names_the_precise_verbs() {
    let dir = std::env::temp_dir().join(format!("rheo-compact-refuse-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lib.rs");
    fs::write(&file, "pub fn one() -> i64 {\n    1\n}\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("compact {}", file.display()))
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("simplify"), "{stderr}");
    assert!(stderr.contains("audit --dead-code"), "{stderr}");
    let _ = fs::remove_dir_all(dir);
}
