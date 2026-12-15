//! CLI and MCP call one operation registry; previews share plan hashes and
//! MCP results carry structured content.

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn pacman_document() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .join("crates/rheo-code/tests/fixtures/pacman.md")
}

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rheo-operations-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("root");
    root
}

#[test]
fn cli_and_mcp_generate_preview_share_the_plan_hash_and_structured_content() {
    let root = scratch("parity");
    let document = pacman_document();
    let cli = Command::new(binary())
        .args([
            "generate",
            document.to_str().unwrap(),
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("cli preview");
    let cli_value: Value =
        serde_json::from_str(String::from_utf8_lossy(&cli.stdout).trim()).expect("cli json");
    assert!(cli.status.success(), "{cli_value}");

    let mut child = Command::new(binary())
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"generate_code",
                "arguments":{
                    "document":document.to_string_lossy(),
                    "root":root.to_string_lossy()
                }
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{
                "name":"rheo_generate_code",
                "arguments":{
                    "document":document.to_string_lossy(),
                    "root":root.to_string_lossy()
                }
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":4,
            "method":"tools/call",
            "params":{
                "name":"change",
                "arguments":{
                    "document":document.to_string_lossy(),
                    "root":root.to_string_lossy()
                }
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("mcp output");
    let responses: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let tools = responses
        .iter()
        .find(|response| response["id"] == 1)
        .expect("tools")["result"]["tools"]
        .as_array()
        .expect("tools array")
        .clone();
    assert!(tools.iter().any(|tool| tool["name"] == "undo"), "{tools:?}");
    assert!(
        tools.iter().any(|tool| tool["name"] == "generate_code"),
        "{tools:?}"
    );
    let call = responses
        .iter()
        .find(|response| response["id"] == 2)
        .expect("call");
    assert_eq!(call["result"]["isError"], false, "{call:?}");
    let text_value: Value = serde_json::from_str(
        call["result"]["content"][0]["text"]
            .as_str()
            .expect("text json"),
    )
    .expect("generated json");
    assert_eq!(text_value["status"], "preview", "{text_value}");
    assert_eq!(
        text_value["plan_hash"], cli_value["plan_hash"],
        "CLI and MCP previews must share one plan hash"
    );
    assert_eq!(
        call["result"]["structuredContent"]["status"], "preview",
        "{call:?}"
    );
    assert_eq!(
        call["result"]["structuredContent"]["plan_hash"], cli_value["plan_hash"],
        "{call:?}"
    );
    let alias = responses
        .iter()
        .find(|response| response["id"] == 3)
        .expect("alias");
    assert_eq!(alias["result"]["isError"], false, "{alias:?}");
    assert_eq!(
        alias["result"]["structuredContent"]["plan_hash"],
        cli_value["plan_hash"]
    );
    assert_eq!(fs::read_dir(&root).expect("root").count(), 0);
    let _ = fs::remove_dir_all(&root);
}
