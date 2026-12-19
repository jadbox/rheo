//! Dogfood: `rheo ask <file.rs> "explain <name>"` answers code→prose from the
//! body's syntax, and refuses with the engine's reason otherwise.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SOURCE: &str = r#"pub fn add(a: i64, b: i64) -> i64 {
    a + b
}

pub fn classify(x: i64) -> i64 {
    if x > 10 { 1 } else { 0 }
}

pub fn total(xs: &[i64]) -> i64 {
    xs.iter().copied().sum()
}

pub fn opaque(name: &str) -> usize {
    for part in name.split('-') {
        if part.is_empty() { return 0; }
    }
    1
}
"#;

fn fixture(name: &str) -> PathBuf {
    rheo_host::test_support::temp_crate(name, &[("lib.rs", SOURCE)]).join("lib.rs")
}

fn ask(path: &PathBuf, question: &str) -> (String, String, Option<i32>) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(path)
        .arg(question)
        .output()
        .expect("run");
    (
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
        output.status.code(),
    )
}

#[test]
fn a_free_form_question_returns_evidence_not_a_refusal() {
    let path = fixture("explain-body");
    let (stdout, stderr, code) = ask(&path, "does classify have an edge case?");
    assert_eq!(code, Some(0), "{stdout:?} {stderr}");
    assert!(stdout.contains("code focus:"), "{stdout}");
    assert!(stdout.contains("classify:"), "{stdout}");
    assert!(stdout.contains("body:"), "{stdout}");
    assert!(
        stdout.contains("attested structure, not a prose answer"),
        "{stdout}"
    );
    assert!(
        !stderr.contains("use a compaction or audit prompt"),
        "{stderr}"
    );
    // The spec resolver no longer steals a "for a …" question from a source.
    let (stdout, stderr, code) = ask(&path, "Review this function for a collision edge case.");
    assert_eq!(code, Some(0), "{stdout:?} {stderr}");
    assert!(
        !format!("{stdout}{stderr}").contains("spec_not_found"),
        "{stdout:?} {stderr}"
    );
    assert!(stdout.contains("4 functions, 4 explained"), "{stdout}");
    // No name in the question is still evidence: the file's functions.
    let (stdout, _, code) = ask(&path, "is there a risk in this file?");
    assert_eq!(code, Some(0), "{stdout}");
    assert!(stdout.contains("matched: none"), "{stdout}");
    assert!(stdout.contains("add:"), "{stdout}");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_function_is_explained_from_its_body() {
    let path = fixture("explain-focus");
    for (question, expected) in [
        ("what does fn add do?", "`add` returns `a + b`."),
        (
            "what does fn classify do?",
            "`classify` returns `1` when `x > 10`; otherwise `0`.",
        ),
        ("explain total", "`total` returns the sum of `xs`."),
    ] {
        let (stdout, stderr, code) = ask(&path, question);
        assert!(stdout.contains(expected), "{question}: {stdout:?} {stderr}");
        assert_eq!(code, Some(0), "{question}: {stdout:?} {stderr}");
        assert!(
            !stderr.contains("use a compaction or audit prompt"),
            "{question}: {stderr}"
        );
    }
    // A loop with a guarded early return is a bracketed block clause now.
    let (stdout, _, code) = ask(&path, "what does fn opaque do?");
    assert!(stdout.contains("for each `part`"), "{stdout}");
    assert!(stdout.contains("then `return 0`"), "{stdout}");
    assert_eq!(code, Some(0), "{stdout}");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_question_with_the_path_in_the_sentence_focuses_that_file() {
    let dir = rheo_host::test_support::temp_crate("explain-in-path", &[("lib.rs", SOURCE)]);
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(&dir)
        .args(["ask", "explain add and classify in lib.rs"])
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout:?} {stderr}");
    assert!(stdout.contains("code focus:"), "{stdout:?} {stderr}");
    assert!(
        stdout.contains("add") && stdout.contains("classify"),
        "{stdout}"
    );
    assert!(!stderr.contains("is not a file or a directory"), "{stderr}");

    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args([
            "ask",
            "explain add and classify in lib.rs",
            "--root",
            dir.to_str().unwrap(),
        ])
        .output()
        .expect("rooted run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout:?} {stderr}");
    assert!(stdout.contains("code focus:"), "{stdout:?} {stderr}");
    assert!(!stderr.contains("is not a file or a directory"), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

const PLACE_SOURCE: &str = r#"/// Planar/film spatial place segmentation: sequential whole-video structural
/// places without colour, palette or observer pose.
pub fn structural_place_groups(values: &[i64]) -> i64 {
    values.len() as i64
}

/// Whole-video spatial place assignment from observer camera poses. Valid scan
/// frames inherit the place of the nearest posed view; views themselves are
/// assigned to places by spatial proximity of their observer centers (never colour).
pub fn spatial_place_assignment(values: &[i64]) -> i64 {
    values.len() as i64
}
"#;

#[test]
fn a_multiline_contract_and_cited_evidence_answer_a_semantic_question() {
    let dir =
        rheo_host::test_support::temp_crate("place-focus", &[("observed_level.rs", PLACE_SOURCE)]);
    let path = dir.join("observed_level.rs");
    let question = "Does structural_place_groups avoid palette/colour heuristics, and what does spatial_place_assignment use for place identity?";
    let (stdout, stderr, code) = ask(&path, question);
    assert_eq!(code, Some(0), "{stdout:?} {stderr}");
    assert!(
        stdout.contains("without colour, palette or observer pose"),
        "full contract must not be truncated to its first line: {stdout}"
    );
    assert!(
        stdout.contains("spatial proximity of their observer centers (never colour)"),
        "second contract must answer place identity: {stdout}"
    );
    assert!(stdout.contains("evidence:"), "{stdout}");
    assert!(
        stdout.contains("places without colour, palette or observer pose."),
        "cited doc line: {stdout}"
    );
    assert!(
        stdout.contains("proximity of their observer centers (never colour)."),
        "cited doc line: {stdout}"
    );
    assert!(
        stdout.contains("attested structure, not a prose answer"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}
