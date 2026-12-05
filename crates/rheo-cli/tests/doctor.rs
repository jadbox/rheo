//! P2 8.2: the doctor runs, names its policy, and passes in this repository.

use std::process::Command;

#[test]
fn the_doctor_reports_its_policy_and_required_checks() {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("doctor")
        .output()
        .expect("doctor runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("rheo doctor"), "{stdout}");
    assert!(stdout.contains("lexicon"), "{stdout}");
    assert!(stdout.contains("policy:"), "{stdout}");
    assert!(stdout.contains("test command:"), "{stdout}");
    assert!(
        output.status.success(),
        "a required check failed in this repository: {stdout}"
    );
}
