//! `heal FILE --claim SENTENCE`: the prose write gate. A claim is admitted by
//! the same reader as `check`; a contradiction the document did not already
//! prove refuses the edit with its two citations, and a write is re-read.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn fixture(label: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rheo-prose-write-{}-{label}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("doc.md");
    fs::write(&file, text).expect("fixture");
    file
}

fn run(args: &[&str]) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(args)
        .output()
        .expect("run rheo");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// A missing lexicon is a skip, not a pass; under the strict gate it fails.
fn missing_wordnet(stderr: &str) -> bool {
    if stderr.contains("no WordNet found") {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("prose write: {stderr}");
        }
        return true;
    }
    false
}

#[test]
fn a_contradicting_claim_is_refused_with_two_citations() {
    let file = fixture("contradiction", "The door is open.\n");
    let (ok, stdout, stderr) = run(&[
        "heal",
        file.to_str().unwrap(),
        "--claim",
        "The door is not open.",
        "--json",
    ]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(!ok, "{stdout}{stderr}");
    assert!(stdout.contains("refused"), "{stdout}");
    assert!(stdout.contains("doc:1:0"), "{stdout}");
    assert!(stdout.contains("doc:2:1"), "{stdout}");
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "The door is open.\n",
        "a refused claim writes nothing"
    );
}

#[test]
fn a_consistent_claim_is_written() {
    let file = fixture("consistent", "The door is open.\n");
    let (ok, stdout, stderr) = run(&[
        "heal",
        file.to_str().unwrap(),
        "--claim",
        "The window is shut.",
        "--write",
    ]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("written"), "{stdout}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("The door is open."), "{text}");
    assert!(text.contains("The window is shut."), "{text}");
}

#[test]
fn a_fragment_is_not_an_admitted_claim() {
    let file = fixture("fragment", "The door is open.\n");
    let (ok, stdout, stderr) = run(&[
        "heal",
        file.to_str().unwrap(),
        "--claim",
        "A quiet room",
    ]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(!ok, "{stdout}{stderr}");
    assert!(stdout.contains("no admitted claim"), "{stdout}");
}

#[test]
fn a_replace_is_checked_against_the_remaining_document() {
    let file = fixture("replace", "The door is open.\nThe window is shut.\n");
    let (ok, stdout, stderr) = run(&[
        "heal",
        file.to_str().unwrap(),
        "--claim",
        "The door is not open.",
        "--replace",
        "The window is shut.",
    ]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(!ok, "{stdout}{stderr}");
    assert!(stdout.contains("doc:1:0"), "{stdout}");
    assert!(stdout.contains("doc:2:1"), "{stdout}");
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "The door is open.\nThe window is shut.\n",
        "a refused replace writes nothing"
    );
}

#[test]
fn a_consistent_replace_is_written() {
    let file = fixture("replace-ok", "The door is open.\n");
    let (ok, stdout, stderr) = run(&[
        "heal",
        file.to_str().unwrap(),
        "--claim",
        "The door is shut.",
        "--replace",
        "The door is open.",
        "--write",
    ]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(ok, "{stdout}{stderr}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("The door is shut."), "{text}");
    assert!(!text.contains("The door is open."), "{text}");
}

#[test]
fn a_duplicate_replace_is_refused_not_guessed() {
    // `--replace` has no line anchor: the first of two identical sentences is
    // a guess, and a silent write could edit the wrong one.
    let file = fixture(
        "duplicate-replace",
        "The cat is black.\n\nThe cat is black.\n",
    );
    let (ok, stdout, stderr) = run(&[
        "heal",
        file.to_str().unwrap(),
        "--claim",
        "The cat is white.",
        "--replace",
        "The cat is black.",
        "--json",
    ]);
    if missing_wordnet(&stderr) {
        return;
    }
    assert!(!ok, "{stdout}{stderr}");
    assert!(stdout.contains("occurs 2 times"), "{stdout}");
    let text = fs::read_to_string(&file).expect("read");
    assert_eq!(text, "The cat is black.\n\nThe cat is black.\n");
}
