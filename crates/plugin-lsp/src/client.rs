//! A small synchronous LSP client for rust-analyzer.
//!
//! One process, one reader thread, JSON-RPC over stdio with `Content-Length`
//! framing. Requests handle interleaved server notifications and server
//! requests (`workspace/configuration`, progress creation, registration).

use crate::json::Value;
use crate::profile::{self, LanguageProfile};
use crate::text::{FileEdit, Position, Range, TextEdit};
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const FUNCTION: u32 = 12;
pub const METHOD: u32 = 6;

#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub kind: u32,
    pub container: Option<String>,
    pub file: PathBuf,
    /// Selection start (the name), used for position requests.
    pub line: u32,
    pub character: u32,
    /// Full declaration range: doc comments through the closing brace.
    pub start_line: u32,
    pub end_line: u32,
    /// `DocumentSymbol.detail`, often `fn(left: i32, right: i32) -> i32`.
    pub detail: Option<String>,
    /// Full signature from hover (`pub fn add(...) -> i32`).
    pub signature: Option<String>,
    /// Doc comment from hover.
    pub docs: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Hover {
    pub signature: Option<String>,
    pub docs: Option<String>,
    pub raw: String,
}

pub fn kind_name(kind: u32) -> &'static str {
    match kind {
        1 => "file",
        2 => "module",
        3 => "namespace",
        4 => "package",
        5 => "class",
        6 => "method",
        7 => "property",
        8 => "field",
        9 => "constructor",
        10 => "enum",
        11 => "interface",
        12 => "function",
        13 => "variable",
        14 => "const",
        19 => "impl",
        22 => "enum member",
        23 => "struct",
        24 => "event",
        25 => "operator",
        26 => "type parameter",
        _ => "symbol",
    }
}

impl Symbol {
    /// Signature for planning/reporting: hover wins, then `detail`.
    pub fn signature_text(&self) -> Option<String> {
        if let Some(signature) = &self.signature {
            return Some(signature.clone());
        }
        let detail = self.detail.as_ref()?;
        let rest = detail
            .strip_prefix("pub async fn")
            .or_else(|| detail.strip_prefix("pub unsafe fn"))
            .or_else(|| detail.strip_prefix("async fn"))
            .or_else(|| detail.strip_prefix("unsafe fn"))
            .or_else(|| detail.strip_prefix("pub fn"))
            .or_else(|| detail.strip_prefix("fn"));
        match rest {
            Some(rest) => Some(format!("fn {}{rest}", self.name)),
            None => Some(detail.clone()),
        }
    }

    pub fn docs_text(&self) -> Option<String> {
        self.docs
            .as_deref()
            .map(|docs| docs.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|docs| !docs.is_empty())
    }

    pub fn kind_name(&self) -> &'static str {
        kind_name(self.kind)
    }
}

enum Message {
    Response {
        id: i64,
        result: Value,
    },
    Error {
        id: i64,
        error: Value,
    },
    Request {
        id: i64,
        method: String,
        params: Value,
    },
    Notification {
        method: String,
        params: Value,
    },
    Closed,
}

fn parse_code_actions(result: &Value) -> Vec<CodeAction> {
    let Some(actions) = result.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for action in actions {
        let Some(title) = action.get("title").and_then(Value::as_str) else {
            continue;
        };
        let Some(edit) = action.get("edit") else {
            continue;
        };
        let Ok(files) = parse_workspace_edit(edit) else {
            continue;
        };
        if files.is_empty() {
            continue;
        }
        out.push(CodeAction {
            title: title.to_string(),
            kind: action
                .get("kind")
                .and_then(Value::as_str)
                .map(str::to_string),
            preferred: action
                .get("isPreferred")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            edits: files,
        });
    }
    out
}

#[derive(Debug, Clone)]
pub struct CodeAction {
    pub title: String,
    pub kind: Option<String>,
    pub preferred: bool,
    pub edits: Vec<FileEdit>,
}

#[derive(Debug, Clone)]
pub struct Completion {
    pub name: String,
    pub kind: u32,
    pub detail: Option<String>,
    pub docs: Option<String>,
    /// Auto-import paths from `data.imports` (`std::fs::write`).
    pub imports: Vec<String>,
    /// The server's own import edits (`use std::fs::write;`).
    pub edits: Vec<TextEdit>,
    raw: Value,
}

pub struct Session {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Message>,
    next_id: i64,
    timeout: Duration,
    ready_timeout: Duration,
    indexed: bool,
    last_progress: Instant,
    /// Last lines of server stderr, included in hard-failure errors.
    stderr: Arc<Mutex<VecDeque<String>>>,
    /// Push diagnostics (`textDocument/publishDiagnostics`) by URI.
    diagnostics_by_uri: BTreeMap<String, Vec<Value>>,
    profile: LanguageProfile,
    /// Files already sent to the server via `didOpen`.
    opened: BTreeSet<PathBuf>,
    /// Last document version sent for a file, so a rewrite is a `didChange`.
    versions: BTreeMap<PathBuf, u32>,
    /// Digest of the last text sent per file: a file rewritten behind the
    /// server's back (the mutation applier writes directly) is re-synced
    /// before the next query, and an unchanged file sends nothing.
    sent: BTreeMap<PathBuf, u64>,
}

/// The wall-clock budget for each external phase: the index wait and one
/// request. `--timeout` sets both; the environment is the default escape hatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub ready: Duration,
    pub request: Duration,
}

impl Budget {
    /// One wall-clock limit for indexing and for each request.
    pub fn from_secs(seconds: u64) -> Self {
        Self::from_limit(Duration::from_secs(seconds.max(1)))
    }

    /// One wall-clock limit for indexing and for each request.
    pub fn from_limit(limit: Duration) -> Self {
        Self {
            ready: limit,
            request: limit,
        }
    }

    /// The default policy, overridable per phase by environment.
    pub fn from_env() -> Self {
        Self {
            ready: duration_env("RHEO_LSP_READY_MS", 20_000),
            request: duration_env("RHEO_LSP_TIMEOUT_MS", 25_000),
        }
    }
}

impl Session {
    /// Start the default Rust server in `root` and complete the handshake.
    pub fn open(root: &Path) -> Result<Self, String> {
        Self::open_with(root, profile::RUST)
    }

    /// Start the server named by `profile`.
    pub fn open_with(root: &Path, profile: LanguageProfile) -> Result<Self, String> {
        Self::open_inner(root, None, profile, Budget::from_env())
    }

    /// Start the server named by `profile` under an explicit wall-clock budget.
    pub fn open_with_budget(
        root: &Path,
        profile: LanguageProfile,
        budget: Budget,
    ) -> Result<Self, String> {
        Self::open_inner(root, None, profile, budget)
    }

    /// Start with an unsaved buffer for `path`. The overlay is sent before the
    /// server indexes, so completions and hovers see it.
    pub fn open_with_buffer(root: &Path, path: &Path, text: String) -> Result<Self, String> {
        Self::open_inner(root, Some((path, text)), profile::RUST, Budget::from_env())
    }

    pub fn open_with_buffer_profile(
        root: &Path,
        path: &Path,
        text: String,
        profile: LanguageProfile,
    ) -> Result<Self, String> {
        Self::open_inner(root, Some((path, text)), profile, Budget::from_env())
    }

    pub fn profile(&self) -> LanguageProfile {
        self.profile
    }

    fn open_inner(
        root: &Path,
        overlay: Option<(&Path, String)>,
        profile: LanguageProfile,
        budget: Budget,
    ) -> Result<Self, String> {
        let root = root
            .canonicalize()
            .map_err(|error| format!("{}: {error}", root.display()))?;
        // A TypeScript session without a classic tsserver.js cannot start:
        // name the remedy before spawning a server that will only refuse.
        if profile.name == "typescript"
            && std::env::var_os(profile.server_env).is_none()
            && profile::tsserver_path(&root).is_none()
        {
            return Err(
                "no usable `tsserver.js` found: TypeScript 7 ships none (its `tsgo` LSP is                  not yet compatible with this client); install `typescript@5` in the workspace                  or globally (`bun add -g typescript@5`), or set RHEO_TSSERVER to a tsserver.js"
                    .to_string(),
            );
        }
        let bin = std::env::var(profile.server_env).unwrap_or_else(|_| profile.server.to_string());
        let mut child = Command::new(&bin)
            .args(profile.server_args)
            .current_dir(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                format!(
                    "could not start `{bin}`: {error} (install {} or set {})",
                    profile.server, profile.server_env
                )
            })?;
        let stdin = child.stdin.take().ok_or("rust-analyzer stdin")?;
        let stdout = child.stdout.take().ok_or("rust-analyzer stdout")?;
        let stderr = child.stderr.take().ok_or("rust-analyzer stderr")?;
        let stderr_tail = Arc::new(Mutex::new(VecDeque::new()));
        let tail = Arc::clone(&stderr_tail);
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                let mut tail = tail.lock().expect("stderr tail");
                if tail.len() == 40 {
                    tail.pop_front();
                }
                tail.push_back(line);
            }
        });
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            while let Some(message) = read_message(&mut reader) {
                if tx.send(message).is_err() {
                    break;
                }
            }
            let _ = tx.send(Message::Closed);
        });

        let mut session = Self {
            child,
            stdin,
            rx,
            next_id: 1,
            timeout: budget.request,
            ready_timeout: budget.ready,
            indexed: false,
            last_progress: Instant::now(),
            stderr: stderr_tail,
            diagnostics_by_uri: BTreeMap::new(),
            profile,
            opened: BTreeSet::new(),
            versions: BTreeMap::new(),
            sent: BTreeMap::new(),
        };
        session.initialize(&root)?;
        session.notify("initialized", Value::Object(BTreeMap::new()));
        if let Some((path, text)) = overlay {
            let uri = file_uri(path)?;
            session.notify(
                "textDocument/didOpen",
                Value::object(vec![(
                    "textDocument",
                    Value::object(vec![
                        ("uri", Value::String(uri)),
                        ("languageId", Value::String(profile.language_id.to_string())),
                        ("version", Value::number(1)),
                        ("text", Value::String(text)),
                    ]),
                )]),
            );
        }
        if let Err(error) = session.wait_ready() {
            let _ = session.child.kill();
            let _ = session.child.wait();
            return Err(error);
        }
        Ok(session)
    }

    fn initialize(&mut self, root: &Path) -> Result<(), String> {
        let uri = file_uri(root)?;
        let capabilities = Value::object(vec![
            (
                "workspace",
                Value::object(vec![
                    ("applyEdit", Value::Bool(false)),
                    (
                        "workspaceEdit",
                        Value::object(vec![("documentChanges", Value::Bool(true))]),
                    ),
                    ("symbol", Value::object(vec![])),
                    ("workspaceFolders", Value::Bool(true)),
                    ("configuration", Value::Bool(true)),
                ]),
            ),
            (
                "textDocument",
                Value::object(vec![
                    (
                        "documentSymbol",
                        Value::object(vec![(
                            "hierarchicalDocumentSymbolSupport",
                            Value::Bool(true),
                        )]),
                    ),
                    (
                        "rename",
                        Value::object(vec![("prepareSupport", Value::Bool(true))]),
                    ),
                    (
                        "hover",
                        Value::object(vec![(
                            "contentFormat",
                            Value::Array(vec![
                                Value::String("markdown".to_string()),
                                Value::String("plaintext".to_string()),
                            ]),
                        )]),
                    ),
                    ("diagnostic", Value::object(vec![])),
                    (
                        "codeAction",
                        Value::object(vec![(
                            "codeActionLiteralSupport",
                            Value::object(vec![(
                                "codeActionKind",
                                Value::object(vec![(
                                    "valueSet",
                                    Value::Array(vec![
                                        Value::String("quickfix".to_string()),
                                        Value::String("refactor".to_string()),
                                        Value::String("source".to_string()),
                                    ]),
                                )]),
                            )]),
                        )]),
                    ),
                    (
                        "completion",
                        Value::object(vec![(
                            "completionItem",
                            Value::object(vec![(
                                "resolveSupport",
                                Value::object(vec![(
                                    "properties",
                                    Value::Array(vec![
                                        Value::String("documentation".to_string()),
                                        Value::String("additionalTextEdits".to_string()),
                                    ]),
                                )]),
                            )]),
                        )]),
                    ),
                    (
                        "synchronization",
                        Value::object(vec![("didSave", Value::Bool(true))]),
                    ),
                ]),
            ),
            (
                "window",
                Value::object(vec![("workDoneProgress", Value::Bool(true))]),
            ),
        ]);
        let initialization_options = if self.profile.name == "typescript" {
            match profile::tsserver_path(root) {
                Some(path) => Value::object(vec![(
                    "tsserver",
                    Value::object(vec![("path", Value::String(path.display().to_string()))]),
                )]),
                None => Value::Object(BTreeMap::new()),
            }
        } else {
            Value::Object(BTreeMap::new())
        };
        let params = Value::object(vec![
            ("processId", Value::Number(std::process::id() as f64)),
            ("rootUri", Value::String(uri)),
            ("capabilities", capabilities),
            ("initializationOptions", initialization_options),
        ]);
        self.request("initialize", params)?;
        Ok(())
    }

    /// Wait for the indexing progress token to settle, so workspace queries see
    /// the whole crate graph.
    fn wait_ready(&mut self) -> Result<(), String> {
        if self.ready_timeout.is_zero() {
            return Ok(());
        }
        let deadline = Instant::now() + self.ready_timeout;
        // A non-rust server loads lazily and has no `cachePriming` end token;
        // a short grace period lets it start, and the first real request blocks
        // until it is ready.
        let grace = self
            .profile
            .ready_token
            .is_none()
            .then_some(Duration::from_millis(3000));
        let started = Instant::now();
        loop {
            let now = Instant::now();
            if self.indexed && now.duration_since(self.last_progress) > Duration::from_millis(1500)
            {
                return Ok(());
            }
            if grace.is_some_and(|grace| now.duration_since(started) > grace) {
                return Ok(());
            }
            if now >= deadline {
                let tail = self.stderr_tail();
                let detail = if tail.is_empty() {
                    String::new()
                } else {
                    format!("\nserver stderr:\n{tail}")
                };
                // A refusal names its remedy: a cold graph on a loaded machine
                // needs more than the default budget, and the caller can say so.
                return Err(format!(
                    "{} did not finish indexing within {}s (phase=lsp-index, elapsed={}s); \
                     raise --timeout or RHEO_LSP_READY_MS to wait longer{detail}",
                    self.profile.index_label,
                    self.ready_timeout.as_secs_f64(),
                    self.ready_timeout.as_secs_f64()
                ));
            }
            let remaining = deadline.saturating_duration_since(now);
            match self
                .rx
                .recv_timeout(remaining.min(Duration::from_millis(200)))
            {
                Ok(Message::Request { id, method, params }) => {
                    self.answer_request(id, &method, params)?;
                }
                Ok(Message::Notification { method, params }) => self.record(&method, &params),
                Ok(Message::Response { .. }) | Ok(Message::Error { .. }) => {}
                Ok(Message::Closed) => {
                    return Err(format!(
                        "{} exited during indexing",
                        self.profile.index_label
                    ));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(format!("{} connection closed", self.profile.index_label));
                }
            }
        }
    }

    /// A text digest for the session's last-sent check.
    fn text_digest(text: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut hasher);
        hasher.finish()
    }

    /// Ensure the server has the file's content. rust-analyzer reads from disk;
    /// tsserver returns nothing until `didOpen`. A file already open is
    /// updated with `didChange`, so a cached session sees a rewritten source.
    /// Open `path` once. Read-only queries (`references`, symbols, hover)
    /// must not re-send the file as a `didChange` per request: a caller asking
    /// for a thousand nodes in one file would ship that file a thousand times.
    fn ensure_open(&mut self, path: &Path) -> Result<(), String> {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let text = std::fs::read_to_string(&canonical)
            .map_err(|error| format!("{}: {error}", canonical.display()))?;
        // A file written behind the server's back (the mutation applier) leaves
        // the `didOpen` buffer stale; re-sync only when the text actually
        // changed, so a read-only query still sends nothing per request.
        if self.opened.contains(&canonical)
            && self.sent.get(&canonical) == Some(&Self::text_digest(&text))
        {
            return Ok(());
        }
        self.sync_document(&canonical, &text)
    }

    pub fn open_document(&mut self, path: &Path) -> Result<(), String> {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let text = std::fs::read_to_string(&canonical)
            .map_err(|error| format!("{}: {error}", canonical.display()))?;
        self.sync_document(&canonical, &text)
    }

    /// Send the current text for `path`: `didOpen` the first time, `didChange`
    /// afterwards. The version increments per file.
    pub fn sync_document(&mut self, path: &Path, text: &str) -> Result<(), String> {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let uri = file_uri(&canonical)?;
        if self.opened.insert(canonical.clone()) {
            self.versions.insert(canonical.clone(), 1);
            self.notify(
                "textDocument/didOpen",
                Value::object(vec![(
                    "textDocument",
                    Value::object(vec![
                        ("uri", Value::String(uri)),
                        (
                            "languageId",
                            Value::String(self.profile.language_id.to_string()),
                        ),
                        ("version", Value::number(1)),
                        ("text", Value::String(text.to_string())),
                    ]),
                )]),
            );
        } else {
            let version = {
                let version = self.versions.entry(canonical.clone()).or_insert(1);
                *version += 1;
                *version
            };
            self.notify(
                "textDocument/didChange",
                Value::object(vec![
                    (
                        "textDocument",
                        Value::object(vec![
                            ("uri", Value::String(uri)),
                            ("version", Value::number(version)),
                        ]),
                    ),
                    (
                        "contentChanges",
                        Value::array(vec![Value::object(vec![(
                            "text",
                            Value::String(text.to_string()),
                        )])]),
                    ),
                ]),
            );
        }
        self.sent.insert(canonical, Self::text_digest(text));
        Ok(())
    }

    pub fn document_symbols(&mut self, path: &Path) -> Result<Vec<Symbol>, String> {
        self.ensure_open(path)?;
        let uri = file_uri(path)?;
        let result = self.request(
            "textDocument/documentSymbol",
            Value::object(vec![(
                "textDocument",
                Value::object(vec![("uri", Value::String(uri))]),
            )]),
        )?;
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let mut symbols = Vec::new();
        flatten_document_symbols(&result, &canonical, None, &mut symbols)?;
        symbols.retain(|symbol| symbol.file == canonical);
        Ok(symbols)
    }

    /// Some servers accept a qualifier for symbol search. Try the profile's
    /// prefix first, then the plain query, and merge without duplicates.
    pub fn workspace_symbols(&mut self, query: &str) -> Result<Vec<Symbol>, String> {
        let mut symbols: Vec<Symbol> = Vec::new();
        for candidate in [
            format!("{}{query}", self.profile.symbol_prefix),
            query.to_string(),
        ] {
            let result = self.request(
                "workspace/symbol",
                Value::object(vec![("query", Value::String(candidate))]),
            )?;
            let mut found = Vec::new();
            flatten_workspace_symbols(&result, &mut found)?;
            for symbol in found {
                if !symbols.iter().any(|existing| {
                    existing.name == symbol.name
                        && existing.file == symbol.file
                        && existing.line == symbol.line
                        && existing.character == symbol.character
                }) {
                    symbols.push(symbol);
                }
            }
            if !symbols.is_empty() {
                break;
            }
        }
        Ok(symbols)
    }

    pub fn rename(
        &mut self,
        path: &Path,
        position: Position,
        new_name: &str,
    ) -> Result<Vec<FileEdit>, String> {
        self.open_document(path)?;
        let uri = file_uri(path)?;
        let result = self.request(
            "textDocument/rename",
            Value::object(vec![
                (
                    "textDocument",
                    Value::object(vec![("uri", Value::String(uri))]),
                ),
                (
                    "position",
                    Value::object(vec![
                        ("line", Value::number(position.line)),
                        ("character", Value::number(position.character)),
                    ]),
                ),
                ("newName", Value::String(new_name.to_string())),
            ]),
        )?;
        parse_workspace_edit(&result)
    }

    pub fn format(&mut self, path: &Path) -> Result<Vec<FileEdit>, String> {
        self.open_document(path)?;
        let uri = file_uri(path)?;
        let result = self.request(
            "textDocument/formatting",
            Value::object(vec![
                (
                    "textDocument",
                    Value::object(vec![("uri", Value::String(uri))]),
                ),
                (
                    "options",
                    Value::object(vec![
                        ("tabSize", Value::number(4)),
                        ("insertSpaces", Value::Bool(true)),
                    ]),
                ),
            ]),
        )?;
        let edits = parse_text_edits(&result)?;
        if edits.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![file_edit(path, edits)?])
    }

    /// Completions at a position. The caller is responsible for the buffer
    /// content; a discovery session opens a probe buffer before indexing.
    pub fn completion(
        &mut self,
        path: &Path,
        position: Position,
    ) -> Result<Vec<Completion>, String> {
        let uri = file_uri(path)?;
        let result = self.request(
            "textDocument/completion",
            Value::object(vec![
                (
                    "textDocument",
                    Value::object(vec![("uri", Value::String(uri))]),
                ),
                (
                    "position",
                    Value::object(vec![
                        ("line", Value::number(position.line)),
                        ("character", Value::number(position.character)),
                    ]),
                ),
                (
                    "context",
                    Value::object(vec![("triggerKind", Value::number(1))]),
                ),
            ]),
        )?;
        let items = result
            .get("items")
            .and_then(Value::as_array)
            .or_else(|| result.as_array())
            .unwrap_or(&[]);
        Ok(items.iter().filter_map(parse_completion).collect())
    }

    /// Resolve documentation and the auto-import edits for a completion item.
    pub fn resolve(&mut self, completion: &mut Completion) -> Result<(), String> {
        let resolved = self.request("completionItem/resolve", completion.raw.clone())?;
        if let Some(parsed) = parse_completion(&resolved) {
            if completion.docs.is_none() {
                completion.docs = parsed.docs;
            }
            if completion.edits.is_empty() {
                completion.edits = parsed.edits;
            }
            if completion.imports.is_empty() {
                completion.imports = parsed.imports;
            }
            completion.raw = resolved;
        }
        Ok(())
    }

    /// Diagnostics for an open document. Servers that support LSP 3.17 pull
    /// diagnostics are asked directly; servers that push
    /// `textDocument/publishDiagnostics` are read from the notification cache.
    /// The raw values are returned so code actions receive the server's shape.
    pub fn diagnostics(&mut self, path: &Path) -> Result<Vec<Value>, String> {
        self.open_document(path)?;
        let uri = file_uri(path)?;
        if let Ok(result) = self.request(
            "textDocument/diagnostic",
            Value::object(vec![(
                "textDocument",
                Value::object(vec![("uri", Value::String(uri.clone()))]),
            )]),
        ) {
            let items = result.get("items").and_then(Value::as_array).unwrap_or(&[]);
            if !items.is_empty() {
                return Ok(items.to_vec());
            }
        }
        self.pump(Duration::from_millis(500));
        Ok(self
            .diagnostics_by_uri
            .get(&uri)
            .cloned()
            .unwrap_or_default())
    }

    fn pump(&mut self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            match self.rx.recv_timeout(remaining) {
                Ok(Message::Notification { method, params }) => self.record(&method, &params),
                Ok(Message::Closed) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => break,
            }
        }
    }

    /// Quick fixes at a diagnostic range. The request is standard LSP; the
    /// caller supplies the diagnostic (from rustc here, from any compiler in a
    /// different host).
    pub fn code_actions(
        &mut self,
        path: &Path,
        range: Range,
        diagnostic: &Value,
    ) -> Result<Vec<CodeAction>, String> {
        self.code_actions_with(path, range, diagnostic, true)
    }

    /// Some repairs are refactors, not quick fixes: making a private item
    /// public is `refactor.rewrite` on the definition hint. `quickfix_only`
    /// keeps the cheap path; a red reproduction decides the wider list.
    pub fn code_actions_with(
        &mut self,
        path: &Path,
        range: Range,
        diagnostic: &Value,
        quickfix_only: bool,
    ) -> Result<Vec<CodeAction>, String> {
        let uri = file_uri(path)?;
        let mut context = vec![("diagnostics", Value::Array(vec![diagnostic.clone()]))];
        if quickfix_only {
            context.push((
                "only",
                Value::Array(vec![Value::String("quickfix".to_string())]),
            ));
        }
        let result = self.request(
            "textDocument/codeAction",
            Value::object(vec![
                (
                    "textDocument",
                    Value::object(vec![("uri", Value::String(uri))]),
                ),
                ("range", range_value(range)),
                ("context", Value::object(context)),
            ]),
        )?;
        Ok(parse_code_actions(&result))
    }

    /// Refactor actions at a range. There is no diagnostic, so the context
    /// carries an empty list; `only` narrows to `refactor`.
    pub fn refactor_actions(
        &mut self,
        path: &Path,
        range: Range,
    ) -> Result<Vec<CodeAction>, String> {
        self.open_document(path)?;
        let uri = file_uri(path)?;
        let result = self.request(
            "textDocument/codeAction",
            Value::object(vec![
                (
                    "textDocument",
                    Value::object(vec![("uri", Value::String(uri))]),
                ),
                ("range", range_value(range)),
                (
                    "context",
                    Value::object(vec![
                        ("diagnostics", Value::Array(Vec::new())),
                        (
                            "only",
                            Value::Array(vec![Value::String("refactor".to_string())]),
                        ),
                    ]),
                ),
            ]),
        )?;
        Ok(parse_code_actions(&result))
    }

    /// Every reference to the symbol at `position`, as `(file, line,
    /// character)`. This is the compiler's own call/reference index: unlike a
    /// word scan it resolves methods, generics, and receiver types, and it
    /// never cites a doc comment.
    pub fn references(
        &mut self,
        path: &Path,
        position: Position,
    ) -> Result<Vec<(PathBuf, u32, u32)>, String> {
        self.ensure_open(path)?;
        let uri = file_uri(path)?;
        let result = self.request(
            "textDocument/references",
            Value::object(vec![
                (
                    "textDocument",
                    Value::object(vec![("uri", Value::String(uri))]),
                ),
                (
                    "position",
                    Value::object(vec![
                        ("line", Value::number(position.line)),
                        ("character", Value::number(position.character)),
                    ]),
                ),
                (
                    "context",
                    Value::object(vec![("includeDeclaration", Value::Bool(false))]),
                ),
            ]),
        )?;
        parse_locations(&result)
    }

    /// Hover at a symbol position: signature and doc comment.
    pub fn hover(&mut self, path: &Path, position: Position) -> Result<Option<Hover>, String> {
        self.ensure_open(path)?;
        let uri = file_uri(path)?;
        let result = self.request(
            "textDocument/hover",
            Value::object(vec![
                (
                    "textDocument",
                    Value::object(vec![("uri", Value::String(uri))]),
                ),
                (
                    "position",
                    Value::object(vec![
                        ("line", Value::number(position.line)),
                        ("character", Value::number(position.character)),
                    ]),
                ),
            ]),
        )?;
        Ok(parse_hover(&result))
    }

    /// Fill `signature` and `docs` from the server. A hover failure leaves the
    /// symbol with its `detail` signature and no docs.
    pub fn enrich(&mut self, symbol: &mut Symbol) {
        if symbol.docs.is_some() || symbol.signature.is_some() {
            return;
        }
        let position = Position {
            line: symbol.line,
            character: symbol.character,
        };
        if let Ok(Some(hover)) = self.hover(&symbol.file, position) {
            symbol.signature = hover.signature;
            symbol.docs = hover.docs;
        }
    }

    fn stderr_tail(&self) -> String {
        let tail = self.stderr.lock().expect("stderr tail");
        let start = tail.len().saturating_sub(8);
        tail.iter()
            .skip(start)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn hard_failure(&self, message: String) -> (i64, String) {
        let tail = self.stderr_tail();
        if tail.is_empty() {
            (-32000, message)
        } else {
            (-32000, format!("{message}\nserver stderr:\n{tail}"))
        }
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        // rust-analyzer answers `-32801 content modified` while its loader is
        // still applying a disk change. It is a cancellation, not a refusal:
        // retry briefly instead of surfacing a transient state.
        for attempt in 0..4 {
            match self.request_once(method, params.clone()) {
                Ok(value) => return Ok(value),
                Err((code, _message)) if matches!(code, -32801 | -32802) && attempt < 3 => {
                    thread::sleep(Duration::from_millis(400));
                }
                Err((_, message)) => {
                    return Err(format!(
                        "{} `{method}`: {message}",
                        self.profile.index_label
                    ));
                }
            }
        }
        Err(format!(
            "{} `{method}` was cancelled repeatedly",
            self.profile.index_label
        ))
    }

    fn request_once(&mut self, method: &str, params: Value) -> Result<Value, (i64, String)> {
        let id = self.next_id;
        self.next_id += 1;
        let message = Value::object(vec![
            ("jsonrpc", Value::String("2.0".to_string())),
            ("id", Value::number(id as f64)),
            ("method", Value::String(method.to_string())),
            ("params", params),
        ]);
        self.send(&message).map_err(|message| (-32000, message))?;
        let deadline = Instant::now() + self.timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err((-32000, format!("timed out on `{method}`")));
            }
            match self.rx.recv_timeout(remaining) {
                Ok(Message::Response {
                    id: response_id,
                    result,
                }) if response_id == id => return Ok(result),
                Ok(Message::Error {
                    id: response_id,
                    error,
                }) if response_id == id => {
                    let code = error.get("code").and_then(Value::as_i64).unwrap_or(0);
                    let text = error
                        .get("message")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .unwrap_or_else(|| error.render());
                    return Err((code, text));
                }
                Ok(Message::Response { .. }) | Ok(Message::Error { .. }) => {}
                Ok(Message::Request {
                    id: request_id,
                    method: request_method,
                    params,
                }) => {
                    self.answer_request(request_id, &request_method, params)
                        .map_err(|message| (-32000, message))?;
                }
                Ok(Message::Notification { method, params }) => self.record(&method, &params),
                Ok(Message::Closed) => {
                    return Err(self.hard_failure(format!("{} exited", self.profile.index_label)));
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(self.hard_failure(format!(
                        "timed out after {}s on `{method}` (phase=lsp-request, elapsed={}s)",
                        self.timeout.as_secs_f64(),
                        self.timeout.as_secs_f64()
                    )));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(self
                        .hard_failure(format!("{} connection closed", self.profile.index_label)));
                }
            }
        }
    }

    fn notify(&mut self, method: &str, params: Value) {
        let message = Value::object(vec![
            ("jsonrpc", Value::String("2.0".to_string())),
            ("method", Value::String(method.to_string())),
            ("params", params),
        ]);
        let _ = self.send(&message);
    }

    fn send(&mut self, message: &Value) -> Result<(), String> {
        let body = message.render();
        write!(self.stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body)
            .map_err(|error| format!("{} stdin: {error}", self.profile.index_label))?;
        self.stdin
            .flush()
            .map_err(|error| format!("{} stdin: {error}", self.profile.index_label))
    }

    fn answer_request(&mut self, id: i64, method: &str, params: Value) -> Result<(), String> {
        let result = match method {
            "workspace/configuration" => {
                let count = params
                    .get("items")
                    .and_then(Value::as_array)
                    .map(|items| items.len())
                    .unwrap_or(0);
                Value::Array(vec![Value::Null; count])
            }
            "client/registerCapability" | "window/workDoneProgress/create" => Value::Null,
            "workspace/applyEdit" => Value::object(vec![
                ("applied", Value::Bool(false)),
                (
                    "failureReason",
                    Value::String(
                        "rheo applies only the edits it planned and the user approved".to_string(),
                    ),
                ),
            ]),
            _ => {
                let message = Value::object(vec![
                    ("jsonrpc", Value::String("2.0".to_string())),
                    ("id", Value::number(id as f64)),
                    (
                        "error",
                        Value::object(vec![
                            ("code", Value::number(-32601)),
                            (
                                "message",
                                Value::String(format!("unsupported server request `{method}`")),
                            ),
                        ]),
                    ),
                ]);
                self.send(&message)?;
                return Ok(());
            }
        };
        let message = Value::object(vec![
            ("jsonrpc", Value::String("2.0".to_string())),
            ("id", Value::number(id as f64)),
            ("result", result),
        ]);
        self.send(&message)
    }

    fn record(&mut self, method: &str, params: &Value) {
        if method == "$/progress" {
            self.last_progress = Instant::now();
            let token = params.get("token").and_then(Value::as_str).unwrap_or("");
            let value = params.get("value");
            let kind = value
                .and_then(|value| value.get("kind"))
                .and_then(Value::as_str)
                .unwrap_or("");
            if kind == "end" {
                // rust-analyzer finishes indexing at its `cachePriming` token;
                // gopls and typescript-language-server finish at the first
                // `$/progress` `end`.
                let ready = match self.profile.ready_token {
                    Some(ready_token) => token.contains(ready_token),
                    None => true,
                };
                if ready {
                    self.indexed = true;
                }
            }
        } else if method == "textDocument/publishDiagnostics" {
            if let Some(uri) = params.get("uri").and_then(Value::as_str) {
                let diagnostics = params
                    .get("diagnostics")
                    .and_then(Value::as_array)
                    .map(<[Value]>::to_vec)
                    .unwrap_or_default();
                self.diagnostics_by_uri.insert(uri.to_string(), diagnostics);
            }
        } else if method.contains("serverStatus")
            && params
                .get("health")
                .and_then(Value::as_str)
                .is_some_and(|health| health == "ok")
        {
            self.indexed = true;
        }
    }

    /// Clean LSP shutdown. Best effort: a stuck server is killed.
    pub fn shutdown(mut self) {
        let id = self.next_id;
        let message = Value::object(vec![
            ("jsonrpc", Value::String("2.0".to_string())),
            ("id", Value::number(id as f64)),
            ("method", Value::String("shutdown".to_string())),
            ("params", Value::Null),
        ]);
        let _ = self.send(&message);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match self.rx.recv_timeout(Duration::from_millis(100)) {
                Ok(Message::Response { id: response, .. }) if response == id => break,
                Ok(Message::Closed) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => {
                    if Instant::now() >= deadline {
                        break;
                    }
                }
            }
        }
        self.notify("exit", Value::Null);
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

fn read_message(reader: &mut BufReader<impl Read>) -> Option<Message> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let trimmed = line.trim_end();
        if trimmed.is_empty() {
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':')
            && key.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let length = length?;
    if length > MAX_MESSAGE_BYTES {
        return None;
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body).ok()?;
    let text = String::from_utf8(body).ok()?;
    classify(Value::parse(&text).ok()?)
}

fn classify(value: Value) -> Option<Message> {
    let id = value.get("id").and_then(Value::as_i64);
    let method = value.get("method").and_then(Value::as_str);
    match (id, method) {
        (Some(id), Some(method)) => Some(Message::Request {
            id,
            method: method.to_string(),
            params: value.get("params").cloned().unwrap_or(Value::Null),
        }),
        (Some(id), None) => match value.get("error") {
            Some(error) => Some(Message::Error {
                id,
                error: error.clone(),
            }),
            None => Some(Message::Response {
                id,
                result: value.get("result").cloned().unwrap_or(Value::Null),
            }),
        },
        (None, Some(method)) => Some(Message::Notification {
            method: method.to_string(),
            params: value.get("params").cloned().unwrap_or(Value::Null),
        }),
        (None, None) => None,
    }
}

pub fn range_value(range: Range) -> Value {
    Value::object(vec![
        (
            "start",
            Value::object(vec![
                ("line", Value::number(range.start.line)),
                ("character", Value::number(range.start.character)),
            ]),
        ),
        (
            "end",
            Value::object(vec![
                ("line", Value::number(range.end.line)),
                ("character", Value::number(range.end.character)),
            ]),
        ),
    ])
}

fn parse_completion(item: &Value) -> Option<Completion> {
    let label = item.get("label").and_then(Value::as_str)?;
    let name = label
        .split(['(', '\u{2026}'])
        .next()
        .unwrap_or(label)
        .trim()
        .to_string();
    let detail = item
        .get("detail")
        .and_then(Value::as_str)
        .map(str::to_string);
    let docs = markup_text(item.get("documentation"));
    let imports: Vec<String> = item
        .get("data")
        .and_then(|data| data.get("imports"))
        .and_then(Value::as_array)
        .map(|imports| {
            imports
                .iter()
                .filter_map(|import| {
                    import
                        .get("full_import_path")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default();
    let mut edits = item
        .get("additionalTextEdits")
        .map(|value| parse_text_edits(value).unwrap_or_default())
        .unwrap_or_default();
    // tsserver names the module in `data.entryNames` and leaves the edit to
    // the client. Synthesize the import at the top of the file; the server
    // offers the item only when the name is not already imported.
    let mut imports = imports;
    if edits.is_empty()
        && let Some(entry) = item
            .get("data")
            .and_then(|data| data.get("entryNames"))
            .and_then(Value::as_array)
            .and_then(|entries| entries.first())
        && let Some(module) = entry.get("moduleSpecifier").and_then(Value::as_str)
    {
        let export = entry
            .get("exportName")
            .and_then(Value::as_str)
            .unwrap_or(name.as_str());
        let statement = if export == "default" {
            format!("import {name} from \"{module}\";\n")
        } else {
            format!("import {{ {export} }} from \"{module}\";\n")
        };
        let at = Position {
            line: 0,
            character: 0,
        };
        edits.push(TextEdit {
            range: Range { start: at, end: at },
            new_text: statement,
        });
        if imports.is_empty() {
            imports.push(module.to_string());
        }
    }
    Some(Completion {
        name,
        kind: item.get("kind").and_then(Value::as_i64).unwrap_or(0) as u32,
        detail,
        docs,
        imports,
        edits,
        raw: item.clone(),
    })
}

fn markup_text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Object(_) => value?
            .get("value")
            .and_then(Value::as_str)
            .map(str::to_string),
        Value::Array(items) => {
            let text = items
                .iter()
                .filter_map(|item| {
                    item.get("value")
                        .and_then(Value::as_str)
                        .or_else(|| item.as_str())
                })
                .collect::<Vec<_>>()
                .join("\n");
            (!text.is_empty()).then_some(text)
        }
        _ => None,
    }
}

/// `Location[]` from `textDocument/references`: each `uri` and the start of
/// its range.
fn parse_locations(value: &Value) -> Result<Vec<(PathBuf, u32, u32)>, String> {
    let Value::Array(items) = value else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for item in items {
        let Some(uri) = item.get("uri").and_then(Value::as_str) else {
            continue;
        };
        let Some(range) = item.get("range") else {
            continue;
        };
        let Some(start) = range.get("start") else {
            continue;
        };
        let line = start.get("line").and_then(Value::as_i64).unwrap_or(0).max(0) as u32;
        let character = start
            .get("character")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0) as u32;
        if let Ok(path) = uri_path(uri) {
            out.push((path, line, character));
        }
    }
    Ok(out)
}

fn parse_hover(value: &Value) -> Option<Hover> {
    if value.is_null() {
        return None;
    }
    let contents = value.get("contents")?;
    let raw = match contents {
        Value::String(text) => text.clone(),
        Value::Object(_) => contents
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        Value::Array(items) => items
            .iter()
            .map(|item| {
                item.get("value")
                    .and_then(Value::as_str)
                    .or_else(|| item.as_str())
                    .unwrap_or("")
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => return None,
    };
    // rust-analyzer returns a fenced markdown block when markdown is offered
    // and plain lines otherwise. Accept both: the last signature-looking line
    // wins, and the docs are what follows it.
    let lines: Vec<&str> = raw.lines().collect();
    let mut signature = None;
    let mut signature_line = None;
    for (index, line) in lines.iter().enumerate() {
        let candidate = line.trim().trim_end_matches('{').trim();
        let is_signature = [
            "pub fn ",
            "fn ",
            "async fn ",
            "unsafe fn ",
            "pub struct ",
            "struct ",
            "pub enum ",
            "enum ",
            "pub trait ",
            "trait ",
            "func ",
            "function ",
            "class ",
            "interface ",
        ]
        .iter()
        .any(|prefix| candidate.starts_with(prefix));
        if is_signature {
            signature = Some(candidate.to_string());
            signature_line = Some(index);
        }
    }
    let docs = raw
        .rsplit("\n---\n")
        .next()
        .filter(|docs| raw.contains("\n---\n") && !docs.trim().is_empty())
        .map(|docs| docs.trim().to_string())
        .or_else(|| {
            let start = signature_line? + 1;
            let text = lines[start..]
                .iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty() && !line.starts_with("```"))
                .collect::<Vec<_>>()
                .join(" ");
            (!text.is_empty()).then_some(text)
        });
    Some(Hover {
        signature,
        docs,
        raw,
    })
}

fn flatten_document_symbols(
    value: &Value,
    path: &Path,
    container: Option<&str>,
    out: &mut Vec<Symbol>,
) -> Result<(), String> {
    let Some(items) = value.as_array() else {
        return Ok(());
    };
    for item in items {
        let Some(name) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        let kind = item.get("kind").and_then(Value::as_i64).unwrap_or(0) as u32;
        // SymbolInformation has a `location`; DocumentSymbol has ranges.
        if let Some(location) = item.get("location") {
            let uri = location
                .get("uri")
                .and_then(Value::as_str)
                .ok_or("symbol location without uri")?;
            let file = uri_path(uri)?;
            let range = parse_range(location.get("range"))?;
            out.push(Symbol {
                name: name.to_string(),
                kind,
                container: item
                    .get("containerName")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                file,
                line: range.start.line,
                character: range.start.character,
                start_line: range.start.line,
                end_line: range.end.line,
                detail: item
                    .get("detail")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                signature: None,
                docs: None,
            });
            continue;
        }
        let Some(selection) = item.get("selectionRange").or_else(|| item.get("range")) else {
            continue;
        };
        let Ok(range) = parse_range(Some(selection)) else {
            continue;
        };
        let full = item
            .get("range")
            .and_then(|value| parse_range(Some(value)).ok());
        let start_line = full
            .map(|range| range.start.line)
            .unwrap_or(range.start.line);
        let end_line = full.map(|range| range.end.line).unwrap_or(range.end.line);
        out.push(Symbol {
            name: name.to_string(),
            kind,
            container: container.map(str::to_string),
            file: path.to_path_buf(),
            line: range.start.line,
            character: range.start.character,
            start_line,
            end_line,
            detail: item
                .get("detail")
                .and_then(Value::as_str)
                .map(str::to_string),
            signature: None,
            docs: None,
        });
        if let Some(children) = item.get("children") {
            flatten_document_symbols(children, path, Some(name), out)?;
        }
    }
    Ok(())
}

fn flatten_workspace_symbols(value: &Value, out: &mut Vec<Symbol>) -> Result<(), String> {
    let Some(items) = value.as_array() else {
        return Ok(());
    };
    for item in items {
        let Some(name) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(location) = item.get("location") else {
            continue;
        };
        let Some(uri) = location.get("uri").and_then(Value::as_str) else {
            continue;
        };
        let Ok(file) = uri_path(uri) else {
            continue;
        };
        let Some(range_value) = location.get("range") else {
            continue;
        };
        let range = parse_range(Some(range_value))?;
        out.push(Symbol {
            name: name.to_string(),
            kind: item.get("kind").and_then(Value::as_i64).unwrap_or(0) as u32,
            container: item
                .get("containerName")
                .and_then(Value::as_str)
                .map(str::to_string),
            file,
            line: range.start.line,
            character: range.start.character,
            start_line: range.start.line,
            end_line: range.end.line,
            detail: None,
            signature: None,
            docs: None,
        });
    }
    Ok(())
}

pub(crate) fn parse_workspace_edit(value: &Value) -> Result<Vec<FileEdit>, String> {
    if value.is_null() {
        return Err("rust-analyzer returned no edit for this rename".to_string());
    }
    let mut by_file: BTreeMap<PathBuf, Vec<TextEdit>> = BTreeMap::new();
    // The specification lets a server return `changes` or `documentChanges`.
    // When a versioned `documentChanges` is present it is authoritative.
    if let Some(document_changes) = value.get("documentChanges").and_then(Value::as_array) {
        for change in document_changes {
            if let Some(kind) = change.get("kind").and_then(Value::as_str) {
                return Err(format!("resource operation `{kind}` is not supported"));
            }
            let Some(document) = change.get("textDocument") else {
                continue;
            };
            let uri = document
                .get("uri")
                .and_then(Value::as_str)
                .ok_or("text document edit without uri")?;
            let path = uri_path(uri)?;
            let edits = change
                .get("edits")
                .ok_or("text document edit without edits")?;
            by_file
                .entry(path)
                .or_default()
                .extend(parse_text_edits(edits)?);
        }
    } else if let Some(changes) = value.get("changes").and_then(Value::as_object) {
        for (uri, edits) in changes {
            let path = uri_path(uri)?;
            by_file
                .entry(path)
                .or_default()
                .extend(parse_text_edits(edits)?);
        }
    }
    if by_file.is_empty() {
        return Err("rust-analyzer returned an empty edit".to_string());
    }
    by_file
        .into_iter()
        .map(|(path, edits)| {
            // Identical edits are redundant; overlapping ones remain an error.
            let mut seen = std::collections::BTreeSet::new();
            let edits: Vec<TextEdit> = edits
                .into_iter()
                .filter(|edit| {
                    seen.insert((
                        edit.range.start.line,
                        edit.range.start.character,
                        edit.range.end.line,
                        edit.range.end.character,
                        edit.new_text.clone(),
                    ))
                })
                .collect();
            file_edit(&path, edits)
        })
        .collect()
}

fn parse_text_edits(value: &Value) -> Result<Vec<TextEdit>, String> {
    let Some(edits) = value.as_array() else {
        return Ok(Vec::new());
    };
    edits
        .iter()
        .map(|edit| {
            let range = parse_range(edit.get("range"))?;
            let new_text = edit
                .get("newText")
                .and_then(Value::as_str)
                .ok_or("text edit without newText")?
                .to_string();
            Ok(TextEdit { range, new_text })
        })
        .collect()
}

fn parse_position(value: &Value) -> Result<Position, String> {
    let line = value
        .get("line")
        .and_then(Value::as_i64)
        .ok_or("position without line")?;
    let character = value
        .get("character")
        .and_then(Value::as_i64)
        .ok_or("position without character")?;
    if line < 0 || character < 0 {
        return Err("negative position".to_string());
    }
    Ok(Position {
        line: line as u32,
        character: character as u32,
    })
}

fn parse_range(value: Option<&Value>) -> Result<Range, String> {
    let value = value.ok_or("range is missing")?;
    let start = value.get("start").ok_or("range without start")?;
    let end = value.get("end").ok_or("range without end")?;
    Ok(Range {
        start: parse_position(start)?,
        end: parse_position(end)?,
    })
}

pub(crate) fn file_edit(path: &Path, edits: Vec<TextEdit>) -> Result<FileEdit, String> {
    plugin_api::make_file_edit(path, edits)
}

pub fn file_uri(path: &Path) -> Result<String, String> {
    let absolute = path
        .canonicalize()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let text = absolute
        .to_str()
        .ok_or_else(|| format!("{} is not valid utf-8", absolute.display()))?;
    let mut out = String::from("file://");
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    Ok(out)
}

pub fn uri_path(uri: &str) -> Result<PathBuf, String> {
    let rest = uri
        .strip_prefix("file://")
        .ok_or_else(|| format!("unsupported uri `{uri}`"))?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3])
                .map_err(|_| "invalid percent escape".to_string())?;
            out.push(
                u8::from_str_radix(hex, 16).map_err(|_| "invalid percent escape".to_string())?,
            );
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    let text = String::from_utf8(out).map_err(|_| "uri is not utf-8".to_string())?;
    Ok(PathBuf::from(text))
}

fn duration_env(key: &str, default_ms: u64) -> Duration {
    let millis = std::env::var(key)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(default_ms);
    Duration::from_millis(millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmpagent")
            .join(format!("lsp-client-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn references_parse_into_file_line_character() {
        // The `Location[]` shape `textDocument/references` returns.
        let value = crate::json::Value::parse(
            r#"[{"uri":"file:///tmp/a.rs","range":{"start":{"line":3,"character":7},"end":{"line":3,"character":9}}},{"uri":"file:///tmp/b.rs","range":{"start":{"line":0,"character":0},"end":{"line":0,"character":1}}}]"#,
        )
        .expect("json");
        let locations = parse_locations(&value).expect("locations");
        assert_eq!(locations.len(), 2);
        assert!(locations[0].0.ends_with("a.rs"));
        assert_eq!((locations[0].1, locations[0].2), (3, 7));
        assert!(locations[1].0.ends_with("b.rs"));
        assert_eq!((locations[1].1, locations[1].2), (0, 0));
    }

    #[test]
    fn refactor_actions_offer_extract_function() {
        if std::process::Command::new("rust-analyzer")
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| !status.success())
            .unwrap_or(true)
        {
            eprintln!("skip: rust-analyzer not found");
            return;
        }
        let root = scratch("extract-actions");
        std::fs::create_dir_all(root.join("src")).expect("src");
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .expect("manifest");
        let file = root.join("src/lib.rs");
        std::fs::write(
            &file,
            "pub fn total(items: &[i32]) -> i32 {\n    let mut sum = 0;\n    for item in items {\n        sum += *item;\n    }\n    sum\n}\n",
        )
        .expect("lib");
        let mut session = Session::open(&root).expect("session");
        let range = Range {
            start: Position {
                line: 1,
                character: 4,
            },
            end: Position {
                line: 4,
                character: 5,
            },
        };
        let actions = session.refactor_actions(&file, range).expect("actions");
        assert!(
            actions.iter().any(|action| {
                action.kind.as_deref() == Some("refactor.extract")
                    && action.title.eq_ignore_ascii_case("Extract into function")
            }),
            "expected extract-function among {:?}",
            actions
                .iter()
                .map(|action| &action.title)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn parses_plaintext_hover_signature_and_docs() {
        let payload =
            Value::parse(r#"{"contents":"livedemo\n\npub fn add(a: i32) -> i32\n\nAdd."}"#)
                .expect("json");
        let hover = parse_hover(&payload).expect("hover");
        assert_eq!(
            hover.signature.as_deref(),
            Some("pub fn add(a: i32) -> i32")
        );
        assert_eq!(hover.docs.as_deref(), Some("Add."));
    }

    #[test]
    fn rejects_an_oversized_message() {
        let frame = format!("Content-Length: {}\r\n\r\n", MAX_MESSAGE_BYTES + 1);
        let mut reader = BufReader::new(frame.as_bytes());
        assert!(read_message(&mut reader).is_none());
    }

    #[test]
    fn document_changes_win_and_duplicates_are_removed() {
        let root = scratch("workspace-edit");
        let file = root.join("lib.rs");
        std::fs::write(&file, "pub fn add() {}\n").expect("lib");
        let uri = file_uri(&file).expect("uri");
        let edit = |new: &str| {
            Value::object(vec![
                (
                    "range",
                    Value::object(vec![
                        (
                            "start",
                            Value::object(vec![
                                ("line", Value::number(0)),
                                ("character", Value::number(7)),
                            ]),
                        ),
                        (
                            "end",
                            Value::object(vec![
                                ("line", Value::number(0)),
                                ("character", Value::number(10)),
                            ]),
                        ),
                    ]),
                ),
                ("newText", Value::String(new.to_string())),
            ])
        };
        let payload = Value::object(vec![
            (
                "changes",
                Value::Object(BTreeMap::from([(
                    uri.clone(),
                    Value::Array(vec![edit("wrong")]),
                )])),
            ),
            (
                "documentChanges",
                Value::Array(vec![Value::object(vec![
                    (
                        "textDocument",
                        Value::object(vec![("uri", Value::String(uri)), ("version", Value::Null)]),
                    ),
                    ("edits", Value::Array(vec![edit("sum"), edit("sum")])),
                ])]),
            ),
        ]);
        let files = parse_workspace_edit(&payload).expect("edit");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].edits.len(), 1);
        assert_eq!(files[0].edits[0].new_text, "sum");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_position_requires_both_coordinates() {
        let value =
            Value::parse(r#"{"start":{"line":1},"end":{"line":1,"character":2}}"#).expect("json");
        assert!(parse_range(Some(&value)).is_err());
    }

    #[test]
    fn parses_hover_signature_and_docs() {
        let payload = Value::parse(
            r#"{"contents":{"kind":"markdown","value":"\n```rust\ndemo\n```\n\n```rust\npub fn add(left: i32, right: i32) -> i32\n```\n\n---\n\nAdd two numbers."},"range":{"start":{"line":3,"character":7},"end":{"line":3,"character":10}}}"#,
        )
        .expect("json");
        let hover = parse_hover(&payload).expect("hover");
        assert_eq!(
            hover.signature.as_deref(),
            Some("pub fn add(left: i32, right: i32) -> i32")
        );
        assert_eq!(hover.docs.as_deref(), Some("Add two numbers."));
        assert!(parse_hover(&Value::Null).is_none());
    }

    #[test]
    fn kind_names_cover_the_symbol_table() {
        assert_eq!(kind_name(1), "file");
        assert_eq!(kind_name(12), "function");
        assert_eq!(kind_name(23), "struct");
        assert_eq!(kind_name(999), "symbol");
        let symbol = Symbol {
            name: "add".to_string(),
            kind: 12,
            container: None,
            file: PathBuf::from("src/lib.rs"),
            line: 0,
            character: 0,
            start_line: 0,
            end_line: 0,
            detail: None,
            signature: None,
            docs: None,
        };
        assert_eq!(symbol.kind_name(), "function");
    }

    #[test]
    fn a_live_session_answers_diagnostics_resolve_and_an_overlay() {
        if std::process::Command::new("rust-analyzer")
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| !status.success())
            .unwrap_or(true)
        {
            eprintln!("skip: rust-analyzer not found");
            return;
        }
        let root = scratch("diagnose-resolve");
        std::fs::create_dir_all(root.join("src")).expect("src");
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .expect("manifest");
        let file = root.join("src/lib.rs");
        std::fs::write(
            &file,
            "pub fn add(left: i32, right: i32) -> i32 {\n    left + right\n}\n\npub fn dead() {\n    let unused = 1;\n}\n",
        )
        .expect("lib");

        // Diagnostics are asked of the server, not synthesized.
        let mut session = Session::open(&root).expect("session");
        let diagnostics = session.diagnostics(&file).expect("diagnostics");
        assert!(
            diagnostics.len() < 1000,
            "sanity bound: {}",
            diagnostics.len()
        );
        session.shutdown();

        // A resolve round-trip over an unsaved overlay buffer.
        let original = std::fs::read_to_string(&file).expect("original");
        let mut probe = original.clone();
        probe.push_str("\nfn __probe() {\n    std::fs::\n}\n");
        let position = Position {
            line: original.lines().count() as u32 + 2,
            character: 4 + "std::fs::".len() as u32,
        };
        let mut overlay = Session::open_with_buffer(&root, &file, probe).expect("overlay");
        let items = overlay.completion(&file, position).expect("completions");
        assert!(!items.is_empty(), "expected std::fs completions");
        let mut item = items.into_iter().next().expect("one completion");
        overlay.resolve(&mut item).expect("resolve");
        overlay.shutdown();
        let _ = std::fs::remove_dir_all(&root);
    }
}
