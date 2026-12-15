//! The prose write gate's frozen decision table. A claim is refused only when
//! it introduces a contradiction the document did not already prove; a guard
//! scope, a quote, a duplicate, and a pre-existing pair are not new denials.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn fixture(label: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-prose-gate-{}-{label}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("doc.md");
    fs::write(&file, text).expect("fixture");
    file
}

fn run(file: &PathBuf, args: &[&str]) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("heal")
        .arg(file)
        .args(args)
        .output()
        .expect("run rheo");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn status(stdout: &str) -> &str {
    stdout
        .lines()
        .find_map(|line| line.strip_prefix("heal: "))
        .unwrap_or("")
}

fn missing_wordnet(stderr: &str) -> bool {
    if stderr.contains("no WordNet found") {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("prose gate: {stderr}");
        }
        return true;
    }
    false
}

fn assert_refused(label: &str, text: &str, claim: &str) {
    let file = fixture(label, text);
    let (ok, stdout, stderr) = run(&file, &["--claim", claim]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(!ok, "{label}: {stdout}{stderr}");
    assert_eq!(status(&stdout), "refused", "{label}: {stdout}");
    assert!(
        stdout.matches("doc:").count() >= 2,
        "{label}: two citations: {stdout}"
    );
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        text,
        "{label}: untouched"
    );
}

fn assert_preview(label: &str, text: &str, claim: &str) {
    let file = fixture(label, text);
    let (ok, stdout, stderr) = run(&file, &["--claim", claim]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(ok, "{label}: {stdout}{stderr}");
    assert_eq!(status(&stdout), "preview", "{label}: {stdout}");
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        text,
        "{label}: untouched"
    );
}

#[test]
fn a_new_contradiction_is_refused() {
    assert_refused(
        "contradiction",
        "The door is open.\n",
        "The door is not open.",
    );
}

#[test]
fn a_guarded_pair_is_a_contradiction_under_one_scope() {
    assert_refused(
        "same-scope",
        "When the tank is full, the pump is off.\n",
        "When the tank is full, the pump is not off.",
    );
}

#[test]
fn a_guard_and_an_unconditional_claim_are_different_scopes() {
    assert_preview(
        "different-scope",
        "When the tank is full, the pump is off.\n",
        "The pump is not off.",
    );
}

#[test]
fn a_quote_is_attributed_not_asserted() {
    assert_preview(
        "quote",
        "\"The door is not open,\" she said.\n",
        "The door is open.",
    );
}

#[test]
fn a_duplicate_is_consistent() {
    assert_preview("duplicate", "The door is open.\n", "The door is open.");
}

#[test]
fn a_pre_existing_pair_does_not_block_a_clean_edit() {
    let file = fixture("pre-existing", "The door is open.\nThe door is not open.\n");
    let (ok, stdout, stderr) = run(&file, &["--claim", "The window is shut."]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(status(&stdout), "preview", "{stdout}");
    assert!(
        stdout.contains("pre-existing contradictions: 1"),
        "{stdout}"
    );
}

#[test]
fn a_replace_that_removes_a_contradiction_is_admitted() {
    let file = fixture(
        "replace-removes",
        "The door is open.\nThe door is not open.\n",
    );
    let (ok, stdout, stderr) = run(
        &file,
        &[
            "--claim",
            "The door is shut.",
            "--replace",
            "The door is not open.",
        ],
    );
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(status(&stdout), "preview", "{stdout}");
}

#[test]
fn a_fragment_is_not_an_admitted_claim() {
    let file = fixture("fragment", "The door is open.\n");
    let (ok, stdout, stderr) = run(&file, &["--claim", "A quiet room"]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(!ok, "{stdout}{stderr}");
    assert!(stdout.contains("no admitted claim"), "{stdout}");
}

#[test]
fn a_consistent_write_persists_and_the_rest_is_untouched() {
    let file = fixture("written", "The door is open.\n");
    let (ok, stdout, stderr) = run(&file, &["--claim", "The window is shut.", "--write"]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(ok, "{stdout}{stderr}");
    assert_eq!(status(&stdout), "written", "{stdout}");
    let written = fs::read_to_string(&file).unwrap();
    assert!(written.contains("The door is open."), "{written}");
    assert!(written.contains("The window is shut."), "{written}");
}

#[test]
fn a_prose_write_plan_verifies_and_undo_restores() {
    let file = fixture("plan-undo", "The door is open.\n");
    let dir = file.parent().expect("dir").to_path_buf();
    let (ok, stdout, stderr) = run(&file, &["--claim", "The window is shut.", "--write"]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(ok, "{stdout}{stderr}");
    let receipts = dir.join(".rheo").join("plans").join("default");
    let receipt = std::fs::read_dir(&receipts)
        .expect("plan receipts")
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "json"))
        .expect("plan receipt");
    let verify = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["receipt", "--verify", receipt.to_str().expect("receipt")])
        .output()
        .expect("verify");
    assert!(
        verify.status.success(),
        "{}",
        String::from_utf8_lossy(&verify.stdout)
    );
    let undo = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args([
            "undo",
            "--root",
            dir.to_str().expect("dir"),
            "--session",
            "default",
        ])
        .output()
        .expect("undo");
    assert!(
        undo.status.success(),
        "{}",
        String::from_utf8_lossy(&undo.stdout)
    );
    assert_eq!(
        std::fs::read_to_string(&file).expect("restored"),
        "The door is open.\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
