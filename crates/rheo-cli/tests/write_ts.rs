//! `write` for TypeScript: the sentence law, the splice, and the package
//! test as the oracle.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SOURCE: &str = r#"export function skipSpaces(text: string): number {
  return 2;
}
"#;

const TEST: &str = r#"import test from "node:test";
import assert from "node:assert/strict";
import { skipSpaces } from "./lib.ts";

test("skipSpaces", () => {
  assert.equal(skipSpaces("  x"), 2);
});
"#;

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-write-ts-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("package.json"), "{\"type\":\"module\"}\n").unwrap();
    fs::write(dir.join("src/lib.ts"), SOURCE).unwrap();
    fs::write(dir.join("src/lib.test.ts"), TEST).unwrap();
    dir
}

#[test]
fn a_quoted_typescript_tail_infers_its_signature() {
    if Command::new("tsc").arg("--version").output().is_err() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("tsc is required for the TypeScript construct test");
        }
        return;
    }
    let dir = fixture("quoted-infer");
    let file = dir.join("src/lib.ts");
    let prompt = format!(
        "add a function named positives that returns `xs.filter((x) => x > 0).length` to {}",
        file.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(&prompt)
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("export function positives(xs: number[]): number"),
        "{text}"
    );
    assert!(text.contains("xs.filter((x) => x > 0).length"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_typescript_function_is_written_from_its_sentence() {
    if Command::new("node").arg("--version").output().is_err() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("node is required for the TypeScript write test");
        }
        return;
    }
    let dir = fixture("write");
    let sentence = r#"`skipSpaces` binds `index` to `0`; while `index < text.length` [when `!/\s/.test(text[index])`, then `break`; adds `1` to `index`]; returns `index`."#;
    let prompt = format!(
        "write {}:skipSpaces from \"{sentence}\"",
        dir.join("src/lib.ts").display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(prompt)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stdout.contains("wrote skipSpaces"), "{stdout:?} {stderr:?}");
    let body = fs::read_to_string(dir.join("src/lib.ts")).unwrap();
    assert!(body.contains("while (index < text.length) {"), "{body}");
    assert!(body.contains("index += 1;"), "{body}");
    // The package test is the oracle: it must pass with the written body.
    let tests = Command::new("node")
        .arg("--test")
        .current_dir(&dir)
        .output()
        .expect("node --test");
    assert!(
        tests.status.success(),
        "{}{}",
        String::from_utf8_lossy(&tests.stdout),
        String::from_utf8_lossy(&tests.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_failing_package_test_reverts_the_typescript_write() {
    if Command::new("node").arg("--version").output().is_err() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("node is required for the TypeScript write test");
        }
        return;
    }
    let dir = fixture("revert");
    // The stub passes the package test; the written body does not, so the
    // write must revert.
    let prompt = format!(
        "write {}:skipSpaces from \"`skipSpaces` returns `0`.\"",
        dir.join("src/lib.ts").display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(prompt)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("write reverted") || stdout.contains("write reverted"),
        "{stdout:?} {stderr:?}"
    );
    let body = fs::read_to_string(dir.join("src/lib.ts")).unwrap();
    assert_eq!(body, SOURCE, "the file was not restored");
    let _ = fs::remove_dir_all(&dir);
}
