use std::process::Command;

fn temp_path(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "rheo-llm-retrieval-{label}-{}-{}.tsv",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
fn retrieval_modes_report_recall_hashes_and_peak_rss() {
    let binary = env!("CARGO_BIN_EXE_rheo-retrieval");
    let truth = temp_path("truth");
    let truth_output = Command::new(binary)
        .arg("--mode")
        .arg("truth")
        .arg("--facts")
        .arg("128")
        .arg("--samples")
        .arg("1")
        .arg("--truth")
        .arg(&truth)
        .output()
        .unwrap();
    assert_eq!(truth_output.status.code(), Some(0));
    let truth_text = std::fs::read_to_string(&truth).unwrap();
    assert!(truth_text.lines().count() > 100);

    let memory = Command::new(binary)
        .arg("--mode")
        .arg("memory")
        .arg("--facts")
        .arg("128")
        .output()
        .unwrap();
    assert_eq!(memory.status.code(), Some(0));
    let stdout = String::from_utf8(memory.stdout).unwrap();
    for key in [
        "peak_rss_kb",
        "current_rss_kb",
        "complex_facts",
        "state_hash",
        "proof_hash",
    ] {
        assert!(stdout.contains(&format!("\"{key}\"")), "{stdout}");
    }

    for mode in ["table", "bm25", "bfs"] {
        let output = Command::new(binary)
            .arg("--mode")
            .arg(mode)
            .arg("--facts")
            .arg("128")
            .arg("--samples")
            .arg("3")
            .arg("--top-k")
            .arg("32")
            .arg("--truth")
            .arg(&truth)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{mode}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        for key in ["peak_rss_kb", "queries", "mean_recall", "build_ms"] {
            assert!(stdout.contains(&format!("\"{key}\"")), "{mode}: {stdout}");
        }
        if mode == "table" {
            assert!(
                stdout.contains("\"mean_recall\":1.000000"),
                "{mode}: {stdout}"
            );
        }
    }

    let _ = std::fs::remove_file(truth);
}
