//! The declared-model LP surface is a first-class command.

use std::path::Path;
use std::process::Command;

#[test]
fn solve_cli_returns_a_checked_solution() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/gold/lp/transport.json");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-agent"))
        .arg("solve")
        .arg(&fixture)
        .arg("--json")
        .output()
        .expect("run rheo-agent solve");
    assert!(
        output.status.success(),
        "solve failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json solution");
    assert_eq!(value["status"], "optimal");
    assert!((value["objective"].as_f64().unwrap() - 41.0).abs() < 1e-6);
    assert_eq!(value["values"]["ax"], 10.0);
    assert_eq!(value["values"]["ay"], 0.0);
    assert_eq!(value["values"]["bx"], 2.0);
    assert_eq!(value["values"]["by"], 13.0);
    assert_eq!(value["certificate"].as_str().unwrap().len(), 16);
}
