//! One adapter registry: every verb asks it, and a source the reader cannot
//! read is named instead of silently omitted.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-caps-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ask(question: &str, dir: Option<&Path>) -> (String, String, Option<i32>) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rheo"));
    command.arg("ask").arg(question);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let output = command.output().expect("run");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code(),
    )
}

const GO: &str = "package main\n\nfunc top(scores []int) int {\n\treturn scores[0]\n}\n";
const RUST: &str = "pub fn add(a: i64, b: i64) -> i64 {\n    a + b\n}\n";
const PYTHON: &str = "def deposit(amount):\n    return amount\n";

#[test]
fn a_directory_audit_names_go_and_still_explains_rust() {
    let dir = fixture("go-rust");
    fs::write(dir.join("lib.rs"), RUST).unwrap();
    fs::write(dir.join("stats.go"), GO).unwrap();
    let (stdout, stderr, code) = ask(&format!("audit {}", dir.display()), None);
    assert_eq!(code, Some(1), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("lib.rs: 1 functions, 1 explained"),
        "{stdout}"
    );
    assert!(stdout.contains("stats.go"), "{stdout}");
    assert!(stdout.contains("no `read` pass for Go"), "{stdout}");
    assert!(stdout.contains("Go has no adapter yet"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_go_only_directory_audit_fails_on_zero_functions() {
    let dir = fixture("go-only");
    fs::write(dir.join("stats.go"), GO).unwrap();
    let (stdout, stderr, code) = ask(&format!("audit {}", dir.display()), None);
    assert_eq!(code, Some(1), "{stdout:?} {stderr:?}");
    assert!(stdout.contains("stats.go"), "{stdout}");
    assert!(stdout.contains("total: 0 functions"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn python_check_and_optimize_name_the_reader_not_a_missing_adapter() {
    let dir = fixture("python");
    let file = dir.join("account.py");
    fs::write(&file, PYTHON).unwrap();

    // `check` is a Python pass now: the report names each body it cannot
    // re-emit, not a missing adapter.
    let (stdout, stderr, _) = ask(&format!("check {}", file.display()), None);
    assert!(!stderr.contains("has no Python pass"), "{stderr}");
    assert!(!stderr.contains("no adapter"), "{stderr}");
    assert!(stdout.contains("functions,"), "{stdout}");

    // `optimize` is a Python pass now: a value body is already canonical.
    let (stdout, stderr, code) = ask(&format!("optimize {}", file.display()), None);
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    // `optimize` is the same intent as `simplify`: a preview by default.
    assert!(
        stdout.contains("already canonical") || stdout.contains("0 rewrites proposed"),
        "{stdout}"
    );
    assert!(!stderr.contains("no adapter"), "{stderr}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_go_explain_names_the_missing_verb_instead_of_circling_to_audit() {
    let dir = fixture("go-explain");
    let file = dir.join("stats.go");
    fs::write(&file, GO).unwrap();
    let (stdout, stderr, code) = ask(&format!("explain {}:top", file.display()), None);
    let text = format!("{stdout}{stderr}");
    assert_ne!(code, Some(0), "{text}");
    assert!(text.contains("no `read` pass for Go"), "{text}");
    assert!(!text.contains("audit prompt"), "{text}");
    let _ = fs::remove_dir_all(dir);
}
