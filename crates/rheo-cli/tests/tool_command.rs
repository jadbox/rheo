//! `rheo tool` — the simple verbs a person types, over the shared catalog.

#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-toolcmd-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("sub")).expect("scratch");
    fs::write(dir.join("notes.md"), "alpha\ndog Dogs hotdogs dogs dogs\n").expect("notes");
    fs::write(dir.join("sub/other.md"), "beta\n").expect("other");
    dir
}

fn run(args: &[&str]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("tool")
        .args(args)
        .output()
        .expect("tool");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
    )
}

#[test]
fn read_grep_and_glob_are_plain_verbs() {
    let dir = scratch("read");
    let root = dir.to_str().unwrap();

    let (code, stdout) = run(&["read", "notes.md", "--root", root]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("dog Dogs hotdogs dogs dogs"), "{stdout}");

    let (code, stdout) = run(&["grep", "beta", "--root", root]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("sub/other.md:1: beta"), "{stdout}");

    let (code, stdout) = run(&["glob", "**/*.md", "--root", root]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("notes.md"), "{stdout}");
    assert!(stdout.contains("sub/other.md"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn plan_and_fetch_are_readable() {
    let (code, stdout) = run(&["plan", "https://example.com/", "--query", "changes"]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("1. webfetch"), "{stdout}");
    assert!(stdout.contains("2. websearch"), "{stdout}");
    assert!(stdout.contains("primary"), "{stdout}");

    let (code, stdout) = run(&["fetch", "https://example.com/"]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("call: webfetch"), "{stdout}");
    assert!(stdout.contains("the agent executes this tool"), "{stdout}");
}

#[test]
fn replace_is_preview_first_and_download_writes() {
    let dir = scratch("write");
    let root = dir.to_str().unwrap();

    let (code, stdout) = run(&[
        "replace", "dogs", "cats", "--in", "notes.md", "--root", root,
    ]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("proposed:"), "{stdout}");
    assert!(
        std::fs::read_to_string(dir.join("notes.md"))
            .unwrap()
            .contains("dogs")
    );

    let (code, stdout) = run(&[
        "replace", "dogs", "cats", "--in", "notes.md", "--root", root, "--write",
    ]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("patched:"), "{stdout}");
    assert!(
        std::fs::read_to_string(dir.join("notes.md"))
            .unwrap()
            .contains("cats cats")
    );

    let (code, stdout) = run(&[
        "download",
        "https://example.com/a.html",
        "--to",
        "a.html",
        "--content=<h1>hi</h1>",
        "--root",
        root,
    ]);
    assert_eq!(code, 0, "{stdout}");
    assert!(stdout.contains("written: a.html"), "{stdout}");
    assert_eq!(
        std::fs::read_to_string(dir.join("a.html")).unwrap(),
        "<h1>hi</h1>"
    );
    let _ = fs::remove_dir_all(Path::new(&dir));
}

#[test]
fn an_unknown_verb_refuses() {
    let (code, stdout) = run(&["ghost"]);
    assert_eq!(code, 3, "{stdout}");
}

#[test]
fn read_and_grep_return_content_with_structural_insight() {
    let dir = scratch("insight");
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"insight_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(
        dir.join("src/lib.rs"),
        "/// Returns the sum of values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\npub fn twice(values: &[i64]) -> i64 {\n    total(values) * 2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sums() { assert_eq!(super::total(&[1, 2]), 3); }\n}\n",
    )
    .expect("lib");
    let root = dir.to_str().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args([
            "read",
            "src/lib.rs",
            "--function",
            "total",
            "--root",
            root,
            "--json",
        ])
        .output()
        .expect("read json");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(value["kind"], "code", "{value}");
    assert!(
        value["content"].as_str().unwrap().contains("pub fn total"),
        "{value}"
    );
    assert!(
        !value["content"].as_str().unwrap().contains("pub fn twice"),
        "{value}"
    );
    assert!(value["function_hashes"]["total"].is_string(), "{value}");
    assert!(
        value["insights"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["kind"] == "coverage"),
        "{value}"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["read", "src/lib.rs", "--function", "total", "--root", root])
        .output()
        .expect("read text");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("pub fn total"), "{text}");
    assert!(text.contains("rheo insight: src/lib.rs"), "{text}");
    assert!(text.contains("next: review"), "{text}");

    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["grep", "total", "--root", root, "--json"])
        .output()
        .expect("grep json");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("json");
    let files = value["files"].as_array().expect("files");
    let source = files
        .iter()
        .find(|file| file["path"] == "src/lib.rs")
        .expect("lib");
    assert!(
        source["matches"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["symbol"]["name"] == "total" || row["symbol"]["name"] == "twice"),
        "{value}"
    );
    assert!(
        value["next"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["tool"] == "read"),
        "{value}"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["grep", "tot", "--root", root, "--ignore-case"])
        .output()
        .expect("grep text");
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains(":: in total"), "{text}");
    assert!(!text.contains("rheo grep insight"), "{text}");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "check src/lib.rs:tests::sums", "--root", root])
        .output()
        .expect("check test symbol");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}{stderr}");
    assert!(combined.contains("`tests::sums`"), "{combined}");
    let _ = fs::remove_dir_all(&dir);
}
