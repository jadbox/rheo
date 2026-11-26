//! Cross-domain join: prose quantity ↔ Rust constant through a declared map.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rheo-llm"))
}

fn fixture(tag: &str, doc: &str, constants: &str, map: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-join-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("doc.txt"), doc).unwrap();
    fs::write(dir.join("consts.rs"), constants).unwrap();
    fs::write(dir.join("map.tsv"), map).unwrap();
    dir
}

fn run(dir: &Path) -> std::process::Output {
    Command::new(bin())
        .args([
            "join",
            dir.join("doc.txt").to_str().unwrap(),
            "--constants",
            dir.join("consts.rs").to_str().unwrap(),
            "--map",
            dir.join("map.tsv").to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("join")
}

#[test]
fn join_reports_agreement_and_contradiction_with_both_citations() {
    let dir = fixture(
        "mixed",
        "=== page 1 ===\nThe retry budget is three.\nThe request timeout is 30 seconds.\n",
        "const RETRY_BUDGET: u32 = 3;\nconst TIMEOUT_SECS: u64 = 60;\n",
        "retry budget\tRETRY_BUDGET\nrequest timeout\tTIMEOUT_SECS\n",
    );
    let output = run(&dir);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(2), "{stdout}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(parsed["agree"][0]["term"], "retry budget");
    assert_eq!(parsed["agree"][0]["prose_value"], "3");
    assert_eq!(parsed["agree"][0]["code_value"], "3");
    assert_eq!(parsed["agree"][0]["page"], 1);
    assert_eq!(parsed["agree"][0]["line"], 1);
    assert_eq!(parsed["contradict"][0]["term"], "request timeout");
    assert_eq!(parsed["contradict"][0]["prose_value"], "30");
    assert_eq!(parsed["contradict"][0]["code_value"], "60");
    assert_eq!(parsed["coverage"]["used"], 2);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn join_is_clean_when_every_mapped_quantity_agrees() {
    let dir = fixture(
        "clean",
        "=== page 1 ===\nThe retry budget is three.\n",
        "const RETRY_BUDGET: u32 = 3;\n",
        "retry budget\tRETRY_BUDGET\n",
    );
    let output = run(&dir);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert!(parsed["contradict"].as_array().unwrap().is_empty());
    assert_eq!(parsed["agree"][0]["term"], "retry budget");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn join_refuses_unmapped_and_opaque_values() {
    let dir = fixture(
        "refuse",
        "=== page 1 ===\nThe port is 8080.\nThe limit is 4.\n",
        "const LIMIT: u32 = 1 + 2;\n",
        "limit\tLIMIT\n",
    );
    let output = run(&dir);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(parsed["unmapped"][0]["term"], "port");
    assert_eq!(parsed["opaque"][0]["symbol"], "LIMIT");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_conflicting_map_declaration_is_refused() {
    let dir = fixture(
        "conflict",
        "=== page 1 ===\nThe retry budget is three.\n",
        "const A: u32 = 3;\nconst B: u32 = 3;\n",
        "retry budget\tA\nretry budget\tB\n",
    );
    let output = run(&dir);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_ne!(output.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("maps to both"), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn natural_language_join_routes_from_ask() {
    let dir = fixture(
        "ask",
        "=== page 1 ===\nThe retry budget is three.\nThe request timeout is 30 seconds.\n",
        "const RETRY_BUDGET: u32 = 3;\nconst TIMEOUT_SECS: u64 = 60;\n",
        "retry budget\tRETRY_BUDGET\nrequest timeout\tTIMEOUT_SECS\n",
    );
    let output = Command::new(bin())
        .args([
            "ask",
            dir.join("doc.txt").to_str().unwrap(),
            "does the document match the code?",
            "--constants",
            dir.join("consts.rs").to_str().unwrap(),
            "--map",
            dir.join("map.tsv").to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("ask join");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(2), "{stdout}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("json");
    assert_eq!(parsed["agree"][0]["term"], "retry budget");
    assert_eq!(parsed["contradict"][0]["term"], "request timeout");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn join_flags_on_a_non_join_question_are_refused() {
    let dir = fixture(
        "nonjoin",
        "=== page 1 ===\nThe retry budget is three.\n",
        "const RETRY_BUDGET: u32 = 3;\n",
        "retry budget\tRETRY_BUDGET\n",
    );
    let output = Command::new(bin())
        .args([
            "ask",
            dir.join("doc.txt").to_str().unwrap(),
            "who wrote this?",
            "--constants",
            dir.join("consts.rs").to_str().unwrap(),
            "--map",
            dir.join("map.tsv").to_str().unwrap(),
        ])
        .output()
        .expect("ask nonjoin");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_ne!(output.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("apply to a join question"), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
}
