//! `rheo-mcp` is a stdio MCP server over the shipped CLI. The tool names are
//! prefixed `rheo_`; a read-only report is the smoke test.

use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn the_mcp_server_lists_and_calls_rheo_tools() {
    let root = rheo_host::test_support::temp_crate("rheo-mcp", &[]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo-mcp"))
        .env("RHEO_BIN", env!("CARGO_BIN_EXE_rheo"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{
                "name":"rheo_report",
                "arguments":{"path":".","root":root.to_string_lossy()}
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let initialize = responses
        .iter()
        .find(|response| response["id"] == 1)
        .expect("initialize");
    assert_eq!(initialize["result"]["serverInfo"]["name"], "rheo");
    let tools = responses
        .iter()
        .find(|response| response["id"] == 2)
        .expect("tools")["result"]["tools"]
        .as_array()
        .expect("tools array")
        .clone();
    for name in [
        "rheo_report",
        "rheo_audit",
        "rheo_check",
        "rheo_heal_preview",
        "rheo_heal_write",
        "rheo_prose",
        "rheo_demo",
    ] {
        assert!(
            tools.iter().any(|tool| tool["name"] == name),
            "missing {name}: {tools:?}"
        );
    }
    let call = responses
        .iter()
        .find(|response| response["id"] == 3)
        .expect("call");
    assert_eq!(call["result"]["isError"], false, "{call:?}");
    let text = call["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    assert!(text.contains("bodies:"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}
