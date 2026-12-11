//! The prose transform is one certificate on the CLI and the service: same
//! parse, same spans, same hashes, same envelope. A drift on either side fails
//! one equality.

#![cfg(unix)]

use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const PROMPT: &str = r#"replace "dogs" with "cats" in notes.md"#;
const WRITE: &str = r#"replace "dogs" with "cats" in notes.md and overwrite"#;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-transform-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("port");
    listener.local_addr().expect("addr").port()
}

fn health(bind: &str) -> bool {
    let Ok(mut stream) = TcpStream::connect(bind) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
    let _ = stream.write_all(
        format!("GET /health HTTP/1.1\r\nHost: {bind}\r\nConnection: close\r\n\r\n").as_bytes(),
    );
    let mut response = String::new();
    let _ = stream.read_to_string(&mut response);
    response.starts_with("HTTP/1.1 200")
}

fn wait_for_health(bind: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if health(bind) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("service did not become healthy at {bind}");
}

fn chat_raw(bind: &str, prompt: &str, tools: Value) -> Value {
    let body = json!({
        "model": "rheo-llm",
        "messages": [{"role": "user", "content": prompt}],
        "tools": tools,
    })
    .to_string();
    let mut stream = TcpStream::connect(bind).expect("connect");
    let request = format!(
        "POST /v1/chat/completions HTTP/1.1\r\nHost: {bind}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).expect("write");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("read");
    let body = response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body)
        .unwrap_or(&response);
    serde_json::from_str(body).expect("json")
}

fn chat(bind: &str, prompt: &str, tools: Value) -> Value {
    let value = chat_raw(bind, prompt, tools);
    serde_json::from_str(
        value["choices"][0]["message"]["content"]
            .as_str()
            .expect("content"),
    )
    .expect("envelope")
}

fn run_cli(dir: &Path, prompt: &str) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--root"])
        .arg(dir)
        .args(["--json", prompt])
        .output()
        .expect("cli");
    assert!(
        output.status.success(),
        "cli failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("cli json")
}

#[test]
fn the_cli_and_the_service_emit_the_same_transform_envelope() {
    let dir = scratch("parity");
    fs::write(dir.join("notes.md"), "dog Dogs hotdogs dogs dogs\n").expect("notes");
    let port = free_port();
    let bind = format!("127.0.0.1:{port}");
    let state = dir.join("state");
    let log = dir.join("serve.log");
    let started = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_LIBRARY_DIR", dir.join("library"))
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
        "start failed: {}{}",
        String::from_utf8_lossy(&started.stdout),
        String::from_utf8_lossy(&started.stderr)
    );
    wait_for_health(&bind);

    // Preview: both surfaces propose and neither writes.
    let service_preview = chat(&bind, PROMPT, json!([]));
    assert_eq!(
        service_preview["reason_code"], "proposed",
        "{service_preview}"
    );
    assert_eq!(
        fs::read_to_string(dir.join("notes.md")).expect("service preview file"),
        "dog Dogs hotdogs dogs dogs\n"
    );
    let cli_preview = run_cli(&dir, PROMPT);
    assert_eq!(cli_preview, service_preview);
    assert_eq!(
        fs::read_to_string(dir.join("notes.md")).expect("cli preview file"),
        "dog Dogs hotdogs dogs dogs\n"
    );

    // Write: both surfaces apply the same spans and cite the same certificate.
    let service_write = chat(&bind, WRITE, json!([]));
    assert_eq!(service_write["reason_code"], "rendered", "{service_write}");
    assert_eq!(
        fs::read_to_string(dir.join("notes.md")).expect("service write file"),
        "dog Dogs hotdogs cats cats\n"
    );
    fs::write(dir.join("notes.md"), "dog Dogs hotdogs dogs dogs\n").expect("reset");
    let cli_write = run_cli(&dir, WRITE);
    assert_eq!(cli_write, service_write);
    assert_eq!(
        fs::read_to_string(dir.join("notes.md")).expect("cli write file"),
        "dog Dogs hotdogs cats cats\n"
    );

    let _ = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["serve", "stop", "--bind", &bind, "--state-dir"])
        .arg(&state)
        .status();
    let _ = fs::remove_dir_all(Path::new(&dir));
}

#[test]
fn the_cli_refuses_binary_and_code_inputs() {
    let dir = scratch("refuse");
    fs::write(dir.join("binary.md"), [0xff, 0x00, 0x01]).expect("binary");

    let binary = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--root"])
        .arg(&dir)
        .args(["--json", r#"replace "dogs" with "cats" in binary.md"#])
        .output()
        .expect("cli");
    assert_eq!(binary.status.code(), Some(2));
    let refusal: Value = serde_json::from_slice(&binary.stdout).expect("json");
    assert_eq!(refusal["reason_code"], "binary", "{refusal}");
    assert_eq!(
        fs::read(dir.join("binary.md")).expect("read"),
        [0xff, 0x00, 0x01]
    );

    let code = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--root"])
        .arg(&dir)
        .args(["--json", r#"replace "dogs" with "cats" in src/lib.rs"#])
        .output()
        .expect("cli");
    assert_eq!(code.status.code(), Some(2));
    let refusal: Value = serde_json::from_slice(&code.stdout).expect("json");
    assert_eq!(
        refusal["reason_code"], "code_identifier_requires_lsp",
        "{refusal}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_cli_and_the_service_emit_the_same_plan_envelope() {
    let dir = scratch("plan-parity");
    let port = free_port();
    let bind = format!("127.0.0.1:{port}");
    let state = dir.join("state");
    let started = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_LIBRARY_DIR", dir.join("library"))
        .args(["serve", "start", "--bind", &bind, "--root"])
        .arg(&dir)
        .arg("--state-dir")
        .arg(&state)
        .arg("--log")
        .arg(dir.join("serve.log"))
        .args(["--no-library"])
        .stdin(Stdio::null())
        .output()
        .expect("serve start");
    assert!(
        started.status.success(),
        "start failed: {}{}",
        String::from_utf8_lossy(&started.stdout),
        String::from_utf8_lossy(&started.stderr)
    );
    wait_for_health(&bind);

    let prompt = r#"{"lookup":{"url":"https://example.com/","query":"changes"}}"#;
    let service = chat(&bind, prompt, rheo_tool::harness::tools());
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--json", prompt])
        .output()
        .expect("cli");
    let clarify = r#"{"lookup":{}}"#;
    let service_clarify = chat(&bind, clarify, rheo_tool::harness::tools());
    let clarify_output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--json", clarify])
        .output()
        .expect("cli clarify");
    let _ = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["serve", "stop", "--bind", &bind, "--state-dir"])
        .arg(&state)
        .status();
    assert!(
        output.status.success(),
        "cli failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cli: Value = serde_json::from_slice(&output.stdout).expect("cli json");
    assert_eq!(cli, service);
    assert_eq!(service["plan"]["steps"][0]["tool"], "webfetch");
    assert_eq!(service["plan"]["steps"][1]["tool"], "websearch");
    assert!(
        clarify_output.status.success(),
        "cli clarify failed: {}",
        String::from_utf8_lossy(&clarify_output.stderr)
    );
    let cli_clarify: Value =
        serde_json::from_slice(&clarify_output.stdout).expect("cli clarify json");
    assert_eq!(cli_clarify, service_clarify);
    assert_eq!(service_clarify["reason_code"], "clarify");
    let _ = fs::remove_dir_all(Path::new(&dir));
}

#[test]
fn the_cli_clarifies_an_empty_lookup() {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--json", r#"{"lookup":{}}"#])
        .output()
        .expect("cli");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let envelope: Value = serde_json::from_slice(&output.stdout).expect("json");
    assert_eq!(envelope["reason_code"], "clarify", "{envelope}");
    assert_eq!(envelope["rows"][0]["label"], "clarify");
    assert_eq!(envelope["rows"][0]["detail"], "url or query");
    assert!(!envelope["next"].as_array().expect("next").is_empty());
}

#[test]
fn the_cli_and_the_service_select_the_same_tool_call() {
    let dir = scratch("call-parity");
    let port = free_port();
    let bind = format!("127.0.0.1:{port}");
    let state = dir.join("state");
    let started = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_LIBRARY_DIR", dir.join("library"))
        .args(["serve", "start", "--bind", &bind, "--root"])
        .arg(&dir)
        .arg("--state-dir")
        .arg(&state)
        .arg("--log")
        .arg(dir.join("serve.log"))
        .args(["--no-library"])
        .stdin(Stdio::null())
        .output()
        .expect("serve start");
    assert!(
        started.status.success(),
        "start failed: {}{}",
        String::from_utf8_lossy(&started.stdout),
        String::from_utf8_lossy(&started.stderr)
    );
    wait_for_health(&bind);

    let prompt = r#"{"tool":"websearch","arguments":{"query":"rust"}}"#;
    let service = chat_raw(&bind, prompt, rheo_tool::harness::tools());
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--json", prompt])
        .output()
        .expect("cli");
    let _ = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["serve", "stop", "--bind", &bind, "--state-dir"])
        .arg(&state)
        .status();
    assert!(
        output.status.success(),
        "cli failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cli: Value = serde_json::from_slice(&output.stdout).expect("cli call");
    let function = &service["choices"][0]["message"]["tool_calls"][0]["function"];
    assert_eq!(cli["tool"], function["name"], "{service}");
    let arguments: Value =
        serde_json::from_str(function["arguments"].as_str().expect("arguments")).expect("args");
    assert_eq!(cli["arguments"], arguments);
    let _ = fs::remove_dir_all(Path::new(&dir));
}

/// A one-shot HTTP server standing in for the agent's fetch. The URL Rheo is
/// given is public; the bytes are local, so this is a synthetic byte source,
/// not a claim about the network identity.
fn fake_server(body: &'static str) -> (String, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("fake server");
    let address = listener.local_addr().expect("address");
    let handle = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept");
        let mut request = [0u8; 1024];
        let _ = stream.read(&mut request);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(response.as_bytes()).expect("write");
    });
    (format!("http://{address}/a.html"), handle)
}

fn fetch(address: &str) -> String {
    let authority = address
        .strip_prefix("http://")
        .expect("http")
        .split('/')
        .next()
        .expect("authority");
    let mut stream = TcpStream::connect(authority).expect("connect");
    stream
        .write_all(
            format!("GET /a.html HTTP/1.1\r\nHost: {authority}\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .expect("request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("read");
    response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
        .expect("body")
}

#[test]
fn the_cli_and_the_service_write_the_same_download() {
    let (address, server) = fake_server("<h1>hi</h1>");
    let body = fetch(&address);
    server.join().expect("server");

    let dir = scratch("download-parity");
    let port = free_port();
    let bind = format!("127.0.0.1:{port}");
    let state = dir.join("state");
    let started = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_LIBRARY_DIR", dir.join("library"))
        .args(["serve", "start", "--bind", &bind, "--root"])
        .arg(&dir)
        .arg("--state-dir")
        .arg(&state)
        .arg("--log")
        .arg(dir.join("serve.log"))
        .args(["--no-library"])
        .stdin(Stdio::null())
        .output()
        .expect("serve start");
    assert!(
        started.status.success(),
        "start failed: {}{}",
        String::from_utf8_lossy(&started.stdout),
        String::from_utf8_lossy(&started.stderr)
    );
    wait_for_health(&bind);

    let prompt = json!({
        "tool": "download",
        "arguments": {
            "url": "https://example.com/a.html",
            "filePath": "a.html",
            "content": body,
        }
    })
    .to_string();

    let cli_output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--root"])
        .arg(&dir)
        .args(["--json", &prompt])
        .output()
        .expect("cli");
    assert!(
        cli_output.status.success(),
        "cli failed: {}",
        String::from_utf8_lossy(&cli_output.stderr)
    );
    let cli: Value = serde_json::from_slice(&cli_output.stdout).expect("cli envelope");
    assert_eq!(cli["source"]["kind"], "external", "{cli}");
    assert_eq!(cli["source"]["tool"], "download");
    assert_eq!(
        fs::read_to_string(dir.join("a.html")).expect("cli file"),
        "<h1>hi</h1>"
    );
    fs::remove_file(dir.join("a.html")).expect("reset");

    let service = chat(&bind, &prompt, rheo_tool::harness::tools());
    let _ = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["serve", "stop", "--bind", &bind, "--state-dir"])
        .arg(&state)
        .status();
    assert_eq!(cli, service);
    assert_eq!(
        fs::read_to_string(dir.join("a.html")).expect("service file"),
        "<h1>hi</h1>"
    );
    let _ = fs::remove_dir_all(Path::new(&dir));
}

/// Phase 10.5: the CLI and the service emit the same spec changelog for a
/// fixed document/project fixture, and `and save` refuses an unproven
/// generation with no file write.
#[test]
fn the_cli_and_the_service_emit_the_same_spec_changelog() {
    let dir = scratch("spec-parity");
    fs::create_dir_all(dir.join("docs")).expect("docs");
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"spec-parity\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    fs::write(
        dir.join("docs/whitepaper.md"),
        "# Spec\n\nEvery public function must have a test.\n",
    )
    .expect("spec");
    fs::write(dir.join("src/lib.rs"), "pub fn f() {}\n").expect("lib");

    let port = free_port();
    let bind = format!("127.0.0.1:{port}");
    let state = dir.join("state");
    let started = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_LIBRARY_DIR", dir.join("library"))
        .env("RHEO_BIN", env!("CARGO_BIN_EXE_rheo"))
        .args(["serve", "start", "--bind", &bind, "--root"])
        .arg(&dir)
        .arg("--state-dir")
        .arg(&state)
        .arg("--log")
        .arg(dir.join("serve.log"))
        .args(["--no-library"])
        .stdin(Stdio::null())
        .output()
        .expect("serve start");
    assert!(
        started.status.success(),
        "start failed: {}{}",
        String::from_utf8_lossy(&started.stdout),
        String::from_utf8_lossy(&started.stderr)
    );
    wait_for_health(&bind);

    let prompt = "Does the code match whitepaper?";
    let service = chat(&bind, prompt, rheo_tool::harness::tools());
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--root"])
        .arg(&dir)
        .args(["--json", prompt])
        .output()
        .expect("cli");
    let save_prompt = "Does the code match whitepaper? and save";
    let service_save = chat(&bind, save_prompt, rheo_tool::harness::tools());
    let _ = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["serve", "stop", "--bind", &bind, "--state-dir"])
        .arg(&state)
        .status();

    assert!(
        output.status.success(),
        "cli failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cli: Value = serde_json::from_slice(&output.stdout).expect("cli json");
    assert_eq!(cli, service);
    assert_eq!(service["status"], "preview");
    assert_eq!(service["proposals"]["generate"], 1);
    assert_eq!(service_save["status"], "refused");
    assert_eq!(service_save["refusal"]["code"], "oracle");
    assert_eq!(
        fs::read_to_string(dir.join("src/lib.rs")).expect("lib"),
        "pub fn f() {}\n"
    );
    let _ = fs::remove_dir_all(&dir);
}
