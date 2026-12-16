//! One natural-question bank through the CLI and MCP surfaces.

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Row {
    frame: String,
    document: String,
    question: String,
    expect: String,
    contains: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../rheo-read/tests/fixtures/natural")
}

fn load_bank() -> Vec<Row> {
    ["questions.tsv", "questions_holdout.tsv"]
        .iter()
        .flat_map(|file| {
            fs::read_to_string(fixtures().join(file))
                .expect("prompt bank")
                .lines()
                .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
                .map(|line| {
                    let fields: Vec<&str> = line.split('\t').collect();
                    assert_eq!(fields.len(), 5, "bank row: {line}");
                    Row {
                        frame: fields[0].to_string(),
                        document: fields[1].to_string(),
                        question: fields[2].to_string(),
                        expect: fields[3].to_string(),
                        contains: fields[4].to_string(),
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn document_path(alias: &str) -> PathBuf {
    match alias.strip_prefix("repo:") {
        Some(relative) => root().join(relative),
        None => fixtures().join(alias),
    }
}

fn flat(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[test]
fn natural_questions_match_across_cli_and_mcp() {
    let rows = load_bank();
    assert!(rows.len() >= 50);
    let repo = root();

    // CLI surface: one JSON envelope per row.
    for row in &rows {
        let doc = document_path(&row.document);
        let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .current_dir(&repo)
            .args([
                "ask",
                doc.to_str().expect("doc path"),
                &row.question,
                "--json",
            ])
            .output()
            .expect("cli ask");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let value: Value = serde_json::from_str(stdout.trim())
            .unwrap_or_else(|error| panic!("{}: bad json: {error}: {stdout}", row.frame));
        let body = value["rows"][0]["detail"]
            .as_str()
            .or(value["reason"].as_str())
            .unwrap_or("");
        let ok = value["status"] == "ok";
        match row.expect.as_str() {
            "answer" | "check" => assert!(
                ok && flat(body).contains(&flat(&row.contains)),
                "{}: {} `{}`: {value}",
                row.frame,
                row.question,
                row.contains
            ),
            "unknown" | "refused" => assert!(
                !ok && flat(body).contains(&flat(&row.contains)),
                "{}: {} expected refusal `{}`: {value}",
                row.frame,
                row.question,
                row.contains
            ),
            other => panic!("{}: unknown expect `{other}`", row.frame),
        }
    }

    // A cross-document contradiction question cites both fixture documents.
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(&repo)
        .args([
            "ask",
            "do @crates/rheo-read/tests/fixtures/natural/note.md and @crates/rheo-read/tests/fixtures/natural/contradiction.md contradict each other?",
            "--json",
        ])
        .output()
        .expect("cli scope ask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: Value = serde_json::from_str(stdout.trim()).expect("scope json");
    let detail = value["rows"][0]["detail"].as_str().unwrap_or("");
    assert!(value["status"] == "ok", "{value}");
    assert!(detail.contains("cross-document contradiction"), "{value}");
    assert!(detail.contains("note.md p1"), "{value}");
    assert!(detail.contains("contradiction.md p1"), "{value}");

    // The same contradiction through declared pack aliases (`hepatic`->`liver`).
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(&repo)
        .args([
            "ask",
            "do @crates/rheo-read/tests/fixtures/natural/note.md and @crates/rheo-read/tests/fixtures/natural/hepatic.md contradict each other?",
            "--json",
        ])
        .output()
        .expect("cli alias scope ask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: Value = serde_json::from_str(stdout.trim()).expect("alias scope json");
    let detail = value["rows"][0]["detail"].as_str().unwrap_or("");
    assert!(value["status"] == "ok", "{value}");
    assert!(detail.contains("cross-document contradiction"), "{value}");
    assert!(detail.contains("hepatic.md p1"), "{value}");

    // MCP surface: the same bank through one stdio server.
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(&repo)
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{}})
    )
    .expect("initialize");
    for (index, row) in rows.iter().enumerate() {
        let doc = document_path(&row.document);
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0",
                "id": index + 1,
                "method":"tools/call",
                "params":{
                    "name":"ask",
                    "arguments":{
                        "source": doc.to_string_lossy(),
                        "question": row.question
                    }
                }
            })
        )
        .expect("write call");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("mcp json"))
        .collect();
    for (index, row) in rows.iter().enumerate() {
        let id = index + 1;
        let response = responses
            .iter()
            .find(|response| response["id"] == id)
            .unwrap_or_else(|| panic!("{}: missing MCP response {id}", row.frame));
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        let ok = response["result"]["isError"] == false;
        match row.expect.as_str() {
            "answer" | "check" => assert!(
                ok && flat(text).contains(&flat(&row.contains)),
                "{}: MCP `{}`: {response}",
                row.frame,
                row.question
            ),
            "unknown" | "refused" => assert!(
                flat(text).contains(&flat(&row.contains)),
                "{}: MCP refusal `{}`: {response}",
                row.frame,
                row.question
            ),
            other => panic!("{}: unknown expect `{other}`", row.frame),
        }
    }
}
