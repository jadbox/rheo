//! CLI consistency questions: the three phrasings on a contradictory document.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CONTRADICTION: &str = "=== page 1 ===\nThe door is open.\nThe door is not open.\n";
const CONSISTENT: &str = "=== page 1 ===\nThe door is open.\nThe sky is blue.\n";
const NO_CLAIMS: &str = "=== page 1 ===\nContents\n1. Introduction\n2. Methods\n";
const MARY_TIMELINE: &str =
    "=== page 1 ===\nMary died in 1995.\n\x0C=== page 2 ===\nMary was married in 1999.\n";
const BETTY_CONTRAST: &str = "=== page 1 ===\nBetty loves Tom for many reasons.\n\x0C=== page 2 ===\nBut then, without explanation, Betty marries Bob.\n";
const BOB_STATUS: &str = "=== page 1 ===\nBob never had a job.\nBob worked at the coal mine.\n";

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo-llm")
}

fn wordnet_available() -> bool {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir()
}

fn fixture(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-consistency-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("consistency dir");
    let doc = dir.join("doc.txt");
    fs::write(&doc, text).expect("doc");
    doc
}

fn ask(doc: &Path, question: &str) -> std::process::Output {
    Command::new(binary())
        .arg("ask")
        .arg(doc)
        .arg(question)
        .output()
        .expect("consistency ask")
}

#[test]
fn consistency_questions_answer_from_the_attested_claims() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let contradiction = fixture("contradiction", CONTRADICTION);
    let logical = ask(&contradiction, "is this document logical?");
    let stdout = String::from_utf8_lossy(&logical.stdout);
    let stderr = String::from_utf8_lossy(&logical.stderr);
    assert_eq!(logical.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("no: 1 inconsistency"), "{stdout}");
    assert!(stdout.contains("The door is open."), "{stdout}");
    assert!(stdout.contains("The door is not open."), "{stdout}");

    let illogical = ask(&contradiction, "is this doc illogical?");
    let stdout = String::from_utf8_lossy(&illogical.stdout);
    assert!(
        stdout.contains("yes: 1 inconsistency"),
        "{stdout}{}",
        String::from_utf8_lossy(&illogical.stderr)
    );

    let list = ask(&contradiction, "what logical inconsistencies are in this?");
    let stdout = String::from_utf8_lossy(&list.stdout);
    assert!(stdout.contains("1 inconsistency"), "{stdout}");

    let consistent = fixture("consistent", CONSISTENT);
    let yes = ask(&consistent, "is this document logical?");
    let stdout = String::from_utf8_lossy(&yes.stdout);
    assert!(
        stdout.contains("yes: no explicit contradiction in 2"),
        "{stdout}{}",
        String::from_utf8_lossy(&yes.stderr)
    );

    let no_claims = fixture("none", NO_CLAIMS);
    let unknown = ask(&no_claims, "is this document logical?");
    let stdout = String::from_utf8_lossy(&unknown.stdout);
    assert!(
        stdout.contains("unknown: no formalizable claims"),
        "{stdout}{}",
        String::from_utf8_lossy(&unknown.stderr)
    );

    for dir in [contradiction, consistent, no_claims] {
        let _ = fs::remove_dir_all(dir.parent().expect("parent"));
    }
}

#[test]
fn temporal_conflicts_and_contrasts_are_labelled() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let mary = fixture("mary", MARY_TIMELINE);
    let conflict = ask(&mary, "is this document logical?");
    let stdout = String::from_utf8_lossy(&conflict.stdout);
    assert_eq!(conflict.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("no: 1 inconsistency"),
        "{stdout}\nDOC={mary:?} LEN={} STDERR={}",
        std::fs::read_to_string(&mary).map(|t| t.len()).unwrap_or(0),
        String::from_utf8_lossy(&conflict.stderr)
    );
    assert!(
        stdout.contains("inferred: declared state profile"),
        "{stdout}"
    );
    assert!(stdout.contains("Mary died in 1995."), "{stdout}");
    assert!(stdout.contains("Mary was married in 1999."), "{stdout}");

    let betty = fixture("betty", BETTY_CONTRAST);
    let contrast = ask(&betty, "is this document logical?");
    let stdout = String::from_utf8_lossy(&contrast.stdout);
    assert_eq!(contrast.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("yes: no explicit contradiction"),
        "{stdout}"
    );
    assert!(
        stdout.contains("narrative contrast (not a contradiction)"),
        "{stdout}"
    );
    assert!(!stdout.contains("inconsistency(ies)"), "{stdout}");

    for dir in [mary, betty] {
        let _ = fs::remove_dir_all(dir.parent().expect("parent"));
    }
}

#[test]
fn a_dimensional_type_error_is_a_logical_inconsistency() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let dimension = fixture(
        "dimension",
        "=== page 1 ===\nPhase one takes 5 weeks + 3 dollars.\nA task is a unit of work.\n",
    );
    let out = ask(&dimension, "is this document logical?");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("no: 1 inconsistency"), "{stdout}");
    assert!(stdout.contains("dimension_error"), "{stdout}");
    assert!(stdout.contains("5 weeks + 3 dollars"), "{stdout}");
    let _ = fs::remove_dir_all(dimension.parent().expect("parent"));
}

#[test]
fn a_negated_status_conflicts_with_an_affirmed_status() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let bob = fixture("bob", BOB_STATUS);
    let conflict = ask(&bob, "is this document logical?");
    let stdout = String::from_utf8_lossy(&conflict.stdout);
    assert_eq!(conflict.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("no: 1 inconsistency"), "{stdout}");
    assert!(stdout.contains("Bob worked at the coal mine."), "{stdout}");
    assert!(stdout.contains("Bob never had a job."), "{stdout}");

    let _ = fs::remove_dir_all(bob.parent().expect("parent"));
}
