//! `summarize`/`overview`: a read-only condensed prose projection.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn fake_reader(dir: &Path) -> std::path::PathBuf {
    let reader = dir.join("fake-reader.sh");
    let json = r#"{"invariance":{"sound":true},"compacted_text":"full","condensation":{"lossy":true,"text":"folded prose","reduction_percent":42.0}}"#;
    fs::write(
        &reader,
        format!(
            "#!/bin/sh\ncase \" $* \" in\n  *\" --json \"*) echo '{json}' ;;\n  *) echo 'folded prose' ;;\nesac\n"
        ),
    )
    .expect("reader");
    let mut perms = fs::metadata(&reader).expect("reader").permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&reader, perms).expect("reader mode");
    reader
}

#[test]
fn a_document_summary_is_a_labelled_lossy_reading() {
    let dir = rheo_host::test_support::temp_crate(
        "summary-doc",
        &[(
            "notes.md",
            "# Plan\nThe pump is off. The pump is off again.\n",
        )],
    );
    let doc = dir.join("notes.md");
    let reader = fake_reader(&dir);
    let original = fs::read_to_string(&doc).expect("doc");

    let output = Command::new(binary())
        .args(["summarize", doc.to_str().unwrap()])
        .env("RHEO_READ_BIN", &reader)
        .output()
        .expect("summarize");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("condensed prose"), "{text}");
    assert!(text.contains("labelled lossy"), "{text}");
    assert!(text.contains("folded prose"), "{text}");
    assert_eq!(fs::read_to_string(&doc).expect("doc"), original);

    let output = Command::new(binary())
        .args(["overview", doc.to_str().unwrap(), "--json"])
        .env("RHEO_READ_BIN", &reader)
        .output()
        .expect("overview");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{text}");
    let value: serde_json::Value =
        serde_json::from_str(text.trim()).unwrap_or_else(|_| panic!("not json: {text}"));
    assert_eq!(value["status"], "lossy", "{text}");
    assert_eq!(value["lossy"], true, "{text}");
    assert_eq!(value["reduction_percent"], 42.0, "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn overview_question_and_rooted_at_path_resolve() {
    let dir = rheo_host::test_support::temp_crate(
        "summary-overview",
        &[(
            "docs/guide.md",
            "# Guide\n\n## Setup\n\nThe cache is bounded by configuration.\n",
        )],
    );
    let reader = fake_reader(&dir);
    let output = Command::new(binary())
        .args(["ask", "what is in docs/guide.md?", "--root"])
        .arg(&dir)
        .env("RHEO_READ_BIN", &reader)
        .output()
        .expect("overview");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("condensed prose"), "{stdout}");
    assert!(stdout.contains("folded prose"), "{stdout}");

    let output = Command::new(binary())
        .args(["read", "@docs/guide.md", "--root"])
        .arg(&dir)
        .args(["--json"])
        .output()
        .expect("read at path");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    assert_eq!(value["path"], "docs/guide.md", "{value}");
    assert!(
        value["content"]
            .as_str()
            .is_some_and(|text| text.contains("cache is bounded")),
        "{value}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_code_summary_is_the_contract_prose() {
    let dir = rheo_host::test_support::temp_crate(
        "summary-code",
        &[(
            "src/lib.rs",
            "/// Adds one.\npub fn add_one(x: i64) -> i64 {\n    x + 1\n}\n",
        )],
    );
    let file = dir.join("src/lib.rs");
    let output = Command::new(binary())
        .args(["summarize", file.to_str().unwrap()])
        .output()
        .expect("summarize");
    let text = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("code summary:"), "{text}");
    assert!(
        text.contains("1 functions, 1 explained, 0 refused"),
        "{text}"
    );
    assert!(text.contains("add_one: takes 1 argument"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
