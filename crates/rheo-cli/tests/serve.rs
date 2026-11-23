//! Local OpenAI/MCP service: start, query, tools, resources, stop.

use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo-llm")
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("free port");
    listener.local_addr().expect("addr").port()
}

struct Service {
    bind: String,
    state: PathBuf,
}

impl Service {
    fn start(name: &str) -> Self {
        let dir = root()
            .join("tmpagent")
            .join(format!("serve-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).expect("state dir");
        fs::write(
            dir.join("sign.rhl"),
            "sort agent.\nsort document.\npred sign(agent, document).\n\
             fact @src(\"a\") sign(bob, treaty).\n",
        )
        .expect("program");
        fs::write(dir.join("notes.txt"), "hello resource\n").expect("notes");
        let port = free_port();
        let bind = format!("127.0.0.1:{port}");
        let service = Self {
            bind: bind.clone(),
            state: dir.join("state"),
        };
        let output = Command::new(binary())
            .args(["serve", "start", "--bind", &bind, "--root"])
            .arg(&dir)
            .arg("--state-dir")
            .arg(&service.state)
            .arg("--log")
            .arg(dir.join("serve.log"))
            .stdin(Stdio::null())
            .output()
            .expect("serve start");
        assert!(
            output.status.success(),
            "start failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        service
    }

    fn stop(&self) {
        let _ = Command::new(binary())
            .args(["serve", "stop", "--bind", &self.bind, "--state-dir"])
            .arg(&self.state)
            .status();
    }

    fn request(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let mut stream = TcpStream::connect(&self.bind).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        let body = body.map(|body| serde_json::to_vec(&body).expect("body"));
        let mut request = format!(
            "{method} {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n",
            self.bind
        );
        if let Some(body) = &body {
            request.push_str("Content-Type: application/json\r\n");
            request.push_str(&format!("Content-Length: {}\r\n", body.len()));
        }
        request.push_str("\r\n");
        stream.write_all(request.as_bytes()).expect("write headers");
        if let Some(body) = &body {
            stream.write_all(body).expect("write body");
        }
        let mut response = Vec::new();
        stream.read_to_end(&mut response).expect("read response");
        let text = String::from_utf8_lossy(&response);
        let (head, body) = text.split_once("\r\n\r\n").expect("http response");
        let status = head
            .split_whitespace()
            .nth(1)
            .and_then(|status| status.parse().ok())
            .expect("status");
        let value = if body.trim().is_empty() {
            Value::Null
        } else {
            serde_json::from_str(body).expect("json response")
        };
        (status, value)
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.stop();
        if let Some(parent) = self.state.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }
}

fn wait_for_health(service: &Service) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Ok((200, _)) = std::panic::catch_unwind(|| service.request("GET", "/health", None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("service did not become healthy");
}

#[test]
fn openai_chat_and_mcp_tools_and_resources() {
    let service = Service::start("api");
    wait_for_health(&service);

    let (status, models) = service.request("GET", "/v1/models", None);
    assert_eq!(status, 200);
    assert_eq!(models["data"][0]["id"], "rheo-llm");

    let chat = json!({
        "model": "rheo-llm",
        "messages": [{
            "role": "user",
            "content": "{\"program_path\":\"sign.rhl\",\"query\":\"sign(bob,treaty)\"}"
        }]
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(chat));
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    let content: Value = serde_json::from_str(content).expect("answer json");
    assert_eq!(content["status"], "proven");
    assert_eq!(content["tier"], "observed");

    let tool_chat = json!({
        "model": "rheo-llm",
        "messages": [{
            "role": "user",
            "content": "{\"program_path\":\"sign.rhl\",\"query\":\"sign(bob,treaty)\"}"
        }],
        "tools": [{"type":"function","function":{"name":"rheo_query","parameters":{}}}],
        "tool_choice": "auto"
    });
    let (status, tool) = service.request("POST", "/v1/chat/completions", Some(tool_chat));
    assert_eq!(status, 200);
    assert_eq!(tool["choices"][0]["finish_reason"], "tool_calls");
    assert_eq!(
        tool["choices"][0]["message"]["tool_calls"][0]["function"]["name"],
        "rheo_query"
    );

    let (status, tools) = service.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})),
    );
    assert_eq!(status, 200);
    let names: Vec<_> = tools["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_string())
        .collect();
    assert!(names.contains(&"rheo_query".to_string()));
    assert!(names.contains(&"rheo_list_resources".to_string()));

    let (status, resources) = service.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":2,"method":"resources/list"})),
    );
    assert_eq!(status, 200);
    let resources = resources["result"]["resources"]
        .as_array()
        .expect("resources");
    assert!(
        resources
            .iter()
            .any(|resource| resource["name"] == "sign.rhl")
    );
    assert!(
        resources
            .iter()
            .any(|resource| resource["name"] == "notes.txt")
    );

    let (status, read) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":3,"method":"resources/read",
            "params":{"uri":"rheo:///notes.txt"}
        })),
    );
    assert_eq!(status, 200);
    assert_eq!(read["result"]["contents"][0]["text"], "hello resource\n");

    let (status, call) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":4,"method":"tools/call",
            "params":{"name":"rheo_query","arguments":{
                "program_path":"sign.rhl","query":"sign(bob,treaty)"
            }}
        })),
    );
    assert_eq!(status, 200);
    assert_eq!(call["result"]["isError"], false);
    let text = call["result"]["content"][0]["text"].as_str().expect("text");
    let text: Value = serde_json::from_str(text).expect("tool answer");
    assert_eq!(text["status"], "proven");
}

#[test]
fn serve_start_status_stop() {
    let service = Service::start("lifecycle");
    wait_for_health(&service);
    let status = Command::new(binary())
        .args(["serve", "status", "--bind", &service.bind, "--state-dir"])
        .arg(&service.state)
        .status()
        .expect("status");
    assert!(status.success());
    service.stop();
    let status = Command::new(binary())
        .args(["serve", "status", "--bind", &service.bind, "--state-dir"])
        .arg(&service.state)
        .status()
        .expect("status after stop");
    assert!(!status.success());
}
