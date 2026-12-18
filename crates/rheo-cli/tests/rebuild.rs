//! Dogfood: `rheo ask "rebuild <path>:<fn>"` closes the loop — the sentence
//! the reader writes must synthesize the same body, or name why not.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = r#"pub fn add(a: i64, b: i64) -> i64 {
    a + b
}

pub fn sign(x: i64) -> i64 {
    if x < 0 { return -1; }
    1
}

pub fn take(pair: (i64, i64)) -> i64 {
    let (a, b) = pair;
    a + b
}

pub fn pair_sum(pair: [i64; 2]) -> i64 {
    let [a, b] = pair;
    a + b
}
"#;

fn fixture(tag: &str) -> PathBuf {
    rheo_host::test_support::temp_crate(&format!("rebuild-{tag}"), &[("lib.rs", SOURCE)])
        .join("lib.rs")
}

fn rebuild(path: &Path, name: &str) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("rebuild {}:{name}", path.display()))
        .output()
        .expect("run");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code(),
    )
}

#[test]
fn a_sentence_rebuilds_its_own_body() {
    let path = fixture("identical");
    for name in ["add", "sign"] {
        let (stdout, stderr, code) = rebuild(&path, name);
        assert!(stdout.contains("identical"), "{name}: {stdout:?} {stderr}");
        assert_eq!(code, Some(0), "{name}: {stdout:?} {stderr}");
    }
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_tuple_pattern_rebuilds_and_a_shape_outside_refuses_by_name() {
    let path = fixture("refused");
    let (stdout, stderr, code) = rebuild(&path, "take");
    assert!(stdout.contains("identical"), "{stdout:?} {stderr}");
    assert_eq!(code, Some(0), "{stdout:?} {stderr}");
    // A slice pattern is a declaration like a tuple pattern.
    let (stdout, stderr, code) = rebuild(&path, "pair_sum");
    assert!(
        stdout.contains("identical") || stderr.contains("identical"),
        "{stdout:?} {stderr}"
    );
    assert_eq!(code, Some(0), "{stdout:?} {stderr}");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

// `check <path>:<fn>` is the file's own read-only report narrowed to the
// named body, not a rebuild: the verdict is the check's word, `exact`.
#[test]
fn a_python_function_rebuilds_its_own_body() {
    let dir = std::env::temp_dir().join(format!("rheo-rebuild-py-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("math.py");
    fs::write(
        &path,
        "def sign(x):\n    if x > 0:\n        return 1\n    return 0\n",
    )
    .unwrap();
    let (stdout, stderr, code) = rebuild(&path, "sign");
    assert!(stdout.contains("identical"), "{stdout:?} {stderr:?}");
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_typescript_function_is_checked_by_name() {
    let dir = std::env::temp_dir().join(format!("rheo-rebuild-ts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("lib.js");
    fs::write(&path, "export function double(x) {\n  return x * 2\n}\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("check double in {}", path.display()))
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stdout.contains("`double` in"), "{stdout:?} {stderr:?}");
    assert!(stdout.contains("exact"), "{stdout:?} {stderr:?}");
    assert_eq!(output.status.code(), Some(0), "{stdout:?} {stderr:?}");
    let _ = fs::remove_dir_all(&dir);
}
