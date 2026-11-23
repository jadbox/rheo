//! End-to-end counterfactual compliance audit of `<a>`.
//!
//! Runs the CLI sequence from `docs/demo.md`: base queries, branch, span
//! retraction, audit, certificate, and citation checks. The retraction is also
//! compared with a from-scratch rebuild at the library level.

use rheo_reason::{evaluate, parse_program};
use std::process::Command;

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

const BIN: &str = env!("CARGO_BIN_EXE_rheo-llm");
const SOURCE: &str = include_str!("../../../tests/gold/html5-a.rhl");

fn run(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(BIN).args(args).output().expect("run rheo-llm");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn counterfactual_audit_runs_end_to_end() {
    let fixture = root().join("tests/gold/html5-a.rhl");
    let f = fixture.to_str().expect("fixture path");
    // Base: two inferred answers with page citations, and the unasserted
    // violation is Unknown.
    let (code, link, err) = run(&[f, "-p", "link_element(a)"]);
    assert_eq!(code, 0, "link_element: {err}");
    assert!(link.contains("inferred"));
    assert!(link.contains("html5:p15"));
    assert!(link.contains("attr(a,href)"));

    let (code, interactive, err) = run(&[f, "-p", "interactive_element(a)"]);
    assert_eq!(code, 0, "interactive_element: {err}");
    assert!(interactive.contains("inferred"));
    assert!(interactive.contains("html5:p15"));
    assert!(interactive.contains("category(a,interactive_content)"));

    let (code, violation, _) = run(&[f, "-p", "violates(a, a)"]);
    assert_eq!(code, 1);
    assert!(violation.contains("[unknown]"));
    assert!(violation.contains("missing: violates(a,a)"));

    // Branch: the hypothetical nesting is hypothesized, cites the branch span and
    // the book rule, and does not touch the base.
    let (code, branch, err) = run(&[
        "branch",
        f,
        "--assume",
        "contains(a, a)",
        "--span",
        "branch",
        "-p",
        "violates(a, a)",
        "--proof",
    ]);
    assert_eq!(code, 0, "branch: {err}");
    assert!(branch.contains("hypothetical"));
    assert!(branch.contains("@src(\"branch\")"));
    assert!(branch.contains("html5:p15"));
    assert!(branch.contains("contains(a,a)  [hypothesized @src(\"branch\")]"));

    let (code, branch_interactive, err) = run(&[
        "branch",
        f,
        "--assume",
        "contains(a, a)",
        "--span",
        "branch",
        "-p",
        "interactive_element(a)",
    ]);
    assert_eq!(code, 0, "branch interactive: {err}");
    assert!(branch_interactive.contains("inferred"));

    let (code, after, _) = run(&[f, "-p", "violates(a, a)"]);
    assert_eq!(code, 1, "base must remain unchanged: {after}");
    assert!(after.contains("[unknown]"));

    // Library gate: retracting p15 equals a from-scratch program without those
    // observed facts. Rules and page-14 facts remain.
    let base = evaluate(&parse_program(SOURCE).expect("fixture parses")).expect("base evaluates");
    let mut retracted = base.clone();
    retracted.retract_span("html5:p15").expect("retract p15");
    let without_p15 = SOURCE
        .lines()
        .filter(|line| !line.trim_start().starts_with("fact @src(\"html5:p15\")"))
        .collect::<Vec<_>>()
        .join("\n");
    let rebuilt = evaluate(&parse_program(&without_p15).expect("filtered fixture parses"))
        .expect("filtered fixture evaluates");
    assert_eq!(retracted.state_hash(), rebuilt.state_hash());
    assert_eq!(retracted.pointwise_hash(), rebuilt.pointwise_hash());
    assert_eq!(retracted.proof_hash(), rebuilt.proof_hash());

    // CLI retraction: it rederives, audits, and loses the href-derived link.
    let (code, retract, err) = run(&[
        "retract",
        f,
        "--span",
        "html5:p15",
        "--audit",
        "-p",
        "link_element(a)",
        "--json",
    ]);
    assert_eq!(code, 1, "retract: {err}");
    assert!(retract.contains("\"retracted\":7"));
    assert!(retract.contains("\"proof_verify\":true"));
    assert!(retract.contains("\"contradictions\":0"));
    assert!(retract.contains("\"status\":\"unknown\""));
    assert!(retract.contains(&format!(
        "\"state_hash\":\"{:016x}\"",
        retracted.state_hash()
    )));

    // Base audit and certificate.
    let (code, audit, err) = run(&["audit", f]);
    assert_eq!(code, 0, "audit: {err}");
    assert!(audit.contains("proof verify: ok"));
    assert!(audit.contains("contradictions: 0"));

    let path = std::env::temp_dir().join(format!("rheo-demo-{}.rheom", std::process::id()));
    let path = path.to_str().expect("temp path");
    let (code, _, err) = run(&["rheom", f, "-o", path]);
    assert_eq!(code, 0, "rheom: {err}");
    let (code, check, err) = run(&["check", path]);
    assert_eq!(code, 0, "check: {err}");
    assert!(check.contains("certificate: ok"));
    assert!(check.contains("proof verify: ok"));

    // A tampered state hash is refused.
    let encoded = std::fs::read_to_string(path).expect("read certificate");
    let tampered = encoded
        .lines()
        .map(|line| {
            if line.starts_with("state_hash ") {
                "state_hash 0000000000000000"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(path, tampered).expect("write tampered certificate");
    let (code, _, err) = run(&["check", path]);
    assert_eq!(code, 3);
    assert!(err.contains("state hash mismatch"), "stderr: {err}");
    std::fs::remove_file(path).ok();
}
