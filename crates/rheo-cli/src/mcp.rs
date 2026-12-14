//! `rheo mcp serve` — Rheo as a local MCP server.
//!
//! The server is a thin stdio transport over the shipped `rheo` CLI. It
//! advertises six unprefixed tools — `ask`, `edit`, `optimize`, `summarize`,
//! `generate_code`, `inspect_media` — because the server is already named
//! `rheo`. `edit` is the one raw-file mutation; `optimize --write` is the
//! gated fold write; `generate_code --write` is the gated additive codegen
//! write. The pre-rename names are accepted for one release, not listed.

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
                "serverInfo": {"name": "rheo", "version": "0.1.0"},
                "instructions": "Rheo is optional. Use `ask` only when an answer must cite a local file, document, or the local library. Use `edit` only when a code change needs a test that dies on the reverted production and the tree is clean; for a working diff use `rheo heal --diff <patch> --check` in the shell. Use `optimize` to preview a fold-aware code rewrite or a prose condensation; set `write` only for a gated code write or a labelled lossy prose copy. Use `generate_code` to preview cited additive code for a feature document or explicit feature prompt; set `write` only to apply through the gate, and expect a clarify response for ambiguous input. Use `summarize` for a read-only condensed prose projection of one document or code file. Use `inspect_media` only for local images or short videos. Do not call these tools for arithmetic, general knowledge, or simple file edits."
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
            "ask",
            "Read-only, cited answers over local sources. Use when the answer must cite a file, document, or the local library (report, audit, explain, check, simplify). Do not use for arithmetic, general knowledge, or edits; use your native tools for those. Returns text with spans, or a named refusal; it never changes the tree.",
            json!({
                "question": {"type": "string", "description": "The question or command prompt."},
                "source": {"type": "string", "description": "Optional document or code path; a relative path resolves under `root` or the server's working directory."},
                "root": root_property()
            }),
            &["question"]
        ),
        tool(
            "edit",
            "One gated mutation. `content` is a whole file or a unified patch. Use when a code change needs a test that fails on the reverted production and the tree is clean; for a working diff use `rheo heal --diff <patch> --check` in the shell instead. Rheo keeps a backup, runs the covering test, reverts the production, and refuses unless the test discriminates the change (red-before); a contradiction or a frozen path also refuses. Returns written or refused with a receipt.",
            json!({
                "path": {"type": "string", "description": "The file to write; omit for a patch."},
                "content": {"type": "string", "description": "The whole file, or a unified patch. Required."},
                "goal": {"type": "string", "description": "Optional claim; narrows the checked function."},
                "base": {"type": "string", "description": "For a patch, the clean git revision to apply against (default HEAD)."},
                "suite": {"type": "string", "description": "Optional test command, e.g. `cargo test --features v7`; the default is derived from the changed files."},
                "root": root_property()
            }),
            &["content"]
        ),
        tool(
            "optimize",
            "Preview or apply a fold-aware rewrite. A code file/directory/function returns certified, law-witnessed, and peephole rewrites plus duplicate folds; WGSL takes static safe cuts (unreachable helpers, duplicate pure lets); a prose document returns the invariance-witnessed condensation. The preview is the default and never writes. Set `write` for a gated code write; for prose, `lossy` previews the labelled lossy reading and `write` saves it beside the source. Do not use for formatting or general knowledge.",
            json!({
                "target": {"type": "string", "description": "A file, directory, `FILE:FN`, or `fn NAME in FILE`."},
                "write": {"type": "boolean", "description": "Apply the gated code rewrite, or save the prose copy. Default false.", "default": false},
                "lossy": {"type": "boolean", "description": "For a prose document, return a shortened reading summary. It drops detail, is never sound, and with `write` is saved beside the source, never over it. Default false.", "default": false},
                "root": root_property()
            }),
            &["target"]
        ),
        tool(
            "summarize",
            "Read-only condensed prose for one document or code file. A document returns the reader's labelled lossy condensation with its reduction; a code file returns its contract/mechanism prose. It never writes and never calls a lossy read sound. Use `ask` when the answer needs cited evidence.",
            json!({
                "path": {"type": "string", "description": "One document or code file, relative to `root` or the server's working directory."},
                "root": root_property()
            }),
            &["path"]
        ),
        tool(
            "generate_code",
            "Preview or apply additive code generated from a feature document or an explicit Feature:/Inputs:/Outputs:/Acceptance: prompt. Returns status, feature review rows, cited Generate rows, oracle and write receipt. Preview is the default and never writes. Set `write` to apply through the ChangeSet gate. Ambiguous input returns a clarify response. It never deletes code, never overwrites an existing file, and never uses a lossy prose summary.",
            json!({
                "document": {"type": "string", "description": "Path to a feature document, relative to `root` or absolute."},
                "prompt": {"type": "string", "description": "An explicit feature prompt with Feature:, Inputs:, Outputs:, and Acceptance: fields."},
                "write": {"type": "boolean", "description": "Apply the cited Generate rows through the gate. Default false.", "default": false},
                "root": root_property()
            }),
            &[]
        ),
        tool(
            "inspect_media",
            "Assess a local image or a short video (advisory, not attested). Images: .jpg/.jpeg/.png; `panels` splits a two-panel contact sheet and `roles` labels it. Video: .mp4/.webm up to 4 seconds. Boxes are estimates. Each panel is assessed independently; a comparison question refuses. Use for screenshots, renders, and frames; use `ask` for source code or docs.",
            json!({
                "path": {"type": "string", "description": "Media path, relative to `root` or the server's working directory."},
                "question": {"type": "string", "description": "Optional focus question; omit for the default overall/objects/oddities review."},
                "panels": {"type": "integer", "minimum": 1, "maximum": 2, "description": "For an image, split a contact sheet into a two-panel strip (1 or 2)."},
                "region": {"type": "string", "description": "Optional focus box `x1,y1,x2,y2` in pixels."},
                "roles": {"type": "array", "items": {"type": "string"}, "maxItems": 2, "description": "For a two-panel split, one role per panel left to right."},
                "root": root_property()
            }),
            &["path"]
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
    // Advertise three names; accept the pre-rename names for one release.
    let name = match name {
        "rheo_ask" => "ask",
        "rheo_write" => "edit",
        "rheo_optimize" => "optimize",
        "rheo_summarize" | "rheo_summarise" => "summarize",
        "rheo_generate_code" => "generate_code",
        "inspect" | "rheo_inspect_img" | "rheo_inspect_video" => "inspect_media",
        other => other,
    };
    let text = |key: &str| arguments.get(key).and_then(Value::as_str);
    let root = text("root");
    let path = text("path");
    let goal = text("goal");
    let base = text("base");
    let content = text("content");
    let mut cleanup: Option<PathBuf> = None;
    if name == "inspect_media"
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
        "ask" => {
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
        "edit" => {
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
                if let Some(suite) = text("suite") {
                    args.push("--test".to_string());
                    args.push(suite.to_string());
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
        "optimize" => {
            let target = text("target").ok_or("`target` is required")?;
            let mut args = vec!["optimize".to_string(), target.to_string()];
            if arguments
                .get("write")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                args.push("--write".to_string());
            }
            if arguments
                .get("lossy")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                args.push("--lossy".to_string());
            }
            args
        }
        "summarize" => {
            let path = text("path").ok_or("`path` is required")?;
            vec!["summarize".to_string(), path.to_string()]
        }
        "generate_code" => {
            let document = text("document");
            let prompt = text("prompt");
            let mut args = vec!["generate".to_string()];
            match (document, prompt) {
                (Some(_), Some(_)) => {
                    return Err("give `document` or `prompt`, not both".to_string());
                }
                (None, None) => return Err("`document` or `prompt` is required".to_string()),
                (Some(document), None) => {
                    args.push("--document".to_string());
                    args.push(document.to_string());
                }
                (None, Some(prompt)) => {
                    args.push("--prompt".to_string());
                    args.push(prompt.to_string());
                }
            }
            args.push("--json".to_string());
            if arguments
                .get("write")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                args.push("--write".to_string());
            }
            args
        }
        "inspect_media" => {
            let path = path.ok_or("`path` is required")?;
            let video = Path::new(path)
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| matches!(extension.to_ascii_lowercase().as_str(), "mp4" | "webm"));
            let mut args = vec!["ask".to_string(), path.to_string()];
            if let Some(question) = text("question").filter(|question| !question.trim().is_empty()) {
                args.push(question.to_string());
            }
            if !video {
                if let Some(panels) = panels_argument(&arguments) {
                    args.push("--panels".to_string());
                    args.push(panels);
                }
                if let Some(roles) = roles_argument(&arguments) {
                    args.push("--roles".to_string());
                    args.push(roles);
                }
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
    if name == "inspect_media"
        || (name == "ask"
            && arguments
                .get("source")
                .and_then(Value::as_str)
                .is_some_and(is_vision_source))
    {
        // The long-lived MCP owns the vision session lease; the reaper stops
        // the shared server when this process dies.
        command.env("RHEO_VISION_SESSION", std::process::id().to_string());
    }
    let started = Instant::now();
    let result = run_bounded(command, budget(), "rheo");
    if let Some(path) = &cleanup {
        let _ = std::fs::remove_file(path);
    }
    let output = match result {
        Ok(output) => output,
        Err(reason) => {
            log_usage(name, started.elapsed().as_millis(), true, root);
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
    let is_error = if name == "ask" {
        content.trim().is_empty()
    } else {
        !output.status.success()
    };
    log_usage(name, started.elapsed().as_millis(), is_error, root);
    Ok(json!({
        "content": [{"type": "text", "text": content}],
        "isError": is_error
    }))
}

/// Local usage log: tool, duration, error, root. No arguments, no content.
/// `RHEO_MCP_LOG=0` disables; a path overrides; unset writes
/// `~/.cache/rheo/mcp-usage.jsonl`.
fn log_usage(tool: &str, ms: u128, error: bool, root: Option<&str>) {
    let setting = std::env::var("RHEO_MCP_LOG").ok();
    if setting.as_deref() == Some("0") {
        return;
    }
    let path = match setting.as_deref() {
        Some("1") | None => std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(".cache/rheo/mcp-usage.jsonl")),
        Some(path) => Some(PathBuf::from(path)),
    };
    let Some(path) = path else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    // Only today's events: a log last written on an earlier UTC day is
    // truncated before the first event of the new day.
    let today = ts / 86_400;
    let stale = std::fs::metadata(&path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
        .is_some_and(|stamp| stamp.as_secs() / 86_400 != today);
    if stale {
        let _ = std::fs::write(&path, "");
    }
    let line = json!({
        "ts": ts,
        "tool": tool,
        "ms": ms,
        "error": error,
        "root": root,
    })
    .to_string();
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(file, "{line}");
    }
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
