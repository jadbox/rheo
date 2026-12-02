//! `simplify` is preview-first (decision 0162): the default prints the
//! optimizer's diff and writes nothing; `and save` writes
//! `<stem>.condensed.<ext>`; `and overwrite` is the gated in-place write.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rheo"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-preview-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(prompt: &str) -> (bool, String, String) {
    let output = Command::new(bin())
        .args(["ask", prompt])
        .output()
        .expect("run rheo ask");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

const RUST_LIB: &str = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";

const RUST_TEST: &str = "#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sums() {\n        assert_eq!(total(&[2, 3, 4]), 9);\n    }\n}\n";

fn rust_case(tag: &str, lib: &str) -> (PathBuf, PathBuf) {
    let root = temp_dir(tag);
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"case\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    let file = root.join("src/lib.rs");
    fs::write(&file, lib).unwrap();
    (root, file)
}

#[test]
fn a_preview_prints_the_diff_and_writes_nothing() {
    let (root, file) = rust_case("rust-preview", &format!("{RUST_LIB}{RUST_TEST}"));
    let before = fs::read(&file).unwrap();

    let (ok, stdout, stderr) = run(&format!("simplify {}", file.display()));
    assert!(ok, "{stderr}");
    assert!(stdout.contains("-     let mut sum = 0;"), "{stdout}");
    assert!(
        stdout.contains("+     values.iter().copied().sum()"),
        "{stdout}"
    );
    assert!(stdout.contains("`and save`"), "{stdout}");
    assert!(stdout.contains("`and overwrite`"), "{stdout}");

    assert_eq!(
        fs::read(&file).unwrap(),
        before,
        "the preview wrote the file"
    );
    let backup = file.with_file_name("lib.rs.rheo-backup");
    assert!(!backup.exists(), "the preview made a backup");
    let copy = file.with_file_name("lib.condensed.rs");
    assert!(!copy.exists(), "the preview made a condensed copy");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn save_writes_the_copy_and_leaves_the_source() {
    let (root, file) = rust_case("rust-save", &format!("{RUST_LIB}{RUST_TEST}"));
    let before = fs::read(&file).unwrap();

    let (ok, stdout, _) = run(&format!("simplify {} and save", file.display()));
    assert!(ok);
    let copy = file.with_file_name("lib.condensed.rs");
    assert!(
        stdout.contains(&format!("saved copy {}", copy.display())),
        "{stdout}"
    );
    assert_eq!(fs::read(&file).unwrap(), before, "the source moved");
    let saved = fs::read_to_string(&copy).unwrap();
    assert!(
        saved.contains("values.iter().copied().sum()"),
        "the copy is not the optimizer's splice: {saved}"
    );
    assert!(!file.with_file_name("lib.rs.rheo-backup").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn overwrite_writes_in_place_behind_the_test_gate() {
    let (root, file) = rust_case("rust-overwrite", &format!("{RUST_LIB}{RUST_TEST}"));

    let (ok, stdout, stderr) = run(&format!("simplify {} and overwrite", file.display()));
    assert!(ok, "{stdout}{stderr}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("values.iter().copied().sum()"), "{after}");
    assert!(file.with_file_name("lib.rs.rheo-backup").exists());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_canonical_file_says_so() {
    let (root, file) = rust_case(
        "rust-canonical",
        "pub fn add_one(x: i64) -> i64 {\n    x + 1\n}\n",
    );
    let before = fs::read(&file).unwrap();

    let (ok, stdout, _) = run(&format!("simplify {}", file.display()));
    assert!(ok);
    assert!(stdout.contains("already canonical"), "{stdout}");
    assert_eq!(fs::read(&file).unwrap(), before);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_law_witnessed_rewrite_is_shown_and_eligible() {
    // A line law witnesses its own splice, so the proposal is apply-eligible
    // without a test that names the body; the crate suite is the oracle.
    let (root, file) = rust_case("rust-uncovered", RUST_LIB);

    let (ok, stdout, _) = run(&format!("simplify {}", file.display()));
    assert!(ok);
    assert!(
        stdout.contains("+     values.iter().copied().sum()"),
        "{stdout}"
    );
    assert!(!stdout.contains("no covering test"), "{stdout}");
    assert_eq!(fs::read_to_string(&file).unwrap(), RUST_LIB);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_typescript_preview_is_a_diff_not_a_write() {
    let root = temp_dir("ts-preview");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("package.json"), "{\"type\":\"module\"}\n").unwrap();
    let file = root.join("src/a.ts");
    let source = "export function count(xs: string[]): number {\n  return xs.length;\n}\n\nexport function build(xs: string[]): { n: number } {\n  const n = count(xs);\n  return { n };\n}\n";
    fs::write(&file, source).unwrap();
    fs::write(
        root.join("src/a.test.ts"),
        "import test from 'node:test';\nimport assert from 'node:assert/strict';\nimport { build } from './a.ts';\ntest('build', () => { assert.deepEqual(build(['a']), { n: 1 }); });\n",
    )
    .unwrap();

    let (ok, stdout, stderr) = run(&format!("simplify {}", file.display()));
    assert!(ok, "{stderr}");
    assert!(stdout.contains("+   return { n: count(xs) };"), "{stdout}");
    assert_eq!(fs::read_to_string(&file).unwrap(), source);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_python_preview_runs_no_test_and_writes_nothing() {
    let root = temp_dir("py-preview");
    let file = root.join("math.py");
    let source = "def sum_of(values):\n    total = 0\n    for value in values:\n        total += value\n    return total\n";
    fs::write(&file, source).unwrap();
    fs::write(
        root.join("test_math.py"),
        "import unittest\n\nfrom math import sum_of\n\n\nclass TestMath(unittest.TestCase):\n    def test_sums(self):\n        self.assertEqual(sum_of([2, 3, 4]), 9)\n",
    )
    .unwrap();

    let (ok, stdout, stderr) = run(&format!("simplify {}", file.display()));
    assert!(ok, "{stderr}");
    assert!(stdout.contains("+     return sum(values)"), "{stdout}");
    assert_eq!(fs::read_to_string(&file).unwrap(), source);
    assert!(
        !root.join("__pycache__").exists(),
        "the preview ran the suite"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_python_save_writes_a_condensed_copy() {
    let root = temp_dir("py-save");
    let file = root.join("math.py");
    let source = "def sum_of(values):\n    total = 0\n    for value in values:\n        total += value\n    return total\n";
    fs::write(&file, source).unwrap();
    fs::write(
        root.join("test_math.py"),
        "import unittest\n\nfrom math import sum_of\n\n\nclass TestMath(unittest.TestCase):\n    def test_sums(self):\n        self.assertEqual(sum_of([2, 3, 4]), 9)\n",
    )
    .unwrap();

    let (ok, stdout, _) = run(&format!("simplify {} and save", file.display()));
    assert!(ok);
    assert_eq!(fs::read_to_string(&file).unwrap(), source);
    let copy = root.join("math.condensed.py");
    assert!(
        stdout.contains(&format!("saved copy {}", copy.display())),
        "{stdout}"
    );
    assert!(
        fs::read_to_string(&copy)
            .unwrap()
            .contains("return sum(values)")
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn optimize_has_the_same_modes_as_simplify() {
    // One intent, one mode table: preview by default, `and overwrite` writes.
    let (root, file) = rust_case("optimize-modes", &format!("{RUST_LIB}{RUST_TEST}"));
    let before = fs::read_to_string(&file).unwrap();

    let (ok, stdout, stderr) = run(&format!("optimize {}", file.display()));
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("proposed"), "{stdout}");
    assert_eq!(fs::read_to_string(&file).unwrap(), before);

    let (ok, stdout, stderr) = run(&format!("optimize {} and overwrite", file.display()));
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("rewritten"), "{stdout}");
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("values.iter().copied().sum()")
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_ts_rewrite_runs_the_declared_test_script_and_reverts_on_failure() {
    let Ok(node) = Command::new("node").arg("--version").output() else {
        eprintln!("skip: node not installed");
        return;
    };
    if !node.status.success() {
        eprintln!("skip: node not usable");
        return;
    }
    let root = temp_dir("ts-runner");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("package.json"),
        "{\"type\":\"module\",\"scripts\":{\"test\":\"node --test\"}}\n",
    )
    .unwrap();
    let file = root.join("src/a.ts");
    let source = "export function toDisplayName(id: string): string {\n  const segments = id.split(/[|\\/]/);\n  const candidate = segments.pop();\n  return candidate && candidate.trim().length > 0 ? candidate : id;\n}\n";
    fs::write(&file, source).unwrap();
    fs::write(
        root.join("src/a.test.ts"),
        "import { test } from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport { toDisplayName } from \"./a.ts\";\ntest(\"name\", () => assert.equal(toDisplayName(\"x|y\"), \"y\"));\n",
    )
    .unwrap();
    let output = Command::new(bin())
        .args(["ask", &format!("optimize {} and overwrite", file.display())])
        .output()
        .expect("optimize");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("id.split(/[|\\/]/).pop()"), "{after}");
    // The declared script is the oracle: `exit 1` reverts the rewrite.
    fs::write(&file, source).unwrap();
    fs::write(
        root.join("package.json"),
        "{\"type\":\"module\",\"scripts\":{\"test\":\"exit 1\"}}\n",
    )
    .unwrap();
    let output = Command::new(bin())
        .args(["ask", &format!("optimize {} and overwrite", file.display())])
        .output()
        .expect("optimize");
    assert_eq!(fs::read_to_string(&file).unwrap(), source, "reverted");
    assert!(!output.status.success(), "the failed oracle is an error");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_nested_method_and_its_outer_function_do_not_panic() {
    // A real Svelte rune file had a method nested in the returned object;
    // both were candidates over one span and the splice panicked. The preview
    // must prefer the inner, name the outer, and write nothing.
    let root = temp_dir("ts-nested");
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("package.json"), "{\"type\":\"module\"}\n").unwrap();
    let file = root.join("src/a.ts");
    let source = "export function outer() {\n  const inner = () => {\n    const x = 1;\n    return x;\n  };\n  return inner;\n}\n";
    fs::write(&file, source).unwrap();
    let (ok, _stdout, stderr) = run(&format!("optimize {}", file.display()));
    assert!(ok, "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert_eq!(fs::read_to_string(&file).unwrap(), source);
    let _ = fs::remove_dir_all(&root);
}
