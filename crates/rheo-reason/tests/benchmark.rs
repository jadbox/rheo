use std::process::Command;

fn field<'a>(json: &'a str, key: &str) -> &'a str {
    let marker = format!("\"{key}\":\"");
    let start = json
        .find(&marker)
        .unwrap_or_else(|| panic!("missing {key}"));
    let rest = &json[start + marker.len()..];
    let end = rest.find('"').expect("closed JSON string");
    &rest[..end]
}

#[test]
fn benchmark_reports_machine_hashes_and_percentiles_reproducibly() {
    let binary = env!("CARGO_BIN_EXE_rheo-bench");
    let run = || {
        let output = Command::new(binary)
            .arg("--facts")
            .arg("128")
            .arg("--samples")
            .arg("32")
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0));
        String::from_utf8(output.stdout).unwrap()
    };
    let first = run();
    let second = run();
    for key in [
        "command",
        "commit",
        "state_hash",
        "pointwise_hash",
        "proof_hash",
        "machine",
    ] {
        assert!(first.contains(&format!("\"{key}\"")), "{first}");
    }
    for key in ["open_p50_ns", "open_p95_ns", "open_p99_ns"] {
        assert!(first.contains(&format!("\"{key}\"")), "{first}");
    }
    assert_eq!(field(&first, "state_hash"), field(&second, "state_hash"));
    assert_eq!(field(&first, "proof_hash"), field(&second, "proof_hash"));
    assert_eq!(
        field(&first, "pointwise_hash"),
        field(&second, "pointwise_hash")
    );
    assert_eq!(field(&first, "state_hash").len(), 16);
}
