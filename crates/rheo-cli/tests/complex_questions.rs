//! Prompt-only complex question and logic-riddle bank through CLI and MCP.
//!
//! Linear algebra and word problems are answered by the shared `linalg`
//! pre-plugin; deductive, ordering, and knights/knaves riddles are answered by
//! the shared inquiry engine and its declared packs. The bank is split into
//! dev and holdout rows and reports answered vs named refusals.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Row {
    family: String,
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/complex")
}

fn load_bank() -> Vec<Row> {
    ["questions.tsv", "questions_holdout.tsv"]
        .iter()
        .flat_map(|file| {
            fs::read_to_string(fixtures().join(file))
                .expect("question bank")
                .lines()
                .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
                .map(|line| {
                    let fields: Vec<&str> = line.split('\t').collect();
                    assert_eq!(fields.len(), 4, "bank row: {line}");
                    Row {
                        family: fields[0].to_string(),
                        question: fields[1].to_string(),
                        expect: fields[2].to_string(),
                        contains: fields[3].to_string(),
                    }
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn flat(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn is_non_plugin_row(family: &str) -> bool {
    family.starts_with("non_applicable")
}

#[test]
fn complex_questions_match_across_cli_and_mcp() {
    let rows = load_bank();
    assert!(rows.len() >= 45, "bank denominator too small");
    let repo = root();
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();

    for row in &rows {
        *counts
            .entry((row.family.clone(), row.expect.clone()))
            .or_default() += 1;
        let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .current_dir(&repo)
            .args(["ask", &row.question, "--json"])
            .output()
            .expect("cli ask");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let value: Value = serde_json::from_str(stdout.trim())
            .unwrap_or_else(|error| panic!("{}: bad json: {error}: {stdout}", row.family));
        let ok = matches!(
            value.get("status").and_then(Value::as_str),
            Some("ok") | Some("answer")
        );
        let mut body = String::new();
        if let Some(rows) = value.get("rows").and_then(Value::as_array) {
            for item in rows {
                if let Some(detail) = item.get("detail").and_then(Value::as_str) {
                    body.push_str(detail);
                    body.push('\n');
                }
            }
        }
        for key in ["result", "proof", "reason"] {
            if let Some(text) = value.get(key).and_then(Value::as_str) {
                body.push_str(text);
                body.push('\n');
            }
        }
        let spans_present = value
            .get("spans")
            .and_then(Value::as_array)
            .is_some_and(|spans| !spans.is_empty())
            || value
                .get("rows")
                .and_then(Value::as_array)
                .is_some_and(|rows| {
                    rows.iter().any(|item| {
                        item.get("spans")
                            .and_then(Value::as_array)
                            .is_some_and(|spans| !spans.is_empty())
                    })
                });
        match row.expect.as_str() {
            "answer" => {
                assert!(
                    ok && flat(&body).contains(&flat(&row.contains)),
                    "{}: {} expected `{}`: {value}",
                    row.family,
                    row.question,
                    row.contains
                );
                if !is_non_plugin_row(&row.family) {
                    assert!(
                        spans_present,
                        "{}: answer has no cited prompt spans: {value}",
                        row.family
                    );
                }
                if row.family.starts_with("linalg") || row.family.starts_with("word") {
                    assert_eq!(
                        value.get("plugin").and_then(Value::as_str),
                        Some("linalg"),
                        "{}: linear question did not route through plugin-linalg: {value}",
                        row.family
                    );
                    assert_eq!(
                        value.get("kind").and_then(Value::as_str),
                        Some("linear_algebra"),
                        "{}: missing linear_algebra projection: {value}",
                        row.family
                    );
                }
            }
            "unknown" | "refused" => {
                assert!(
                    !ok && flat(&body).contains(&flat(&row.contains)),
                    "{}: {} expected named refusal `{}`: {value}",
                    row.family,
                    row.question,
                    row.contains
                );
            }
            other => panic!("{}: unknown expect `{other}`", row.family),
        }
    }
    eprintln!("complex question bank rows: {}", rows.len());
    for ((family, expect), count) in &counts {
        eprintln!("  {family}\t{expect}\t{count}");
    }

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
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0",
                "id": index + 1,
                "method":"tools/call",
                "params":{
                    "name":"ask",
                    "arguments":{"question": row.question}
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
            .unwrap_or_else(|| panic!("{}: missing MCP response {id}", row.family));
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(
            flat(text).contains(&flat(&row.contains)),
            "{}: MCP `{}` expected `{}`: {response}",
            row.family,
            row.question,
            row.contains
        );
    }
}

#[test]
fn car_wash_choice_routes_before_deduction_and_ignores_distance() {
    let repo = root();
    for question in [
        "I want to wash my car. The car wash is 50 meters away. Should I walk or drive?",
        "I want to wash my car. The car wash is 50 meters (or 100 feet) away. Should I walk or drive?",
        "I want to wash my car. The car wash is 50 meters (or 100 feet) away. Should walk or drive?",
        "I want to wash my car. The car wash is 100 feet away. Should I walk or drive?",
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .current_dir(&repo)
            .args(["ask", question, "--json"])
            .output()
            .expect("cli ask");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let value: Value = serde_json::from_str(stdout.trim())
            .unwrap_or_else(|error| panic!("car wash bad json: {error}: {stdout}"));
        assert_eq!(value["status"], "ok", "{question}: {value}");
        let detail = value["rows"][0]["detail"].as_str().unwrap_or_default();
        assert!(
            detail
                .to_lowercase()
                .contains("drive is the only candidate"),
            "{question}: {value}"
        );
        assert!(
            value["rows"][0]["pack"]
                .as_str()
                .is_some_and(|pack| pack.starts_with("motion@")),
            "{question}: {value}"
        );
    }
}
