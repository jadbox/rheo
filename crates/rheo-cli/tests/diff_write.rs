//! `heal --diff PATCH --goal CLAIM --write`: the multi-file write. The read-only
//! receipt is the gate; the write runs the crate suite, keeps the tests and
//! reverts the production for the red-before, then copies back.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rheo-diffwrite-{name}-{}", std::process::id()))
}

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git")
}

fn repo(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"diff_write_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    for (path, content) in files {
        let path = dir.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(path, content).expect("file");
    }
    assert!(git(&dir, &["init", "-q"]).status.success());
    assert!(git(&dir, &["add", "."]).status.success());
    assert!(
        git(
            &dir,
            &[
                "-c",
                "user.email=fixture@example.com",
                "-c",
                "user.name=fixture",
                "commit",
                "-q",
                "-m",
                "base",
            ],
        )
        .status
        .success()
    );
    dir
}

fn py_repo(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    for (path, content) in files {
        let path = dir.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(path, content).expect("file");
    }
    assert!(git(&dir, &["init", "-q"]).status.success());
    assert!(git(&dir, &["add", "."]).status.success());
    assert!(
        git(
            &dir,
            &[
                "-c",
                "user.email=fixture@example.com",
                "-c",
                "user.name=fixture",
                "commit",
                "-q",
                "-m",
                "base",
            ],
        )
        .status
        .success()
    );
    dir
}

fn patch_after(dir: &Path, edit: impl FnOnce()) -> String {
    edit();
    let _ = git(dir, &["add", "-N", "."]);
    let output = git(dir, &["diff"]);
    let _ = git(dir, &["reset", "-q"]);
    let _ = git(dir, &["checkout", "--", "."]);
    let _ = git(dir, &["clean", "-fdq"]);
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn heal(dir: &Path, patch: &str, goal: Option<&str>, write: bool) -> (Option<i32>, String) {
    heal_with_suite(dir, patch, goal, write, None)
}

fn heal_check(dir: &Path, patch: &str) -> (Option<i32>, String) {
    heal_full(dir, patch, None, false, None, true)
}

fn heal_with_suite(
    dir: &Path,
    patch: &str,
    goal: Option<&str>,
    write: bool,
    suite: Option<&str>,
) -> (Option<i32>, String) {
    heal_full(dir, patch, goal, write, suite, false)
}

fn heal_full(
    dir: &Path,
    patch: &str,
    goal: Option<&str>,
    write: bool,
    suite: Option<&str>,
    check: bool,
) -> (Option<i32>, String) {
    let path = dir.join("change.patch");
    fs::write(&path, patch).expect("patch");
    let mut command = Command::new(binary());
    command.args([
        "heal",
        "--diff",
        path.to_str().expect("patch"),
        "--root",
        dir.to_str().expect("root"),
    ]);
    if let Some(goal) = goal {
        command.args(["--goal", goal]);
    }
    if let Some(suite) = suite {
        command.args(["--test", suite]);
    }
    if check {
        command.arg("--check");
    }
    if write {
        command.arg("--write");
    }
    let output = command.output().expect("heal");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr),
    )
}

#[test]
fn a_test_only_patch_with_a_goal_names_the_coverage_reason() {
    let before = "#[test]\nfn smoke() {\n    assert_eq!(diff_write_fixture::f(), 1);\n}\n";
    let after = "#[test]\nfn smoke() {\n    assert_eq!(diff_write_fixture::f() + 0, 1);\n}\n";
    let dir = repo(
        "test-only-goal",
        &[
            ("src/lib.rs", "pub fn f() -> i64 {\n    1\n}\n"),
            ("tests/smoke.rs", before),
        ],
    );
    let patch = patch_after(&dir, || {
        fs::write(dir.join("tests/smoke.rs"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, Some("make the test stronger"), true);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("no production function"), "{output}");
    assert!(output.contains("omit --goal"), "{output}");
    assert!(!output.contains("names no changed function ()"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_changed_integration_test_skips_an_unrelated_failing_lib_test() {
    let before = "pub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn broken() {\n        assert!(false);\n    }\n}\n";
    let after = "pub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn broken() {\n        assert!(false);\n    }\n}\n";
    let test_before = "#[test]\nfn smoke() {\n    assert_eq!(diff_write_fixture::f(), 1);\n}\n";
    let test_after = "#[test]\nfn smoke() {\n    assert_eq!(diff_write_fixture::f(), 2);\n}\n";
    let dir = repo(
        "spot-scope",
        &[("src/lib.rs", before), ("tests/smoke.rs", test_before)],
    );
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
        fs::write(dir.join("tests/smoke.rs"), test_after).expect("test after");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("--test smoke"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn deleting_an_unused_top_level_function_writes_with_a_weak_oracle() {
    let before =
        "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\npub fn unused() -> i64 {\n    2\n}\n";
    let after = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n";
    let dir = repo("delete-unused", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let path = dir.join("change.patch");
    fs::write(&path, &patch).expect("patch");
    let output = Command::new(binary())
        .args([
            "heal",
            "--diff",
            path.to_str().expect("patch"),
            "--root",
            dir.to_str().expect("root"),
            "--red-before",
            "optional",
            "--write",
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("red: weak (no covering test)"), "{text}");
    assert!(!text.contains("not inside a function"), "{text}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_stale_hunk_count_is_recounted() {
    let before = "pub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(), 1);\n    }\n}\n";
    let after = "pub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        assert_eq!(super::f(), 2);\n    }\n}\n";
    let dir = repo("recount", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let stale: String = patch
        .lines()
        .map(|line| {
            if line.starts_with("@@ ") {
                "@@ -1,99 +1,99 @@".to_string()
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let (code, output) = heal(&dir, &stale, Some("returns 2"), true);
    assert_eq!(code, Some(0), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_multi_file_unified_patch_without_diff_git_headers_applies() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(), 1);\n    }\n}\n";
    let other_before = "/// Returns 1.\npub fn g() -> i64 {\n    1\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        assert_eq!(super::f(), 2);\n    }\n}\n";
    let other_after = "/// Returns 2.\npub fn g() -> i64 {\n    2\n}\n";
    let dir = repo(
        "bare-headers",
        &[("src/lib.rs", before), ("src/other.rs", other_before)],
    );
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
        fs::write(dir.join("src/other.rs"), other_after).expect("after other");
    });
    let bare = patch
        .lines()
        .filter(|line| !line.starts_with("diff --git ") && !line.starts_with("index "))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n\n";
    let (code, output) = heal_check(&dir, &bare);
    assert_eq!(code, Some(0), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_new_integration_test_file_is_created() {
    let dir = repo(
        "new-integration-test",
        &[("src/lib.rs", "pub fn f() -> i64 {\n    1\n}\n")],
    );
    let target = dir.join("tests/smoke.rs");
    let proposal = dir.join("smoke.rs");
    fs::write(
        &proposal,
        "#[test]\nfn smoke() {\n    assert_eq!(diff_write_fixture::f(), 1);\n}\n",
    )
    .expect("proposal");
    let output = Command::new(binary())
        .args([
            "heal",
            target.to_str().expect("target"),
            "--from",
            proposal.to_str().expect("proposal"),
            "--write",
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("coverage"), "{text}");
    assert!(target.is_file(), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_integration_test_is_a_coverage_write() {
    let before = "pub fn f() -> i64 {\n    1\n}\n";
    let test_before = "#[test]\nfn smoke() {\n    assert_eq!(diff_write_fixture::f(), 1);\n}\n";
    let test_after = "#[test]\nfn smoke() {\n    assert_eq!(diff_write_fixture::f() + 0, 1);\n}\n";
    let dir = repo(
        "integration-test",
        &[("src/lib.rs", before), ("tests/smoke.rs", test_before)],
    );
    let patch = patch_after(&dir, || {
        fs::write(dir.join("tests/smoke.rs"), test_after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("coverage"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("tests/smoke.rs")).expect("read"),
        test_after
    );
    let receipts = dir.join(".rheo").join("heal");
    let receipt_path = fs::read_dir(&receipts)
        .expect("receipt dir")
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "json"))
        .expect("heal receipt");
    let receipt: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&receipt_path).expect("receipt"))
            .expect("receipt json");
    assert_eq!(
        receipt["worktree_witness"]["red_before"], "not-required",
        "{receipt}"
    );
    assert_eq!(
        receipt["worktree_witness"]["outcome"], "passed",
        "{receipt}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_goal_that_names_no_changed_function_lists_the_names() {
    let before = "pub fn alpha() -> i64 {\n    1\n}\n\npub fn beta() -> i64 {\n    1\n}\n";
    let after = "pub fn alpha() -> i64 {\n    2\n}\n\npub fn beta() -> i64 {\n    2\n}\n";
    let dir = repo("goal-names", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, Some("make the number bigger"), true);
    assert_eq!(code, Some(1), "{output}");
    assert!(
        output.contains("names no changed function (alpha, beta)"),
        "{output}"
    );
    assert!(output.contains("name it in the goal"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_one_file_patch_is_written() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(), 1);\n    }\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        assert_eq!(super::f(), 2);\n    }\n}\n";
    let dir = repo("one", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, Some("returns 2"), true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("red: assert"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    assert!(dir.join(".rheo").join("proposal").is_dir(), "{output}");
    let receipts = dir.join(".rheo").join("heal");
    let receipt_path = fs::read_dir(&receipts)
        .expect("receipt dir")
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "json"))
        .expect("heal receipt");
    let receipt: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&receipt_path).expect("receipt"))
            .expect("receipt json");
    assert_eq!(receipt["semantics"], "diff/v1", "{receipt}");
    assert_eq!(
        receipt["worktree_witness"]["outcome"], "passed",
        "{receipt}"
    );
    assert_eq!(
        receipt["worktree_witness"]["red_before"], "confirmed",
        "{receipt}"
    );
    assert_eq!(
        receipt["worktree_witness"]["red_compile"], false,
        "{receipt}"
    );
    assert!(receipt["snapshot_before"].as_str().is_some(), "{receipt}");
    assert!(receipt["snapshot_after"].as_str().is_some(), "{receipt}");
    assert_eq!(receipt["witness"]["outcome"], "passed", "{receipt}");
    let plan_receipt = receipt["plan_receipt"].as_str().expect("plan receipt");
    let verify = Command::new(binary())
        .args(["receipt", "--verify", plan_receipt])
        .output()
        .expect("verify");
    assert!(
        verify.status.success(),
        "{}",
        String::from_utf8_lossy(&verify.stdout)
    );
    assert!(dir.join(".rheo/.gitignore").is_file(), "{output}");
    let status =
        String::from_utf8_lossy(&git(&dir, &["status", "--porcelain"]).stdout).into_owned();
    assert!(!status.contains(".rheo"), "{status}");
    let test = Command::new("cargo")
        .args(["test", "-q"])
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    assert!(test.status.success(), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_multi_file_patch_adds_the_test() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n";
    let test =
        "use diff_write_fixture::f;\n\n#[test]\nfn f_is_two() {\n    assert_eq!(f(), 2);\n}\n";
    let dir = repo("multi", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
        fs::create_dir_all(dir.join("tests")).expect("tests");
        fs::write(dir.join("tests/check.rs"), test).expect("test");
    });
    let (code, output) = heal(&dir, &patch, Some("returns 2"), true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("red: assert"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    assert_eq!(
        fs::read_to_string(dir.join("tests/check.rs")).expect("test"),
        test
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_patch_is_written_after_green_and_red() {
    let before = "def total(values):\n    return len(values)\n\n\ndef sign(x):\n    if x > 0:\n        return 1\n    return 0\n";
    let after = "def total(values):\n    return sum(values)\n\n\ndef sign(x):\n    if x > 0:\n        return 1\n    return 0\n";
    let test_before = "import unittest\nfrom mathx import total\n\n\nclass TestTotal(unittest.TestCase):\n    def test_total(self):\n        self.assertEqual(total([1, 2, 3]), 3)\n";
    let test_after = "import unittest\nfrom mathx import total\n\n\nclass TestTotal(unittest.TestCase):\n    def test_total(self):\n        self.assertEqual(total([1, 2, 3]), 6)\n";
    let dir = py_repo(
        "python",
        &[("mathx.py", before), ("test_mathx.py", test_before)],
    );
    let patch = patch_after(&dir, || {
        fs::write(dir.join("mathx.py"), after).expect("after");
        fs::write(dir.join("test_mathx.py"), test_after).expect("test after");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("red: assert"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("mathx.py")).expect("read"),
        after
    );
    assert_eq!(
        fs::read_to_string(dir.join("test_mathx.py")).expect("read test"),
        test_after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_typescript_patch_is_written_after_green_and_red() {
    if Command::new("node").arg("--version").output().is_err() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("node is required for the TypeScript diff test");
        }
        return;
    }
    let before = "export function total(values: number[]): number {\n  return values.length;\n}\n";
    let after = "export function total(values: number[]): number {\n  return values.reduce((sum, value) => sum + value, 0);\n}\n";
    let test_before = "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport { total } from \"./lib.ts\";\n\ntest(\"total\", () => {\n  assert.equal(total([1, 2, 3]), 3);\n});\n";
    let test_after = "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport { total } from \"./lib.ts\";\n\ntest(\"total\", () => {\n  assert.equal(total([1, 2, 3]), 6);\n});\n";
    let dir = py_repo(
        "typescript",
        &[
            ("package.json", "{\"type\":\"module\"}\n"),
            ("lib.ts", before),
            ("lib.test.ts", test_before),
        ],
    );
    let patch = patch_after(&dir, || {
        fs::write(dir.join("lib.ts"), after).expect("after");
        fs::write(dir.join("lib.test.ts"), test_after).expect("test after");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(0), "{output}");
    assert!(
        output.contains("node --test --test-reporter=tap"),
        "{output}"
    );
    assert!(output.contains("red: assert"), "{output}");
    assert_eq!(fs::read_to_string(dir.join("lib.ts")).expect("read"), after);
    assert_eq!(
        fs::read_to_string(dir.join("lib.test.ts")).expect("read test"),
        test_after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_test_only_patch_is_a_coverage_write() {
    let source = "def total(values):\n    return sum(values)\n";
    let test_before = "import unittest\nfrom mathx import total\n\n\nclass TestTotal(unittest.TestCase):\n    def test_total(self):\n        self.assertEqual(total([1, 2, 3]), 3)\n";
    let test_after = "import unittest\nfrom mathx import total\n\n\nclass TestTotal(unittest.TestCase):\n    def test_total(self):\n        self.assertEqual(total([1, 2, 3]), 6)\n";
    let dir = py_repo(
        "python-coverage",
        &[("mathx.py", source), ("tests/test_mathx.py", test_before)],
    );
    let patch = patch_after(&dir, || {
        fs::write(dir.join("tests/test_mathx.py"), test_after).expect("test after");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("coverage"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("tests/test_mathx.py")).expect("read test"),
        test_after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_changed_inline_test_narrows_the_derived_suite() {
    let before = "pub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(), 1);\n    }\n\n    #[test]\n    fn broken() {\n        assert!(false);\n    }\n}\n";
    let after = "pub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        assert_eq!(super::f(), 2);\n    }\n\n    #[test]\n    fn broken() {\n        assert!(false);\n    }\n}\n";
    let dir = repo("narrow-suite", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, Some("returns 2"), true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("two"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_suite_override_is_the_command_that_runs() {
    let before = "pub fn f() -> i64 {\n    1\n}\n";
    let after = "pub fn f() -> i64 {\n    2\n}\n";
    let dir = repo("suite", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    // A command that always fails proves the override reached the gate.
    let (code, output) = heal_with_suite(&dir, &patch, None, true, Some("false"));
    assert_eq!(code, Some(1), "{output}");
    assert!(
        output.contains("the suite failed on the patch (false)"),
        "{output}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_suite_failure_names_untracked_working_files() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n";
    let dir = repo("untracked-hint", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    fs::create_dir_all(dir.join("examples")).expect("examples");
    fs::write(dir.join("examples/probe.rs"), "fn main() {}\n").expect("probe");
    let (code, output) = heal_with_suite(
        &dir,
        &patch,
        Some("returns 2"),
        true,
        Some("test -f examples/probe.rs"),
    );
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("untracked working files"), "{output}");
    assert!(output.contains("examples/probe.rs"), "{output}");
    assert!(output.contains("snapshot_files"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_suite_override_that_times_out_writes_with_a_warning() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n";
    let dir = repo("suite-timeout", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let path = dir.join("change.patch");
    fs::write(&path, &patch).expect("patch");
    let output = Command::new(binary())
        .args([
            "heal",
            "--diff",
            path.to_str().expect("patch"),
            "--root",
            dir.to_str().expect("root"),
            "--goal",
            "returns 2",
            "--test",
            "sleep 30",
            "--test-timeout-ms",
            "1000",
            "--write",
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(
        text.contains(
            "WARNING: suite was cancelled after running for too long (1s timeout); the write was made to the file"
        ),
        "{text}"
    );
    assert!(
        text.contains("status: written (suite cancelled; write was made to file)"),
        "{text}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_mixed_diff_is_a_partial_check() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(), 1);\n    }\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        assert_eq!(super::f(), 2);\n    }\n}\n";
    let dir = repo("partial", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
        let manifest = fs::read_to_string(dir.join("Cargo.toml")).expect("manifest");
        fs::write(
            dir.join("Cargo.toml"),
            format!("{manifest}\n[package.metadata]\nprobe = true\n"),
        )
        .expect("manifest");
    });
    let (code, output) = heal_check(&dir, &patch);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("status: partial"), "{output}");
    assert!(output.contains("red-before: assert"), "{output}");
    assert!(output.contains("unchecked: Cargo.toml"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_mixed_diff_write_refuses() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        assert_eq!(super::f(), 2);\n    }\n}\n";
    let dir = repo("partial-write", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
        let manifest = fs::read_to_string(dir.join("Cargo.toml")).expect("manifest");
        fs::write(
            dir.join("Cargo.toml"),
            format!("{manifest}\n[package.metadata]\nprobe = true\n"),
        )
        .expect("manifest");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("unchecked files"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_check_witnesses_without_writing() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(), 1);\n    }\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        assert_eq!(super::f(), 2);\n    }\n}\n";
    let dir = repo("check", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    // The patch is the working diff; the tree stays as it was.
    let (code, output) = heal_check(&dir, &patch);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("status: witnessed"), "{output}");
    assert!(output.contains("red-before: assert"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_check_refuses_a_weak_patch() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert!(super::f() > 0);\n    }\n}\n";
    let dir = repo("check-weak", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let (code, output) = heal_check(&dir, &patch);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("UnknownWeakOracle"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_derive_change_with_a_test_is_a_content_witness() {
    let before = "use std::fmt;\n\n#[derive(Debug)]\npub struct S;\n\nimpl fmt::Display for S {\n    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {\n        write!(f, \"s\")\n    }\n}\n";
    let after = before.replace("#[derive(Debug)]", "#[derive(Debug, Clone)]");
    let test = "use diff_write_fixture::S;\n\n#[test]\nfn clones() {\n    let _ = S.clone();\n}\n";
    let dir = repo("derive", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), &after).expect("after");
        fs::create_dir_all(dir.join("tests")).expect("tests");
        fs::write(dir.join("tests/check.rs"), test).expect("test");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("red: none (content witness)"), "{output}");
    assert!(output.contains("written: 2 files"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    assert!(dir.join("tests/check.rs").is_file());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_top_level_list_change_is_a_content_witness_without_an_inline_shim() {
    let before = "WORKS = [\"a\"]\n\n\ndef run():\n    return WORKS\n";
    let after = "WORKS = [\"a\", \"b\"]\n\n\ndef run():\n    return WORKS\n";
    let dir = py_repo("python-top-level", &[("script.py", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("script.py"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("red: none (content witness)"), "{output}");
    assert!(
        output.contains("test: python3 -B -m py_compile 'script.py'"),
        "{output}"
    );
    assert!(!output.contains("PY_FUNCTION_HARNESS"), "{output}");
    assert!(!output.contains("importlib.util"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("script.py")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_top_level_change_with_goal_still_uses_the_content_witness() {
    let before = "EXAMPLES = [\"a\"]\n";
    let after = "EXAMPLES = [\"a\", \"b\"]\n";
    let dir = py_repo("python-top-level-goal", &[("script.py", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("script.py"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, Some("update examples"), true);
    assert_eq!(code, Some(0), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("script.py")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_weak_test_refuses() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert!(super::f() > 0);\n    }\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert!(super::f() > 0);\n    }\n}\n";
    let dir = repo("weak", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, Some("returns 2"), true);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("UnknownWeakOracle"), "{output}");
    assert!(
        output.contains("next: add or strengthen a test that fails against the old production"),
        "{output}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_doc_goal_contradiction_refuses() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(), 1);\n    }\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        assert_eq!(super::f(), 2);\n    }\n}\n";
    let dir = repo("goal", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, Some("returns 3"), true);
    assert_eq!(code, Some(2), "{output}");
    assert!(output.contains("contradicted"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_prose_patch_is_written() {
    let dir = repo("prose", &[("doc.md", "The door is open.\n")]);
    let after = "The door is open.\n\nThe window is shut.\n";
    let patch = patch_after(&dir, || {
        fs::write(dir.join("doc.md"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("red: none (prose)"), "{output}");
    assert_eq!(fs::read_to_string(dir.join("doc.md")).expect("read"), after);
    let receipt = output
        .lines()
        .find_map(|line| line.strip_prefix("receipt: "))
        .expect("receipt line");
    let receipt: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(receipt).expect("receipt")).expect("json");
    let units = receipt["changed_units"].as_array().expect("changed units");
    assert!(
        units
            .iter()
            .any(|unit| unit["kind"] == "section" && unit["key"] == "doc.md#preamble"),
        "{receipt}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_frozen_path_refuses_before_the_write() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n";
    let dir = repo(
        "frozen",
        &[
            ("src/lib.rs", before),
            ("rheo.toml", "frozen = [\"src/lib.rs\"]\n"),
        ],
    );
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("frozen"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_compile_red_on_an_existing_function_refuses() {
    let before = "/// Returns x.\npub fn f(x: i64) -> i64 {\n    x\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(1), 1);\n    }\n}\n";
    let after = "/// Returns x.\npub fn f(x: i32) -> i32 {\n    x\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        let x: i32 = 2;\n        assert_eq!(super::f(x), 2);\n    }\n}\n";
    let dir = repo("compile", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("assert-red"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_diff_without_a_goal_checks_every_doc() {
    let before = "/// Step moves the player one cell.\npub fn step(player: &mut i32) {\n    *player += 1;\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn moves() {\n        let mut player = 0;\n        super::step(&mut player);\n        assert_eq!(player, 1);\n    }\n}\n";
    let after = "/// Step moves the player one cell.\npub fn step(player: &mut i32) {\n    *player += 1;\n}\n\n/// Tick advances the counter by one.\npub fn tick(counter: &mut i32) {\n    *counter += 1;\n}\n\n/// Tock advances the counter by two.\npub fn tock(counter: &mut i32) {\n    *counter += 2;\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn moves() {\n        let mut player = 0;\n        super::step(&mut player);\n        assert_eq!(player, 1);\n    }\n\n    #[test]\n    fn ticks() {\n        let mut counter = 0;\n        super::tick(&mut counter);\n        super::tock(&mut counter);\n        assert_eq!(counter, 3);\n    }\n}\n";
    let dir = repo("docs", &[("src/lib.rs", before)]);
    let patch = patch_after(&dir, || {
        fs::write(dir.join("src/lib.rs"), after).expect("after");
    });
    let (code, output) = heal(&dir, &patch, None, true);
    assert_eq!(code, Some(0), "{output}");
    assert!(!output.contains("name one as the goal subject"), "{output}");
    assert!(output.contains("tick (self-attested)"), "{output}");
    assert!(output.contains("tock (self-attested)"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}
