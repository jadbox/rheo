use std::process::Command;

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn audit_clean_and_contradictory_models() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");

    let temporal = root().join("examples/temporal.rhl");
    let clean = Command::new(binary)
        .arg("audit")
        .arg(&temporal)
        .output()
        .unwrap();
    assert_eq!(clean.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&clean.stdout);
    assert!(stdout.contains("proof verify: ok"));
    assert!(stdout.contains("contradictions: 0"));

    let contradiction = root().join("examples/contradiction.rhl");
    let conflicted = Command::new(binary)
        .arg("audit")
        .arg(&contradiction)
        .output()
        .unwrap();
    assert_eq!(conflicted.status.code(), Some(2));
    let stdout = String::from_utf8_lossy(&conflicted.stdout);
    assert!(stdout.contains("contradictions: 1"));
    assert!(stdout.contains("contradiction: p(bob)"));
    assert!(stdout.contains("!p(bob)"));
}

#[test]
fn audit_json_reports_clean_and_contradictory_models() {
    let binary = env!("CARGO_BIN_EXE_rheo-llm");
    let temporal = root().join("examples/temporal.rhl");
    let clean = Command::new(binary)
        .arg("audit")
        .arg(&temporal)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(clean.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&clean.stdout);
    assert!(stdout.contains("\"ok\":true"), "{stdout}");
    assert!(stdout.contains("\"contradictions\":[]"), "{stdout}");

    let contradiction = root().join("examples/contradiction.rhl");
    let conflicted = Command::new(binary)
        .arg("audit")
        .arg(&contradiction)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(conflicted.status.code(), Some(2));
    let stdout = String::from_utf8_lossy(&conflicted.stdout);
    assert!(stdout.contains("\"ok\":false"), "{stdout}");
    assert!(stdout.contains("\"contradictions\":[{"), "{stdout}");
    assert!(stdout.contains("p(bob)"), "{stdout}");
}
