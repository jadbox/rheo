//! `write` keeps a function when the crate's suite was already failing, and
//! reverts only a *new* failure: a user fills a crate one function at a time.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = r#"pub fn total(values: &[i64]) -> i64 { 0 }

pub fn biggest(values: &[i64]) -> i64 { 0 }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals() {
        assert_eq!(total(&[1, 2, 3]), 6);
    }

    #[test]
    fn biggest_one() {
        assert_eq!(biggest(&[1, 9, 4]), 9);
    }
}
"#;

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-write-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"probe-gate\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(dir.join("src/lib.rs"), SOURCE).unwrap();
    dir
}

fn write(dir: &Path, name: &str, sentence: &str) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!(
            "write {}:{} from \"{}\"",
            dir.join("src/lib.rs").display(),
            name,
            sentence
        ))
        .output()
        .expect("run");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code(),
    )
}

#[test]
fn a_stub_failing_elsewhere_does_not_block_the_write() {
    let dir = fixture("pre");
    let (stdout, stderr, code) = write(&dir, "total", "returns the sum of values");
    assert!(stdout.contains("wrote total"), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("1 pre-existing failing test"),
        "{stdout:?} {stderr:?}"
    );
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_write_that_adds_a_failure_is_reverted() {
    let dir = fixture("new");
    // The target test passes (6); a count returns 3, a new failure.
    let source = SOURCE.replacen(
        "pub fn total(values: &[i64]) -> i64 { 0 }",
        "pub fn total(values: &[i64]) -> i64 { 6 }",
        1,
    );
    fs::write(dir.join("src/lib.rs"), source).unwrap();
    // A literal 3 is not the 6 the test expects. (A max is now partial:
    // `-> i64` cannot hold `Option<i64>`, so it refuses before writing.)
    let (stdout, stderr, code) = write(&dir, "total", "returns 3");
    assert!(
        stderr.contains("new failing tests"),
        "{stdout:?} {stderr:?}"
    );
    assert_eq!(code, Some(3), "{stdout:?} {stderr:?}");
    let body = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
    assert!(
        body.contains("pub fn total(values: &[i64]) -> i64 { 6 }"),
        "{body}"
    );
    let _ = fs::remove_dir_all(&dir);
}

const TS_LIB: &str = r#"export function label(kind: string): string {
  if (kind === "a") {
    return "first";
  }
  return "other";
}

export function size(n: number): number {
  return 0;
}
"#;

const TS_TEST: &str = r#"import test from "node:test";
import assert from "node:assert/strict";
import { label, size } from "./lib.ts";

test("label", () => {
  assert.equal(label("a"), "first");
});

test("size", () => {
  assert.equal(size(3), 6);
});
"#;

fn ts_fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-edit-ts-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("package.json"), "{\"type\":\"module\"}").unwrap();
    fs::write(dir.join("src/lib.ts"), TS_LIB).unwrap();
    fs::write(dir.join("src/lib.test.ts"), TS_TEST).unwrap();
    dir
}

fn edit(dir: &Path, name: &str, old: &str, new: &str) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!(
            "edit {}:{} with '{}' -> '{}'",
            dir.join("src/lib.ts").display(),
            name,
            old,
            new
        ))
        .output()
        .expect("run");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code(),
    )
}

#[test]
fn a_ts_edit_with_a_stub_failing_elsewhere_is_kept() {
    let dir = ts_fixture("pre");
    let (stdout, stderr, code) = edit(&dir, "label", "\"other\"", "\"misc\"");
    assert!(stdout.contains("edited label"), "{stdout:?} {stderr:?}");
    assert!(
        stdout.contains("1 pre-existing failing test"),
        "{stdout:?} {stderr:?}"
    );
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_ts_edit_that_adds_a_failure_is_reverted() {
    let dir = ts_fixture("new");
    let (stdout, stderr, code) = edit(&dir, "label", "\"first\"", "\"primary\"");
    assert!(
        stderr.contains("new failing tests"),
        "{stdout:?} {stderr:?}"
    );
    assert_eq!(code, Some(3), "{stdout:?} {stderr:?}");
    let body = fs::read_to_string(dir.join("src/lib.ts")).unwrap();
    assert!(body.contains("return \"first\";"), "{body}");
    let _ = fs::remove_dir_all(&dir);
}
