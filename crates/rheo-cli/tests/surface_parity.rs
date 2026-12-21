//! Surface parity gate: the same deterministic prompts through the CLI,
//! the stdio MCP server, and the OpenAI-compatible service.
//!
//! Prompts need no local library or external corpus. The writing prompt copies
//! the authored `models/` directory into the isolated scratch root, so a clean
//! checkout is the whole fixture.
//!
//! Normalization is deliberate:
//! - A prose answer must not look like JSON on any surface that answers prose.
//! - A `--json` CLI call or a `respond in json` directive must yield a JSON
//!   object; MCP's machine result is `result.structuredContent`.
//! - A refusal is normalized to status `refused`; wording differs today (the
//!   CLI/MCP name `missing_premise`, the service names the exact-engine refusal),
//!   so the gate compares status and shape, not the nested refusal wording.
//! - The soft-assertion turn is compared by tier and fact citation: the
//!   service counts conversation turns while the CLI starts at turn 0.

use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BINARY: &str = env!("CARGO_BIN_EXE_rheo");
const PLAIN_PROMPT: &str = "What is 2 + 2?";
const JSON_PROMPT: &str = "What is 2 + 2? respond in json";
const SOFT_PROMPT: &str = "Germany is a fun place. Is Germany a fun place?";
const WRITING_PROMPT: &str = "what is Clifford math in 3 paragraphs";
const ATTACH_PROMPT: &str = "What is zephyrion?";
const ATTACH_DOC: &str =
    "# Glossary\n**zephyrion** is a wind instrument used to measure pressure.\n";

fn binary() -> &'static str {
    BINARY
}

struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("rheo-surface-parity-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("home")).expect("home");
        fs::create_dir_all(dir.join("library")).expect("library");
        let authored_models = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("models");
        fs::create_dir_all(dir.join("models")).expect("models dir");
        for entry in fs::read_dir(&authored_models).expect("authored models") {
            let entry = entry.expect("model entry");
            let name = entry.file_name();
            // The learning ledger is local append-only state whose holon
            // projections may predate the current source catalog; parity
            // fixtures need the authored layers, not a stale local history.
            if name == "learning-ledger.rheom" {
                continue;
            }
            fs::copy(entry.path(), dir.join("models").join(name)).expect("copy model");
        }
        Self { dir }
    }

    fn home(&self) -> PathBuf {
        self.dir.join("home")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("free port");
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

struct Service {
    bind: String,
    state: PathBuf,
    home: PathBuf,
    library: PathBuf,
}

impl Service {
    fn start(scratch: &Scratch) -> Self {
        let bind = format!("127.0.0.1:{}", free_port());
        let state = scratch.dir.join("state");
        let log = scratch.dir.join("serve.log");
        let service = Self {
            bind: bind.clone(),
            state: state.clone(),
            home: scratch.home(),
            library: scratch.dir.join("library"),
        };
        let output = Command::new(binary())
            .current_dir(&scratch.dir)
            .env("HOME", &service.home)
            .env("RHEO_LIBRARY_DIR", &service.library)
            .env("RHEO_MODEL_DIR", scratch.dir.join("models"))
            .args([
                "serve",
                "start",
                "--bind",
                &bind,
                "--root",
                scratch.dir.to_str().expect("root"),
                "--state-dir",
                state.to_str().expect("state"),
                "--log",
                log.to_str().expect("log"),
                "--no-library",
                "--plain",
            ])
            .stdin(Stdio::null())
            .output()
            .expect("serve start");
        assert!(
            output.status.success(),
            "serve start failed: {}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        wait_for_health(&bind);
        service
    }

    fn request(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let mut stream = TcpStream::connect(&self.bind).expect("connect");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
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

    fn chat(&self, prompt: &str) -> String {
        let body = json!({
            "model": "rheo-llm",
            "messages": [{"role": "user", "content": prompt}],
            "tools": [],
        });
        let (status, answer) = self.request("POST", "/v1/chat/completions", Some(body));
        assert_eq!(status, 200, "chat status: {answer}");
        answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("chat content")
            .to_string()
    }

    fn chat_with_document(&self, name: &str, text: &str, prompt: &str) -> String {
        let data = base64(text.as_bytes());
        let body = json!({
            "model": "rheo-llm",
            "messages": [{"role": "user", "content": [
                {"type": "input_file", "filename": name, "file_data": data},
                {"type": "text", "text": prompt}
            ]}],
            "tools": [],
        });
        let (status, answer) = self.request("POST", "/v1/chat/completions", Some(body));
        assert_eq!(status, 200, "chat attachment status: {answer}");
        answer["choices"][0]["message"]["content"]
            .as_str()
            .expect("chat attachment content")
            .to_string()
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = Command::new(binary())
            .env("HOME", &self.home)
            .env("RHEO_LIBRARY_DIR", &self.library)
            .args(["serve", "stop", "--bind", &self.bind, "--state-dir"])
            .arg(&self.state)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

fn cli_ask(scratch: &Scratch, args: &[&str]) -> (i32, String, String) {
    let output = Command::new(binary())
        .current_dir(&scratch.dir)
        .env("HOME", scratch.home())
        .env("RHEO_LIBRARY_DIR", scratch.dir.join("library"))
        .env("RHEO_MODEL_DIR", scratch.dir.join("models"))
        .arg("ask")
        .arg("--root")
        .arg(&scratch.dir)
        .args(args)
        .output()
        .expect("cli ask");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn run_cli_json(scratch: &Scratch, prompt: &str) -> (i32, Value, String) {
    let (code, stdout, stderr) = cli_ask(scratch, &["--json", prompt]);
    let value: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|error| {
        panic!("CLI --json did not emit JSON: {error}: stdout={stdout:?} stderr={stderr:?}")
    });
    (code, value, stderr)
}

fn mcp_ask(scratch: &Scratch, prompts: &[(&str, Option<&str>)]) -> Vec<Value> {
    let mut child = Command::new(binary())
        .current_dir(&scratch.dir)
        .env("HOME", scratch.home())
        .env("RHEO_LIBRARY_DIR", scratch.dir.join("library"))
        .env("RHEO_MODEL_DIR", scratch.dir.join("models"))
        .env("RHEO_MCP_LOG", "0")
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo mcp serve");
    let mut stdin = child.stdin.take().expect("mcp stdin");
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}})
    )
    .expect("initialize");
    for (index, (prompt, source)) in prompts.iter().enumerate() {
        let mut arguments = json!({"question": prompt, "root": scratch.dir});
        if let Some(source) = source {
            arguments["source"] = json!(source);
        }
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0",
                "id": index + 2,
                "method":"tools/call",
                "params":{
                    "name":"ask",
                    "arguments": arguments
                }
            })
        )
        .expect("tools/call");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("mcp output");
    assert!(
        output.status.success(),
        "mcp exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("mcp json response"))
        .collect();
    for (index, _) in prompts.iter().enumerate() {
        let id = index + 2;
        let response = responses
            .iter()
            .find(|response| response["id"] == id)
            .unwrap_or_else(|| panic!("missing MCP response id {id}: {responses:?}"));
        assert_eq!(
            response["result"]["isError"], false,
            "MCP error: {response}"
        );
        assert!(
            response["result"]["structuredContent"].is_object(),
            "MCP ask needs a structured JSON result: {response}"
        );
    }
    responses
}

fn mcp_response(responses: &[Value], id: u64) -> &Value {
    responses
        .iter()
        .find(|response| response["id"] == id)
        .unwrap_or_else(|| panic!("missing MCP response id {id}"))
}

fn mcp_text(response: &Value) -> String {
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("MCP text content");
    // The MCP server appends one contextual footer tip after the answer; the
    // parity comparison is over the answer (and structuredContent.body).
    text.split_once("\ntip: keep Rheo MCP in the loop")
        .map(|(answer, _)| answer.to_string())
        .unwrap_or_else(|| text.to_string())
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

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

fn is_json_value(text: &str) -> bool {
    serde_json::from_str::<Value>(text.trim()).is_ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Answered,
    Refused,
}

fn classify_text(text: &str) -> Outcome {
    let lower = text.to_ascii_lowercase();
    if lower.contains("the premises do not settle")
        || lower.contains("exact engine, not a generative model")
        || lower.contains("refused:")
    {
        Outcome::Refused
    } else {
        Outcome::Answered
    }
}

fn classify_cli(value: &Value) -> Outcome {
    match value["status"].as_str() {
        Some("answer" | "ok" | "render" | "rendered") => Outcome::Answered,
        Some("refused" | "unknown" | "error") => Outcome::Refused,
        other => panic!("unexpected CLI status {other:?}: {value}"),
    }
}

fn classify_mcp(response: &Value) -> Outcome {
    let structured = &response["result"]["structuredContent"];
    // MCP wraps an in-process ask as `{status:"ok", body:<CLI text>}`; the
    // answer status is carried by the body, not the wrapper.
    let body = structured["body"]
        .as_str()
        .or_else(|| structured["reason"].as_str())
        .or_else(|| structured["status"].as_str())
        .unwrap_or_default();
    if structured["status"] == "refused" {
        Outcome::Refused
    } else {
        classify_text(body)
    }
}

fn classify_json_reply(text: &str) -> Outcome {
    let value: Value = serde_json::from_str(text.trim()).expect("JSON reply");
    if let Some(status) = value["status"].as_str() {
        return match status {
            "answer" | "ok" => Outcome::Answered,
            _ => Outcome::Refused,
        };
    }
    if value["kind"] == "calculation" {
        return Outcome::Answered;
    }
    let answer = value["answer"].as_str().unwrap_or(text);
    classify_text(answer)
}

#[test]
fn the_same_prompts_answer_or_refuse_with_the_same_shape_on_three_surfaces() {
    let scratch = Scratch::new("gate");
    eprintln!("stage: scratch");
    let service = Service::start(&scratch);
    eprintln!("stage: service");

    // One MCP session for all three prompts; each call is isolated.
    fs::write(scratch.dir.join("glossary.md"), ATTACH_DOC).expect("glossary");
    let mcp = mcp_ask(
        &scratch,
        &[
            (PLAIN_PROMPT, None),
            (JSON_PROMPT, None),
            (SOFT_PROMPT, None),
            (WRITING_PROMPT, None),
            (ATTACH_PROMPT, Some("glossary.md")),
        ],
    );
    eprintln!("stage: mcp");

    // 1. Prose ask: all three prose surfaces must return text, not raw JSON,
    // and they must agree on the substantive answer text.
    let (code, cli_plain, cli_err) = cli_ask(&scratch, &[PLAIN_PROMPT]);
    assert_eq!(code, 0, "CLI plain ask failed: {cli_err}");
    assert!(
        !is_json_value(&cli_plain),
        "CLI returned raw JSON for a prose prompt: {cli_plain:?}"
    );
    let (cli_json_code, cli_json, cli_json_err) = run_cli_json(&scratch, PLAIN_PROMPT);
    assert_eq!(cli_json_code, 0, "CLI --json ask failed: {cli_json_err}");
    assert_eq!(cli_json["status"], "answer", "{cli_json}");
    assert_eq!(cli_json["kind"], "calculation", "{cli_json}");
    assert_eq!(cli_json["exact"], "4", "{cli_json}");

    let mcp_plain_response = mcp_response(&mcp, 2);
    let mcp_plain = mcp_text(mcp_plain_response);
    assert!(
        !is_json_value(&mcp_plain),
        "MCP returned raw JSON for a prose prompt: {mcp_plain:?}"
    );
    assert_eq!(
        mcp_plain_response["result"]["structuredContent"]["body"],
        json!(mcp_plain),
        "MCP text and structured body drifted: {mcp_plain_response}"
    );
    assert_eq!(classify_cli(&cli_json), Outcome::Answered);
    assert_eq!(classify_mcp(mcp_plain_response), Outcome::Answered);

    eprintln!("stage: cli");
    let service_plain = service.chat(PLAIN_PROMPT);
    eprintln!("stage: service plain");
    assert!(
        !is_json_value(&service_plain),
        "service returned raw JSON for a prose prompt: {service_plain:?}"
    );
    assert_eq!(classify_text(&service_plain), Outcome::Answered);

    let plain_cli = collapse(&cli_plain);
    let plain_mcp = collapse(&mcp_plain);
    let plain_service = collapse(&service_plain);
    assert!(
        plain_cli.contains("= 4") && plain_cli.contains("2 + 2 = 4"),
        "unexpected CLI arithmetic answer: {cli_plain:?}"
    );
    assert_eq!(plain_mcp, plain_cli, "MCP diverged from CLI on prose ask");
    assert_eq!(
        plain_service, plain_cli,
        "service diverged from CLI on prose ask"
    );

    // 2. JSON directive: every surface must emit parseable JSON and normalize
    // to the same outcome. The directive is stripped before routing, so the
    // calculation answers as JSON on all three surfaces.
    let (json_cli_code, json_cli, json_cli_err) = run_cli_json(&scratch, JSON_PROMPT);
    assert_eq!(
        json_cli_code, 0,
        "CLI JSON directive must answer with exit 0: {json_cli_err}"
    );
    assert_eq!(json_cli["status"], "answer", "{json_cli}");
    assert_eq!(json_cli["kind"], "calculation", "{json_cli}");
    assert_eq!(json_cli["exact"], "4", "{json_cli}");

    let mcp_json_response = mcp_response(&mcp, 3);
    let mcp_json_structured = &mcp_json_response["result"]["structuredContent"];
    assert!(
        mcp_json_structured.is_object(),
        "MCP JSON directive must expose structured JSON: {mcp_json_response}"
    );
    assert_eq!(
        mcp_json_structured["status"], "answer",
        "{mcp_json_response}"
    );
    assert_eq!(
        mcp_json_structured["kind"], "calculation",
        "{mcp_json_response}"
    );
    assert_eq!(mcp_json_structured["exact"], "4", "{mcp_json_response}");
    assert!(
        mcp_text(mcp_json_response).trim().starts_with('{'),
        "MCP JSON directive text must be JSON: {mcp_json_response}"
    );

    eprintln!("stage: service json");
    let service_json = service.chat(JSON_PROMPT);
    eprintln!("stage: service json done");
    let service_value: Value = serde_json::from_str(service_json.trim()).unwrap_or_else(|error| {
        panic!("service did not return JSON for a JSON directive: {error}: {service_json:?}")
    });
    assert!(
        service_value.is_object(),
        "service JSON directive must return a JSON object: {service_value}"
    );

    let outcomes = [
        classify_cli(&json_cli),
        classify_mcp(mcp_json_response),
        classify_json_reply(&service_json),
    ];
    assert_eq!(
        outcomes,
        [Outcome::Answered, Outcome::Answered, Outcome::Answered],
        "JSON directive outcomes diverged: cli={json_cli} mcp={mcp_json_response} service={service_json}"
    );
    assert!(
        service_value
            .get("answer")
            .and_then(Value::as_str)
            .is_some_and(|answer| answer.contains("= 4")),
        "service JSON answer drifted: {service_value}"
    );

    // 3. Soft assertion: every surface answers from the declared fact with the
    // same `Declared` tier and the same fact citation.
    let (soft_code, soft_cli, soft_cli_err) = cli_ask(&scratch, &[SOFT_PROMPT]);
    assert_eq!(soft_code, 0, "CLI soft assertion: {soft_cli}{soft_cli_err}");
    assert!(
        soft_cli.contains("declared by you") && soft_cli.contains("Germany is a fun place"),
        "CLI soft-assertion answer drifted: {soft_cli:?}"
    );
    let (_, soft_cli_json, _) = run_cli_json(&scratch, SOFT_PROMPT);
    assert_eq!(soft_cli_json["status"], "answer", "{soft_cli_json}");
    assert_eq!(soft_cli_json["tier"], "Declared", "{soft_cli_json}");
    let mcp_soft_response = mcp_response(&mcp, 4);
    let mcp_soft = mcp_text(mcp_soft_response);
    let mcp_soft_body: String = mcp_soft
        .lines()
        .filter(|line| !line.trim_start().starts_with("soft fact:"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        collapse(&mcp_soft_body),
        collapse(&soft_cli),
        "MCP diverged from CLI on the soft-assertion ask"
    );
    eprintln!("stage: service soft");
    let service_soft = service.chat(SOFT_PROMPT);
    eprintln!("stage: service soft done");
    assert!(
        !is_json_value(&service_soft),
        "service returned JSON for a prose soft assertion: {service_soft:?}"
    );
    assert!(
        service_soft.contains("declared by you") && service_soft.contains("Germany is a fun place"),
        "service soft-assertion answer drifted: {service_soft:?}"
    );

    // 4. Writing: the shared grounded-writing planner answers with prose on
    // every surface, never a JSON object unless requested.
    let (writing_code, writing_cli, writing_cli_err) = cli_ask(&scratch, &[WRITING_PROMPT]);
    assert_eq!(
        writing_code, 0,
        "CLI writing request: {writing_cli}{writing_cli_err}"
    );
    assert!(
        !is_json_value(&writing_cli) && writing_cli.contains("Clifford algebra"),
        "CLI writing answer drifted: {writing_cli:?}"
    );
    let mcp_writing = mcp_text(mcp_response(&mcp, 5));
    assert!(
        !is_json_value(&mcp_writing) && mcp_writing.contains("Clifford algebra"),
        "MCP writing answer drifted: {mcp_writing:?}"
    );
    let service_writing = service.chat(WRITING_PROMPT);
    assert!(
        !is_json_value(&service_writing) && service_writing.contains("Clifford algebra"),
        "service writing answer drifted: {service_writing:?}"
    );

    // 5. Attachment scope: the same document is in scope on every surface, is
    // cited by name, and the answer stays prose unless JSON was requested.
    let (attach_code, attach_cli, attach_cli_err) =
        cli_ask(&scratch, &["glossary.md", ATTACH_PROMPT]);
    assert_eq!(
        attach_code, 0,
        "CLI attachment ask: {attach_cli}{attach_cli_err}"
    );
    assert!(
        !is_json_value(&attach_cli)
            && attach_cli.contains("zephyrion")
            && attach_cli.contains("glossary.md"),
        "CLI attachment answer drifted: {attach_cli:?}"
    );
    let mcp_attach = mcp_text(mcp_response(&mcp, 6));
    assert!(
        !is_json_value(&mcp_attach)
            && mcp_attach.contains("zephyrion")
            && mcp_attach.contains("glossary.md"),
        "MCP attachment answer drifted: {mcp_attach:?}"
    );
    let service_attach = service.chat_with_document("glossary.md", ATTACH_DOC, ATTACH_PROMPT);
    assert!(
        !is_json_value(&service_attach)
            && service_attach.contains("zephyrion")
            && service_attach.contains("glossary.md"),
        "service attachment answer drifted: {service_attach:?}"
    );

    drop(service);
}
