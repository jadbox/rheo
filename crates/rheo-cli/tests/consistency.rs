//! CLI consistency questions: the three phrasings on a contradictory document.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const CONTRADICTION: &str = "=== page 1 ===\nThe door is open.\nThe door is not open.\n";
const CONSISTENT: &str = "=== page 1 ===\nThe door is open.\nThe sky is blue.\n";
const NO_CLAIMS: &str = "=== page 1 ===\nContents\n1. Introduction\n2. Methods\n";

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
