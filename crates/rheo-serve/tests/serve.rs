//! Local OpenAI/MCP service: start, query, tools, resources, stop.

use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo-serve")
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

/// Parallel tests can both reserve the same ephemeral port before either
/// server binds it. Hold this lock from allocation through a successful start;
/// once the server listens, the OS will not hand that port out again.
static START_LOCK: Mutex<()> = Mutex::new(());

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let value = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(TABLE[((value >> 18) & 63) as usize] as char);
        out.push(TABLE[((value >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((value >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(value & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

struct Service {
    bind: String,
    root: PathBuf,
    state: PathBuf,
    library: PathBuf,
}

impl Service {
    fn start(name: &str) -> Self {
        Self::start_args(name, &[])
    }

    fn start_args(name: &str, extra: &[&str]) -> Self {
        Self::start_args_env(name, extra, &[])
    }

    fn start_args_env(name: &str, extra: &[&str], env: &[(&str, &str)]) -> Self {
        Self::start_seeded(name, extra, env, &[])
    }

    /// Start with a persisted last attachment, as a later turn finds it after
    /// a restart: the client drops the file part but the service still holds
    /// the cached document.
    fn start_carrying(name: &str, documents: &[(&str, &str)]) -> Self {
        Self::start_seeded(name, &[], &[], documents)
    }

    fn start_seeded(
        name: &str,
        extra: &[&str],
        env: &[(&str, &str)],
        documents: &[(&str, &str)],
    ) -> Self {
        let _start = START_LOCK.lock().expect("serve start lock");
        let dir = root()
            .join("tmpagent")
            .join(format!("serve-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).expect("state dir");
        if !documents.is_empty() {
            let cache = dir.join("state").join("cache");
            fs::create_dir_all(&cache).expect("cache dir");
            let items: Vec<Value> = documents
                .iter()
                .map(|(name, text)| json!({"name": name, "text": text, "mime": "text/markdown"}))
                .collect();
            fs::write(cache.join("last-documents.json"), json!(items).to_string())
                .expect("last documents");
        }
        let library = root()
            .join("tmpagent")
            .join(format!("serve-library-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&library);
        fs::create_dir_all(&library).expect("library dir");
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
            root: dir.clone(),
            state: dir.join("state"),
            library: library.clone(),
        };
        let mut command = Command::new(binary());
        command.env("RHEO_LIBRARY_DIR", &service.library);
        for (key, value) in env {
            command.env(key, value);
        }
        let output = command
            .args(["start", "--bind", &bind, "--root"])
            .arg(&dir)
            .arg("--state-dir")
            .arg(&service.state)
            .arg("--log")
            .arg(dir.join("serve.log"))
            .args(extra)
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
            .args(["stop", "--bind", &self.bind, "--state-dir"])
            .arg(&self.state)
            .status();
    }

    fn request(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        self.request_timeout(method, path, body, Duration::from_secs(5))
    }

    fn request_timeout(
        &self,
        method: &str,
        path: &str,
        body: Option<Value>,
        timeout: Duration,
    ) -> (u16, Value) {
        let mut stream = TcpStream::connect(&self.bind).expect("connect");
        stream
            .set_read_timeout(Some(timeout))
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
            serde_json::from_str(body)
                .unwrap_or_else(|error| panic!("json response: {error}: {body:?}"))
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
        let _ = fs::remove_dir_all(&self.library);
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
    assert_eq!(models["data"][1]["id"], "rheo");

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
    assert!(names.contains(&"rheo_read".to_string()));
    assert!(names.contains(&"rheo_grep".to_string()));
    assert!(names.contains(&"rheo_list_resources".to_string()));
    assert!(names.contains(&"rheo-help".to_string()));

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

    let (status, help) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":5,"method":"tools/call",
            "params":{"name":"rheo-help","arguments":{}}
        })),
    );
    assert_eq!(status, 200);
    assert_eq!(help["result"]["isError"], false, "{help:?}");
    let help_text = help["result"]["content"][0]["text"].as_str().expect("help");
    assert!(help_text.starts_with("git "), "{help_text}");
    assert!(help_text.contains("# Rheo — the Language Derivation Engine (LDE)"));
    assert!(help_text.contains("read <path>"), "{help_text}");
    assert!(
        help_text.len() < 5000,
        "compact help too long: {}",
        help_text.len()
    );
    assert_eq!(
        help["result"]["structuredContent"]["text"].as_str(),
        Some(help_text),
        "{help:?}"
    );
    assert_eq!(
        help["result"]["structuredContent"]["full"], false,
        "{help:?}"
    );

    let (status, full) = service.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"rheo-help","arguments":{"full":true}}})),
    );
    assert_eq!(status, 200);
    let full_text = full["result"]["content"][0]["text"]
        .as_str()
        .expect("full help");
    assert!(full_text.contains("## Quick start"), "{full_text}");
    assert_eq!(
        full["result"]["structuredContent"]["text"].as_str(),
        Some(full_text),
        "{full:?}"
    );
    assert_eq!(
        full["result"]["structuredContent"]["full"], true,
        "{full:?}"
    );

    let (status, read) = service.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"rheo_read","arguments":{"path":"notes.txt"}}})),
    );
    assert_eq!(status, 200);
    let read_json: Value = serde_json::from_str(
        read["result"]["content"][0]["text"]
            .as_str()
            .expect("read text"),
    )
    .expect("read json");
    assert_eq!(read_json["status"], "ok", "{read_json}");
    assert!(
        matches!(read_json["kind"].as_str(), Some("prose" | "text")),
        "{read_json}"
    );
    assert!(
        read_json["content"]
            .as_str()
            .unwrap()
            .contains("hello resource")
    );

    let (status, grep) = service.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"rheo_grep","arguments":{"pattern":"hello"}}})),
    );
    assert_eq!(status, 200);
    let grep_json: Value = serde_json::from_str(
        grep["result"]["content"][0]["text"]
            .as_str()
            .expect("grep text"),
    )
    .expect("grep json");
    assert_eq!(grep_json["status"], "ok", "{grep_json}");
    assert!(
        grep_json["total_matches"].as_u64().unwrap_or(0) >= 1,
        "{grep_json}"
    );
}

#[test]
fn chat_writing_requests_return_cited_text_not_resource_json() {
    let model_dir = rheo_host::test_support::writing_model_dir("serve-writing-model");
    let model_dir_text = model_dir.to_string_lossy().to_string();
    let service = Service::start_args_env("writing", &[], &[("RHEO_MODEL_DIR", &model_dir_text)]);
    wait_for_health(&service);
    let markdown = base64(b"# Attached\n\nUnrelated reference notes.\n");
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo-llm",
            "messages": [{"role": "user", "content": [
                {"type": "input_file", "filename": "attached.md", "file_data": markdown},
                {"type": "text", "text": "what is Clifford math in 3 paragraphs"}
            ]}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(!content.trim_start().starts_with('{'), "{content}");
    assert!(
        content.contains("shape=paragraph · instances=3 · parse_ok=true"),
        "{content}"
    );
    assert!(
        content.find("## Sources").unwrap() < content.find("\n---\n").unwrap(),
        "{content}"
    );
    assert!(content.contains("## Sources"), "{content}");
    assert!(
        content.contains("blessed:clifford-algebra — pack 1"),
        "{content}"
    );
    assert!(!content.contains("\"status\":\"resources\""), "{content}");
    service.stop();
    let _ = fs::remove_dir_all(&model_dir);
}

#[test]
fn unresolved_shape_question_falls_back_to_the_library_reader() {
    let script = root()
        .join("tmpagent")
        .join(format!("fake-rheo-read-shape-{}", std::process::id()));
    let capture = root()
        .join("tmpagent")
        .join(format!("fake-rheo-read-shape-{}.args", std::process::id()));
    fs::create_dir_all(script.parent().expect("script parent")).expect("script dir");
    fs::write(
        &script,
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$RHEO_TEST_ARGS\"\nprintf 'kidney library answer\\n'\n",
    )
    .expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("executable");
    let lexicons = root().join("training/lexicons");
    let model_dir = rheo_host::test_support::writing_model_dir("serve-writing-library-fallback");
    let model_dir_text = model_dir.to_string_lossy().to_string();
    let service = Service::start_args_env(
        "writing-library-fallback",
        &[],
        &[
            ("RHEO_READ_BIN", script.to_str().expect("script path")),
            ("RHEO_LEXICONS", lexicons.to_str().expect("lexicons")),
            ("RHEO_MODEL_DIR", &model_dir_text),
            ("RHEO_TEST_ARGS", capture.to_str().expect("capture path")),
        ],
    );
    fs::write(
        service.library.join("kidney.md"),
        "The kidney filters blood.\n",
    )
    .expect("library kidney");
    wait_for_health(&service);

    let answer = chat_messages(
        &service,
        json!([]),
        json!([{"role": "user", "content": "What does a kidney do in 3 paragraphs?"}]),
    );
    let content = chat_text(&answer);
    assert!(content.contains("source: global library"), "{content}");
    assert!(content.contains("kidney library answer"), "{content}");
    assert!(!content.contains("unknown topic"), "{content}");
    let seen = fs::read_to_string(&capture).expect("reader args");
    assert!(
        seen.lines().any(|line| line == "What does a kidney do?"),
        "{seen}"
    );
    assert!(!seen.contains("in 3 paragraphs"), "{seen}");

    let explicit = chat_messages(
        &service,
        json!([]),
        json!([{"role": "user", "content": "Write 3 paragraphs about a kidney"}]),
    );
    let content = chat_text(&explicit);
    assert!(content.contains("unknown topic `a kidney`"), "{content}");

    let _ = fs::remove_file(&script);
    let _ = fs::remove_file(&capture);
}

#[test]
fn chat_json_receipts_report_the_verified_model_snapshot() {
    let fixture = rheo_host::test_support::writing_model_dir("serve-model-snapshot-fixture");
    let service = Service::start("model-snapshot");
    wait_for_health(&service);
    let models = service.root.join("models");
    fs::create_dir_all(&models).expect("models dir");
    for name in ["writing-guide.md", "domain-model.rheom"] {
        fs::copy(fixture.join(name), models.join(name)).expect("copy model");
    }
    let expected = rheo_host::form_model::snapshot_digest(Some(&models)).expect("snapshot");
    let request = |content: &str| {
        service.request(
            "POST",
            "/v1/chat/completions",
            Some(json!({
                "model": "rheo-llm",
                "response_format": {"type": "json_object"},
                "messages": [{"role": "user", "content": content}]
            })),
        )
    };
    let (status, answer) = request("What is 2 + 2?");
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["model_snapshot"], expected, "{answer}");
    let body: Value = serde_json::from_str(
        answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("content"),
    )
    .expect("json content");
    assert_eq!(body["model_snapshot"], expected, "{body}");

    let guide = models.join("writing-guide.md");
    let text = fs::read_to_string(&guide).expect("guide");
    fs::write(&guide, text.replace("paragraph_default", "paragraph_alt")).expect("edit guide");
    let changed = rheo_host::form_model::snapshot_digest(Some(&models)).expect("changed snapshot");
    assert_ne!(changed, expected);
    let (status, answer) = request("What is 2 + 2?");
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["model_snapshot"], changed, "{answer}");
    let body: Value = serde_json::from_str(
        answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("content"),
    )
    .expect("json content");
    assert_eq!(body["model_snapshot"], changed, "{body}");
    assert_ne!(answer["model_snapshot"], expected);

    service.stop();
    let _ = fs::remove_dir_all(&fixture);
}

#[test]
fn prompt_json_directive_returns_json_while_plain_prompt_returns_text() {
    let service = Service::start("prompt-json");
    wait_for_health(&service);
    let plain = chat_messages(
        &service,
        json!([]),
        json!([{"role":"user","content":"What is 2 + 2?"}]),
    );
    let plain_text = chat_text(&plain);
    assert!(!plain_text.trim_start().starts_with('{'), "{plain_text}");
    let json_turn = chat_messages(
        &service,
        json!([]),
        json!([{"role":"user","content":"What is 2 + 2? respond in json"}]),
    );
    let value: Value = serde_json::from_str(chat_text(&json_turn)).expect("json reply");
    assert!(value.is_object(), "{value}");
    service.stop();
}

#[test]
fn unrelated_question_with_historical_attachment_returns_text_not_json() {
    let service = Service::start("historical-attachment");
    wait_for_health(&service);
    let markdown = base64(b"# Notes\n\nOld attachment notes.\n");
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo-llm",
            "messages": [
                {"role": "user", "content": [
                    {"type": "input_file", "filename": "attached.md", "file_data": markdown},
                    {"type": "text", "text": "What is in attached.md?"}
                ]},
                {"role": "assistant", "content": "Uploaded documents are available as resources."},
                {"role": "user", "content": "What does a kidney do?"}
            ]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(!content.trim_start().starts_with('{'), "{content}");
    assert!(!content.contains("\"status\":\"resources\""), "{content}");
    assert!(
        !content.contains("Uploaded documents are available"),
        "{content}"
    );
    service.stop();
}

#[test]
fn uploaded_documents_are_resources_and_rhl_is_knowledge() {
    let service = Service::start("documents");
    wait_for_health(&service);

    let (_, resources) = service.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":11,"method":"resources/list"})),
    );
    assert!(
        resources["result"]["resources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|resource| resource["name"] == "notes.txt")
    );

    let markdown = base64(b"# Facts\nThe capital of France is Paris.\n");
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[{"role":"user","content":[
                {"type":"input_file","filename":"facts.md","file_data":markdown},
                {"type":"text","text":"What is in facts.md?"}
            ]}]
        })),
    );
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"].as_str().unwrap();
    assert!(!content.trim_start().starts_with('{'), "{content}");
    assert!(content.contains("uploads/facts.md"), "{content}");
    assert!(content.contains("rheo:///uploads/facts.md"), "{content}");

    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "response_format":{"type":"json_object"},
            "messages":[{"role":"user","content":[
                {"type":"input_file","filename":"facts.md","file_data":markdown},
                {"type":"text","text":"What is in facts.md?"}
            ]}]
        })),
    );
    assert_eq!(status, 200);
    let content: Value =
        serde_json::from_str(answer["choices"][0]["message"]["content"].as_str().unwrap()).unwrap();
    assert_eq!(content["status"], "resources", "{content}");
    assert!(
        content["documents"]
            .as_array()
            .unwrap()
            .iter()
            .any(|document| {
                document["name"]
                    .as_str()
                    .is_some_and(|name| name.starts_with("uploads/facts"))
            })
    );

    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[{"role":"user","content":"query sign(bob,treaty) in sign.rhl"}]
        })),
    );
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"].as_str().unwrap();
    assert!(!content.trim_start().starts_with('{'), "{content}");
    assert!(content.contains("proven"), "{content}");

    let (_, read) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":12,"method":"resources/read",
            "params":{"uri":"rheo:///uploads/facts.md"}
        })),
    );
    assert!(
        read["result"]["contents"][0]["text"]
            .as_str()
            .unwrap()
            .contains("capital of France")
    );
}

#[test]
fn attached_prose_content_questions_use_the_reader() {
    let service = Service::start("attached-prose-reader");
    wait_for_health(&service);
    let markdown =
        base64(b"# Guide\n\nThe gate requires a widget.\n\nThe gate forbids a gadget.\n");
    for (question, expected) in [
        ("What does the gate require?", "requires a widget"),
        ("What does the gate forbid?", "forbids a gadget"),
    ] {
        let (status, answer) = service.request(
            "POST",
            "/v1/chat/completions",
            Some(json!({
                "model":"rheo-llm",
                "messages":[{"role":"user","content":[
                    {"type":"input_file","filename":"guide.md","file_data":markdown},
                    {"type":"text","text":question}
                ]}]
            })),
        );
        assert_eq!(status, 200, "{answer}");
        let content = answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(content.contains(expected), "{content}");
        assert!(
            !content.contains("does not interpret attached prose"),
            "{content}"
        );
        assert!(content.contains("uploads/"), "{content}");
    }
    service.stop();
}

#[test]
fn unknown_fact_requests_research_when_a_research_tool_is_declared() {
    let service = Service::start("research");
    wait_for_health(&service);
    let root = service.state.parent().expect("service root");
    fs::write(
        root.join("facts.rhl"),
        "sort country.\nsort city.\npred country(country).\npred capital(country, city).\n\
         fact @src(\"a\") country(france).\n",
    )
    .expect("facts");
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[{"role":"user","content":
                "{\"program_path\":\"facts.rhl\",\"query\":\"capital(france,paris)\",\"research\":\"What is the capital of France?\"}"}],
            "tools":[{"type":"function","function":{"name":"perplexity_perplexity_ask","parameters":{}}}]
        })),
    );
    assert_eq!(status, 200);
    assert_eq!(answer["choices"][0]["finish_reason"], "tool_calls");
    let call = &answer["choices"][0]["message"]["tool_calls"][0]["function"];
    assert_eq!(call["name"], "perplexity_perplexity_ask");
    let arguments: Value = serde_json::from_str(call["arguments"].as_str().unwrap()).unwrap();
    assert_eq!(
        arguments["messages"][0]["content"],
        "What is the capital of France?"
    );
}

#[test]
fn human_question_can_use_a_declared_research_tool() {
    let service = Service::start("human-research");
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[{"role":"user","content":"What is the capital of France?"}],
            "tools":[{"type":"function","function":{"name":"perplexity_perplexity_ask","parameters":{}}}]
        })),
    );
    assert_eq!(status, 200);
    assert_eq!(answer["choices"][0]["finish_reason"], "tool_calls");
    let call = &answer["choices"][0]["message"]["tool_calls"][0]["function"];
    assert_eq!(call["name"], "perplexity_perplexity_ask");
    let arguments: Value = serde_json::from_str(call["arguments"].as_str().unwrap()).unwrap();
    assert_eq!(
        arguments["messages"][0]["content"],
        "What is the capital of France?"
    );
}

#[test]
fn build_tool_returns_a_composed_artifact() {
    let service = Service::start("build");
    wait_for_health(&service);
    let (status, build) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":40,"method":"tools/call",
            "params":{"name":"rheo_build","arguments":{
                "prompt":"make a rust function named list_html that returns a string that contains an html list with items cat, dog"
            }}
        })),
    );
    assert_eq!(status, 200);
    let text = build["result"]["content"][0]["text"].as_str().unwrap();
    let text: Value = serde_json::from_str(text).unwrap();
    assert_eq!(text["constructed"], true);
    let artifact = text["artifact"].as_str().unwrap();
    assert!(artifact.contains("fn list_html() -> String"), "{artifact}");
    assert!(artifact.contains("<li>cat</li>"), "{artifact}");
}

#[test]
fn build_tool_can_read_a_document_source() {
    let service = Service::start("build-source");
    wait_for_health(&service);
    let root = service.state.parent().expect("root");
    fs::write(
        root.join("doc.txt"),
        "=== page 1 ===\nChapter 1 First\nAlpha text.\n\u{c}=== page 2 ===\nChapter 2 Second\nBeta text.\n",
    )
    .expect("doc");
    let (status, build) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":41,"method":"tools/call",
            "params":{"name":"rheo_build","arguments":{
                "prompt":"produce a markdown file from pages 1-2 of doc.txt in notes.md"
            }}
        })),
    );
    assert_eq!(status, 200);
    let text = build["result"]["content"][0]["text"].as_str().unwrap();
    let text: Value = serde_json::from_str(text).unwrap();
    let artifact = text["artifact"].as_str().unwrap();
    assert!(artifact.contains("Alpha text"), "{artifact}");
    assert!(artifact.contains("Beta text"), "{artifact}");
    assert!(!artifact.contains("Gamma"), "{artifact}");
    assert_eq!(text["destination"], "notes.md");
}

#[test]
fn build_tool_binds_a_document_scope() {
    let service = Service::start("build-scope");
    wait_for_health(&service);
    let root = service.state.parent().expect("root");
    fs::write(
        root.join("doc.txt"),
        "=== page 1 ===\nChapter 1 First\nAlpha text.\n\u{c}=== page 2 ===\nChapter 2 Second\nBeta text.\n",
    )
    .expect("doc");
    let (status, build) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":42,"method":"tools/call",
            "params":{"name":"rheo_build","arguments":{
                "prompt":"turn the section titles into an html list",
                "document":"doc.txt"
            }}
        })),
    );
    assert_eq!(status, 200);
    let text = build["result"]["content"][0]["text"].as_str().unwrap();
    let text: Value = serde_json::from_str(text).unwrap();
    let artifact = text["artifact"].as_str().unwrap();
    assert!(artifact.contains("Chapter 1 First"), "{artifact}");
    assert!(artifact.contains("Chapter 2 Second"), "{artifact}");
    assert_eq!(text["source"], "doc.txt");
    assert_eq!(text["basis"], "scope");
}

#[test]
fn build_tool_refuses_an_unnamed_source_without_a_document() {
    let service = Service::start("build-scope-none");
    wait_for_health(&service);
    let (status, build) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":43,"method":"tools/call",
            "params":{"name":"rheo_build","arguments":{
                "prompt":"turn the section titles into an html list"
            }}
        })),
    );
    assert_eq!(status, 200);
    let error = build["error"]["message"].as_str().unwrap_or_default();
    assert!(error.contains("needs a source document"), "{build}");
}

#[test]
fn build_tool_explicit_source_wins_over_scope() {
    let service = Service::start("build-scope-explicit");
    wait_for_health(&service);
    let root = service.state.parent().expect("root");
    fs::write(
        root.join("doc.txt"),
        "=== page 1 ===\nChapter 1 First\nAlpha text.\n",
    )
    .expect("doc");
    fs::write(
        root.join("other.txt"),
        "=== page 1 ===\nChapter 9 Other\nOther text.\n",
    )
    .expect("other");
    let (status, build) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":44,"method":"tools/call",
            "params":{"name":"rheo_build","arguments":{
                "prompt":"make an html list from the section titles of doc.txt",
                "document":"other.txt"
            }}
        })),
    );
    assert_eq!(status, 200);
    let text = build["result"]["content"][0]["text"].as_str().unwrap();
    let text: Value = serde_json::from_str(text).unwrap();
    let artifact = text["artifact"].as_str().unwrap();
    assert!(artifact.contains("Chapter 1 First"), "{artifact}");
    assert!(!artifact.contains("Chapter 9 Other"), "{artifact}");
    assert_eq!(text["source"], "doc.txt");
    assert_eq!(text["basis"], "explicit");
}

#[test]
fn command_help_is_available_as_a_tool() {
    let service = Service::start("help");
    wait_for_health(&service);
    let (status, help) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":40,"method":"tools/call",
            "params":{"name":"rheo_help","arguments":{"command":"ls","modifier":"sorted by size"}}
        })),
    );
    assert_eq!(status, 200);
    let text = help["result"]["content"][0]["text"].as_str().unwrap();
    let text: Value = serde_json::from_str(text).unwrap();
    assert!(text["source"].as_str().unwrap().contains("ls"));
    assert!(!text["matches"].as_array().unwrap().is_empty());

    let (status, call) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[{"role":"user","content":"help ls sorted by size"}],
            "tools":[{"type":"function","function":{"name":"rheo_help","parameters":{}}}]
        })),
    );
    assert_eq!(status, 200);
    assert_eq!(call["choices"][0]["finish_reason"], "tool_calls");
    assert_eq!(
        call["choices"][0]["message"]["tool_calls"][0]["function"]["name"],
        "rheo_help"
    );
}

#[test]
fn bash_plan_is_returned_without_mutating_the_host() {
    let service = Service::start("plan");
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[{"role":"user","content":"create a folder called planned_demo"}],
            "tools":[{"type":"function","function":{"name":"rheo_plan","parameters":{}}}]
        })),
    );
    assert_eq!(status, 200);
    assert_eq!(answer["choices"][0]["finish_reason"], "tool_calls");
    assert_eq!(
        answer["choices"][0]["message"]["tool_calls"][0]["function"]["name"],
        "rheo_plan"
    );
    let (_, plan) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":13,"method":"tools/call",
            "params":{"name":"rheo_plan","arguments":{"prompt":"create a folder called planned_demo"}}
        })),
    );
    let text = plan["result"]["content"][0]["text"].as_str().unwrap();
    let text: Value = serde_json::from_str(text).unwrap();
    assert_eq!(text["plan_only"], true);
    assert!(
        text["steps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|step| step["command"].as_str().unwrap().contains("mkdir"))
    );
    let root = service.state.parent().expect("service root");
    assert!(!root.join("planned_demo").exists(), "plan mutated the host");
}

#[test]
fn global_library_is_enabled_by_default_and_can_be_disabled() {
    let service = Service::start("library");
    wait_for_health(&service);
    fs::write(service.library.join("global.md"), "global library text\n").expect("library doc");

    let (status, resources) = service.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":30,"method":"resources/list"})),
    );
    assert_eq!(status, 200);
    let resources = resources["result"]["resources"]
        .as_array()
        .expect("resources");
    assert!(
        resources
            .iter()
            .any(|resource| resource["name"] == "library/global.md")
    );

    let (status, read) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":31,"method":"resources/read",
            "params":{"uri":"rheo-library:///global.md"}
        })),
    );
    assert_eq!(status, 200);
    assert_eq!(
        read["result"]["contents"][0]["text"],
        "global library text\n"
    );

    let disabled = Service::start_args("library-off", &["--no-library"]);
    wait_for_health(&disabled);
    fs::write(disabled.library.join("hidden.md"), "hidden\n").expect("library doc");
    let (status, resources) = disabled.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":32,"method":"resources/list"})),
    );
    assert_eq!(status, 200);
    assert!(
        !resources["result"]["resources"]
            .as_array()
            .expect("resources")
            .iter()
            .any(|resource| resource["name"] == "library/hidden.md")
    );
    let (_, read) = disabled.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":33,"method":"resources/read",
            "params":{"uri":"rheo-library:///hidden.md"}
        })),
    );
    assert!(read["error"].is_object(), "{read}");
}

#[test]
fn reader_answers_a_normal_prompt() {
    let script = root()
        .join("tmpagent")
        .join(format!("fake-rheo-read-{}", std::process::id()));
    fs::create_dir_all(script.parent().expect("script parent")).expect("script dir");
    fs::write(&script, "#!/bin/sh\nprintf 'reader answer [Observed]\\n'\n").expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("executable");
    let lexicons = root().join("training/lexicons");
    let service = Service::start_args_env(
        "reader",
        &["--reader", "notes.txt"],
        &[
            ("RHEO_READ_BIN", script.to_str().expect("script path")),
            ("RHEO_LEXICONS", lexicons.to_str().expect("lexicons")),
        ],
    );
    wait_for_health(&service);

    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[{"role":"user","content":"who was possessed?"}]
        })),
    );
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert_eq!(content.trim(), "reader answer [Observed]");

    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[{"role":"user","content":"{\"program_path\":\"sign.rhl\",\"query\":\"sign(bob,treaty)\"}"}]
        })),
    );
    assert_eq!(status, 200);
    let content: Value = serde_json::from_str(
        answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("content"),
    )
    .expect("answer json");
    assert_eq!(content["status"], "proven");

    let _ = fs::remove_file(&script);
}

#[test]
fn no_reader_answers_from_every_library_text_resource() {
    let script = root()
        .join("tmpagent")
        .join(format!("fake-rheo-read-all-{}", std::process::id()));
    fs::create_dir_all(script.parent().expect("script parent")).expect("script dir");
    fs::write(&script, "#!/bin/sh\nprintf 'scope: %s\\n' \"$*\"\n").expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("executable");
    let lexicons = root().join("training/lexicons");
    let service = Service::start_args_env(
        "reader-all",
        &[],
        &[
            ("RHEO_READ_BIN", script.to_str().expect("script path")),
            ("RHEO_LEXICONS", lexicons.to_str().expect("lexicons")),
        ],
    );
    fs::write(service.library.join("one.md"), "The door is red.\n").expect("first doc");
    fs::write(service.library.join("two.md"), "The door is not red.\n").expect("second doc");
    wait_for_health(&service);

    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[{"role":"user","content":"who was possessed?"}]
        })),
    );
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(content.contains("source: global library"), "{content}");
    assert!(content.contains("--any"), "{content}");
    assert_eq!(content.matches("--scope-text").count(), 2, "{content}");
    assert!(content.contains("one.md"), "{content}");
    assert!(content.contains("two.md"), "{content}");

    let _ = fs::remove_file(&script);
}

#[test]
fn an_unknown_topic_asks_for_a_document_to_fill_the_gap() {
    let script = root()
        .join("tmpagent")
        .join(format!("fake-rheo-read-unknown-{}", std::process::id()));
    fs::create_dir_all(script.parent().expect("script parent")).expect("script dir");
    fs::write(
        &script,
        "#!/bin/sh\nprintf 'unknown: no cited passage in any of 1 documents (coverage 1/1)\\n'\n",
    )
    .expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("executable");
    let lexicons = root().join("training/lexicons");
    let service = Service::start_args_env(
        "reader-unknown-gap",
        &[],
        &[
            ("RHEO_READ_BIN", script.to_str().expect("script path")),
            ("RHEO_LEXICONS", lexicons.to_str().expect("lexicons")),
        ],
    );
    fs::write(service.library.join("one.md"), "The door is red.\n").expect("doc");
    wait_for_health(&service);

    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo-llm",
            "messages": [{"role": "user", "content": "what is a quokka?"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = chat_text(&answer);
    assert!(content.contains("unknown:"), "{content}");
    assert!(content.contains("provide a document"), "{content}");
    assert!(content.contains("fill this gap"), "{content}");

    let _ = fs::remove_file(&script);
}

#[test]
fn a_hung_reader_is_killed_at_its_budget_and_the_next_turn_recovers() {
    let script = root()
        .join("tmpagent")
        .join(format!("fake-rheo-read-hang-{}", std::process::id()));
    let marker = root()
        .join("tmpagent")
        .join(format!("fake-rheo-read-hang-{}.marker", std::process::id()));
    let _ = fs::remove_file(&marker);
    fs::create_dir_all(script.parent().expect("script parent")).expect("script dir");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nif [ -f '{marker}' ]; then printf 'reader recovered after timeout\\n'; \
             else : > '{marker}'; exec sleep 30; fi\n",
            marker = marker.display()
        ),
    )
    .expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("executable");
    let lexicons = root().join("training/lexicons");
    let service = Service::start_args_env(
        "reader-timeout",
        &["--reader", "notes.txt"],
        &[
            ("RHEO_READ_BIN", script.to_str().expect("script path")),
            ("RHEO_LEXICONS", lexicons.to_str().expect("lexicons")),
            ("RHEO_READER_TIMEOUT_SECS", "1"),
        ],
    );
    wait_for_health(&service);

    let started = Instant::now();
    let (status, answer) = service.request_timeout(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo-llm",
            "messages": [{"role": "user", "content": "who was possessed?"}]
        })),
        Duration::from_secs(8),
    );
    assert_eq!(status, 200, "{answer}");
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "the reader budget was not enforced: {:?}",
        started.elapsed()
    );
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(
        content.contains("exceeded its 1s reader budget"),
        "{content}"
    );
    assert!(content.contains("child was killed"), "{content}");

    // Killing the child and reaping it releases the reader lock: the next
    // turn reaches the reader and returns its answer.
    let (status, answer) = service.request_timeout(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo-llm",
            "messages": [{"role": "user", "content": "who was possessed?"}]
        })),
        Duration::from_secs(5),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(
        content.contains("reader recovered after timeout"),
        "{content}"
    );

    let _ = fs::remove_file(&script);
    let _ = fs::remove_file(&marker);
}

#[test]
fn a_term_comparison_falls_back_to_the_catalog_after_an_unrelated_attachment() {
    let script = root()
        .join("tmpagent")
        .join(format!("fake-rheo-read-catalog-{}", std::process::id()));
    fs::create_dir_all(script.parent().expect("script parent")).expect("script dir");
    fs::write(
        &script,
        "#!/bin/sh\n\
         case \"$*\" in\n\
           *--any*) printf 'passages: the liver / the kidney\\n  - liver definition\\n  - kidney definition\\n' ;;\n\
           *) printf 'unknown: no attested sentence compares `the liver` and `the kidney`\\n'; exit 1 ;;\n\
         esac\n",
    )
    .expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("executable");
    let lexicons = root().join("training/lexicons");
    let service = Service::start_args_env(
        "term-fallback",
        &[],
        &[
            ("RHEO_READ_BIN", script.to_str().expect("script path")),
            ("RHEO_LEXICONS", lexicons.to_str().expect("lexicons")),
        ],
    );
    fs::create_dir_all(service.root.join("docs")).expect("docs dir");
    fs::write(
        service.root.join("docs/brainstorming.md"),
        "# Brainstorming\nA dialectical method.\n",
    )
    .expect("attachment");
    fs::write(service.library.join("one.md"), "The liver is a gland.\n").expect("one");
    fs::write(
        service.library.join("two.md"),
        "The kidney filters blood.\n",
    )
    .expect("two");
    wait_for_health(&service);

    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo-llm",
            "messages": [
                {"role": "user", "content": "@docs/brainstorming.md what is the method?"},
                {"role": "assistant", "content": "A dialectical method."},
                {"role": "user", "content": "What is the difference between the liver and the kidney?"}
            ]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(
        content.contains("passages: the liver / the kidney"),
        "{content}"
    );
    assert!(content.contains("liver definition"), "{content}");
    assert!(content.contains("kidney definition"), "{content}");
    assert!(!content.contains("unknown:"), "{content}");

    let _ = fs::remove_file(&script);
}

#[test]
fn a_json_request_passes_the_reader_envelope_through() {
    // The reader is the one writer of the envelope: with `response_format:
    // json_object`, the service asks for `--json` and returns the reader's
    // bytes as the message content, not a `{"answer": text}` wrap.
    let script = root()
        .join("tmpagent")
        .join(format!("fake-rheo-read-envelope-{}", std::process::id()));
    fs::create_dir_all(script.parent().expect("script parent")).expect("script dir");
    let envelope = include_str!("../../rheo-effect/tests/fixtures/parity-envelope.json").trim_end();
    fs::write(
        &script,
        format!(
            "#!/bin/sh\ncase \"$*\" in *--json*) printf '%s\\n' '{envelope}' ;; *) printf 'reader answer\\n' ;; esac\n"
        ),
    )
    .expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("executable");
    let lexicons = root().join("training/lexicons");
    let service = Service::start_args_env(
        "reader",
        &["--reader", "notes.txt"],
        &[
            ("RHEO_READ_BIN", script.to_str().expect("script path")),
            ("RHEO_LEXICONS", lexicons.to_str().expect("lexicons")),
        ],
    );
    wait_for_health(&service);

    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "response_format":{"type":"json_object"},
            "messages":[{"role":"user","content":"who was possessed?"}]
        })),
    );
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    let value: Value = serde_json::from_str(content).expect("one envelope");
    let mut keys: Vec<String> = value
        .as_object()
        .expect("an envelope object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    let mut expected: Vec<String> = rheo_effect::ENVELOPE_KEYS
        .iter()
        .map(|key| key.to_string())
        .collect();
    expected.sort();
    assert_eq!(keys, expected, "outer keys differ: {content}");
    for key in [
        "status",
        "target",
        "source",
        "reason_code",
        "reason",
        "next",
        "rows",
    ] {
        assert!(value.get(key).is_some(), "missing {key}: {content}");
    }
    assert_eq!(value["status"], "ok", "{content}");
    assert_eq!(value["rows"][0]["label"], "answer", "{content}");
    assert_eq!(value["rows"][0]["detail"], "three deaths", "{content}");
    assert_eq!(value["rows"][1]["label"], "witness", "{content}");

    let _ = fs::remove_file(&script);
}

#[test]
fn a_profile_request_passes_the_cli_envelope_through() {
    // 8-A4: the CLI is the one profile writer. The service runs
    // `rheo ask --profile --json` and passes the envelope through, exactly as
    // the reader path does.
    let script = root()
        .join("tmpagent")
        .join(format!("fake-rheo-profile-{}", std::process::id()));
    fs::create_dir_all(script.parent().expect("script parent")).expect("script dir");
    let envelope = include_str!("../../rheo-effect/tests/fixtures/parity-envelope.json").trim_end();
    fs::write(&script, format!("#!/bin/sh\nprintf '%s\\n' '{envelope}'\n")).expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("executable");
    let profile = root()
        .join("tmpagent")
        .join(format!("serve-profile-{}", std::process::id()));
    fs::create_dir_all(&profile).expect("profile dir");
    fs::write(
        profile.join("profile.tsv"),
        "title\tProfile fixture\nmatch\tfixture\nentities\tentities.tsv\n",
    )
    .expect("profile");
    let lexicons = root().join("training/lexicons");
    let service = Service::start_args_env(
        "profile-envelope",
        &[
            "--reader",
            "notes.txt",
            "--profile",
            profile.to_str().expect("profile path"),
        ],
        &[
            ("RHEO_BIN", script.to_str().expect("script path")),
            ("RHEO_LEXICONS", lexicons.to_str().expect("lexicons")),
        ],
    );
    wait_for_health(&service);

    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "response_format":{"type":"json_object"},
            "messages":[{"role":"user","content":"who was possessed?"}]
        })),
    );
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    let value: Value = serde_json::from_str(content).expect("one envelope");
    let mut keys: Vec<String> = value
        .as_object()
        .expect("an envelope object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    let mut expected: Vec<String> = rheo_effect::ENVELOPE_KEYS
        .iter()
        .map(|key| key.to_string())
        .collect();
    expected.sort();
    assert_eq!(keys, expected, "outer keys differ: {content}");
    assert_eq!(value["status"], "ok", "{content}");
    assert_eq!(value["rows"][0]["label"], "answer", "{content}");
    assert_eq!(value["rows"][0]["detail"], "three deaths", "{content}");

    let _ = fs::remove_file(&script);
    let _ = fs::remove_dir_all(&profile);
}

#[test]
fn a_missing_profile_directory_is_a_named_refusal() {
    let missing = root()
        .join("tmpagent")
        .join(format!("missing-profile-{}", std::process::id()));
    let _ = fs::remove_dir_all(&missing);
    let service = Service::start_args(
        "profile-missing",
        &[
            "--reader",
            "notes.txt",
            "--profile",
            missing.to_str().expect("profile path"),
        ],
    );
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "response_format":{"type":"json_object"},
            "messages":[{"role":"user","content":"who was possessed?"}]
        })),
    );
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    let value: Value = serde_json::from_str(content).expect("one envelope");
    assert_eq!(value["status"], "refused", "{content}");
    assert_eq!(value["reason_code"], "profile_failed", "{content}");
    assert!(
        value["next"]
            .as_array()
            .is_some_and(|next| !next.is_empty()),
        "{content}"
    );
    assert!(content.contains("profile.tsv"), "{content}");
}

#[test]
fn attached_pdf_uses_a_layout_region() {
    let dir = root()
        .join("tmpagent")
        .join(format!("region-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let pdf_script = dir.join("pdf.sh");
    fs::write(
        &pdf_script,
        "out=''\n\
         layout=0\n\
         while [ $# -gt 0 ]; do\n\
           case \"$1\" in --output) out=$2; shift 2 ;; --layout) layout=1; shift ;; *) shift ;; esac\n\
         done\n\
         if [ \"$layout\" = 1 ]; then\n\
           printf '=== page 1 ===\\n=== line left=1 top=1 width=1 height=22 font=2 ===\\nSKILLS\\n' > \"$out\"\n\
         else\n\
           printf 'plain resume text\\n' > \"$out\"\n\
         fi\n",
    )
    .expect("pdf script");
    let reader = dir.join("reader.sh");
    fs::write(
        &reader,
        "#!/bin/sh\nprintf 'region: SKILLS — uploads/resume.pdf p1 [Observed]\\nSKILLS\\nRust\\nnote: quoted\\n'\n",
    )
    .expect("reader");
    fs::set_permissions(&reader, fs::Permissions::from_mode(0o755)).expect("executable");
    let service = Service::start_args_env(
        "region",
        &[],
        &[
            ("RHEO_PDF_SCRIPT", pdf_script.to_str().expect("pdf path")),
            ("RHEO_READ_BIN", reader.to_str().expect("reader path")),
        ],
    );
    wait_for_health(&service);
    let pdf = base64(b"%PDF-1.4 fake");
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[{"role":"user","content":[
                {"type":"input_file","filename":"resume.pdf","file_data":pdf},
                {"type":"text","text":"what are the skills?"}
            ]}]
        })),
    );
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(content.contains("region: SKILLS"), "{content}");
    let _ = fs::remove_dir_all(&dir);
}

fn fake_vision_script(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("script dir");
    let script = dir.join(format!("fake-vision-{name}-{}.sh", std::process::id()));
    fs::write(
        &script,
        "#!/bin/sh\n\
         if [ -n \"${RHEO_TEST_ARGS:-}\" ]; then printf '%s\\n' \"$@\" > \"$RHEO_TEST_ARGS\"; fi\n\
         image='upload.png'\n\
         for arg in \"$@\"; do\n\
           case \"$arg\" in *.png|*.jpg|*.jpeg) image=\"$arg\" ;; esac\n\
         done\n\
         printf '{\"status\":\"assessed\",\"image\":\"%s\",\"width\":2,\"height\":2,\"model\":\"Gemma-4-12B\",\"runtime\":\"llama.cpp\",\"advisory\":true,\"question\":\"\",\"boxes\":[],\"assessment\":\"A test scene: a red door and a window.\"}\\n' \"$image\"\n",
    )
    .expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("executable");
    script
}

#[test]
fn an_image_attachment_uses_the_advisory_vision_path() {
    let fake = root()
        .join("tmpagent")
        .join(format!("serve-image-url-script-{}", std::process::id()));
    let script = fake_vision_script(&fake, "url");
    let capture = fake.join("args.txt");
    let service = Service::start_args_env(
        "image-url",
        &[],
        &[
            ("RHEO_BIN", script.to_str().expect("script path")),
            ("RHEO_TEST_ARGS", capture.to_str().expect("capture path")),
        ],
    );
    wait_for_health(&service);

    let png = base64(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let data_url = format!("data:image/png;base64,{png}");
    let messages = json!([{"role":"user","content":[
        {"type":"text","text":"What colors are in this image?"},
        {"type":"image_url","image_url":{"url": data_url}}
    ]}]);
    let body = json!({"model":"rheo","messages": messages});
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(body.clone()));
    assert_eq!(status, 200, "{answer}");
    let content = chat_text(&answer);
    assert!(content.contains("A test scene: a red door"), "{content}");
    assert!(content.contains("advisory, not attested"), "{content}");
    assert!(
        content.contains("image: uploads/shot.png") || content.contains("image: uploads/image.png"),
        "{content}"
    );
    assert!(content.contains("(2x2)"), "{content}");
    let seen = fs::read_to_string(&capture).expect("capture");
    assert!(seen.contains("inspect-media"), "{seen}");
    assert!(seen.contains("--json"), "{seen}");
    assert!(seen.contains("What colors are in this image?"), "{seen}");
    assert!(seen.lines().any(|line| line.ends_with(".png")), "{seen}");
    assert!(
        fs::read_dir(service.root.join("uploads"))
            .expect("uploads")
            .filter_map(Result::ok)
            .any(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("png")),
        "the uploaded image is saved under uploads/"
    );

    let json_body = json!({
        "model": "rheo",
        "response_format": {"type": "json_object"},
        "messages": messages,
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(json_body));
    assert_eq!(status, 200, "{answer}");
    let value: Value = serde_json::from_str(chat_text(&answer)).expect("image JSON");
    assert_eq!(value["status"], "assessed", "{value}");
    assert_eq!(value["advisory"], true, "{value}");
    assert_eq!(
        value["assessment"],
        "A test scene: a red door and a window."
    );
    // Resending the same data URL on the next turn reuses one upload path.
    let uploads: Vec<_> = fs::read_dir(service.root.join("uploads"))
        .expect("uploads")
        .filter_map(Result::ok)
        .collect();
    assert_eq!(uploads.len(), 1, "{uploads:?}");
    service.stop();
    let _ = fs::remove_dir_all(&fake);
}

#[test]
fn an_input_image_attachment_uses_the_advisory_vision_path() {
    let fake = root()
        .join("tmpagent")
        .join(format!("serve-input-image-script-{}", std::process::id()));
    let script = fake_vision_script(&fake, "input-image");
    let capture = fake.join("args.txt");
    let service = Service::start_args_env(
        "input-image",
        &[],
        &[
            ("RHEO_BIN", script.to_str().expect("script path")),
            ("RHEO_TEST_ARGS", capture.to_str().expect("capture path")),
        ],
    );
    wait_for_health(&service);

    let jpeg = base64(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10]);
    let data_url = format!("data:image/jpeg;base64,{jpeg}");
    let body = json!({
        "model": "rheo",
        "messages": [{"role":"user","content":[
            {"type":"text","text":"Review this attached photo for artifacts."},
            {"type":"input_image","image_url": data_url}
        ]}]
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(body));
    assert_eq!(status, 200, "{answer}");
    let content = chat_text(&answer);
    assert!(content.contains("A test scene: a red door"), "{content}");
    assert!(content.contains("advisory, not attested"), "{content}");
    assert!(content.contains("image: uploads/image.jpg"), "{content}");
    let seen = fs::read_to_string(&capture).expect("capture");
    assert!(seen.contains("inspect-media"), "{seen}");
    assert!(seen.contains("--json"), "{seen}");
    assert!(
        seen.contains("Review this attached photo for artifacts."),
        "{seen}"
    );
    assert!(seen.lines().any(|line| line.ends_with(".jpg")), "{seen}");
    assert!(
        fs::read_dir(service.root.join("uploads"))
            .expect("uploads")
            .filter_map(Result::ok)
            .any(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("jpg")),
        "the uploaded JPEG is saved under uploads/"
    );
    service.stop();
    let _ = fs::remove_dir_all(&fake);
}

#[test]
fn an_image_file_part_is_inherited_for_a_follow_up() {
    let fake = root()
        .join("tmpagent")
        .join(format!("serve-image-session-script-{}", std::process::id()));
    let script = fake_vision_script(&fake, "session");
    let capture = fake.join("args.txt");
    let service = Service::start_args_env(
        "image-session",
        &[],
        &[
            ("RHEO_BIN", script.to_str().expect("script path")),
            ("RHEO_TEST_ARGS", capture.to_str().expect("capture path")),
        ],
    );
    wait_for_health(&service);

    let png = base64(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let file_data = format!("data:image/png;base64,{png}");
    let first = json!({
        "model": "rheo",
        "user": "default",
        "messages": [{"role":"user","content":[
            {"type":"input_file","filename":"shot.png","file_data": file_data},
            {"type":"text","text":"What is in shot.png?"}
        ]}]
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(first));
    assert_eq!(status, 200, "{answer}");
    let content = chat_text(&answer);
    assert!(content.contains("A test scene"), "{content}");
    assert!(content.contains("advisory, not attested"), "{content}");

    let follow_up = json!({
        "model": "rheo",
        "user": "default",
        "messages": [
            {"role":"user","content":"What is in shot.png?"},
            {"role":"assistant","content":"image: uploads/shot.png (2x2)\nmodel: Gemma-4-12B via llama.cpp (local; advisory, not attested; boxes are estimates)\n\nA test scene."},
            {"role":"user","content":"What about the right side?"}
        ]
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(follow_up));
    assert_eq!(status, 200, "{answer}");
    let content = chat_text(&answer);
    assert!(content.contains("A test scene"), "{content}");
    assert!(content.contains("advisory, not attested"), "{content}");
    let seen = fs::read_to_string(&capture).expect("capture");
    assert!(seen.contains("uploads/shot.png"), "{seen}");
    assert!(seen.contains("What about the right side?"), "{seen}");
    service.stop();
    let _ = fs::remove_dir_all(&fake);
}

#[test]
fn an_attached_pdf_falls_back_to_a_quoted_occurrence() {
    let dir = root()
        .join("tmpagent")
        .join(format!("term-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let pdf_script = dir.join("pdf.sh");
    fs::write(
        &pdf_script,
        "out=''\n\
         while [ $# -gt 0 ]; do\n\
           case \"$1\" in --output) out=$2; shift 2 ;; *) shift ;; esac\n\
         done\n\
         printf 'plain resume text\\n' > \"$out\"\n",
    )
    .expect("pdf script");
    let reader = dir.join("reader.sh");
    fs::write(
        &reader,
        "#!/bin/sh\n\
         mode='ask'\n\
         for arg in \"$@\"; do case \"$arg\" in --region) mode=region ;; --term) mode=term ;; esac; done\n\
         case \"$mode\" in\n\
           region) printf 'unknown: no region named in the question\\n'; exit 1 ;;\n\
           term) printf 'term: azure — SKILLS p1 [Observed]\\n  Azure\\nnote: occurrence\\n'; exit 0 ;;\n\
         esac\n\
         printf 'unknown: no attested azure event\\n'\n",
    )
    .expect("reader");
    fs::set_permissions(&reader, fs::Permissions::from_mode(0o755)).expect("executable");
    let service = Service::start_args_env(
        "term",
        &["--reader", "notes.txt"],
        &[
            ("RHEO_PDF_SCRIPT", pdf_script.to_str().expect("pdf path")),
            ("RHEO_READ_BIN", reader.to_str().expect("reader path")),
        ],
    );
    wait_for_health(&service);
    let pdf = base64(b"%PDF-1.4 fake");
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo-llm",
            "messages":[
                {"role":"user","content":[
                    {"type":"input_file","filename":"resume.pdf","file_data":pdf},
                    {"type":"text","text":"What are the skills?"}
                ]},
                {"role":"assistant","content":"region: SKILLS ..."},
                {"role":"user","content":"Does Jonathan know Azure?"}
            ]
        })),
    );
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(content.contains("term: azure"), "{content}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn serve_start_status_stop() {
    let service = Service::start("lifecycle");
    wait_for_health(&service);
    let status = Command::new(binary())
        .args(["status", "--bind", &service.bind, "--state-dir"])
        .arg(&service.state)
        .status()
        .expect("status");
    assert!(status.success());
    service.stop();
    let status = Command::new(binary())
        .args(["status", "--bind", &service.bind, "--state-dir"])
        .arg(&service.state)
        .status()
        .expect("status after stop");
    assert!(!status.success());
}

#[test]
fn soft_facts_apply_within_the_request_history() {
    let service = Service::start("soft-fact");
    wait_for_health(&service);
    let chat = json!({
        "model": "rheo-llm",
        "messages": [
            {"role": "user", "content": "Bobby is short for bob."},
            {"role": "user", "content": "{\"program_path\":\"sign.rhl\",\"query\":\"sign(Bobby,treaty)\"}"}
        ]
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(chat));
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    let content: Value = serde_json::from_str(content).expect("answer json");
    assert_eq!(content["status"], "proven", "{content}");
    assert_eq!(content["tier"], "observed", "{content}");
}

#[test]
fn a_soft_assertion_answers_a_novel_yes_no() {
    let service = Service::start("soft-assertion");
    wait_for_health(&service);
    let chat = json!({
        "model": "rheo-llm",
        "messages": [{
            "role": "user",
            "content": "Germany is a fun place. Is Germany a fun place?"
        }]
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(chat));
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(content.contains("declared by you"), "{content}");
    assert!(content.contains("Germany is a fun place"), "{content}");
}

/// A cached attachment belongs only to a turn that names it. The exact report:
/// the service restarted with `attached.md` still cached, and an unrelated code
/// request was answered with a resource note that invented the attachment.
#[test]
fn a_code_request_does_not_inherit_a_stale_attachment() {
    let service = Service::start_carrying(
        "stale-code",
        &[(
            "attached.md",
            "# Whitepaper\n\nThe engine reads one complex of facts and proofs.\n",
        )],
    );
    wait_for_health(&service);
    let prompt = "Code a rust web server that returns a hello cats on the page with \
                  a number that is the number of times the page is rendered multiplied by two.";
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo",
            "user":"default",
            "messages":[{"role":"user","content":prompt}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(
        !content.contains("attached.md"),
        "invented an attachment: {content}"
    );
    assert!(
        !content.contains("\"resources\""),
        "a code request was answered with a resource note: {content}"
    );
    assert!(
        content.contains("use std::net") && content.contains("TcpListener"),
        "expected the generated server: {content}"
    );
}

/// A plain prose question with no reader keeps the honest boundary, and must
/// not claim a document it never received.
#[test]
fn a_plain_question_does_not_inherit_a_stale_attachment() {
    let service = Service::start_carrying(
        "stale-question",
        &[(
            "attached.md",
            "# Whitepaper\n\nThe engine reads one complex of facts and proofs.\n",
        )],
    );
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo",
            "user":"default",
            "messages":[{"role":"user","content":"What is the capital of France?"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(
        !content.contains("attached.md"),
        "invented an attachment: {content}"
    );
    assert!(
        !content.contains("\"resources\""),
        "invented a resource report: {content}"
    );
}

/// A stateless client that resends the full history gets a stable session from
/// the first user message; the attachment is then the source.
#[test]
fn an_auto_session_uses_the_first_attachment_on_a_followup() {
    let service = Service::start("auto-session");
    wait_for_health(&service);
    let text = "In *Wholeness and the Implicate Order*, David Bohm develops a distinction between **explicate order**, in which things appear as separately located forms, and **implicate order**, in which their relationships are enfolded within a wider organization.";
    let first = format!(
        "Attached document(s):\n```md\n# \"philosophy.md\"\n{text}\n```\n\nHere is a document."
    );
    let (status, first_answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo",
            "messages":[{"role":"user","content":first}]
        })),
    );
    assert_eq!(status, 200, "{first_answer}");
    let first_reply = first_answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content")
        .to_string();
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo",
            "messages":[
                {"role":"user","content":first},
                {"role":"assistant","content":first_reply},
                {"role":"user","content":"How does the implicate order differ from the explicate order?"}
            ]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(content.contains("distinction between"), "{content}");
    assert!(content.contains("philosophy.md:"), "{content}");
}

/// A JSON-mode request gets the discourse answer as an envelope, not plain
/// text.
#[test]
fn a_discourse_answer_has_a_json_envelope() {
    let service = Service::start("discourse-json");
    wait_for_health(&service);
    let text = "In *Wholeness and the Implicate Order*, David Bohm develops a distinction between **explicate order**, in which things appear as separately located forms, and **implicate order**, in which their relationships are enfolded within a wider organization.";
    let content = format!(
        "Attached document(s):\n```md\n# \"philosophy.md\"\n{text}\n```\n\nHow does the implicate order differ from the explicate order?"
    );
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo",
            "response_format":{"type":"json_object"},
            "messages":[{"role":"user","content":content}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    let value: Value = serde_json::from_str(content).expect("json envelope");
    assert_eq!(value["status"], "supported", "{value}");
    assert_eq!(value["kind"], "comparison", "{value}");
    assert!(
        value["answer"]
            .as_str()
            .unwrap()
            .contains("distinction between"),
        "{value}"
    );
    assert!(
        value["cites"]
            .as_array()
            .unwrap()
            .iter()
            .any(|cite| cite.as_str().unwrap().contains("philosophy.md:")),
        "{value}"
    );
}

/// Two auto sessions with different first messages do not share documents.
#[test]
fn two_auto_sessions_do_not_share_documents() {
    let service = Service::start("auto-namespace");
    wait_for_health(&service);
    let text = "In *Wholeness and the Implicate Order*, David Bohm develops a distinction between **explicate order**, in which things appear as separately located forms, and **implicate order**, in which their relationships are enfolded within a wider organization.";
    let first = format!("Attached document(s):\n```md\n# \"philosophy.md\"\n{text}\n```\n\nAlpha.");
    let (status, _) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo",
            "messages":[{"role":"user","content":first}]
        })),
    );
    assert_eq!(status, 200);
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo",
            "messages":[{"role":"user","content":"How does the implicate order differ from the explicate order?"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(
        !content.contains("philosophy.md"),
        "leaked a session document: {content}"
    );
}

/// A discourse follow-up uses the session's single source without repeating
/// its filename; a stale upload is not pulled in.
#[test]
fn a_discourse_followup_uses_the_session_source() {
    let service = Service::start_carrying(
        "session-source",
        &[(
            "philosophy.md",
            "In *Wholeness and the Implicate Order*, David Bohm develops a distinction between **explicate order**, in which things appear as separately located forms, and **implicate order**, in which their relationships are enfolded within a wider organization.\n",
        )],
    );
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo",
            "user":"default",
            "messages":[{"role":"user","content":"How does the implicate order differ from the explicate order?"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(content.contains("distinction between"), "{content}");
    assert!(content.contains("philosophy.md:"), "{content}");
}

/// The cache still serves its purpose when the turn names the document.
#[test]
fn a_named_document_inherits_the_last_attachment() {
    let service = Service::start_carrying(
        "named-carry",
        &[("resume.md", "# Resume\n\nA software developer in Lisbon.\n")],
    );
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo",
            "user":"default",
            "messages":[{"role":"user","content":"What is in the attachment?"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(!content.trim_start().starts_with('{'), "{content}");
    assert!(content.contains("resume.md"), "{content}");
    assert!(content.contains("upload://resume.md"), "{content}");
}

#[test]
fn an_uploaded_code_document_is_a_read_only_diff() {
    let source = "pub fn inc(x: i32) -> i32 {\n    let y = x + 1;\n    y\n}\n";
    let service = Service::start_carrying("code-doc", &[("lib.rs", source)]);
    wait_for_health(&service);
    let chat = json!({
        "model": "rheo-llm",
        "user": "default",
        "messages": [{"role": "user", "content": "simplify lib.rs"}]
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(chat));
    assert_eq!(status, 200);
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(content.contains("--- a/"), "{content}");
    assert!(content.contains("-    let y = x + 1;"), "{content}");
}

#[test]
fn an_attached_code_document_is_explained_and_audited() {
    let source = "pub fn inc(x: i32) -> i32 {\n    let y = x + 1;\n    y\n}\n\npub fn total(xs: &[i32]) -> i32 {\n    let mut sum = 0;\n    for x in xs {\n        sum += x;\n    }\n    sum\n}\n";
    let service = Service::start_carrying("code-explain", &[("lib.rs", source)]);
    wait_for_health(&service);
    let ask = |content: &str| -> String {
        let (status, answer) = service.request(
            "POST",
            "/v1/chat/completions",
            Some(json!({
                "model": "rheo",
                "user": "default",
                "messages": [{"role": "user", "content": content}]
            })),
        );
        assert_eq!(status, 200, "{answer}");
        answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("content")
            .to_string()
    };
    // A bare function name is inherited from the single saved code document
    // and cited by the attachment's own name and declaration line.
    let explain = ask("explain inc");
    assert!(explain.contains("inc:"), "{explain}");
    assert!(explain.contains("[lib.rs:1]"), "{explain}");
    let described = ask("describe inc in lib.rs");
    assert_eq!(described, explain);
    let natural = ask("What does `inc` do?");
    assert_eq!(natural, explain, "{natural}");
    let returning = ask("What does inc return?");
    assert_eq!(returning, explain, "{returning}");
    // The code-reader verb owns the attached code document before the
    // compaction verb: an audit is a read, not a diff.
    let audit = ask("audit lib.rs");
    assert!(
        audit.contains("lib.rs: 2 functions, 2 explained, 0 refused"),
        "{audit}"
    );
    assert!(audit.contains("inc [lib.rs:1]"), "{audit}");
    assert!(audit.contains("total [lib.rs:6]"), "{audit}");
    // The compaction route keeps its citation on the attachment, never on the
    // scratch upload path.
    let diff = ask("simplify lib.rs");
    assert!(diff.contains("--- a/lib.rs"), "{diff}");
    assert!(!diff.contains("reader/src"), "{diff}");
    // The JSON envelope is the same contract as the discourse answer.
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo",
            "user": "default",
            "response_format": {"type": "json_object"},
            "messages": [{"role": "user", "content": "explain lib.rs"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    let value: Value = serde_json::from_str(content).expect("json envelope");
    assert_eq!(value["status"], "supported", "{value}");
    assert_eq!(value["kind"], "code", "{value}");
    assert!(
        value["cites"]
            .as_array()
            .unwrap()
            .iter()
            .any(|cite| cite == "lib.rs:1"),
        "{value}"
    );
}

#[test]
fn an_attached_code_contract_is_checked_with_the_attachment_name() {
    let ask = |source: &str, name: &str, content: &str| -> (Value, String) {
        let service = Service::start_carrying(name, &[("lib.rs", source)]);
        wait_for_health(&service);
        let (status, answer) = service.request(
            "POST",
            "/v1/chat/completions",
            Some(json!({
                "model": "rheo",
                "user": "default",
                "messages": [{"role": "user", "content": content}]
            })),
        );
        assert_eq!(status, 200, "{answer}");
        (
            answer.clone(),
            answer["choices"][0]["message"]["content"]
                .as_str()
                .expect("content")
                .to_string(),
        )
    };
    let failing = "/// Returns `true` if `energy >= 1.8`.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.75\n}\n";
    let (_, text) = ask(failing, "code-check-bad", "check lib.rs:cleave");
    assert!(text.contains("violated `guard`"), "{text}");
    assert!(text.contains("(doc lib.rs:1)"), "{text}");
    assert!(!text.contains("src/doc0.rs"), "scratch path leaked: {text}");
    let (_, text) = ask(
        "/// Returns `true` if `energy >= 1.8`.\npub fn cleave(energy: f64) -> bool {\n    energy >= 1.8\n}\n",
        "code-check-good",
        "check lib.rs:cleave",
    );
    assert!(text.contains("contract: holds"), "{text}");
    // The JSON envelope is the CLI's own, with the cite rewritten.
    let service = Service::start_carrying("code-check-json", &[("lib.rs", failing)]);
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo",
            "user": "default",
            "response_format": {"type": "json_object"},
            "messages": [{"role": "user", "content": "check lib.rs:cleave"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    let value: Value = serde_json::from_str(content).expect("check envelope");
    assert_eq!(value["status"], "refused", "{value}");
    assert_eq!(value["target"], "lib.rs:cleave", "{value}");
    assert!(
        value["rows"][1]["detail"]
            .as_str()
            .unwrap()
            .contains("(doc lib.rs:1)"),
        "{value}"
    );
}

#[test]
fn a_codegen_request_previews_and_applies_with_the_service_root() {
    let service = Service::start("codegen");
    wait_for_health(&service);
    fs::create_dir_all(service.root.join("src")).expect("src dir");
    fs::write(
        service.root.join("Cargo.toml"),
        "[package]\nname = \"serve-codegen\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let lib = service.root.join("src").join("lib.rs");
    fs::write(&lib, "pub fn inc(x: i32) -> i32 {\n    x + 1\n}\n").expect("lib");
    let ask = |content: &str, timeout: Duration| -> String {
        let (status, answer) = service.request_timeout(
            "POST",
            "/v1/chat/completions",
            Some(json!({
                "model": "rheo",
                "messages": [{"role": "user", "content": content}]
            })),
            timeout,
        );
        assert_eq!(status, 200, "{answer}");
        answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("content")
            .to_string()
    };
    let prompt = "add a function named total that returns the sum of xs to src/lib.rs";
    let preview = ask(prompt, Duration::from_secs(30));
    assert!(preview.contains("pub fn total"), "{preview}");
    assert!(preview.contains("next: --yes"), "{preview}");
    assert!(
        !fs::read_to_string(&lib).unwrap().contains("pub fn total"),
        "a preview wrote the source"
    );
    let applied = ask(&format!("{prompt} and overwrite"), Duration::from_secs(120));
    assert!(
        applied.contains("wrote") || applied.contains("applied"),
        "{applied}"
    );
    let lib_text = fs::read_to_string(&lib).unwrap();
    let module = service.root.join("src").join("total.rs");
    let (relative, source) = if lib_text.contains("pub fn total") {
        ("src/lib.rs", lib_text)
    } else {
        (
            "src/total.rs",
            fs::read_to_string(&module).expect("generated total module"),
        )
    };
    assert!(source.contains("pub fn total"), "{source}");
    assert!(source.contains("total_tests"), "{source}");
    // The generated body re-reads exactly: the other half of the certificate.
    let checked = ask(&format!("check {relative}:total"), Duration::from_secs(30));
    assert!(checked.contains("exact"), "{checked}");
}

#[test]
fn the_extended_change_bank_updates_on_the_openai_service() {
    let service = Service::start("change-update");
    wait_for_health(&service);
    let root = service.root.clone();
    fs::create_dir_all(root.join("src")).expect("src dir");
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"serve_change_update\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let lib = root.join("src/lib.rs");
    fs::write(
        &lib,
        "pub fn total(values: &[i64]) -> i64 {\n    values.iter().copied().product()\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sums() { assert_eq!(total(&[2, 3, 4]), 9); }\n}\n",
    )
    .expect("lib");
    let (status, answer) = service.request_timeout(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo",
            "user": "change-update",
            "messages": [{"role":"user","content":"update function total in src/lib.rs to return the sum of xs and overwrite"}]
        })),
        Duration::from_secs(120),
    );
    assert_eq!(status, 200, "{answer}");
    let content = chat_text(&answer);
    assert!(content.contains("updated"), "{content}");
    assert!(
        fs::read_to_string(&lib)
            .expect("lib")
            .contains("values.iter().copied().sum()"),
        "{content}"
    );
    let dir = root.join(".rheo/plans/default");
    let mut receipts: Vec<_> = fs::read_dir(&dir)
        .expect("receipt dir")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    receipts.sort();
    let receipt = receipts.last().expect("plan receipt");
    let record: Value =
        serde_json::from_str(&fs::read_to_string(receipt).expect("receipt")).expect("json");
    assert_eq!(record["status"], "applied", "{record}");
    assert_eq!(record["fresh_oracle"], true, "{record}");
    assert!(record["contract_digest"].is_string(), "{record}");
    service.stop();
}

#[test]
fn the_fixed_change_request_bank_matches_on_the_openai_service() {
    let service = Service::start("change-bank");
    wait_for_health(&service);
    let root = service.root.clone();
    fs::create_dir_all(root.join("src")).expect("src dir");
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"serve_change_bank\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let lib = root.join("src/lib.rs");
    let filter = root.join("src/filter.rs");
    fs::write(
        &lib,
        r#"pub struct Note {
    pub title: String,
    pub body: String,
    pub pinned: bool,
}

pub mod filter;

pub fn total(values: &[i64]) -> i64 {
    values.iter().copied().sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sums() {
        assert_eq!(total(&[2, 3, 4]), 9);
    }
}
"#,
    )
    .expect("lib");
    fs::write(
        &filter,
        "use crate::Note;\n\npub fn titles(notes: &[Note]) -> Vec<String> {\n    notes.iter().map(|note| note.title.clone()).collect()\n}\n",
    )
    .expect("filter");
    let ask = |content: &str, timeout: Duration| -> String {
        let (status, answer) = service.request_timeout(
            "POST",
            "/v1/chat/completions",
            Some(json!({
                "model": "rheo",
                "user": "change-bank",
                "messages": [{"role": "user", "content": content}]
            })),
            timeout,
        );
        assert_eq!(status, 200, "{answer}");
        chat_text(&answer).to_string()
    };
    let receipts = || -> Vec<Value> {
        let dir = root.join(".rheo/plans/default");
        let Ok(entries) = fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut paths: Vec<_> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .collect();
        paths.sort();
        paths
            .into_iter()
            .map(|path| {
                serde_json::from_str(&fs::read_to_string(path).expect("receipt"))
                    .expect("receipt json")
            })
            .collect()
    };

    // Preview/no-op: generates code, writes nothing, asks for --yes.
    let prompt = "add a function named total_negative(items: &[i64]) -> i64 that keeps each item in items when item < 0 and maps each item to item * 2 and returns the sum of them to src/lib.rs";
    let before = fs::read_to_string(&lib).expect("lib before");
    let preview = ask(prompt, Duration::from_secs(30));
    assert!(preview.contains("pub fn total_negative"), "{preview}");
    assert!(preview.contains("next: --yes"), "{preview}");
    assert_eq!(fs::read_to_string(&lib).expect("lib after preview"), before);
    assert!(receipts().is_empty(), "preview wrote a receipt");

    // Successful patch: fresh oracle receipt and reverse declaration span.
    let applied = ask(&format!("{prompt} and overwrite"), Duration::from_secs(120));
    assert!(
        applied.contains("wrote") || applied.contains("applied"),
        "{applied}"
    );
    let after = fs::read_to_string(&lib).expect("lib after write");
    let module = root.join("src/total_negative.rs");
    let added = fs::read_to_string(&module).unwrap_or(after.clone());
    assert!(
        added.contains("pub fn total_negative(items: &[i64]) -> i64")
            || after.contains("pub fn total_negative(items: &[i64]) -> i64"),
        "{after}\n{added}"
    );
    let added_line = added
        .lines()
        .position(|line| line.contains("pub fn total_negative"))
        .map(|index| index + 1)
        .expect("added function line");
    let all = receipts();
    assert_eq!(all.len(), 1, "{all:?}");
    let applied_receipt = &all[0];
    assert_eq!(applied_receipt["status"], "applied", "{applied_receipt}");
    assert_eq!(applied_receipt["fresh_oracle"], true, "{applied_receipt}");
    assert_eq!(applied_receipt["oracle_passed"], true, "{applied_receipt}");
    assert_eq!(
        applied_receipt["witness"]["outcome"], "passed",
        "{applied_receipt}"
    );
    assert!(
        applied_receipt["postconditions"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{applied_receipt}"
    );
    let explain_target = if module.is_file() {
        "audit src/total_negative.rs"
    } else {
        "audit src/lib.rs"
    };
    let explain = ask(explain_target, Duration::from_secs(30));
    assert!(explain.contains("total_negative"), "{explain}");
    assert!(explain.contains(&format!("line {added_line}")), "{explain}");

    // Red oracle: restored byte-identical with a fresh-oracle failure receipt.
    let filter_before = fs::read(&filter).expect("filter before");
    let red = ask(
        "add a function named flags(notes: &[Note]) -> Vec<String> that maps each note in notes to note.pinned to src/filter.rs and overwrite",
        Duration::from_secs(120),
    );
    assert!(red.contains("refused:"), "{red}");
    assert!(red.contains("receipt"), "{red}");
    assert_eq!(fs::read(&filter).expect("filter restored"), filter_before);
    let all = receipts();
    assert_eq!(all.len(), 2, "{all:?}");
    let restored = all.last().expect("restored receipt");
    assert_eq!(restored["status"], "restored", "{restored}");
    assert_eq!(restored["fresh_oracle"], true, "{restored}");
    assert_eq!(restored["oracle_passed"], false, "{restored}");
    assert!(
        restored["oracle_error"]
            .as_str()
            .is_some_and(|error| !error.is_empty()),
        "{restored}"
    );

    // Ambiguous request: refused by name, no write, no new receipt.
    let ambiguous = ask(
        "add a function named pinned(notes: &[Note]) -> Vec<Note> that keeps each note in notes when note.pinned to src/filter.rs and overwrite",
        Duration::from_secs(30),
    );
    assert!(ambiguous.contains("cloned"), "{ambiguous}");
    assert_eq!(fs::read(&filter).expect("filter unchanged"), filter_before);
    assert_eq!(receipts().len(), 2, "ambiguous request wrote a receipt");
    service.stop();
}

#[test]
fn an_attached_text_answers_a_why_question_by_the_spec_identity() {
    let text = "The implicate order is an unbroken wholeness.\nThe quantum potential is not a force because it guides the particle's motion.\n";
    let service = Service::start_carrying("why-spec", &[("why.md", text)]);
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo",
            "user": "default",
            "messages": [{"role": "user", "content": "Why is the quantum potential not a force?"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(
        content.contains("it guides the particle's motion"),
        "{content}"
    );
    assert!(content.contains("why.md:2"), "{content}");
}

fn webfetch_tools() -> Value {
    json!([{
        "type": "function",
        "function": {
            "name": "webfetch",
            "description": "Fetch a public URL.",
            "parameters": {
                "type": "object",
                "properties": {"url": {"type": "string"}},
                "required": ["url"],
                "additionalProperties": false
            }
        }
    }])
}

fn chat_with_tools(service: &Service, tools: Value, content: &str) -> Value {
    let body = json!({
        "model": "rheo-llm",
        "messages": [{"role": "user", "content": content}],
        "tools": tools,
        "tool_choice": "auto"
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(body));
    assert_eq!(status, 200, "{answer}");
    answer
}

fn chat_text(answer: &Value) -> &str {
    answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content")
}

#[test]
fn a_declared_webfetch_with_a_public_url_is_a_tool_call() {
    let service = Service::start("webfetch-ok");
    wait_for_health(&service);
    let answer = chat_with_tools(
        &service,
        webfetch_tools(),
        r#"{"tool":"webfetch","arguments":{"url":"https://example.com/a"}}"#,
    );
    assert_eq!(answer["choices"][0]["finish_reason"], "tool_calls");
    let call = &answer["choices"][0]["message"]["tool_calls"][0]["function"];
    assert_eq!(call["name"], "webfetch");
    let arguments: Value = serde_json::from_str(call["arguments"].as_str().expect("arguments"))
        .expect("argument json");
    assert_eq!(arguments["url"], "https://example.com/a");
}

#[test]
fn tool_calls_refuse_by_name_before_execution() {
    let service = Service::start("webfetch-refusals");
    wait_for_health(&service);

    let undeclared = chat_with_tools(
        &service,
        json!([]),
        r#"{"tool":"webfetch","arguments":{"url":"https://example.com/"}}"#,
    );
    assert!(
        chat_text(&undeclared).contains("tool_undeclared"),
        "{undeclared}"
    );

    let missing = chat_with_tools(
        &service,
        webfetch_tools(),
        r#"{"tool":"webfetch","arguments":{}}"#,
    );
    assert!(
        chat_text(&missing).contains("schema: missing url"),
        "{missing}"
    );

    let mistyped = chat_with_tools(
        &service,
        webfetch_tools(),
        r#"{"tool":"webfetch","arguments":{"url":42}}"#,
    );
    assert!(
        chat_text(&mistyped).contains("schema: url is not a string"),
        "{mistyped}"
    );

    let private = chat_with_tools(
        &service,
        webfetch_tools(),
        r#"{"tool":"webfetch","arguments":{"url":"http://169.254.169.254/latest/meta-data"}}"#,
    );
    assert!(chat_text(&private).contains("private_url"), "{private}");

    let resource = chat_with_tools(
        &service,
        json!([{"type":"function","function":{"name":"rheo_query","parameters":{}}}]),
        r#"{"tool":"resources/list","arguments":{}}"#,
    );
    assert!(
        chat_text(&resource).contains("resource_not_callable"),
        "{resource}"
    );
}

#[test]
fn a_resources_list_name_is_not_a_tool_in_mcp_tools_call() {
    let service = Service::start("mcp-resource-call");
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":9,"method":"tools/call",
            "params":{"name":"resources/list","arguments":{}}
        })),
    );
    assert_eq!(status, 200);
    let message = answer["error"]["message"].as_str().expect("error message");
    assert!(message.contains("resource_not_callable"), "{answer}");
}

#[test]
fn an_external_tool_result_has_external_provenance() {
    let service = Service::start("webfetch-result");
    wait_for_health(&service);
    let tools = webfetch_tools();
    let prompt = r#"{"tool":"webfetch","arguments":{"url":"https://example.com/a"}}"#;
    let body = json!({
        "model": "rheo-llm",
        "tools": tools,
        "messages": [
            {"role": "user", "content": prompt},
            {
                "role": "assistant",
                "content": null,
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": {
                        "name": "webfetch",
                        "arguments": "{\"url\":\"https://example.com/a\"}"
                    }
                }]
            },
            {"role": "tool", "tool_call_id": "call_1", "content": "<html>example body</html>"}
        ]
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(body));
    assert_eq!(status, 200);
    let envelope: Value =
        serde_json::from_str(chat_text(&answer)).expect("an external result is an envelope");
    assert_eq!(envelope["source"]["kind"], "external");
    assert_eq!(envelope["source"]["tool"], "webfetch");
    assert_eq!(envelope["source"]["uri"], "https://example.com/a");
    assert_eq!(envelope["status"], "ok");
    assert_ne!(envelope["source"]["kind"], "attested");
    assert_ne!(envelope["source"]["kind"], "observed");
}

/// A fake MCP server: newline JSON-RPC, one tool, one text result.
const FAKE_MCP: &str = r#"while IFS= read -r line; do
  id=$(printf '%s' "$line" | cut -d: -f2 | cut -d, -f1)
  case "$line" in
    *'"method":"initialize"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"fake","version":"1"}}}\n' "$id" ;;
    *'"method":"tools/list"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[{"name":"webfetch","description":"fetch","inputSchema":{"type":"object","properties":{"url":{"type":"string"}},"required":["url"]}}]}}\n' "$id" ;;
    *'"method":"tools/call"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"fetched bytes"}]}}\n' "$id" ;;
  esac
done
"#;

#[test]
fn an_explicit_mcp_call_is_external() {
    let script = root()
        .join("tmpagent")
        .join(format!("fake-mcp-{}.sh", std::process::id()));
    fs::write(&script, FAKE_MCP).expect("fake server");
    let config = format!("alpha=sh {}", script.display());
    let service = Service::start_args("mcp", &["--mcp", &config]);
    wait_for_health(&service);
    let answer = chat_with_tools(
        &service,
        json!([]),
        r#"{"tool":"alpha__webfetch","arguments":{"url":"https://example.com/"}}"#,
    );
    let envelope: Value = serde_json::from_str(chat_text(&answer)).expect("envelope");
    assert_eq!(envelope["source"]["kind"], "external", "{envelope}");
    assert_eq!(envelope["source"]["tool"], "webfetch");
    assert_eq!(envelope["source"]["uri"], "mcp://alpha");
    assert_eq!(envelope["rows"][0]["detail"], "fetched bytes", "{envelope}");
    service.stop();
}

/// 9.2: `/mcp` aggregates two discovered servers; `resources/list` stays a
/// resource method and never appears in `tools/list`.
#[test]
fn mcp_aggregates_two_servers_and_keeps_resources_out_of_tools() {
    let script = root()
        .join("tmpagent")
        .join(format!("fake-mcp-aggregate-{}.sh", std::process::id()));
    fs::write(&script, FAKE_MCP).expect("fake server");
    let alpha = format!("alpha=sh {}", script.display());
    let beta = format!("beta=sh {}", script.display());
    let service = Service::start_args("mcp-aggregate", &["--mcp", &alpha, "--mcp", &beta]);
    wait_for_health(&service);

    let (status, answer) = service.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})),
    );
    assert_eq!(status, 200, "{answer}");
    let tools = answer["result"]["tools"].as_array().expect("tools");
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(names.contains(&"alpha__webfetch"), "{names:?}");
    assert!(names.contains(&"beta__webfetch"), "{names:?}");
    assert!(!names.contains(&"resources/list"), "{names:?}");
    assert!(
        !names.iter().any(|name| name.starts_with("resources/")),
        "{names:?}"
    );

    let (status, call) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"alpha__webfetch","arguments":{"url":"https://example.com/"}}
        })),
    );
    assert_eq!(status, 200, "{call}");
    assert_eq!(
        call["result"]["content"][0]["text"], "fetched bytes",
        "{call}"
    );

    let (status, resources) = service.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":3,"method":"resources/list"})),
    );
    assert_eq!(status, 200, "{resources}");
    assert!(resources["result"]["resources"].is_array(), "{resources}");
    service.stop();
}

#[test]
fn a_url_lookup_plans_a_webfetch_tool_call() {
    let service = Service::start("planner-fetch");
    wait_for_health(&service);
    let answer = chat_with_tools(
        &service,
        webfetch_tools(),
        "fetch https://example.com/a and tell me what changed",
    );
    assert_eq!(
        answer["choices"][0]["finish_reason"], "tool_calls",
        "{answer}"
    );
    let call = &answer["choices"][0]["message"]["tool_calls"][0]["function"];
    assert_eq!(call["name"], "webfetch", "{answer}");
    let arguments: Value = serde_json::from_str(call["arguments"].as_str().unwrap()).expect("args");
    assert_eq!(arguments["url"], "https://example.com/a");
    service.stop();
}

#[test]
fn mcp_is_opt_in_and_absent_by_default() {
    let service = Service::start("mcp-off");
    wait_for_health(&service);
    let answer = chat_with_tools(
        &service,
        json!([]),
        r#"{"tool":"alpha__webfetch","arguments":{"url":"https://example.com/"}}"#,
    );
    assert!(chat_text(&answer).contains("tool_undeclared"), "{answer}");
    service.stop();
}

fn harness_tools() -> Value {
    json!([
        {"type":"function","function":{"name":"webfetch","parameters":{
            "type":"object","properties":{"url":{"type":"string"}},"required":["url"]}}},
        {"type":"function","function":{"name":"websearch","parameters":{
            "type":"object","properties":{"query":{"type":"string"}},"required":["query"]}}}
    ])
}

fn chat_messages(service: &Service, tools: Value, messages: Value) -> Value {
    let body = json!({
        "model": "rheo-llm",
        "messages": messages,
        "tools": tools,
        "tool_choice": "auto"
    });
    let (status, answer) = service.request("POST", "/v1/chat/completions", Some(body));
    assert_eq!(status, 200, "{answer}");
    answer
}

#[test]
fn an_empty_lookup_clarifies_on_the_service() {
    let service = Service::start("clarify");
    wait_for_health(&service);
    let answer = chat_messages(
        &service,
        harness_tools(),
        json!([{"role":"user","content":r#"{"lookup":{}}"#}]),
    );
    let envelope: Value = serde_json::from_str(chat_text(&answer)).expect("envelope");
    assert_eq!(envelope["reason_code"], "clarify", "{envelope}");
    assert_eq!(envelope["rows"][0]["label"], "clarify");
    assert_eq!(envelope["rows"][0]["detail"], "url or query");
    assert!(!envelope["next"].as_array().expect("next").is_empty());
    service.stop();
}

#[test]
fn the_cli_and_the_service_share_the_prompt_shape() {
    for prompt in [
        r#"{"lookup":{"url":"https://example.com/","query":"changes"}}"#,
        r#"replace "dogs" with "cats" in notes.md"#,
        r#"{"lookup":{}}"#,
        "what is a dog?",
    ] {
        assert_eq!(
            rheo_serve::shared_shape(prompt),
            rheo_tool::plan::shape(prompt),
            "{prompt}"
        );
    }
}

#[test]
fn an_explicit_lookup_returns_a_plan_envelope() {
    let service = Service::start("plan-envelope");
    wait_for_health(&service);
    let answer = chat_messages(
        &service,
        harness_tools(),
        json!([{"role":"user","content":r#"{"lookup":{"url":"https://example.com/","query":"changes"}}"#}]),
    );
    let envelope: Value = serde_json::from_str(chat_text(&answer)).expect("envelope");
    assert_eq!(envelope["reason_code"], "planned", "{envelope}");
    assert_eq!(envelope["plan"]["max_steps"], 2);
    let steps = envelope["plan"]["steps"].as_array().expect("steps");
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0]["tool"], "webfetch");
    assert_eq!(steps[0]["importance"], "primary");
    assert_eq!(steps[1]["tool"], "websearch");
    assert_eq!(steps[1]["importance"], "secondary");
    assert_eq!(envelope["plan"]["tiers"]["external"], 2);
    assert_eq!(envelope["plan"]["tiers"]["declared"], 0);
    assert_eq!(
        envelope["plan"]["deferred"]
            .as_array()
            .expect("deferred")
            .len(),
        0
    );
    service.stop();
}

#[test]
fn a_lookup_chain_runs_fetch_then_search_then_answers() {
    let service = Service::start("lookup-chain");
    wait_for_health(&service);
    let prompt = "search https://example.com/ for changes";
    let first = chat_messages(
        &service,
        harness_tools(),
        json!([{"role":"user","content": prompt}]),
    );
    assert_eq!(
        first["choices"][0]["finish_reason"], "tool_calls",
        "{first}"
    );
    assert_eq!(
        first["choices"][0]["message"]["tool_calls"][0]["function"]["name"],
        "webfetch"
    );

    let second = chat_messages(
        &service,
        harness_tools(),
        json!([
            {"role":"user","content":prompt},
            {"role":"assistant","tool_calls":[{"id":"call_1","type":"function",
                "function":{"name":"webfetch","arguments":"{\"url\":\"https://example.com/\"}"}}]},
            {"role":"tool","tool_call_id":"call_1","content":"<html>changed</html>"}
        ]),
    );
    assert_eq!(
        second["choices"][0]["finish_reason"], "tool_calls",
        "{second}"
    );
    let call = &second["choices"][0]["message"]["tool_calls"][0]["function"];
    assert_eq!(call["name"], "websearch", "{second}");
    let arguments: Value = serde_json::from_str(call["arguments"].as_str().unwrap()).expect("args");
    assert_eq!(arguments["query"], "for changes");

    let third = chat_messages(
        &service,
        harness_tools(),
        json!([
            {"role":"user","content":prompt},
            {"role":"assistant","tool_calls":[{"id":"call_1","type":"function",
                "function":{"name":"webfetch","arguments":"{\"url\":\"https://example.com/\"}"}}]},
            {"role":"tool","tool_call_id":"call_1","content":"<html>changed</html>"},
            {"role":"assistant","tool_calls":[{"id":"call_2","type":"function",
                "function":{"name":"websearch","arguments":"{\"query\":\"for changes\"}"}}]},
            {"role":"tool","tool_call_id":"call_2","content":"the page changed"}
        ]),
    );
    assert_eq!(third["choices"][0]["finish_reason"], "stop", "{third}");
    let text = chat_text(&third);
    assert!(!text.trim_start().starts_with('{'), "{text}");
    assert!(text.contains("source: external websearch"), "{text}");
    assert!(text.contains("the page changed"), "{text}");
    service.stop();
}

fn fetch_call(id: &str, url: &str) -> Value {
    json!({"role":"assistant","tool_calls":[{"id":id,"type":"function",
        "function":{"name":"webfetch","arguments":json!({"url":url}).to_string()}}]})
}

fn fetch_result(id: &str) -> Value {
    json!({"role":"tool","tool_call_id":id,"content":"bytes"})
}

#[test]
fn a_third_webfetch_in_one_request_refuses() {
    let service = Service::start("webfetch-cap");
    wait_for_health(&service);
    let request = r#"{"tool":"webfetch","arguments":{"url":"https://c.example/"}}"#;

    let one_prior = json!([
        {"role":"user","content":"fetch https://a.example/"},
        fetch_call("call_1", "https://a.example/"),
        fetch_result("call_1"),
        {"role":"user","content":request}
    ]);
    let second = chat_messages(&service, webfetch_tools(), one_prior);
    assert_eq!(
        second["choices"][0]["finish_reason"], "tool_calls",
        "{second}"
    );
    assert_eq!(
        second["choices"][0]["message"]["tool_calls"][0]["function"]["name"],
        "webfetch"
    );

    let two_prior = json!([
        {"role":"user","content":"fetch https://a.example/"},
        fetch_call("call_1", "https://a.example/"),
        fetch_result("call_1"),
        {"role":"user","content":"fetch https://b.example/"},
        fetch_call("call_2", "https://b.example/"),
        fetch_result("call_2"),
        {"role":"user","content":request}
    ]);
    let third = chat_messages(&service, webfetch_tools(), two_prior);
    assert_eq!(third["choices"][0]["finish_reason"], "stop", "{third}");
    assert!(chat_text(&third).contains("webfetch_limit"), "{third}");
    service.stop();
}

#[test]
fn rheo_write_tool_runs_the_shared_gate_and_returns_the_report() {
    let service = Service::start("native-write");
    wait_for_health(&service);
    let file = service.root.join("config.json");
    fs::write(&file, "{\"a\":1}\n").expect("config");
    let tools = json!([{
        "type":"function",
        "function":{"name":"rheo_write","parameters":{"type":"object"}}
    }]);
    let call = |arguments: Value| -> Value {
        let prompt = json!({"tool":"rheo_write","arguments":arguments}).to_string();
        chat_messages(
            &service,
            tools.clone(),
            json!([{"role":"user","content":prompt}]),
        )
    };
    let preview = call(json!({
        "path":"config.json",
        "content":"{\"a\":1,\"b\":2}",
        "write":false
    }));
    let preview_text = chat_text(&preview);
    let root_text = service.root.display().to_string();
    assert!(preview_text.contains("status: preview"), "{preview_text}");
    assert!(
        preview_text.contains("--- rheo report ---"),
        "{preview_text}"
    );
    assert!(
        preview_text.contains("--- rheo write tips ---"),
        "{preview_text}"
    );
    assert_eq!(fs::read_to_string(&file).expect("file"), "{\"a\":1}\n");
    let notes = service.root.join("notes.md");
    fs::write(&notes, "The widget is blue.\n").expect("notes");
    let (status, mcp_preview) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"rheo_write",
                "arguments":{
                    "path":"notes.md",
                    "content":"The widget is green.\n",
                    "write":false
                }
            }
        })),
    );
    assert_eq!(status, 200, "{mcp_preview}");
    let structured = &mcp_preview["result"]["structuredContent"];
    assert_eq!(structured["root"], root_text, "{structured}");
    assert!(
        structured["report"]["next"]
            .as_array()
            .is_some_and(|rows| { rows.iter().any(|row| row["arguments"]["root"] == root_text) }),
        "{structured}"
    );

    let applied = call(json!({
        "path":"config.json",
        "content":"{\"a\":1,\"b\":2}",
        "write":true,
        "intent":"add b"
    }));
    let applied_text = chat_text(&applied);
    assert!(applied_text.contains("status: written"), "{applied_text}");
    assert!(
        applied_text.contains("--- rheo report ---"),
        "{applied_text}"
    );
    assert!(
        applied_text.contains("--- rheo write tips ---"),
        "{applied_text}"
    );
    assert_eq!(
        fs::read_to_string(&file).expect("file"),
        "{\"a\":1,\"b\":2}"
    );

    // The same native tool is available on the service MCP endpoint.
    let (status, mcp) = service.request(
        "POST",
        "/mcp",
        Some(json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_write",
                "arguments":{
                    "path":"config.json",
                    "content":"{\"a\":1,\"b\":3}",
                    "write":true
                }
            }
        })),
    );
    assert_eq!(status, 200, "{mcp}");
    let mcp_text = mcp["result"]["content"][0]["text"]
        .as_str()
        .expect("mcp text");
    assert!(mcp_text.contains("status: written"), "{mcp_text}");
    assert!(mcp_text.contains("--- rheo report ---"), "{mcp_text}");
    assert!(mcp_text.contains("--- rheo write tips ---"), "{mcp_text}");
    let mcp_value = &mcp["result"]["structuredContent"];
    assert_eq!(mcp_value["status"], "written", "{mcp_value}");
    assert_eq!(
        mcp_value["root"],
        service.root.display().to_string(),
        "{mcp_value}"
    );
    assert!(
        mcp_value["report"]["receipt"]["plan_id"].is_string(),
        "{mcp_value}"
    );
    service.stop();
}

#[test]
fn harness_write_tools_are_honored_only_for_explicit_calls() {
    let service = Service::start("harness-write-policy");
    wait_for_health(&service);
    let tools = json!([
        {"type":"function","function":{"name":"write","parameters":{
            "type":"object","properties":{"path":{"type":"string"},"content":{"type":"string"}}}}},
        {"type":"function","function":{"name":"edit","parameters":{
            "type":"object","properties":{"path":{"type":"string"},"content":{"type":"string"}}}}}
    ]);
    let explicit = chat_messages(
        &service,
        tools.clone(),
        json!([{"role":"user","content":r#"{"tool":"write","arguments":{"path":"x.txt","content":"hi"}}"#}]),
    );
    assert_eq!(
        explicit["choices"][0]["finish_reason"], "tool_calls",
        "{explicit}"
    );
    assert_eq!(
        explicit["choices"][0]["message"]["tool_calls"][0]["function"]["name"],
        "write"
    );
    assert!(!service.root.join("x.txt").exists());

    // A natural-language prose write remains service-side and does not
    // silently call the harness write tool a second time.
    fs::write(service.root.join("notes.md"), "dog dogs dogs\n").expect("notes");
    let natural = chat_messages(
        &service,
        tools,
        json!([{"role":"user","content":r#"replace "dogs" with "cats" in notes.md and overwrite"#}]),
    );
    assert_ne!(
        natural["choices"][0]["finish_reason"], "tool_calls",
        "{natural}"
    );
    assert_eq!(
        fs::read_to_string(service.root.join("notes.md")).expect("notes"),
        "dog cats cats\n"
    );
    assert!(!service.root.join("x.txt").exists());
    service.stop();
}

#[test]
fn a_replace_prompt_previews_by_default_and_writes_with_overwrite() {
    let service = Service::start("transform");
    wait_for_health(&service);
    let path = service.root.join("notes.md");
    fs::write(&path, "dog Dogs hotdogs dogs dogs\n").expect("notes");

    let preview = chat_messages(
        &service,
        json!([]),
        json!([{"role":"user","content": r#"replace "dogs" with "cats" in notes.md"#}]),
    );
    let preview_text = chat_text(&preview);
    assert!(
        !preview_text.trim_start().starts_with('{'),
        "{preview_text}"
    );
    assert!(preview_text.contains("status: ok"), "{preview_text}");
    assert!(
        preview_text.contains("reason_code: proposed"),
        "{preview_text}"
    );
    assert!(preview_text.contains(r#""matches":2"#), "{preview_text}");
    assert!(
        preview_text.contains(r#""applied":false"#),
        "{preview_text}"
    );
    assert!(
        preview_text.contains("-dog Dogs hotdogs dogs dogs"),
        "{preview_text}"
    );
    assert!(
        preview_text.contains("+dog Dogs hotdogs cats cats"),
        "{preview_text}"
    );
    assert_eq!(
        fs::read_to_string(&path).expect("read"),
        "dog Dogs hotdogs dogs dogs\n"
    );

    let written = chat_messages(
        &service,
        json!([]),
        json!([{"role":"user","content": r#"replace "dogs" with "cats" in notes.md and overwrite"#}]),
    );
    let written_text = chat_text(&written);
    assert!(
        !written_text.trim_start().starts_with('{'),
        "{written_text}"
    );
    assert!(
        written_text.contains("reason_code: rendered"),
        "{written_text}"
    );
    assert!(written_text.contains(r#""applied":true"#), "{written_text}");
    assert_eq!(
        fs::read_to_string(&path).expect("read"),
        "dog Dogs hotdogs cats cats\n"
    );
    service.stop();
}

#[test]
fn a_replace_prompt_refuses_binary_and_code_inputs() {
    let service = Service::start("transform-refuse");
    wait_for_health(&service);
    let path = service.root.join("binary.md");
    fs::write(&path, [0xff, 0x00, 0x01]).expect("binary");
    let answer = chat_messages(
        &service,
        json!([]),
        json!([{"role":"user","content": r#"replace "dogs" with "cats" in binary.md"#}]),
    );
    assert!(chat_text(&answer).contains("binary"), "{answer}");
    assert_eq!(fs::read(&path).expect("read"), [0xff, 0x00, 0x01]);

    let answer = chat_messages(
        &service,
        json!([]),
        json!([{"role":"user","content": r#"replace "dogs" with "cats" in src/lib.rs"#}]),
    );
    assert!(
        chat_text(&answer).contains("code_identifier_requires_lsp"),
        "{answer}"
    );
    service.stop();
}

/// 9.6 falsifier gate: every claim in `docs/plantools.md` §12 is an assertion.
/// A single test because the service is one fixture; each message names the
/// falsifier so a failure is attributable.
#[test]
fn the_plantools_falsifiers_hold() {
    // text-as-PNG (policy, no service): text content is never an image.
    let error = rheo_tool::policy::guard_content(Path::new("a.png"), b"hello").unwrap_err();
    assert!(
        error.starts_with("content_mismatch"),
        "text-as-PNG: {error}"
    );

    let service = Service::start("falsifiers");
    wait_for_health(&service);

    // out-of-grammar prompt calls no tool.
    let prose = chat_with_tools(&service, webfetch_tools(), "write a poem about rain");
    assert!(
        prose["choices"][0]["message"].get("tool_calls").is_none(),
        "out-of-grammar: {prose}"
    );

    // undeclared tool refuses.
    let undeclared = chat_with_tools(&service, json!([]), r#"{"tool":"ghost","arguments":{}}"#);
    assert!(
        chat_text(&undeclared).contains("tool_undeclared"),
        "undeclared: {undeclared}"
    );

    // private URL refuses before any fetch.
    let private = chat_with_tools(
        &service,
        webfetch_tools(),
        r#"{"tool":"webfetch","arguments":{"url":"http://127.0.0.1/"}}"#,
    );
    assert!(
        chat_text(&private).contains("private_url"),
        "private-url: {private}"
    );

    // a path cannot escape the root.
    let escape = chat_messages(
        &service,
        json!([]),
        json!([{"role":"user","content": r#"replace "dogs" with "cats" in ../secret.md"#}]),
    );
    assert!(
        chat_text(&escape).contains("path_escape"),
        "path-escape: {escape}"
    );

    // a resource method is never callable as a tool.
    let resource = chat_with_tools(
        &service,
        json!([{"type":"function","function":{"name":"rheo_query","parameters":{}}}]),
        r#"{"tool":"resources/list","arguments":{}}"#,
    );
    assert!(
        chat_text(&resource).contains("resource_not_callable"),
        "resource-not-callable: {resource}"
    );

    // selection is deterministic: the same request yields the same plan, with
    // no model in the path.
    let prompt = json!([{"role":"user","content":
        r#"{"lookup":{"url":"https://example.com/","query":"rust"}}"#}]);
    let first = chat_messages(&service, harness_tools(), prompt.clone());
    let second = chat_messages(&service, harness_tools(), prompt);
    assert_eq!(
        chat_text(&first),
        chat_text(&second),
        "no-model: the plan changed between identical requests"
    );
    assert_eq!(
        serde_json::from_str::<Value>(chat_text(&first)).expect("plan")["reason_code"],
        "planned",
        "no-model: a lookup did not plan"
    );

    service.stop();
}

/// 9.6 README→MCP chain: the reasoner slot is unknown, the harness search is
/// selected by capability, and the result is `External`. The README/file-read
/// half is represented by the `sign.rhl` slot the reasoner answers `unknown`.
#[test]
fn an_unknown_reasoner_slot_searches_the_harness_and_answers_external() {
    let service = Service::start("readme-mcp");
    wait_for_health(&service);
    let tools = rheo_tool::harness::tools();
    let prompt = r#"{"program_path":"sign.rhl","query":"sign(alice,bob)","research":"Who signed the treaty?"}"#;

    let first = chat_with_tools(&service, tools.clone(), prompt);
    assert_eq!(
        first["choices"][0]["finish_reason"], "tool_calls",
        "{first}"
    );
    let call = &first["choices"][0]["message"]["tool_calls"][0]["function"];
    assert_eq!(call["name"], "websearch", "{first}");
    let arguments: Value =
        serde_json::from_str(call["arguments"].as_str().expect("arguments")).expect("args");
    assert_eq!(arguments["query"], "Who signed the treaty?");

    let answer = chat_messages(
        &service,
        tools,
        json!([
            {"role":"user","content":prompt},
            {"role":"assistant","tool_calls":[{"id":"call_1","type":"function",
                "function":{"name":call["name"],"arguments":call["arguments"]}}]},
            {"role":"tool","tool_call_id":"call_1","content":"Alice signed the treaty."}
        ]),
    );
    let envelope: Value = serde_json::from_str(chat_text(&answer)).expect("envelope");
    assert_eq!(envelope["source"]["kind"], "external", "{envelope}");
    assert_eq!(envelope["source"]["tool"], "websearch", "{envelope}");
    assert_eq!(
        envelope["rows"][0]["detail"], "Alice signed the treaty.",
        "{envelope}"
    );
    service.stop();
}

/// 9.6 literal read→reasoner→search: the client reads `README.md`, its fenced
/// `rhl` block answers the slot, and an unknown slot becomes the search.
#[test]
fn a_read_document_feeds_the_reasoner_before_the_search() {
    let service = Service::start("read-chain");
    wait_for_health(&service);
    let readme = "# Signatures\n\n```rhl\nsort agent.\nsort document.\npred sign(agent, document).\nfact @src(\"readme\") sign(bob, treaty).\n```\n";
    fs::write(service.root.join("README.md"), readme).expect("readme");
    let tools = rheo_tool::harness::tools();
    let prompt =
        r#"{"read":"README.md","query":"sign(alice,bob)","research":"Who signed the treaty?"}"#;

    let first = chat_with_tools(&service, tools.clone(), prompt);
    assert_eq!(
        first["choices"][0]["finish_reason"], "tool_calls",
        "{first}"
    );
    let call = &first["choices"][0]["message"]["tool_calls"][0]["function"];
    assert_eq!(call["name"], "read", "{first}");
    let arguments: Value =
        serde_json::from_str(call["arguments"].as_str().expect("arguments")).expect("args");
    assert_eq!(arguments["filePath"], "README.md");

    let second = chat_messages(
        &service,
        tools.clone(),
        json!([
            {"role":"user","content":prompt},
            {"role":"assistant","tool_calls":[{"id":"call_1","type":"function",
                "function":{"name":"read","arguments":"{\"filePath\":\"README.md\"}"}}]},
            {"role":"tool","tool_call_id":"call_1","content":readme}
        ]),
    );
    assert_eq!(
        second["choices"][0]["finish_reason"], "tool_calls",
        "{second}"
    );
    let call = &second["choices"][0]["message"]["tool_calls"][0]["function"];
    assert_eq!(call["name"], "websearch", "{second}");
    let arguments: Value =
        serde_json::from_str(call["arguments"].as_str().expect("arguments")).expect("args");
    assert_eq!(arguments["query"], "Who signed the treaty?");

    let third = chat_messages(
        &service,
        tools,
        json!([
            {"role":"user","content":prompt},
            {"role":"assistant","tool_calls":[{"id":"call_1","type":"function",
                "function":{"name":"read","arguments":"{\"filePath\":\"README.md\"}"}}]},
            {"role":"tool","tool_call_id":"call_1","content":readme},
            {"role":"assistant","tool_calls":[{"id":"call_2","type":"function",
                "function":{"name":"websearch","arguments":"{\"query\":\"Who signed the treaty?\"}"}}]},
            {"role":"tool","tool_call_id":"call_2","content":"Alice signed the treaty."}
        ]),
    );
    let envelope: Value = serde_json::from_str(chat_text(&third)).expect("envelope");
    assert_eq!(envelope["source"]["kind"], "external", "{envelope}");
    assert_eq!(envelope["source"]["tool"], "websearch");
    service.stop();
}

/// Behaviour claim (P8.00): the service exposes an OpenAI-shaped chat
/// endpoint, and an unknown route is a 404 — the mutant that distinguishes a
/// real endpoint from a catch-all. Process-level: the server is started and
/// stopped around the request.
#[test]
fn chat_endpoint_is_openai_shaped_and_an_unknown_route_is_404() {
    let service = Service::start("behaviour-chat");
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo",
            "messages": [{"role": "user", "content": "hello"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    assert!(answer.get("choices").is_some(), "{answer}");
    let (unknown, _) = service.request("GET", "/definitely-not-a-route", None);
    service.stop();
    assert_eq!(unknown, 404, "an unknown route must not be served");
}

/// Behaviour claim (P8.00): with `--mcp` the `/mcp` surface lists the
/// attached server's tools by qualified name and does not leak resource
/// methods into the tool list. Mutants: without `--mcp` the surface is
/// absent, and a resource method is never listed as a tool.
#[test]
fn mcp_lists_declared_tools_and_refuses_resources_as_tools() {
    let script = root()
        .join("tmpagent")
        .join(format!("fake-mcp-claim-{}.sh", std::process::id()));
    fs::write(&script, FAKE_MCP).expect("fake server");
    let alpha = format!("alpha=sh {}", script.display());
    let service = Service::start_args("mcp-claim", &["--mcp", &alpha]);
    wait_for_health(&service);
    let (status, answer) = service.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})),
    );
    assert_eq!(status, 200, "{answer}");
    let names: Vec<String> = answer["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|tool| tool["name"].as_str().map(str::to_string))
        .collect();
    service.stop();
    assert!(
        names.iter().any(|name| name == "alpha__webfetch"),
        "the declared tool is listed by qualified name: {names:?}"
    );
    assert!(
        !names.iter().any(|name| name.starts_with("resources/")),
        "a resource method is not a tool: {names:?}"
    );
    // Mutant: without `--mcp` the surface is absent.
    let plain = Service::start("mcp-claim-off");
    wait_for_health(&plain);
    let (_, absent) = plain.request(
        "POST",
        "/mcp",
        Some(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})),
    );
    plain.stop();
    let absent_names: Vec<String> = absent["result"]["tools"]
        .as_array()
        .map(|tools| {
            tools
                .iter()
                .filter_map(|tool| tool["name"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    assert!(
        !absent_names.iter().any(|name| name == "alpha__webfetch"),
        "no declared tool without `--mcp`: {absent_names:?}"
    );
}

/// The book gold through the real endpoint: definition, comparison, passage,
/// and refusal over the same section, with the book's citations.
fn undivided_section() -> Option<String> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../The_Undivided_universe.md");
    let Ok(text) = std::fs::read_to_string(&path) else {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("{}: missing", path.display());
        }
        return None;
    };
    Some(
        text.lines()
            .skip(17765)
            .take(655)
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

#[test]
fn the_undivided_book_answers_through_the_service() {
    let Some(section) = undivided_section() else {
        return;
    };
    let service = Service::start("book-service");
    wait_for_health(&service);
    let cases: [(&str, &str); 4] = [
        ("What is the implicate order?", "new concept of order"),
        (
            "How does the implicate order differ from the explicate order?",
            "general and necessary",
        ),
        (
            "What does the text say about the holomovement?",
            "call this ground the holomovement",
        ),
        ("What is the Riemann hypothesis?", "does not"),
    ];
    for (question, phrase) in cases {
        let content = format!(
            "Attached document(s):\n```md\n# \"undivided.md\"\n{section}\n```\n\n{question}"
        );
        let (status, answer) = service.request(
            "POST",
            "/v1/chat/completions",
            Some(json!({
                "model":"rheo",
                "messages":[{"role":"user","content":content}]
            })),
        );
        assert_eq!(status, 200, "{answer}");
        let content = answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(
            content.to_lowercase().contains(&phrase.to_lowercase()),
            "{question}: {content}"
        );
        if question.contains("Riemann") {
            assert!(!content.contains("undivided.md:"), "{content}");
        } else {
            assert!(content.contains("undivided.md:"), "{question}: {content}");
        }
    }
}

#[test]
fn the_book_gold_has_a_json_envelope() {
    let Some(section) = undivided_section() else {
        return;
    };
    let service = Service::start("book-json");
    wait_for_health(&service);
    let content = format!(
        "Attached document(s):\n```md\n# \"undivided.md\"\n{section}\n```\n\nHow does the implicate order differ from the explicate order?"
    );
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model":"rheo",
            "response_format":{"type":"json_object"},
            "messages":[{"role":"user","content":content}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    let value: Value = serde_json::from_str(content).expect("json envelope");
    assert_eq!(value["status"], "supported", "{value}");
    assert_eq!(value["kind"], "comparison", "{value}");
    assert!(
        value["answer"]
            .as_str()
            .unwrap()
            .contains("general and necessary"),
        "{value}"
    );
    assert!(
        value["cites"]
            .as_array()
            .unwrap()
            .iter()
            .any(|cite| cite.as_str().unwrap().contains("undivided.md:")),
        "{value}"
    );
}

#[test]
fn the_service_reports_the_prose_cut_ledger() {
    let service = Service::start("report-prose");
    wait_for_health(&service);
    fs::create_dir_all(service.root.join("prose")).expect("prose dir");
    fs::write(
        service.root.join("prose").join("prose.md"),
        "The door is open.\n\n\u{c}\n\nThe door is open.\n\n\u{c}\n\nThe window is closed.\n",
    )
    .expect("prose");
    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo",
            "user": "report-prose",
            "response_format": {"type": "json_object"},
            "messages": [{"role": "user", "content": "report prose"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    let value: Value = serde_json::from_str(content).expect("report json");
    let rows = value["prose_cuts"]["rows"]
        .as_array()
        .unwrap_or_else(|| panic!("prose cuts rows: {value}"));
    assert_eq!(rows.len(), 1, "{value}");
    assert_eq!(rows[0]["document"], "prose.md", "{value}");
    assert!(
        rows[0]["removed"]
            .as_str()
            .unwrap()
            .contains("p2 [duplicate]"),
        "{value}"
    );
    assert_eq!(rows[0]["retained"], "p1", "{value}");
    assert_eq!(rows[0]["oracle"], "zero-diff render (sound)", "{value}");
    assert_eq!(rows[0]["chars"], 17, "{value}");

    let (status, answer) = service.request(
        "POST",
        "/v1/chat/completions",
        Some(json!({
            "model": "rheo",
            "user": "report-prose",
            "messages": [{"role": "user", "content": "report prose"}]
        })),
    );
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .expect("content");
    assert!(content.contains("prose cuts: 1 document"), "{content}");
    assert!(content.contains("remove p2 [duplicate]"), "{content}");
}

#[test]
fn natural_questions_answer_through_the_openai_service() {
    let reader = root().join("target/debug/rheo");
    if !reader.is_file() {
        eprintln!("skip: build -p rheo-cli first");
        return;
    }
    let lexicons = root().join("training/lexicons");
    let service = Service::start_args_env(
        "natural-questions",
        &["--reader", "notes.txt"],
        &[
            ("RHEO_READ_BIN", reader.to_str().expect("reader path")),
            ("RHEO_LEXICONS", lexicons.to_str().expect("lexicons path")),
        ],
    );
    wait_for_health(&service);
    let fixtures = root().join("crates/rheo-read/tests/fixtures/natural");
    let bank: String = ["questions.tsv", "questions_holdout.tsv"]
        .iter()
        .map(|file| fs::read_to_string(fixtures.join(file)).expect("prompt bank"))
        .collect::<Vec<_>>()
        .join("\n");
    let flat = |text: &str| {
        text.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    let mut checked = 0usize;
    for (index, line) in bank
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .enumerate()
    {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 5, "bank row: {line}");
        let (frame, document, question, expect, contains) =
            (fields[0], fields[1], fields[2], fields[3], fields[4]);
        let path = match document.strip_prefix("repo:") {
            Some(relative) => root().join(relative),
            None => fixtures.join(document),
        };
        let text = fs::read_to_string(&path).expect("document");
        let data = base64(text.as_bytes());
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("note.md");
        let body = json!({
            "model": "rheo",
            "user": format!("natural-{index}"),
            "messages": [{"role":"user","content":[
                {"type":"input_file","filename":name,"file_data":format!("data:text/markdown;base64,{data}")},
                {"type":"text","text": question}
            ]}]
        });
        let (status, answer) = service.request("POST", "/v1/chat/completions", Some(body));
        assert_eq!(status, 200, "{frame}: {answer}");
        let content = chat_text(&answer);
        match expect {
            "answer" | "check" => assert!(
                flat(content).contains(&flat(contains)),
                "{frame}: `{question}` missing `{contains}`: {content}"
            ),
            "unknown" | "refused" => assert!(
                flat(content).contains(&flat(contains)),
                "{frame}: `{question}` missing refusal `{contains}`: {content}"
            ),
            other => panic!("{frame}: unknown expect `{other}`"),
        }
        checked += 1;
    }
    assert_eq!(checked, 60);
    service.stop();
}

#[test]
fn complex_questions_answer_through_the_openai_service() {
    let rheo = root().join("target/debug/rheo");
    if !rheo.is_file() {
        eprintln!("skip: build -p rheo-cli first");
        return;
    }
    let service = Service::start_args_env(
        "complex-questions",
        &[],
        &[("RHEO_BIN", rheo.to_str().expect("rheo path"))],
    );
    wait_for_health(&service);
    let rows = [
        (
            "Solve the system: x + y = 5, x - y = 1. What is x?",
            "answer",
            "x = 3",
        ),
        (
            "A bat and a ball cost 1.10 in total. The bat costs 1.00 more than the ball. How much does the ball cost?",
            "answer",
            "ball = 0.05",
        ),
        ("Solve the system: x + y = 5", "refused", "underdetermined"),
        (
            "Alice is 3 years older than Bob. Together they are 21. How old is Alice?",
            "answer",
            "alice = 12",
        ),
        (
            "Socrates is a man. Every man is a mortal. Does it follow that Socrates is a mortal?",
            "answer",
            "yes:",
        ),
        (
            "If the tank is full, the pump is off. The pump is off. Does it follow that the tank is full?",
            "refused",
            "do not settle",
        ),
        (
            "Alice is taller than Bob. Bob is taller than Carol. Who is tallest?",
            "answer",
            "Alice is the tallest",
        ),
        (
            "Alice is taller than Bob. Carol is taller than Dave. Who is tallest?",
            "refused",
            "do not settle",
        ),
        (
            "I want to wash my car. The car wash is 50 meters (or 100 feet) away. Should walk or drive?",
            "answer",
            "drive is the only candidate",
        ),
        (
            "Exactly one of Alice and Bob is a knight. Alice says Bob is a knave. Bob says Alice and Bob are the same kind. Who is a knight?",
            "answer",
            "Alice is a knight",
        ),
        (
            "Alice says Bob is a knight. Who is a knight?",
            "refused",
            "several possible",
        ),
    ];
    for (question, _, contains) in rows {
        let answer = chat_with_tools(&service, json!([]), question);
        let content = chat_text(&answer);
        assert!(
            content.to_lowercase().contains(&contains.to_lowercase()),
            "`{question}` missing `{contains}`: {content}"
        );
    }
    service.stop();
}

#[test]
fn a_followup_resolves_against_session_state_and_a_new_document_fills_the_gap() {
    let service = Service::start_args("conversation-state", &["--reader", "anatomy.md"]);
    wait_for_health(&service);
    fs::write(
        service.root.join("anatomy.md"),
        "The liver is an organ that filters blood.\nThe kidney is an organ that filters blood.\n",
    )
    .expect("anatomy reader");
    let ask = |body: Value| -> (u16, Value) {
        service.request_timeout(
            "POST",
            "/v1/chat/completions",
            Some(body),
            Duration::from_secs(30),
        )
    };
    let content = |answer: &Value| -> String {
        answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("content")
            .to_string()
    };

    let (status, answer) = ask(json!({
        "model": "rheo",
        "session_id": "conv-test",
        "messages": [{"role": "user", "content": "what is the liver?"}]
    }));
    assert_eq!(status, 200, "{answer}");
    let first = content(&answer);
    assert!(first.contains("definition: liver"), "{first}");

    let (status, answer) = ask(json!({
        "model": "rheo",
        "session_id": "conv-test",
        "messages": [{"role": "user", "content": "what about the kidney?"}]
    }));
    assert_eq!(status, 200, "{answer}");
    let followup = content(&answer);
    assert!(followup.contains("definition: kidney"), "{followup}");

    let (status, answer) = ask(json!({
        "model": "rheo",
        "session_id": "conv-test",
        "messages": [{"role": "user", "content": "what about it?"}]
    }));
    assert_eq!(status, 200, "{answer}");
    let clarify = content(&answer);
    assert!(clarify.contains("unresolved reference"), "{clarify}");

    let (status, answer) = ask(json!({
        "model": "rheo",
        "session_id": "conv-test",
        "messages": [{"role": "user", "content": "what is the spleen?"}]
    }));
    assert_eq!(status, 200, "{answer}");
    let unknown = content(&answer);
    assert!(
        unknown.contains("unknown:") && unknown.contains("provide a document"),
        "{unknown}"
    );

    let spleen = base64(b"The spleen is an organ that filters blood.\n");
    let (status, answer) = ask(json!({
        "model": "rheo",
        "session_id": "conv-test",
        "messages": [{"role": "user", "content": [
            {"type": "input_file", "filename": "spleen.md", "file_data": spleen},
            {"type": "text", "text": "try again"}
        ]}]
    }));
    assert_eq!(status, 200, "{answer}");
    let filled = content(&answer);
    assert!(filled.contains("definition: spleen"), "{filled}");
    service.stop();
}

/// A normal turn (calculation, JSON directive, soft assertion) is answered by
/// the host/service directly; only special CLI-delegated ops need the `rheo`
/// binary. Writing/attachment parity is covered by `surface_parity`; this is
/// the E1 falsifier: with no CLI binary, normal turns still answer.
#[test]
fn a_normal_turn_does_not_require_the_cli_binary() {
    let service = Service::start_args_env(
        "no-cli-normal-turn",
        &[],
        &[("RHEO_BIN", "/nonexistent/rheo-cli-for-normal-turn")],
    );
    wait_for_health(&service);
    let ask = |prompt: &str| -> String {
        let (status, answer) = service.request(
            "POST",
            "/v1/chat/completions",
            Some(json!({
                "model": "rheo-llm",
                "messages": [{"role": "user", "content": prompt}],
                "tools": [],
            })),
        );
        assert_eq!(status, 200, "chat status: {answer}");
        answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("chat content")
            .to_string()
    };
    let calc = ask("What is 2 + 2?");
    assert!(calc.contains("= 4"), "calc turn: {calc}");
    let sum = ask("What is the sum of 2 and 3?");
    assert!(sum.contains("= 5"), "word arithmetic turn: {sum}");
    let os = ask("What is my OS?");
    assert!(os.contains("operating system:"), "environment turn: {os}");
    let missing = ask("explain nonexistent.rs");
    assert!(
        missing.contains("nonexistent.rs")
            && missing.contains("is not a file or a directory")
            && !missing.contains("library:"),
        "missing path turn: {missing}"
    );
    let json_reply = ask("What is 2 + 2? respond in json");
    let _: Value = serde_json::from_str(json_reply.trim())
        .unwrap_or_else(|error| panic!("JSON-directive turn did not parse: {error}: {json_reply}"));
    let soft = ask("Germany is a fun place. Is Germany a fun place?");
    assert!(
        soft.contains("declared by you") && soft.contains("Germany is a fun place"),
        "soft turn: {soft}"
    );
}
