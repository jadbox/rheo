//! V23 user-testing regressions for MCP change/optimize/review behavior.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn git_crate(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-v23-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::create_dir_all(dir.join("docs")).expect("docs");
    std::fs::create_dir_all(dir.join("scripts")).expect("scripts");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"v23_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    std::fs::write(
        dir.join("src/lib.rs"),
        "/// Returns the sum of values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\npub fn duplicate_total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n",
    )
    .expect("lib");
    std::fs::write(
        dir.join("docs/guide.md"),
        "# Guide\n\n## Setup\n\nThe cache is bounded by configuration.\n",
    )
    .expect("guide");
    std::fs::write(
        dir.join("docs/settings.json"),
        "{\n  \"cache\": true,\n  \"retries\": 3\n}\n",
    )
    .expect("settings");
    std::fs::write(
        dir.join("scripts/deploy.sh"),
        "#!/usr/bin/env bash\nset -euo pipefail\necho \"deploying demo\"\n",
    )
    .expect("script");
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

fn call_mcp(root: &Path, requests: Vec<(&str, Value)>) -> HashMap<u64, Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for (index, (name, arguments)) in requests.into_iter().enumerate() {
        let id = index as u64 + 1;
        let mut arguments = arguments;
        arguments["root"] = json!(root.display().to_string());
        let request = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments},
        });
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str::<Value>(line).expect("json response"))
        .map(|response| {
            (
                response["id"].as_u64().expect("id"),
                response["result"].clone(),
            )
        })
        .collect()
}

fn text(result: &Value) -> String {
    result["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[test]
fn v23_mcp_fixes_escape_preview_and_structured_root() {
    let dir = git_crate("mcp");
    let outside = dir
        .parent()
        .unwrap()
        .join(format!("rheo-v23-outside-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&outside);
    let requests = vec![
        (
            "change",
            json!({
                "path": outside.to_string_lossy(),
                "content": "escaped\n",
                "write": true
            }),
        ),
        (
            "change",
            json!({
                "path": "scripts/deploy.sh",
                "old_string": "echo \"deploying demo\"",
                "new_string": "echo \"deploying demo v2\"",
                "write": false
            }),
        ),
        (
            "change",
            json!({
                "path": "docs/settings.json",
                "old_string": "\"retries\": 3",
                "new_string": "\"retries\": 5",
                "write": true
            }),
        ),
        (
            "optimize",
            json!({
                "target": "src/lib.rs",
                "write": false
            }),
        ),
        (
            "review",
            json!({
                "path": "src/lib.rs",
                "mode": "check"
            }),
        ),
        (
            "review",
            json!({
                "path": "docs/guide.md",
                "mode": "explain"
            }),
        ),
        (
            "ask",
            json!({
                "question": "read src/lib.rs"
            }),
        ),
    ];
    let responses = call_mcp(&dir, requests);
    let escape = &responses[&1];
    assert_eq!(escape["isError"], true, "{escape}");
    assert!(
        text(escape).contains("path_escape") || text(escape).contains("escapes workspace root"),
        "{}",
        text(escape)
    );
    assert!(
        !outside.exists(),
        "a refused edit must not write outside root"
    );

    let preview = &responses[&2];
    assert_eq!(preview["isError"], false, "{preview}");
    let preview_text = text(preview);
    assert!(
        preview_text.contains("--- a/scripts/deploy.sh"),
        "{preview_text}"
    );
    assert!(
        preview_text.contains("+echo \"deploying demo v2\""),
        "{preview_text}"
    );
    assert!(preview_text.contains("+1/-1"), "{preview_text}");

    let structured = &responses[&3];
    assert_eq!(structured["isError"], false, "{structured}");
    assert!(
        std::fs::read_to_string(dir.join("docs/settings.json"))
            .unwrap()
            .contains("\"retries\": 5")
    );
    let receipt = structured["structuredContent"]["report"]["receipt"]["plan_receipt"]
        .as_str()
        .expect("plan receipt");
    assert!(
        receipt.starts_with(&dir.join(".rheo").display().to_string()),
        "{receipt}"
    );
    assert!(
        !dir.join("docs/.rheo").exists(),
        "backup stays at workspace root"
    );

    let optimize = &responses[&4];
    assert_eq!(optimize["isError"], false, "{optimize}");
    let optimize_text = text(optimize);
    assert!(
        optimize_text.contains("proposed") && !optimize_text.contains("missing_knowledge"),
        "{optimize_text}"
    );

    let review = &responses[&5];
    assert_eq!(review["isError"], false, "{review}");
    let review_text = text(review);
    assert!(
        review_text.contains("exact") && !review_text.contains("exists:"),
        "{review_text}"
    );
    let prose_review = &responses[&6];
    assert_eq!(prose_review["isError"], false, "{prose_review}");
    let prose_text = text(prose_review);
    assert!(
        prose_text.contains("prose") && !prose_text.contains("no attested event kind"),
        "{prose_text}"
    );
    let ask_read = &responses[&7];
    assert_eq!(ask_read["isError"], false, "{ask_read}");
    let ask_read_text = text(ask_read);
    assert!(
        ask_read_text.contains("pub fn total") && !ask_read_text.contains("code focus:"),
        "{ask_read_text}"
    );
    let _ = std::fs::remove_file(&outside);
    let _ = std::fs::remove_dir_all(&dir);
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .expect("free port")
        .local_addr()
        .expect("addr")
        .port()
}

fn http(bind: &str, method: &str, path: &str, body: Option<&str>) -> (u16, String) {
    let mut stream = TcpStream::connect(bind).expect("connect");
    let payload = body.unwrap_or("");
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {bind}\r\nConnection: close\r\n");
    if body.is_some() {
        request.push_str("Content-Type: application/json\r\n");
        request.push_str(&format!("Content-Length: {}\r\n", payload.len()));
    }
    request.push_str("\r\n");
    request.push_str(payload);
    stream.write_all(request.as_bytes()).expect("write");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("read");
    let status = response
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    let body = response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .unwrap_or_default();
    (status, body)
}

struct ServiceGuard {
    bind: String,
    state: PathBuf,
}

impl Drop for ServiceGuard {
    fn drop(&mut self) {
        let _ = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .args(["serve", "stop", "--bind", &self.bind, "--state-dir"])
            .arg(&self.state)
            .output();
        let _ = std::fs::remove_dir_all(&self.state);
    }
}

#[test]
fn v24_service_mcp_executes_shared_operations_in_process() {
    let dir = git_crate("service-mcp");
    let bind = format!("127.0.0.1:{}", free_port());
    let state = std::env::temp_dir().join(format!("rheo-v24-service-state-{}", std::process::id()));
    let log = state.join("serve.log");
    std::fs::create_dir_all(&state).expect("state");
    let started = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_LIBRARY_DIR", state.join("library"))
        .args(["serve", "start", "--bind", &bind, "--root"])
        .arg(&dir)
        .arg("--state-dir")
        .arg(&state)
        .arg("--log")
        .arg(&log)
        .args(["--no-library"])
        .stdin(Stdio::null())
        .output()
        .expect("serve start");
    assert!(
        started.status.success(),
        "serve start: {}{}",
        String::from_utf8_lossy(&started.stdout),
        String::from_utf8_lossy(&started.stderr)
    );
    let _guard = ServiceGuard {
        bind: bind.clone(),
        state: state.clone(),
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut healthy = false;
    while Instant::now() < deadline {
        if let Ok(mut stream) = TcpStream::connect(&bind) {
            let request =
                format!("GET /health HTTP/1.1\r\nHost: {bind}\r\nConnection: close\r\n\r\n");
            if stream.write_all(request.as_bytes()).is_ok() {
                let mut response = String::new();
                if stream.read_to_string(&mut response).is_ok()
                    && response.starts_with("HTTP/1.1 200")
                {
                    healthy = true;
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(healthy, "service did not become healthy at {bind}");

    let mcp = |method: &str, params: Value| -> Value {
        let payload = json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
        let (status, body) = http(&bind, "POST", "/mcp", Some(&payload.to_string()));
        assert_eq!(status, 200, "{body}");
        let reply: Value = serde_json::from_str(&body).expect("jsonrpc");
        assert!(reply.get("error").is_none(), "{reply}");
        reply["result"].clone()
    };
    let call = |name: &str, arguments: Value| -> Value {
        let result = mcp("tools/call", json!({"name": name, "arguments": arguments}));
        assert_eq!(result["isError"], false, "{name}: {result}");
        result
    };

    let list = mcp("tools/list", json!({}));
    let names: Vec<&str> = list["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for expected in [
        "rheo_read",
        "rheo_grep",
        "rheo_ask",
        "rheo_agent_task",
        "rheo_review",
        "rheo_change",
        "rheo_write",
        "rheo_optimize",
        "rheo_generate_code",
        "rheo_gate",
        "rheo_undo",
        "rheo_inspect_image",
        "rheo_inspect_video",
        "rheo-help",
    ] {
        assert!(names.contains(&expected), "missing {expected}: {names:?}");
    }
    for legacy in [
        "rheo_query",
        "rheo_check",
        "rheo_contract_check",
        "rheo_add_function",
        "rheo_modify_function",
        "rheo_build",
        "rheo_plan",
        "rheo_join",
        "rheo_connect",
        "rheo_list_resources",
        "rheo_read_resource",
    ] {
        assert!(!names.contains(&legacy), "legacy tool advertised: {legacy}");
    }
    assert_eq!(names.iter().filter(|name| **name == "rheo_read").count(), 1);
    let read_tool = list["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|tool| tool["name"] == "rheo_read")
        .expect("rheo_read tool");
    assert!(
        read_tool["inputSchema"]["properties"].get("root").is_none(),
        "service must not advertise an overridable root: {read_tool}"
    );

    let read = call(
        "rheo_read",
        json!({"path": "src/lib.rs", "function": "total"}),
    );
    assert!(
        read["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.contains("pub fn total")),
        "{read}"
    );
    let ask = call("rheo_ask", json!({"question": "search cache"}));
    assert!(
        ask["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.contains("purpose:")),
        "{ask}"
    );
    let review = call(
        "rheo_review",
        json!({"path": "src/lib.rs", "mode": "check"}),
    );
    assert!(
        review["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.contains("exact")),
        "{review}"
    );
    let change = call(
        "rheo_change",
        json!({
            "path": "docs/guide.md",
            "old_string": "bounded",
            "new_string": "limited"
        }),
    );
    assert_eq!(change["structuredContent"]["status"], "preview", "{change}");
    assert!(
        std::fs::read_to_string(dir.join("docs/guide.md"))
            .unwrap()
            .contains("bounded"),
        "a preview must not write"
    );
    let outside = std::env::temp_dir().join(format!("rheo-v24-outside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&outside);
    std::fs::create_dir_all(&outside).expect("outside root");
    std::fs::write(outside.join("secret.txt"), "OUTSIDE_SECRET\n").expect("secret");
    let outside_root = outside.to_str().expect("outside utf8");
    let forged_read = mcp(
        "tools/call",
        json!({"name":"rheo_read","arguments":{"root":outside_root,"path":"secret.txt"}}),
    );
    assert_eq!(forged_read["isError"], true, "{forged_read}");
    assert!(
        !forged_read.to_string().contains("OUTSIDE_SECRET"),
        "{forged_read}"
    );
    let outside_secret = outside.join("secret.txt");
    let mcp_raw = |method: &str, params: Value| -> Value {
        let payload = json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
        let (status, body) = http(&bind, "POST", "/mcp", Some(&payload.to_string()));
        assert_eq!(status, 200, "{body}");
        serde_json::from_str(&body).expect("jsonrpc")
    };
    let abs_read = mcp_raw(
        "tools/call",
        json!({"name":"rheo_read","arguments":{"path":outside_secret}}),
    );
    assert_eq!(abs_read["error"]["code"], -32001, "{abs_read}");
    assert!(
        !abs_read.to_string().contains("OUTSIDE_SECRET"),
        "{abs_read}"
    );
    let abs_grep = mcp_raw(
        "tools/call",
        json!({"name":"rheo_grep","arguments":{"pattern":"OUTSIDE_SECRET","path":outside}}),
    );
    assert_eq!(abs_grep["error"]["code"], -32001, "{abs_grep}");
    assert!(
        !abs_grep.to_string().contains("OUTSIDE_SECRET"),
        "{abs_grep}"
    );
    let forged_change = mcp(
        "tools/call",
        json!({"name":"rheo_change","arguments":{
            "root": outside_root,
            "path": "secret.txt",
            "content": "REPLACED\n",
            "write": true
        }}),
    );
    assert_eq!(
        std::fs::read_to_string(outside.join("secret.txt")).unwrap(),
        "OUTSIDE_SECRET\n",
        "{forged_change}"
    );
    let _ = std::fs::remove_file(dir.join("secret.txt"));
    let _ = std::fs::remove_dir_all(&outside);
    let _ = std::fs::remove_dir_all(&dir);
}
