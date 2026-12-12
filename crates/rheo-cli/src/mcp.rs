//! `rheo mcp serve` — Rheo as a local MCP server.
//!
//! The server is a thin stdio transport over the shipped `rheo` CLI. Every
//! tool is prefixed `rheo_`, so a call is visibly Rheo's, and the read-only
//! tools stay read-only. `rheo_heal_write` is the one mutation and says so.

use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// One request is bounded; an unbounded line is a refusal, not a read.
const MAX_FRAME: usize = 8 * 1024 * 1024;

/// The default wall-clock budget for one child CLI call. A code heal runs
/// `cargo test`, and a project report crawls and compacts the tree; a hung
/// suite must not hang the server. `RHEO_MCP_TIMEOUT_SECS` overrides it.
/// Measured on this repo: `report ./` is ~4m20s, so 300s killed the
/// read-only inventory the tool advertises.
const DEFAULT_BUDGET: Duration = Duration::from_secs(600);

pub(crate) fn command(args: &[String]) -> Result<ExitCode, String> {
    match args {
        [] => serve_stdio(),
        [arg] if arg == "serve" => serve_stdio(),
        [arg] if arg == "--help" || arg == "-h" => {
            println!("rheo mcp serve — the stdio MCP server (tools are rheo_*)");
            Ok(ExitCode::SUCCESS)
        }
        [other] => Err(format!("mcp: unknown argument `{other}`; use `rheo mcp serve`")),
        _ => Err("mcp: use `rheo mcp serve`".to_string()),
    }
}

fn serve_stdio() -> Result<ExitCode, String> {
    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let mut stdout = io::stdout();
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        if line.trim().is_empty() {
            continue;
        }
        if line.len() > MAX_FRAME {
            let _ = writeln!(
                stdout,
                "{}",
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":format!("a request exceeds {MAX_FRAME} bytes")}})
            );
            let _ = stdout.flush();
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(request) => request,
            Err(error) => {
                let _ = writeln!(
                    stdout,
                    "{}",
                    json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":error.to_string()}})
                );
                let _ = stdout.flush();
                continue;
            }
        };
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if method.starts_with("notifications/") {
            continue;
        }
        let id = request.get("id").cloned();
        let response = match method {
            "initialize" => Ok(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "rheo", "version": "0.1.0"}
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools()})),
            "tools/call" => call(&request["params"]).map_err(RpcError::Params),
            other => Err(RpcError::Method(format!("unknown method `{other}`"))),
        };
        if let Some(id) = id {
            let message = match response {
                Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
                Err(error) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {"code": error.code(), "message": error.message()}
                }),
            };
            let _ = writeln!(stdout, "{message}");
            let _ = stdout.flush();
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// A JSON-RPC error carries its class: an unknown method is `-32601`, a
/// missing or malformed tool argument is `-32602`.
enum RpcError {
    Method(String),
    Params(String),
}

impl RpcError {
    fn code(&self) -> i64 {
        match self {
            Self::Method(_) => -32601,
            Self::Params(_) => -32602,
        }
    }

    fn message(&self) -> &str {
        match self {
            Self::Method(message) | Self::Params(message) => message,
        }
    }
}

fn root_property() -> Value {
    json!({"type": "string", "description": "Workspace root; defaults to the server's current directory."})
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required
        }
    })
}

fn tools() -> Value {
    json!([
        tool(
            "rheo_ask",
            "Ask Rheo a read-only question. The CLI routes report, audit, explain, check, simplify, and prose questions; pass `source` for a document or file.",
            json!({
                "question": {"type": "string", "description": "The question or command prompt."},
                "source": {"type": "string", "description": "Optional document or file source."},
                "root": root_property()
            }),
            &["question"]
        ),
        tool(
            "rheo_heal",
            "Assess or preview one file, or a patch (one or more files, read-only). With `ledger`, verify a persisted receipt. With `function` and `goal`, preview the healed body. With `claim`, preview a prose edit against the document's contradictions. With `content`, preview a whole-file write: JSON/YAML parse, Markdown contradictions, or a Rust goal and the suite plan. With `diff`, apply a unified patch in a detached worktree and report the two-span findings; no write. Without `goal`/`claim`/`content`/`diff`, assess the contract.",
            json!({
                "file": {"type": "string"},
                "diff": {"type": "string", "description": "Unified patch, one or more files; read-only preview."},
                "function": {"type": "string", "description": "Code function; omit for prose."},
                "goal": {"type": "string", "description": "The stated goal; omit for a contract assess."},
                "claim": {"type": "string", "description": "Prose sentence to preview; omit for code."},
                "content": {"type": "string", "description": "Proposed JSON/YAML document; parses and reports the shape."},
                "replace": {"type": "string", "description": "Prose sentence to replace; omit to append."},
                "ledger": {"type": "string", "description": "Verify a persisted receipt instead of a file."},
                "root": root_property()
            }),
            &[]
        ),
        tool(
            "rheo_write",
            "Apply one file (the common case), one mode: code `file` + `function` + `goal` (heals, runs the suite, restores on red); prose `file` + `claim` (appends, or `replace` a sentence; refuses a new contradiction with two citations); whole file `file` + `content` (JSON/YAML parses and reports the shape; Markdown checks contradictions; Rust checks the goal, runs the suite, and requires a red-before); or a patch `diff` (one or more files) + `goal` (the diff write: the read-only receipt, the crate suite, the red-before, then the copy with a backup). Exactly one mode; the one mutation.",
            json!({
                "file": {"type": "string"},
                "diff": {"type": "string", "description": "Unified patch, one or more files; the multi-file write."},
                "function": {"type": "string", "description": "Code function; omit for prose."},
                "goal": {"type": "string", "description": "Code goal; required with function or diff."},
                "claim": {"type": "string", "description": "Prose sentence to add or replace; omit for code."},
                "content": {"type": "string", "description": "Proposed JSON/YAML document; must parse."},
                "replace": {"type": "string", "description": "Prose sentence to replace; omit to append."},
                "root": root_property()
            }),
            &[]
        ),
        tool(
            "rheo_demo",
            "Run the six acts over a pinned repo with a demo.json; prints one ledger.",
            json!({"dir": {"type": "string"}}),
            &["dir"]
        )
    ])
}

fn call(params: &Value) -> Result<Value, String> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or("missing tool name")?;
    let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    let text = |key: &str| arguments.get(key).and_then(Value::as_str);
    let root = text("root");
    let file = text("file");
    let function = text("function");
    let goal = text("goal");
    let claim = text("claim");
    let content = text("content");
    let replace = text("replace");
    let ledger = text("ledger");
    let diff = text("diff");
    let mut cleanup: Option<PathBuf> = None;
    let cli = match name {
        "rheo_ask" => {
            let question = text("question").ok_or("question is required")?;
            match text("source") {
                Some(source) => vec![
                    "ask".to_string(),
                    source.to_string(),
                    question.to_string(),
                ],
                None => vec!["ask".to_string(), question.to_string()],
            }
        }
        "rheo_write" => {
            if let Some(diff) = diff {
                if file.is_some() || content.is_some() || claim.is_some() || function.is_some() {
                    return Err("use `diff` alone; the patch already names the files".to_string());
                }
                let path = content_file(diff)?;
                cleanup = Some(path.clone());
                let mut args = vec![
                    "heal".to_string(),
                    "--diff".to_string(),
                    path.display().to_string(),
                    "--write".to_string(),
                ];
                if let Some(goal) = goal {
                    args.push("--goal".to_string());
                    args.push(goal.to_string());
                }
                if let Some(root) = root {
                    args.push("--root".to_string());
                    args.push(root.to_string());
                }
                args
            } else {
                let file = file.ok_or("file or diff is required")?;
                // One file, one mode: a silent precedence (content over claim
                // over code) hides a confused call.
                let modes = [content.is_some(), claim.is_some(), function.is_some()];
                if modes.iter().filter(|chosen| **chosen).count() != 1 {
                    return Err(
                        "pass exactly one of `content` (JSON/YAML), `claim` (prose), or `function` + `goal` (code)"
                            .to_string(),
                    );
                }
                if function.is_some() && goal.is_none() {
                    return Err("`function` needs `goal`".to_string());
                }
                if replace.is_some() && claim.is_none() {
                    return Err("`replace` needs `claim`".to_string());
                }
                if let Some(content) = content {
                    let path = content_file(content)?;
                    cleanup = Some(path.clone());
                    let mut args = vec![
                        "heal".to_string(),
                        file.to_string(),
                        "--from".to_string(),
                        path.display().to_string(),
                        "--write".to_string(),
                    ];
                    if let Some(goal) = goal {
                        args.push("--goal".to_string());
                        args.push(goal.to_string());
                    }
                    args
                } else if let Some(claim) = claim {
                    let mut args = vec![
                        "heal".to_string(),
                        file.to_string(),
                        "--claim".to_string(),
                        claim.to_string(),
                        "--write".to_string(),
                    ];
                    if let Some(replace) = replace {
                        args.push("--replace".to_string());
                        args.push(replace.to_string());
                    }
                    args
                } else {
                    let function = function.ok_or("function or claim is required")?;
                    let goal = goal.ok_or("goal is required with function")?;
                    vec![
                        "heal".to_string(),
                        format!("{file}:{function}"),
                        "--goal".to_string(),
                        goal.to_string(),
                        "--write".to_string(),
                    ]
                }
            }
        }
        "rheo_heal" => {
            if let Some(diff) = diff {
                if file.is_some() || ledger.is_some() {
                    return Err("use `diff` or `file`/`ledger`, not both".to_string());
                }
                let path = content_file(diff)?;
                cleanup = Some(path.clone());
                let mut args = vec![
                    "receipt".to_string(),
                    "--diff".to_string(),
                    path.display().to_string(),
                ];
                if let Some(root) = root {
                    args.push("--root".to_string());
                    args.push(root.to_string());
                }
                args
            } else if let Some(ledger) = ledger {
                if file.is_some() {
                    return Err("use file or ledger, not both".to_string());
                }
                vec![
                    "receipt".to_string(),
                    "--ledger".to_string(),
                    ledger.to_string(),
                ]
            } else {
                let file = file.ok_or("file or ledger is required")?;
                if let Some(content) = content {
                    let path = content_file(content)?;
                    cleanup = Some(path.clone());
                    let mut args = vec![
                        "heal".to_string(),
                        file.to_string(),
                        "--from".to_string(),
                        path.display().to_string(),
                    ];
                    if let Some(goal) = goal {
                        args.push("--goal".to_string());
                        args.push(goal.to_string());
                    }
                    args
                } else if let Some(claim) = claim {
                    let mut args = vec![
                        "heal".to_string(),
                        file.to_string(),
                        "--claim".to_string(),
                        claim.to_string(),
                    ];
                    if let Some(replace) = replace {
                        args.push("--replace".to_string());
                        args.push(replace.to_string());
                    }
                    args
                } else {
                    match (function, goal) {
                        (Some(function), Some(goal)) => vec![
                            "heal".to_string(),
                            format!("{file}:{function}"),
                            "--goal".to_string(),
                            goal.to_string(),
                        ],
                        (Some(function), None) => vec![
                            "receipt".to_string(),
                            "--assess".to_string(),
                            format!("{file}:{function}"),
                        ],
                        (None, Some(goal)) => vec![
                            "receipt".to_string(),
                            "--assess".to_string(),
                            file.to_string(),
                            "--prose".to_string(),
                            "--goal".to_string(),
                            goal.to_string(),
                        ],
                        (None, None) => vec![
                            "receipt".to_string(),
                            "--assess".to_string(),
                            file.to_string(),
                        ],
                    }
                }
            }
        }
        "rheo_demo" => vec![
            "demo".to_string(),
            text("dir").ok_or("dir is required")?.to_string(),
        ],
        other => return Err(format!("unknown tool `{other}`")),
    };
    let bin = std::env::var_os("RHEO_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(rheo_bin);
    let mut command = Command::new(&bin);
    command.args(&cli);
    if let Some(root) = root {
        command.current_dir(root);
    }
    let result = run_bounded(command, budget(), "rheo");
    if let Some(path) = &cleanup {
        let _ = std::fs::remove_file(path);
    }
    let output = match result {
        Ok(output) => output,
        Err(reason) => {
            return Ok(json!({
                "content": [{"type": "text", "text": reason}],
                "isError": true
            }));
        }
    };
    let mut content = String::from_utf8_lossy(&output.stdout).to_string();
    content.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok(json!({
        "content": [{"type": "text", "text": content}],
        "isError": !output.status.success()
    }))
}

fn budget() -> Duration {
    std::env::var("RHEO_MCP_TIMEOUT_SECS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .map(Duration::from_secs)
        .unwrap_or(DEFAULT_BUDGET)
}

/// Run the child with a wall-clock budget. Stdout and stderr drain on their
/// own threads, so a chatty child cannot deadlock the pipe and be mistaken for
/// a timeout. A timeout kills and reaps the child, then names itself.
fn run_bounded(
    mut command: Command,
    budget: Duration,
    phase: &str,
) -> Result<std::process::Output, String> {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("{phase}: {error}"))?;
    let mut stdout = child.stdout.take().ok_or("no stdout pipe")?;
    let mut stderr = child.stderr.take().ok_or("no stderr pipe")?;
    let out_reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let err_reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        bytes
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{phase}: wait failed: {error}"));
            }
        }
        if started.elapsed() >= budget {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "timeout: `{phase}` exceeded {}s; the child was killed",
                budget.as_secs()
            ));
        }
        thread::sleep(Duration::from_millis(20));
    };
    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

/// A proposed structured document is passed to `heal --from` through a temp
/// file: it avoids ARG_MAX and shell quoting, and the file is removed after
/// the call.
fn content_file(content: &str) -> Result<PathBuf, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "rheo-content-{}-{stamp}.tmp",
        std::process::id()
    ));
    std::fs::write(&path, content)
        .map_err(|error| format!("content: {}: {error}", path.display()))?;
    Ok(path)
}

fn rheo_bin() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("rheo"))
}
