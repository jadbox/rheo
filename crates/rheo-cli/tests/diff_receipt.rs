//! `receipt --diff`: a read-only patch audit. The patch is applied in a
//! detached worktree at the base; the checks are the existing two-span laws
//! over the changed files. A one-file patch is the common case.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rheo-diff-{name}-{}", std::process::id()))
}

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git")
}

fn repo(name: &str) -> PathBuf {
    let dir = temp(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"diff_receipt_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(
        dir.join("src/lib.rs"),
        "/// Returns `true` if `hit || energy >= 1.8`.\npub fn carve(hit: bool, energy: f64) -> bool {\n    hit || energy >= 1.8\n}\n",
    )
    .expect("lib");
    fs::write(dir.join("doc.md"), "The door is open.\n").expect("doc");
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

/// Apply `edit`, capture `git diff`, then restore the tracked tree.
fn patch_after(dir: &Path, edit: impl FnOnce()) -> String {
    edit();
    let output = git(dir, &["diff"]);
    let patch = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(git(dir, &["checkout", "--", "."]).status.success());
    patch
}

fn write_patch(dir: &Path, name: &str, patch: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, patch).expect("patch");
    path
}

fn run(root: &Path, patch: &Path, extra: &[&str]) -> (Option<i32>, String) {
    let mut command = Command::new(binary());
    command.args([
        "receipt",
        "--diff",
        patch.to_str().expect("patch path"),
        "--root",
        root.to_str().expect("root"),
    ]);
    command.args(extra);
    let output = command.output().expect("receipt");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr),
    )
}

#[test]
fn a_one_file_patch_is_clean() {
    let dir = repo("clean");
    let patch = patch_after(&dir, || {
        let mut source = fs::read_to_string(dir.join("src/lib.rs")).expect("read");
        source.push_str("\n/// Returns 1.\npub fn one() -> i64 { 1 }\n");
        fs::write(dir.join("src/lib.rs"), source).expect("write");
    });
    let file = write_patch(&dir, "clean.patch", &patch);
    let (code, output) = run(&dir, &file, &[]);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("status: clean"), "{output}");
    assert!(output.contains("1 file"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_doc_body_mismatch_is_a_two_citation_finding() {
    let dir = repo("contract");
    let patch = patch_after(&dir, || {
        let source = fs::read_to_string(dir.join("src/lib.rs"))
            .expect("read")
            .replace("    hit || energy >= 1.8", "    hit || energy >= 1.75");
        fs::write(dir.join("src/lib.rs"), source).expect("write");
    });
    let file = write_patch(&dir, "contract.patch", &patch);
    let (code, output) = run(&dir, &file, &[]);
    assert_eq!(code, Some(2), "{output}");
    assert!(output.contains("src/lib.rs:1"), "{output}");
    assert!(output.contains("src/lib.rs:2"), "{output}");
    assert!(output.contains("contract `guard`"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_frozen_path_refuses() {
    let dir = repo("frozen");
    fs::write(dir.join("rheo.toml"), "frozen = [\"src/lib.rs\"]\n").expect("policy");
    assert!(git(&dir, &["add", "rheo.toml"]).status.success());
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
                "policy",
            ],
        )
        .status
        .success()
    );
    let patch = patch_after(&dir, || {
        let source = fs::read_to_string(dir.join("src/lib.rs"))
            .expect("read")
            .replace("    hit || energy >= 1.8", "    hit || energy >= 1.75");
        fs::write(dir.join("src/lib.rs"), source).expect("write");
    });
    let file = write_patch(&dir, "frozen.patch", &patch);
    let (code, output) = run(&dir, &file, &[]);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("frozen path"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_out_of_scope_hunk_is_narrow_and_strict_refuses() {
    let dir = repo("scope");
    let patch = patch_after(&dir, || {
        let mut source = fs::read_to_string(dir.join("src/lib.rs")).expect("read");
        source.push_str("\n/// Returns 1.\npub fn one() -> i64 { 1 }\n");
        fs::write(dir.join("src/lib.rs"), source).expect("write");
        let mut doc = fs::read_to_string(dir.join("doc.md")).expect("doc");
        doc.push_str("\nThe window is shut.\n");
        fs::write(dir.join("doc.md"), doc).expect("doc");
    });
    let file = write_patch(&dir, "scope.patch", &patch);
    let (code, output) = run(&dir, &file, &["--scope", "src"]);
    assert_eq!(code, Some(0), "{output}");
    assert!(output.contains("narrow: 1"), "{output}");
    assert!(output.contains("doc.md"), "{output}");
    let (code, output) = run(&dir, &file, &["--scope", "src", "--strict"]);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("outside the declared scope"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_prose_contradiction_is_a_finding() {
    let dir = repo("prose");
    let patch = patch_after(&dir, || {
        let mut doc = fs::read_to_string(dir.join("doc.md")).expect("doc");
        doc.push_str("\nThe door is not open.\n");
        fs::write(dir.join("doc.md"), doc).expect("doc");
    });
    let file = write_patch(&dir, "prose.patch", &patch);
    let (code, output) = run(&dir, &file, &[]);
    if output.contains("no WordNet found") {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("prose receipt: {output}");
        }
        let _ = fs::remove_dir_all(&dir);
        return;
    }
    assert_eq!(code, Some(2), "{output}");
    assert!(output.contains("doc.md:1:0"), "{output}");
    assert!(output.contains("doc.md:3:1"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_stale_patch_refuses() {
    let dir = repo("stale");
    let patch = "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1,2 +1,2 @@\n not the base\n-old\n+new\n";
    let file = write_patch(&dir, "stale.patch", patch);
    let (code, output) = run(&dir, &file, &[]);
    assert_eq!(code, Some(1), "{output}");
    assert!(output.contains("does not apply"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_dirty_tree_refuses_without_an_explicit_base() {
    let dir = repo("dirty");
    let patch = patch_after(&dir, || {
        let mut source = fs::read_to_string(dir.join("src/lib.rs")).expect("read");
        source.push_str("\n/// Returns 1.\npub fn one() -> i64 { 1 }\n");
        fs::write(dir.join("src/lib.rs"), source).expect("write");
    });
    let file = write_patch(&dir, "dirty.patch", &patch);
    let mut source = fs::read_to_string(dir.join("src/lib.rs")).expect("read");
    source.push_str("\n// uncommitted\n");
    fs::write(dir.join("src/lib.rs"), source).expect("write");
    let (code, output) = run(&dir, &file, &[]);
    assert_eq!(code, Some(3), "{output}");
    assert!(output.contains("uncommitted changes"), "{output}");
    let _ = fs::remove_dir_all(&dir);
}
