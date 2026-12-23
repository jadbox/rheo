//! `rheo mcp serve` — Rheo as a local MCP server.
//!
//! The server is a thin stdio transport over the shipped `rheo` CLI. It
//! advertises one compact surface: `help`, `read`, `grep`, `ask`, `agent_task`,
//! `review`, `change` (alias `write`), `optimize`, `generate_code`, `gate`,
//! `undo`, `inspect_image`, and `inspect_video`.
//! The names are prefix-neutral because MCP clients already prefix them with
//! the server name. Compatibility names (`edit`, `summarize`, `move`, `verify`,
//! and `rheo-help`) remain callable but are not listed.

use rheo_host::conversation::{ConversationState, FollowupResolution, TurnObservation, TurnScope};
use rheo_host::view::WorkspaceView;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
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
pub struct SessionCache {
    views: BTreeMap<PathBuf, WorkspaceView>,
    conversations: BTreeMap<String, ConversationState>,
    recent_acts: BTreeMap<String, Vec<String>>,
    pending_failures: BTreeMap<String, rheo_host::holon_router::FailureSignature>,
    folded_digests: BTreeSet<String>,
}

fn sync_staging_if_changed(model_dir: &Path, before: Option<Vec<u8>>) {
    if rheo_host::privacy::staging_bytes(model_dir) != before {
        let _ = rheo_host::holon_ledger::sync_field_to_ledger(model_dir);
    }
}

fn apply_verified_edit_feedback(
    sessions: &mut SessionCache,
    root: &Path,
    party: &str,
    operation: &crate::operations::Operation,
    structured: &Value,
) {
    let Some(model_dir) = rheo_host::privacy::model_dir_for(Some(root)) else {
        return;
    };
    let mut paths: Vec<String> = Vec::new();
    if let crate::operations::Operation::Edit(args) = operation {
        if let Some(path) = &args.path {
            paths.push(path.clone());
        }
        for edit in &args.edits {
            paths.push(edit.path.clone());
        }
    }
    if let Some(obj) = structured.get("changed").and_then(Value::as_array) {
        for item in obj {
            if let Some(p) = item.get("path").and_then(Value::as_str) {
                paths.push(p.to_string());
            }
        }
    }
    paths.sort();
    paths.dedup();
    for rel in paths {
        // Verified edit feedback grants OracleGreen to code forms; prose is
        // folded on read, so doc edits do not pay the ledger sync here.
        if !rel.ends_with(".rs") {
            continue;
        }
        let full = if Path::new(&rel).is_absolute() {
            PathBuf::from(&rel)
        } else {
            root.join(&rel)
        };
        let Ok(raw) = std::fs::read_to_string(&full) else {
            continue;
        };
        let kind = "code";
        let digest = format!(
            "{}|{:x}",
            full.display(),
            rheo_reason::canonical::fnv1a64(raw.as_bytes())
        );
        if !sessions.folded_digests.insert(digest) {
            continue;
        }
        let staging_before = rheo_host::privacy::staging_bytes(&model_dir);
        let pool = rheo_host::privacy::load_staging(&model_dir).unwrap_or_default();
        let _ = rheo_host::holon_router::fold(
            &model_dir,
            party,
            &format!("session:{party}"),
            rheo_host::holon_router::Fold::Source {
                kind: kind.to_string(),
                origin: format!("session:{party}"),
                text: raw.clone(),
            },
        );
        for rec in pool.records {
            if rec.candidate.kind == "code_form" {
                let tag_hit = rec
                    .candidate
                    .pattern
                    .get("source_kind")
                    .is_none_or(|v| v.as_str() == Some(kind));
                if tag_hit {
                    let _ = rheo_host::privacy::enfold_form(
                        &model_dir,
                        party,
                        &rec.candidate,
                        Some(rheo_host::privacy::CorroborationChannel::OracleGreen),
                    );
                }
            }
        }
        sync_staging_if_changed(&model_dir, staging_before);
    }
}

fn operation_recovery_hint(operation: &crate::operations::Operation) -> (String, String) {
    match operation {
        crate::operations::Operation::Edit(args) => {
            if let Some(first_snap) = args.snapshot_files.first() {
                ("snapshot_files".to_string(), first_snap.clone())
            } else if let Some(symbol) = &args.symbol {
                ("symbol_scope".to_string(), symbol.clone())
            } else if let Some(path) = &args.path {
                ("edit".to_string(), path.clone())
            } else {
                ("edit".to_string(), String::new())
            }
        }
        crate::operations::Operation::Ask(args) => {
            ("reframe_query".to_string(), args.question.clone())
        }
        other => (other.canonical_name().to_string(), String::new()),
    }
}

fn record_mcp_chain(
    sessions: &mut SessionCache,
    root: &Path,
    party: &str,
    operation: &crate::operations::Operation,
    is_error: bool,
    content: &mut String,
    structured: &mut Value,
) {
    let canonical = operation.canonical_name();
    let recovery_hint = operation_recovery_hint(operation);
    let key = conversation_key(root, party);
    if is_error {
        if let Some(failure) =
            rheo_host::holon_router::extract_failure_signature(canonical, content)
        {
            let recalled_rules =
                rheo_host::holon_router::recall_causal_rules(root, party).unwrap_or_default();
            if let Some(proposal) =
                rheo_host::holon_router::plan_self_heal(&failure, &recalled_rules)
            {
                if let Some(object) = structured.as_object_mut() {
                    object.insert(
                        "self_heal".to_string(),
                        serde_json::to_value(&proposal).unwrap_or(Value::Null),
                    );
                }
                if !content.ends_with('\n') {
                    content.push('\n');
                }
                content.push_str(&format!(
                    "self-heal: {}({}) — {}\n",
                    proposal.action_kind, proposal.argument, proposal.rationale
                ));
            }
            sessions.pending_failures.insert(key.clone(), failure);
        }
    } else if let Some(failure) = sessions.pending_failures.remove(&key) {
        let (action_kind, action_arg) = if !recovery_hint.1.trim().is_empty() {
            (recovery_hint.0.as_str(), recovery_hint.1.as_str())
        } else {
            (recovery_hint.0.as_str(), failure.target.as_str())
        };
        let rule = rheo_host::holon_router::compile_causal_rule(
            &failure,
            action_kind,
            action_arg,
            "verified",
        );
        let model_dir = rheo_host::privacy::model_dir_for(Some(root));
        let _ =
            rheo_host::holon_router::record_causal_rule(root, model_dir.as_deref(), party, &rule);
    }
    if !is_error && (canonical == "read" || canonical == "edit") {
        if canonical == "edit" {
            apply_verified_edit_feedback(sessions, root, party, operation, structured);
        } else if let Some(model_dir) = rheo_host::privacy::model_dir_for(Some(root))
            && let Some(path) = structured.get("path").and_then(Value::as_str)
        {
            let full = if Path::new(path).is_absolute() {
                PathBuf::from(path)
            } else {
                root.join(path)
            };
            let source_kind = if path.ends_with(".rs") {
                Some("code")
            } else if path.ends_with(".md") || path.ends_with(".txt") {
                Some("prose")
            } else {
                None
            };
            if let Some(kind) = source_kind
                && let Ok(raw) = std::fs::read_to_string(&full)
            {
                let digest = format!(
                    "{}|{:x}",
                    full.display(),
                    rheo_reason::canonical::fnv1a64(raw.as_bytes())
                );
                if sessions.folded_digests.insert(digest) {
                    let staging_before = rheo_host::privacy::staging_bytes(&model_dir);
                    let _ = rheo_host::holon_router::fold(
                        &model_dir,
                        party,
                        &format!("session:{party}"),
                        rheo_host::holon_router::Fold::Source {
                            kind: kind.to_string(),
                            origin: format!("session:{party}"),
                            text: raw,
                        },
                    );
                    sync_staging_if_changed(&model_dir, staging_before);
                }
            }
        }
    }
    let history = sessions.recent_acts.entry(key).or_default();
    let refused_tag = format!("{canonical}:refused");
    if is_error {
        if let Ok(chains) = rheo_host::holon_router::recall_session_chains(root, party)
            && let Some(recalled) = chains
                .iter()
                .find(|chain| chain.steps.first().map(String::as_str) == Some(refused_tag.as_str()))
        {
            if let Some(object) = structured.as_object_mut() {
                object.insert("recalled_chain".to_string(), json!(recalled.steps));
            }
            let rendered = recalled.steps.join(" -> ");
            if !content.ends_with('\n') {
                content.push('\n');
            }
            content.push_str(&format!("recalled next: {rendered}\n"));
        }
        history.push(refused_tag);
    } else {
        let verified_tag = format!("{canonical}:verified");
        if history
            .last()
            .is_some_and(|last| last.ends_with(":refused"))
        {
            let mut steps = history.clone();
            steps.push(verified_tag.clone());
            let chain = rheo_host::holon_router::OperatorChain::new(steps, "verified");
            if let Some(model_dir) = rheo_host::privacy::model_dir_for(Some(root)) {
                let _ =
                    rheo_host::holon_router::record_operator_chain(root, &model_dir, party, &chain);
            } else if let Ok(store) = rheo_host::privacy::PrivateStore::open(root, party) {
                let _ = store.record(rheo_host::privacy::PrivateEpisode {
                    id: chain.key(),
                    party: party.to_string(),
                    session: party.to_string(),
                    act: "operator_chain".to_string(),
                    raw_facts: vec![chain.steps.join(" -> ")],
                    claims: Vec::new(),
                    prompts: Vec::new(),
                    paths: Vec::new(),
                    symbols: Vec::new(),
                    quotes: Vec::new(),
                    proofs: Vec::new(),
                    outcome: chain.outcome.clone(),
                    structure: json!({
                        "kind": "operator_chain",
                        "steps": chain.steps,
                        "outcome": chain.outcome,
                    }),
                });
            }
            history.clear();
        }
        history.push(verified_tag);
    }
    if history.len() > 4 {
        let drop_count = history.len() - 4;
        history.drain(0..drop_count);
    }
}

struct PendingConversation {
    key: String,
    session: String,
    question: String,
    scope: TurnScope,
}

fn conversation_key(root: &Path, session: &str) -> String {
    format!("{}::{}", root.display(), session)
}

fn ask_scope(root: &Path, source: Option<&str>) -> TurnScope {
    let Some(source) = source else {
        return TurnScope::default();
    };
    let path = if Path::new(source).is_absolute() {
        PathBuf::from(source)
    } else {
        root.join(source)
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            TurnScope::from_documents([(source, text.as_str())], None).with_source(Some(source))
        }
        Err(_) => TurnScope::default().with_source(Some(source)),
    }
}

fn attach_conversation(
    mut structured: Value,
    sessions: &SessionCache,
    pending: Option<&PendingConversation>,
) -> Value {
    let Some(pending) = pending else {
        return structured;
    };
    let Some(state) = sessions.conversations.get(&pending.key) else {
        return structured;
    };
    if let Some(object) = structured.as_object_mut() {
        object.insert(
            "conversation".to_string(),
            json!({
                "session": pending.session,
                "turns": state.turns,
                "effective_question": pending.question,
                "status": state.current.as_ref().map(|current| current.status.label()),
                "pending_gap": state.current.as_ref().and_then(|current| current.pending_gap.clone()),
                "source": state.current.as_ref().and_then(|current| current.scope.source.clone()),
            }),
        );
    }
    structured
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

    /// Cache stats for the view already pinned/refreshed by this call. The
    /// caller refreshes through `snapshot`/`refresh`; scanning here again
    /// repeated a whole-tree hash on every request.
    fn stats_current(&self, root: &Path) -> Option<Value> {
        let key = Self::root_key(root).ok()?;
        self.views.get(&key).map(WorkspaceView::cache_stats)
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
        | crate::operations::Operation::Read(_)
        | crate::operations::Operation::Grep(_)
        | crate::operations::Operation::Review(_)
        | crate::operations::Operation::Summarize(_)
        | crate::operations::Operation::InspectImage(_)
        | crate::operations::Operation::InspectVideo(_)
        | crate::operations::Operation::Verify(_)
        | crate::operations::Operation::Gate(_)
        | crate::operations::Operation::Help { .. }
        | crate::operations::Operation::Demo { .. } => false,
        crate::operations::Operation::Edit(args) => args.write,
        crate::operations::Operation::Undo(_) => true,
        crate::operations::Operation::Optimize(args) => args.write,
        crate::operations::Operation::GenerateCode(args) => args.write,
        crate::operations::Operation::Move(_) => true,
    }
}

/// Read and preview tools do not need a whole-tree snapshot: hashing every
/// project file before grep/read is pure latency. Mutations and the snapshot
/// witness surfaces still pin/refresh one.
fn operation_attaches_snapshot(operation: &crate::operations::Operation) -> bool {
    match operation {
        crate::operations::Operation::Read(_)
        | crate::operations::Operation::Grep(_)
        | crate::operations::Operation::Ask(_)
        | crate::operations::Operation::Review(_)
        | crate::operations::Operation::InspectImage(_)
        | crate::operations::Operation::InspectVideo(_)
        | crate::operations::Operation::Help { .. }
        | crate::operations::Operation::Demo { .. } => false,
        crate::operations::Operation::Edit(args) => args.write,
        crate::operations::Operation::Optimize(args) => args.write,
        crate::operations::Operation::GenerateCode(args) => args.write,
        crate::operations::Operation::Summarize(_)
        | crate::operations::Operation::Verify(_)
        | crate::operations::Operation::Gate(_)
        | crate::operations::Operation::Undo(_)
        | crate::operations::Operation::Move(_) => true,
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
            "instructions": "Prefer `read`, `grep`, and `change` (alias `write`) over shell `cat`/`rg`/`python` edits; reserve shell for builds and tests. `read` returns content + outline/contracts/hashes/next (supports `reads:[...]`, `sections:[...]`, `meta_only:true`, impact on focused `function` reads, and scoped WGSL footguns); `grep` groups matches by function/section (`patterns:[...]`, `greps:[...]`, `regex:true` for `a|b`, default cap 32 total matches). Use `review` (audit/explain/check/report) or `ask` for cited answers. `change` prefers `path`+`symbol`+`content` (or symbol-scoped `old_string`+`new_string`) with `expect_hashes: {\"path:fn\": hash}` (qualified, e.g. `tests::name`); also accepts whole-file/patch/`edits:[...]`, previews by default, applies with `write:true` (clean tree or `snapshot_files`). Code edits default `red_before` optional (green writes with weak-oracle warning); `red_before:required` demands assert-red on existing functions. `optimize`/`generate_code` are preview-first (WGSL includes static footguns); `gate` checks diffs/plans/receipts; `undo` recovers; `inspect_image` accepts 1–3 images or single-strip `panels` (`1`, `2x1`, `1x2`, `3x1`, `1x3`; never mixed); `inspect_video` accepts one short clip. Call `help` once (`full:true` for README). Not for arithmetic or general knowledge."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools()})),
        "tools/call" => call(&request["params"], sessions).map_err(|error| match error {
            crate::kernel::KernelError::InvalidArgs(message) => RpcError::Params(message),
            crate::kernel::KernelError::Refused(message) => RpcError::Refused(message),
            crate::kernel::KernelError::Internal(message) => RpcError::Internal(message),
        }),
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
    // `server/discover` is an optional client capability probe (returns -32601);
    // do not count it as a server error in the diagnostic trace log.
    let expected_probe = method == "server/discover" && response.is_err();
    let trace_error = !expected_probe
        && (response.is_err()
            || response
                .as_ref()
                .ok()
                .and_then(|value| value.get("isError").and_then(Value::as_bool))
                .unwrap_or(false));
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
    crate::gc::gc_startup(Path::new("."));
    let mut stdout = io::stdout();
    let mut sessions = SessionCache::default();
    let mut buffer: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut eof = false;
    loop {
        while let Some(position) = buffer.iter().position(|byte| *byte == b'\n') {
            let line_bytes: Vec<u8> = buffer.drain(..=position).collect();
            let line = String::from_utf8_lossy(&line_bytes);
            handle_stdin_request(
                line.trim_end_matches(['\r', '\n']),
                &mut sessions,
                &mut stdout,
            );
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
        let read = unsafe { libc::read(0, chunk.as_mut_ptr() as *mut libc::c_void, chunk.len()) };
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
        libc::signal(
            libc::SIGTERM,
            request_mcp_shutdown as *const () as libc::sighandler_t,
        );
        libc::signal(
            libc::SIGINT,
            request_mcp_shutdown as *const () as libc::sighandler_t,
        );
        let flags = libc::fcntl(0, libc::F_GETFL, 0);
        if flags >= 0 {
            libc::fcntl(0, libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
}

/// A JSON-RPC error carries its class: an unknown method is `-32601`, a
/// missing or malformed tool argument is `-32602`, a policy refusal is
/// `-32001`, and an internal/panic error is `-32603`.
enum RpcError {
    Method(String),
    Params(String),
    Refused(String),
    Internal(String),
}

impl RpcError {
    fn code(&self) -> i64 {
        match self {
            Self::Method(_) => -32601,
            Self::Params(_) => -32602,
            Self::Refused(_) => -32001,
            Self::Internal(_) => -32603,
        }
    }

    fn message(&self) -> &str {
        match self {
            Self::Method(message)
            | Self::Params(message)
            | Self::Refused(message)
            | Self::Internal(message) => message,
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

const HINT_BUDGET: Duration = Duration::from_secs(3);
const MAX_HINT_FUNCTIONS: usize = 12;
const MAX_HINTS: usize = 16;
/// The in-process preview is synchronous; a whole-file scan of a huge source
/// can overshoot `HINT_BUDGET` by minutes. Oversized files skip the advisory
/// scans and still get the cheap coverage hint.
const HINT_SOURCE_BUDGET: usize = 256 * 1024;
/// Deep parses (optimize preview, duplicate census, contract check) cost
/// seconds on a 100–200 KB source; advisory hints on large files stop at this
/// boundary while the cheap identifier-scan coverage/impact hint still runs.
const HINT_DEEP_SOURCE_BUDGET: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
struct ChangedFunction {
    file: String,
    name: String,
}

fn receipt_value(stdout: &str) -> Option<Value> {
    let path = stdout
        .lines()
        .find_map(|line| line.strip_prefix("receipt: "))
        .map(str::trim)?;
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<Value>(&text).ok()
}

fn receipt_functions(value: &Value) -> Vec<ChangedFunction> {
    let mut out = Vec::new();
    let record_file = value.get("file").and_then(Value::as_str);
    if let Some(functions) = value.get("functions").and_then(Value::as_array) {
        for item in functions {
            if let Some(name) = item
                .as_object()
                .and_then(|object| object.get("name").and_then(Value::as_str))
            {
                let file = item
                    .as_object()
                    .and_then(|object| object.get("file").and_then(Value::as_str))
                    .or(record_file);
                if let Some(file) = file {
                    out.push(ChangedFunction {
                        file: file.to_string(),
                        name: name.to_string(),
                    });
                }
            } else if let Some(text) = item.as_str() {
                let head = text.rsplit_once(" (").map(|(head, _)| head).unwrap_or(text);
                if let Some((file, name)) = head.split_once(':') {
                    out.push(ChangedFunction {
                        file: file.to_string(),
                        name: name.to_string(),
                    });
                }
            }
        }
    }
    if out.is_empty()
        && let Some(file) = record_file
        && let Some(name) = value.get("function").and_then(Value::as_str)
    {
        out.push(ChangedFunction {
            file: file.to_string(),
            name: name.to_string(),
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|item| seen.insert((item.file.clone(), item.name.clone())));
    out
}

fn function_hash(root: &Path, file: &str, name: &str) -> Option<String> {
    let path = if Path::new(file).is_absolute() {
        PathBuf::from(file)
    } else {
        root.join(file)
    };
    let source = std::fs::read_to_string(path).ok()?;
    let slice = rheo_reason::code_source::function_slice(&source, name)?;
    Some(rheo_host::session::content_digest(slice.as_bytes()))
}

fn hint_id(parts: &[&str]) -> String {
    let seed = parts.join("\0");
    format!(
        "h_{}",
        &rheo_host::session::content_digest(seed.as_bytes())[..12]
    )
}

fn split_member(member: &str) -> (String, String) {
    match member.split_once(':') {
        Some((file, name)) if !file.is_empty() && !name.is_empty() => {
            (file.to_string(), name.to_string())
        }
        _ => (String::new(), member.to_string()),
    }
}

fn hint_text(
    hints: &[Value],
    checked: usize,
    files: usize,
    skipped: usize,
    losers: usize,
) -> String {
    let mut text = format!(
        "follow-up (read-only, not applied):\n  checked: {checked} changed units, {files} files, {} hints\n",
        hints.len()
    );
    let unparsed_total = hints
        .iter()
        .filter(|hint| hint["kind"] == "unparsed_claim")
        .count();
    let mut unparsed_shown = 0usize;
    let mut symbol_coverage_note: std::collections::BTreeSet<(String, String)> =
        std::collections::BTreeSet::new();
    let mut symbol_lines: Vec<String> = Vec::new();
    let mut emitted_impact: std::collections::BTreeSet<(String, String)> =
        std::collections::BTreeSet::new();
    for hint in hints {
        if hint["kind"] == "coverage" {
            let file = hint["file"].as_str().unwrap_or("?").to_string();
            let function = hint["function"]
                .as_str()
                .or_else(|| hint["anchor"].as_str())
                .unwrap_or("?")
                .to_string();
            symbol_coverage_note.insert((file, function));
        }
    }
    for hint in hints {
        let id = hint["id"].as_str().unwrap_or("h_");
        let kind = hint["kind"].as_str().unwrap_or("hint");
        let file = hint["file"].as_str().unwrap_or("?");
        let function = hint["function"]
            .as_str()
            .or_else(|| hint["anchor"].as_str())
            .unwrap_or("?");
        if kind == "coverage" {
            // Merged into the compact per-symbol line below to avoid repeating
            // full read apply JSON for functions just edited.
            continue;
        }
        if kind == "impact" {
            let key = (file.to_string(), function.to_string());
            emitted_impact.insert(key.clone());
            let counts = &hint["counts"];
            let refs = counts["references"].as_u64().unwrap_or(0);
            let tests = counts["tests"].as_u64().unwrap_or(0);
            let docs = counts["docs"].as_u64().unwrap_or(0);
            let cov = if symbol_coverage_note.contains(&key) || tests == 0 {
                ", no covering test"
            } else {
                ""
            };
            let test_locs = hint["tests"]
                .as_array()
                .into_iter()
                .flatten()
                .take(2)
                .filter_map(|row| {
                    Some(format!(
                        "{}:{}",
                        row["file"].as_str()?,
                        row["line"].as_u64()?
                    ))
                })
                .collect::<Vec<_>>()
                .join(", ");
            let loc_suffix = if test_locs.is_empty() {
                String::new()
            } else {
                format!(" [{test_locs}]")
            };
            symbol_lines.push(format!(
                "  - {file}:{function} — {refs} ref(s), {tests} test(s){loc_suffix}, {docs} doc(s){cov}\n"
            ));
            continue;
        }
        match kind {
            "rewrite" => {
                let covering = hint["covering_test"].as_bool().unwrap_or(false);
                text.push_str(&format!(
                    "  hint {id} [rewrite] {file}:{function} (covering test: {covering})\n"
                ));
                if !hint["apply"].is_null() {
                    text.push_str(&format!(
                        "    apply: {}\n",
                        serde_json::to_string(&hint["apply"]).unwrap_or_default()
                    ));
                }
                if let Some(diff) = hint["diff"].as_str()
                    && !diff.is_empty()
                {
                    text.push_str(diff);
                }
            }
            "duplicate" => {
                let members = hint["members"]
                    .as_array()
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                text.push_str(&format!(
                    "  hint {id} [duplicate] {file}:{function} shares body with {members}\n"
                ));
                if let Some(next) = hint["next"].as_str() {
                    text.push_str(&format!("    next: {next}\n"));
                }
            }
            "finding" => {
                text.push_str(&format!(
                    "  hint {id} [finding] {file}:{function} — {}\n",
                    hint["detail"].as_str().unwrap_or("contract finding")
                ));
                if let Some(next) = hint["next"].as_str() {
                    text.push_str(&format!("    next: {next}\n"));
                }
            }
            "broken_link" => {
                text.push_str(&format!(
                    "  hint {id} [broken_link] {file}:{} — {}\n",
                    hint["line"].as_u64().unwrap_or(0),
                    hint["detail"].as_str().unwrap_or("missing link target")
                ));
                if let Some(next) = hint["next"].as_str() {
                    text.push_str(&format!("    next: {next}\n"));
                }
            }
            "unparsed_claim" => {
                if unparsed_shown >= 4 {
                    continue;
                }
                unparsed_shown += 1;
                text.push_str(&format!(
                    "  hint {id} [unparsed_claim] {file}:{} — {}\n",
                    hint["line"].as_u64().unwrap_or(0),
                    hint["detail"].as_str().unwrap_or("claim did not parse")
                ));
                if let Some(next) = hint["next"].as_str() {
                    text.push_str(&format!("    next: {next}\n"));
                }
            }
            "duplicate_heading" | "stale_anchor" => {
                text.push_str(&format!(
                    "  hint {id} [{kind}] {file}:{} — {}\n",
                    hint["line"].as_u64().unwrap_or(0),
                    hint["detail"].as_str().unwrap_or("document anchor issue")
                ));
                if let Some(next) = hint["next"].as_str() {
                    text.push_str(&format!("    next: {next}\n"));
                }
            }
            _ => {}
        }
        if kind != "rewrite" && !hint["apply"].is_null() {
            text.push_str(&format!(
                "    apply: {}\n",
                serde_json::to_string(&hint["apply"]).unwrap_or_default()
            ));
        }
        if let Some(why) = hint["why"].as_str() {
            text.push_str(&format!("    why: {why}\n"));
        }
    }
    for (file, function) in symbol_coverage_note {
        if !emitted_impact.contains(&(file.clone(), function.clone())) {
            symbol_lines.push(format!("  - {file}:{function} — no covering test\n"));
        }
    }
    if !symbol_lines.is_empty() {
        text.push_str("  symbols (identifier scan):\n");
        for line in symbol_lines {
            text.push_str(&line);
        }
    }
    if unparsed_total > unparsed_shown {
        text.push_str(&format!(
            "  … {} more unparsed_claim hint(s); see structured follow_up.hints\n",
            unparsed_total - unparsed_shown
        ));
    }
    if skipped > 0 || losers > 0 {
        text.push_str(&format!(
            "  skipped: {skipped} budget, {losers} recorded losers\n"
        ));
    }
    text
}

fn changed_unit_ranges(doc_units: &[Value], file: &str) -> Vec<(usize, usize)> {
    doc_units
        .iter()
        .filter(|unit| unit.get("file").and_then(Value::as_str) == Some(file))
        .filter_map(|unit| {
            let start = unit.get("line_start").and_then(Value::as_u64)? as usize;
            if start == 0 {
                return None;
            }
            let end = unit
                .get("line_end")
                .and_then(Value::as_u64)
                .map(|end| end as usize)
                .unwrap_or(start)
                .max(start);
            Some((start, end))
        })
        .collect()
}

fn line_in_changed_ranges(line: usize, ranges: &[(usize, usize)]) -> bool {
    ranges.is_empty()
        || ranges
            .iter()
            .any(|(start, end)| line >= *start && line <= *end)
}

/// A read-only, change-anchored follow-up after a successful code write.
/// Local rewrites target changed functions; duplicate/fold relations are
/// scanned over the file but kept only when a changed function is a member.
/// It is appended after the write receipt and never changes the write result.
fn follow_up_for_edit(
    operation: &crate::operations::Operation,
    stdout: &str,
) -> Option<(String, Value)> {
    let crate::operations::Operation::Edit(args) = operation else {
        return None;
    };
    if !args.write || !args.suggest {
        return None;
    }
    let receipt = receipt_value(stdout);
    let mut changed = receipt.as_ref().map(receipt_functions).unwrap_or_default();
    changed.retain(|item| !rheo_code::code_reader::is_prose_path(Path::new(&item.file)));
    let mut doc_units: Vec<Value> = receipt
        .as_ref()
        .and_then(|value| value.get("changed_units"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if doc_units.is_empty()
        && let Some(path) = args.path.as_deref()
        && rheo_code::code_reader::is_prose_path(Path::new(path))
    {
        doc_units.push(json!({"kind": "section", "file": path}));
    }
    doc_units.retain(|unit| {
        matches!(
            unit.get("kind").and_then(Value::as_str),
            Some("section" | "claim")
        )
    });
    if changed.is_empty() && doc_units.is_empty() {
        return None;
    }
    let root_path = operation_root(operation);
    let root = root_path.display().to_string();
    let start = Instant::now();
    let truncated = changed.len().saturating_sub(MAX_HINT_FUNCTIONS);
    changed.truncate(MAX_HINT_FUNCTIONS);

    let mut by_file: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for item in &changed {
        let file = if Path::new(&item.file).is_absolute() {
            Path::new(&item.file)
                .strip_prefix(&root_path)
                .map(|path| path.display().to_string())
                .unwrap_or_else(|_| item.file.clone())
        } else {
            item.file.clone()
        };
        by_file.entry(file).or_default().push(item.name.clone());
    }

    let mut hints: Vec<Value> = Vec::new();
    let mut seen_ids = std::collections::BTreeSet::new();
    let mut skipped = truncated;
    let mut losers = 0usize;
    let mut files_checked = 0usize;

    for (file, names) in by_file {
        if hints.len() >= MAX_HINTS || start.elapsed() > HINT_BUDGET {
            skipped += names.len();
            continue;
        }
        files_checked += 1;
        let abs = if Path::new(&file).is_absolute() {
            PathBuf::from(&file)
        } else {
            root_path.join(&file)
        };
        let source = match std::fs::read_to_string(&abs) {
            Ok(source) => source,
            Err(_) => continue,
        };

        // Rewrites: one function at a time. A whole-file optimize parses every
        // function; a function focus is the hint's scope and keeps large files
        // within the advisory budget.
        let within_source_budget = source.len() <= HINT_SOURCE_BUDGET;
        let deep_source_budget = source.len() <= HINT_DEEP_SOURCE_BUDGET;
        let pack = rheo_reason::law_pack::local();
        for name in &names {
            if hints.len() >= MAX_HINTS || start.elapsed() > HINT_BUDGET || !deep_source_budget {
                skipped += 1;
                continue;
            }
            let follow = crate::operations::Operation::Optimize(crate::operations::OptimizeArgs {
                target: format!("{file}:{name}"),
                write: false,
                lossy: false,
                json: true,
                root: Some(root.clone()),
            });
            let Ok(result) = crate::operations::execute_in_process(&follow) else {
                continue;
            };
            let success = matches!(&result.code, Ok(code) if *code == ExitCode::SUCCESS);
            let Ok(value) = serde_json::from_str::<Value>(result.stdout.trim()) else {
                continue;
            };
            if !success {
                continue;
            }
            for edit in value
                .get("edits")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                if hints.len() >= MAX_HINTS || start.elapsed() > HINT_BUDGET {
                    skipped += 1;
                    continue;
                }
                let edit_name = edit.get("name").and_then(Value::as_str).unwrap_or("?");
                let base_name = edit_name.split(" (").next().unwrap_or(edit_name);
                if !names
                    .iter()
                    .any(|name| name == base_name || name == edit_name)
                {
                    continue;
                }
                let before = edit.get("before").and_then(Value::as_str).unwrap_or("");
                if pack.as_ref().is_some_and(|pack| pack.skips_body(before)) {
                    losers += 1;
                    continue;
                }
                let after = edit.get("after").and_then(Value::as_str).unwrap_or("");
                let covering = edit
                    .get("applies")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let diff = rheo_host::docdrift::unified_diff(
                    Path::new(&format!("{file}:{base_name}")),
                    before,
                    after,
                );
                let id = hint_id(&["rewrite", &file, base_name, before, after]);
                if !seen_ids.insert(id.clone()) {
                    continue;
                }
                let before_hash = function_hash(&root_path, &file, base_name);
                let apply = before_hash.as_ref().map(|hash| {
                    let mut hashes = serde_json::Map::new();
                    hashes.insert(format!("{file}:{base_name}"), Value::String(hash.clone()));
                    json!({
                        "tool": "optimize",
                        "arguments": {
                            "target": format!("{file}:{base_name}"),
                            "write": true,
                            "expect_hashes": hashes,
                            "root": root,
                        }
                    })
                });
                hints.push(json!({
                    "id": id,
                    "kind": "rewrite",
                    "source": "optimize",
                    "file": file,
                    "function": base_name,
                    "covering_test": covering,
                    "before_hash": before_hash,
                    "after_hash": rheo_host::session::content_digest(after.as_bytes()),
                    "before": before,
                    "after": after,
                    "diff": diff,
                    "apply": apply.unwrap_or(Value::Null),
                }));
            }
        }

        // Relational duplicate bodies: keep groups anchored at a changed name.
        let facts = if deep_source_budget && start.elapsed() <= HINT_BUDGET {
            rheo_rust::census::bodies_in_source(Path::new(&file), &source)
        } else {
            Vec::new()
        };
        for group in rheo_rust::census::duplicate_groups(&facts) {
            let anchored = group.members.iter().find_map(|member| {
                let (member_file, member_name) = split_member(member);
                (member_file == file && names.iter().any(|name| name == &member_name))
                    .then_some((member_file, member_name))
            });
            let Some((anchor_file, anchor_name)) = anchored else {
                continue;
            };
            if hints.len() >= MAX_HINTS || start.elapsed() > HINT_BUDGET {
                skipped += 1;
                continue;
            }
            let id = hint_id(&["duplicate", &file, &anchor_name, &group.key]);
            if !seen_ids.insert(id.clone()) {
                continue;
            }
            hints.push(json!({
                "id": id,
                "kind": "duplicate",
                "source": "census",
                "file": anchor_file,
                "function": anchor_name,
                "members": group.members,
                "next": "merge or reuse this duplicate group; run change after review",
            }));
        }

        // Findings and coverage for each changed function.
        for name in &names {
            if deep_source_budget && hints.len() < MAX_HINTS && start.elapsed() <= HINT_BUDGET {
                let review = crate::operations::Operation::Review(crate::operations::ReviewArgs {
                    path: file.clone(),
                    mode: "check".to_string(),
                    function: Some(name.clone()),
                    root: Some(root.clone()),
                });
                if let Ok(result) = crate::operations::execute_in_process(&review) {
                    let output = String::from_utf8_lossy(result.stdout.as_bytes()).to_string();
                    if let Some(detail) = output
                        .lines()
                        .map(str::trim)
                        .find(|line| line.starts_with("contract: violated"))
                    {
                        let id = hint_id(&["finding", &file, name, detail]);
                        if seen_ids.insert(id.clone()) {
                            hints.push(json!({
                                "id": id,
                                "kind": "finding",
                                "source": "check",
                                "file": file,
                                "function": name,
                                "detail": detail,
                                "why": "the documented contract and the body disagree",
                                "next": "align the documented contract and the body; run change after review",
                                "apply": {
                                    "tool": "review",
                                    "arguments": {
                                        "path": file,
                                        "mode": "check",
                                        "function": name,
                                        "root": root,
                                    },
                                },
                            }));
                        }
                    }
                }
            }
            if hints.len() >= MAX_HINTS || start.elapsed() > HINT_BUDGET {
                skipped += 1;
                continue;
            }
            if within_source_budget
                && hints.len() < MAX_HINTS
                && start.elapsed() <= HINT_BUDGET
                && rheo_code::code_reader::adapter_for(Path::new(&file))
                    .and_then(|adapter| adapter.language)
                    .is_some()
            {
                let bare = name.rsplit('.').next().unwrap_or(name);
                let impact = rheo_host::insight::impact_for_symbol(&root_path, &file, name, None);
                let counts = &impact["counts"];
                let test_mentions = counts["tests"].as_u64().unwrap_or(0);
                let reference_mentions = counts["references"].as_u64().unwrap_or(0);
                let doc_mentions = counts["docs"].as_u64().unwrap_or(0);
                if test_mentions == 0 {
                    let id = hint_id(&["coverage", &file, bare]);
                    if seen_ids.insert(id.clone()) {
                        hints.push(json!({
                            "id": id,
                            "kind": "coverage",
                            "source": "test-census",
                            "file": file,
                            "function": bare,
                            "why": "no test in the workspace mentions this function (identifier scan)",
                            "next": format!("add or strengthen a test that calls `{bare}`"),
                            "apply": {
                                "tool": "read",
                                "arguments": {
                                    "path": file,
                                    "function": name,
                                    "root": root,
                                },
                            },
                        }));
                    }
                }
                if reference_mentions + test_mentions + doc_mentions > 0 && hints.len() < MAX_HINTS
                {
                    let id = hint_id(&[
                        "impact",
                        &file,
                        name,
                        &format!("{reference_mentions}:{test_mentions}:{doc_mentions}"),
                    ]);
                    if seen_ids.insert(id.clone()) {
                        hints.push(json!({
                            "id": id,
                            "kind": "impact",
                            "source": "insight",
                            "file": file,
                            "function": name,
                            "counts": counts,
                            "tests": impact["tests"],
                            "docs": impact["docs"],
                            "references": impact["references"],
                            "why": format!(
                                "{reference_mentions} source reference(s), {test_mentions} test mention(s), {doc_mentions} doc mention(s) across the workspace (identifier scan)"
                            ),
                            "next": "inspect change-impact locations before editing dependent code",
                            "apply": {
                                "tool": "read",
                                "arguments": {
                                    "path": file,
                                    "function": name,
                                    "root": root,
                                },
                            },
                        }));
                    }
                }
            }
        }
    }

    // Document follow-up: changed sections/claims anchor advisory checks.
    let mut doc_files = std::collections::BTreeSet::new();
    for unit in &doc_units {
        if let Some(file) = unit.get("file").and_then(Value::as_str) {
            doc_files.insert(file.to_string());
        }
    }
    for file in doc_files {
        if hints.len() >= MAX_HINTS || start.elapsed() > HINT_BUDGET {
            skipped += 1;
            continue;
        }
        files_checked += 1;
        let abs = if Path::new(&file).is_absolute() {
            PathBuf::from(&file)
        } else {
            root_path.join(&file)
        };
        let Ok(source) = std::fs::read_to_string(&abs) else {
            continue;
        };
        let sections = crate::edit_gate::markdown_sections(&source);
        let changed_ranges = changed_unit_ranges(&doc_units, &file);
        let anchor_for = |line: usize| -> Option<String> {
            sections
                .iter()
                .find(|section| line >= section.line_start && line <= section.line_end)
                .map(|section| section.anchor.clone())
        };
        let file_name = abs
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("")
            .to_string();
        let mut headings: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for (index, line) in source.lines().enumerate() {
            let trimmed = line.trim_start();
            let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
            if !(1..=6).contains(&hashes) {
                continue;
            }
            let rest = &trimmed[hashes..];
            if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
                continue;
            }
            let title = rest
                .trim()
                .trim_end_matches('#')
                .trim()
                .to_ascii_lowercase();
            if title.is_empty() {
                continue;
            }
            if let Some(first) = headings.get(&title) {
                let line_number = index + 1;
                if !line_in_changed_ranges(line_number, &changed_ranges)
                    && !line_in_changed_ranges(*first, &changed_ranges)
                {
                    continue;
                }
                if hints.len() >= MAX_HINTS {
                    skipped += 1;
                    continue;
                }
                let id = hint_id(&["duplicate_heading", &file, &line_number.to_string()]);
                if seen_ids.insert(id.clone()) && hints.len() < MAX_HINTS {
                    let mut hint = json!({
                        "id": id,
                        "kind": "duplicate_heading",
                        "source": "doc-structure",
                        "file": file,
                        "line": line_number,
                        "first_line": first,
                        "detail": format!("heading `{}` duplicates line {first}", rest.trim()),
                        "next": "merge or rename the duplicate heading",
                        "apply": Value::Null,
                    });
                    if let Some(anchor) = anchor_for(line_number) {
                        hint["anchor"] = json!(anchor);
                    }
                    hints.push(hint);
                }
            } else {
                headings.insert(title, index + 1);
            }
        }
        // Local Markdown link targets and same-file anchors that do not resolve.
        for (index, line) in source.lines().enumerate() {
            let line_number = index + 1;
            if !line_in_changed_ranges(line_number, &changed_ranges) {
                continue;
            }
            let mut rest = line;
            while let Some(at) = rest.find("](") {
                let after = &rest[at + 2..];
                let end = after.find(')').unwrap_or(after.len());
                let target = after[..end]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_matches(|ch| ch == '<' || ch == '>');
                let (path_part, fragment) = match target.split_once('#') {
                    Some((path, fragment)) => (path, Some(fragment)),
                    None => (target, None),
                };
                let external = path_part.starts_with("http://")
                    || path_part.starts_with("https://")
                    || path_part.starts_with("mailto:")
                    || path_part.starts_with('/');
                let same_file = path_part.is_empty() || path_part == file_name;
                if same_file
                    && let Some(fragment) = fragment
                    && !fragment.is_empty()
                    && !sections.iter().any(|section| section.anchor == fragment)
                    && hints.len() < MAX_HINTS
                {
                    let id = hint_id(&["stale_anchor", &file, &line_number.to_string(), fragment]);
                    if seen_ids.insert(id.clone()) {
                        let mut hint = json!({
                            "id": id,
                            "kind": "stale_anchor",
                            "source": "doc-links",
                            "file": file,
                            "line": line_number,
                            "target": target,
                            "detail": format!("anchor `#{fragment}` does not match a heading"),
                            "next": "fix the anchor to an existing heading slug",
                            "apply": Value::Null,
                        });
                        if let Some(anchor) = anchor_for(line_number) {
                            hint["anchor"] = json!(anchor);
                        }
                        hints.push(hint);
                    }
                }
                if !path_part.is_empty() && !external {
                    let resolved = abs.parent().unwrap_or(Path::new(".")).join(path_part);
                    if !resolved.exists() && hints.len() < MAX_HINTS {
                        let id =
                            hint_id(&["broken_link", &file, &line_number.to_string(), path_part]);
                        if seen_ids.insert(id.clone()) {
                            let mut hint = json!({
                                "id": id,
                                "kind": "broken_link",
                                "source": "doc-links",
                                "file": file,
                                "line": line_number,
                                "target": path_part,
                                "detail": format!("link target `{path_part}` does not exist"),
                                "next": "fix the link target or add the missing file",
                                "apply": Value::Null,
                            });
                            if let Some(anchor) = anchor_for(line_number) {
                                hint["anchor"] = json!(anchor);
                            }
                            hints.push(hint);
                        }
                    }
                }
                if end >= after.len() {
                    break;
                }
                rest = &after[end + 1..];
            }
        }
        // Claims the prose reader skipped, from the receipt.
        if let Some(rows) = receipt
            .as_ref()
            .and_then(|value| value.pointer("/claims/skipped_rows"))
            .and_then(Value::as_array)
        {
            for row in rows {
                if hints.len() >= MAX_HINTS || start.elapsed() > HINT_BUDGET {
                    skipped += 1;
                    break;
                }
                let line = row.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
                if !line_in_changed_ranges(line, &changed_ranges) {
                    continue;
                }
                let reason = row
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("unparsed");
                if matches!(
                    reason,
                    "heading"
                        | "noun phrase, not a clause"
                        | "table row"
                        | "code fence"
                        | "horizontal rule"
                ) {
                    continue;
                }
                let id = hint_id(&["unparsed_claim", &file, &line.to_string(), reason]);
                if !seen_ids.insert(id.clone()) {
                    continue;
                }
                let mut hint = json!({
                    "id": id,
                    "kind": "unparsed_claim",
                    "source": "claim-reader",
                    "file": file,
                    "line": line,
                    "detail": reason,
                    "quote": row.get("sentence").cloned().unwrap_or(Value::Null),
                    "next": "rephrase or leave as unverified prose",
                    "apply": Value::Null,
                });
                if let Some(anchor) = anchor_for(line) {
                    hint["anchor"] = json!(anchor);
                }
                hints.push(hint);
            }
        }
    }

    for hint in &mut hints {
        let kind = hint.get("kind").and_then(Value::as_str).unwrap_or("");
        let covering = hint
            .get("covering_test")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let rank = match kind {
            "finding" => 95,
            "rewrite" if covering => 90,
            "rewrite" => 80,
            "coverage" => 70,
            "impact" => 55,
            "duplicate" => 45,
            "broken_link" => 40,
            "stale_anchor" => 35,
            "duplicate_heading" => 30,
            "unparsed_claim" => 10,
            _ => 20,
        };
        let priority = if rank >= 80 {
            "high"
        } else if rank >= 50 {
            "medium"
        } else {
            "low"
        };
        if let Some(object) = hint.as_object_mut() {
            object.insert("rank".to_string(), json!(rank));
            object.insert("priority".to_string(), json!(priority));
        }
    }
    hints.sort_by(|left, right| {
        let left_rank = left.get("rank").and_then(Value::as_i64).unwrap_or(0);
        let right_rank = right.get("rank").and_then(Value::as_i64).unwrap_or(0);
        right_rank.cmp(&left_rank).then_with(|| {
            left.get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .cmp(right.get("id").and_then(Value::as_str).unwrap_or(""))
        })
    });
    let status = if !hints.is_empty() {
        "suggestions"
    } else {
        "none"
    };
    let checked = changed.len() + doc_units.len();
    let text = hint_text(&hints, checked, files_checked, skipped, losers);
    Some((
        text,
        json!({
            "applied": false,
            "status": status,
            "changed_functions": changed.iter().map(|item| format!("{}:{}", item.file, item.name)).collect::<Vec<_>>(),
            "changed_units": doc_units,
            "hints": hints,
            "checked": {"changed_functions": changed.len(), "changed_units": checked, "files": files_checked},
            "skipped": {"budget": skipped, "recorded_losers": losers},
        }),
    ))
}

/// Apply-time guard for a hint: hash-check every named file or function body
/// before the write runs. A stale hint refuses; the write does not begin.
fn validate_expect_hashes(
    arguments: &Value,
    operation: &crate::operations::Operation,
) -> Result<(), String> {
    let Some(expected) = arguments
        .get("expect_hashes")
        .or_else(|| arguments.get("expectHashes"))
    else {
        return Ok(());
    };
    if expected.is_null() {
        return Ok(());
    }
    let Some(map) = expected.as_object() else {
        return Err(
            "`expect_hashes` must be an object of `path[:function|#section|:claim@line]` -> digest"
                .to_string(),
        );
    };
    let root = operation_root(operation);
    for (key, value) in map {
        let expected = value
            .as_str()
            .ok_or_else(|| format!("`expect_hashes[{key}]` must be a string digest"))?;
        let actual = crate::edit_gate::key_hash(&root, key)?;
        if actual != expected {
            return Err(format!(
                "stale_hint: `{key}` changed since the hint (expected {expected}, got {actual})"
            ));
        }
    }
    Ok(())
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

/// Fields owned by the write report. MCP structuredContent carries them once,
/// nested under `report`, instead of duplicating the whole summary at top
/// level or copying the text body into JSON.
const REPORT_OWNED_FIELDS: [&str; 10] = [
    "receipt",
    "receipt_summary",
    "oracle",
    "diff_summary",
    "accepted",
    "impact",
    "change_impact",
    "warnings",
    "tips",
    "next",
];

fn strip_report_duplicates(object: &mut serde_json::Map<String, Value>) {
    object.remove("body");
    for key in REPORT_OWNED_FIELDS {
        object.remove(key);
    }
}

fn attach_receipt_fields(mut structured: Value, stdout: &str, root: Option<&str>) -> Value {
    let Some(receipt) = receipt_value(stdout) else {
        return structured;
    };
    let report = rheo_host::write_report::from_receipt(&receipt);
    let Some(object) = structured.as_object_mut() else {
        return structured;
    };
    strip_report_duplicates(object);
    if let Some(root) = root
        && !object.contains_key("root")
    {
        object.insert("root".to_string(), json!(root));
    }
    for key in ["changed_units", "checks"] {
        if !object.contains_key(key)
            && let Some(value) = receipt.get(key)
        {
            object.insert(key.to_string(), value.clone());
        }
    }
    if !matches!(
        object.get("status").and_then(Value::as_str),
        Some("written" | "refused")
    ) {
        object.insert("status".to_string(), json!("written"));
    }
    object.insert("report".to_string(), report);
    structured
}

fn attach_preview_fields(mut structured: Value, preview: &Value, root: Option<&str>) -> Value {
    let mut preview_with_root = preview.clone();
    if let Some(root) = root
        && let Some(object) = preview_with_root.as_object_mut()
        && !object.contains_key("root")
    {
        object.insert("root".to_string(), json!(root));
    }
    let report = rheo_host::write_report::from_preview(&preview_with_root);
    let Some(object) = structured.as_object_mut() else {
        return structured;
    };
    if let Some(source) = preview_with_root.as_object() {
        for (key, value) in source {
            if key == "report" {
                continue;
            }
            object.insert(key.clone(), value.clone());
        }
    }
    strip_report_duplicates(object);
    object.insert("report".to_string(), report);
    structured
}

fn attach_suite_warning(
    content: String,
    mut structured: Value,
    operation: &crate::operations::Operation,
) -> (String, Value) {
    let crate::operations::Operation::Edit(args) = operation else {
        return (content, structured);
    };
    if args.suite.is_none() {
        return (content, structured);
    }
    let Some(warning) = content
        .lines()
        .find(|line| line.starts_with("WARNING: suite was cancelled"))
        .map(str::to_string)
    else {
        return (content, structured);
    };
    if let Some(object) = structured.as_object_mut() {
        let mut warnings = object
            .get("warnings")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if !warnings
            .iter()
            .any(|existing| existing.as_str() == Some(warning.as_str()))
        {
            warnings.push(json!(warning));
        }
        object.insert("warnings".to_string(), Value::Array(warnings));
    }
    (content, structured)
}

fn read_only_ask_refusal(canonical: &str, reason: &str, root: Option<&str>) -> Value {
    log_usage(canonical, 0, true, root);
    json!({
        "content": [{"type": "text", "text": format!("refused: {reason}")}],
        "structuredContent": {
            "status": "refused",
            "operation": canonical,
            "reason_code": "read_only_tool",
            "reason": reason,
            "is_error": true
        },
        "isError": true
    })
}

pub(crate) fn call(
    params: &Value,
    sessions: &mut SessionCache,
) -> Result<Value, crate::kernel::KernelError> {
    call_with_options(params, sessions, None)
}

pub(crate) fn call_with_options(
    params: &Value,
    sessions: &mut SessionCache,
    confined_root: Option<&Path>,
) -> Result<Value, crate::kernel::KernelError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| crate::kernel::KernelError::InvalidArgs("missing tool name".to_string()))?;
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let mut operation = crate::operations::parse(name, &arguments)
        .map_err(crate::kernel::KernelError::InvalidArgs)?;
    let canonical = operation.canonical_name();
    let mut pending_conversation: Option<PendingConversation> = None;
    if matches!(operation, crate::operations::Operation::Ask(_))
        && let crate::operations::Operation::Ask(args) = &mut operation
    {
        let session = args
            .session
            .clone()
            .unwrap_or_else(|| "default".to_string());
        let root_path = args
            .root
            .as_deref()
            .map(PathBuf::from)
            .map(|path| {
                if path.is_absolute() {
                    path
                } else {
                    std::env::current_dir()
                        .map(|cwd| cwd.join(&path))
                        .unwrap_or(path)
                }
            })
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let key = conversation_key(&root_path, &session);
        let previous = sessions.conversations.get(&key);
        let inherited_source = args.source.clone().or_else(|| {
            previous
                .and_then(|state| state.current.as_ref())
                .and_then(|current| current.scope.source.clone())
        });
        let scope = ask_scope(&root_path, inherited_source.as_deref());
        match rheo_host::conversation::resolve_followup(previous, &args.question, &scope) {
            FollowupResolution::Independent => {}
            FollowupResolution::Rewritten { question, .. } => {
                args.question = question;
                if args.source.is_none() {
                    args.source = inherited_source;
                }
            }
            FollowupResolution::Clarify { reason } => {
                let turns = previous.map_or(0, |state| state.turns);
                let structured = json!({
                    "status": "clarify",
                    "operation": "ask",
                    "reason_code": "followup_unresolved",
                    "clarify": reason,
                    "reason": reason,
                    "next": ["ask a self-contained question or name the subject explicitly"],
                    "conversation": {
                        "session": session,
                        "turns": turns,
                        "status": "clarified",
                    },
                });
                log_usage(canonical, 0, true, args.root.as_deref());
                return Ok(json!({
                    "content": [{"type": "text", "text": format!("clarify: {reason}")}],
                    "structuredContent": structured,
                    "isError": true
                }));
            }
        }
        if let Some(reason) = crate::ask::read_only_refusal(&args.question) {
            if rheo_host::holon_router::looks_like_coding_task(&args.question) {
                let model_dir = rheo_host::privacy::model_dir_for(Some(&root_path));
                if let Some(outcome) =
                    rheo_host::holon_kernel::evaluate(&rheo_host::holon_kernel::TurnInput {
                        prompt: &args.question,
                        source: args.source.as_deref(),
                        root: &root_path,
                        model_dir: model_dir.as_deref(),
                        party: &session,
                        allow_write: false,
                    })
                {
                    log_usage(canonical, 0, true, args.root.as_deref());
                    return Ok(json!({
                        "content": [{"type": "text", "text": outcome.text}],
                        "structuredContent": outcome.payload,
                        "isError": true
                    }));
                }
            }
            return Ok(read_only_ask_refusal(
                canonical,
                reason,
                args.root.as_deref(),
            ));
        }
        if let Some(outcome) =
            rheo_host::holon_kernel::evaluate(&rheo_host::holon_kernel::TurnInput {
                prompt: &args.question,
                source: args.source.as_deref(),
                root: &root_path,
                model_dir: rheo_host::privacy::model_dir_for(Some(&root_path)).as_deref(),
                party: &session,
                allow_write: false,
            })
        {
            // Exact `replace ...` stays gated by `read_only_refusal` above; every
            // other kernel intent (RecallRules, Learn, Compare, Check, SolveQueue,
            // DiagnoseCodingTask) works identically on CLI, MCP `ask`, and serve.
            log_usage(canonical, 0, outcome.exit_code != 0, args.root.as_deref());
            return Ok(json!({
                "content": [{"type": "text", "text": outcome.text}],
                "structuredContent": outcome.payload,
                "isError": outcome.exit_code != 0
            }));
        }
        let effective_scope = ask_scope(&root_path, args.source.as_deref());
        pending_conversation = Some(PendingConversation {
            key,
            session,
            question: args.question.clone(),
            scope: effective_scope,
        });
    }
    if let Err(reason) = validate_expect_hashes(&arguments, &operation) {
        let root = operation.root();
        log_usage(canonical, 0, true, root);
        return Ok(json!({
            "content": [{"type": "text", "text": reason}],
            "structuredContent": {
                "status": "error",
                "operation": canonical,
                "error_code": "stale_hint",
                "message": reason
            },
            "isError": true
        }));
    }
    if matches!(operation, crate::operations::Operation::Help { .. }) {
        let full = matches!(operation, crate::operations::Operation::Help { full: true });
        let started = Instant::now();
        let text = if full {
            rheo_host::readme_text()
        } else {
            rheo_host::mcp_guide()
        };
        log_usage(canonical, started.elapsed().as_millis(), false, None);
        return Ok(json!({
            "content": [{"type": "text", "text": text.clone()}],
            "structuredContent": {
                "status": "ok",
                "operation": canonical,
                "chars": text.len(),
                "is_error": false,
                "full": full,
                "text": text
            },
            "isError": false
        }));
    }
    if let crate::operations::Operation::InspectImage(args)
    | crate::operations::Operation::InspectVideo(args) = &operation
        && args.root.is_none()
        && let Some(path) = args
            .paths
            .iter()
            .find(|path| Path::new(path).is_relative() && !Path::new(path).is_file())
    {
        let cwd = std::env::current_dir()
            .map(|dir| dir.display().to_string())
            .unwrap_or_else(|_| ".".to_string());
        return Err(crate::kernel::KernelError::InvalidArgs(format!(
            "vision source not found: {path} (relative to {cwd}; pass `root` or an absolute path)"
        )));
    }
    if let crate::operations::Operation::GenerateCode(args) = &operation {
        let root = args
            .root
            .as_deref()
            .map(Path::new)
            .unwrap_or_else(|| Path::new("."));
        let root_path = operation_root(&operation);
        let attaches_snapshot = operation_attaches_snapshot(&operation);
        let snapshot_before = if attaches_snapshot && !operation_mutates(&operation) {
            sessions.snapshot(&root_path).ok()
        } else {
            None
        };
        let started = Instant::now();
        return match crate::generate::run_operation(
            root,
            args.document.as_deref(),
            args.prompt.as_deref(),
            args.write,
        ) {
            Ok(report) => {
                let data = report.to_json();
                let text = report.render_text();
                let is_error = !report.ok();
                let snapshot = if args.write {
                    sessions.refresh(&root_path).ok()
                } else {
                    snapshot_before
                };
                let stats = if attaches_snapshot {
                    sessions.stats_current(&root_path)
                } else {
                    None
                };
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
        let attaches_snapshot = operation_attaches_snapshot(&operation);
        let mutates = operation_mutates(&operation);
        let snapshot_before = if attaches_snapshot && !mutates {
            sessions.snapshot(&root_path).ok()
        } else {
            None
        };
        let started = Instant::now();
        let edit_preview =
            matches!(&operation, crate::operations::Operation::Edit(args) if !args.write);
        // An edit preview runs once in JSON mode; the human text is rendered
        // from that envelope instead of paying for the gate twice.
        let run_operation = if edit_preview {
            let mut json_operation = operation.clone();
            if let crate::operations::Operation::Edit(args) = &mut json_operation {
                args.json = true;
            }
            json_operation
        } else {
            operation.clone()
        };
        let result = match crate::operations::execute_in_process_with_mode(
            &run_operation,
            confined_root.is_some(),
        ) {
            Ok(result) => result,
            Err(reason) => {
                log_usage(canonical, started.elapsed().as_millis(), true, root);
                let error_class = if reason.contains("panicked") {
                    "internal"
                } else {
                    "error"
                };
                return Ok(json!({
                    "content": [{"type": "text", "text": reason}],
                    "structuredContent": {
                        "status": "error",
                        "operation": canonical,
                        "error_class": error_class,
                        "message": reason
                    },
                    "isError": true
                }));
            }
        };
        let mut content = if edit_preview {
            String::new()
        } else {
            result.stdout.clone()
        };
        if !edit_preview && let Err(error) = &result.code {
            if !content.is_empty() && !content.ends_with('\n') {
                content.push('\n');
            }
            content.push_str(&format!("rheo: {error}"));
        }
        let filtered_stderr: String = if result.code.is_ok() {
            result
                .stderr
                .lines()
                .filter(|line| {
                    let trimmed = line.trim();
                    !trimmed.starts_with("indexing document (")
                        && trimmed != "building claim graph…"
                })
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            result.stderr.clone()
        };
        if !edit_preview && !filtered_stderr.is_empty() {
            if !content.is_empty() && !content.ends_with('\n') {
                content.push('\n');
            }
            content.push_str(&filtered_stderr);
            if result.stderr.ends_with('\n') {
                content.push('\n');
            }
        }
        let hard_error = result.code.is_err();
        let success = matches!(&result.code, Ok(code) if *code == ExitCode::SUCCESS);
        let is_error = if is_verdict(canonical) {
            hard_error || content.trim().is_empty()
        } else {
            !success
        };
        let follow_up = if !is_error && !edit_preview {
            follow_up_for_edit(&operation, &result.stdout)
        } else {
            None
        };
        if let Some((follow_text, _)) = &follow_up {
            if !content.ends_with('\n') {
                content.push('\n');
            }
            content.push_str(follow_text);
        }
        let preview_json = if edit_preview {
            serde_json::from_str::<Value>(result.stdout.trim()).ok()
        } else {
            None
        };
        if let Some(pending) = pending_conversation.as_ref() {
            let observation = TurnObservation::from_output(&result.stdout);
            let state = sessions
                .conversations
                .entry(pending.key.clone())
                .or_insert_with(|| ConversationState::new(&pending.session));
            state.record(&pending.question, observation, pending.scope.clone());
        }
        let mut structured = preview_json.clone().unwrap_or_else(|| {
            serde_json::from_str::<Value>(result.stdout.trim()).unwrap_or_else(|_| {
                json!({
                    "status": if is_error { "error" } else { "ok" },
                    "operation": canonical,
                    "body": content,
                    "is_error": is_error,
                })
            })
        });
        if let Some(object) = structured.as_object_mut() {
            object
                .entry("operation".to_string())
                .or_insert_with(|| json!(canonical));
            object
                .entry("is_error".to_string())
                .or_insert_with(|| json!(is_error));
        }
        if matches!(canonical, "read" | "grep")
            && let Ok(report) = serde_json::from_str::<Value>(result.stdout.trim())
        {
            content = if canonical == "read" {
                if report.get("batch").and_then(Value::as_bool) == Some(true) {
                    rheo_host::insight::render_read_batch(&report)
                } else {
                    rheo_host::insight::render_read(&report)
                }
            } else if report.get("batch").and_then(Value::as_bool) == Some(true) {
                rheo_host::insight::render_grep_batch(&report)
            } else {
                rheo_host::insight::render_grep(&report)
            };
        }
        if let Some((_, value)) = follow_up
            && let Some(object) = structured.as_object_mut()
        {
            object.insert("follow_up".to_string(), value);
        }
        let (mut content, structured) = attach_suite_warning(content, structured, &operation);
        let structured = attach_edit_intent(structured, &operation);
        let structured = if let Some(preview) = &preview_json {
            attach_preview_fields(structured, preview, root)
        } else {
            attach_receipt_fields(structured, &result.stdout, root)
        };
        let structured = attach_conversation(structured, sessions, pending_conversation.as_ref());
        let snapshot = if attaches_snapshot {
            if mutates {
                sessions.refresh(&root_path).ok()
            } else {
                snapshot_before
            }
        } else {
            None
        };
        let stats = if attaches_snapshot {
            sessions.stats_current(&root_path)
        } else {
            None
        };
        let mut structured = attach_view(attach_snapshot(structured, snapshot), stats);
        let guidance_question = pending_conversation
            .as_ref()
            .map(|pending| pending.question.as_str())
            .or(match &operation {
                crate::operations::Operation::Ask(args) => Some(args.question.as_str()),
                _ => None,
            });
        rheo_host::guidance::attach(&mut structured, guidance_question);
        if edit_preview {
            content = rheo_host::write_report::render_value_text(&structured);
            if !filtered_stderr.is_empty() {
                if !content.ends_with('\n') {
                    content.push('\n');
                }
                content.push_str(&filtered_stderr);
                if result.stderr.ends_with('\n') {
                    content.push('\n');
                }
            }
        }
        let mut content = attach_uniform_report(content, &structured);
        let chain_party = pending_conversation
            .as_ref()
            .map(|pending| pending.session.as_str())
            .unwrap_or("default");
        record_mcp_chain(
            sessions,
            &root_path,
            chain_party,
            &operation,
            is_error,
            &mut content,
            &mut structured,
        );
        log_usage(canonical, started.elapsed().as_millis(), is_error, root);
        return Ok(json!({
            "content": [{"type": "text", "text": content}],
            "structuredContent": structured,
            "isError": is_error
        }));
    }
    let (cli, cleanup) = operation
        .prepare_cli()
        .map_err(crate::kernel::KernelError::InvalidArgs)?;
    let root = operation.root();
    let bin = std::env::var_os("RHEO_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(rheo_bin);
    let mut command = Command::new(&bin);
    command.args(&cli);
    command.env("RHEO_EPISODE_CHILD", "1");
    if let Some(root) = root {
        command.current_dir(root);
    }
    let vision = matches!(
        operation,
        crate::operations::Operation::InspectImage(_)
            | crate::operations::Operation::InspectVideo(_)
    ) || matches!(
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
    let stdout_text = String::from_utf8_lossy(&output.stdout).to_string();
    let mut content = stdout_text.clone();
    content.push_str(&String::from_utf8_lossy(&output.stderr));
    // `ask`/`review` answer with a verdict: a contract finding exits 1 and is
    // the answer, not a failed tool call. A hard CLI error exits 3 through
    // `main` and stays an error; a write that refuses stays an error.
    let hard_error = output.status.code() == Some(3);
    let is_error = if is_verdict(canonical) {
        hard_error || content.trim().is_empty()
    } else {
        !output.status.success()
    };
    let follow_up = if !is_error {
        follow_up_for_edit(&operation, &stdout_text)
    } else {
        None
    };
    if let Some((follow_text, _)) = &follow_up {
        if !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(follow_text);
    }
    if let Some(pending) = pending_conversation.as_ref() {
        let observation = TurnObservation::from_output(&stdout_text);
        let state = sessions
            .conversations
            .entry(pending.key.clone())
            .or_insert_with(|| ConversationState::new(&pending.session));
        state.record(&pending.question, observation, pending.scope.clone());
    }
    let mut structured = serde_json::from_str::<Value>(&content).unwrap_or_else(|_| {
        json!({
            "status": if is_error { "error" } else { "ok" },
            "operation": canonical,
            "body": content,
            "is_error": is_error,
        })
    });
    if matches!(canonical, "read" | "grep")
        && let Ok(report) = serde_json::from_str::<Value>(&stdout_text)
    {
        content = if canonical == "read" {
            if report.get("batch").and_then(Value::as_bool) == Some(true) {
                rheo_host::insight::render_read_batch(&report)
            } else {
                rheo_host::insight::render_read(&report)
            }
        } else if report.get("batch").and_then(Value::as_bool) == Some(true) {
            rheo_host::insight::render_grep_batch(&report)
        } else {
            rheo_host::insight::render_grep(&report)
        };
    }
    if let Some((_, value)) = follow_up
        && let Some(object) = structured.as_object_mut()
    {
        object.insert("follow_up".to_string(), value);
    }
    let (content, structured) = attach_suite_warning(content, structured, &operation);
    let structured = attach_edit_intent(structured, &operation);
    let structured = attach_receipt_fields(structured, &stdout_text, operation.root());
    let mut structured = attach_conversation(structured, sessions, pending_conversation.as_ref());
    let guidance_question = pending_conversation
        .as_ref()
        .map(|pending| pending.question.as_str())
        .or(match &operation {
            crate::operations::Operation::Ask(args) => Some(args.question.as_str()),
            _ => None,
        });
    rheo_host::guidance::attach(&mut structured, guidance_question);
    let mut content = attach_uniform_report(content, &structured);
    let chain_root = root
        .map(PathBuf::from)
        .unwrap_or_else(|| operation_root(&operation));
    let chain_party = pending_conversation
        .as_ref()
        .map(|pending| pending.session.as_str())
        .unwrap_or("default");
    record_mcp_chain(
        sessions,
        &chain_root,
        chain_party,
        &operation,
        is_error,
        &mut content,
        &mut structured,
    );
    log_usage(canonical, started.elapsed().as_millis(), is_error, root);
    Ok(json!({
        "content": [{"type": "text", "text": content}],
        "structuredContent": structured,
        "isError": is_error
    }))
}

/// CLI human output already carries the uniform report/tips block; attach it
/// only when the CLI did not emit one, so MCP text has exactly one copy.
fn attach_uniform_report(content: String, structured: &Value) -> String {
    if content.contains("\n--- rheo report ---\n") {
        return content;
    }
    structured
        .get("report")
        .map(|report| rheo_host::write_report::append_uniform_report(content.clone(), report))
        .unwrap_or(content)
}

/// Local usage log: tool, duration, error, root. No arguments, no content.
/// `RHEO_MCP_LOG=0` disables; a path overrides; unset writes
/// `~/.cache/rheo/mcp-usage.jsonl`.
fn log_usage(tool: &str, ms: u128, error: bool, root: Option<&str>) {
    let active_forms = vec![format!("tool:{tool}")];
    let demand = format!("tool:{tool}:{}", if error { "err" } else { "ok" });
    let episode = rheo_host::privacy::EpisodeRecord::new(
        tool,
        root.unwrap_or("default"),
        &demand,
        active_forms,
        if error { "refused" } else { "verified" },
        if error { "error" } else { "" },
        "mcp",
        ms,
    );
    let _ = rheo_host::privacy::emit_episode(root.map(Path::new), &episode);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unchanged_staging_skips_ledger_sync() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-mcp-staging-sync-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let staging = br#"{"semantics":"rheo-staging/v1","records":[]}"#;
        std::fs::write(dir.join("shape-staging.rheom"), staging).unwrap();
        sync_staging_if_changed(&dir, Some(staging.to_vec()));
        assert!(
            !dir.join("learning-ledger.rheom").exists(),
            "unchanged staging must not sync the ledger"
        );
        sync_staging_if_changed(&dir, None);
        assert!(
            dir.join("learning-ledger.rheom").is_file(),
            "changed staging must sync the ledger"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn doc_edit_feedback_skips_model_folding() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-mcp-doc-feedback-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("README.md"), "append-only ledger\n").unwrap();
        let operation = crate::operations::parse(
            "change",
            &json!({"path": "README.md", "old_string": "append-only", "new_string": "append only"}),
        )
        .unwrap();
        let mut sessions = SessionCache::default();
        apply_verified_edit_feedback(
            &mut sessions,
            &dir,
            "default",
            &operation,
            &json!({"changed": [{"path": "README.md"}]}),
        );
        assert!(
            !dir.join("models/shape-staging.rheom").exists(),
            "doc edits must not fold a prose model snapshot"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
