//! P2: the project inventory is `report <dir>`; `condense <dir>` is
//! ambiguous and names both remedies instead of guessing.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-report-{}-{label}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("scratch");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"report_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(dir.join("src/lib.rs"), "pub fn active() -> i32 { 1 }\n").expect("source");
    dir
}

#[test]
fn report_is_the_project_inventory() {
    let dir = scratch("inventory");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .args(["ask", &format!("report {}", dir.display())])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("project:"), "{stdout}");
    assert!(stdout.contains("duplicates:"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn condense_a_directory_refuses_with_both_remedies() {
    let dir = scratch("condense");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .args(["ask", &format!("condense {}", dir.display()), "--json"])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    assert_eq!(value["status"], "refused", "{stdout}");
    assert_eq!(value["reason_code"], "ambiguous_verb", "{stdout}");
    let next = value["next"].as_array().expect("next");
    assert_eq!(next.len(), 2, "{stdout}");
    assert!(
        next[0].as_str().is_some_and(|step| step.contains("report")),
        "{stdout}"
    );
    assert!(
        next[1]
            .as_str()
            .is_some_and(|step| step.contains("optimize")),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn report_names_the_cut_ledger() {
    let dir = scratch("cut-ledger");
    fs::write(
        dir.join("src/lib.rs"),
        "pub fn total_a(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n\npub fn total_b(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n",
    )
    .expect("source");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .args(["ask", &format!("report {}", dir.display())])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("duplicates: 1 groups"), "{stdout}");
    assert!(stdout.contains("cuts: 1 row"), "{stdout}");
    assert!(stdout.contains("remove src/lib.rs:"), "{stdout}");
    assert!(stdout.contains("retain src/lib.rs:"), "{stdout}");
    assert!(stdout.contains("oracle:"), "{stdout}");
    assert!(stdout.contains("suite:"), "{stdout}");
    assert!(stdout.contains("total_b"), "{stdout}");

    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .args(["ask", "--json", &format!("report {}", dir.display())])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    let rows = value["cuts"]["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("cuts rows: {stdout}"));
    assert_eq!(rows.len(), 1, "{stdout}");
    let row = &rows[0];
    assert!(
        row["removed"].as_str().unwrap().contains("total_b"),
        "{stdout}"
    );
    assert!(
        row["retained"].as_str().unwrap().contains("total_a"),
        "{stdout}"
    );
    assert_eq!(
        row["oracle"], "a covering test names the retained owner",
        "{stdout}"
    );
    assert!(
        row["suite"].as_str().unwrap().contains("cargo test"),
        "{stdout}"
    );
    assert!(row["removed_lines"].as_u64().unwrap() > 0, "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn report_retains_the_tested_duplicate_and_removes_the_untested_copy() {
    let dir = scratch("duplicate-retain-tested");
    fs::write(
        dir.join("src/a.rs"),
        "pub fn unused_helper(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n",
    )
    .expect("a.rs");
    fs::write(
        dir.join("src/lib.rs"),
        "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sums() {\n        assert_eq!(total(&[1, 2, 3]), 6);\n    }\n}\n",
    )
    .expect("lib.rs");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .args(["ask", "--json", &format!("report {}", dir.display())])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    let rows = value["cuts"]["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("cuts rows: {stdout}"));
    assert_eq!(rows.len(), 1, "{stdout}");
    let row = &rows[0];
    assert!(
        row["removed"].as_str().unwrap().contains("a.rs")
            && row["removed"].as_str().unwrap().contains("unused_helper"),
        "{stdout}"
    );
    assert!(
        row["retained"].as_str().unwrap().contains("lib.rs")
            && row["retained"].as_str().unwrap().contains("total"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn report_names_the_prose_cut_ledger() {
    let dir = std::env::temp_dir().join(format!("rheo-report-prose-cut-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("prose dir");
    fs::write(
        dir.join("prose.md"),
        "The door is open.\n\n\u{c}\n\nThe door is open.\n\n\u{c}\n\nThe window is closed.\n",
    )
    .expect("prose");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .args(["ask", &format!("report {}", dir.display())])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("prose cuts: 1 document"), "{stdout}");
    assert!(stdout.contains("remove p2 [duplicate]"), "{stdout}");
    assert!(stdout.contains("retain p1"), "{stdout}");
    assert!(
        stdout.contains("oracle: zero-diff render (sound)"),
        "{stdout}"
    );
    assert!(stdout.contains("17 chars"), "{stdout}");

    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .args(["ask", "--json", &format!("report {}", dir.display())])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    let rows = value["prose_cuts"]["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("prose cuts rows: {stdout}"));
    assert_eq!(rows.len(), 1, "{stdout}");
    let row = &rows[0];
    assert_eq!(row["document"], "prose.md", "{stdout}");
    assert!(
        row["removed"].as_str().unwrap().contains("p2 [duplicate]"),
        "{stdout}"
    );
    assert_eq!(row["retained"], "p1", "{stdout}");
    assert_eq!(row["oracle"], "zero-diff render (sound)", "{stdout}");
    assert_eq!(row["chars"], 17, "{stdout}");
    assert_eq!(row["cuts"], 1, "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn report_names_the_surface_findings() {
    let dir = scratch("surface-findings");
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("src/main.rs"),
        "fn run() {\n    match raw.first().map(String::as_str) {\n        Some(\"tool\") => { return Ok(()); }\n        Some(\"old\") => { return Err(\"removed\"); }\n        Some(\"tool\") => { return Ok(()); }\n        _ => {}\n    }\n}\n",
    )
    .expect("main");
    fs::write(
        dir.join("README.md"),
        "# Fixture\n\nUsage:\n\n  rheo tool run\n  rheo old run\n  rheo tool again\n",
    )
    .expect("guide");
    // A test fixture's `fn run()` string is not a second CLI.
    fs::write(
        dir.join("src/surface.rs"),
        "#[cfg(test)]\nmod tests {\n    const DISPATCH: &str = r#\"fn run() { match raw { Some(\\\"tool\\\") => {}, Some(\\\"tool\\\") => {} } }\"#;\n}\n",
    )
    .expect("fixture");
    fs::write(
        dir.join("main.go"),
        "package main\n\nfunc main() {\n    viper.BindPFlag(\"timeout\", cmd.Flags().Lookup(\"missing\"))\n}\n",
    )
    .expect("go");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .args(["ask", &format!("report {}", dir.display())])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.contains("surface findings: 3"), "{stdout}");
    // The guide repeats `tool`, but repetition is one atom with many spans.
    assert!(
        !stdout.contains("the guide promises `tool` more than once"),
        "{stdout}"
    );
    assert!(stdout.contains("duplicate: src/main.rs:"), "{stdout}");
    assert!(
        stdout.contains("the program answers `tool` more than once"),
        "{stdout}"
    );
    assert!(stdout.contains("contradicted: README.md:"), "{stdout}");
    assert!(
        stdout.contains("the guide promises `old`; the program refuses it"),
        "{stdout}"
    );
    assert!(stdout.contains("inert: main.go:"), "{stdout}");
    assert!(
        stdout.contains("binds to undeclared target `missing`"),
        "{stdout}"
    );

    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .args(["ask", "--json", &format!("report {}", dir.display())])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|_| panic!("not json: {stdout}"));
    let rows = value["surface_findings"]["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("surface rows: {stdout}"));
    assert_eq!(rows.len(), 3, "{stdout}");
    let classes: Vec<&str> = rows
        .iter()
        .filter_map(|row| row["class"].as_str())
        .collect();
    assert!(classes.contains(&"contradicted"), "{stdout}");
    assert!(classes.contains(&"duplicate"), "{stdout}");
    assert!(classes.contains(&"inert"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}
