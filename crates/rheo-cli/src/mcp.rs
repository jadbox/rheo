//! `rheo mcp serve` — Rheo as a local MCP server.
//!
//! The server is a thin stdio transport over the shipped `rheo` CLI. Every
//! tool is prefixed `rheo_`, so a call is visibly Rheo's, and the read-only
//! tools stay read-only. `rheo_write` is the one mutation and says so.

use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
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
            "Ask Rheo a read-only question. The CLI routes report, audit, explain, check, simplify, prose, image, and short-video questions; pass `source` for a document, code file, image, or .mp4/.webm. An image source runs the local Gemma-4-12B assessment with the question as its focus; a video is decoded by the server at 6 fps with a 32k context and refuses beyond 4 seconds. `panels` splits an image contact sheet into a two-panel strip only, and `roles` labels the two panels left to right.",
            json!({
                "question": {"type": "string", "description": "The question or command prompt."},
                "source": {"type": "string", "description": "Optional document, code, or image source. A relative path resolves under `root` or the server's working directory."},
                "panels": {"type": "integer", "minimum": 1, "maximum": 2, "description": "For an image source, split a contact sheet into a two-panel strip (1 or 2). For more frames, use single images."},
                "region": {"type": "string", "description": "For an image source, an optional focus box `x1,y1,x2,y2` in pixels; defects outside it are marked outside the region."},
                "roles": {"type": "array", "items": {"type": "string"}, "maxItems": 2, "description": "For a two-panel split, one role per panel left to right (e.g. observed, dissolve); strongly recommended, because the model can conflate a photo and a render."},
                "root": root_property()
            }),
            &["question"]
        ),
        tool(
            "rheo_write",
            "Apply one write. `content` is the whole file (prose, Rust, Python, JSON/YAML by `path`) or a unified patch (Rust/Markdown/text). A whole-file `.py` is syntax-gated; a patch is gated by the changed test target (an integration file runs `--test stem`). The gate keeps a backup and refuses on a contradiction, a failed suite, a weak red, or a frozen path. `goal` narrows to the function it names; when omitted, each changed function's own doc is the subject. One mutation.",
            json!({
                "path": {"type": "string", "description": "The file to write; omit for a patch."},
                "content": {"type": "string", "description": "The whole file, or a unified patch. Required."},
                "goal": {"type": "string", "description": "Optional claim; narrows the checked function."},
                "base": {"type": "string", "description": "For a patch, the clean git revision to apply against (default HEAD); a dirty tree is allowed when `base` is set."},
                "root": root_property()
            }),
            &["content"]
        ),
        tool(
            "rheo_inspect_img",
            "Assess a local .jpg or .png with Gemma-4-12B via llama.cpp. The default covers the overall scene, every object/region, and oddities; with `question`, the question is the focus and the three sections remain; `panels` splits a contact sheet into a two-panel strip only, and `roles` labels the two panels left to right; for a sheet with more frames, review each frame as a single image. Advisory, not attested; boxes are estimates and checked against the frame. Requires llama-mtmd-cli and the Gemma-4-12B model (RHEO_VISION_BIN/RHEO_VISION_MODEL/RHEO_VISION_MMPROJ overrides).",
            json!({
                "path": {"type": "string", "description": "Image path (.jpg/.jpeg/.png), relative to `root` or the server's working directory."},
                "question": {"type": "string", "description": "Optional focus question; omit for the default overall/objects/oddities review."},
                "panels": {"type": "integer", "minimum": 1, "maximum": 2, "description": "Split a contact sheet into a two-panel strip (1 or 2) and assess each. For more frames, use single images."},
                "region": {"type": "string", "description": "Optional focus box `x1,y1,x2,y2` in pixels; defects outside it are marked outside the region."},
                "roles": {"type": "array", "items": {"type": "string"}, "maxItems": 2, "description": "For a two-panel split, one role per panel left to right; strongly recommended, because the model can conflate a photo and a render."},
                "root": root_property()
            }),
            &["path"]
        ),
        tool(
            "rheo_inspect_video",
            "Assess up to 4 seconds of a local .mp4 or .webm with Gemma-4-12B via llama.cpp. The shared server decodes at 6 fps with 1024 image tokens and a 32k context; the one-shot fallback samples up to four frames. A longer clip refuses (trim it first). Advisory, not attested. Requires ffmpeg, llama.cpp, and the Gemma-4-12B model.",
            json!({
                "path": {"type": "string", "description": "Video path (.mp4/.webm), relative to `root` or the server's working directory."},
                "question": {"type": "string", "description": "Optional focus question applied to each sampled frame."},
                "region": {"type": "string", "description": "Optional focus box `x1,y1,x2,y2` in pixels; defects outside it are marked outside the region."},
                "root": root_property()
            }),
            &["path"]
        ),
        tool(
            "rheo_demo",
            "Run the six acts over a pinned repo with a demo.json; prints one ledger.",
            json!({"dir": {"type": "string"}}),
            &["dir"]
        )
    ])
}

fn panels_argument(arguments: &Value) -> Option<String> {
    arguments
        .get("panels")
        .and_then(Value::as_u64)
        .map(|panels| panels.to_string())
}

fn region_argument(arguments: &Value) -> Option<String> {
    arguments
        .get("region")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|region| !region.is_empty())
        .map(str::to_string)
}

fn roles_argument(arguments: &Value) -> Option<String> {
    let roles: Vec<&str> = arguments
        .get("roles")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|role| !role.is_empty())
        .collect();
    (!roles.is_empty()).then(|| roles.join(","))
}

fn is_video_source(path: &str) -> bool {
    matches!(
        std::path::Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("mp4" | "webm")
    )
}

fn is_vision_source(path: &str) -> bool {
    is_image_source(path) || is_video_source(path)
}

fn call(params: &Value) -> Result<Value, String> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or("missing tool name")?;
    let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    let text = |key: &str| arguments.get(key).and_then(Value::as_str);
    let root = text("root");
    let path = text("path");
    let goal = text("goal");
    let base = text("base");
    let content = text("content");
    let mut cleanup: Option<PathBuf> = None;
    if (name == "rheo_inspect_img" || name == "rheo_inspect_video")
        && let Some(path) = path
        && Path::new(path).is_relative()
        && !Path::new(path).is_file()
        && root.is_none()
    {
        let cwd = std::env::current_dir()
            .map(|dir| dir.display().to_string())
            .unwrap_or_else(|_| ".".to_string());
        return Err(format!(
            "vision source not found: {path} (relative to {cwd}; pass `root` or an absolute path)"
        ));
    }
    let cli = match name {
        "rheo_ask" => {
            let question = text("question").ok_or("question is required")?;
            let mut args = match text("source") {
                Some(source) => vec![
                    "ask".to_string(),
                    source.to_string(),
                    question.to_string(),
                ],
                None => vec!["ask".to_string(), question.to_string()],
            };
            if let Some(panels) = panels_argument(&arguments) {
                args.push("--panels".to_string());
                args.push(panels);
            }
            if let Some(region) = region_argument(&arguments) {
                args.push("--region".to_string());
                args.push(region);
            }
            if let Some(roles) = roles_argument(&arguments) {
                args.push("--roles".to_string());
                args.push(roles);
            }
            args
        }
        "rheo_write" => {
            let content = content.ok_or("content is required")?;
            let proposed = content_file(content)?;
            cleanup = Some(proposed.clone());
            // A patch names its own files; a whole file names one. Detection
            // by shape, not by a mode.
            let is_patch = content.trim_start().starts_with("diff --git ")
                || content
                    .lines()
                    .next()
                    .is_some_and(|line| line.trim_start().starts_with("--- "));
            if is_patch {
                // A patch names its own files; a redundant `path` is ignored,
                // not a contradiction. The patch is still the only content.
                let mut args = vec![
                    "heal".to_string(),
                    "--diff".to_string(),
                    proposed.display().to_string(),
                    "--write".to_string(),
                ];
                if let Some(goal) = goal {
                    args.push("--goal".to_string());
                    args.push(goal.to_string());
                }
                if let Some(base) = base {
                    args.push("--base".to_string());
                    args.push(base.to_string());
                }
                args
            } else {
                if base.is_some() {
                    return Err("`base` applies to a patch; omit it for a whole-file write".to_string());
                }
                let path = path.ok_or("`path` is required for a whole-file write")?;
                let mut args = vec![
                    "heal".to_string(),
                    path.to_string(),
                    "--from".to_string(),
                    proposed.display().to_string(),
                    "--write".to_string(),
                ];
                if let Some(goal) = goal {
                    args.push("--goal".to_string());
                    args.push(goal.to_string());
                }
                args
            }
        }
        "rheo_inspect_img" => {
            let path = path.ok_or("`path` is required")?;
            let mut args = vec!["ask".to_string(), path.to_string()];
            if let Some(question) = text("question").filter(|question| !question.trim().is_empty()) {
                args.push(question.to_string());
            }
            if let Some(panels) = panels_argument(&arguments) {
                args.push("--panels".to_string());
                args.push(panels);
            }
            if let Some(region) = region_argument(&arguments) {
                args.push("--region".to_string());
                args.push(region);
            }
            if let Some(roles) = roles_argument(&arguments) {
                args.push("--roles".to_string());
                args.push(roles);
            }
            args
        }
        "rheo_inspect_video" => {
            let path = path.ok_or("`path` is required")?;
            let mut args = vec!["ask".to_string(), path.to_string()];
            if let Some(question) = text("question").filter(|question| !question.trim().is_empty()) {
                args.push(question.to_string());
            }
            if let Some(region) = region_argument(&arguments) {
                args.push("--region".to_string());
                args.push(region);
            }
            args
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
    if name == "rheo_inspect_img"
        || name == "rheo_inspect_video"
        || (name == "rheo_ask"
            && arguments
                .get("source")
                .and_then(Value::as_str)
                .is_some_and(is_vision_source))
    {
        // The long-lived MCP owns the vision session lease; the reaper stops
        // the shared server when this process dies.
        command.env("RHEO_VISION_SESSION", std::process::id().to_string());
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
    // `ask` answers with a verdict: a contract finding exits 1 and is the
    // answer, not a failed tool call. A write that refuses stays an error.
    let is_error = if name == "rheo_ask" {
        content.trim().is_empty()
    } else {
        !output.status.success()
    };
    Ok(json!({
        "content": [{"type": "text", "text": content}],
        "isError": is_error
    }))
}

fn is_image_source(path: &str) -> bool {
    matches!(
        std::path::Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("jpg" | "jpeg" | "png")
    )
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
    live_exe(std::env::current_exe().unwrap_or_else(|_| PathBuf::from("rheo")))
}

/// A rebuilt binary leaves `current_exe` as `... (deleted)`; the path now
/// points at the new binary. Prefer that live path so a long-lived MCP server
/// can still spawn the CLI after a rebuild.
fn live_exe(exe: PathBuf) -> PathBuf {
    let text = exe.to_string_lossy();
    if let Some(path) = text.strip_suffix(" (deleted)") {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return candidate;
        }
    }
    exe
}
