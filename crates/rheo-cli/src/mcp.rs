//! `rheo mcp serve` — Rheo as a local MCP server.
//!
//! The server is a thin stdio transport over the shipped `rheo` CLI. It
//! advertises `rheo-help` first, then the unprefixed tools `ask`, `review`,
//! `edit`, `optimize`, `summarize`, `generate_code`, `inspect_media`, plus
//! `change`, `undo`, `verify`, and `gate` — the server is already named
//! `rheo`. `edit` is the one raw-file mutation; `optimize --write` is the
//! gated fold write; `generate_code --write` is the gated additive codegen
//! write. The pre-rename names are accepted for one release, not listed.

use rheo_host::view::WorkspaceView;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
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
        [other] => Err(format!(
            "mcp: unknown argument `{other}`; use `rheo mcp serve`"
        )),
        _ => Err("mcp: use `rheo mcp serve`".to_string()),
    }
}

#[derive(Default)]
struct SessionCache {
    views: BTreeMap<PathBuf, WorkspaceView>,
}

impl SessionCache {
    fn root_key(root: &Path) -> Result<PathBuf, String> {
        root.canonicalize()
            .map_err(|error| format!("{}: {error}", root.display()))
    }

    fn snapshot(&mut self, root: &Path) -> Result<String, String> {
        let key = Self::root_key(root)?;
        if let Some(view) = self.views.get_mut(&key) {
            let _ = view.refresh_if_stale()?;
            return Ok(view.snapshot_id().to_string());
        }
        let view = WorkspaceView::open(&key)?;
        let snapshot = view.snapshot_id().to_string();
        self.views.insert(key, view);
        Ok(snapshot)
    }

    fn refresh(&mut self, root: &Path) -> Result<String, String> {
        let key = Self::root_key(root)?;
        match self.views.get_mut(&key) {
            Some(view) => {
                view.refresh()?;
                Ok(view.snapshot_id().to_string())
            }
            None => {
                let view = WorkspaceView::open(&key)?;
                let snapshot = view.snapshot_id().to_string();
                self.views.insert(key, view);
                Ok(snapshot)
            }
        }
    }

    fn stats(&mut self, root: &Path) -> Option<Value> {
        let key = Self::root_key(root).ok()?;
        let view = self.views.get_mut(&key)?;
        let _ = view.refresh_if_stale();
        Some(view.cache_stats())
    }
}

fn operation_root(operation: &crate::operations::Operation) -> PathBuf {
    match operation.root() {
        Some(root) => {
            let path = PathBuf::from(root);
            if path.is_absolute() {
                path
            } else {
                std::env::current_dir()
                    .map(|cwd| cwd.join(&path))
                    .unwrap_or(path)
            }
        }
        None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    }
}

fn is_verdict(canonical: &str) -> bool {
    matches!(canonical, "ask" | "review")
}

fn operation_mutates(operation: &crate::operations::Operation) -> bool {
    match operation {
        crate::operations::Operation::Ask(_)
        | crate::operations::Operation::Review(_)
        | crate::operations::Operation::Summarize(_)
        | crate::operations::Operation::InspectMedia(_)
        | crate::operations::Operation::Verify(_)
        | crate::operations::Operation::Gate(_)
        | crate::operations::Operation::Help
        | crate::operations::Operation::Demo { .. } => false,
        crate::operations::Operation::Edit(args) => args.write,
        crate::operations::Operation::Undo(_) => true,
        crate::operations::Operation::Optimize(args) => args.write,
        crate::operations::Operation::GenerateCode(args) => args.write,
    }
}

fn attach_snapshot(mut structured: Value, snapshot: Option<String>) -> Value {
    if let Some(snapshot) = snapshot
        && let Some(object) = structured.as_object_mut()
    {
        object.entry("snapshot").or_insert(json!(snapshot));
    }
    structured
}

fn attach_view(mut structured: Value, stats: Option<Value>) -> Value {
    if let Some(stats) = stats
        && let Some(object) = structured.as_object_mut()
    {
        object.insert("view".to_string(), stats);
    }
    structured
}

/// Handle one MCP JSON-RPC line and write its response. Kept separate from
/// the blocking stdin loop so shutdown can drain requests between reads.
fn handle_stdin_request(line: &str, sessions: &mut SessionCache, stdout: &mut io::Stdout) {
    if line.trim().is_empty() {
        return;
    }
    if line.len() > MAX_FRAME {
        let _ = writeln!(
            stdout,
            "{}",
            json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":format!("a request exceeds {MAX_FRAME} bytes")}})
        );
        let _ = stdout.flush();
        return;
    }
    let request: Value = match serde_json::from_str(line) {
        Ok(request) => request,
        Err(error) => {
            let _ = writeln!(
                stdout,
                "{}",
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":error.to_string()}})
            );
            let _ = stdout.flush();
            return;
        }
    };
    let method = request
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if method.starts_with("notifications/") {
        return;
    }
    let id = request.get("id").cloned();
    let trace_started = Instant::now();
    let response = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "rheo", "version": "0.1.0"},
            "instructions": "Call `rheo-help` first for the README, build git hash, and tool guide. While writing or reviewing code: use the typed `review` tool (`path`, `mode: audit|explain|check|report`, optional `function`) or `ask` with the same prompt strings; `check` is round-trip and documented-contract only and never runs tests (use `gate` or the shell suite for tests). Use `summarize` for a quick contract/mechanism digest and `optimize` to preview folds or dead-code candidates. Use `edit` only for a tracked file in a clean tree when a discriminating test exists; for new/untracked scaffolding use native writes and the suite, then commit first. Include a short `intent` on writes (free-text metadata; omitted writes record `intent: unset`; `goal` remains the checked claim). After a successful write `suggest` (default true) appends a read-only optimize follow-up over changed paths; it is never applied. Use `generate_code` for a Feature document or explicit Feature prompt (preview by default; `write` applies through the gate); use `change` as the canonical plan preview/apply when unsure which write tool fits. `inspect_media` is only for local images or short videos. Prefer native read/edit tools for quick scaffolding and use Rheo for verification, review, and witnessed changes. Do not use Rheo for arithmetic or general knowledge."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => call(&request["params"], sessions).map_err(RpcError::Params),
        other => Err(RpcError::Method(format!("unknown method `{other}`"))),
    };
    let trace_sample = match &response {
        Ok(value) if method == "tools/call" => value
            .pointer("/content/0/text")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| value.to_string()),
        Ok(value) => value.to_string(),
        Err(error) => error.message().to_string(),
    };
    let trace_error = response.is_err()
        || response
            .as_ref()
            .ok()
            .and_then(|value| value.get("isError").and_then(Value::as_bool))
            .unwrap_or(false);
    rheo_host::trace::log(
        "mcp",
        method,
        request.get("params").unwrap_or(&Value::Null),
        &trace_sample,
        trace_error,
        trace_started.elapsed().as_millis(),
    );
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

fn serve_stdio() -> Result<ExitCode, String> {
    install_stdio_shutdown();
    let mut stdout = io::stdout();
    let mut sessions = SessionCache::default();
    let mut buffer: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut eof = false;
    loop {
        while let Some(position) = buffer.iter().position(|byte| *byte == b'\n') {
            let line_bytes: Vec<u8> = buffer.drain(..=position).collect();
            let line = String::from_utf8_lossy(&line_bytes);
            handle_stdin_request(line.trim_end_matches(['\r', '\n']), &mut sessions, &mut stdout);
        }
        if buffer.len() > MAX_FRAME {
            let message = json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":format!("a request exceeds {MAX_FRAME} bytes")}});
            let _ = writeln!(stdout, "{message}");
            let _ = stdout.flush();
            buffer.clear();
        }
        if MCP_SHUTDOWN.load(Ordering::SeqCst) {
            break;
        }
        if eof {
            break;
        }
        let read = unsafe {
            libc::read(
                0,
                chunk.as_mut_ptr() as *mut libc::c_void,
                chunk.len(),
            )
        };
        if read > 0 {
            buffer.extend_from_slice(&chunk[..read as usize]);
            continue;
        }
        if read == 0 {
            eof = true;
            continue;
        }
        let error = io::Error::last_os_error();
        match error.kind() {
            io::ErrorKind::Interrupted => continue,
            io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            _ => break,
        }
    }
    if !buffer.is_empty() {
        let line = String::from_utf8_lossy(&buffer);
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            handle_stdin_request(trimmed, &mut sessions, &mut stdout);
        }
    }
    Ok(ExitCode::SUCCESS)
}

static MCP_SHUTDOWN: AtomicBool = AtomicBool::new(false);

extern "C" fn request_mcp_shutdown(_signal: libc::c_int) {
    MCP_SHUTDOWN.store(true, Ordering::SeqCst);
}

/// Install graceful shutdown for the stdio transport: SIGTERM/SIGINT let the
/// in-flight request finish and flush its response, then the loop exits.
fn install_stdio_shutdown() {
    unsafe {
        libc::signal(libc::SIGTERM, request_mcp_shutdown as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, request_mcp_shutdown as *const () as libc::sighandler_t);
        let flags = libc::fcntl(0, libc::F_GETFL, 0);
        if flags >= 0 {
            libc::fcntl(0, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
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

fn tools() -> Value {
    let list: Vec<Value> = crate::operations::tools()
        .iter()
        .map(crate::operations::tool_json)
        .collect();
    json!(list)
}

fn edit_paths(args: &crate::operations::EditArgs) -> Vec<String> {
    if let Some(path) = &args.path {
        return vec![path.clone()];
    }
    crate::diff::parse(&args.content)
        .map(|patch| patch.paths())
        .unwrap_or_default()
}

/// A read-only optimize preview for changed paths after a successful write.
/// It is appended after the write receipt and never changes the write result.
fn follow_up_for_edit(
    operation: &crate::operations::Operation,
) -> Option<(String, Value)> {
    let crate::operations::Operation::Edit(args) = operation else {
        return None;
    };
    if !args.write || !args.suggest {
        return None;
    }
    let paths: Vec<String> = edit_paths(args)
        .into_iter()
        .filter(|path| !rheo_code::code_reader::is_prose_path(Path::new(path)))
        .collect();
    if paths.is_empty() {
        return None;
    }
    let root = operation_root(operation).display().to_string();
    let mut text = String::from("follow-up (read-only, not applied):\n");
    let mut reports = Vec::new();
    let mut has_suggestions = false;
    let mut has_error = false;
    for path in paths {
        let follow = crate::operations::Operation::Optimize(crate::operations::OptimizeArgs {
            target: path.clone(),
            write: false,
            lossy: false,
            json: true,
            root: Some(root.clone()),
        });
        match crate::operations::execute_in_process(&follow) {
            Ok(result) => {
                let success =
                    matches!(&result.code, Ok(code) if *code == ExitCode::SUCCESS);
                let value = serde_json::from_str::<Value>(result.stdout.trim()).ok();
                let status = value
                    .as_ref()
                    .and_then(|value| value.get("status").and_then(Value::as_str))
                    .unwrap_or("unknown");
                let edits = value
                    .as_ref()
                    .and_then(|value| value.get("edits").and_then(Value::as_array))
                    .map(Vec::len)
                    .unwrap_or(0);
                let folds = value
                    .as_ref()
                    .and_then(|value| value.get("folds").and_then(Value::as_array))
                    .map(Vec::len)
                    .unwrap_or(0);
                let refused = value
                    .as_ref()
                    .and_then(|value| value.get("refused").and_then(Value::as_array))
                    .map(Vec::len)
                    .unwrap_or(0);
                let effective_status = if !success {
                    "error"
                } else if edits == 0 && folds == 0 {
                    "none"
                } else {
                    status
                };
                if success && status == "proposed" {
                    has_suggestions = true;
                }
                if !success {
                    has_error = true;
                }
                text.push_str(&format!(
                    "  {path}: {} ({} edits, {} folds, {} refused)\n",
                    effective_status, edits, folds, refused
                ));
                let apply_hint = format!("rheo optimize {path} --write");
                if let Some(value) = &value
                    && (edits > 0 || folds > 0)
                {
                    text.push_str(&format!(
                        "    apply: {apply_hint} (preview only; applying runs its own gate)\n"
                    ));
                    for edit in value
                        .get("edits")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        let name = edit
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("?");
                        let covering = edit
                            .get("applies")
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        text.push_str(&format!(
                            "    edit: {name} (covering test: {covering})\n"
                        ));
                        let before = edit.get("before").and_then(Value::as_str).unwrap_or("");
                        let after = edit.get("after").and_then(Value::as_str).unwrap_or("");
                        if !before.is_empty() || !after.is_empty() {
                            text.push_str(&rheo_host::docdrift::unified_diff(
                                Path::new(&format!("{path}:{name}")),
                                before,
                                after,
                            ));
                        }
                    }
                    for fold in value
                        .get("folds")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        if let Some(fold) = fold.as_str() {
                            text.push_str(&format!("    fold: {fold}\n"));
                        }
                    }
                }
                reports.push(json!({
                    "path": path,
                    "status": effective_status,
                    "edits": edits,
                    "folds": folds,
                    "refused": refused,
                    "apply_hint": apply_hint,
                    "report": value,
                }));
            }
            Err(reason) => {
                has_error = true;
                text.push_str(&format!("  {path}: error: {reason}\n"));
                reports.push(json!({
                    "path": path,
                    "status": "error",
                    "reason": reason,
                }));
            }
        }
    }
    let status = if has_error {
        "partial"
    } else if has_suggestions {
        "suggestions"
    } else {
        "none"
    };
    Some((
        text,
        json!({"applied": false, "status": status, "paths": reports}),
    ))
}

fn attach_edit_intent(mut structured: Value, operation: &crate::operations::Operation) -> Value {
    if let crate::operations::Operation::Edit(args) = operation
        && let Some(object) = structured.as_object_mut()
    {
        object.insert(
            "intent".to_string(),
            json!(args.intent.as_deref().unwrap_or("unset")),
        );
    }
    structured
}

fn call(params: &Value, sessions: &mut SessionCache) -> Result<Value, String> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or("missing tool name")?;
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let operation = crate::operations::parse(name, &arguments)?;
    let canonical = operation.canonical_name();
    if matches!(operation, crate::operations::Operation::Help) {
        let started = Instant::now();
        let text = rheo_host::readme_text();
        log_usage(canonical, started.elapsed().as_millis(), false, None);
        return Ok(json!({
            "content": [{"type": "text", "text": text}],
            "structuredContent": {
                "status": "ok",
                "operation": canonical,
                "body": text,
                "is_error": false
            },
            "isError": false
        }));
    }
    if let crate::operations::Operation::InspectMedia(args) = &operation
        && Path::new(&args.path).is_relative()
        && !Path::new(&args.path).is_file()
        && args.root.is_none()
    {
        let cwd = std::env::current_dir()
            .map(|dir| dir.display().to_string())
            .unwrap_or_else(|_| ".".to_string());
        return Err(format!(
            "vision source not found: {} (relative to {cwd}; pass `root` or an absolute path)",
            args.path
        ));
    }
    if let crate::operations::Operation::GenerateCode(args) = &operation {
        let root = args
            .root
            .as_deref()
            .map(Path::new)
            .unwrap_or_else(|| Path::new("."));
        let root_path = operation_root(&operation);
        let snapshot_before = sessions.snapshot(&root_path).ok();
        let started = Instant::now();
        return match crate::generate::run_operation(
            root,
            args.document.as_deref(),
            args.prompt.as_deref(),
            args.write,
        ) {
            Ok(report) => {
                let data = report.to_json();
                let text =
                    serde_json::to_string_pretty(&data).map_err(|error| error.to_string())?;
                let is_error = !report.ok();
                let snapshot = if args.write {
                    sessions.refresh(&root_path).ok()
                } else {
                    snapshot_before
                };
                let stats = sessions.stats(&root_path);
                log_usage(
                    canonical,
                    started.elapsed().as_millis(),
                    is_error,
                    args.root.as_deref(),
                );
                Ok(json!({
                    "content": [{"type": "text", "text": text}],
                    "structuredContent": attach_view(attach_snapshot(data, snapshot), stats),
                    "isError": is_error
                }))
            }
            Err(error) => {
                log_usage(
                    canonical,
                    started.elapsed().as_millis(),
                    true,
                    args.root.as_deref(),
                );
                Ok(json!({
                    "content": [{"type": "text", "text": error}],
                    "structuredContent": {
                        "status": "error",
                        "error_class": "error",
                        "message": error
                    },
                    "isError": true
                }))
            }
        };
    }
    if std::env::var_os("RHEO_BIN").is_none() {
        let root = operation.root();
        let root_path = operation_root(&operation);
        let snapshot_before = sessions.snapshot(&root_path).ok();
        let started = Instant::now();
        let result = match crate::operations::execute_in_process(&operation) {
            Ok(result) => result,
            Err(reason) => {
                log_usage(canonical, started.elapsed().as_millis(), true, root);
                return Ok(json!({
                    "content": [{"type": "text", "text": reason}],
                    "structuredContent": {
                        "status": "error",
                        "operation": canonical,
                        "error_class": "error",
                        "message": reason
                    },
                    "isError": true
                }));
            }
        };
        let mut content = result.stdout.clone();
        if let Err(error) = &result.code {
            if !content.is_empty() && !content.ends_with('\n') {
                content.push('\n');
            }
            content.push_str(&format!("rheo: {error}"));
        }
        content.push_str(&result.stderr);
        let success = matches!(&result.code, Ok(code) if *code == ExitCode::SUCCESS);
        let is_error = if is_verdict(canonical) {
            content.trim().is_empty()
        } else {
            !success
        };
        let follow_up = if !is_error {
            follow_up_for_edit(&operation)
        } else {
            None
        };
        if let Some((follow_text, _)) = &follow_up {
            if !content.ends_with('\n') {
                content.push('\n');
            }
            content.push_str(follow_text);
        }
        let mut structured = serde_json::from_str::<Value>(result.stdout.trim()).unwrap_or_else(|_| {
            json!({
                "status": if is_error { "error" } else { "ok" },
                "operation": canonical,
                "body": content,
                "is_error": is_error,
            })
        });
        if let Some((_, value)) = follow_up
            && let Some(object) = structured.as_object_mut()
        {
            object.insert("follow_up".to_string(), value);
        }
        let structured = attach_edit_intent(structured, &operation);
        let snapshot = if operation_mutates(&operation) {
            sessions.refresh(&root_path).ok()
        } else {
            snapshot_before
        };
        let stats = sessions.stats(&root_path);
        let structured = attach_view(attach_snapshot(structured, snapshot), stats);
        log_usage(canonical, started.elapsed().as_millis(), is_error, root);
        return Ok(json!({
            "content": [{"type": "text", "text": content}],
            "structuredContent": structured,
            "isError": is_error
        }));
    }
    let (cli, cleanup) = operation.prepare_cli()?;
    let root = operation.root();
    let bin = std::env::var_os("RHEO_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(rheo_bin);
    let mut command = Command::new(&bin);
    command.args(&cli);
    if let Some(root) = root {
        command.current_dir(root);
    }
    let vision = matches!(operation, crate::operations::Operation::InspectMedia(_))
        || matches!(
            &operation,
            crate::operations::Operation::Ask(args)
                if args
                    .source
                    .as_deref()
                    .is_some_and(crate::operations::is_vision_source)
        );
    if vision {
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
            log_usage(canonical, started.elapsed().as_millis(), true, root);
            return Ok(json!({
                "content": [{"type": "text", "text": reason}],
                "structuredContent": {
                    "status": "error",
                    "error_class": "timeout",
                    "message": reason
                },
                "isError": true
            }));
        }
    };
    let mut content = String::from_utf8_lossy(&output.stdout).to_string();
    content.push_str(&String::from_utf8_lossy(&output.stderr));
    // `ask`/`review` answer with a verdict: a contract finding exits 1 and is
    // the answer, not a failed tool call. A write that refuses stays an error.
    let is_error = if is_verdict(canonical) {
        content.trim().is_empty()
    } else {
        !output.status.success()
    };
    let follow_up = if !is_error {
        follow_up_for_edit(&operation)
    } else {
        None
    };
    if let Some((follow_text, _)) = &follow_up {
        if !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(follow_text);
    }
    let mut structured = serde_json::from_str::<Value>(&content).unwrap_or_else(|_| {
        json!({
            "status": if is_error { "error" } else { "ok" },
            "operation": canonical,
            "body": content,
            "is_error": is_error,
        })
    });
    if let Some((_, value)) = follow_up
        && let Some(object) = structured.as_object_mut()
    {
        object.insert("follow_up".to_string(), value);
    }
    let structured = attach_edit_intent(structured, &operation);
    log_usage(canonical, started.elapsed().as_millis(), is_error, root);
    Ok(json!({
        "content": [{"type": "text", "text": content}],
        "structuredContent": structured,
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
