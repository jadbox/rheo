//! `heal FILE --content NEW --goal CLAIM`: the whole-file gate. The model
//! writes one file; the gate checks the goal, runs the suite, and requires a
//! red-before (the test kept, the production reverted).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rheo-content-{name}-{}", std::process::id()))
}

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git")
}

fn repo(name: &str, lib: &str) -> PathBuf {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"content_gate_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(dir.join("src/lib.rs"), lib).expect("lib");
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

fn heal(root: &Path, content: &str, goal: &str, write: bool) -> (Option<i32>, String) {
    heal_file(root, &root.join("src/lib.rs"), content, goal, write)
}

fn heal_file(
    root: &Path,
    target: &Path,
    content: &str,
    goal: &str,
    write: bool,
) -> (Option<i32>, String) {
    let after = root.join("after.rs");
    fs::write(&after, content).expect("after");
    let mut command = Command::new(binary());
    command.args([
        "heal",
        target.to_str().expect("file"),
        "--from",
        after.to_str().expect("after"),
        "--goal",
        goal,
    ]);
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

const COUNT: &str = "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn count() {\n        assert_eq!(super::total(&[1, 2]), 2);\n    }\n}\n";
const SUM: &str = "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sum() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n";

#[test]
fn a_whole_file_change_is_written_after_green_and_red() {
    let dir = repo("write", COUNT);
    let (code, output) = heal(&dir, SUM, "returns the sum of values", true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("status: written"), "{output}");
    assert!(output.contains("--- rheo report ---"), "{output}");
    assert!(output.contains("--- rheo write tips ---"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        SUM
    );
    assert!(dir.join(".rheo").join("heal").is_dir(), "{output}");
    let receipt = newest_receipt(&dir);
    assert_eq!(receipt["semantics"], "content/v1", "{receipt}");
    assert!(receipt["snapshot_before"].as_str().is_some(), "{receipt}");
    assert!(receipt["snapshot_after"].as_str().is_some(), "{receipt}");
    assert_eq!(receipt["witness"]["outcome"], "passed", "{receipt}");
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
    let cwd = receipt["oracle"]["cwd"].as_str().expect("oracle cwd");
    assert!(
        Path::new(cwd).starts_with(&dir),
        "staging worktree must stay inside the target workspace: {receipt}"
    );
    let plan_receipt = receipt["plan_receipt"].as_str().expect("plan receipt");
    let verify = Command::new(binary())
        .args(["receipt", "--verify", plan_receipt])
        .output()
        .expect("verify plan receipt");
    assert!(
        verify.status.success(),
        "{}",
        String::from_utf8_lossy(&verify.stdout)
    );
    let test = Command::new("cargo")
        .args(["test", "-q"])
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    assert!(test.status.success(), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_preview_does_not_write() {
    let dir = repo("preview", COUNT);
    let (code, output) = heal(&dir, SUM, "returns the sum of values", false);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("status: preview"), "{output}");
    assert!(output.contains("--- rheo report ---"), "{output}");
    assert!(output.contains("--- rheo write tips ---"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        COUNT
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_test_that_passes_on_the_reverted_production_refuses() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert!(super::f() > 0);\n    }\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert!(super::f() > 0);\n    }\n}\n";
    let dir = repo("weak", before);
    let (code, output) = heal(&dir, after, "returns 2", true);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("UnknownWeakOracle"), "{output}");
    assert!(
        output.contains("next: add or strengthen a test that fails against the old production"),
        "{output}"
    );
    assert!(output.contains("test: cargo test"), "{output}");
    assert!(output.contains("oracle command:"), "{output}");
    assert!(output.contains("oracle cwd:"), "{output}");
    assert!(
        output.contains("oracle staging: detached git worktree"),
        "{output}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn optional_red_before_writes_a_weak_oracle_with_a_warning() {
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert!(super::f() > 0);\n    }\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert!(super::f() > 0);\n    }\n}\n";
    let dir = repo("weak-optional", before);
    let after_file = dir.join("after.rs");
    fs::write(&after_file, after).expect("after");
    let output = Command::new(binary())
        .args([
            "heal",
            dir.join("src/lib.rs").to_str().expect("file"),
            "--from",
            after_file.to_str().expect("after"),
            "--goal",
            "returns 2",
            "--red-before",
            "optional",
            "--write",
        ])
        .output()
        .expect("heal");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("status: written"), "{text}");
    assert!(text.contains("red-before: weak"), "{text}");
    assert!(text.contains("warnings: weak_oracle"), "{text}");
    assert!(
        text.contains("no covering test witnesses this change"),
        "{text}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_dirty_tree_applies_with_explicit_snapshot_files_and_refuses_without_them() {
    let dir = repo("dirty-snapshot", COUNT);
    fs::write(dir.join("src/extra.rs"), "pub fn extra() -> i64 { 1 }\n").expect("extra");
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
                "extra",
            ],
        )
        .status
        .success()
    );
    fs::write(dir.join("src/extra.rs"), "pub fn extra() -> i64 { 2 }\n").expect("dirty extra");
    let after = dir.join("after.rs");
    fs::write(&after, SUM).expect("after");
    let lib_text = dir.join("src/lib.rs").to_string_lossy().to_string();
    let after_text = after.to_string_lossy().to_string();
    let base = [
        "heal",
        lib_text.as_str(),
        "--from",
        after_text.as_str(),
        "--goal",
        "returns the sum of values",
        "--write",
    ];
    let output = Command::new(binary())
        .args(base)
        .output()
        .expect("heal without snapshot");
    let refused = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{refused}");
    assert!(refused.contains("snapshot_files"), "{refused}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        COUNT
    );
    let mut with_snapshot = base.to_vec();
    with_snapshot.extend(["--json", "--snapshot-file", "src/extra.rs"]);
    let output = Command::new(binary())
        .args(&with_snapshot)
        .output()
        .expect("heal with snapshot");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let written: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(written["status"], "written", "{written}");
    assert_eq!(written["tree"]["state"], "dirty-snapshot", "{written}");
    assert_eq!(
        written["tree"]["snapshot_files"][0], "src/extra.rs",
        "{written}"
    );
    assert!(written["oracle"]["command"].as_str().is_some(), "{written}");
    assert!(written["oracle"]["cwd"].as_str().is_some(), "{written}");
    assert!(written["oracle"]["staging"].as_str().is_some(), "{written}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        SUM
    );
    assert_eq!(
        fs::read_to_string(dir.join("src/extra.rs")).expect("extra"),
        "pub fn extra() -> i64 { 2 }\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_goal_less_preview_does_not_report_a_doc_claim_as_an_unread_goal() {
    let dir = repo("doc-unread", COUNT);
    let after = dir.join("after.rs");
    fs::write(
        &after,
        "/// Returns the sum of the positive values.\npub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        if *value > 0 {\n            sum += *value;\n        }\n    }\n    sum\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sums() {\n        assert_eq!(super::total(&[-1, 2, 3]), 5);\n    }\n}\n",
    )
    .expect("after");
    let output = Command::new(binary())
        .args([
            "heal",
            dir.join("src/lib.rs").to_str().expect("file"),
            "--from",
            after.to_str().expect("after"),
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("status: preview"), "{text}");
    assert!(!text.contains("the goal is not a claim"), "{text}");
    assert!(!text.contains("docs: total unread"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_new_markdown_paper_is_written_and_re_read() {
    let dir = repo("prose-new", "pub fn f() -> i64 { 1 }\n");
    let paper = dir.join("papers/clifford.md");
    let proposal =
        "Clifford algebra is an associative algebra.\nThe geometric product combines vectors.\n";
    let after = dir.join("after.md");
    fs::write(&after, proposal).expect("after");
    let output = Command::new(binary())
        .args([
            "heal",
            paper.to_str().expect("paper"),
            "--from",
            after.to_str().expect("after"),
            "--intent",
            "short Clifford algebra paper",
            "--write",
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    if text.contains("no WordNet found") {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("prose write: {text}");
        }
        let _ = fs::remove_dir_all(&dir);
        return;
    }
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(
        text.contains("intent: short Clifford algebra paper"),
        "{text}"
    );
    assert!(text.contains("claims: 1 parsed"), "{text}");
    assert!(text.contains("library comparison:"), "{text}");
    assert!(
        text.contains("+Clifford algebra is an associative algebra."),
        "{text}"
    );
    assert!(
        text.contains("status: written (re-read: no internal contradiction)"),
        "{text}"
    );
    let receipt = text
        .lines()
        .find_map(|line| line.strip_prefix("receipt: "))
        .expect("receipt line");
    let receipt: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(receipt).expect("receipt")).expect("json");
    assert_eq!(
        receipt["intent"], "short Clifford algebra paper",
        "{receipt}"
    );
    assert_eq!(fs::read_to_string(&paper).expect("paper"), proposal);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_library_claim_contradiction_is_refused_with_two_citations() {
    let dir = repo("prose-library", COUNT);
    let scratch = temp("prose-library-home");
    let _ = fs::remove_dir_all(&scratch);
    let library = scratch.join("library");
    fs::create_dir_all(&library).expect("library");
    fs::write(
        library.join("clifford.md"),
        "Clifford algebra is not commutative.\nClifford algebra is associative.\n",
    )
    .expect("library text");
    let paper = dir.join("papers/clifford.md");
    let after = dir.join("after.md");
    fs::write(&after, "Clifford algebra is commutative.\n").expect("after");
    let output = Command::new(binary())
        .args([
            "heal",
            paper.to_str().expect("paper"),
            "--from",
            after.to_str().expect("after"),
            "--intent",
            "short Clifford paper",
        ])
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", scratch.join("ledger"))
        .env("RHEO_TEXT_DIR", scratch.join("text"))
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    if text.contains("no WordNet found") {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("prose library: {text}");
        }
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&scratch);
        return;
    }
    assert_eq!(output.status.code(), Some(2), "{text}");
    assert!(
        text.contains("contradicts an attested library claim"),
        "{text}"
    );
    assert!(text.contains("candidate:"), "{text}");
    assert!(text.contains("library:"), "{text}");
    assert!(text.contains("clifford.md"), "{text}");
    assert!(text.contains("commutative"), "{text}");
    assert!(!paper.exists(), "a refused preview must not write: {text}");
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&scratch);
}

#[test]
fn a_prose_content_contradiction_is_refused() {
    let dir = temp("prose");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("doc.md");
    fs::write(&file, "The door is open.\n").expect("doc");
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
    let after = dir.join("after.md");
    fs::write(&after, "The door is open.\n\nThe door is not open.\n").expect("after");
    let output = Command::new(binary())
        .args([
            "heal",
            file.to_str().expect("file"),
            "--from",
            after.to_str().expect("after"),
            "--write",
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if text.contains("no WordNet found") || stderr.contains("no WordNet found") {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("content prose: {text}{stderr}");
        }
        let _ = fs::remove_dir_all(&dir);
        return;
    }
    assert_eq!(output.status.code(), Some(2), "{text}{stderr}");
    assert!(text.contains("contradicts an attested claim"), "{text}");
    assert_eq!(
        fs::read_to_string(&file).expect("read"),
        "The door is open.\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_test_only_content_is_coverage_not_a_production_repair() {
    let after = "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn count() {\n        assert_eq!(super::total(&[1, 2]), 2);\n    }\n\n    #[test]\n    fn count_two() {\n        assert_eq!(super::total(&[7, 8]), 2);\n    }\n}\n";
    let dir = repo("coverage", COUNT);
    let (code, output) = heal(&dir, after, "the count is the number of values", true);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("test-only coverage"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    let receipt = newest_receipt(&dir);
    assert_eq!(
        receipt["worktree_witness"]["red_before"], "not-required",
        "{receipt}"
    );
    assert_eq!(
        receipt["worktree_witness"]["outcome"], "passed",
        "{receipt}"
    );
    let test = Command::new("cargo")
        .args(["test", "-q"])
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    assert!(test.status.success(), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

fn newest_receipt(dir: &Path) -> serde_json::Value {
    let receipts = dir.join(".rheo").join("heal");
    let mut paths: Vec<PathBuf> = fs::read_dir(&receipts)
        .expect("receipt dir")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    let path = paths.pop().expect("receipt");
    serde_json::from_str(&fs::read_to_string(&path).expect("receipt text")).expect("receipt json")
}

#[test]
fn a_new_surface_compile_red_is_a_passed_worktree_witness() {
    let before = "pub fn seed() -> i64 {\n    1\n}\n";
    let after = "pub fn seed() -> i64 {\n    1\n}\n\npub fn fresh() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn fresh_is_two() {\n        assert_eq!(super::fresh(), 2);\n    }\n}\n";
    let dir = repo("compile-new", before);
    let (code, output) = heal(&dir, after, "fresh returns 2", true);
    assert_eq!(code, Some(0), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    let receipt = newest_receipt(&dir);
    assert_eq!(
        receipt["worktree_witness"]["red_before"], "confirmed",
        "{receipt}"
    );
    assert_eq!(
        receipt["worktree_witness"]["red_compile"], true,
        "{receipt}"
    );
    assert_eq!(
        receipt["worktree_witness"]["outcome"], "passed",
        "{receipt}"
    );
    assert_eq!(receipt["red"], "compile", "{receipt}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_existing_function_with_a_compile_red_refuses() {
    let before = "pub fn f(x: i64) -> i64 {\n    x\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::f(1), 1);\n    }\n}\n";
    let after = "pub fn f(x: i32) -> i32 {\n    x\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        let x: i32 = 2;\n        assert_eq!(super::f(x), 2);\n    }\n}\n";
    let dir = repo("compile-red", before);
    let (code, output) = heal(&dir, after, "f returns 2", true);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("assert-red"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn prose_goal_uses_the_shared_goal_check() {
    let dir = repo("prose-goal-shared", COUNT);
    let scratch = temp("prose-goal-shared-home");
    let _ = fs::remove_dir_all(&scratch);
    let library = scratch.join("library");
    fs::create_dir_all(&library).expect("library");
    let doc = dir.join("doc.md");
    fs::write(&doc, "The door is open.\n").expect("doc");
    let after = dir.join("after.md");
    fs::write(&after, "The door is open.\nThe latch is metal.\n").expect("after");
    let positive = Command::new(binary())
        .args([
            "heal",
            doc.to_str().expect("doc"),
            "--from",
            after.to_str().expect("after"),
            "--goal",
            "The door is open.",
            "--json",
        ])
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", scratch.join("ledger"))
        .env("RHEO_TEXT_DIR", scratch.join("text"))
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&positive.stdout).into_owned()
        + &String::from_utf8_lossy(&positive.stderr);
    if text.contains("no WordNet found") {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("prose goal: {text}");
        }
        let _ = fs::remove_dir_all(&dir);
        return;
    }
    assert_eq!(positive.status.code(), Some(0), "{text}");
    let value: serde_json::Value =
        serde_json::from_str(text.trim()).unwrap_or_else(|error| panic!("json ({error}): {text}"));
    assert_eq!(value["status"], "preview", "{value}");
    assert_eq!(value["goal_check"]["status"], "proved", "{value}");
    assert!(
        value["checks"]
            .as_array()
            .is_some_and(|checks| checks.iter().any(|check| check["name"] == "goal")),
        "{value}"
    );
    fs::write(&after, "The door is not open.\n").expect("contradiction");
    let negative = Command::new(binary())
        .args([
            "heal",
            doc.to_str().expect("doc"),
            "--from",
            after.to_str().expect("after"),
            "--goal",
            "The door is open.",
        ])
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", scratch.join("ledger"))
        .env("RHEO_TEXT_DIR", scratch.join("text"))
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&negative.stdout).into_owned()
        + &String::from_utf8_lossy(&negative.stderr);
    assert_eq!(negative.status.code(), Some(2), "{text}");
    assert!(
        text.contains("contradicted") || text.contains("denies the goal"),
        "{text}"
    );
    assert_eq!(
        fs::read_to_string(&doc).expect("doc"),
        "The door is open.\n"
    );
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&scratch);
}

fn doc_repo(name: &str, doc: &str) -> PathBuf {
    let dir = repo(name, COUNT);
    let path = dir.join("doc.md");
    fs::write(&path, doc).expect("doc");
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
                "doc",
            ],
        )
        .status
        .success()
    );
    dir
}

#[test]
fn a_document_verification_command_gates_the_write() {
    let dir = doc_repo("doc-oracle", "# Notes\nold\n");
    let doc = dir.join("doc.md");
    let after = dir.join("after.md");
    fs::write(&after, "# Notes\nnew\n").expect("after");
    let fail = Command::new(binary())
        .args([
            "heal",
            doc.to_str().expect("doc"),
            "--from",
            after.to_str().expect("after"),
            "--test",
            "grep -q missing doc.md",
            "--write",
        ])
        .output()
        .expect("heal");
    let text =
        String::from_utf8_lossy(&fail.stdout).into_owned() + &String::from_utf8_lossy(&fail.stderr);
    if text.contains("no WordNet found") {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("doc oracle: {text}");
        }
        let _ = fs::remove_dir_all(&dir);
        return;
    }
    assert_eq!(fail.status.code(), Some(1), "{text}");
    assert!(text.contains("verification command failed"), "{text}");
    assert_eq!(fs::read_to_string(&doc).expect("doc"), "# Notes\nold\n");

    let pass = Command::new(binary())
        .args([
            "heal",
            doc.to_str().expect("doc"),
            "--from",
            after.to_str().expect("after"),
            "--test",
            "grep -q new doc.md",
            "--write",
        ])
        .output()
        .expect("heal");
    let text =
        String::from_utf8_lossy(&pass.stdout).into_owned() + &String::from_utf8_lossy(&pass.stderr);
    assert_eq!(pass.status.code(), Some(0), "{text}");
    assert!(text.contains("status: written"), "{text}");
    assert_eq!(fs::read_to_string(&doc).expect("doc"), "# Notes\nnew\n");
    let receipt = newest_receipt(&dir);
    assert_eq!(receipt["test"], "grep -q new doc.md", "{receipt}");
    let units = receipt["changed_units"].as_array().expect("changed units");
    assert!(
        units.iter().any(|unit| {
            unit["key"]
                .as_str()
                .is_some_and(|key| key.ends_with("doc.md#notes"))
                && unit["after_hash"].is_string()
        }),
        "{receipt}"
    );
    assert!(
        receipt["checks"].as_array().is_some_and(|checks| checks
            .iter()
            .any(|check| check["name"] == "internal_contradictions")),
        "{receipt}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_document_verification_timeout_writes_with_the_shared_warning() {
    let dir = doc_repo("doc-oracle-timeout", "# Notes\nold\n");
    let doc = dir.join("doc.md");
    let after = dir.join("after.md");
    fs::write(&after, "# Notes\nnew\n").expect("after");
    let started = std::time::Instant::now();
    let output = Command::new(binary())
        .args([
            "heal",
            doc.to_str().expect("doc"),
            "--from",
            after.to_str().expect("after"),
            "--test",
            "sh -c 'sleep 30'",
            "--test-timeout-ms",
            "500",
            "--write",
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    if text.contains("no WordNet found") {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("doc oracle timeout: {text}");
        }
        let _ = fs::remove_dir_all(&dir);
        return;
    }
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    assert!(
        text.contains("WARNING: suite was cancelled after running for too long (0.5s timeout)"),
        "{text}"
    );
    assert_eq!(fs::read_to_string(&doc).expect("doc"), "# Notes\nnew\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_struct_field_change_writes_after_an_assert_red() {
    let before = "/// Returns the config.\npub struct Config {\n    pub value: i32,\n}\n\nimpl Config {\n    /// Builds the default config.\n    pub fn env() -> Self {\n        Self { value: 1 }\n    }\n\n    /// Reports whether the extra field is set.\n    pub fn has_extra(&self) -> bool {\n        false\n    }\n}\n";
    let after = "/// Returns the config.\npub struct Config {\n    pub value: i32,\n    pub extra: i32,\n}\n\nimpl Config {\n    /// Builds the default config.\n    pub fn env() -> Self {\n        Self { value: 1, extra: 2 }\n    }\n\n    /// Reports whether the extra field is set.\n    pub fn has_extra(&self) -> bool {\n        self.extra == 2\n    }\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn extra_field_is_present() {\n        assert!(Config::env().has_extra());\n    }\n}\n";
    let dir = repo("struct-field-red", before);
    let (code, output) = heal(&dir, after, "env has extra", true);
    assert_eq!(code, Some(0), "{output}");
    assert!(
        output.contains("status: written (suite green; red-before: assert)"),
        "{output}"
    );
    let receipt = newest_receipt(&dir);
    assert_eq!(receipt["red"], "assert", "{receipt}");
    assert_eq!(
        receipt["worktree_witness"]["red_compile"], false,
        "{receipt}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_state_goal_is_documented_by_its_doc() {
    let before = "/// Step moves the player one cell.\npub fn step(player: &mut i32) {\n    *player += 1;\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn moves() {\n        let mut player = 0;\n        super::step(&mut player);\n        assert_eq!(player, 1);\n    }\n}\n";
    let after = "/// Step moves the player one cell.\npub fn step(player: &mut i32) {\n    *player += 2;\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn moves() {\n        let mut player = 0;\n        super::step(&mut player);\n        assert_eq!(player, 2);\n    }\n}\n";
    let dir = repo("documented", before);
    let (code, output) = heal(&dir, after, "step moves the player one cell.", false);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("goal: step documented"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_doc_is_the_goal_when_none_is_given() {
    let before = "/// Step moves the player one cell.\npub fn step(player: &mut i32) {\n    *player += 1;\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn moves() {\n        let mut player = 0;\n        super::step(&mut player);\n        assert_eq!(player, 1);\n    }\n}\n";
    let after = "/// Step moves the player one cell.\npub fn step(player: &mut i32) {\n    *player += 2;\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn moves() {\n        let mut player = 0;\n        super::step(&mut player);\n        assert_eq!(player, 2);\n    }\n}\n";
    let dir = repo("doc-goal", before);
    let after_file = dir.join("after.rs");
    fs::write(&after_file, after).expect("after");
    let output = Command::new(binary())
        .args([
            "heal",
            dir.join("src/lib.rs").to_str().expect("file"),
            "--from",
            after_file.to_str().expect("after"),
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("docs: step documented"), "{text}");
    assert!(!text.contains("needs --goal"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

fn python_repo(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = repo(name, "pub fn f() -> i64 { 1 }\n");
    for (path, content) in files {
        let path = dir.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(path, content).expect("python file");
    }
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
                "python fixture",
            ],
        )
        .status
        .success()
    );
    dir
}

#[test]
fn a_rust_change_targets_the_covering_test_function() {
    let before = "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64\n}\n\npub fn other() -> i64 {\n    7\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn total_counts() {\n        assert_eq!(super::total(&[1, 2]), 2);\n    }\n\n    #[test]\n    fn other_stays() {\n        assert_eq!(super::other(), 7);\n    }\n}\n";
    let after = "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\npub fn other() -> i64 {\n    7\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn total_counts() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n\n    #[test]\n    fn other_stays() {\n        assert_eq!(super::other(), 7);\n    }\n}\n";
    let dir = repo("targeted-oracle", before);
    let (code, output) = heal(&dir, after, "returns the sum of values", false);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("total_counts"), "{output}");
    assert!(!output.contains("other_stays"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_changed_test_is_always_in_the_narrowed_suite() {
    let before = "/// Returns 1.\npub fn total() -> i64 { 1 }\n\nfn helper() -> i64 { 2 }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn totals() { assert_eq!(super::total(), 1); }\n\n    #[test]\n    fn extra() { assert_eq!(super::helper(), 2); }\n}\n";
    let after = "/// Returns 2.\npub fn total() -> i64 { 2 }\n\nfn helper() -> i64 { 2 }\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn totals() { assert_eq!(super::total(), 2); }\n\n    #[test]\n    fn extra() { assert_eq!(super::helper(), 2); assert!(false); }\n}\n";
    let dir = repo("changed-narrow-suite", before);
    let (code, output) = heal(&dir, after, "returns 2", false);
    assert_eq!(code, Some(0), "{output}");
    let test_line = output
        .lines()
        .find(|line| line.starts_with("test:"))
        .expect("test line");
    assert!(test_line.contains("totals"), "{test_line}");
    assert!(test_line.contains("extra"), "{test_line}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_function_change_is_written_after_green_and_red() {
    let before = "def total(values):\n    return len(values)\n";
    let after =
        "def total(values):\n    \"\"\"Return the sum of values.\"\"\"\n    return sum(values)\n";
    let test = "import unittest\nfrom mathx import total\n\n\nclass TestMathx(unittest.TestCase):\n    def test_total(self):\n        self.assertEqual(total([1, 2, 3]), 6)\n";
    let dir = python_repo(
        "python-behavior",
        &[("mathx.py", before), ("tests/test_mathx.py", test)],
    );
    let (code, output) = heal_file(
        &dir,
        &dir.join("mathx.py"),
        after,
        "total returns the sum of values",
        true,
    );
    assert_eq!(code, Some(0), "{output}");
    assert!(
        output.contains("status: written (suite green; red-before: assert)"),
        "{output}"
    );
    assert!(
        output.contains("test: python3 -B -m unittest discover -s tests -p 'test*.py'"),
        "{output}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("mathx.py")).expect("read"),
        after
    );
    let receipt = newest_receipt(&dir);
    assert_eq!(receipt["kind"], "python", "{receipt}");
    assert_eq!(receipt["red"], "assert", "{receipt}");
    assert_eq!(
        receipt["worktree_witness"]["outcome"], "passed",
        "{receipt}"
    );
    assert_eq!(
        receipt["worktree_witness"]["red_before"], "confirmed",
        "{receipt}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_bare_test_function_is_a_witness() {
    let before = "def total(values):\n    return len(values)\n";
    let after = "def total(values):\n    return sum(values)\n";
    let test = "from mathx import total\n\n\ndef test_total():\n    assert total([1, 2, 3]) == 6\n";
    let dir = python_repo(
        "python-bare",
        &[("mathx.py", before), ("tests/test_mathx.py", test)],
    );
    let (code, output) = heal_file(
        &dir,
        &dir.join("mathx.py"),
        after,
        "total returns the sum of values",
        true,
    );
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("red-before: assert"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("mathx.py")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_weak_test_is_refused() {
    let before = "def total(values):\n    return len(values)\n";
    let after = "def total(values):\n    return sum(values)\n";
    let test = "import unittest\nfrom mathx import total\n\n\nclass TestMathx(unittest.TestCase):\n    def test_total(self):\n        self.assertGreater(total([1, 2, 3]), 0)\n";
    let dir = python_repo(
        "python-weak",
        &[("mathx.py", before), ("tests/test_mathx.py", test)],
    );
    let (code, output) = heal_file(
        &dir,
        &dir.join("mathx.py"),
        after,
        "total returns the sum of values",
        true,
    );
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("UnknownWeakOracle"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("mathx.py")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_typescript_function_change_is_written_after_green_and_red() {
    if Command::new("node").arg("--version").output().is_err() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("node is required for the TypeScript gate test");
        }
        return;
    }
    let before = "export function total(values: number[]): number {\n  return values.length;\n}\n";
    let after = "export function total(values: number[]): number {\n  return values.reduce((sum, value) => sum + value, 0);\n}\n";
    let test = "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport { total } from \"./lib.ts\";\n\ntest(\"total\", () => {\n  assert.equal(total([1, 2, 3]), 6);\n});\n";
    let dir = python_repo(
        "typescript-behavior",
        &[
            ("package.json", "{\"type\":\"module\"}\n"),
            ("lib.ts", before),
            ("lib.test.ts", test),
        ],
    );
    let (code, output) = heal_file(
        &dir,
        &dir.join("lib.ts"),
        after,
        "total returns the sum of values",
        true,
    );
    assert_eq!(code, Some(0), "{output}");
    assert!(
        output.contains("status: written (suite green; red-before: assert)"),
        "{output}"
    );
    assert!(
        output.contains("node --test --test-reporter=tap"),
        "{output}"
    );
    assert_eq!(fs::read_to_string(dir.join("lib.ts")).expect("read"), after);
    let receipt = newest_receipt(&dir);
    assert_eq!(receipt["kind"], "typescript", "{receipt}");
    assert_eq!(receipt["red"], "assert", "{receipt}");
    assert_eq!(
        receipt["worktree_witness"]["red_before"], "confirmed",
        "{receipt}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_goal_is_checked_against_the_body() {
    let before = "def total(values):\n    return len(values)\n";
    let after =
        "def total(values):\n    \"\"\"Return the sum of values.\"\"\"\n    return sum(values)\n";
    let test = "import unittest\nfrom mathx import total\n\n\nclass TestMathx(unittest.TestCase):\n    def test_total(self):\n        self.assertEqual(total([1, 2, 3]), 6)\n";
    let dir = python_repo(
        "python-goal",
        &[("mathx.py", before), ("tests/test_mathx.py", test)],
    );
    let (code, output) = heal_file(
        &dir,
        &dir.join("mathx.py"),
        after,
        "total returns the sum.",
        false,
    );
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("goal: total "), "{output}");
    assert!(!output.contains("goal: total unread"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_documented_raises_contract_is_checked_before_writing() {
    let before = "def parse(text):\n    \"\"\"Parse text.\n\n    Raises:\n        ValueError: if empty.\n    \"\"\"\n    if not text:\n        raise ValueError(\"empty\")\n    return text\n";
    let after = "def parse(text):\n    \"\"\"Parse text.\n\n    Raises:\n        ValueError: if empty.\n    \"\"\"\n    return text\n";
    let test = "import unittest\nfrom parser import parse\n\n\nclass TestParse(unittest.TestCase):\n    def test_parse(self):\n        with self.assertRaises(ValueError):\n            parse(\"\")\n        self.assertEqual(parse(\"x\"), \"x\")\n";
    let dir = python_repo(
        "python-contract",
        &[("parser.py", before), ("tests/test_parser.py", test)],
    );
    let (code, output) = heal_file(
        &dir,
        &dir.join("parser.py"),
        after,
        "parse returns text",
        true,
    );
    assert_eq!(code, Some(2), "{output}");
    assert!(output.contains("status: refused"), "{output}");
    assert!(output.contains("raises"), "{output}");
    assert_eq!(
        fs::read_to_string(dir.join("parser.py")).expect("read"),
        before
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_script_is_written_after_a_syntax_check() {
    let dir = repo("python-write", "pub fn f() -> i64 { 1 }\n");
    let target = dir.join("scripts/frame_audit.py");
    let proposal = dir.join("frame_audit.py");
    fs::write(&proposal, "def audit(path):\n    return path.strip()\n").expect("proposal");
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
    assert!(text.contains("syntax ok"), "{text}");
    assert!(text.contains("status: written"), "{text}");
    assert!(target.is_file(), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_untracked_existing_file_is_refused_with_the_bootstrap_route() {
    let dir = repo("untracked", COUNT);
    let extra = dir.join("src/extra.rs");
    fs::write(
        &extra,
        "pub fn extra() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::extra(), 1);\n    }\n}\n",
    )
    .expect("untracked");
    let after = dir.join("after.rs");
    fs::write(
        &after,
        "pub fn extra() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two() {\n        assert_eq!(super::extra(), 2);\n    }\n}\n",
    )
    .expect("after");
    let output = Command::new(binary())
        .args([
            "heal",
            extra.to_str().expect("extra"),
            "--from",
            after.to_str().expect("after"),
            "--write",
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_ne!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("not tracked in HEAD"), "{text}");
    assert!(text.contains("native editor"), "{text}");
    assert!(
        fs::read_to_string(&extra)
            .expect("extra")
            .contains("    1\n"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_syntax_error_is_refused() {
    let dir = repo("python-bad", "pub fn f() -> i64 { 1 }\n");
    let target = dir.join("scripts/broken.py");
    let proposal = dir.join("broken.py");
    fs::write(&proposal, "def broken(:\n").expect("proposal");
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
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("python syntax"), "{text}");
    assert!(!target.exists(), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn top_level_const_and_doc_edits_are_content_witnesses() {
    let before = "/// Returns 1.\n/// Old note.\npub const LIMIT: i64 = 1;\n\npub fn limit() -> i64 {\n    LIMIT\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::limit(), 1);\n    }\n}\n";
    let after = "/// Returns 1.\n/// New note.\npub const LIMIT: i64 = 1;\n\npub fn limit() -> i64 {\n    LIMIT\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one() {\n        assert_eq!(super::limit(), 1);\n    }\n}\n";
    let dir = repo("top-level-doc", before);
    let (code, output) = heal(&dir, after, "doc note", true);
    assert_eq!(code, Some(0), "{output}");
    assert!(
        output.contains("status: written (content witness; suite green)"),
        "{output}"
    );
    assert!(output.contains("accepted: content witness"), "{output}");
    let receipt = newest_receipt(&dir);
    assert_eq!(receipt["red"], "none (content witness)", "{receipt}");
    assert_eq!(receipt["content_witness"], true, "{receipt}");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after
    );

    let after_const = after
        .replace("pub const LIMIT: i64 = 1;", "pub const LIMIT: i64 = 2;")
        .replace(
            "assert_eq!(super::limit(), 1);",
            "assert_eq!(super::limit(), 2);",
        );
    let (code, output) = heal(&dir, &after_const, "updates the limit", true);
    assert_eq!(code, Some(0), "{output}");
    assert!(
        output.contains("status: written (content witness; suite green)"),
        "{output}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        after_const
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_config_list_change_uses_the_short_source_check() {
    let before = "WORKS = [\"a\"]\n\n\ndef works():\n    return WORKS\n";
    let after = "WORKS = [\"a\", \"b\"]\n\n\ndef works():\n    return WORKS\n";
    let dir = python_repo("python-config", &[("script.py", before)]);
    let (code, output) = heal_file(
        &dir,
        &dir.join("script.py"),
        after,
        "update config list",
        true,
    );
    assert_eq!(code, Some(0), "{output}");
    assert!(
        output.contains("status: written (content witness; suite green)"),
        "{output}"
    );
    assert!(
        output.contains("test=python3 -B -m py_compile 'script.py'"),
        "{output}"
    );
    assert!(!output.contains("importlib.util"), "{output}");
    let receipt = newest_receipt(&dir);
    assert_eq!(receipt["content_witness"], true, "{receipt}");
    assert_eq!(
        fs::read_to_string(dir.join("script.py")).expect("read"),
        after
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_python_script_with_only_unrelated_tests_uses_the_short_source_check() {
    let before = "WORKS = [\"a\"]\n\n\ndef works():\n    return WORKS\n";
    let after = "WORKS = [\"a\", \"b\"]\n\n\ndef works():\n    return WORKS\n";
    let other = "def test_other():\n    assert True\n";
    let dir = python_repo(
        "python-unrelated",
        &[("script.py", before), ("tests/test_other.py", other)],
    );
    let (code, output) = heal_file(
        &dir,
        &dir.join("script.py"),
        after,
        "update config list",
        true,
    );
    assert_eq!(code, Some(0), "{output}");
    assert!(
        output.contains("status: written (content witness; suite green)"),
        "{output}"
    );
    assert!(
        output.contains("test=python3 -B -m py_compile 'script.py'"),
        "{output}"
    );
    assert!(!output.contains("importlib.util"), "{output}");
    let receipt = newest_receipt(&dir);
    assert_eq!(receipt["diff_summary"]["added"], 1, "{receipt}");
    assert_eq!(receipt["diff_summary"]["removed"], 1, "{receipt}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_multi_hunk_prose_change_reports_the_real_line_delta() {
    let before = (1..=40).map(|n| format!("line {n}\n")).collect::<String>();
    let after = before
        .replace("line 5\n", "line five\n")
        .replace("line 35\n", "line thirty-five\n");
    let dir = doc_repo("prose-multihunk", &before);
    let doc = dir.join("doc.md");
    let after_path = dir.join("after.md");
    fs::write(&after_path, &after).expect("after");
    let output = Command::new(binary())
        .args([
            "heal",
            doc.to_str().expect("doc"),
            "--from",
            after_path.to_str().expect("after"),
            "--write",
        ])
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    if text.contains("no WordNet found") {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("prose multihunk: {text}");
        }
        let _ = fs::remove_dir_all(&dir);
        return;
    }
    assert_eq!(output.status.code(), Some(0), "{text}");
    let receipt = newest_receipt(&dir);
    assert_eq!(receipt["diff_summary"]["added"], 2, "{receipt}");
    assert_eq!(receipt["diff_summary"]["removed"], 2, "{receipt}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_shell_script_is_syntax_gated() {
    let dir = repo("shell-write", "pub fn f() -> i64 { 1 }\n");
    let target = dir.join("scripts/check.sh");
    let proposal = dir.join("check.sh");
    let good = "#!/usr/bin/env bash\nset -eu\necho \"ok\"\n";
    fs::write(&proposal, good).expect("proposal");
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
    assert!(text.contains("syntax ok"), "{text}");
    assert_eq!(fs::read_to_string(&target).expect("script"), good);

    fs::write(&proposal, "if true; then\n").expect("bad proposal");
    let output = Command::new(binary())
        .args([
            "heal",
            target.to_str().expect("target"),
            "--from",
            proposal.to_str().expect("proposal"),
            "--write",
        ])
        .output()
        .expect("heal bad");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{text}");
    assert!(text.contains("bash syntax"), "{text}");
    assert_eq!(
        fs::read_to_string(&target).expect("script"),
        good,
        "a syntax refusal must not overwrite the script"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_dirty_target_is_auto_snapshotted_without_extra_flags() {
    let dir = repo("auto-snapshot", COUNT);
    fs::write(
        dir.join("src/lib.rs"),
        format!("{COUNT}\n// dirty working edit\n"),
    )
    .expect("dirty target");
    let after = dir.join("after.rs");
    fs::write(&after, SUM).expect("after");
    let output = Command::new(binary())
        .args([
            "heal",
            dir.join("src/lib.rs").to_str().expect("file"),
            "--from",
            after.to_str().expect("after"),
            "--goal",
            "returns the sum of values",
            "--write",
            "--json",
        ])
        .output()
        .expect("heal");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let written: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(written["status"], "written", "{written}");
    assert_eq!(written["tree"]["state"], "dirty-snapshot", "{written}");
    assert_eq!(
        written["tree"]["snapshot_files"][0], "src/lib.rs",
        "{written}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("read"),
        SUM
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_new_test_file_is_created_on_a_dirty_tree_without_snapshot_files() {
    let dir = repo("new-test-dirty", COUNT);
    fs::write(dir.join("src/extra.rs"), "pub fn extra() -> i64 { 1 }\n").expect("extra");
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
                "extra",
            ],
        )
        .status
        .success()
    );
    fs::write(dir.join("src/extra.rs"), "pub fn extra() -> i64 { 2 }\n").expect("dirty extra");
    let target = dir.join("tests/smoke.rs");
    let proposal = dir.join("smoke.rs");
    fs::write(
        &proposal,
        "#[test]\nfn smoke() {\n    assert_eq!(content_gate_fixture::total(&[1, 2]), 2);\n}\n",
    )
    .expect("smoke");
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
    assert!(target.is_file(), "{text}");
    assert_eq!(
        fs::read_to_string(dir.join("src/extra.rs")).expect("extra"),
        "pub fn extra() -> i64 { 2 }\n"
    );
    let _ = fs::remove_dir_all(&dir);
}
