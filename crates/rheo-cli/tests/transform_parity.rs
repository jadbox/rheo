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
    let _ = stream.write_all(format!("GET /health HTTP/1.1\r\nHost: {bind}\r\nConnection: close\r\n\r\n").as_bytes());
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

fn chat(bind: &str, prompt: &str) -> Value {
    let body = json!({
        "model": "rheo-llm",
        "messages": [{"role": "user", "content": prompt}],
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
    let value: Value = serde_json::from_str(body).expect("json");
    serde_json::from_str(
        value["choices"][0]["message"]["content"]
            .as_str()
            .expect("content"),
    )
    .expect("envelope")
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

    let service = chat(&bind, PROMPT);
    assert_eq!(fs::read_to_string(dir.join("notes.md")).expect("service file"), "dog Dogs hotdogs cats cats\n");

    // Reset the file so the CLI plans over the same bytes.
    fs::write(dir.join("notes.md"), "dog Dogs hotdogs dogs dogs\n").expect("reset");

    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "--root"])
        .arg(&dir)
        .args(["--json", PROMPT])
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
    let cli: Value = serde_json::from_slice(&output.stdout).expect("cli json");
    assert_eq!(cli, service);
    assert_eq!(
        fs::read_to_string(dir.join("notes.md")).expect("cli file"),
        "dog Dogs hotdogs cats cats\n"
    );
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
    assert_eq!(fs::read(dir.join("binary.md")).expect("read"), [0xff, 0x00, 0x01]);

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
