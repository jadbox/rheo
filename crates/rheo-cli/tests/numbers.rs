//! Numeric consistency over prose: a sum past a deadline must be refused, and
//! the sentence that carries it named. A number with no dimension is not a
//! quantity and must not be counted.

use std::process::Command;

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn a_phase_sum_past_the_deadline_is_a_contradiction() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let output = Command::new(binary)
        .arg("numbers")
        .arg(root().join("tests/gold/numeric-paper.md"))
        .output()
        .expect("numbers runs");
    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("contradiction: 15 weeks exceeds 12 weeks"),
        "{stdout}"
    );
    assert!(stdout.contains("§Proposal"), "{stdout}");
    assert!(stdout.contains("cut: §Proposal"), "{stdout}");
    assert!(!stdout.contains("§Delivery —"), "{stdout}");
}

#[test]
fn a_phase_sum_inside_the_deadline_is_quiet() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let output = Command::new(binary)
        .arg("numbers")
        .arg(root().join("tests/gold/numeric-paper-consistent.md"))
        .output()
        .expect("numbers runs");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("no numeric contradiction"), "{stdout}");
}

#[test]
fn the_question_route_answers_and_states_its_scope() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let output = Command::new(binary)
        .arg("ask")
        .arg(root().join("tests/gold/numeric-paper.md"))
        .arg("are there any logical inconsistencies in this paper and what sections should be cut?")
        .output()
        .expect("ask runs");
    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("15 weeks exceeds 12 weeks"), "{stdout}");
    assert!(stdout.contains("scope: numeric claims only"), "{stdout}");
}

#[test]
fn json_names_the_conflict_and_the_cut() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let output = Command::new(binary)
        .arg("numbers")
        .arg(root().join("tests/gold/numeric-paper.md"))
        .arg("--json")
        .output()
        .expect("numbers runs");
    assert_eq!(output.status.code(), Some(2));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"status\":\"inconsistent\""), "{stdout}");
    assert!(stdout.contains("\"total\":\"15\""), "{stdout}");
    assert!(stdout.contains("\"section\":\"Proposal\""), "{stdout}");
}
