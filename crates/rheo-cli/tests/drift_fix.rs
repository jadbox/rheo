//! Drift fixes by prompt: `fix drift comment|code <file>:<fn>` previews a
//! unified diff by default and applies only with `--yes`, through the same
//! gates as every other write. A test naming the code side refuses a code
//! fix (the write reverts); the comment fix re-judges to a proof.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SRC: &str = "/// `check` returns `\"missing\"` when `!declaration`; otherwise `\"\"`.\npub fn check(declaration: bool) -> &'static str {\n    if !declaration { \"undeclared\" } else { \"\" }\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn absent() {\n        assert_eq!(check(false), \"undeclared\");\n        assert_eq!(check(true), \"\");\n    }\n}\n";

fn fixture_two(tag: &str) -> PathBuf {
    let dir = fixture(tag);
    let second = "/// `check` returns `\"missing\"` when `!declaration`; otherwise `\"\"`.\npub fn verify(declaration: bool) -> &'static str {\n    if !declaration { \"undeclared\" } else { \"\" }\n}\n";
    let mut src = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
    src.push_str(second);
    fs::write(dir.join("src/lib.rs"), src).unwrap();
    dir
}

fn fixture(tag: &str) -> PathBuf {
    rheo_host::test_support::temp_crate(
        &format!("drift-fix-{tag}"),
        &[
            (
                "Cargo.toml",
                &rheo_host::test_support::cargo_toml(&format!(
                    "probe_drift_{}",
                    tag.replace('-', "_")
                )),
            ),
            ("src/lib.rs", SRC),
        ],
    )
}

fn run(dir: &PathBuf, prompt: &str, yes: bool) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rheo"));
    if yes {
        command.arg("-y");
    }
    command
        .arg("--root")
        .arg(dir)
        .arg("-p")
        .arg(prompt)
        .output()
        .expect("run rheo")
}

#[test]
fn comment_fix_previews_then_applies_and_rejudges() {
    let dir = fixture("comment");
    let file = dir.join("src/lib.rs");
    let prompt = format!("fix drift comment {}:check", file.display());

    let preview = run(&dir, &prompt, false);
    assert!(preview.status.success(), "preview succeeds");
    let shown = String::from_utf8_lossy(&preview.stdout);
    assert!(
        shown.contains("--- a/"),
        "preview prints a unified diff:\n{shown}"
    );
    assert!(
        shown.contains("-/// `check` returns `\"missing\"`"),
        "{shown}"
    );
    assert!(
        fs::read_to_string(&file)
            .unwrap()
            .contains("\"missing\"` when"),
        "preview writes nothing"
    );

    let applied = run(&dir, &prompt, true);
    assert!(applied.status.success(), "apply succeeds");
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("\"undeclared\"` when"),
        "comment now states the body:\n{after}"
    );
    assert!(
        dir.join("src/lib.rs.rheo-backup").exists(),
        "backup kept beside the file"
    );
}

#[test]
fn code_fix_previews_then_applies_gated_by_the_covering_test() {
    let dir = fixture("code");
    let file = dir.join("src/lib.rs");
    // The test names the doc side authoritative here: expect "missing".
    let mut src = fs::read_to_string(&file).unwrap();
    src = src.replace(
        "assert_eq!(check(false), \"undeclared\")",
        "assert_eq!(check(false), \"missing\")",
    );
    fs::write(&file, &src).unwrap();
    let prompt = format!("fix drift code {}:check", file.display());

    let preview = run(&dir, &prompt, false);
    assert!(preview.status.success(), "preview succeeds");
    let shown = String::from_utf8_lossy(&preview.stdout);
    assert!(
        shown.contains("\"missing\""),
        "preview diff states the doc value:\n{shown}"
    );

    let applied = run(&dir, &prompt, true);
    assert!(applied.status.success(), "apply succeeds");
    let cargo = Command::new("cargo")
        .arg("test")
        .arg("--manifest-path")
        .arg(dir.join("Cargo.toml"))
        .output()
        .expect("cargo test");
    assert!(
        cargo.status.success(),
        "crate tests green after the code fix:\n{}",
        String::from_utf8_lossy(&cargo.stderr)
    );
}

#[test]
fn undecided_previews_both_directions_and_writes_nothing() {
    let dir = fixture("undecided");
    let file = dir.join("src/lib.rs");
    let before = fs::read_to_string(&file).unwrap();
    let prompt = format!("fix drift {}:check", file.display());
    let preview = run(&dir, &prompt, false);
    assert!(preview.status.success(), "dual preview succeeds");
    let shown = String::from_utf8_lossy(&preview.stdout);
    assert!(shown.contains("--- fix the comment ---"), "{shown}");
    assert!(shown.contains("--- fix the code ---"), "{shown}");
    assert!(shown.contains("tip: apply a direction"), "{shown}");
    assert!(
        shown.contains("fix drift comment "),
        "tip names the follow-up prompts:\n{shown}"
    );
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        before,
        "preview writes nothing"
    );

    // Applying without a direction refuses and names the choice.
    let refused = run(&dir, &prompt, true);
    assert!(!refused.status.success(), "directionless apply must refuse");
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

#[test]
fn a_test_naming_the_code_side_refuses_the_code_fix() {
    let dir = fixture("conflict");
    let file = dir.join("src/lib.rs");
    let before = fs::read_to_string(&file).unwrap();
    let prompt = format!("fix drift code {}:check", file.display());
    let applied = run(&dir, &prompt, true);
    assert!(
        !applied.status.success(),
        "conflicting test must refuse the fix"
    );
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        before,
        "a refused fix leaves the file untouched"
    );
}

#[test]
fn batch_comment_fix_previews_all_then_applies_atomically() {
    let dir = fixture_two("batch-comment");
    let file = dir.join("src/lib.rs");
    let before = fs::read_to_string(&file).unwrap();

    let preview = run(
        &dir,
        &format!("fix drift comments {}", file.display()),
        false,
    );
    assert!(preview.status.success(), "batch preview succeeds");
    let shown = String::from_utf8_lossy(&preview.stdout);
    assert!(shown.contains("2 functions"), "{shown}");
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        before,
        "preview writes nothing"
    );

    let applied = run(
        &dir,
        &format!("fix drift comments {}", file.display()),
        true,
    );
    assert!(applied.status.success(), "batch apply succeeds");
    let after = fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("`verify` returns"),
        "second descriptor fixed:\n{after}"
    );
    assert!(
        !after.contains("\"missing\"` when"),
        "no drifting sentence left:\n{after}"
    );
    assert!(
        shown.contains("--- a/") && String::from_utf8_lossy(&applied.stdout).contains("--- a/"),
        "diffs print on preview and apply alike"
    );
}

#[test]
fn batch_undecided_previews_and_refuses_apply() {
    let dir = fixture_two("batch-undecided");
    let file = dir.join("src/lib.rs");
    let before = fs::read_to_string(&file).unwrap();
    let preview = run(&dir, &format!("fix drift {}", file.display()), false);
    assert!(preview.status.success(), "batch dual preview succeeds");
    let shown = String::from_utf8_lossy(&preview.stdout);
    assert!(shown.contains("--- fix the comments ---"), "{shown}");
    assert!(shown.contains("tip: apply a direction"), "{shown}");
    assert_eq!(fs::read_to_string(&file).unwrap(), before);

    let refused = run(&dir, &format!("fix drift {}", file.display()), true);
    assert!(
        !refused.status.success(),
        "directionless batch apply refuses"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
}

#[test]
fn report_json_publishes_denominators() {
    let dir = fixture("denominators");
    let out = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("--json")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(format!("report {}", dir.display()))
        .output()
        .expect("run rheo");
    assert!(out.status.success(), "report --json succeeds");
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("\"denominators\""), "{text}");
    assert!(text.contains("\"doc_drift\""), "{text}");
    assert!(
        text.contains("\"findings\":1"),
        "the drift fixture is one finding:\n{text}"
    );
}

#[test]
fn removal_impact_lists_citations_and_removes_nothing() {
    let dir = fixture("impact-cli");
    let file = dir.join("src/lib.rs");
    let before = fs::read_to_string(&file).unwrap();
    let prompt = format!("what breaks if I remove check in {}", file.display());
    let out = run(&dir, &prompt, false);
    assert!(out.status.success(), "impact prompt succeeds");
    let shown = String::from_utf8_lossy(&out.stdout);
    assert!(
        shown.contains("hypothetical — nothing is removed"),
        "{shown}"
    );
    assert!(shown.contains("doc:"), "{shown}");
    assert!(shown.contains("test:"), "{shown}");
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        before,
        "nothing removed"
    );
}

#[test]
fn update_verb_prints_the_applied_diff() {
    let dir = std::env::temp_dir().join(format!("rheo-update-diff-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"probe-update\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n\n#[cfg(test)]\nmod old_tests {\n    use super::*;\n    #[test]\n    fn sums() {\n        assert_eq!(total(&[2, 3, 4]), 9);\n    }\n}\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("update")
        .arg("--root")
        .arg(&dir)
        .arg("src/lib.rs")
        .arg("update function total in src/lib.rs to return the product of xs")
        .arg("--change")
        .arg("old_tests")
        .output()
        .expect("run rheo update");
    assert!(out.status.success(), "update applies");
    let shown = String::from_utf8_lossy(&out.stdout);
    assert!(shown.contains("--- a/"), "apply prints its diff:\n{shown}");
    assert!(
        shown.contains("product"),
        "diff shows the new body:\n{shown}"
    );
}

#[test]
fn a_comment_fix_is_a_verified_plan_that_undo_restores() {
    let dir = fixture("comment-plan");
    let file = dir.join("src/lib.rs");
    let before = fs::read_to_string(&file).unwrap();
    let prompt = format!("fix drift comment {}:check", file.display());
    let applied = run(&dir, &prompt, true);
    assert!(applied.status.success(), "apply succeeds");
    assert_ne!(fs::read_to_string(&file).unwrap(), before);
    assert!(dir.join("src/lib.rs.rheo-backup").exists());
    let plans = dir.join(".rheo").join("plans").join("default");
    let receipt = fs::read_dir(&plans)
        .expect("plan receipts")
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "json"))
        .expect("plan receipt");
    let value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&receipt).unwrap()).unwrap();
    assert_eq!(value["status"], "applied", "{value}");
    assert_eq!(value["witness"]["outcome"], "passed", "{value}");
    assert_eq!(value["witness"]["spec"]["kind"], "postcondition", "{value}");
    let verify = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["receipt", "--verify", receipt.to_str().unwrap()])
        .output()
        .expect("verify");
    assert!(
        verify.status.success(),
        "{}{}",
        String::from_utf8_lossy(&verify.stdout),
        String::from_utf8_lossy(&verify.stderr)
    );
    let undo = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args([
            "undo",
            "--root",
            dir.to_str().unwrap(),
            "--session",
            "default",
        ])
        .output()
        .expect("undo");
    assert!(
        undo.status.success(),
        "{}{}",
        String::from_utf8_lossy(&undo.stdout),
        String::from_utf8_lossy(&undo.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_code_fix_is_a_verified_plan_that_undo_restores() {
    let dir = fixture("code-plan");
    let file = dir.join("src/lib.rs");
    let mut src = fs::read_to_string(&file).unwrap();
    src = src.replace(
        "assert_eq!(check(false), \"undeclared\")",
        "assert_eq!(check(false), \"missing\")",
    );
    fs::write(&file, &src).unwrap();
    let before = fs::read_to_string(&file).unwrap();
    let prompt = format!("fix drift code {}:check", file.display());
    let applied = run(&dir, &prompt, true);
    let applied_text = format!(
        "{}{}",
        String::from_utf8_lossy(&applied.stdout),
        String::from_utf8_lossy(&applied.stderr)
    );
    assert!(applied.status.success(), "apply succeeds: {applied_text}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("\"missing\""), "{after}");
    assert_ne!(after, before);
    let plans = dir.join(".rheo").join("plans").join("default");
    let receipt = fs::read_dir(&plans)
        .expect("plan receipts")
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "json"))
        .expect("plan receipt");
    let value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&receipt).unwrap()).unwrap();
    assert_eq!(value["status"], "applied", "{value}");
    assert_eq!(value["witness"]["outcome"], "passed", "{value}");
    assert_eq!(value["witness"]["baseline"], "new-failures-only", "{value}");
    let verify = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["receipt", "--verify", receipt.to_str().unwrap()])
        .output()
        .expect("verify");
    assert!(
        verify.status.success(),
        "{}{}",
        String::from_utf8_lossy(&verify.stdout),
        String::from_utf8_lossy(&verify.stderr)
    );
    let undo = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args([
            "undo",
            "--root",
            dir.to_str().unwrap(),
            "--session",
            "default",
        ])
        .output()
        .expect("undo");
    assert!(
        undo.status.success(),
        "{}{}",
        String::from_utf8_lossy(&undo.stdout),
        String::from_utf8_lossy(&undo.stderr)
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}
