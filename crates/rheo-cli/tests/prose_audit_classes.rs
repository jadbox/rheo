//! `rheo audit <doc>` compares attested claims, not only quantities: an
//! explicit positive/negative pair is a contradiction with both spans cited,
//! and a document without one is clean.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn doc(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-prose-audit-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join(name);
    fs::write(&file, text).unwrap();
    file
}

fn audit(file: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("audit {}", file.display()))
        .output()
        .expect("run")
}

#[test]
fn an_explicit_pair_is_a_contradiction_with_both_spans() {
    let file = doc(
        "pair.md",
        "# Gate\n\nThe gate is the 54-file scan.\n\nThe gate is not the 54-file scan.\n",
    );
    let output = audit(&file);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(2), "{stdout}");
    assert!(stdout.contains("contradiction p1"), "{stdout}");
    assert!(
        stdout.contains("`The gate is the 54-file scan.`"),
        "{stdout}"
    );
    assert!(
        stdout.contains("`The gate is not the 54-file scan.`"),
        "{stdout}"
    );
}

#[test]
fn a_document_without_a_pair_is_clean() {
    let file = doc(
        "clean.md",
        "# Gate\n\nThe gate is the 54-file scan.\n\nThe suite is green.\n",
    );
    let output = audit(&file);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(!stdout.contains("contradiction p"), "{stdout}");
}

#[test]
fn a_negation_of_another_subject_is_not_a_pair() {
    // Same object, different subject: the law compares one subject's claim,
    // so a negation about another subject is not a contradiction.
    let file = doc(
        "subjects.md",
        "# Gate\n\nThe gate is the 54-file scan.\n\nThe suite is not the 54-file scan.\n",
    );
    let output = audit(&file);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!stdout.contains("contradiction p"), "{stdout}");
    assert_ne!(output.status.code(), Some(2), "{stdout}");
}
