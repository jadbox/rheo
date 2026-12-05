//! P2 8.1: one document query returns the same outer envelope on the CLI and
//! the service. The two surfaces share the fake reader, the fixture, and the
//! key contract, so a drift on either side fails one assertion.

#![cfg(unix)]

use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const ENVELOPE: &str = include_str!("../../rheo-effect/tests/fixtures/parity-envelope.json");

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-envelope-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

/// The reader is the one writer of the envelope; the fake keeps the test
/// independent of the lexicon and the corpus.
fn fake_reader(dir: &Path) -> PathBuf {
    let fake = dir.join("rheo-read");
    let script = format!(
        "#!/bin/sh\ncase \"$*\" in *--json*) printf '%s\\n' '{ENVELOPE}' ;; *) printf 'reader answer\\n' ;; esac\n"
    );
    fs::write(&fake, script).expect("script");
    let mut permissions = fs::metadata(&fake).expect("metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&fake, permissions).expect("chmod");
    fake
}

fn keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .expect("an envelope object")
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

fn expected_keys() -> Vec<String> {
    let mut keys: Vec<String> = rheo_effect::ENVELOPE_KEYS
        .iter()
        .map(|key| key.to_string())
        .collect();
    keys.sort();
    keys
}

fn cli_envelope(dir: &Path, fake: &Path, document: &Path) -> Value {
    let prompt = format!("@{} who was possessed?", document.display());
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root())
        .env("RHEO_READ_BIN", fake)
        .args(["ask", &prompt, "--json"])
        .output()
        .expect("rheo runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|_| panic!("not one envelope from {}: {stdout}", dir.display()))
}

#[test]
fn the_cli_returns_the_shared_outer_envelope() {
    let dir = scratch("cli");
    let document = dir.join("note.md");
    fs::write(&document, "# Note\n\nThe pump is off.\n").expect("doc");
    let fake = fake_reader(&dir);

    let value = cli_envelope(&dir, &fake, &document);
    assert_eq!(keys(&value), expected_keys(), "{value}");
    assert_eq!(value["status"], "ok", "{value}");
    assert_eq!(value["rows"][0]["detail"], "three deaths", "{value}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_cli_and_the_service_return_the_same_envelope() {
    let dir = scratch("pair");
    let document = dir.join("note.md");
    fs::write(&document, "# Note\n\nThe pump is off.\n").expect("doc");
    let fake = fake_reader(&dir);
    let library = dir.join("library");
    fs::create_dir_all(&library).expect("library");
    let state = dir.join("state");

    let probe = TcpListener::bind("127.0.0.1:0").expect("free port");
    let bind = probe.local_addr().expect("addr").to_string();
    drop(probe);

    let started = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_READ_BIN", &fake)
        .env("RHEO_LEXICONS", root().join("training/lexicons"))
        .args(["serve", "start", "--bind", &bind, "--root"])
        .arg(&dir)
        .arg("--state-dir")
        .arg(&state)
        .arg("--log")
        .arg(dir.join("serve.log"))
        .args(["--reader", "note.md"])
        .stdin(Stdio::null())
        .output()
        .expect("serve start");
    assert!(
        started.status.success(),
        "start failed: {}{}",
        String::from_utf8_lossy(&started.stdout),
        String::from_utf8_lossy(&started.stderr)
    );

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut healthy = false;
    while Instant::now() < deadline {
        if TcpStream::connect(&bind).is_ok() {
            healthy = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    let (status, answer) = if healthy {
        post_json(
            &bind,
            "/v1/chat/completions",
            json!({
                "model": "rheo-llm",
                "response_format": {"type": "json_object"},
                "messages": [{"role": "user", "content": "who was possessed?"}]
            }),
        )
    } else {
        (0, Value::Null)
    };

    let stopped = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["serve", "stop", "--bind", &bind, "--state-dir"])
        .arg(&state)
        .status();
    let _ = stopped;
    let _ = fs::remove_dir_all(&dir);

    assert!(healthy, "the service did not start");
    assert_eq!(status, 200, "{answer}");
    let content = answer["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or_else(|| panic!("no content: {answer}"));
    let service: Value =
        serde_json::from_str(content).unwrap_or_else(|_| panic!("not one envelope: {content}"));

    let dir = scratch("pair-cli");
    let document = dir.join("note.md");
    fs::write(&document, "# Note\n\nThe pump is off.\n").expect("doc");
    let fake = fake_reader(&dir);
    let cli = cli_envelope(&dir, &fake, &document);
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(keys(&cli), expected_keys(), "{cli}");
    assert_eq!(keys(&service), keys(&cli), "service: {service}\ncli: {cli}");
    assert_eq!(
        service["rows"][0]["detail"],
        cli["rows"][0]["detail"],
        "service: {service}\ncli: {cli}"
    );
    assert_eq!(cli["rows"][0]["detail"], "three deaths", "{cli}");
}

fn post_json(bind: &str, path: &str, body: Value) -> (u16, Value) {
    let mut stream = TcpStream::connect(bind).expect("connect");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("read timeout");
    let body = serde_json::to_vec(&body).expect("body");
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {bind}\r\nConnection: close\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(request.as_bytes()).expect("write headers");
    stream.write_all(&body).expect("write body");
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
