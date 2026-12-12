//! `rheo-mcp` is a stdio MCP server over the shipped CLI. The tool names are
//! prefixed `rheo_`; a read-only report is the smoke test.

use serde_json::{Value, json};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn demo_fixture() -> PathBuf {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let dir = std::env::temp_dir().join(format!("rheo-mcp-demo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("demo dir");
    for file in ["Cargo.toml", "demo.json", "src/lib.rs"] {
        std::fs::copy(source.join(file), dir.join(file)).expect("copy fixture");
    }
    dir
}

#[test]
fn the_mcp_server_lists_and_calls_rheo_tools() {
    let root = rheo_host::test_support::temp_crate("rheo-mcp", &[]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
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
                "name":"rheo_ask",
                "arguments":{"question":"report .","root":root.to_string_lossy()}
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
    for name in ["rheo_ask", "rheo_heal", "rheo_write", "rheo_demo"] {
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

#[test]
fn rheo_write_refuses_a_contradicting_prose_claim() {
    let root = rheo_host::test_support::temp_crate("rheo-mcp-prose", &[]);
    let doc = root.join("doc.md");
    std::fs::write(&doc, "The door is open.\n").expect("doc");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let request = json!({
        "jsonrpc":"2.0",
        "id":1,
        "method":"tools/call",
        "params":{
            "name":"rheo_write",
            "arguments":{
                "file": doc.to_string_lossy(),
                "claim": "The door is not open."
            }
        }
    });
    writeln!(stdin, "{request}").expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .next()
        .expect("response");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    if text.contains("no WordNet found") {
        assert!(
            std::env::var_os("RHEO_REQUIRE_INPUTS").is_none(),
            "prose write: {text}"
        );
        return;
    }
    assert_eq!(response["result"]["isError"], true, "{response:?}");
    assert!(text.contains("refused"), "{text}");
    assert!(text.contains("doc:1:0"), "{text}");
    assert!(text.contains("doc:2:1"), "{text}");
    assert_eq!(
        std::fs::read_to_string(&doc).unwrap(),
        "The door is open.\n",
        "a refused claim writes nothing"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rheo_write_heals_a_code_goal_on_the_bundled_fixture() {
    let root = demo_fixture();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let request = json!({
        "jsonrpc":"2.0",
        "id":1,
        "method":"tools/call",
        "params":{
            "name":"rheo_write",
            "arguments":{
                "file":"src/lib.rs",
                "function":"total",
                "goal":"returns the sum of values",
                "root":root.to_string_lossy()
            }
        }
    });
    writeln!(stdin, "{request}").expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .next()
        .expect("response");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    assert_eq!(response["result"]["isError"], false, "{response:?}");
    assert!(text.contains("admitted"), "{text}");
    let healed = std::fs::read_to_string(root.join("src/lib.rs")).unwrap();
    assert!(healed.contains("values.iter().copied().sum()"), "{healed}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_transport_refuses_bad_input_and_a_notification_has_no_response() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for line in [
        r#"{"jsonrpc":"2.0","id":1,"method":"unknown"}"#,
        r#"not json"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"rheo_heal","arguments":{}}}"#,
    ] {
        writeln!(stdin, "{line}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    assert_eq!(
        responses.len(),
        3,
        "the notification must not answer: {responses:?}"
    );
    assert!(
        responses
            .iter()
            .any(|response| response["id"] == 1 && response["error"].is_object()),
        "{responses:?}"
    );
    assert!(
        responses
            .iter()
            .any(|response| response["id"].is_null() && response["error"].is_object()),
        "{responses:?}"
    );
    assert!(
        responses
            .iter()
            .any(|response| response["id"] == 2 && response["error"].is_object()),
        "{responses:?}"
    );
}

#[test]
fn a_hung_child_is_a_named_timeout() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("rheo-mcp-hang-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let script = dir.join("hang.sh");
    std::fs::write(&script, "#!/bin/sh\nexec sleep 60\n").expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_BIN", &script)
        .env("RHEO_MCP_TIMEOUT_SECS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let request = json!({
        "jsonrpc":"2.0",
        "id":1,
        "method":"tools/call",
        "params":{"name":"rheo_ask","arguments":{"question":"report ."}}
    });
    writeln!(stdin, "{request}").expect("write request");
    let started = std::time::Instant::now();
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let elapsed = started.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "the server returned: {elapsed:?}"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .next()
        .expect("response");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    assert_eq!(response["result"]["isError"], true, "{response:?}");
    assert!(text.contains("timeout"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_write_accepts_valid_json_and_refuses_a_malformed_document() {
    let dir = std::env::temp_dir().join(format!("rheo-mcp-json-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("config.json");
    std::fs::write(&file, "{\"a\":1}\n").expect("config");

    let call = |content: &str| -> (bool, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .args(["mcp", "serve"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rheo-mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        let request = json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_write",
                "arguments":{
                    "file":"config.json",
                    "content":content,
                    "root":dir.to_string_lossy()
                }
            }
        });
        writeln!(stdin, "{request}").expect("write request");
        drop(stdin);
        let output = child.wait_with_output().expect("rheo-mcp output");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let response: Value = stdout
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str(line).expect("json response"))
            .next()
            .expect("response");
        let is_error = response["result"]["isError"].as_bool().unwrap_or(false);
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        (is_error, text)
    };

    let (error, text) = call("{\"a\":2}");
    assert!(!error, "{text}");
    assert!(text.contains("written"), "{text}");
    let (error, text) = call("{\"a\":2,}");
    assert!(error, "{text}");
    assert!(text.contains("invalid JSON"), "{text}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"a\":2}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_argument_is_invalid_params_not_an_unknown_method() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{"name":"rheo_ask","arguments":{}}
        }),
        json!({"jsonrpc":"2.0","id":2,"method":"nope","params":{}}),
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
    let params = responses.iter().find(|r| r["id"] == 1).expect("params");
    assert_eq!(params["error"]["code"], -32602, "{params}");
    let method = responses.iter().find(|r| r["id"] == 2).expect("method");
    assert_eq!(method["error"]["code"], -32601, "{method}");
}

#[test]
fn rheo_write_refuses_an_ambiguous_or_empty_mode() {
    // One file, one mode. `content` + `claim` used to let content win
    // silently; an empty call used to fail with a code-shaped message.
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_write",
                "arguments":{"file":"/tmp/x.json","content":"{}","claim":"the cat is black."}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{"name":"rheo_write","arguments":{"file":"/tmp/x.json"}}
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
    for id in [1, 2] {
        let response = responses
            .iter()
            .find(|response| response["id"] == id)
            .expect("mode response");
        assert_eq!(response["error"]["code"], -32602, "{response}");
        assert!(
            response["error"]["message"]
                .as_str()
                .unwrap_or_default()
                .contains("exactly one"),
            "{response}"
        );
    }
}

#[test]
fn rheo_heal_advertises_and_accepts_a_patch() {
    // A patch is the read-only preview of one or more files; the schema must
    // name it, and the handler must route it to `receipt --diff`.
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{"name":"rheo_heal","arguments":{"diff":"not a patch"}}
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
    let tools = responses.iter().find(|r| r["id"] == 1).expect("tools");
    let heal = tools["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|tool| tool["name"] == "rheo_heal")
        .expect("rheo_heal");
    assert!(
        heal["inputSchema"]["properties"]["diff"]["type"] == "string",
        "{heal}"
    );
    let call = responses.iter().find(|r| r["id"] == 2).expect("call");
    assert_eq!(call["result"]["isError"], true, "{call}");
    let text = call["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("patch"), "{call}");
}

fn git_crate(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("crate src");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"mcp_content_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    std::fs::write(
        dir.join("src/lib.rs"),
        "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn count() {\n        assert_eq!(super::total(&[1, 2]), 2);\n    }\n}\n",
    )
    .expect("lib");
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .expect("git")
    };
    assert!(git(&["init", "-q"]).status.success());
    assert!(git(&["add", "."]).status.success());
    assert!(
        git(&[
            "-c",
            "user.email=fixture@example.com",
            "-c",
            "user.name=fixture",
            "commit",
            "-q",
            "-m",
            "base",
        ])
        .status
        .success()
    );
    dir
}

#[test]
fn rheo_heal_previews_a_whole_file_content_with_a_goal() {
    let dir = git_crate("content-preview");
    let file = dir.join("src/lib.rs");
    let content = "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sum() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n";
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_heal",
                "arguments":{
                    "file": file.to_string_lossy(),
                    "content": content,
                    "goal": "returns the sum of values"
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("function: total"), "{text}");
    assert!(text.contains("status: preview"), "{text}");
    assert!(text.contains("red-before: planned"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_write_accepts_a_patch() {
    let dir = git_crate("patch-write");
    let file = dir.join("src/lib.rs");
    let before = std::fs::read_to_string(&file).expect("before");
    let after = "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sum() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n";
    std::fs::write(&file, after).expect("after");
    let diff = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["diff"])
        .output()
        .expect("git diff");
    let patch = String::from_utf8_lossy(&diff.stdout).into_owned();
    std::fs::write(&file, &before).expect("restore");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_write",
                "arguments":{
                    "diff": patch,
                    "goal": "returns the sum of values",
                    "root": dir.to_string_lossy()
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("written"), "{text}");
    assert_eq!(std::fs::read_to_string(&file).expect("read"), after);
    let _ = std::fs::remove_dir_all(&dir);
}
