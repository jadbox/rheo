//! The CLI's local tool executor: a declared harness tool runs through the
//! shared catalog, and an undeclared name refuses like the service.

#![cfg(unix)]

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-tools-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("sub")).expect("scratch");
    fs::write(dir.join("notes.md"), "alpha\nbeta\n").expect("notes");
    fs::write(dir.join("sub/other.md"), "beta two\n").expect("other");
    dir
}

fn run(dir: &Path, prompt: &str, json: bool) -> (i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rheo"));
    command.args(["ask", "--root"]).arg(dir);
    if json {
        command.arg("--json");
    }
    let output = command.arg(prompt).output().expect("cli");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
    )
}

#[test]
fn read_grep_and_glob_execute_through_the_catalog() {
    let dir = scratch("exec");

    let (code, stdout) = run(
        &dir,
        r#"{"tool":"read","arguments":{"filePath":"notes.md"}}"#,
        true,
    );
    assert_eq!(code, 0, "{stdout}");
    let envelope: Value = serde_json::from_str(&stdout).expect("read envelope");
    assert_eq!(envelope["rows"][0]["detail"], "alpha\nbeta\n", "{envelope}");

    let (code, stdout) = run(
        &dir,
        r#"{"tool":"grep","arguments":{"pattern":"beta"}}"#,
        true,
    );
    assert_eq!(code, 0, "{stdout}");
    let envelope: Value = serde_json::from_str(&stdout).expect("grep envelope");
    let rows = envelope["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 2, "{envelope}");
    assert!(rows[0]["detail"].as_str().unwrap().contains("notes.md:2"));

    let (code, stdout) = run(
        &dir,
        r#"{"tool":"glob","arguments":{"pattern":"**/*.md"}}"#,
        true,
    );
    assert_eq!(code, 0, "{stdout}");
    let envelope: Value = serde_json::from_str(&stdout).expect("glob envelope");
    let rows = envelope["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 2, "{envelope}");

    let (code, stdout) = run(
        &dir,
        r#"{"tool":"read","arguments":{"filePath":"notes.md"}}"#,
        false,
    );
    assert_eq!(code, 0);
    assert_eq!(stdout, "alpha\nbeta\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_lookup_plan_is_readable_in_text_mode() {
    let dir = scratch("plan-text");
    let (code, stdout) = run(
        &dir,
        r#"{"lookup":{"url":"https://example.com/","query":"changes"}}"#,
        false,
    );
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("1. webfetch"), "{stdout}");
    assert!(stdout.contains("primary"), "{stdout}");
    assert!(stdout.contains("2. websearch"), "{stdout}");
    assert!(stdout.contains("secondary"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_undeclared_tool_refuses_and_a_web_tool_is_a_call() {
    let dir = scratch("call");
    let (code, stdout) = run(&dir, r#"{"tool":"ghost","arguments":{}}"#, true);
    assert_eq!(code, 2, "{stdout}");
    let refusal: Value = serde_json::from_str(&stdout).expect("refusal");
    assert_eq!(refusal["reason_code"], "tool");
    assert!(
        refusal["reason"]
            .as_str()
            .unwrap()
            .contains("tool_undeclared")
    );

    let (code, stdout) = run(
        &dir,
        r#"{"tool":"websearch","arguments":{"query":"rust"}}"#,
        true,
    );
    assert_eq!(code, 0, "{stdout}");
    let call: Value = serde_json::from_str(&stdout).expect("call");
    assert_eq!(call["tool"], "websearch");
    assert_eq!(call["arguments"]["query"], "rust");

    let (code, stdout) = run(
        &dir,
        r#"{"tool":"websearch","arguments":{"query":"rust"}}"#,
        false,
    );
    assert_eq!(code, 0);
    assert!(stdout.contains("call: websearch"), "{stdout}");
    assert!(stdout.contains("the agent executes this tool"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_download_writes_after_the_binary_check() {
    let dir = scratch("download");
    let (code, stdout) = run(
        &dir,
        r#"{"tool":"download","arguments":{"url":"https://example.com/a.html","filePath":"a.html","content":"<h1>hi</h1>"}}"#,
        true,
    );
    assert_eq!(code, 0, "{stdout}");
    let envelope: Value = serde_json::from_str(&stdout).expect("download envelope");
    assert_eq!(envelope["source"]["kind"], "external", "{envelope}");
    assert_eq!(envelope["source"]["tool"], "download");
    assert_eq!(
        fs::read_to_string(dir.join("a.html")).expect("file"),
        "<h1>hi</h1>"
    );

    let (code, stdout) = run(
        &dir,
        r#"{"tool":"download","arguments":{"url":"https://example.com/a.png","filePath":"a.png","content":"hello"}}"#,
        true,
    );
    assert_eq!(code, 2, "{stdout}");
    let refusal: Value = serde_json::from_str(&stdout).expect("refusal");
    assert_eq!(refusal["reason_code"], "content_mismatch");
    assert!(!dir.join("a.png").exists());

    let (code, stdout) = run(
        &dir,
        r#"{"tool":"download","arguments":{"url":"http://127.0.0.1/a.html","filePath":"b.html","content":"hi"}}"#,
        true,
    );
    assert_eq!(code, 2, "{stdout}");
    let refusal: Value = serde_json::from_str(&stdout).expect("refusal");
    assert_eq!(refusal["reason_code"], "private_url");
    let _ = fs::remove_dir_all(&dir);
}
