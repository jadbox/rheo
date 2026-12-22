//! Local HTTP service: an OpenAI-compatible chat endpoint and an MCP
//! JSON-RPC endpoint over the same exact engine.
//!
//! The service is an adapter, never a second implementation:
//! - answers and documents come from `rheo-host`;
//! - bash plans and command help come from `rheo-host`.
//!
//! A chat request either answers an explicit `{program, query}` request or
//! returns a tool call for one of the engine tools. MCP exposes `tools/list`,
//! `tools/call`, `resources/list`, and `resources/read`. Prose uploads stay
//! resources; the one document reader remains `rheo-read`.

use rheo_host::conversation::{ConversationState, FollowupResolution, TurnObservation, TurnScope};
use rheo_host::insight::{GrepOptions, ReadOptions};
use rheo_host::paths::{default_state_dir, find_lexicons};
use rheo_host::soft::{
    SoftAssertion, SoftFact, SoftSeed, apply as apply_soft, extract_all as extract_soft_all,
};
use rheo_host::{Document, Host, HostOptions};
use rheo_reason::parse_atom;
use rheo_tool::mcp::{Importance, Lookup, Registry, ServerConfig};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEFAULT_BIND: &str = "127.0.0.1:8787";
const DEFAULT_DRAIN_TIMEOUT_SECS: u64 = 120;
/// A prose reader invocation is bounded so a slow or wedged document cannot
/// hold `reader_lock` and the HTTP request forever. A cold ledger build can
/// take longer; raise this for an operator's first index pass.
const DEFAULT_READER_TIMEOUT_SECS: u64 = 30;

static SERVE_SHUTDOWN: AtomicBool = AtomicBool::new(false);

extern "C" fn request_serve_shutdown(_signal: libc::c_int) {
    SERVE_SHUTDOWN.store(true, Ordering::SeqCst);
}

fn install_serve_shutdown() {
    unsafe {
        libc::signal(
            libc::SIGTERM,
            request_serve_shutdown as *const () as libc::sighandler_t,
        );
        libc::signal(
            libc::SIGINT,
            request_serve_shutdown as *const () as libc::sighandler_t,
        );
    }
}

fn drain_timeout_secs() -> u64 {
    std::env::var("RHEO_SERVE_DRAIN_TIMEOUT_SECS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .unwrap_or(DEFAULT_DRAIN_TIMEOUT_SECS)
}

fn reader_timeout() -> Duration {
    let seconds = std::env::var("RHEO_READER_TIMEOUT_SECS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .unwrap_or(DEFAULT_READER_TIMEOUT_SECS);
    Duration::from_secs(seconds)
}

/// Run a reader child with a wall-clock budget. Both pipes drain on their own
/// threads so a chatty child cannot deadlock; on expiry the child is killed
/// and reaped before the error returns, releasing the reader lock. This is
/// the same poll-then-kill pattern as the MCP server's bounded child runner.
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
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| format!("{phase}: no stdout pipe"))?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| format!("{phase}: no stderr pipe"))?;
    let out_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let err_reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr.read_to_end(&mut bytes);
        bytes
    });
    let started = std::time::Instant::now();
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
                "{phase}: exceeded its {}s reader budget; the child was killed",
                budget.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let stdout = out_reader.join().unwrap_or_default();
    let stderr = err_reader.join().unwrap_or_default();
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

struct ActiveRequestGuard {
    active: Arc<(Mutex<usize>, Condvar)>,
}

impl Drop for ActiveRequestGuard {
    fn drop(&mut self) {
        let (lock, ready) = &*self.active;
        if let Ok(mut count) = lock.lock() {
            *count = count.saturating_sub(1);
            ready.notify_all();
        }
    }
}
const MAX_BODY: usize = 8 * 1024 * 1024;
const MAX_HEADER: usize = 64 * 1024;
/// A chat turn may carry at most this many extracted documents and this many
/// bytes of their text. The body cap bounds the request; these bound the
/// persistent attachment cache and the per-turn clone.
const MAX_CHAT_DOCUMENTS: usize = 8;
const MAX_CHAT_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;
/// The same bounds for attached images. The service saves the bytes under
/// `uploads/` and hands the path to the CLI's advisory image assessment.
const MAX_CHAT_IMAGES: usize = 8;
const MAX_CHAT_IMAGE_BYTES: usize = 8 * 1024 * 1024;
/// Follow-up revisions replay only the last 24 user turns: `it` refers to the
/// artifact in the recent working set, not to a construction from an hour ago.
const MAX_FOLLOWUP_TURNS: usize = 24;
/// Soft facts are conversation memory, not a cache with an expiry: every user
/// turn the client sends is scanned. 1024 definitions is roughly 1 MiB of
/// small strings and far beyond any human conversation; the 8 MiB body cap is
/// the real ceiling.
const MAX_SOFT_FACTS: usize = 1024;
const TOOL_QUERY: &str = "rheo_query";
const TOOL_CHECK: &str = "rheo_check";
const TOOL_READ: &str = "rheo_read_resource";
const TOOL_FILE_READ: &str = "rheo_read";
const TOOL_GREP: &str = "rheo_grep";
const TOOL_LIST: &str = "rheo_list_resources";
const TOOL_PLAN: &str = "rheo_plan";
const TOOL_HELP: &str = "rheo_help";
const TOOL_RHEO_HELP: &str = "rheo-help";
const TOOL_BUILD: &str = "rheo_build";
const TOOL_JOIN: &str = "rheo_join";
const TOOL_CONNECT: &str = "rheo_connect";
const TOOL_CONTRACT: &str = "rheo_contract_check";
const TOOL_ADD_FN: &str = "rheo_add_function";
const TOOL_MODIFY_FN: &str = "rheo_modify_function";
const TOOL_WRITE: &str = "rheo_write";

pub mod tooling;

/// The 9.0 request seam: the service parses a chat prompt with the same
/// `rheo_effect::Request` the CLI uses. A target named in the prompt is a
/// path the reader/profile branch may answer; the question is the prompt with
/// the target token removed.
pub fn shared_request(prompt: &str) -> Result<rheo_effect::Request, rheo_effect::MissingTarget> {
    rheo_effect::Request::parse(&[prompt.to_string()])
}

/// The service's projection of a prompt onto the neutral intent. It shares
/// `rheo_simplify::classify_intent` with the CLI; the CLI's richer
/// repair/construct/action route is `Other` there and is handled by its own
/// handler, not by this subset.
pub fn shared_intent(prompt: &str) -> rheo_effect::Intent {
    match rheo_simplify::classify_intent(prompt) {
        rheo_simplify::AskIntent::Compact => rheo_effect::Intent::Compact,
        rheo_simplify::AskIntent::AuditLogic => rheo_effect::Intent::AuditLogic,
        rheo_simplify::AskIntent::Query => rheo_effect::Intent::Question,
    }
}

/// Project an `Envelope` through the shared Data-register response catalog.
pub fn render_envelope_response(
    envelope: &rheo_effect::Envelope,
    intent: rheo_effect::Intent,
    tier: rheo_effect::ResponseTier,
) -> Result<rheo_effect::Response, String> {
    let ctx = rheo_effect::response::ResponseContext {
        intent,
        status: envelope.status(),
        tier,
        has_next: !envelope.next.is_empty(),
        frame: rheo_effect::response::Frame::Literal,
    };
    rheo_effect::response::render::render(&rheo_effect::response::default_catalog(), envelope, &ctx)
}

/// The service's projection of a prompt onto the shared harness shape. The
/// CLI calls `rheo_tool::plan::shape` directly; this wrapper proves both
/// surfaces share the same classifier.
pub fn shared_shape(prompt: &str) -> Option<rheo_tool::plan::Shape> {
    rheo_tool::plan::shape(prompt)
}

/// The service's projection of a Phase 10 prompt onto the shared spec/root
/// resolution. The CLI calls the same `rheo_effect::request::resolve_spec`.
pub fn shared_spec(prompt: &str, root: &std::path::Path) -> rheo_effect::request::SpecResolution {
    rheo_effect::request::resolve_spec(prompt, root)
}

pub fn command(args: &[String]) -> Result<ExitCode, String> {
    dispatch(args, &[])
}

/// CLI wrapper entry: `rheo-llm serve ...` starts `rheo-llm serve run`.
pub fn cli_command(args: &[String]) -> Result<ExitCode, String> {
    dispatch(args, &["serve"])
}

fn dispatch(args: &[String], prefix: &[&str]) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        Some("start") => start(&args[1..], prefix),
        Some("restart") => restart(&args[1..], prefix),
        Some("stop") => stop(&args[1..]),
        Some("status") => status(&args[1..]),
        Some("clear") => clear(&args[1..]),
        Some("run") => run(&args[1..]),
        None | Some("-h") | Some("--help") => {
            print_help();
            Ok(ExitCode::SUCCESS)
        }
        Some(other) => Err(format!(
            "unknown `serve` command `{other}`; use start, stop, status, clear, or run"
        )),
    }
}

fn print_help() {
    println!(
        "\
Usage: rheo-serve <start|restart|stop|status|clear|run> [options]
       rheo-llm serve <start|restart|stop|status|clear|run> [options]

  start    start a background service
  restart  stop the service, then start it again with the same flags
  stop     stop the service recorded for the bind address
  status   report whether it is running
  clear    debug: reset the document cache (and live memory)
  run      run in the foreground

Clear targets:
  documents (default)  drop the attached-document cache
  cache                documents + the reader's on-disk index
  facts | history      same reset; facts/history live in the client's messages
  all                  documents + reader cache

Options:
  --bind ADDR       listen address (default: {DEFAULT_BIND})
  --root DIR        workspace root for resources and program paths (default: .)
  --state-dir DIR   PID and log directory (default: XDG state or ~/.local/state/rheo)
  --log FILE        start: service log file
  --pdf-script FILE PDF extraction script (default: checkout scripts/pdf-to-text.sh)
  --knowledge-dir DIR  global library directory (alias of $RHEO_LIBRARY_DIR; default: XDG config)
  --library         expose the global library as resources (default: on)
  --no-library      do not expose the global library
  --reader NAME     answer prose questions from one library entry or text file
                    (default: every text resource in the global library)
  --profile DIR     answer through the CLI's document profile (`rheo ask --profile`)
  --mcp NAME=CMD    configure a stdio MCP server (repeatable)
  --plain           disable self-reflective wording of text answers
  -h, --help        show this help

Chat: OpenAI /v1/chat/completions with tools and SSE streaming.
Prose: without --reader, a normal question goes to every text resource in the
       global library; --reader NAME narrows the scope to one entry or file.
MCP:  /mcp tools/list, tools/call, resources/list, resources/read.
Tools: rheo_query, rheo_check, rheo_contract_check, rheo_add_function, rheo_modify_function,
       rheo_plan (returns commands only; the client executes them).
Uploaded text, Markdown, and PDF files become resources; an uploaded .rhl can
supply the program. Unknown explicitly requested facts can call a declared
Perplexity tool; the result is external and is not admitted.
"
    );
}

#[derive(Clone)]
struct Options {
    bind: String,
    root: PathBuf,
    state_dir: PathBuf,
    log: Option<PathBuf>,
    /// `--knowledge-dir` / `$RHEO_KNOWLEDGE_DIR`: the global library root.
    /// The library crate already honours `$RHEO_LIBRARY_DIR`; this names
    /// the same directory from the service's own flag/env surface.
    knowledge_dir: Option<PathBuf>,
    library: bool,
    pdf_script: PathBuf,
    reader: Option<String>,
    profile: Option<String>,
    plain: bool,
    /// Operator MCP servers, each `NAME=COMMAND ARGS...`.
    mcp: Vec<String>,
}

fn parse_options(args: &[String], allow_log: bool) -> Result<Options, String> {
    let mut options = Options {
        bind: DEFAULT_BIND.to_string(),
        root: PathBuf::from("."),
        state_dir: default_state_dir(),
        log: None,
        knowledge_dir: std::env::var_os("RHEO_KNOWLEDGE_DIR").map(PathBuf::from),
        library: true,
        pdf_script: default_pdf_script(),
        reader: None,
        profile: None,
        plain: false,
        mcp: Vec::new(),
    };
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--bind" => {
                options.bind = args
                    .get(index + 1)
                    .ok_or_else(|| "`--bind` requires an address".to_string())?
                    .clone();
                index += 2;
            }
            "--root" => {
                options.root = PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--root` requires a directory".to_string())?,
                );
                index += 2;
            }
            "--state-dir" => {
                options.state_dir = PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--state-dir` requires a directory".to_string())?,
                );
                index += 2;
            }
            "--log" if allow_log => {
                options.log = Some(PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--log` requires a file".to_string())?,
                ));
                index += 2;
            }
            "--knowledge-dir" => {
                options.knowledge_dir =
                    Some(PathBuf::from(args.get(index + 1).ok_or_else(|| {
                        "`--knowledge-dir` requires a directory".to_string()
                    })?));
                index += 2;
            }
            "--library" => {
                options.library = true;
                index += 1;
            }
            "--no-library" => {
                options.library = false;
                index += 1;
            }
            "--pdf-script" => {
                options.pdf_script = PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--pdf-script` requires a path".to_string())?,
                );
                index += 2;
            }
            "--reader" => {
                options.reader = Some(
                    args.get(index + 1)
                        .ok_or_else(|| {
                            "`--reader` requires a library entry or text file".to_string()
                        })?
                        .clone(),
                );
                index += 2;
            }
            "--profile" => {
                options.profile = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--profile` requires a directory".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--mcp" => {
                options.mcp.push(
                    args.get(index + 1)
                        .ok_or_else(|| "`--mcp` requires NAME=COMMAND".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--plain" => {
                options.plain = true;
                index += 1;
            }
            "-h" | "--help" => {
                print_help();
                return Err("help".to_string());
            }
            value => return Err(format!("unknown `serve` option `{value}`")),
        }
    }
    let port = bind_port(&options.bind)?;
    if port == 0 {
        return Err("`--bind` must use a fixed port, not 0".to_string());
    }
    Ok(options)
}

fn default_pdf_script() -> PathBuf {
    if let Some(path) = std::env::var_os("RHEO_PDF_SCRIPT") {
        return PathBuf::from(path);
    }
    let mut starts = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(parent) = exe.parent()
    {
        starts.push(parent.to_path_buf());
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    for start in starts {
        for dir in start.ancestors() {
            let candidate = dir.join("scripts/pdf-to-text.sh");
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    PathBuf::from("scripts/pdf-to-text.sh")
}

/// The reader binary the CLI uses: `RHEO_READ_BIN`, a `rheo-read` sibling, or
/// the `rheo` CLI itself (which embeds the same reader CLI and switches to it
/// under `RHEO_READER_MODE`). The last fallback guarantees a service built
/// with `cargo build -p rheo-cli` always has a reader available.
fn reader_binary() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("RHEO_READ_BIN") {
        let path = PathBuf::from(path);
        let path = path.canonicalize().unwrap_or(path);
        return path.is_file().then_some(path);
    }
    let exe = std::env::current_exe().ok()?;
    // The `rheo` binary embeds the same reader CLI; prefer it so the service
    // and reader versions cannot drift when only `rheo-cli` was built.
    if exe.file_name().and_then(|name| name.to_str()) == Some("rheo") {
        return Some(exe);
    }
    let mut dir = exe.parent();
    while let Some(parent) = dir {
        let candidate = parent.join("rheo-read");
        if candidate.is_file() {
            return Some(candidate);
        }
        dir = parent.parent();
    }
    rheo_binary()
}

/// Locate the `rheo` binary for the explicit CLI-only delegated operations:
/// `report`, `check` (file/attached), codegen/update-function, spec generation,
/// profile answers, image assessment, and prompt-only inquiry. Normal chat
/// turns (calculation, soft assertions, writing, discourse attachment, JSON
/// directive) must not call this; the E1 scope boundary keeps those in-process.
/// Reader-mode prose (`reader_binary`) is a separate `rheo-read` sidecar and
/// falls back to this helper only when no `rheo-read`/`RHEO_READ_BIN` exists.
fn rheo_binary() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("RHEO_BIN") {
        let path = PathBuf::from(path);
        let path = path.canonicalize().unwrap_or(path);
        return path.is_file().then_some(path);
    }
    let exe = std::env::current_exe().ok()?;
    let mut dir = exe.parent();
    while let Some(parent) = dir {
        let candidate = parent.join("rheo");
        if candidate.is_file() {
            return Some(candidate);
        }
        dir = parent.parent();
    }
    None
}

fn bind_port(bind: &str) -> Result<u16, String> {
    let port = bind
        .rsplit(':')
        .next()
        .ok_or_else(|| format!("`{bind}` has no port"))?;
    port.parse::<u16>()
        .map_err(|_| format!("`{bind}` has an invalid port"))
}

fn pid_path(options: &Options) -> Result<PathBuf, String> {
    Ok(options
        .state_dir
        .join(format!("serve-{}.pid", bind_port(&options.bind)?)))
}

fn log_path(options: &Options) -> Result<PathBuf, String> {
    Ok(options
        .state_dir
        .join(format!("serve-{}.log", bind_port(&options.bind)?)))
}

fn canonical_root(root: &Path) -> Result<PathBuf, String> {
    root.canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))
}

fn find_program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn start(args: &[String], prefix: &[&str]) -> Result<ExitCode, String> {
    let options = match parse_options(args, true) {
        Ok(options) => options,
        Err(error) if error == "help" => return Ok(ExitCode::SUCCESS),
        Err(error) => return Err(error),
    };
    let root = canonical_root(&options.root)?;
    fs::create_dir_all(&options.state_dir)
        .map_err(|error| format!("{}: {error}", options.state_dir.display()))?;
    let pid_file = pid_path(&options)?;
    if let Some(pid) = read_pid(&pid_file)?
        .filter(|pid| alive(*pid))
        .or_else(|| pid_on_port(&options.bind))
    {
        return Err(format!(
            "rheo-serve is already running at {} (pid {pid}); use `stop` or `restart`",
            options.bind
        ));
    }
    let log_file = options.log.clone().unwrap_or(log_path(&options)?);
    if let Some(parent) = log_file.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let log =
        fs::File::create(&log_file).map_err(|error| format!("{}: {error}", log_file.display()))?;
    let exe = std::env::current_exe().map_err(|error| format!("current exe: {error}"))?;
    // Detach from the invoking terminal. Without `setsid`, a service started
    // from a shell can receive SIGHUP when that shell exits.
    let mut command = if let Some(setsid) = find_program("setsid") {
        let mut command = Command::new(setsid);
        command.arg(&exe);
        command
    } else {
        Command::new(&exe)
    };
    command
        .args(prefix)
        .args(["run", "--bind", &options.bind, "--root"])
        .arg(&root)
        .arg("--state-dir")
        .arg(&options.state_dir)
        .arg("--pdf-script")
        .arg(&options.pdf_script);
    if let Some(reader) = &options.reader {
        command.arg("--reader").arg(reader);
    }
    if let Some(profile) = &options.profile {
        command.arg("--profile").arg(profile);
    }
    for mcp in &options.mcp {
        command.arg("--mcp").arg(mcp);
    }
    if let Some(knowledge_dir) = &options.knowledge_dir {
        command.arg("--knowledge-dir").arg(knowledge_dir);
    }
    if options.plain {
        command.arg("--plain");
    }
    let mut child = command
        .args(if options.library {
            vec![]
        } else {
            vec!["--no-library"]
        })
        .stdin(Stdio::null())
        .stdout(Stdio::from(
            log.try_clone()
                .map_err(|error| format!("{}: {error}", log_file.display()))?,
        ))
        .stderr(Stdio::from(log))
        .spawn()
        .map_err(|error| format!("could not start rheo-serve: {error}"))?;
    fs::write(&pid_file, child.id().to_string())
        .map_err(|error| format!("{}: {error}", pid_file.display()))?;
    for _ in 0..100 {
        if health(&options.bind) {
            println!(
                "rheo-serve started pid={} http://{}\n  root: {}\n  log: {}",
                child.id(),
                options.bind,
                root.display(),
                log_file.display()
            );
            return Ok(ExitCode::SUCCESS);
        }
        if let Some(status) = child.try_wait().map_err(|error| format!("wait: {error}"))? {
            let _ = fs::remove_file(&pid_file);
            return Err(format!(
                "rheo-serve exited with {status}; see {}",
                log_file.display()
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = fs::remove_file(&pid_file);
    Err(format!(
        "rheo-serve did not become healthy; see {}",
        log_file.display()
    ))
}

fn stop(args: &[String]) -> Result<ExitCode, String> {
    let options = match parse_options(args, false) {
        Ok(options) => options,
        Err(error) if error == "help" => return Ok(ExitCode::SUCCESS),
        Err(error) => return Err(error),
    };
    let pid_file = pid_path(&options)?;
    let recorded = read_pid(&pid_file)?;
    // A live recorded PID is authoritative. Fall back to the port only when
    // the recorded PID is stale; a missing PID file must not let `stop` kill
    // another service that happens to hold the port (parallel tests reuse
    // ephemeral ports).
    let target = match recorded {
        Some(pid) if alive(pid) => Some(pid),
        Some(_) => pid_on_port(&options.bind),
        None => None,
    };
    let Some(pid) = target else {
        let _ = fs::remove_file(&pid_file);
        println!("rheo-serve is not running at {}", options.bind);
        return Ok(ExitCode::SUCCESS);
    };
    if alive(pid) {
        let status = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status()
            .map_err(|error| format!("kill: {error}"))?;
        if !status.success() {
            return Err(format!("could not stop pid {pid}"));
        }
        let timeout = Duration::from_secs(drain_timeout_secs());
        let started = std::time::Instant::now();
        while alive(pid) && started.elapsed() < timeout {
            std::thread::sleep(Duration::from_millis(50));
        }
        if alive(pid) {
            return Err(format!(
                "rheo-serve pid {pid} is still draining after {}s; not killing it (set RHEO_SERVE_DRAIN_TIMEOUT_SECS to wait longer)",
                timeout.as_secs()
            ));
        }
    }
    let _ = fs::remove_file(&pid_file);
    println!("rheo-serve stopped pid={pid}");
    Ok(ExitCode::SUCCESS)
}

/// Stop the service at the bind address (a no-op when it is not running), then
/// start it again with the same flags. A rebuild hook calls this.
fn restart(args: &[String], prefix: &[&str]) -> Result<ExitCode, String> {
    let options = match parse_options(args, false) {
        Ok(options) => options,
        Err(error) if error == "help" => return Ok(ExitCode::SUCCESS),
        Err(error) => return Err(error),
    };
    // The running service's flags are the defaults; an explicit flag appended
    // afterwards wins, because the parser takes the last occurrence.
    let mut inherited = running_args(&options);
    inherited.extend(args.iter().cloned());
    let _ = stop(args)?;
    start(&inherited, prefix)
}

/// The `run` arguments of the live service, read from its command line so
/// `restart` keeps flags such as `--reader` that the caller did not repeat.
fn running_args(options: &Options) -> Vec<String> {
    let pid = pid_path(options)
        .ok()
        .and_then(|path| read_pid(&path).ok().flatten())
        .filter(|pid| alive(*pid))
        .or_else(|| pid_on_port(&options.bind));
    let Some(pid) = pid else {
        return Vec::new();
    };
    let Ok(raw) = fs::read(format!("/proc/{pid}/cmdline")) else {
        return Vec::new();
    };
    let parts: Vec<String> = raw
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .map(|part| String::from_utf8_lossy(part).to_string())
        .collect();
    run_args(&parts)
}

/// The arguments after the `run` subcommand.
fn run_args(parts: &[String]) -> Vec<String> {
    parts
        .iter()
        .position(|part| part == "run")
        .map(|at| parts[at + 1..].to_vec())
        .unwrap_or_default()
}

fn status(args: &[String]) -> Result<ExitCode, String> {
    let options = match parse_options(args, false) {
        Ok(options) => options,
        Err(error) if error == "help" => return Ok(ExitCode::SUCCESS),
        Err(error) => return Err(error),
    };
    let pid_file = pid_path(&options)?;
    let target = read_pid(&pid_file)?
        .filter(|pid| alive(*pid))
        .or_else(|| pid_on_port(&options.bind));
    let Some(pid) = target else {
        println!("rheo-serve is not running at {}", options.bind);
        return Ok(ExitCode::from(1));
    };
    if alive(pid) {
        let health = if health(&options.bind) {
            "ok"
        } else {
            "unavailable"
        };
        println!(
            "rheo-serve running pid={pid} http://{} health={health}",
            options.bind
        );
        Ok(ExitCode::SUCCESS)
    } else {
        println!("rheo-serve is not running (stale pid {pid})");
        Ok(ExitCode::from(1))
    }
}

/// `serve clear [documents|cache|facts|history|all]`: a debug reset. The
/// document cache is the service's only conversation state; facts and revision
/// history are reconstructed from the client's messages each turn.
fn clear(args: &[String]) -> Result<ExitCode, String> {
    let (target, rest) = match args.first() {
        Some(target) if !target.starts_with('-') => (target.as_str(), &args[1..]),
        _ => ("documents", args),
    };
    let options = match parse_options(rest, false) {
        Ok(options) => options,
        Err(error) if error == "help" => {
            print_help();
            return Ok(ExitCode::SUCCESS);
        }
        Err(error) => return Err(error),
    };
    let (reader, note) = match target {
        "documents" | "document" | "docs" => (false, None),
        "cache" | "all" => (true, None),
        "facts" | "soft-facts" | "soft" => (
            false,
            Some("soft facts are per request; clear the client's message history to forget them"),
        ),
        "history" => (
            false,
            Some("revision history is the client's messages array; clear it there"),
        ),
        other => {
            return Err(format!(
                "unknown `clear` target `{other}`; use documents, cache, facts, history, or all"
            ));
        }
    };
    let cache = options.state_dir.join("cache");
    let removed = fs::remove_file(cache.join(LAST_DOCUMENTS)).is_ok();
    let _ = fs::remove_file(cache.join(LAST_IMAGES));
    let reader_removed = reader && fs::remove_dir_all(cache.join("reader")).is_ok();
    let live = clear_live(&options.bind, reader);
    println!(
        "cleared document cache ({}){}",
        if removed {
            "last-documents.json removed"
        } else {
            "no cached file"
        },
        if reader_removed {
            "; reader cache removed"
        } else {
            ""
        }
    );
    if live {
        println!("live service on {}: memory cleared", options.bind);
    } else {
        println!("service not running; disk cleared, memory starts empty on next start");
    }
    if let Some(note) = note {
        println!("note: {note}");
    }
    Ok(ExitCode::SUCCESS)
}

/// Ask the running service to drop its in-memory attachment cache. A service
/// that is not running needs only the disk clear.
fn clear_live(bind: &str, reader: bool) -> bool {
    let Ok(mut addrs) = bind.to_socket_addrs() else {
        return false;
    };
    let Some(addr) = addrs.next() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(250)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let body = json!({"reader": reader}).to_string();
    let request = format!(
        "POST /debug/clear HTTP/1.1\r\nHost: {bind}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response);
    String::from_utf8_lossy(&response).starts_with("HTTP/1.1 200")
}

/// The process listening on the bind address, independent of the PID file.
/// A stale PID file must not make `stop` or `restart` miss a live service.
fn pid_on_port(bind: &str) -> Option<u32> {
    let port = bind.rsplit(':').next()?.parse::<u16>().ok()?;
    let output = Command::new("ss").args(["-ltnp"]).output().ok()?;
    parse_ss_pid(&String::from_utf8_lossy(&output.stdout), port)
}

fn parse_ss_pid(text: &str, port: u16) -> Option<u32> {
    let marker = format!(":{port}");
    for line in text.lines() {
        let Some(at) = line.find(&marker) else {
            continue;
        };
        let rest = &line[at + marker.len()..];
        if !(rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t')) {
            continue;
        }
        let Some(pid_at) = line.find("pid=") else {
            continue;
        };
        let digits: String = line[pid_at + 4..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if let Ok(pid) = digits.parse() {
            return Some(pid);
        }
    }
    None
}

fn read_pid(path: &Path) -> Result<Option<u32>, String> {
    match fs::read_to_string(path) {
        Ok(text) => text
            .trim()
            .parse::<u32>()
            .map(Some)
            .map_err(|_| format!("{}: invalid PID file", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn health(bind: &str) -> bool {
    let Ok(mut addrs) = bind.to_socket_addrs() else {
        return false;
    };
    let Some(addr) = addrs.next() else {
        return false;
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(250)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    let request = format!("GET /health HTTP/1.1\r\nHost: {bind}\r\nConnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut response = Vec::new();
    let _ = stream.read_to_end(&mut response);
    String::from_utf8_lossy(&response).starts_with("HTTP/1.1 200")
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let options = match parse_options(args, false) {
        Ok(options) => options,
        Err(error) if error == "help" => return Ok(ExitCode::SUCCESS),
        Err(error) => return Err(error),
    };
    if let Some(knowledge_dir) = &options.knowledge_dir {
        // SAFETY: set once at startup, before any thread reads the env.
        unsafe { std::env::set_var("RHEO_LIBRARY_DIR", knowledge_dir) };
    }
    let root = canonical_root(&options.root)?;
    fs::create_dir_all(&options.state_dir)
        .map_err(|error| format!("{}: {error}", options.state_dir.display()))?;
    let pid_file = pid_path(&options)?;
    if let Some(pid) = read_pid(&pid_file)?
        && pid != std::process::id()
        && alive(pid)
    {
        return Err(format!(
            "rheo-serve is already running at {} (pid {pid})",
            options.bind
        ));
    }
    install_serve_shutdown();
    let listener =
        TcpListener::bind(&options.bind).map_err(|error| format!("{}: {error}", options.bind))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("nonblocking listener: {error}"))?;
    let addr = listener
        .local_addr()
        .map_err(|error| format!("local address: {error}"))?;
    fs::write(&pid_file, std::process::id().to_string())
        .map_err(|error| format!("{}: {error}", pid_file.display()))?;
    eprintln!("rheo-serve listening on http://{addr}");
    eprintln!("  root: {}", root.display());
    if let Some(reader) = &options.reader {
        eprintln!("  reader: {reader}");
    }
    if let Some(profile) = &options.profile {
        eprintln!("  profile: {profile}");
    }
    if !addr.ip().is_loopback() {
        eprintln!("warning: the service is bound to a non-loopback address");
    }
    let host = Host::new(HostOptions {
        root: root.clone(),
        cache_dir: options.state_dir.join("cache"),
        pdf_script: options.pdf_script.clone(),
        library: options.library,
    });
    let last_documents = load_last_documents(&host);
    let mut mcp = Registry::new();
    for spec in &options.mcp {
        let config = ServerConfig::parse_spec(spec)?;
        let count = mcp
            .register(&config)
            .map_err(|reason| format!("mcp `{}`: {reason}", config.name))?;
        eprintln!("  mcp {}: {count} tool(s)", config.name);
    }
    let server = Arc::new(Server {
        host,
        reader: options.reader.clone(),
        profile: options.profile.clone(),
        plain: options.plain,
        reader_lock: Mutex::new(()),
        last_documents: Mutex::new(last_documents),
        mcp: Mutex::new(mcp),
        counter: AtomicU64::new(1),
    });
    // Warm the verified model snapshot off the accept path: the first chat
    // turn should not pay the ledger replay, while an edited model file still
    // invalidates the metadata-keyed cache.
    {
        let server = Arc::clone(&server);
        std::thread::spawn(move || {
            let _ = cached_model_snapshot(server.host.root());
        });
    }
    let active: Arc<(Mutex<usize>, Condvar)> = Arc::new((Mutex::new(0usize), Condvar::new()));
    loop {
        if SERVE_SHUTDOWN.load(Ordering::SeqCst) {
            eprintln!("rheo-serve draining in-flight requests");
            break;
        }
        match listener.accept() {
            Ok((stream, _)) => {
                if let Ok(mut count) = active.0.lock() {
                    *count += 1;
                }
                let server = Arc::clone(&server);
                let active = Arc::clone(&active);
                std::thread::spawn(move || {
                    let _guard = ActiveRequestGuard { active };
                    let _ = server.handle(stream);
                });
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => eprintln!("accept: {error}"),
        }
    }
    drop(listener);
    let (lock, ready) = &*active;
    let mut in_flight = lock.lock().unwrap_or_else(|error| error.into_inner());
    while *in_flight > 0 {
        in_flight = ready
            .wait(in_flight)
            .unwrap_or_else(|error| error.into_inner());
    }
    let _ = fs::remove_file(&pid_file);
    Ok(ExitCode::SUCCESS)
}

/// Every last explicit attachment survives a service restart: a client that
/// drops the file part on a later turn still asks about the same document.
const LAST_DOCUMENTS: &str = "last-documents.json";
const LAST_IMAGES: &str = "last-images.json";

#[derive(Clone, Debug)]
struct ImageAttachment {
    /// Workspace-relative upload path, also the citation the CLI prints.
    name: String,
    path: PathBuf,
    mime: String,
}

fn load_last_images(host: &Host) -> Vec<ImageAttachment> {
    load_images_file(&host.cache_dir().join(LAST_IMAGES), host.root())
}

fn save_last_images(host: &Host, images: &[ImageAttachment]) {
    save_images_file(&host.cache_dir().join(LAST_IMAGES), images);
}

fn load_images_file(path: &Path, root: &Path) -> Vec<ImageAttachment> {
    let Ok(metadata) = fs::metadata(path) else {
        return Vec::new();
    };
    if metadata.len() > (MAX_CHAT_IMAGE_BYTES as u64) * 2 {
        return Vec::new();
    }
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    let images: Vec<ImageAttachment> = items
        .iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.to_string();
            let relative = Path::new(&name);
            if relative.is_absolute()
                || relative.components().any(|part| {
                    !matches!(
                        part,
                        std::path::Component::Normal(_) | std::path::Component::CurDir
                    )
                })
            {
                return None;
            }
            let path = root.join(relative);
            if !path.is_file() {
                return None;
            }
            let mime = item
                .get("mime")
                .and_then(Value::as_str)
                .unwrap_or("image/png")
                .to_string();
            Some(ImageAttachment { name, path, mime })
        })
        .collect();
    if image_bounds(&images).is_err() {
        return Vec::new();
    }
    images
}

fn save_images_file(path: &Path, images: &[ImageAttachment]) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let value = Value::Array(
        images
            .iter()
            .map(|image| {
                json!({
                    "name": image.name,
                    "mime": image.mime,
                })
            })
            .collect(),
    );
    let _ = fs::write(path, value.to_string());
}

fn load_last_documents(host: &Host) -> Vec<Document> {
    let path = host.cache_dir().join(LAST_DOCUMENTS);
    let Ok(metadata) = fs::metadata(&path) else {
        return Vec::new();
    };
    if metadata.len() > (MAX_CHAT_DOCUMENT_BYTES as u64) * 2 {
        return Vec::new();
    }
    let Ok(text) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    let documents: Vec<Document> = items
        .iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.to_string();
            let text = item.get("text")?.as_str()?.to_string();
            let mime = match item.get("mime").and_then(Value::as_str) {
                Some("text/markdown") => "text/markdown",
                _ => "text/plain",
            };
            Some(Document {
                uri: format!("upload://{name}"),
                name,
                text,
                mime,
            })
        })
        .collect();
    if document_bounds(&documents).is_err() {
        return Vec::new();
    }
    documents
}

fn save_last_documents(host: &Host, documents: &[Document]) {
    let path = host.cache_dir().join(LAST_DOCUMENTS);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let value = Value::Array(
        documents
            .iter()
            .map(|document| {
                json!({
                    "name": document.name,
                    "text": document.text,
                    "mime": document.mime,
                })
            })
            .collect(),
    );
    let _ = fs::write(path, value.to_string());
}

/// The per-session document manifests. `session_id` is the request body's
/// `session_id` or OpenAI `user`; an absent id is the shared `default`.
const SESSIONS_DIR: &str = "sessions";

fn session_slug(raw: &str) -> String {
    let mut slug = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            slug.push(ch.to_ascii_lowercase());
        } else if !slug.ends_with('_') {
            slug.push('_');
        }
        if slug.len() >= 64 {
            break;
        }
    }
    let slug = slug.trim_matches('_').to_string();
    if slug.is_empty() {
        "default".to_string()
    } else {
        slug
    }
}

fn session_id(body: &Value) -> String {
    if let Some(raw) = body
        .get("session_id")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            body.get("user")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
        })
    {
        return session_slug(raw);
    }
    // The Chat Completions API is stateless: it sends no session id. The first
    // user message is the stable seed (the full history is resent each turn),
    // so the same conversation gets the same fingerprint and a different one
    // gets a different session. An explicit `user`/`session_id` wins.
    let seed = body
        .get("messages")
        .and_then(Value::as_array)
        .and_then(|messages| {
            let system = messages
                .iter()
                .find(|message| message.get("role").and_then(Value::as_str) == Some("system"))
                .and_then(|message| message.get("content"));
            let first_user = messages
                .iter()
                .find(|message| message.get("role").and_then(Value::as_str) == Some("user"))
                .and_then(|message| message.get("content"))?;
            let mut seed = String::new();
            if let Some(system) = system {
                seed.push_str(&serde_json::to_string(system).unwrap_or_default());
            }
            seed.push_str(&serde_json::to_string(first_user).unwrap_or_default());
            Some(seed)
        });
    match seed {
        Some(seed) if !seed.is_empty() => {
            format!("auto-{:016x}", rheo_effect::fnv1a64(seed.as_bytes()))
        }
        _ => "default".to_string(),
    }
}

fn session_path(host: &Host, id: &str) -> std::path::PathBuf {
    host.cache_dir()
        .join(SESSIONS_DIR)
        .join(format!("session-{id}.json"))
}

fn session_images_path(host: &Host, id: &str) -> std::path::PathBuf {
    host.cache_dir()
        .join(SESSIONS_DIR)
        .join(format!("session-{id}-images.json"))
}

fn conversation_path(host: &Host, id: &str) -> std::path::PathBuf {
    host.cache_dir()
        .join(SESSIONS_DIR)
        .join(format!("session-{id}-conversation.json"))
}

fn load_session_conversation(host: &Host, id: &str) -> ConversationState {
    let path = conversation_path(host, id);
    let Ok(text) = fs::read_to_string(path) else {
        return ConversationState::new(id);
    };
    serde_json::from_str(&text).unwrap_or_else(|_| ConversationState::new(id))
}

fn save_session_conversation(host: &Host, id: &str, state: &ConversationState) {
    let path = conversation_path(host, id);
    if let Some(parent) = path.parent()
        && let Err(error) = fs::create_dir_all(parent)
    {
        eprintln!("conversation state {}: {error}", parent.display());
        return;
    }
    if let Ok(text) = serde_json::to_string(state)
        && let Err(error) = fs::write(&path, text)
    {
        eprintln!("conversation state {}: {error}", path.display());
    }
}

/// The knowledge key the reader will use for this document. A chat document
/// has no roster, so its roster component is 0; the lexicon and reader
/// versions are the shared constants, so the manifest names the sidecar the
/// reader actually writes.
fn knowledge_key(text: &str, lexicon: u64) -> String {
    format!(
        "knowledge-{:016x}-0-l{:016x}-r{}-c{}-k{}",
        rheo_effect::document_hash(text),
        lexicon,
        rheo_effect::READER_VERSION,
        rheo_effect::ENVELOPE_CONTRACT,
        rheo_effect::KNOWLEDGE_VERSION
    )
}

fn load_session_documents(host: &Host, id: &str) -> Vec<Document> {
    let path = session_path(host, id);
    let Ok(metadata) = fs::metadata(&path) else {
        return Vec::new();
    };
    if metadata.len() > (MAX_CHAT_DOCUMENT_BYTES as u64) * 2 {
        return Vec::new();
    }
    let Ok(text) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.to_string();
            let text = item.get("text")?.as_str()?.to_string();
            let mime = match item.get("mime").and_then(Value::as_str) {
                Some("text/markdown") => "text/markdown",
                _ => "text/plain",
            };
            Some(Document {
                uri: format!("upload://{name}"),
                name,
                text,
                mime,
            })
        })
        .collect()
}

fn save_session_documents(host: &Host, id: &str, documents: &[Document], lexicon: u64) {
    let path = session_path(host, id);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let value = Value::Array(
        documents
            .iter()
            .map(|document| {
                json!({
                    "name": document.name,
                    "text": document.text,
                    "mime": document.mime,
                    "knowledge": knowledge_key(&document.text, lexicon),
                })
            })
            .collect(),
    );
    let _ = fs::write(path, value.to_string());
}

fn load_session_images(host: &Host, id: &str) -> Vec<ImageAttachment> {
    load_images_file(&session_images_path(host, id), host.root())
}

fn save_session_images(host: &Host, id: &str, images: &[ImageAttachment]) {
    save_images_file(&session_images_path(host, id), images);
}

/// The attachment bound: count and total extracted text. A turn that exceeds
/// it is refused by name; a stale cache that exceeds it is dropped.
fn document_bounds(documents: &[Document]) -> Result<(), String> {
    let bytes: usize = documents.iter().map(|document| document.text.len()).sum();
    if documents.len() > MAX_CHAT_DOCUMENTS || bytes > MAX_CHAT_DOCUMENT_BYTES {
        return Err(format!(
            "a chat turn carries at most {MAX_CHAT_DOCUMENTS} documents and {} MiB of text",
            MAX_CHAT_DOCUMENT_BYTES / (1024 * 1024)
        ));
    }
    Ok(())
}

fn image_bounds(images: &[ImageAttachment]) -> Result<(), String> {
    let bytes: usize = images
        .iter()
        .filter_map(|image| fs::metadata(&image.path).ok())
        .map(|metadata| metadata.len() as usize)
        .sum();
    if images.len() > MAX_CHAT_IMAGES || bytes > MAX_CHAT_IMAGE_BYTES {
        return Err(format!(
            "a chat turn carries at most {MAX_CHAT_IMAGES} images and {} MiB of image data",
            MAX_CHAT_IMAGE_BYTES / (1024 * 1024)
        ));
    }
    Ok(())
}

struct Server {
    host: Host,
    reader: Option<String>,
    /// A document-profile directory. The CLI owns the profile reader, so the
    /// service runs `rheo ask --profile` and passes its envelope through.
    profile: Option<String>,
    plain: bool,
    reader_lock: Mutex<()>,
    /// The last explicit attachments. A client that drops the file part on a
    /// later turn still asks about the same document; a new attachment
    /// replaces this set.
    last_documents: Mutex<Vec<Document>>,
    /// Operator-configured MCP servers. Discovery is startup-only; a call is
    /// executed server-side and projected `External`.
    mcp: Mutex<Registry>,
    counter: AtomicU64,
}

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
}

enum Reply {
    Json(u16, Value),
    Empty(u16),
    Stream(Vec<String>),
}

impl Server {
    fn handle(&self, mut stream: TcpStream) -> Result<(), String> {
        let started = std::time::Instant::now();
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
        let request = read_request(&mut stream)?;
        // A cache reset is destructive; a service bound beyond loopback must
        // not expose it to the network.
        let local = stream
            .peer_addr()
            .map(|addr| addr.ip().is_loopback())
            .unwrap_or(false);
        if request.path.starts_with("/debug/") && !local {
            return write_reply(
                &mut stream,
                json_error(403, "debug endpoints are loopback-only"),
            );
        }
        let reply = self.route(&request);
        let params = serde_json::from_slice::<Value>(&request.body)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&request.body).into_owned()));
        let (sample, error) = match &reply {
            Reply::Json(status, value) => (
                serde_json::to_string(value).unwrap_or_default(),
                *status >= 400,
            ),
            Reply::Empty(status) => (String::new(), *status >= 400),
            Reply::Stream(chunks) => (chunks.join("\n"), false),
        };
        let surface = if request.path.contains("mcp") {
            "serve-mcp"
        } else {
            "openai"
        };
        rheo_host::trace::log(
            surface,
            &format!("{} {}", request.method, request.path),
            &params,
            &sample,
            error,
            started.elapsed().as_millis(),
        );
        write_reply(&mut stream, reply)
    }

    fn route(&self, request: &Request) -> Reply {
        let path = request.path.as_str();
        match (request.method.as_str(), path) {
            ("OPTIONS", _) => Reply::Empty(204),
            ("GET", "/health") => Reply::Json(
                200,
                json!({
                    "status": "ok",
                    "service": "rheo-llm",
                    "root": self.host.root().display().to_string(),
                }),
            ),
            ("GET", "/v1/models") => Reply::Json(
                200,
                json!({
                    "object": "list",
                    "data": [
                        {
                            "id": "rheo-llm",
                            "object": "model",
                            "created": 0,
                            "owned_by": "rheo",
                        },
                        {
                            "id": "rheo",
                            "object": "model",
                            "created": 0,
                            "owned_by": "rheo",
                        }
                    ],
                }),
            ),
            ("GET", "/") => Reply::Json(
                200,
                json!({
                    "service": "rheo-llm",
                    "openai": "/v1/chat/completions",
                    "mcp": "/mcp",
                }),
            ),
            ("POST", "/v1/chat/completions") => self.chat(request),
            ("POST", "/debug/clear") | ("POST", "/v1/debug/clear") => self.clear(request),
            ("POST", "/mcp") | ("POST", "/v1/mcp") => self.mcp(request),
            _ => json_error(404, "not found"),
        }
    }

    /// Debug cache reset. The document cache is the only conversation state the
    /// service keeps; facts and revision history live in the client's messages.
    fn clear(&self, request: &Request) -> Reply {
        let body: Value = serde_json::from_slice(&request.body).unwrap_or(Value::Null);
        let reader = body.get("reader").and_then(Value::as_bool).unwrap_or(false);
        if let Ok(mut last) = self.last_documents.lock() {
            last.clear();
        }
        let session = session_id(&body);
        let cache = self.host.cache_dir();
        let _ = fs::remove_file(session_path(&self.host, &session));
        let _ = fs::remove_file(session_images_path(&self.host, &session));
        let _ = fs::remove_file(conversation_path(&self.host, &session));
        let _ = rheo_host::privacy::PrivateStore::forget_party(&cache.join("private"), &session);
        let _ = fs::remove_file(cache.join(LAST_DOCUMENTS));
        let _ = fs::remove_file(cache.join(LAST_IMAGES));
        if reader {
            // Do not delete the reader index under an in-flight reader.
            let _guard = self.reader_lock.lock();
            let _ = fs::remove_dir_all(cache.join("reader"));
        }
        Reply::Json(
            200,
            json!({
                "status": "cleared",
                "documents": true,
                "reader": reader,
            }),
        )
    }

    fn chat(&self, request: &Request) -> Reply {
        let chat_t0 = std::time::Instant::now();
        let chat_mark = |stage: &str, t0: &std::time::Instant| {
            if std::env::var_os("RHEO_PROFILE").is_some() {
                eprintln!("profile chat {stage}: {:?}", t0.elapsed());
            }
        };
        let body: Value = match serde_json::from_slice(&request.body) {
            Ok(value) => value,
            Err(error) => return json_error(400, &format!("invalid JSON: {error}")),
        };
        if body.get("n").and_then(Value::as_u64).unwrap_or(1) > 1 {
            return json_error(400, "`n` must be 1");
        }
        let stream = body.get("stream").and_then(Value::as_bool).unwrap_or(false);
        let model = body
            .get("model")
            .and_then(Value::as_str)
            .unwrap_or("rheo-llm")
            .to_string();
        let Some(raw_messages) = body.get("messages").and_then(Value::as_array) else {
            return json_error(400, "`messages` must be an array");
        };
        if raw_messages.is_empty() {
            return json_error(400, "`messages` must not be empty");
        }
        if std::env::var_os("RHEO_SERVE_DEBUG").is_some() {
            for (i, msg) in raw_messages.iter().enumerate() {
                let role = msg.get("role").and_then(Value::as_str).unwrap_or("?");
                let shape = match msg.get("content") {
                    Some(Value::String(s)) => {
                        let head: String = s.chars().take(120).collect();
                        format!("str(len={}, head={head:?})", s.len())
                    }
                    Some(Value::Array(arr)) => {
                        let parts: Vec<String> = arr
                            .iter()
                            .map(|p| {
                                let t = p.get("type").and_then(Value::as_str).unwrap_or("?");
                                let txt = p
                                    .get("text")
                                    .and_then(Value::as_str)
                                    .map(|s| {
                                        let h: String = s.chars().take(80).collect();
                                        format!("len={}, head={h:?}", s.len())
                                    })
                                    .unwrap_or_else(|| "no-text".to_string());
                                format!("{t}({txt})")
                            })
                            .collect();
                        format!("arr[{}]", parts.join(", "))
                    }
                    other => format!("{other:?}"),
                };
                eprintln!("chat msg[{i}] role={role} {shape}");
            }
        }
        chat_mark("parsed", &chat_t0);
        let session = session_id(&body);
        let mut conversation = load_session_conversation(&self.host, &session);
        let mut documents = match self.documents(raw_messages) {
            Ok(documents) => documents,
            Err(error) => return json_error(400, &error),
        };
        let mut images = match self.images(raw_messages) {
            Ok(images) => images,
            Err(error) => return json_error(400, &error),
        };
        // A later turn may omit the attachment. Reuse the session's explicit
        // documents only when this turn names one: an unmentioned upload is not
        // in scope, and the service never invents an attachment for a request
        // that carries none. A new attachment replaces the session set.
        if documents.is_empty() {
            let prompt = last_user_content(raw_messages).unwrap_or_default();
            // A clear command is a barrier: a session document from before it
            // must not be inherited into the cleared chat.
            let cleared = session_start(raw_messages) > 0;
            if cleared {
                let _ = fs::remove_file(session_path(&self.host, &session));
                let _ = fs::remove_file(conversation_path(&self.host, &session));
                conversation = ConversationState::new(&session);
                if session == "default"
                    && let Ok(mut last) = self.last_documents.lock()
                {
                    last.clear();
                }
            } else {
                let saved = if session == "default" {
                    let memory = self
                        .last_documents
                        .lock()
                        .map(|last| last.clone())
                        .unwrap_or_default();
                    if memory.is_empty() {
                        load_session_documents(&self.host, &session)
                    } else {
                        memory
                    }
                } else {
                    load_session_documents(&self.host, &session)
                };
                let followup = matches!(
                    rheo_host::conversation::resolve_followup(
                        (conversation.turns > 0).then_some(&conversation),
                        &prompt,
                        &TurnScope::default(),
                    ),
                    FollowupResolution::Rewritten { .. }
                );
                if !saved.is_empty()
                    && (followup
                        || names_a_document(&prompt, &saved)
                        || (saved.len() == 1
                            && rheo_read::discourse::is_shaped(&prompt)
                            && self
                                .discourse_answer(&prompt, &saved)
                                .is_some_and(|answer| {
                                    answer.kind != rheo_read::discourse::AnswerKind::Refusal
                                }))
                        || (saved.len() == 1 && code_function_named(&prompt, &saved[0])))
                {
                    // A single session source is inherited for a discourse
                    // follow-up only when the graph actually answers from it;
                    // a stale upload is never pulled into an unrelated turn.
                    documents = saved;
                }
            }
        } else {
            let lexicon = find_lexicons()
                .map(|(dir, _)| rheo_effect::lexicon_digest(std::path::Path::new(&dir)))
                .unwrap_or(0);
            save_session_documents(&self.host, &session, &documents, lexicon);
            if session == "default" {
                if let Ok(mut last) = self.last_documents.lock() {
                    *last = documents.clone();
                }
                save_last_documents(&self.host, &documents);
            }
        }
        // Images use the same session lifetime as documents: an explicit
        // attachment replaces the saved set, a clear command is a barrier,
        // and a follow-up inherits the saved image only when it asks about
        // the image/attachment or follows an advisory image answer.
        if images.is_empty() {
            let prompt = last_user_content(raw_messages).unwrap_or_default();
            let cleared = session_start(raw_messages) > 0;
            if cleared {
                let _ = fs::remove_file(session_images_path(&self.host, &session));
                if session == "default" {
                    let _ = fs::remove_file(self.host.cache_dir().join(LAST_IMAGES));
                }
            } else {
                let saved = if session == "default" {
                    let last = load_last_images(&self.host);
                    if last.is_empty() {
                        load_session_images(&self.host, &session)
                    } else {
                        last
                    }
                } else {
                    load_session_images(&self.host, &session)
                };
                if !saved.is_empty()
                    && (names_an_image(&prompt, &saved) || follows_image_turn(raw_messages))
                {
                    images = saved;
                }
            }
        } else {
            save_session_images(&self.host, &session, &images);
            if session == "default" {
                save_last_images(&self.host, &images);
            }
        }
        chat_mark("documents", &chat_t0);
        let turn_attached = turn_has_attachment(raw_messages);
        let (mut messages, soft, assertions, seed, fact_only) = apply_soft_facts(raw_messages);
        let mut catalog =
            match tooling::catalog::Catalog::parse(body.get("tools"), &tooling::NATIVE) {
                Ok(catalog) => catalog,
                Err(reason) => return json_error(400, &reason),
            };
        // Discovered MCP rows are service-owned; they join the request catalog
        // by their exact `server__tool` name.
        let discovered = match self.mcp.lock() {
            Ok(registry) => registry.catalog().clone(),
            Err(_) => return json_error(500, "mcp: registry lock poisoned"),
        };
        if let Err(reason) = catalog.extend(&discovered) {
            return json_error(400, &reason);
        }
        let tools = catalog.names();
        if std::env::var_os("RHEO_SERVE_DEBUG").is_some() {
            eprintln!("chat tools: {tools:?}");
        }
        if std::env::var_os("RHEO_SERVE_DEBUG").is_some() {
            eprintln!(
                "chat documents: {:?}",
                documents
                    .iter()
                    .map(|document| (document.name.as_str(), document.text.len()))
                    .collect::<Vec<_>>()
            );
        }
        let tool_choice = body.get("tool_choice").cloned().unwrap_or(json!("auto"));
        let raw_user = last_user_content(&messages).unwrap_or_default();
        let wanted_json = rheo_host::reflect::wants_json(&raw_user);
        // The directive is syntax, not content: strip it before routing, the
        // same way the CLI plugin host does, while keeping the JSON reply mode.
        let mut user = rheo_host::reflect::strip_json_directive(&raw_user)
            .trim()
            .to_string();
        let format_json = body
            .get("response_format")
            .and_then(|format| format.get("type"))
            .and_then(Value::as_str)
            == Some("json_object");
        let json_answer = wanted_json || format_json;
        let structured_prompt =
            serde_json::from_str::<Value>(raw_user.trim()).is_ok_and(|value| value.is_object());
        let state_scope = TurnScope::from_documents(
            documents
                .iter()
                .map(|document| (document.name.as_str(), document.text.as_str())),
            self.reader.as_deref(),
        );
        let mut followup_resolved = false;
        let mut conversation_clarify: Option<String> = None;
        match rheo_host::conversation::resolve_followup(
            (conversation.turns > 0).then_some(&conversation),
            &user,
            &state_scope,
        ) {
            FollowupResolution::Independent => {}
            FollowupResolution::Rewritten { question, .. } => {
                if let Some(index) = messages.iter().rposition(|message| {
                    message.get("role").and_then(Value::as_str) == Some("user")
                }) {
                    messages[index]["content"] = json!(question);
                }
                user = question;
                followup_resolved = true;
            }
            FollowupResolution::Clarify { reason } => {
                conversation_clarify = Some(reason);
            }
        }
        if std::env::var_os("RHEO_SERVE_DEBUG").is_some() {
            eprintln!(
                "chat response_format={:?} wants_json={wanted_json} json_answer={json_answer} user={:?}",
                body.get("response_format"),
                user.chars().take(160).collect::<String>()
            );
        }
        let messages = messages.as_slice();
        // S12.3: a clarification answer converts the pending disconnect
        // before the bare soft-fact recording would swallow the turn.
        let continuation = if documents.is_empty() {
            Self::clarification_continuation(raw_messages)
                .and_then(|combined| self.inquiry_answer(&combined))
        } else {
            None
        };
        // Speech-attribution premises are stripped as soft facts before
        // `intent` sees the turn; the inquiry delegation needs the original
        // prompt (premise sentence included), so recognise it here on the
        // raw last user turn.
        let attribution_intent = if documents.is_empty() {
            last_user_content(raw_messages)
                .filter(|original| {
                    rheo_reason::inquiry::parse_attribution_question(original).is_some()
                })
                .and_then(|original| self.inquiry_answer(&original))
        } else {
            None
        };
        let mut intent = if let Some(reason) = &conversation_clarify {
            if json_answer {
                Intent::Direct(json!({
                    "status": "clarify",
                    "reason_code": "followup_unresolved",
                    "clarify": reason,
                    "reason": reason,
                    "next": ["ask a self-contained question or name the subject explicitly"],
                }))
            } else {
                Intent::Final(format!("clarify: {reason}"))
            }
        } else if let Some(intent) = continuation {
            intent
        } else if let Some(intent) = attribution_intent {
            intent
        } else if fact_only {
            let recorded = soft
                .iter()
                .map(ToString::to_string)
                .chain(assertions.iter().map(ToString::to_string))
                .chain(seed.iter().map(ToString::to_string))
                .collect::<Vec<_>>()
                .join(", ");
            Intent::Final(format!("soft fact recorded: {recorded}"))
        } else {
            match self.intent(
                messages,
                &tools,
                &catalog,
                &tool_choice,
                &documents,
                &images,
                json_answer,
                turn_attached || followup_resolved,
            ) {
                Ok(intent) => intent,
                Err(error) => return json_error(400, &error),
            }
        };
        if conversation_clarify.is_none()
            && !fact_only
            && let Some(matched) = rheo_host::soft::match_question(&user, &assertions)
        {
            // A soft fact is conversation memory: `Declared`, with the turn
            // that carries the assertion. It is never `Observed`.
            let fact = matched.assertion;
            let turn = fact.turn;
            // No attachment and no configured reader: the automatic global
            // library is the scope. Its text is checked for the conflict and
            // its path is one `--scope-text` entry in the one pack.
            let library = if documents.is_empty() && self.reader.is_none() {
                self.library_scope(&user)
            } else {
                None
            };
            let mut scope_documents = documents.clone();
            if let Some(scope) = &library
                && let Ok(text) = std::fs::read_to_string(&scope.path)
            {
                let name = scope
                    .path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("library")
                    .to_string();
                scope_documents.push(Document {
                    uri: format!("library://{name}"),
                    name,
                    text,
                    mime: "text/plain",
                });
            }
            let observed = scope_documents.iter().find_map(|document| {
                rheo_host::soft::conflict(&document.text, fact).map(|conflict| (document, conflict))
            });
            if let Some((document, conflict)) = observed {
                // A source denial contradicts a positive declaration; a source
                // statement contradicts a negative one. Equal polarity is a
                // known fact, not a contradiction.
                if conflict.negated != (fact.polarity == "negative") {
                    // The reader's pack proves the contradiction; the local
                    // sentence pair is the named fallback when no reader is
                    // available. The receipt keeps both citations.
                    let receipt = self
                        .reader_pack(
                            &documents,
                            library.as_ref().map(|scope| scope.path.as_path()),
                            fact,
                        )
                        .and_then(|report| report.receipt)
                        .map(|receipt| format!("{receipt}\n(document {})", document.name))
                        .unwrap_or_else(|| {
                            format!(
                                "declared: {} (session turn {turn})\nobserved: \"{}\" (document {})\ncontradiction: declared vs observed",
                                fact.sentence, conflict.sentence, document.name
                            )
                        });
                    intent = if json_answer {
                        Intent::Direct(json!({
                            "status": "answer",
                            "tier": "Declared",
                            "turn": turn,
                            "soft_fact": fact.sentence,
                            "observed": {
                                "document": document.name,
                                "sentence": conflict.sentence,
                            },
                            "verdict": "contradiction",
                            "receipt": receipt,
                            "question": user,
                            "rows": [],
                        }))
                    } else {
                        Intent::Final(receipt)
                    };
                }
                // A positive match is the document's own answer; fall through.
            } else {
                let outcome =
                    rheo_host::turn::soft_declared_outcome(fact, matched.agrees, turn, &user);
                intent = if json_answer {
                    Intent::Direct(outcome.json)
                } else {
                    Intent::Final(outcome.render(false))
                };
            }
        }
        let plain = body
            .get("plain")
            .and_then(Value::as_bool)
            .unwrap_or(self.plain);
        chat_mark("intent_done", &chat_t0);
        let reflect = !plain && !json_answer;
        let has_documents = !documents.is_empty();
        let observation = observe_intent(&intent);
        let completion = match intent {
            // Constructed prose: rheo's own wording, so the writing book may
            // check it. An observed answer (a retrieved story, a reader
            // passage) is evidence and passes through untouched.
            Intent::Final(content) => {
                let content = reflect_answer(&content, reflect);
                Completion::text(with_document_gap_hint(content, has_documents))
            }
            Intent::Observed(content) => {
                Completion::text(with_document_gap_hint(content, has_documents))
            }
            Intent::ToolCall { name, arguments } => {
                Completion::tool_call(self.new_call_id(), name, arguments)
            }
            Intent::Direct(mut value) => {
                let unknown = value.get("status").and_then(Value::as_str) == Some("unknown")
                    || value
                        .get("answer")
                        .and_then(Value::as_str)
                        .is_some_and(is_unknown_answer)
                    || value.as_str().is_some_and(is_unknown_answer);
                if unknown {
                    if let Some(object) = value.as_object_mut() {
                        object
                            .entry("next".to_string())
                            .or_insert_with(|| json!([DOCUMENT_GAP_HINT]));
                        if let Some(Value::String(text)) = object.get_mut("answer") {
                            let answer = std::mem::take(text);
                            *text = with_document_gap_hint(answer, has_documents);
                        }
                    } else if let Some(text) = value.as_str() {
                        value =
                            Value::String(with_document_gap_hint(text.to_string(), has_documents));
                    }
                }
                let text = if json_answer || structured_prompt {
                    match &value {
                        Value::String(text) => text.clone(),
                        other => serde_json::to_string(other).unwrap_or_else(|_| "{}".to_string()),
                    }
                } else {
                    rheo_host::turn::direct_value_text(&value)
                };
                let text = if matches!(value, Value::String(_)) {
                    reflect_answer(&text, reflect)
                } else {
                    text
                };
                let text = if json_answer || structured_prompt {
                    text
                } else {
                    with_document_gap_hint(text, has_documents)
                };
                Completion::text(text)
            }
            Intent::Refuse(message) => {
                let content = reflect_answer(&message, reflect);
                Completion::text(with_document_gap_hint(content, has_documents))
            }
        };
        if conversation_clarify.is_none() && !session_command(&user) {
            conversation.record(&user, observation, state_scope);
            save_session_conversation(&self.host, &session, &conversation);
            if let Ok(store) = rheo_host::privacy::PrivateStore::open_at(
                &self.host.cache_dir().join("private"),
                &session,
            ) {
                let _ = store.record(rheo_host::privacy::PrivateEpisode {
                    id: String::new(),
                    party: session.clone(),
                    session: session.clone(),
                    act: "answer".to_string(),
                    raw_facts: Vec::new(),
                    claims: Vec::new(),
                    prompts: vec![user.clone()],
                    paths: Vec::new(),
                    symbols: Vec::new(),
                    quotes: Vec::new(),
                    proofs: Vec::new(),
                    outcome: "unknown".to_string(),
                    structure: json!({"act": "answer"}),
                });
            }
            let normalized = rheo_host::holon_router::NormalizedPrompt::parse(&user);
            let mut active_forms = vec!["act:answer".to_string()];
            if let Some(shape) = &normalized.requested_shape {
                active_forms.push(format!("shape:{shape}"));
            }
            if rheo_host::holon_router::mechanism_subject(&normalized.canonical).is_some() {
                active_forms.push("question:mechanism".to_string());
            }
            let demand = if normalized.explicit_writing {
                "surface:writing"
            } else if rheo_host::holon_router::mechanism_subject(&normalized.canonical).is_some() {
                "surface:library:mechanism"
            } else if !documents.is_empty() {
                "surface:document"
            } else {
                "surface:library"
            };
            let episode = rheo_host::privacy::EpisodeRecord::new(
                "answer",
                &session,
                demand,
                active_forms,
                "verified",
                "",
                "service",
                chat_t0.elapsed().as_millis(),
            );
            let _ = rheo_host::privacy::emit_episode(Some(self.host.root()), &episode);
            let count = self.counter.fetch_add(1, Ordering::Relaxed) + 1;
            if count.is_multiple_of(16)
                && let Some(model_dir) = rheo_host::privacy::model_dir_for(Some(self.host.root()))
            {
                std::thread::spawn(move || {
                    let _ = rheo_host::privacy::promote_bounded(&model_dir, 100);
                });
            }
        }
        let model_snapshot = cached_model_snapshot(self.host.root());
        let completion = if json_answer {
            let mut completion = completion.into_json();
            if let Some(digest) = model_snapshot.as_deref() {
                completion.pin_model_snapshot(digest);
            }
            completion
        } else {
            completion
        };
        if stream {
            Reply::Stream(completion.sse(&model, now(), model_snapshot.as_deref()))
        } else {
            let mut value = completion.json(&model, now());
            if let Some(digest) = &model_snapshot
                && let Some(object) = value.as_object_mut()
            {
                object.insert("model_snapshot".to_string(), json!(digest));
            }
            rheo_host::guidance::attach(&mut value, Some(&user));
            attach_serve_self_heal(self.host.root(), &session, &mut value);
            if let Some(content) = value
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
                .map(str::to_string)
                && let Ok(mut nested) = serde_json::from_str::<Value>(&content)
                && nested.is_object()
            {
                rheo_host::guidance::attach(&mut nested, Some(&user));
                attach_serve_self_heal(self.host.root(), &session, &mut nested);
                if let Some(slot) = value.pointer_mut("/choices/0/message/content") {
                    *slot = json!(serde_json::to_string(&nested).unwrap_or(content));
                }
            }
            Reply::Json(200, value)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn intent(
        &self,
        messages: &[Value],
        tools: &[String],
        catalog: &tooling::catalog::Catalog,
        tool_choice: &Value,
        documents: &[Document],
        images: &[ImageAttachment],
        json: bool,
        turn_attached: bool,
    ) -> Result<Intent, String> {
        let intent_t0 = std::time::Instant::now();
        let profile_mark = |stage: &str, t0: &std::time::Instant| {
            if std::env::var_os("RHEO_PROFILE").is_some() {
                eprintln!("profile intent {stage}: {:?}", t0.elapsed());
            }
        };
        let raw_prompt = last_user_content(messages).unwrap_or_default();
        let prompt = rheo_host::reflect::strip_json_directive(&raw_prompt)
            .trim()
            .to_string();
        // Historical attachments stay in the conversation for follow-ups that
        // refer to them, but an unrelated question is answered on its own
        // terms rather than forced through a resource-report dead end.
        let mut documents: &[Document] =
            if self.reader.is_some() || documents_in_scope(&prompt, turn_attached, documents) {
                documents
            } else {
                &[]
            };
        if let Some(intent) = truth_query_intent(&prompt, documents, json) {
            return Ok(intent);
        }
        // Self-contained deductive/ordering/riddle prompts must not fall
        // through to the multi-book library search.
        if documents.is_empty()
            && rheo_reason::logic_question::parse_logic_question(&prompt).is_some()
            && let Some(intent) = self.inquiry_answer(&prompt)
        {
            return Ok(intent);
        }
        // A consistency question, multi-document diff, or attribution-tier
        // conflict check over attached prose documents is answered directly
        // before compaction/library fallbacks.
        if !documents.is_empty()
            && self.reader.is_none()
            && !is_code_document(&documents[0])
            && (rheo_read::query::is_consistency_question(&prompt)
                || (documents.len() >= 2 && is_document_diff_question(&prompt)))
            && let Some(intent) = self.attached_prose_answer(&prompt, documents, json)
        {
            return Ok(intent);
        }
        if documents.len() == 1
            && self.reader.is_none()
            && !is_code_document(&documents[0])
            && let Some(intent) = attribution_tier_answer(&prompt, &documents[0], json)
        {
            return Ok(intent);
        }
        // A tool result answers the turn that requested it. A newer user
        // message is a new turn, so an old tool result is not its answer.
        let last_tool = messages
            .iter()
            .rposition(|message| message.get("role").and_then(Value::as_str) == Some("tool"));
        let last_user = messages
            .iter()
            .rposition(|message| message.get("role").and_then(Value::as_str) == Some("user"));
        if last_tool.is_some_and(|tool| last_user.is_none_or(|user| tool > user))
            && let Some(content) = last_tool_content(messages)
        {
            // A bounded lookup chain: the prompt's plan names the next step, so
            // a fetch result is followed by a search call, and only then does
            // the terminal result become the answer.
            if let Some((name, _)) = last_tool_call(messages)
                && let Some(intent) = self.next_lookup_step(messages, catalog, &name)?
            {
                return Ok(intent);
            }
            // A read result becomes the reasoner's program: the document's
            // fenced `rhl` block answers the slot, and an unknown slot is the
            // search premise.
            if let Some((name, _)) = last_tool_call(messages)
                && let Some((_path, query, research)) = read_chain_request(&prompt)
                && read_tool(catalog).as_deref() == Some(name.as_str())
                && let Some(program) = rhl_program(&prompt, &content)
            {
                let draft = json!({"program": program, "query": query}).to_string();
                if let Some(Ok(value)) = self.direct_query(&draft, None, documents) {
                    if value.get("status").and_then(Value::as_str) == Some("unknown")
                        && let Some(research) = research
                        && let Some(name) = research_tool(catalog)
                    {
                        return Ok(Intent::ToolCall {
                            name,
                            arguments: json!({"query": research}),
                        });
                    }
                    return Ok(Intent::Direct(value));
                }
                return Ok(Intent::Refuse(
                    "read: no reasoner answer for the document".to_string(),
                ));
            }
            if let Some((name, arguments)) = last_tool_call(messages) {
                let external = catalog
                    .get(&name)
                    .map(|spec| spec.external())
                    .unwrap_or(name == "webfetch");
                if external {
                    return Ok(external_result(&name, &arguments, &content));
                }
            }
            if last_tool_call_name(messages)
                .as_deref()
                .is_some_and(is_ask_user_tool_name)
                && let Some(user_prompt) = last_user_content(messages)
                && let Some(outcome) = self.simplify_for_chat(
                    rheo_host::reflect::strip_json_directive(&user_prompt).trim(),
                    system_program(messages).as_deref(),
                    documents,
                )
            {
                let outcome = outcome?;
                return Ok(Intent::Observed(apply_save_choice(outcome, &content)?));
            }
            return Ok(Intent::Observed(content));
        }
        if !images.is_empty() && !session_command(&prompt) {
            return Ok(self.image_intent(&prompt, images, json));
        }
        if let Some(slots) = rheo_tool::plan::request_slots(&prompt) {
            // An empty lookup is a question, not a refusal.
            if let Some(rheo_tool::plan::Shape::Clarify { missing }) =
                rheo_tool::plan::shape(&prompt)
            {
                let envelope: Value =
                    serde_json::from_str(&rheo_tool::plan::clarify_envelope(missing))
                        .unwrap_or(Value::Null);
                return Ok(Intent::Direct(envelope));
            }
            return Ok(self.plan_intent(catalog, &slots));
        }
        // A prose span transform: the certificate is the oracle, the file is
        // written only after the postcondition verifies, and a code path or a
        // binary file refuses before any edit. A recognized-but-refused shape
        // (a code path) must not fall through to the blind `sed` plan.
        match rheo_code::transform::intent::parse(&prompt) {
            Ok(request) => return Ok(self.apply_transform(&request)),
            Err(refusal) if refusal.code != "intent_shape" => {
                return Ok(Intent::Refuse(refusal.to_string()));
            }
            Err(_) => {}
        }
        if let Some((name, arguments)) = explicit_tool_call(&prompt) {
            if tool_base(&name) == TOOL_WRITE {
                if !catalog.contains(&name) {
                    return Ok(Intent::Refuse(format!(
                        "tool_undeclared: `{name}` is not declared"
                    )));
                }
                return match self.write_tool(&arguments) {
                    Ok(value) if json => Ok(Intent::Direct(value)),
                    Ok(value) => Ok(Intent::Observed(
                        rheo_host::write_report::render_value_text(&value),
                    )),
                    Err((_, reason)) => Ok(Intent::Refuse(reason)),
                };
            }
            match self.declared_tool_call(
                catalog,
                &name,
                arguments,
                web_fetch_count(catalog, messages),
            ) {
                Ok(Some(intent)) => return Ok(intent),
                Ok(None) => {}
                Err(error) => return Err(error),
            }
        }
        let mut user = prompt.clone();
        if session_command(&user) {
            return Ok(Intent::Final(
                "cleared: this chat's documents, soft facts, and revision history before this message are ignored."
                    .to_string(),
            ));
        }
        // The project inventory is the CLI's read-only `report`; the service
        // delegates it under the root so the cut ledger is testable here too.
        if documents.is_empty()
            && let Some(intent) = self.report_answer(&user, json)
        {
            return Ok(intent);
        }
        // A referential follow-up resolves against the client's own history:
        // the previous construction request plus each intervening revision.
        if let Some(index) = messages
            .iter()
            .rposition(|message| message.get("role").and_then(Value::as_str) == Some("user"))
            && let Some(previous) = prior_construction(&messages[..index])
        {
            if let Some(rewritten) = rheo_build::apply_followup(&previous, &user) {
                user = rewritten;
            } else if revise_verb(&user) && !rheo_build::recognizes(&user) {
                return Ok(Intent::Refuse(format!(
                    "construction: `{}` revises the previous artifact but no declared feature rule applies; name the file/function (`update function ...`) or use the code adapter",
                    user.trim()
                )));
            }
        }
        if let Some(intent) = self.spec_answer(&user) {
            return Ok(intent);
        }
        // A `check <path>:<fn>` prompt is the verifier surface agents gate
        // writes on: delegate to the CLI's own check (round-trip exact plus
        // the labelled contract verdict) so every surface answers alike.
        if documents.is_empty()
            && let Some(intent) = self.check_answer(&user)
        {
            return Ok(intent);
        }
        // The same check over an attached code document: the CLI's checker
        // runs in the upload's scratch crate, and the citation is rewritten to
        // the attachment's own name.
        if !documents.is_empty()
            && self.reader.is_none()
            && let Some(intent) = self.attached_check_answer(&user, documents, json)
        {
            return Ok(intent);
        }
        // A codegen request is the CLI's own synthesis: read-only unless the
        // prompt says `overwrite`/`--yes`; the applied envelope carries the
        // behavior oracle (the crate suite).
        if documents.is_empty()
            && let Some(intent) = self.codegen_answer(&user, json)
        {
            return Ok(intent);
        }
        // A task-outline or distill prompt routes straight into the undivided
        // holon core so OpenAI-compatible clients share CLI/MCP behavior.
        if let Some(intent) = self.holon_task_or_distill_answer(&user, json) {
            return Ok(intent);
        }
        // A writing request is planned from attested model/library findings
        // on every surface; it owns the turn even when a reference attachment
        // is present, and renders plain text unless JSON mode was requested.
        if let Some(intent) = self.writing_answer(&mut user, documents, json) {
            return Ok(intent);
        }
        // A discourse question over a prose attachment is answered here, before
        // the request seam: the attachment names the source, not the question.
        if !documents.is_empty()
            && !is_code_document(&documents[0])
            && self.reader.is_none()
            && !rheo_build::code_request(&user)
        {
            let question = question_without_document(&user, documents);
            if rheo_read::discourse::is_shaped(&question)
                && let Some(answer) = self.discourse_answer(&question, documents)
                && answer.kind != rheo_read::discourse::AnswerKind::Refusal
            {
                if json {
                    return Ok(Intent::Direct(json!({
                        "status": "supported",
                        "kind": answer.kind.name(),
                        "answer": answer.text,
                        "cites": answer.cites.iter().map(ToString::to_string).collect::<Vec<_>>(),
                    })));
                }
                return Ok(Intent::Observed(answer.render()));
            }
        }
        // The same request seam as the CLI: `@path` is a target, the question
        // is the prompt without it, and a missing path is a named refusal.
        let request = match shared_request(&user) {
            Ok(request) => request,
            Err(missing) => return Ok(Intent::Refuse(missing.to_string())),
        };
        let target = request.targets.iter().find_map(|target| match target {
            rheo_effect::Target::File(path)
            | rheo_effect::Target::Document(path)
            | rheo_effect::Target::Function { file: path, .. } => Some(path.clone()),
            rheo_effect::Target::Dir(_) => None,
        });
        let question = request.question.as_str();
        // An update request is a proposal: read the named file under the root,
        // synthesize the replacement, and return the function with its derived
        // test. The service does not write; the client applies the splice.
        // An explicit `overwrite`/`--yes` is the write: the CLI applies it and
        // the crate suite is the oracle (a failing suite restores the source).
        if let Some(rest) = user.trim_start().strip_prefix("update function ") {
            if wants_write(&user) {
                let prompt = strip_write_suffix(&user);
                return Ok(match self.run_cli_ask(&prompt, true) {
                    Ok(value) => Intent::Observed(
                        value
                            .get("output")
                            .and_then(Value::as_str)
                            .unwrap_or("applied")
                            .to_string(),
                    ),
                    Err((_, reason)) => Intent::Refuse(reason),
                });
            }
            let (name, rest) = rest
                .split_once(" in ")
                .ok_or("update: an update needs `in <file>`")?;
            let (file, _) = rest
                .split_once(" to ")
                .ok_or("update: an update needs `to <mechanism>`")?;
            let root = self.host.root();
            let path = root.join(file.trim());
            if !path.starts_with(root) {
                return Ok(Intent::Refuse(
                    "update: the file is outside the workspace".to_string(),
                ));
            }
            let source = std::fs::read_to_string(&path)
                .map_err(|error| format!("update: {}: {error}", path.display()))?;
            match rheo_rust::update_request(&user, &source) {
                Ok(update) => {
                    let (start, end) = update.range;
                    let mut answer = format!(
                        "update `{}` in `{}` (bytes {start}..{end})\n\n```rust\n{}\n```\n",
                        name.trim(),
                        file.trim(),
                        update.source
                    );
                    if !update.test.is_empty() {
                        answer.push_str(&format!(
                            "\nThe derived test (splice with the function; the old test is superseded):\n\n```rust\n{}\n```\n",
                            update.test
                        ));
                    }
                    answer.push_str(
                        "\nThe file is unchanged; apply the splice with the client/LSP.\n",
                    );
                    return Ok(Intent::Observed(answer));
                }
                Err(reason) => return Ok(Intent::Refuse(format!("update: {reason}"))),
            }
        }
        let system_program = system_program(messages);
        let allow_tools = !matches!(tool_choice.as_str(), Some("none"));
        // A read request names the document the reasoner needs; the client's
        // `read` tool fetches it before the slot is answered.
        if allow_tools
            && let Some((path, _, _)) = read_chain_request(&user)
            && last_tool_call_name(messages).as_deref() != read_tool(catalog).as_deref()
            && let Some(name) = read_tool(catalog)
        {
            return Ok(Intent::ToolCall {
                name,
                arguments: json!({"filePath": path}),
            });
        }
        // A resource lookup over the harness's own tools: the planner picks
        // the most important lookup (a declared `webfetch`, else `websearch`).
        // It proposes one tool call at a time; a capability miss falls through.
        if allow_tools
            && let Some(slots) = lookup_slots(&prompt)
            && let Ok(selection) =
                rheo_tool::plan::plan(catalog, &slots, rheo_tool::MAX_LOOKUPS_PER_REQUEST)
            && let Some(step) = selection.steps.first()
            && let Some(intent) = self.declared_tool_call(
                catalog,
                &step.call.name,
                step.call.arguments.clone(),
                web_fetch_count(catalog, messages),
            )?
        {
            return Ok(intent);
        }
        if allow_tools
            && let Some(query) = research_text(&user)
            && let Some(name) = research_tool(catalog)
        {
            return Ok(Intent::ToolCall {
                arguments: research_arguments(&name, &query),
                name,
            });
        }
        let forced = match tool_choice {
            Value::String(value) if value == "required" => Some("required".to_string()),
            Value::String(_) => None,
            Value::Object(object) => object
                .get("function")
                .and_then(|function| function.get("name"))
                .and_then(Value::as_str)
                .map(str::to_string),
            _ => None,
        };
        if let Some(name) = forced.as_deref().filter(|name| *name != "required")
            && !tools.iter().any(|tool| tool == name)
        {
            return Err(format!("tool_choice names unknown tool `{name}`"));
        }
        // If the request explicitly asks for research, run the exact query first.
        // Research is only offered when the query is unknown.
        if allow_tools
            && let Some(query) = research_request(&user)
            && let Some(name) = research_tool(catalog)
            && let Some(Ok(value)) = self.direct_query(&user, system_program.as_deref(), documents)
            && value.get("status").and_then(Value::as_str) == Some("unknown")
        {
            return Ok(Intent::ToolCall {
                arguments: research_arguments(&name, &query),
                name,
            });
        }
        if allow_tools
            && let Some((base, arguments)) = self.detect_tool(&user, system_program.as_deref())
            && let Some(name) = catalog.native_alias(base)
        {
            return Ok(Intent::ToolCall {
                name: name.to_string(),
                arguments,
            });
        }
        if forced.as_deref() == Some("required") {
            if let (Some(program), Some(query)) = (system_program.as_deref(), atom_text(&user))
                && let Some(name) = catalog.native_alias(TOOL_QUERY)
            {
                return Ok(Intent::ToolCall {
                    name: name.to_string(),
                    arguments: json!({"program": program, "query": query}),
                });
            }
            return Ok(Intent::Refuse(
                "no tool call could be derived; send {\"program\":\"...\",\"query\":\"...\"} or a tool name".to_string(),
            ));
        }
        // The code-reader verbs own an attached code document before the
        // compaction verbs and before workspace-path pragmatic lookup: an
        // attached `lib.rs` must not fail with `lib.rs is not a file`.
        if !documents.is_empty()
            && self.reader.is_none()
            && let Some(answer) = self.attached_code_answer(&user, documents, json)
        {
            return answer;
        }
        // An implicit-library how-to is the CLI's cited multi-book evidence
        // answer (concept/implementation aspects with named gaps), never the
        // action planner's code-example refusal. Delegate the whole surface
        // to `rheo ask` so both adapters keep one routing law.
        if documents.is_empty()
            && target.is_none()
            && let Some(intent) = self.library_howto_answer(&user)
        {
            return Ok(intent);
        }
        // A deterministic pragmatic turn is answered exactly as the CLI
        // answers it: calculation, unit conversion, and a code-file audit.
        // Everything else still falls to the exact-only boundary below.
        profile_mark("pragmatic", &intent_t0);
        if let Some(outcome) = self.pragmatic(&user) {
            return Ok(match outcome {
                Ok(text) => Intent::Observed(text),
                Err(reason) => Intent::Refuse(reason),
            });
        }
        // A feasibility/trade-off prompt is a constraint notebook, not a
        // document question: it compiles to the same exact LP and explains the
        // plan, the slack, or the conflict.
        if let Some(answer) = plugin_lp::notebook::try_answer(&user) {
            return Ok(Intent::Final(answer.render_text()));
        }
        // A generation request in a form's clothing ("write a poem in the
        // style of Rumi") is not retrieval; rheo refuses rather than pretend a
        // quoted instance is an imitation.
        if rheo_host::form::is_generation(&user) {
            return Ok(Intent::Refuse(
                "refused: rheo retrieves an attested form; it does not write in a \
                 source's style. Ask for a form the source holds."
                    .to_string(),
            ));
        }
        // A sentence-improvement request is a prose construction: apply the
        // writing book's attested rules, never a model rewrite. An unattested
        // flaw is left untouched — and reported as such, not sent to the reader.
        if rheo_host::improve::recognizes(&user)
            && let Some(sentence) = rheo_host::improve::sentence_of(&user)
        {
            return Ok(Intent::Final(
                rheo_host::improve::improve(&sentence).to_string(),
            ));
        }
        profile_mark("simplify", &intent_t0);
        if let Some(outcome) = self.simplify_for_chat(&user, system_program.as_deref(), documents) {
            let outcome = outcome?;
            if let Some(saved_text) = outcome.try_explicit_save(&user)? {
                return Ok(Intent::Observed(saved_text));
            }
            if let Some(orig_path) = outcome.orig_path.as_ref()
                && allow_tools
                && outcome.sound
                && !outcome.compacted.is_empty()
                && let Some(ask_tool) = ask_user_tool(tools)
            {
                return Ok(Intent::ToolCall {
                    name: ask_tool.to_string(),
                    arguments: ask_user_save_arguments(orig_path),
                });
            }
            return Ok(Intent::Observed(outcome.format_with_save_options()));
        }
        // A layout region is a document view, not the prose reader: it works
        // for an attached PDF even without `--reader`.
        if looks_like_question(&user) {
            for document in documents {
                if let Some(view) = self.region_answer(document, &user) {
                    return Ok(Intent::Observed(view));
                }
            }
        }
        // A shaped question over a historical attachment that the attachment
        // could not answer falls through to the configured library scope.
        if !documents.is_empty()
            && self.reader.is_none()
            && !turn_attached
            && !names_a_document(&user, documents)
        {
            documents = &[];
        }
        if let Some(path) = strip_prefix(user.trim(), &["read ", "show ", "cat "])
            && looks_like_read_target(self.host.root(), &path)
        {
            let path = path.trim();
            return match rheo_host::insight::read_report(
                self.host.root(),
                path,
                &ReadOptions::default(),
            ) {
                Ok(report) => {
                    let text = rheo_host::insight::render_read(&report);
                    Ok(if json {
                        Intent::Direct(json!({
                            "status": "ok",
                            "kind": "read",
                            "answer": text,
                            "report": report,
                        }))
                    } else {
                        Intent::Observed(text)
                    })
                }
                Err(error) => Ok(Intent::Refuse(error)),
            };
        }
        profile_mark("direct_query", &intent_t0);
        if let Some(value) = self.direct_query(&user, system_program.as_deref(), documents) {
            let value = value?;
            if value.get("status").and_then(Value::as_str) == Some("unknown")
                && let Some(query) = research_request(&user)
                && let Some(name) = research_tool(catalog)
            {
                return Ok(Intent::ToolCall {
                    arguments: research_arguments(&name, &query),
                    name,
                });
            }
            return Ok(Intent::Direct(self.with_documents(value, documents)));
        }
        // A term comparison asks for two subjects' attested content. If the
        // conversation has an attached document that does not attest both
        // sides, fall back to the configured/global catalog scope rather than
        // letting the attachment suppress the library answer.
        if target.is_none()
            && routes_as_term_comparison(question)
            && let Some(intent) = self.term_comparison_answer(question, documents, json)
        {
            return Ok(intent);
        }
        // A content question over an attached prose document uses the same
        // prose reader as the CLI; the upload is a real scope, not a
        // resource-only dead end. A meta-question that names the document
        // itself ("What is in facts.md?") still reports the resource.
        if !documents.is_empty() && self.reader.is_none() && !rheo_build::code_request(&user) {
            let two_doc_diff = documents.len() >= 2 && is_document_diff_question(&user);
            if (!names_a_document(&user, documents) || two_doc_diff)
                && let Some(intent) = self.attached_prose_answer(&user, documents, json)
            {
                return Ok(intent);
            }
            if json {
                return Ok(Intent::Direct(self.document_report(documents)));
            }
            return Ok(Intent::Observed(rheo_host::turn::document_report_text(
                documents,
            )));
        }
        if let Some(query) = research_request(&user)
            && let Some(name) = research_tool(catalog)
        {
            return Ok(Intent::ToolCall {
                arguments: research_arguments(&name, &query),
                name,
            });
        }
        if allow_tools
            && let Some((base, arguments)) = self.detect_tool(&user, system_program.as_deref())
            && catalog.native_alias(base).is_some()
        {
            return Ok(Intent::ToolCall {
                name: base.to_string(),
                arguments,
            });
        }
        if allow_tools
            && looks_like_question(&user)
            && self.reader.is_none()
            && !(documents.is_empty()
                && target.is_none()
                && !self.library_text_paths().unwrap_or_default().is_empty())
            && let Some(name) = research_tool(catalog)
        {
            return Ok(Intent::ToolCall {
                name: name.to_string(),
                arguments: research_arguments(&name, &user),
            });
        }
        profile_mark("before_form", &intent_t0);
        // A recognized construction request is built, not read: the typed
        // grammar renders a deterministic artifact. Code requests are owned
        // here before a form lookup can mistake `program` for a book form.
        if rheo_build::recognizes(&user) {
            match rheo_build::parse_request(&user) {
                Ok(Some(request)) => {
                    match rheo_build::solve_request(request, &rheo_build::SourceData::default()) {
                        Ok(build) => match rheo_build::render(&build.artifact) {
                            Ok(rendered) => {
                                return Ok(Intent::Observed(fence(&build.artifact, rendered)));
                            }
                            Err(reason) => {
                                return Ok(Intent::Refuse(format!("construction: {reason}")));
                            }
                        },
                        Err(reason) => {
                            return Ok(Intent::Refuse(format!("construction: {reason}")));
                        }
                    }
                }
                Ok(None) => {}
                Err(reason) => return Ok(Intent::Refuse(format!("construction: {reason}"))),
            }
        }
        // A construction request outside the typed goal set refuses by name
        // instead of being read as prose.
        if rheo_build::code_request(&user) {
            return Ok(Intent::Refuse(format!(
                "construction: `{}` is outside the typed goal set ({}); a web server is a \
                 multi-file artifact. Name a supported artifact or ask for a plan.",
                user.trim(),
                rheo_build::GOAL_BOUNDARY
            )));
        }
        if shared_intent(&user) == rheo_effect::Intent::Compact {
            return Ok(Intent::Refuse(
                "compact: no document attached or named in prompt; attach a file or name a document path to summarize/compact.".to_string(),
            ));
        }
        // A form request ("tell me a Rumi poem") retrieves an attested form —
        // a story, a fable — from the source, rather than querying for a
        // relation. Retrieval, never generation.
        if rheo_host::form::recognizes(&user) {
            return Ok(match self.form_answer(&user) {
                Ok(answer) => Intent::Observed(answer),
                Err(error) => Intent::Final(format!("unknown: {error}")),
            });
        }
        if self.profile.is_some() {
            let answer = self.profile_answer(question, documents, target.as_deref(), json);
            return Ok(match answer {
                Ok(answer) => Intent::Observed(answer),
                Err((reason, next)) => {
                    let target = self
                        .reader
                        .clone()
                        .or_else(|| documents.first().map(|document| document.name.clone()));
                    self.profile_refusal(target, &reason, &next, json)
                }
            });
        }
        // A profile match over the configured scope would fold every book;
        // the ranked library entry answers it as one document.
        if documents.is_empty()
            && target.is_none()
            && let Some(scope) = self.term_comparison_scope(question)
        {
            let source = scope.path.to_string_lossy().to_string();
            return match self.reader_answer(
                &source,
                question,
                documents,
                None,
                json,
                Some(&scope.entry),
            ) {
                Ok(answer) if json => {
                    // The chat API's JSON mode is the clean envelope, not the
                    // reader's wire form: the rows' details are the answer and
                    // the library entry is the citation.
                    let value: Value = serde_json::from_str(&answer).unwrap_or(Value::Null);
                    let (text, cites) = reader_envelope_view(&value);
                    let status = if value.get("status").and_then(Value::as_str) == Some("ok") {
                        "supported"
                    } else {
                        "refused"
                    };
                    let source = value.get("source").cloned().unwrap_or(Value::Null);
                    Ok(Intent::Direct(json!({
                        "status": status,
                        "kind": "comparison",
                        "answer": text,
                        "cites": cites,
                        "source": source,
                    })))
                }
                Ok(answer) => Ok(Intent::Observed(format!(
                    "source: library {}\n{answer}",
                    scope.entry
                ))),
                Err(error) => Ok(Intent::Refuse(format!("library: {error}"))),
            };
        }
        if let Some(reader) = self.reader.as_deref() {
            let answer =
                self.reader_answer(reader, question, documents, target.as_deref(), json, None);
            return Ok(match answer {
                Ok(answer) => Intent::Observed(answer),
                Err(error) => Intent::Refuse(format!("reader: {error}")),
            });
        }
        // No attachment and no configured reader: every text resource in the
        // global library is the scope.
        if documents.is_empty() && target.is_none() {
            let paths = self.library_text_paths().unwrap_or_default();
            if !paths.is_empty() {
                return match self.reader_answer_paths(&paths, question, documents, json, None) {
                    Ok(answer) if json => {
                        // The chat API's JSON mode is the clean envelope, not the
                        // reader's wire form: the rows' details are the answer and
                        // the library is the citation.
                        let value: Value = serde_json::from_str(&answer).unwrap_or(Value::Null);
                        let (text, raw_cites) = reader_envelope_view(&value);
                        let is_ok = value.get("status").and_then(Value::as_str) == Some("ok");
                        let source = value.get("source").cloned().unwrap_or(Value::Null);
                        let source = if source.get("target").and_then(Value::as_str)
                            == Some("explicit list")
                        {
                            json!({"kind": "library", "target": "global library"})
                        } else {
                            source
                        };
                        if is_ok
                            && let Err(gap) =
                                rheo_host::holon_router::check_question_answer_fit(question, &text)
                        {
                            let reason_code = if gap.reason.starts_with("missing_definition") {
                                "missing_definition"
                            } else {
                                "missing_mechanism"
                            };
                            return Ok(Intent::Direct(json!({
                                "status": "refused",
                                "kind": "unknown",
                                "reason_code": reason_code,
                                "reason": gap.reason,
                                "next": [gap.next],
                                "answer": format!("unknown: {}", gap.reason),
                                "cites": [],
                                "source": source,
                            })));
                        }
                        let status = if is_ok { "supported" } else { "refused" };
                        let cites: Vec<String> = raw_cites
                            .into_iter()
                            .filter(|cite| cite != "explicit list")
                            .collect();
                        let kind = value
                            .get("kind")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| {
                                if !is_ok {
                                    "unknown".to_string()
                                } else if text.starts_with("comparison:") {
                                    "comparison".to_string()
                                } else {
                                    "answer".to_string()
                                }
                            });
                        Ok(Intent::Direct(json!({
                            "status": status,
                            "kind": kind,
                            "answer": text,
                            "cites": cites,
                            "source": source,
                        })))
                    }
                    Ok(answer) => {
                        let answer = answer.trim().to_string();
                        if answer.starts_with("unknown:")
                            || answer.starts_with("no:")
                            || answer.starts_with("refused:")
                        {
                            Ok(Intent::Refuse(answer))
                        } else if let Err(gap) =
                            rheo_host::holon_router::check_question_answer_fit(question, &answer)
                        {
                            // Bounded suspension second pass (§15.12): try one
                            // definition probe before returning Unknown.
                            if let Some(reframed) =
                                rheo_host::holon_router::rewrite_for_suspension(question)
                                && let Ok(retry) = self
                                    .reader_answer_paths(&paths, &reframed, documents, false, None)
                                && !retry.trim().is_empty()
                                && !retry.trim().starts_with("unknown:")
                                && !retry.trim().starts_with("no:")
                                && rheo_host::holon_router::check_question_answer_fit(
                                    &reframed, &retry,
                                )
                                .is_ok()
                            {
                                Ok(Intent::Observed(format!("source: global library\n{retry}")))
                            } else {
                                Ok(Intent::Refuse(format!(
                                    "unknown: {}\nnext: {}",
                                    gap.reason, gap.next
                                )))
                            }
                        } else {
                            Ok(Intent::Observed(format!(
                                "source: global library\n{answer}"
                            )))
                        }
                    }
                    Err(error) => Ok(Intent::Refuse(format!("library: {error}"))),
                };
            }
        }
        // Last resort: an essence/similarity/attribution inquiry delegated
        // to the CLI. This sits after the deterministic local branches
        // (pragmatic file verbs, simplify, profile, reader, library scope)
        // because those own their shapes — `explain <file>` is an audit and
        // `summarize this file` is a simplify, not an essence question,
        // however the inquiry parser's prefixes spell them. Delegation
        // without a local owner is the fallback, never the preemptor. It
        // also respects the configured scope: with the library disabled
        // (and no documents, profile, or reader — all handled above) the
        // CLI child must not answer from its own default library.
        if documents.is_empty() && !user.contains('@') && self.host.library_enabled() {
            if let Some(combined) = Self::clarification_continuation(messages)
                && let Some(intent) = self.inquiry_answer(&combined)
            {
                return Ok(intent);
            }
            if let Some(intent) = self.inquiry_answer(&user) {
                return Ok(intent);
            }
        }
        Ok(Intent::Refuse(
            "rheo-llm is an exact engine, not a generative model. Send a JSON \
             {\"program\":\"...\",\"query\":\"...\"} request or enable a rheo tool."
                .to_string(),
        ))
    }

    /// Implicit-library how-to delegation to the CLI's one evidence route.
    /// Only a bare how-to over the configured library belongs here; attached
    /// documents, a configured reader, and disabled libraries keep their own
    /// scopes.
    fn library_howto_answer(&self, user: &str) -> Option<Intent> {
        if !self.host.library_enabled() || self.reader.is_some() {
            return None;
        }
        let lower = user.trim_start().to_ascii_lowercase();
        let how_to = [
            "how do i ",
            "how can i ",
            "how should i ",
            "how could i ",
            "how would i ",
            "how do we ",
            "how can we ",
            "how do you ",
            "how can you ",
            "how to ",
        ]
        .iter()
        .any(|prefix| lower.starts_with(prefix));
        if !how_to {
            return None;
        }
        let binary = rheo_binary()?;
        let output = Command::new(binary)
            .current_dir(self.host.root())
            .args(["ask", "-p", user])
            .output()
            .ok()?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if stdout.is_empty() {
            return None;
        }
        if output.status.success() {
            Some(Intent::Observed(stdout))
        } else {
            Some(Intent::Refuse(stdout))
        }
    }

    /// Deterministic pragmatic answers shared with the CLI. A profile
    /// question wins first (as the CLI's personality pre-plugin does); an
    /// exact calculation follows; a code
    /// path under the workspace answers with the same audit report. Anything
    /// else returns `None`, so the exact-only boundary still owns the rest.
    fn pragmatic(&self, user: &str) -> Option<Result<String, String>> {
        // A typed construction request owns the sentence, even when its page
        // names a roll: `make a rust web server ... [Roll 2d6]` is a server.
        if rheo_build::recognizes(user) {
            return None;
        }
        // Local host facts are observed directly, never searched as prose:
        // `what is my current operating system?` should not scan 29 books.
        if let Some(answer) = rheo_host::environment::answer(user, Some(self.host.root())) {
            return Some(Ok(answer));
        }
        // A profile question about Rheo is answered before any document or
        // calculation, as the CLI's personality pre-plugin does. Without this
        // the reader treats `what is your name?` as a definition lookup.
        if let Some(answer) = profile_answer(user) {
            return Some(Ok(answer));
        }
        // A dice or coin prompt is an exact probability or a seeded sample, as
        // the CLI's probability pre-plugin answers it.
        match rheo_probability::answer(user) {
            rheo_probability::Outcome::Probability(probability) => {
                return Some(Ok(probability.render()));
            }
            rheo_probability::Outcome::Roll(roll) => return Some(Ok(roll.render())),
            rheo_probability::Outcome::Rolls(rolls) => return Some(Ok(rolls.render())),
            rheo_probability::Outcome::Refused(reason) => {
                return Some(Err(format!("refused: {reason}")));
            }
            rheo_probability::Outcome::NotMine => {}
        }
        match plugin_calc::parse(user) {
            Ok(Some(calc)) => return Some(Ok(format!("= {}\n{}", calc.exact, calc.proof))),
            Ok(None) => {}
            Err(reason) => return Some(Err(reason)),
        }
        match plugin_linalg::answer(user) {
            plugin_linalg::Answer::Solved(solved) => {
                let mut lines = vec![solved.result, solved.proof];
                if !solved.spans.is_empty() {
                    lines.push(format!("spans: {}", solved.spans.join(", ")));
                }
                return Some(Ok(lines.join("\n")));
            }
            plugin_linalg::Answer::Unknown(reason) => {
                return Some(Err(format!("unknown: {reason}")));
            }
            plugin_linalg::Answer::Refused(reason) => {
                return Some(Err(format!("refused: {reason}")));
            }
            plugin_linalg::Answer::NotLinearAlgebra => {}
        }
        let text = user.trim();
        let lower = text.to_ascii_lowercase();
        for verb in [
            "audit ",
            "review ",
            "code review ",
            "explain ",
            "describe ",
            "summarize ",
            "summarise ",
        ] {
            let Some(_) = lower.strip_prefix(verb) else {
                continue;
            };
            let target = text[verb.len()..].trim().trim_matches('"').trim();
            if target.is_empty() {
                continue;
            }
            // `describe main in a.rs` and `explain a.rs:main` resolve to the
            // file, then answer that one sentence.
            let resolve = |text: &str| {
                let path = Path::new(text);
                if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    self.host.root().join(path)
                }
            };
            let (name, target) = match target.split_once(" in ") {
                Some((name, path))
                    if !name.is_empty()
                        && name
                            .chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_') =>
                {
                    (Some(name.trim().to_string()), path.trim().to_string())
                }
                _ => (None, target.to_string()),
            };
            let (name, target) = match name {
                Some(name) => (Some(name), target),
                None => match target.rsplit_once(':') {
                    Some((path, function))
                        if resolve(path.trim()).is_file()
                            && !function.is_empty()
                            && function
                                .chars()
                                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_') =>
                    {
                        (Some(function.to_string()), path.trim().to_string())
                    }
                    _ => (None, target),
                },
            };
            let path = resolve(&target);
            if !path.is_file() {
                if let Some(missing) = rheo_code::code_reader::path_like_token(&target) {
                    return Some(Err(format!("{missing} is not a file or a directory")));
                }
                continue;
            }
            if !rheo_code::code_reader::is_code_path(&path) {
                continue;
            }
            let Ok(root) = self.host.root().canonicalize() else {
                return Some(Err("the workspace root is unavailable".to_string()));
            };
            let Ok(path) = path.canonicalize() else {
                continue;
            };
            if !path.starts_with(&root) {
                return Some(Err(format!("refused: `{target}` is outside the workspace")));
            }
            if let Some(name) = name {
                let source = match fs::read_to_string(&path) {
                    Ok(source) => source,
                    Err(error) => return Some(Err(error.to_string())),
                };
                return Some(
                    rheo_code::code_reader::explain(
                        rheo_code::code_reader::language_of(&path),
                        &source,
                        &name,
                    )
                    .map(|prose| format!("{name}: {prose}\n")),
                );
            }
            return Some(rheo_code::code_reader::audit_report(&path));
        }
        None
    }

    fn detect_tool(
        &self,
        user: &str,
        system_program: Option<&str>,
    ) -> Option<(&'static str, Value)> {
        let text = user.trim();
        if let Ok(value) = serde_json::from_str::<Value>(text)
            && value.is_object()
        {
            if let Some(name) = value.get("tool").and_then(Value::as_str) {
                let arguments = value.get("arguments").cloned().unwrap_or_else(|| json!({}));
                return Some((tool_base(name), arguments));
            }
            if let Some(query) = value.get("query").and_then(Value::as_str) {
                if let Some(program) = value.get("program").and_then(Value::as_str) {
                    return Some((TOOL_QUERY, json!({"program": program, "query": query})));
                }
                if let Some(path) = value.get("program_path").and_then(Value::as_str) {
                    return Some((TOOL_QUERY, json!({"program_path": path, "query": query})));
                }
            }
            if let Some(path) = value.get("certificate").and_then(Value::as_str) {
                return Some((TOOL_CHECK, json!({"path": path})));
            }
            if let Some(uri) = value.get("uri").and_then(Value::as_str) {
                return Some((TOOL_READ, json!({"uri": uri})));
            }
            if let Some(prompt) = value
                .get("plan")
                .or_else(|| value.get("bash"))
                .and_then(Value::as_str)
            {
                return Some((TOOL_PLAN, json!({"prompt": prompt})));
            }
            if let Some(command) = value.get("help").and_then(Value::as_str) {
                let modifier = value.get("modifier").and_then(Value::as_str).unwrap_or("");
                return Some((TOOL_HELP, json!({"command": command, "modifier": modifier})));
            }
            if let Some(prompt) = value
                .get("build")
                .or_else(|| value.get("artifact"))
                .and_then(Value::as_str)
            {
                return Some((TOOL_BUILD, json!({"prompt": prompt})));
            }
        }
        if rheo_build::recognizes(text) {
            return Some((TOOL_BUILD, json!({"prompt": text})));
        }
        if let Some(command) = strip_prefix(text, &["help ", "look up help for ", "look up "]) {
            let (command, modifier) = split_help(&command);
            return Some((TOOL_HELP, json!({"command": command, "modifier": modifier})));
        }
        if let Some(prompt) = strip_prefix(
            text,
            &[
                "plan bash ",
                "plan: ",
                "plan ",
                "bash plan ",
                "bash: ",
                "bash ",
            ],
        ) {
            return Some((TOOL_PLAN, json!({"prompt": prompt})));
        }
        if text.eq_ignore_ascii_case("list resources") || text.eq_ignore_ascii_case("resources") {
            return Some((TOOL_LIST, json!({})));
        }
        if let Some(uri) = strip_prefix(text, &["read resource "]) {
            return Some((TOOL_READ, json!({"uri": uri})));
        }
        if let Some(path) = strip_prefix(text, &["read ", "show ", "cat "])
            && (path.starts_with("rheo://")
                || path.starts_with("library://")
                || looks_like_read_target(self.host.root(), &path))
        {
            let arguments = if path.starts_with("rheo://") {
                json!({"uri": path})
            } else {
                json!({"path": path})
            };
            return Some((TOOL_READ, arguments));
        }
        if let Some(path) = strip_prefix(text, &["check ", "verify "]) {
            return Some((TOOL_CHECK, json!({"path": path})));
        }
        if let Some(body) = strip_prefix(text, &["query ", "prove ", "ask "]) {
            let (query, path) = split_in(&body);
            if let Some(path) = path {
                return Some((TOOL_QUERY, json!({"program_path": path, "query": query})));
            }
            if let Some(program) = system_program {
                return Some((TOOL_QUERY, json!({"program": program, "query": query})));
            }
        }
        if plugin_bash::recognizes(&rheo_host::clean_action_prompt(text)) {
            return Some((TOOL_PLAN, json!({"prompt": text})));
        }
        None
    }

    /// Validate an explicit declared call before it becomes a `ToolCall`.
    /// `Ok(None)` means the name is a native tool: the existing exact-name
    /// native path owns it. Unknown, resource, schema, and policy failures are
    /// named refusals, never a call.
    /// The read-only plan envelope: steps, deferred, the bound, and the tier
    /// each step would produce.
    fn plan_intent(
        &self,
        catalog: &tooling::catalog::Catalog,
        slots: &rheo_tool::plan::Slots,
    ) -> Intent {
        let rendered =
            rheo_tool::plan::envelope(catalog, slots, rheo_tool::MAX_LOOKUPS_PER_REQUEST);
        Intent::Direct(serde_json::from_str(&rendered).unwrap_or(Value::Null))
    }

    /// The next planned lookup after `last`, or `None` at the end of the chain.
    /// The plan is recomputed from the prompt, so no server state is needed;
    /// the number of calls after the prompt bounds the steps.
    fn next_lookup_step(
        &self,
        messages: &[Value],
        catalog: &tooling::catalog::Catalog,
        last: &str,
    ) -> Result<Option<Intent>, String> {
        let Some(index) = messages
            .iter()
            .rposition(|message| message.get("role").and_then(Value::as_str) == Some("user"))
        else {
            return Ok(None);
        };
        let Some(prompt) = content_text(&messages[index]) else {
            return Ok(None);
        };
        let Some(slots) = lookup_slots(&prompt) else {
            return Ok(None);
        };
        let Ok(selection) =
            rheo_tool::plan::plan(catalog, &slots, rheo_tool::MAX_LOOKUPS_PER_REQUEST)
        else {
            return Ok(None);
        };
        let Some(position) = selection
            .steps
            .iter()
            .position(|step| step.call.name == last)
        else {
            return Ok(None);
        };
        let used = messages[index..]
            .iter()
            .filter(|message| {
                message.get("role").and_then(Value::as_str) == Some("assistant")
                    && message
                        .get("tool_calls")
                        .is_some_and(|calls| !calls.is_null())
            })
            .count();
        if used >= selection.steps.len() {
            return Ok(None);
        }
        let Some(next) = selection.steps.get(position + 1) else {
            return Ok(None);
        };
        self.declared_tool_call(
            catalog,
            &next.call.name,
            next.call.arguments.clone(),
            web_fetch_count(catalog, messages),
        )
    }

    /// Plan, verify, and write a prose transform under the workspace root.
    fn apply_transform(&self, request: &rheo_code::transform::intent::TransformIntent) -> Intent {
        let target = match rheo_tool::policy::guard_path(self.host.root(), &request.path) {
            Ok(target) => target,
            Err(reason) => return Intent::Refuse(reason),
        };
        let cited = request.path.display().to_string();
        let matcher = rheo_code::transform::matcher::Matcher::exact_word(request.find.clone());
        let plan = match rheo_code::transform::plan_cited(
            &target,
            std::path::Path::new(&cited),
            matcher,
            &request.replace,
            1000,
        ) {
            Ok(plan) => plan,
            Err(refusal) => return Intent::Refuse(refusal.to_string()),
        };
        let (certificate, applied) = if request.write {
            match rheo_code::transform::apply_to_path(&plan) {
                Ok(certificate) => (certificate, true),
                Err(refusal) => return Intent::Refuse(refusal.to_string()),
            }
        } else {
            match rheo_code::transform::apply(&plan, &plan.before_text) {
                Ok(certificate) => (certificate, false),
                Err(refusal) => return Intent::Refuse(refusal.to_string()),
            }
        };
        // The citation is the path the request named, not the absolute path,
        // so the CLI and the service print the same envelope.
        Intent::Direct(
            serde_json::from_str(&certificate.envelope(&cited, applied)).unwrap_or(Value::Null),
        )
    }

    /// Validate fetched bytes, write them under the root, and verify the file.
    fn download_call(&self, arguments: &Value) -> Result<Intent, String> {
        let url = arguments
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| "schema: missing url".to_string())?;
        let file = arguments
            .get("filePath")
            .and_then(Value::as_str)
            .ok_or_else(|| "schema: missing filePath".to_string())?;
        let content = arguments
            .get("content")
            .and_then(Value::as_str)
            .ok_or_else(|| "schema: missing content".to_string())?;
        let download = rheo_tool::download::prepare(url, file, content)
            .map_err(|refusal| refusal.to_string())?;
        let written = rheo_tool::download::write(self.host.root(), &download)
            .map_err(|refusal| refusal.to_string())?;
        Ok(Intent::Direct(
            serde_json::from_str(&written.envelope()).unwrap_or(Value::Null),
        ))
    }

    /// Execute one reserved MCP lookup and project its bytes as `External`.
    /// The explicit request names one tool, so it is the primary lookup.
    fn mcp_call(&self, name: &str, arguments: Value) -> Result<Intent, String> {
        let (server, tool) = name
            .split_once("__")
            .ok_or_else(|| format!("mcp_undeclared_tool: `{name}` is not namespaced"))?;
        let mut registry = self
            .mcp
            .lock()
            .map_err(|_| "mcp: registry lock poisoned".to_string())?;
        let budget = registry.reserve(vec![Lookup {
            server: server.to_string(),
            tool: tool.to_string(),
            importance: Importance::Primary,
        }])?;
        let result = registry.call(&budget, name, &arguments)?;
        Ok(external_result_at(
            tool,
            Some(format!("mcp://{server}")),
            &tool_content(&result),
        ))
    }

    fn declared_tool_call(
        &self,
        catalog: &tooling::catalog::Catalog,
        name: &str,
        arguments: Value,
        web_fetches: usize,
    ) -> Result<Option<Intent>, String> {
        let spec = match catalog.get(name) {
            Ok(spec) => spec,
            Err(reason) => return Ok(Some(Intent::Refuse(reason))),
        };
        if spec.capability == tooling::catalog::Capability::WebFetch
            && web_fetches >= rheo_tool::plan::MAX_WEB_FETCHES_PER_REQUEST
        {
            return Ok(Some(Intent::Refuse(format!(
                "webfetch_limit: a request may fetch at most {} URLs",
                rheo_tool::plan::MAX_WEB_FETCHES_PER_REQUEST
            ))));
        }
        if spec.origin == tooling::catalog::Origin::Native {
            return Ok(None);
        }
        if let Err(reason) = tooling::schema::validate(&spec.schema, &arguments) {
            return Ok(Some(Intent::Refuse(reason)));
        }
        if spec.capability == tooling::catalog::Capability::WebFetch {
            let url = arguments
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if let Err(reason) = tooling::policy::guard_url(url) {
                return Ok(Some(Intent::Refuse(reason)));
            }
        }
        // A discovered MCP tool is service-executed: the client cannot reach
        // the operator's server, so the service calls it and returns an
        // `External` envelope. A client-declared tool stays a tool call.
        if spec.capability == tooling::catalog::Capability::Download {
            return self.download_call(&arguments).map(Some);
        }
        if spec.origin == tooling::catalog::Origin::Mcp {
            return self.mcp_call(&spec.name, arguments).map(Some);
        }
        Ok(Some(Intent::ToolCall {
            name: spec.name.clone(),
            arguments,
        }))
    }

    fn direct_query(
        &self,
        user: &str,
        system_program: Option<&str>,
        documents: &[Document],
    ) -> Option<Result<Value, String>> {
        if let Ok(value) = serde_json::from_str::<Value>(user)
            && value.is_object()
            && let Some(query) = value.get("query").and_then(Value::as_str)
        {
            let program = value
                .get("program")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    value
                        .get("program_path")
                        .and_then(Value::as_str)
                        .and_then(|path| self.read_program(path).ok())
                })
                .or_else(|| self.program_from_documents(documents));
            let Some(program) = program else {
                return Some(Err(
                    "`program`, `program_path`, or an attached .rhl document is required"
                        .to_string(),
                ));
            };
            let as_of = value.get("as_of").and_then(Value::as_str);
            let proof = value.get("proof").and_then(Value::as_bool).unwrap_or(false);
            return Some(
                self.query(&program, query, as_of, proof)
                    .map(|(value, _)| value),
            );
        }
        if let (Some(program), Some(query)) = (system_program, atom_text(user)) {
            return Some(
                self.query(program, &query, None, false)
                    .map(|(value, _)| value),
            );
        }
        if let Some(prompt) = strip_prefix(
            user.trim(),
            &[
                "plan bash ",
                "plan: ",
                "plan ",
                "bash plan ",
                "bash: ",
                "bash ",
            ],
        ) {
            if rheo_host::reflect::wants_json(user) {
                return Some(match self.plan_bash(&prompt) {
                    Ok(value) => Ok(value),
                    Err(error) => Ok(json!(format!("refused: {error}"))),
                });
            }
            // A failed plan is an answer — the reason the book cannot attest
            // the request — not a transport error.
            return Some(Ok(json!(match self.plan_bash_text(&prompt) {
                Ok(text) => text,
                Err(error) => format!("refused: {error}"),
            })));
        }
        if (!rheo_build::code_request(user) || plugin_bash::writes_named_file(user))
            && plugin_bash::recognizes(&rheo_host::clean_action_prompt(user.trim()))
        {
            if rheo_host::reflect::wants_json(user) {
                return Some(match self.plan_bash(user.trim()) {
                    Ok(value) => Ok(value),
                    Err(error) => Ok(json!(format!("refused: {error}"))),
                });
            }
            return Some(Ok(json!(match self.plan_bash_text(user.trim()) {
                Ok(text) => text,
                Err(error) => format!("refused: {error}"),
            })));
        }
        if let Some(body) = strip_prefix(user.trim(), &["query ", "prove ", "ask "]) {
            let (query, path) = split_in(&body);
            if let Some(path) = path {
                return Some(
                    self.read_program(&path)
                        .and_then(|program| self.query(&program, &query, None, false))
                        .map(|(value, _)| value),
                );
            }
            if let Some(program) = self.program_from_documents(documents) {
                return Some(
                    self.query(&program, &query, None, false)
                        .map(|(value, _)| value),
                );
            }
        }
        if let Some(path) = strip_prefix(user.trim(), &["read ", "show ", "cat "])
            && (path.starts_with("rheo://")
                || path.starts_with("library://")
                || looks_like_read_target(self.host.root(), &path))
        {
            return Some(
                self.read_uri(path.trim())
                    .map(|document| json!({"uri": document.uri, "text": document.text})),
            );
        }
        if let Some(path) = strip_prefix(user.trim(), &["check ", "verify "]) {
            return Some(self.check(&path).map(|_| json!({"status": "valid"})));
        }
        None
    }

    fn query(
        &self,
        program: &str,
        query: &str,
        as_of: Option<&str>,
        proof: bool,
    ) -> Result<(Value, u8), String> {
        let answer = self.host.query(program, query, as_of, proof)?;
        let value =
            serde_json::from_str(&answer.json.render()).map_err(|error| error.to_string())?;
        Ok((value, answer.exit))
    }

    fn plan_bash(&self, prompt: &str) -> Result<Value, String> {
        let plan = self.host.plan(prompt)?;
        let certificate = plan.certificate.as_ref().map(|certificate| {
            json!({
                "source": certificate.source,
                "hash": certificate.hash,
                "steps": certificate.steps.iter().map(|step| json!({
                    "command": step.command,
                    "page": step.page,
                    "quote": step.quote,
                })).collect::<Vec<_>>(),
            })
        });
        let derivation: Vec<Value> = plan
            .derivation
            .iter()
            .map(|step| {
                json!({
                    "rule": step.rule,
                    "source": step.source,
                    "quote": step.quote,
                    "detail": step.detail,
                    "postcondition": step.postcondition,
                    "oracle": step.oracle,
                })
            })
            .collect();
        Ok(json!({
            "plan_only": true,
            "note": "execute these commands in the client; the service has not changed any files",
            "derivation": derivation,
            "steps": plan.steps.into_iter().map(|step| json!({
                "command": step.command,
                "basis": step.basis,
            })).collect::<Vec<_>>(),
            "certificate": certificate,
        }))
    }

    /// A human-readable plan for the chat surface. The `rheo_plan` tool keeps
    /// the structured JSON; a chat prompt should not show that blob.
    fn plan_bash_text(&self, prompt: &str) -> Result<String, String> {
        let plan = self.host.plan(prompt)?;
        let mut text = format!(
            "**Plan ({} step{})** — execute these in your client; the service has changed no files.\n",
            plan.steps.len(),
            if plan.steps.len() == 1 { "" } else { "s" }
        );
        for (index, step) in plan.steps.iter().enumerate() {
            text.push_str(&format!("\n**{}.**", index + 1));
            if let Some((source, quote)) = &step.basis {
                text.push_str(&format!(" basis: {source} — {quote}"));
            }
            text.push_str(&format!("\n```sh\n{}\n```\n", step.command));
        }
        Ok(text)
    }

    fn documents(&self, messages: &[Value]) -> Result<Vec<Document>, String> {
        // Attachments stay in scope for the whole conversation. Identical
        // resends (same extracted text) collapse to one document, so three
        // historical copies of one resume are still one resume. A clear
        // command is a barrier: attachments before it are out of scope.
        let start = session_start(messages);
        let mut documents = Vec::new();
        for message in &messages[start..] {
            let user = message.get("role").and_then(Value::as_str) == Some("user");
            if let Some(content) = message.get("content") {
                self.collect_content(content, user, &mut documents)?;
            }
        }
        let mut uris = BTreeSet::new();
        let mut texts = BTreeSet::new();
        documents.retain(|document| {
            let mut hasher = DefaultHasher::new();
            document.text.hash(&mut hasher);
            uris.insert(document.uri.clone()) && texts.insert(hasher.finish())
        });
        document_bounds(&documents)?;
        Ok(documents)
    }

    fn images(&self, messages: &[Value]) -> Result<Vec<ImageAttachment>, String> {
        let start = session_start(messages);
        let mut images = Vec::new();
        let mut seen = BTreeSet::new();
        for message in &messages[start..] {
            if message.get("role").and_then(Value::as_str) != Some("user") {
                continue;
            }
            if let Some(content) = message.get("content") {
                self.collect_images(content, &mut images, &mut seen)?;
            }
        }
        image_bounds(&images)?;
        Ok(images)
    }

    fn collect_images(
        &self,
        content: &Value,
        out: &mut Vec<ImageAttachment>,
        seen: &mut BTreeSet<(u64, usize)>,
    ) -> Result<(), String> {
        let Value::Array(parts) = content else {
            return Ok(());
        };
        for part in parts {
            let kind = part.get("type").and_then(Value::as_str).unwrap_or("");
            let Some(raw) = image_part_data(part, kind)? else {
                continue;
            };
            let digest = (rheo_effect::fnv1a64(&raw.bytes), raw.bytes.len());
            if !seen.insert(digest) {
                continue;
            }
            let path = self.save_image(&raw.filename, &raw.bytes)?;
            let relative = path
                .strip_prefix(self.host.root())
                .map(Path::to_path_buf)
                .unwrap_or_else(|_| path.clone());
            let name = relative.to_string_lossy().replace('\\', "/");
            out.push(ImageAttachment {
                name,
                path,
                mime: raw.mime,
            });
        }
        Ok(())
    }

    fn save_image(&self, filename: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let dir = self.host.root().join("uploads");
        fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let base = Path::new(filename)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("image.png");
        let clean: String = base
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                    ch
                } else {
                    '_'
                }
            })
            .collect();
        let clean = if clean.is_empty() {
            "image.png"
        } else {
            &clean
        };
        let stem = Path::new(clean)
            .file_stem()
            .and_then(|value| value.to_str())
            .filter(|value| !value.is_empty())
            .unwrap_or("image");
        let extension = Path::new(clean)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        let mut index = 0usize;
        loop {
            let candidate = if index == 0 {
                dir.join(clean)
            } else if extension.is_empty() {
                dir.join(format!("{stem}-{index}"))
            } else {
                dir.join(format!("{stem}-{index}.{extension}"))
            };
            match fs::read(&candidate) {
                Ok(existing) if existing == bytes => return Ok(candidate),
                Ok(_) => {}
                Err(_) => {
                    fs::write(&candidate, bytes)
                        .map_err(|error| format!("{}: {error}", candidate.display()))?;
                    return Ok(candidate);
                }
            }
            index += 1;
            if index > 10_000 {
                return Err(format!("{}: too many image uploads", dir.display()));
            }
        }
    }

    fn collect_content(
        &self,
        content: &Value,
        user: bool,
        out: &mut Vec<Document>,
    ) -> Result<(), String> {
        match content {
            Value::String(text) => self.collect_text(text, user, out),
            Value::Array(parts) => {
                for part in parts {
                    let kind = part.get("type").and_then(Value::as_str).unwrap_or("");
                    if kind == "file" || kind == "input_file" {
                        if !file_part_is_image(part) {
                            self.collect_file_part(part, out)?;
                        }
                    } else if let Some(text) = part.get("text").and_then(|v| {
                        v.as_str()
                            .or_else(|| v.get("value").and_then(Value::as_str))
                    }) {
                        self.collect_text(text, user, out)?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn collect_file_part(&self, part: &Value, out: &mut Vec<Document>) -> Result<(), String> {
        let file = part.get("file").unwrap_or(part);
        let filename = file
            .get("filename")
            .or_else(|| part.get("filename"))
            .and_then(Value::as_str)
            .unwrap_or("upload.bin");
        let data = file
            .get("file_data")
            .or_else(|| part.get("file_data"))
            .or_else(|| file.get("data"))
            .or_else(|| part.get("data"))
            .and_then(Value::as_str);
        if let Some(data) = data {
            let data = data.strip_prefix("data:").map_or(data, |rest| {
                rest.split_once("base64,")
                    .map(|(_, body)| body)
                    .unwrap_or(rest)
            });
            let bytes = decode_base64(data)?;
            let path = self.save_upload(filename, &bytes)?;
            let document = self.host.document_at_path(&path)?;
            out.push(document);
            return Ok(());
        }
        self.document_at(filename)
            .map(|document| out.push(document))
    }

    fn collect_text(&self, text: &str, user: bool, out: &mut Vec<Document>) -> Result<(), String> {
        let (prompt_head, attached) = split_attached_documents(text);
        let marked = !attached.is_empty();
        out.extend(attached);
        // A client may inline the file without the LibreChat marker, but only a
        // user message can carry an attachment: the system prompt and tool
        // output are context, not documents.
        let prompt_head = if marked || !user {
            prompt_head
        } else if let Some((prompt, doc)) = split_fenced_attachment(&prompt_head) {
            out.push(doc);
            prompt
        } else {
            let (prompt, body) = split_inline_document(&prompt_head);
            if let Some(body) = body {
                out.push(Document {
                    uri: "upload://attached.md".to_string(),
                    name: "attached.md".to_string(),
                    text: body,
                    mime: "text/markdown",
                });
            }
            prompt
        };
        let mut candidates = Vec::new();
        for token in prompt_head.split_whitespace() {
            let token = token.trim_matches(|ch: char| {
                matches!(
                    ch,
                    ',' | ';' | ':' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | '"' | '\''
                )
            });
            let token = token.strip_prefix("file://").unwrap_or(token);
            let token = token.strip_prefix('@').unwrap_or(token);
            if token.starts_with("http") {
                continue;
            }
            if is_document_name(token) {
                candidates.push(token.to_string());
            }
        }
        for quote in ['"', '\''] {
            let mut parts = prompt_head.split(quote);
            let _ = parts.next();
            for (index, part) in parts.enumerate() {
                let part = part.strip_prefix('@').unwrap_or(part);
                if index % 2 == 0 && is_document_name(part) {
                    candidates.push(part.to_string());
                }
            }
        }
        for candidate in candidates {
            if let Ok(document) = self.document_at(&candidate) {
                out.push(document);
            }
        }
        Ok(())
    }

    fn document_at(&self, name: &str) -> Result<Document, String> {
        self.host.document(name)
    }

    fn read_uri(&self, uri: &str) -> Result<Document, String> {
        self.host.read_resource(uri)
    }

    fn read_program(&self, path: &str) -> Result<String, String> {
        if !path.ends_with(".rhl") {
            return Err(format!("`{path}` is not a .rhl program"));
        }
        self.host.document(path).map(|document| document.text)
    }

    fn check(&self, path: &str) -> Result<(), String> {
        self.host.check(path)
    }

    fn save_upload(&self, filename: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let dir = self.host.root().join("uploads");
        fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let base = Path::new(filename)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("upload.bin");
        let name: String = base
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                    ch
                } else {
                    '_'
                }
            })
            .collect();
        let name = if name.is_empty() { "upload.bin" } else { &name };
        let stem = Path::new(name)
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("upload");
        let extension = Path::new(name)
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("");
        let mut index = 0usize;
        loop {
            let candidate = if index == 0 {
                name.to_string()
            } else if extension.is_empty() {
                format!("{stem}-{index}")
            } else {
                format!("{stem}-{index}.{extension}")
            };
            let path = dir.join(candidate);
            match fs::read(&path) {
                Ok(existing) if existing == bytes => return Ok(path),
                Ok(_) => {}
                Err(_) => {
                    fs::write(&path, bytes)
                        .map_err(|error| format!("{}: {error}", path.display()))?;
                    return Ok(path);
                }
            }
            index += 1;
            if index > 10_000 {
                return Err(format!("{}: too many uploads", dir.display()));
            }
        }
    }

    fn program_from_documents(&self, documents: &[Document]) -> Option<String> {
        let programs: Vec<&str> = documents
            .iter()
            .filter(|document| document.name.ends_with(".rhl"))
            .map(|document| document.text.as_str())
            .collect();
        (!programs.is_empty()).then(|| programs.join("\n"))
    }

    fn with_documents(&self, mut value: Value, documents: &[Document]) -> Value {
        if !documents.is_empty()
            && let Some(object) = value.as_object_mut()
        {
            object.insert(
                "documents".to_string(),
                json!(
                    documents
                        .iter()
                        .map(|document| json!({"uri": document.uri, "name": document.name}))
                        .collect::<Vec<_>>()
                ),
            );
        }
        value
    }

    fn image_intent(&self, question: &str, images: &[ImageAttachment], json: bool) -> Intent {
        let mut values = Vec::with_capacity(images.len());
        for image in images {
            match self.assess_image(image, question) {
                Ok(value) => values.push(value),
                Err(reason) => {
                    let reason = reason
                        .trim()
                        .strip_prefix("refused: ")
                        .unwrap_or(reason.trim());
                    return if json {
                        Intent::Direct(json!({
                            "status": "refused",
                            "reason_code": "image_assessment_failed",
                            "reason": reason,
                        }))
                    } else {
                        Intent::Refuse(format!("refused: image: {reason}"))
                    };
                }
            }
        }
        if json {
            if values.len() == 1 {
                return Intent::Direct(values.remove(0));
            }
            return Intent::Direct(json!({
                "status": "assessed",
                "advisory": true,
                "assessments": values,
            }));
        }
        let rendered: Vec<String> = values.iter().map(image_assessment_text).collect();
        Intent::Observed(rendered.join("\n\n"))
    }

    fn assess_image(&self, image: &ImageAttachment, question: &str) -> Result<Value, String> {
        let binary = rheo_binary()
            .ok_or_else(|| "the rheo binary was not found; set RHEO_BIN".to_string())?;
        let mut command = Command::new(binary);
        command.current_dir(self.host.root());
        command.arg("inspect-media").arg("--json");
        command.arg("--root").arg(self.host.root());
        command.arg(&image.name);
        let question = question.trim();
        if !question.is_empty() {
            command.arg(question);
        }
        let output = command
            .output()
            .map_err(|error| format!("rheo inspect-media: {error}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if !output.status.success() {
            return Err(if !stderr.is_empty() {
                stderr
            } else if !stdout.is_empty() {
                stdout
            } else {
                format!("image assessment exited with {}", output.status)
            });
        }
        let value: Value = serde_json::from_str(&stdout)
            .map_err(|error| format!("image assessment returned invalid JSON: {error}"))?;
        if value.get("status").and_then(Value::as_str) != Some("assessed") {
            let reason = value
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("image assessment refused");
            return Err(reason.to_string());
        }
        Ok(value)
    }

    /// The discourse answer for an attached text: a cited assembly or a named
    /// refusal, rendered as one string. The service is a projection of the
    /// reader, not a second reader.
    fn discourse_answer(
        &self,
        prompt: &str,
        documents: &[Document],
    ) -> Option<rheo_read::discourse::Answer> {
        let document = documents.first()?;
        let graph = rheo_read::discourse::read(&document.name, &document.text);
        Some(graph.ask(prompt))
    }

    fn document_report(&self, documents: &[Document]) -> Value {
        json!({
            "status": "resources",
            "note": "uploaded documents are available through resources/read; the service does not interpret prose",
            "documents": documents
                .iter()
                .map(|document| json!({"uri": document.uri, "name": document.name}))
                .collect::<Vec<_>>(),
        })
    }

    /// Convert one library PDF to its text mirror on demand and return the
    /// text. The mirror write is best-effort: the host cache already holds
    /// the extraction, so a failed mirror write still answers this request
    /// and the next library sync repairs the mirror.
    fn convert_library_pdf(&self, doc: &rheo_library::entry::FolderDoc) -> Result<String, String> {
        let text = self
            .host
            .document_text(&doc.path.display().to_string(), false)?;
        let mirror = rheo_library::text_mirror(&doc.relpath);
        if let Some(parent) = mirror.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&mirror, &text);
        Ok(text)
    }

    /// Prose paragraphs for a Markdown renderer: one blank line between
    /// them. (An `&nbsp;` spacer line was measured twice over: as its own
    /// paragraph it stacked two paragraph margins — triple-spaced; at the
    /// head of the next paragraph it still added a full extra line beyond
    /// the renderer's own paragraph gap. The plain break is the spacing.)
    /// The host body carries real blank lines (`\n\n\n`); this surface
    /// normalizes them. Plain-text surfaces keep the blank lines themselves.
    fn markdown_paragraphs(body: &str) -> String {
        body.replace("\n\n\n", "\n\n")
    }

    /// A form request ("tell me a Rumi poem") retrieves an attested story or
    /// fable from the source the request names — or, without a subject, from the
    /// first source that attests one. Retrieval, never generation.
    fn form_answer(&self, prompt: &str) -> Result<String, String> {
        let request =
            rheo_host::form::request(prompt).ok_or_else(|| "not a form request".to_string())?;
        let profile_t0 = std::time::Instant::now();
        let entries = rheo_library::enumerate().map_err(|error| format!("library: {error}"))?;
        if std::env::var_os("RHEO_PROFILE").is_some() {
            eprintln!("profile form_answer enumerate: {:?}", profile_t0.elapsed());
        }
        // A subject word may name a source (`Rumi`) or the instance's own
        // words (`parrot`). Resolve the source first; the rest selects the
        // instance.
        let names_source = |name: &str, subject: &[String]| {
            let name = name.to_ascii_lowercase();
            subject.iter().any(|word| {
                name.split(|ch: char| !ch.is_alphanumeric())
                    .any(|part| part == word)
            })
        };
        let names_any = entries.iter().any(|entry| {
            entry
                .docs
                .iter()
                .any(|doc| names_source(&doc.relpath, &request.subject))
        });
        let mut fallback: Option<String> = None;
        let mut unreadable: Vec<String> = Vec::new();
        for entry in entries {
            for doc in &entry.docs {
                let name = doc.relpath.to_ascii_lowercase();
                let matched: Vec<String> = request
                    .subject
                    .iter()
                    .filter(|word| names_source(&name, std::slice::from_ref(word)))
                    .cloned()
                    .collect();
                // A source is only a candidate if its own name attests the
                // requested form (`poems-…` for a poem, `… Stories …` for a
                // story). A named source that does not attest the form is an
                // honest refusal, not a licence to return its table of contents.
                if names_any && matched.is_empty() {
                    continue;
                }
                if !rheo_host::form::attests(&name, &request.form) {
                    continue;
                }
                // A fallback already found cannot be displaced by a later
                // source the request does not name (`get_or_insert` below);
                // only a named source can still win, and it returns at once.
                // Scanning the rest is the expensive part of this loop.
                if fallback.is_some() && matched.is_empty() {
                    continue;
                }
                let text = if doc.is_text {
                    std::fs::read_to_string(&doc.text_path)
                        .map_err(|error| format!("{}: {error}", doc.text_path.display()))?
                } else {
                    // The source attests the form but its converted text is
                    // missing or stale (a converter-version change under a
                    // running service looks exactly like this). Convert on
                    // demand — the rare path, since mirrors are normally
                    // fresh — and only name the source as unreadable when
                    // conversion itself fails.
                    match self.convert_library_pdf(doc) {
                        Ok(text) => text,
                        Err(_) => {
                            unreadable.push(doc.relpath.clone());
                            continue;
                        }
                    }
                };
                let topic: Vec<String> = request
                    .subject
                    .iter()
                    .filter(|word| !matched.contains(word))
                    .cloned()
                    .collect();
                if std::env::var_os("RHEO_PROFILE").is_some() {
                    eprintln!(
                        "profile form_answer doc {}: {:?}",
                        doc.relpath,
                        profile_t0.elapsed()
                    );
                }
                let Some((title, body)) = rheo_host::form::select(&text, &topic) else {
                    continue;
                };
                // Without a named source, a section of titles (a table of
                // contents) is not the form requested; keep looking.
                if matched.is_empty() && !rheo_host::form::prose(&body) {
                    continue;
                }
                let answer = format!("{title}\n\n{}", Self::markdown_paragraphs(&body));
                if !matched.is_empty() {
                    return Ok(answer);
                }
                fallback.get_or_insert(answer);
            }
        }
        if let Some(answer) = fallback {
            return Ok(answer);
        }
        if !unreadable.is_empty() {
            return Err(format!(
                "`{}` is attested by {} but their converted text is missing or stale; run `rheo ls --index` to convert the library",
                request.form,
                unreadable.join(", ")
            ));
        }
        Err(format!(
            "no source attests `{}`{}",
            request.form,
            if request.subject.is_empty() {
                String::new()
            } else {
                format!(" for {}", request.subject.join(" "))
            }
        ))
    }

    /// The CLI owns the dossier profile reader. The service runs the same
    /// command and passes the envelope through; it does not rebuild the
    /// profile/answer projection.
    /// Phase 10.5: a document spec prompt runs the one CLI changelog and
    /// passes its envelope through. The CLI owns the laws; the service is the
    /// second surface, not a second implementation.
    /// S12 prompt-only inquiries (similarity, choice, circle, river) are
    /// answered by the CLI binary itself, exactly like spec prompts: one
    /// implementation, identical envelopes on both surfaces. Unrecognised
    /// prompts fall through to the reader/library paths below.
    /// S12.3 clarification continuation: the previous assistant turn was a
    /// disconnect receipt naming one missing premise, and the current user
    /// turn answers it with a declarative kind assertion. The re-ask is the
    /// original question preceded by the answer, so the assertion re-enters
    /// as a cited session fact (never lexicon truth) and only an `Unknown`
    /// can convert — a proven answer was never a disconnect to continue.
    fn clarification_continuation(messages: &[Value]) -> Option<String> {
        let last_user = messages
            .iter()
            .rposition(|message| message.get("role").and_then(Value::as_str) == Some("user"))?;
        let answer = messages[last_user].get("content").and_then(Value::as_str)?;
        if answer.contains('?') || rheo_reason::inquiry::parse_kind_assertions(answer).is_empty() {
            return None;
        }
        let assistant = messages[..last_user].iter().rposition(|message| {
            message.get("role").and_then(Value::as_str) == Some("assistant")
        })?;
        let prior = messages[assistant].get("content").and_then(Value::as_str)?;
        let markers = [
            "no admitted kind for",
            "missing distinction is",
            "appears illogical",
            "no admitted property is shared",
        ];
        if !markers.iter().any(|marker| prior.contains(marker)) {
            return None;
        }
        // The original question is the nearest user turn *with a question*
        // before the disconnect: assertion turns carry no `?`, so walking
        // back past them reaches across a clarification chain. Every
        // assertion since that question re-enters together, each still
        // cited at its own turn — a two-premise disconnect resolves over
        // two turns instead of stalling after the first.
        let question_at = (0..assistant).rev().find(|&index| {
            messages[index].get("role").and_then(Value::as_str) == Some("user")
                && messages[index]
                    .get("content")
                    .and_then(Value::as_str)
                    .is_some_and(|content| content.contains('?'))
        })?;
        let question = messages[question_at]["content"].as_str()?;
        let mut assertions: Vec<String> = Vec::new();
        for message in &messages[question_at + 1..=last_user] {
            if message.get("role").and_then(Value::as_str) != Some("user") {
                continue;
            }
            let Some(content) = message.get("content").and_then(Value::as_str) else {
                continue;
            };
            if !rheo_reason::inquiry::parse_kind_assertions(content).is_empty() {
                let text = content.trim().trim_end_matches('.').trim();
                if !text.is_empty() {
                    assertions.push(text.to_string());
                }
            }
        }
        if assertions.is_empty() {
            return None;
        }
        Some(format!("{}. {}", assertions.join(". "), question.trim()))
    }

    fn holon_task_or_distill_answer(&self, user: &str, json: bool) -> Option<Intent> {
        let trimmed = user.trim();
        let model_dir = rheo_host::privacy::model_dir_for(Some(self.host.root()));
        if let Some(outcome) =
            rheo_host::holon_kernel::evaluate(&rheo_host::holon_kernel::TurnInput {
                prompt: trimmed,
                source: None,
                root: self.host.root(),
                model_dir: model_dir.as_deref(),
                party: "serve",
                allow_write: false,
            })
        {
            return Some(if json {
                let mut payload = outcome.payload;
                if let Some(obj) = payload.as_object_mut() {
                    obj.entry("answer".to_string())
                        .or_insert_with(|| json!(outcome.text));
                }
                Intent::Direct(payload)
            } else if outcome.status == "refused" {
                Intent::Refuse(outcome.text)
            } else {
                Intent::Observed(outcome.text)
            });
        }
        if let Some((failure, action, arg, outcome, party)) =
            rheo_host::holon_router::parse_distill_prompt(trimmed)
        {
            let rule =
                rheo_host::holon_router::compile_causal_rule(&failure, &action, &arg, &outcome);
            let model_dir = rheo_host::privacy::model_dir_for(Some(self.host.root()));
            let stage = match rheo_host::holon_router::record_causal_rule(
                self.host.root(),
                model_dir.as_deref(),
                &party,
                &rule,
            ) {
                Ok(Some(rheo_host::privacy::StageOutcome::Promoted(_))) => "promoted",
                Ok(Some(rheo_host::privacy::StageOutcome::Staged)) => "staged",
                Ok(Some(rheo_host::privacy::StageOutcome::AlreadySeen)) => "already_seen",
                Ok(None) => "private_only",
                Err(error) => return Some(Intent::Refuse(format!("distill: {error}"))),
            };
            let text = format!(
                "distilled {} ({}): {} -> {}({}) [{}]",
                rule.key(),
                stage,
                rule.code,
                rule.action_kind,
                rule.action_template,
                rule.postcondition
            );
            return Some(if json {
                Intent::Direct(json!({
                    "status": "ok",
                    "kind": "distill",
                    "key": rule.key(),
                    "code": rule.code,
                    "action_kind": rule.action_kind,
                    "action_template": rule.action_template,
                    "postcondition": rule.postcondition,
                    "stage": stage,
                    "answer": text,
                }))
            } else {
                Intent::Observed(text)
            });
        }
        if (trimmed.contains("- [ ] **") || trimmed.contains("- `[ ]` **"))
            && (trimmed.contains("Falsifier:") || trimmed.contains("Action:"))
        {
            let items = rheo_host::holon_router::parse_tasks_md(trimmed);
            if items.is_empty() {
                return None;
            }
            if items.len() == 1 {
                let first = &items[0];
                let report = rheo_host::holon_router::run_task_item_for_party(
                    self.host.root(),
                    None,
                    first,
                    false,
                    "serve",
                )
                .ok()?;
                let text = format!(
                    "task {} ({}): {}\nfalsifier: {}\nwitness: {}",
                    report.id,
                    report.status,
                    first.title,
                    report.command.as_deref().unwrap_or("none"),
                    report.witness
                );
                return Some(if json {
                    Intent::Direct(json!({
                        "status": report.status,
                        "kind": "task_preview",
                        "id": report.id,
                        "title": first.title,
                        "action": report.action,
                        "command": report.command,
                        "witness": report.witness,
                        "answer": text,
                    }))
                } else {
                    Intent::Observed(text)
                });
            }
            let batch = rheo_host::holon_router::run_task_batch(
                self.host.root(),
                None,
                &items,
                false,
                "serve",
            )
            .ok()?;
            return Some(if json {
                Intent::Direct(json!({
                    "status": "preview",
                    "kind": "task_batch_preview",
                    "passed": batch.passed,
                    "failed": batch.failed,
                    "previewed": batch.previewed,
                    "digest": batch.digest,
                    "reports": batch.reports,
                    "answer": batch.digest,
                }))
            } else {
                Intent::Observed(batch.digest)
            });
        }
        None
    }

    fn writing_answer(
        &self,
        user: &mut String,
        documents: &[Document],
        json: bool,
    ) -> Option<Intent> {
        // A program/code request belongs to the code path, not to the prose
        // shape writer: `write a hello world program in Rust` is not a
        // document shape `hello world program in rust`.
        if rheo_build::code_request(user) {
            return None;
        }
        let normalized = rheo_host::holon_router::NormalizedPrompt::parse(user);
        normalized.requested_shape.as_ref()?;
        let model_dir = if std::env::var_os("RHEO_MODEL_DIR").is_some() {
            None
        } else {
            let candidate = self.host.root().join("models");
            candidate.is_dir().then_some(candidate)
        };
        if !rheo_host::form_writing::should_enter_writing(&normalized, model_dir.as_deref()) {
            let proposal = rheo_host::holon_router::select_surface(
                &normalized,
                &rheo_host::holon_router::RouteContext {
                    has_documents: !documents.is_empty(),
                    has_library: self.host.library_enabled(),
                    has_domain_match: false,
                    ..Default::default()
                },
            );
            if proposal.surface != rheo_host::holon_router::Surface::Writing
                && normalized.canonical != normalized.raw
            {
                *user = normalized.canonical;
            }
            return None;
        }
        let outcome = match rheo_host::form_writing::write_document(
            user,
            model_dir.as_deref(),
            self.host.library_enabled(),
        ) {
            Ok(Some(outcome)) => outcome,
            Ok(None) => return None,
            Err(reason) => {
                let proposal = rheo_host::holon_router::select_surface(
                    &normalized,
                    &rheo_host::holon_router::RouteContext {
                        has_documents: !documents.is_empty(),
                        has_library: self.host.library_enabled(),
                        has_domain_match: false,
                        ..Default::default()
                    },
                );
                if proposal.surface != rheo_host::holon_router::Surface::Writing
                    && normalized.canonical != normalized.raw
                {
                    *user = normalized.canonical;
                    return None;
                }
                return Some(Intent::Refuse(format!("writing: {reason}")));
            }
        };
        // A trailing shape question (`What does X do in 3 paragraphs?`) whose
        // topic has no active domain finding is a library question, not a
        // failed writing plan. Keep explicit write/generate/draft refusals.
        if !outcome.ok
            && outcome.report["reason_code"] == "unknown_topic"
            && (self.reader.is_some()
                || !documents.is_empty()
                || !self.library_text_paths().unwrap_or_default().is_empty())
            && let Some(question) = rheo_reason::form_document::question_without_writing_shape(user)
        {
            *user = question;
            return None;
        }
        Some(if json {
            Intent::Direct(outcome.report)
        } else if outcome.ok {
            Intent::Observed(outcome.text.trim_end().to_string())
        } else {
            Intent::Refuse(outcome.text.trim_end().to_string())
        })
    }

    fn inquiry_answer(&self, user: &str) -> Option<Intent> {
        use rheo_reason::inquiry;
        let recognised = inquiry::parse_essence_question(user).is_some()
            || inquiry::parse_similarity_question(user).is_some()
            || inquiry::parse_attribution_question(user).is_some()
            || inquiry::parse_choice_question(user).is_some()
            || inquiry::parse_circle_question(user).is_some()
            || inquiry::parse_river_question(user).is_some()
            || rheo_reason::logic_question::parse_logic_question(user).is_some();
        if !recognised {
            return None;
        }
        let binary = rheo_binary()?;
        let output = Command::new(binary)
            .arg("ask")
            .arg("--json")
            .arg(user)
            .output()
            .ok()?;
        let value: Value = serde_json::from_slice(&output.stdout).ok()?;
        // Chat content is rendered text, not the wire envelope: the CLI's
        // --json envelope is the machine form (MCP/direct clients), and
        // the rows' detail fields are its human rendering.
        let mut lines: Vec<String> = Vec::new();
        if let Some(rows) = value.get("rows").and_then(Value::as_array) {
            for row in rows {
                let text = row.get("detail").and_then(Value::as_str).unwrap_or("");
                if !text.is_empty() {
                    lines.push(text.to_string());
                }
                let pack = row.get("pack").and_then(Value::as_str).unwrap_or("");
                if !pack.is_empty() {
                    lines.push(format!("basis: pack {pack}"));
                }
                if let Some(spans) = row.get("spans").and_then(Value::as_array)
                    && !spans.is_empty()
                {
                    let spans: Vec<&str> = spans.iter().filter_map(Value::as_str).collect();
                    lines.push(format!("spans: {}", spans.join(", ")));
                }
            }
        }
        if lines.is_empty() {
            let reason = value.get("reason").and_then(Value::as_str).unwrap_or("");
            if !reason.is_empty() {
                lines.push(reason.to_string());
            }
        }
        if let Some(next) = value.get("next").and_then(Value::as_array) {
            for step in next.iter().filter_map(Value::as_str) {
                if !step.is_empty() {
                    lines.push(format!("next: {step}"));
                }
            }
        }
        if lines.is_empty() {
            return None;
        }
        Some(Intent::Observed(lines.join("\n")))
    }

    /// The language gate for a codegen tool call: the adapter table decides,
    /// never a second extension list. Returns the root-relative path the
    /// delegated prompt names. An unsupported language is a tool error
    /// naming the adapter's true capabilities — never a silent no-op.
    fn codegen_gate(
        &self,
        path: &str,
        verb: rheo_code::code_reader::Verb,
    ) -> Result<String, (i32, String)> {
        let adapter = rheo_code::code_reader::adapter_for(std::path::Path::new(path));
        let Some(adapter) = adapter.filter(|adapter| adapter.language.is_some()) else {
            let named = rheo_code::code_reader::adapter_for(std::path::Path::new(path));
            return Err((
                -32602,
                match named {
                    Some(adapter) => format!(
                        "{}; codegen supports Rust (.rs), TypeScript (.ts/.tsx/.js/.jsx/.mjs/.cjs), Python (.py)",
                        adapter.capabilities()
                    ),
                    None => format!(
                        "`{path}` has no code adapter; codegen supports Rust (.rs), TypeScript (.ts/.tsx/.js/.jsx/.mjs/.cjs), Python (.py)"
                    ),
                },
            ));
        };
        if !adapter.has(verb) && verb == rheo_code::code_reader::Verb::Synthesize {
            return Err((
                -32602,
                format!(
                    "{}; codegen supports Rust (.rs), TypeScript (.ts/.tsx/.js/.jsx/.mjs/.cjs), Python (.py)",
                    adapter.capabilities()
                ),
            ));
        }
        let root = self.host.root();
        let candidate = if std::path::Path::new(path).is_absolute() {
            std::path::PathBuf::from(path)
        } else {
            root.join(path)
        };
        // Deepest existing ancestor, canonicalized: the path (new file
        // included) must stay inside the workspace root.
        let root_canonical = root
            .canonicalize()
            .map_err(|error| (-32603, error.to_string()))?;
        let mut existing = candidate.clone();
        let mut tail: Vec<std::ffi::OsString> = Vec::new();
        while !existing.exists() {
            match existing.file_name() {
                Some(name) => {
                    tail.push(name.to_os_string());
                    existing.pop();
                }
                None => break,
            }
        }
        let mut confined = existing
            .canonicalize()
            .map_err(|error| (-32602, format!("`{path}`: {error}")))?;
        if !confined.starts_with(&root_canonical) {
            return Err((-32602, "path is outside the workspace root".to_string()));
        }
        for part in tail.iter().rev() {
            confined.push(part);
        }
        let relative = confined
            .strip_prefix(&root_canonical)
            .map_err(|error| (-32603, error.to_string()))?;
        Ok(relative.display().to_string())
    }

    /// One whole-file or patch write through the shared gate. The CLI prints
    /// the full report JSON (`changed_units`, `checks`, `oracle`, `warnings`,
    /// `next`, receipt summary); the service only forwards arguments and maps
    /// failures to MCP errors.
    fn write_tool(&self, args: &Value) -> Result<Value, (i32, String)> {
        let content = args
            .get("content")
            .and_then(Value::as_str)
            .ok_or_else(|| (-32602, "content is required".to_string()))?;
        let is_patch = content.trim_start().starts_with("diff --git ")
            || content
                .lines()
                .next()
                .is_some_and(|line| line.trim_start().starts_with("--- "));
        let write = args.get("write").and_then(Value::as_bool).unwrap_or(false);
        let root = self.host.root();
        let path = if is_patch {
            None
        } else {
            let raw = args.get("path").and_then(Value::as_str).ok_or_else(|| {
                (
                    -32602,
                    "`path` is required for a whole-file write".to_string(),
                )
            })?;
            let guarded = rheo_tool::policy::guard_path(root, Path::new(raw))
                .map_err(|reason| (-32602, reason))?;
            Some(
                guarded
                    .strip_prefix(root)
                    .unwrap_or(&guarded)
                    .display()
                    .to_string(),
            )
        };
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let proposed = std::env::temp_dir().join(format!(
            "rheo-serve-write-{}-{stamp}.tmp",
            std::process::id()
        ));
        fs::write(&proposed, content).map_err(|error| (-32603, format!("write: {error}")))?;
        let binary =
            rheo_binary().ok_or_else(|| (-32603, "the rheo binary was not found".to_string()))?;
        let mut command = std::process::Command::new(binary);
        command.current_dir(root).arg("heal");
        if is_patch {
            command.arg("--diff").arg(&proposed);
        } else {
            command
                .arg(path.unwrap_or_default())
                .arg("--from")
                .arg(&proposed);
        }
        if write {
            command.arg("--write");
        }
        if let Some(goal) = args.get("goal").and_then(Value::as_str) {
            command.arg("--goal").arg(goal);
        }
        if let Some(intent) = args.get("intent").and_then(Value::as_str) {
            command.arg("--intent").arg(intent);
        }
        if let Some(suite) = args.get("suite").and_then(Value::as_str) {
            command
                .arg("--test")
                .arg(suite)
                .arg("--test-timeout-ms")
                .arg("60000");
        }
        let red_before = args
            .get("red_before")
            .and_then(Value::as_str)
            .unwrap_or("optional");
        if !matches!(red_before, "optional" | "required") {
            return Err((
                -32602,
                format!("`red_before` must be optional or required; got `{red_before}`"),
            ));
        }
        command.arg("--red-before").arg(red_before);
        command.arg("--json");
        let output = command
            .output()
            .map_err(|error| (-32603, format!("the write gate: {error}")))?;
        let _ = fs::remove_file(&proposed);
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if let Ok(mut value) = serde_json::from_str::<Value>(&stdout) {
            if let Some(object) = value.as_object_mut() {
                object
                    .entry("root".to_string())
                    .or_insert_with(|| json!(root.display().to_string()));
            }
            if value.get("status").and_then(Value::as_str) == Some("preview") {
                let report = rheo_host::write_report::from_preview(&value);
                if let Some(object) = value.as_object_mut() {
                    object.insert("report".to_string(), report);
                }
            }
            return Ok(value);
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err((
            -32603,
            if stderr.is_empty() {
                "the write gate produced no output".to_string()
            } else {
                stderr
            },
        ))
    }

    /// One delegated CLI ask (the codegen prompts): stdout is the answer
    /// (preview or applied), a stdout-less failure is the tool error.
    fn run_cli_ask(&self, prompt: &str, apply: bool) -> Result<Value, (i32, String)> {
        let binary =
            rheo_binary().ok_or_else(|| (-32603, "the rheo binary was not found".to_string()))?;
        let root = self.host.root();
        let mut command = std::process::Command::new(binary);
        command.current_dir(root).arg("ask").arg("--root").arg(root);
        if apply {
            command.arg("--yes");
        }
        command.arg("-p").arg(prompt);
        let output = command
            .output()
            .map_err(|error| (-32603, format!("the codegen pass: {error}")))?;
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if text.is_empty() {
            let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err((
                -32603,
                if reason.is_empty() {
                    "the codegen pass produced no output".to_string()
                } else {
                    reason
                },
            ));
        }
        Ok(json!({"apply": apply, "output": text}))
    }

    /// The `check <path>:<fn>` envelope from the CLI binary at the service
    /// root (one checker on every surface). `relative` is root-relative.
    fn cli_check_envelope(&self, relative: &std::path::Path, name: &str) -> Option<Value> {
        let binary = rheo_binary()?;
        let prompt = format!("check {}:{name}", relative.display());
        let output = std::process::Command::new(binary)
            .current_dir(self.host.root())
            .args(["ask", "--json"])
            .arg(prompt)
            .output()
            .ok()?;
        if output.stdout.is_empty() {
            return None;
        }
        serde_json::from_slice(&output.stdout).ok()
    }

    /// `report [<dir>]`: the CLI's read-only project inventory, delegated under
    /// the service root. The JSON mode is the inventory's own JSON; the text
    /// mode is the rendered report. A target outside the root refuses.
    fn report_answer(&self, user: &str, json: bool) -> Option<Intent> {
        let text = user.trim();
        let lower = text.to_ascii_lowercase();
        let target = if lower == "report" {
            "."
        } else {
            let rest = text.get(6..).filter(|_| lower.starts_with("report "))?;
            rest.trim()
        };
        if target.is_empty() {
            return None;
        }
        let root = self.host.root();
        let candidate = if Path::new(target).is_absolute() {
            PathBuf::from(target)
        } else {
            root.join(target)
        };
        let canonical = candidate.canonicalize().ok()?;
        let root_canonical = root.canonicalize().ok()?;
        if !canonical.starts_with(&root_canonical) || !canonical.is_dir() {
            return Some(Intent::Refuse(format!(
                "report: `{target}` is not a directory under the workspace root"
            )));
        }
        let relative = canonical.strip_prefix(&root_canonical).ok()?;
        let target = if relative.as_os_str().is_empty() {
            ".".to_string()
        } else {
            format!("./{}", relative.display())
        };
        let binary = rheo_binary()?;
        let mut command = std::process::Command::new(binary);
        command.current_dir(root).arg("ask");
        if json {
            command.arg("--json");
        }
        let output = command.arg(format!("report {target}")).output().ok()?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if json {
            let value = serde_json::from_str(&stdout).ok()?;
            return Some(Intent::Direct(value));
        }
        if stdout.is_empty() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Some(Intent::Refuse(if stderr.is_empty() {
                "report: no output".to_string()
            } else {
                stderr
            }));
        }
        Some(Intent::Observed(stdout))
    }

    /// `check <path>:<fn>` delegated to the CLI binary under the service
    /// root (one checker, identical envelopes on every surface). Only a
    /// path naming a real file inside the root is delegated; anything else
    /// falls through to the ordinary routes.
    fn check_answer(&self, user: &str) -> Option<Intent> {
        let trimmed = user.trim();
        if !trimmed.to_ascii_lowercase().starts_with("check ") {
            return None;
        }
        let rest = trimmed.get(6..)?.trim();
        if rest.starts_with("--") {
            return None;
        }
        let (file_part, name) = rest.rsplit_once(':')?;
        let name = name.trim();
        if name.is_empty()
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '#'))
        {
            return None;
        }
        let root = self.host.root();
        let candidate = root.join(file_part.trim());
        let canonical = candidate.canonicalize().ok()?;
        let root_canonical = root.canonicalize().ok()?;
        if !canonical.starts_with(&root_canonical) || !canonical.is_file() {
            return None;
        }
        let relative = canonical.strip_prefix(&root_canonical).ok()?;
        let value = self.cli_check_envelope(relative, name)?;
        let lines = check_lines(&value);
        if lines.is_empty() {
            return None;
        }
        Some(Intent::Observed(lines.join("\n")))
    }

    /// `check <attachment>:<fn>`: the CLI's checker over the uploaded code
    /// document, in the scratch crate that holds it. Every citation is
    /// rewritten from the scratch path to the attachment's own name; a
    /// refused contract is the envelope, not a missing answer.
    fn attached_check_answer(
        &self,
        user: &str,
        documents: &[Document],
        json: bool,
    ) -> Option<Intent> {
        let trimmed = user.trim();
        if !trimmed.to_ascii_lowercase().starts_with("check ") {
            return None;
        }
        let rest = trimmed.get(6..)?.trim();
        if rest.starts_with("--") {
            return None;
        }
        let (file_part, name) = rest.rsplit_once(':')?;
        let name = name.trim();
        if name.is_empty()
            || !name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '#'))
        {
            return None;
        }
        let code: Vec<&Document> = documents.iter().filter(|d| is_code_document(d)).collect();
        let document = code_document(file_part.trim(), &code)?;
        let paths = self.upload_paths(std::slice::from_ref(document)).ok()?;
        let path = paths.first()?;
        // The upload path is `<crate>/src/docN.<ext>`; the crate root is the
        // directory the manifest sits in.
        let crate_root = path.parent()?.parent()?;
        let relative = path.strip_prefix(crate_root).ok()?;
        let binary = rheo_binary()?;
        let output = std::process::Command::new(binary)
            .current_dir(crate_root)
            .args(["ask", "--json"])
            .arg(format!("check {}:{name}", relative.display()))
            .output()
            .ok()?;
        if output.stdout.is_empty() {
            return None;
        }
        let mut value: Value = serde_json::from_slice(&output.stdout).ok()?;
        let scratch = relative.display().to_string();
        rewrite_json_strings(&mut value, &scratch, &document.name);
        let absolute = path.display().to_string();
        rewrite_json_strings(&mut value, &absolute, &document.name);
        if json {
            return Some(Intent::Direct(value));
        }
        let lines = check_lines(&value);
        if lines.is_empty() {
            return None;
        }
        Some(Intent::Observed(lines.join("\n")))
    }

    /// `add a function named ... to <path>`: the CLI's own codegen, previewed
    /// unless the prompt asks for a write. The applied envelope carries the
    /// behavior oracle, so the service and the CLI cannot disagree about the
    /// suite. An update stays the read-only proposal below.
    fn codegen_answer(&self, user: &str, json: bool) -> Option<Intent> {
        let text = user.trim();
        let lower = text.to_ascii_lowercase();
        // Only the add shapes: the service's update shape is the read-only
        // proposal below (the derived body and test; the client applies the
        // splice), so a chat update never writes.
        let codegen =
            lower.starts_with("add a function named ") || lower.starts_with("add function ");
        if !codegen {
            return None;
        }
        let apply =
            wants_write(text) || ["apply the change"].iter().any(|word| lower.contains(word));
        let prompt = strip_write_suffix(text);
        let binary = rheo_binary()?;
        let mut command = std::process::Command::new(binary);
        command
            .current_dir(self.host.root())
            .arg("ask")
            .arg("--root")
            .arg(self.host.root())
            .args(["--json", "-p"])
            .arg(&prompt);
        if apply {
            command.arg("--yes");
        }
        let output = command.output().ok()?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if let Ok(value) = serde_json::from_str::<Value>(&stdout) {
            if json {
                return Some(Intent::Direct(value));
            }
            return Some(Intent::Observed(codegen_text(&value)));
        }
        // The update path prints a plan on stdout, or the failing crate suite on
        // stderr. A failed suite has already restored the source; the failure
        // is the oracle's refusal, never a silent write.
        let text = if stdout.is_empty() { stderr } else { stdout };
        if text.is_empty() {
            return None;
        }
        let refused = output.status.code() != Some(0);
        if json {
            let mut value = json!({
                "status": if refused { "refused" } else { "supported" },
                "kind": "codegen",
                "answer": text,
            });
            if text.contains("re-run with --yes") {
                value["next"] = json!(["--yes"]);
            }
            return Some(Intent::Direct(value));
        }
        if refused {
            return Some(Intent::Refuse(text));
        }
        Some(Intent::Observed(text))
    }

    fn spec_answer(&self, user: &str) -> Option<Intent> {
        // `check` is the verifier's verb; the spec route must not read its
        // certificate path as a document target.
        if user.trim().to_ascii_lowercase().starts_with("check ") {
            return None;
        }
        let root = self.host.root();
        let rheo_effect::request::SpecResolution::Resolved(request) =
            rheo_effect::request::resolve_spec(user, root)
        else {
            return None;
        };
        let rheo_effect::request::SpecSource::Document(_) = request.spec else {
            return None;
        };
        let binary = rheo_binary()?;
        let output = std::process::Command::new(binary)
            .arg("ask")
            .arg("--root")
            .arg(root)
            .arg("--json")
            .arg(user)
            .output()
            .ok()?;
        if let Ok(value) = serde_json::from_slice::<Value>(&output.stdout) {
            return Some(Intent::Direct(value));
        }
        Some(Intent::Refuse(format!(
            "proposal: {}",
            String::from_utf8_lossy(&output.stderr)
        )))
    }

    fn profile_answer(
        &self,
        question: &str,
        documents: &[Document],
        target: Option<&Path>,
        json: bool,
    ) -> Result<String, (String, String)> {
        let question = question.trim();
        if question.is_empty() {
            return Err(("empty question".to_string(), "ask a question".to_string()));
        }
        let dir = self.profile_dir().map_err(|reason| {
            (
                reason,
                "pass `--profile <dir>` with a profile.tsv".to_string(),
            )
        })?;
        let paths = match (documents.is_empty(), self.reader.as_deref(), target) {
            (false, _, _) => self.upload_paths(documents),
            (true, Some(reader), _) => self.reader_paths(reader),
            (true, None, Some(path)) => Ok(vec![path.to_path_buf()]),
            (true, None, None) => {
                return Err((
                    "no document named; pass `--reader NAME` or attach a file".to_string(),
                    "start `rheo-serve --reader NAME --profile DIR`".to_string(),
                ));
            }
        }
        .map_err(|reason| (reason, "name a readable document".to_string()))?;
        if paths.len() != 1 {
            return Err((
                format!(
                    "a profile answers one document; {} are in scope",
                    paths.len()
                ),
                "attach one document or ask one document at a time".to_string(),
            ));
        }
        let binary = rheo_binary().ok_or_else(|| {
            (
                "cannot find `rheo`; build the workspace or set RHEO_BIN".to_string(),
                "cargo build -p rheo-cli, or set RHEO_BIN".to_string(),
            )
        })?;
        let _guard = self.reader_lock.lock().map_err(|_| {
            (
                "profile lock poisoned".to_string(),
                "restart the service".to_string(),
            )
        })?;
        let mut command = Command::new(binary);
        command.current_dir(self.host.root());
        command
            .arg("ask")
            .arg(&paths[0])
            .arg(question)
            .arg("--profile")
            .arg(&dir);
        if json {
            command.arg("--json");
        }
        let output = run_bounded(command, reader_timeout(), "rheo ask").map_err(|error| {
            (
                error,
                "cargo build -p rheo-cli, or set RHEO_BIN".to_string(),
            )
        })?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !stdout.is_empty() {
            if json && serde_json::from_str::<Value>(&stdout).is_err() {
                return Err((
                    "the profile answer is not one JSON envelope".to_string(),
                    "run the same question with `rheo ask --json`".to_string(),
                ));
            }
            return Ok(stdout);
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let reason = if stderr.is_empty() {
            format!("rheo ask exited with {}", output.status)
        } else {
            stderr
        };
        Err((reason, "run the same question with `rheo ask`".to_string()))
    }

    fn profile_dir(&self) -> Result<PathBuf, String> {
        let Some(dir) = self.profile.as_deref() else {
            return Err("no `--profile` directory".to_string());
        };
        let path = Path::new(dir);
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            self.host.root().join(path)
        };
        if !path.join("profile.tsv").is_file() {
            return Err(format!("{}: no profile.tsv", path.display()));
        }
        Ok(path)
    }

    /// A profile failure is an envelope with `next`, or a named text refusal.
    fn profile_refusal(
        &self,
        target: Option<String>,
        reason: &str,
        next: &str,
        json: bool,
    ) -> Intent {
        if json {
            let source = rheo_effect::Basis::Explicit {
                target: target.clone().unwrap_or_default(),
            };
            let envelope = rheo_effect::Envelope::refused(
                target,
                source,
                "profile_failed",
                reason,
                rheo_effect::Next::command(next),
            );
            Intent::Observed(envelope.render())
        } else {
            Intent::Refuse(format!("profile: {reason}; next: {next}"))
        }
    }

    /// The one `rheo-read --ask` command. Both the answer path and the test
    /// use it, so the persistent cache flag cannot drift out of one of them.
    #[allow(clippy::too_many_arguments)]
    fn reader_command(
        &self,
        reader: &Path,
        question: &str,
        paths: &[std::path::PathBuf],
        wordnet: &Path,
        verbnet: Option<&Path>,
        json: bool,
        library_entry: Option<&str>,
    ) -> Command {
        let mut command = Command::new(reader);
        rheo_effect::reader_contract(&mut command);
        command.arg("--ask");
        if json {
            command.arg("--json");
        }
        if paths.len() == 1 {
            command.arg("--text").arg(&paths[0]);
        } else {
            for path in paths {
                command.arg("--scope-text").arg(path);
            }
            command.arg("--any");
        }
        command
            .arg("--question")
            .arg(question)
            .arg("--wordnet")
            .arg(wordnet)
            // The same persistent reader cache as the compact path: the
            // second question on a book is a ledger hit.
            .arg("--cache")
            .arg(self.reader_cache());
        if let Some(verbnet) = verbnet {
            command.arg("--verbnet").arg(verbnet);
        }
        if let Some(entry) = library_entry {
            command.env("RHEO_LIBRARY_ENTRY", entry);
        }
        command
    }

    /// Answer a prose question over an attached document with the CLI's
    /// reader, mapping the wire envelope to the clean chat reply.
    ///
    /// Primary authority is always the attached document(s) (citing user
    /// filenames, never internal cache paths). When the global library is
    /// enabled and the primary answer attests concrete claims, a bounded
    /// secondary cross-check notes any explicit shared-proposition
    /// `(subject, predicate)` corroboration or contradiction as a labelled
    /// `cross-reference (global library)` line — never overwriting the primary
    /// verdict and never leaking unrelated documents on a miss.
    fn attached_prose_answer(
        &self,
        prompt: &str,
        documents: &[Document],
        json: bool,
    ) -> Option<Intent> {
        let document = documents.first()?;
        if is_code_document(document) {
            return None;
        }
        // 1. Multi-document structural diff over two or more attached prose
        // documents when the prompt asks what changed or differs.
        if documents.len() >= 2 && is_document_diff_question(prompt) {
            return Some(two_doc_structural_diff(documents, json));
        }
        // 2. Attribution-tier resolution when a single attached document mixes
        // attributed speech (`claimed`/`said`/`alleged`) with directly observed
        // statements (`observed`/`measured`/`verified`).
        if documents.len() == 1
            && let Some(intent) = attribution_tier_answer(prompt, document, json)
        {
            return Some(intent);
        }
        let question = question_without_document(prompt, documents);
        let cache_dir = self.host.cache_dir();
        match self.reader_answer(&document.name, &question, documents, None, json, None) {
            Ok(answer) if json => {
                let value: Value = serde_json::from_str(&answer).unwrap_or(Value::Null);
                let (raw_text, cites) = reader_envelope_view(&value);
                let mut text = mask_upload_paths(&raw_text, documents, cache_dir);
                let is_ok = value.get("status").and_then(Value::as_str) == Some("ok");
                let status = if is_ok { "supported" } else { "refused" };
                let cites: Vec<String> = if cites.is_empty() {
                    vec![document.name.clone()]
                } else {
                    cites
                        .into_iter()
                        .map(|cite| {
                            let masked = mask_upload_paths(&cite, documents, cache_dir);
                            if masked.contains("/cache/") || masked.contains("\\cache\\") {
                                document.name.clone()
                            } else {
                                masked
                            }
                        })
                        .collect()
                };
                let cross_refs = if is_ok && !reader_unattested(&text) {
                    self.global_library_cross_references(&text, documents)
                } else {
                    Vec::new()
                };
                if !cross_refs.is_empty() {
                    text.push('\n');
                    text.push_str(&cross_refs.join("\n"));
                }
                let mut payload = json!({
                    "status": status,
                    "answer": text,
                    "cites": cites,
                    "source": {"kind": "explicit", "target": document.name},
                });
                if !cross_refs.is_empty() {
                    payload["cross_references"] = json!(cross_refs);
                }
                Some(Intent::Direct(payload))
            }
            Ok(answer) => {
                let mut masked = mask_upload_paths(&answer, documents, cache_dir);
                if !reader_unattested(&masked) {
                    let cross_refs = self.global_library_cross_references(&masked, documents);
                    if !cross_refs.is_empty() {
                        masked.push('\n');
                        masked.push_str(&cross_refs.join("\n"));
                    }
                }
                Some(Intent::Observed(format!(
                    "source: {}\n{masked}",
                    document.name
                )))
            }
            Err(error) => Some(Intent::Refuse(format!(
                "reader: {}",
                mask_upload_paths(&error, documents, cache_dir)
            ))),
        }
    }

    /// Bounded secondary cross-check against enabled global library text
    /// documents. Returns explicitly labelled two-span receipts only when a
    /// library sentence shares both a normalized subject AND predicate/value
    /// with an attested claim in the primary answer (never leaking unrelated
    /// books on a miss).
    fn global_library_cross_references(
        &self,
        primary_answer: &str,
        documents: &[Document],
    ) -> Vec<String> {
        let Ok(paths) = self.library_text_paths() else {
            return Vec::new();
        };
        if paths.is_empty() {
            return Vec::new();
        }
        let attached_names: std::collections::BTreeSet<String> = documents
            .iter()
            .map(|doc| {
                Path::new(&doc.name)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(&doc.name)
                    .to_ascii_lowercase()
            })
            .collect();
        let claims = extract_cross_check_claims(primary_answer);
        if claims.is_empty() {
            return Vec::new();
        }
        const MAX_LIBRARY_FILE_BYTES: u64 = 4 * 1024 * 1024;
        const MAX_CROSS_REFS: usize = 3;
        const MAX_CROSS_CHECK_MS: u128 = 300;
        let started = std::time::Instant::now();
        let mut refs = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for path in paths {
            if refs.len() >= MAX_CROSS_REFS || started.elapsed().as_millis() >= MAX_CROSS_CHECK_MS {
                break;
            }
            let book_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("library");
            if attached_names.contains(&book_name.to_ascii_lowercase()) {
                continue;
            }
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            if meta.len() > MAX_LIBRARY_FILE_BYTES {
                continue;
            }
            let Ok(body) = fs::read_to_string(&path) else {
                continue;
            };
            let body_lower = body.to_ascii_lowercase();
            for claim in &claims {
                if refs.len() >= MAX_CROSS_REFS {
                    break;
                }
                // Fast pre-filter: require subject AND predicate tokens in the file.
                if !body_lower.contains(&claim.subject) || !body_lower.contains(&claim.predicate) {
                    continue;
                }
                for sentence in rheo_read::reader::sentences(&body) {
                    if let Some(relation) = compare_claim_to_sentence(claim, &sentence) {
                        let compact = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
                        let snippet: String = compact.chars().take(180).collect();
                        let key = (book_name.to_string(), snippet.clone());
                        if seen.insert(key) {
                            refs.push(format!(
                                "cross-reference (global library): {relation} — {book_name}: \"{snippet}\""
                            ));
                            break;
                        }
                    }
                }
            }
        }
        refs
    }

    /// A normal prompt goes to the same reader the CLI uses (`rheo-read`).
    /// The exact JSON and tool paths win before this is reached.
    fn reader_answer(
        &self,
        source: &str,
        question: &str,
        documents: &[Document],
        target: Option<&Path>,
        json: bool,
        library_entry: Option<&str>,
    ) -> Result<String, String> {
        let paths = if !documents.is_empty() {
            self.upload_paths(documents)?
        } else if let Some(path) = target {
            vec![path.to_path_buf()]
        } else {
            self.reader_paths(source)?
        };
        self.reader_answer_paths(&paths, question, documents, json, library_entry)
    }

    /// Every readable text resource in the global library, in entry order.
    ///
    /// The default scope when no reader is configured: the library is a
    /// document set, not a single ranked winner. A PDF without a text mirror
    /// is not a readable resource and is skipped.
    fn library_text_paths(&self) -> Result<Vec<PathBuf>, String> {
        if !self.host.library_enabled() {
            return Ok(Vec::new());
        }
        let entries = rheo_library::enumerate().map_err(|error| format!("library: {error}"))?;
        let mut paths = Vec::new();
        for entry in entries {
            match entry.kind {
                rheo_library::EntryKind::File if rheo_library::is_text_path(&entry.path) => {
                    paths.push(entry.path);
                }
                rheo_library::EntryKind::Folder => paths.extend(
                    entry
                        .docs
                        .iter()
                        .filter(|doc| doc.is_text)
                        .map(|doc| doc.text_path.clone()),
                ),
                _ => {}
            }
        }
        Ok(paths)
    }

    /// Run the reader over resolved paths.
    fn reader_answer_paths(
        &self,
        paths: &[PathBuf],
        question: &str,
        documents: &[Document],
        json: bool,
        library_entry: Option<&str>,
    ) -> Result<String, String> {
        let question = question.trim();
        if question.is_empty() {
            return Err("empty question".to_string());
        }
        let reader = reader_binary().ok_or_else(|| {
            "cannot find `rheo-read`; build the workspace or set RHEO_READ_BIN".to_string()
        })?;
        let (wordnet, verbnet) =
            find_lexicons().ok_or_else(|| "no WordNet found; set RHEO_LEXICONS".to_string())?;
        // One reader at a time: the index cache is file-backed.
        let _guard = self
            .reader_lock
            .lock()
            .map_err(|_| "reader lock poisoned".to_string())?;
        let command = self.reader_command(
            &reader,
            question,
            paths,
            &wordnet,
            verbnet.as_deref(),
            json,
            library_entry,
        );
        let output = run_bounded(command, reader_timeout(), "rheo-read")?;
        drop(_guard);
        if let Some(problem) = rheo_effect::stale_reader(&String::from_utf8_lossy(&output.stderr)) {
            return Err(problem);
        }
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !stdout.is_empty() {
            // Only fall back to `--term` (single-word occurrence grep) when the
            // prompt explicitly asks where a term appears/occurs. Otherwise a
            // single generic word (`patients`, `study`, `trial`, `employment`)
            // hijacks a clean `unknown:`/`refused:` reply with an unrelated line
            // or the document title (for example answering a pediatric dosage
            // question with an adult-enrollment sentence).
            let q_lower = question.to_ascii_lowercase();
            let asks_term_occurrence = [
                "mention",
                "mentions",
                "occur",
                "occurs",
                "appear",
                "appears",
                "where in",
                "find the word",
                "find the term",
            ]
            .iter()
            .any(|cue| q_lower.contains(cue));
            if !json
                && asks_term_occurrence
                && (stdout.starts_with("unknown:")
                    || stdout.starts_with("no:")
                    || stdout.starts_with("refused:"))
                && !documents.is_empty()
            {
                for document in documents {
                    if let Some(view) = self.term_answer(document, question) {
                        return Ok(view);
                    }
                }
            }
            return Ok(stdout);
        }
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if !stderr.is_empty() {
            return Err(stderr);
        }
        Err(format!("rheo-read exited with {}", output.status))
    }

    /// A PDF region is a layout view: the existing PDF pipeline in layout mode,
    /// then `rheo-read --region`. No body keyword search and no resume branch.
    fn region_answer(&self, document: &Document, question: &str) -> Option<String> {
        self.layout_answer(document, question, "--region", "region:")
    }

    /// A term occurrence is the fallback for a yes/no question the prose reader
    /// cannot witness. The line is quoted; the service does not infer "knows".
    fn term_answer(&self, document: &Document, question: &str) -> Option<String> {
        self.layout_answer(document, question, "--term", "term:")
    }

    fn layout_answer(
        &self,
        document: &Document,
        question: &str,
        mode: &str,
        prefix: &str,
    ) -> Option<String> {
        let name = document.name.as_str();
        if !name.to_lowercase().ends_with(".pdf") {
            return None;
        }
        let path = self.host.root().join(name);
        if !path.is_file() {
            return None;
        }
        let _guard = self.reader_lock.lock().ok()?;
        let layout = match self.host.layout_document(path.to_str()?, false) {
            Ok(layout) => layout,
            Err(error) => {
                if std::env::var_os("RHEO_SERVE_DEBUG").is_some() {
                    eprintln!("layout: {error}");
                }
                return None;
            }
        };
        let reader = reader_binary()?;
        let dir = self.host.cache_dir().join("reader");
        fs::create_dir_all(&dir).ok()?;
        let layout_path = dir.join("region.layout.txt");
        fs::write(&layout_path, layout).ok()?;
        let mut command = Command::new(reader);
        rheo_effect::reader_contract(&mut command);
        command
            .arg(mode)
            .arg("--layout")
            .arg(&layout_path)
            .arg("--source")
            .arg(name)
            .arg("--question")
            .arg(question);
        let output = run_bounded(command, reader_timeout(), "rheo-read").ok()?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        stdout.starts_with(prefix).then_some(stdout)
    }

    fn reader_paths(&self, source: &str) -> Result<Vec<PathBuf>, String> {
        let path = self.host.root().join(source);
        if path.is_file() {
            return Ok(vec![path]);
        }
        let entries = rheo_library::enumerate().map_err(|error| format!("library: {error}"))?;
        let entry = entries
            .iter()
            .find(|entry| entry.name == source)
            .or_else(|| {
                entries
                    .iter()
                    .find(|entry| entry.name.eq_ignore_ascii_case(source))
            })
            .ok_or_else(|| format!("no library entry named `{source}`"))?;
        let paths: Vec<PathBuf> = match entry.kind {
            rheo_library::EntryKind::File => vec![entry.path.clone()],
            rheo_library::EntryKind::Folder => entry
                .docs
                .iter()
                .filter(|doc| doc.is_text)
                .map(|doc| doc.text_path.clone())
                .collect(),
        };
        if paths.is_empty() {
            return Err(format!("library entry `{source}` has no text documents"));
        }
        Ok(paths)
    }

    fn workspace_path(&self, root: &Path, relative: &str) -> Result<PathBuf, (i32, String)> {
        let root = root
            .canonicalize()
            .map_err(|error| (-32603, format!("{}: {error}", root.display())))?;
        let candidate = root.join(relative);
        let path = candidate
            .canonicalize()
            .map_err(|error| (-32602, format!("{relative}: {error}")))?;
        if !path.starts_with(&root) {
            return Err((-32602, format!("`{relative}` escapes the workspace root")));
        }
        Ok(path)
    }

    fn upload_paths(&self, documents: &[Document]) -> Result<Vec<PathBuf>, String> {
        let dir = self.host.cache_dir().join("reader");
        fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let mut paths = Vec::new();
        for (index, document) in documents.iter().enumerate() {
            let extension = Path::new(&document.name)
                .extension()
                .and_then(|extension| extension.to_str())
                .filter(|extension| extension.len() <= 5)
                .unwrap_or("txt");
            // A code upload is previewed by its adapter, so it needs a scratch
            // manifest above it: a crate for Rust, a package for TS/Python.
            let path = match extension {
                "rs" => {
                    let manifest = dir.join("Cargo.toml");
                    if !manifest.exists() {
                        fs::write(
                            &manifest,
                            "[package]\nname = \"rheo-upload\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[workspace]\n",
                        )
                        .map_err(|error| format!("{}: {error}", manifest.display()))?;
                    }
                    let src = dir.join("src");
                    fs::create_dir_all(&src)
                        .map_err(|error| format!("{}: {error}", src.display()))?;
                    src.join(format!("doc{index}.{extension}"))
                }
                "ts" | "tsx" => {
                    let manifest = dir.join("package.json");
                    if !manifest.exists() {
                        fs::write(
                            &manifest,
                            "{\"name\":\"rheo-upload\",\"type\":\"module\"}\n",
                        )
                        .map_err(|error| format!("{}: {error}", manifest.display()))?;
                    }
                    let src = dir.join("src");
                    fs::create_dir_all(&src)
                        .map_err(|error| format!("{}: {error}", src.display()))?;
                    src.join(format!("doc{index}.{extension}"))
                }
                "py" => {
                    let manifest = dir.join("pyproject.toml");
                    if !manifest.exists() {
                        fs::write(
                            &manifest,
                            "[project]\nname = \"rheo-upload\"\nversion = \"0.0.0\"\n",
                        )
                        .map_err(|error| format!("{}: {error}", manifest.display()))?;
                    }
                    dir.join(format!("doc{index}.{extension}"))
                }
                _ => dir.join(format!("doc{index}.{extension}")),
            };
            fs::write(&path, &document.text)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            paths.push(path);
        }
        Ok(paths)
    }

    fn mcp(&self, request: &Request) -> Reply {
        let body: Value = match serde_json::from_slice(&request.body) {
            Ok(value) => value,
            Err(error) => {
                return jsonrpc_error(Value::Null, -32700, &format!("parse error: {error}"));
            }
        };
        if body.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return jsonrpc_error(Value::Null, -32600, "jsonrpc must be 2.0");
        }
        let id = body.get("id").cloned().unwrap_or(Value::Null);
        let Some(method) = body.get("method").and_then(Value::as_str) else {
            return jsonrpc_error(id, -32600, "missing method");
        };
        let params = body.get("params").cloned().unwrap_or_else(|| json!({}));
        if id.is_null() {
            return Reply::Empty(202);
        }
        let result = match method {
            "initialize" => Ok(json!({
                "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or("2025-06-18"),
                "capabilities": {"tools": {}, "resources": {}},
                "serverInfo": {"name": "rheo", "version": env!("CARGO_PKG_VERSION")},
                "instructions": "Call rheo-help once for the compact guide. Start with rheo_read and rheo_grep (content/matches plus outline, contracts, hashes and next calls), then rheo_contract_check/rheo_query/rheo_build; preview writes with rheo_write, rheo_add_function, or rheo_modify_function (apply=true writes through the gate).",
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": self.mcp_tool_definitions()})),
            "tools/call" => self.call_tool(&params),
            "resources/list" => self.list_resources(),
            "resources/read" => self.read_resource(&params),
            "resources/templates/list" => Ok(json!({"resourceTemplates": []})),
            "prompts/list" => Ok(json!({"prompts": []})),
            _ => Err((-32601, format!("method not found: {method}"))),
        };
        match result {
            Ok(result) => Reply::Json(200, json!({"jsonrpc":"2.0","id":id,"result":result})),
            Err((code, message)) => jsonrpc_error(id, code, &message),
        }
    }

    /// The `/mcp` tools/list: the native engine tools plus every discovered
    /// `server__tool` row. A resource method is never a tool.
    fn mcp_tool_definitions(&self) -> Value {
        let mut tools = tool_definitions();
        let Ok(registry) = self.mcp.lock() else {
            return tools;
        };
        let Some(array) = tools.as_array_mut() else {
            return tools;
        };
        for spec in registry.catalog().specs() {
            if spec.origin != rheo_tool::Origin::Mcp
                || spec.name == rheo_tool::RESOURCES_LIST
                || spec.name.starts_with("resources/")
            {
                continue;
            }
            array.push(json!({
                "name": spec.name,
                "description": spec.description,
                "inputSchema": spec.schema.clone(),
            }));
        }
        tools
    }

    /// The server and tool a namespaced MCP name resolves to, if it is one.
    fn mcp_lookup(&self, name: &str) -> Option<(String, String)> {
        let registry = self.mcp.lock().ok()?;
        let spec = registry.catalog().get(name).ok()?;
        if spec.origin != rheo_tool::Origin::Mcp {
            return None;
        }
        let (server, tool) = name.split_once("__")?;
        Some((server.to_string(), tool.to_string()))
    }

    /// One reserved MCP call. The server's result is already the MCP
    /// `content` shape, so it is returned as-is, never double-wrapped.
    fn call_mcp_tool(
        &self,
        name: &str,
        server: &str,
        tool: &str,
        arguments: &Value,
    ) -> Result<Value, (i32, String)> {
        let mut registry = self
            .mcp
            .lock()
            .map_err(|_| (-32603, "mcp: registry lock poisoned".to_string()))?;
        let budget = registry
            .reserve(vec![rheo_tool::mcp::Lookup {
                server: server.to_string(),
                tool: tool.to_string(),
                importance: rheo_tool::mcp::Importance::Primary,
            }])
            .map_err(|error| (-32602, error))?;
        registry
            .call(&budget, name, arguments)
            .map_err(|error| (-32603, error))
    }

    fn call_tool(&self, params: &Value) -> Result<Value, (i32, String)> {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Err((-32602, "missing tool name".to_string()));
        };
        if name == "resources/list" || name.starts_with("resources/") {
            return Err((
                -32602,
                format!("resource_not_callable: `{name}` is not a tool"),
            ));
        }
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if tool_base(name) == TOOL_RHEO_HELP {
            let full = args.get("full").and_then(Value::as_bool).unwrap_or(false);
            let text = if full {
                rheo_host::readme_text()
            } else {
                rheo_host::mcp_guide()
            };
            return Ok(json!({
                "content": [{"type": "text", "text": text.clone()}],
                "structuredContent": {
                    "status": "ok",
                    "operation": TOOL_RHEO_HELP,
                    "chars": text.len(),
                    "is_error": false,
                    "full": full,
                    "text": text
                },
                "isError": false
            }));
        }
        if let Some((server, tool)) = self.mcp_lookup(name) {
            return self.call_mcp_tool(name, &server, &tool, &args);
        }
        let result = match tool_base(name) {
            TOOL_QUERY => {
                let program = args
                    .get("program")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let program = match program {
                    Some(program) => program,
                    None => {
                        let path = args
                            .get("program_path")
                            .and_then(Value::as_str)
                            .ok_or_else(|| {
                                (-32602, "program or program_path is required".to_string())
                            })?;
                        self.read_program(path).map_err(|error| (-32602, error))?
                    }
                };
                let query = args
                    .get("query")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "query is required".to_string()))?;
                let as_of = args.get("as_of").and_then(Value::as_str);
                let proof = args.get("proof").and_then(Value::as_bool).unwrap_or(false);
                self.query(&program, query, as_of, proof)
                    .map(|(value, _)| value)
                    .map_err(|error| (-32603, error))
            }
            TOOL_CHECK => {
                let path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "path is required".to_string()))?;
                self.check(path)
                    .map(|_| json!({"status":"valid"}))
                    .map_err(|error| (-32603, error))
            }
            TOOL_CONTRACT => {
                let path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "path is required".to_string()))?;
                let name = args
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "name is required".to_string()))?;
                let root = self.host.root();
                let candidate = root.join(path);
                let canonical = candidate
                    .canonicalize()
                    .map_err(|_| (-32602, format!("`{path}` is not a file in the workspace")))?;
                let root_canonical = root
                    .canonicalize()
                    .map_err(|error| (-32603, error.to_string()))?;
                if !canonical.starts_with(&root_canonical) || !canonical.is_file() {
                    return Err((-32602, "path is outside the workspace root".to_string()));
                }
                let relative = canonical
                    .strip_prefix(&root_canonical)
                    .map_err(|error| (-32603, error.to_string()))?;
                self.cli_check_envelope(relative, name)
                    .ok_or_else(|| (-32603, "the check pass produced no envelope".to_string()))
            }
            TOOL_ADD_FN => {
                let path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "path is required".to_string()))?;
                let name = args
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "name is required".to_string()))?;
                let mechanism = args
                    .get("mechanism")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "mechanism is required".to_string()))?;
                let signature = args.get("signature").and_then(Value::as_str).unwrap_or("");
                let apply = args.get("apply").and_then(Value::as_bool).unwrap_or(false);
                let relative = self.codegen_gate(path, rheo_code::code_reader::Verb::Synthesize)?;
                let mechanism = match mechanism.strip_prefix("return ") {
                    Some(rest) => format!("returns {rest}"),
                    None => mechanism.to_string(),
                };
                let prompt = format!(
                    "add a function named {name}{signature} that {mechanism} to {relative}"
                );
                self.run_cli_ask(&prompt, apply)
            }
            TOOL_MODIFY_FN => {
                let path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "path is required".to_string()))?;
                let name = args
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "name is required".to_string()))?;
                let mechanism = args
                    .get("mechanism")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "mechanism is required".to_string()))?;
                let apply = args.get("apply").and_then(Value::as_bool).unwrap_or(false);
                let relative = self.codegen_gate(path, rheo_code::code_reader::Verb::Synthesize)?;
                let prompt = format!("update function {name} in {relative} to {mechanism}");
                self.run_cli_ask(&prompt, apply)
            }
            TOOL_WRITE => self.write_tool(&args),
            TOOL_PLAN => {
                let prompt = args
                    .get("prompt")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "prompt is required".to_string()))?;
                self.plan_bash(prompt).map_err(|error| (-32603, error))
            }
            TOOL_BUILD => {
                let prompt = args
                    .get("prompt")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "prompt is required".to_string()))?;
                let document = args.get("document").and_then(Value::as_str);
                let mut request = rheo_build::parse_request(prompt)
                    .map_err(|error| (-32603, error))?
                    .ok_or_else(|| (-32602, "not a construction request".to_string()))?;
                if request.source.needs_scope() {
                    let documents: Vec<String> = document.map(str::to_string).into_iter().collect();
                    rheo_build::bind_scope(&mut request, &documents)
                        .map_err(|error| (-32602, error))?;
                }
                let data = match &request.source {
                    rheo_build::SourceSpec::Literal => rheo_build::SourceData::default(),
                    rheo_build::SourceSpec::Pages { path, .. }
                    | rheo_build::SourceSpec::Sections { path } => {
                        let path = path
                            .as_deref()
                            .ok_or_else(|| (-32603, "the source needs a document".to_string()))?;
                        let document = self.host.document(path).map_err(|error| (-32603, error))?;
                        rheo_build::SourceData::from_text(&document.text)
                    }
                };
                let build =
                    rheo_build::solve_request(request, &data).map_err(|error| (-32603, error))?;
                let rendered =
                    rheo_build::render(&build.artifact).map_err(|error| (-32603, error))?;
                Ok(json!({
                    "artifact": rendered,
                    "destination": build.destination.map(|path| path.display().to_string()),
                    "source": build.source,
                    "basis": match build.basis {
                        rheo_build::SourceBasis::Explicit => "explicit",
                        rheo_build::SourceBasis::Scope => "scope",
                        rheo_build::SourceBasis::None => "none",
                    },
                    "constructed": true,
                }))
            }
            TOOL_HELP => {
                let command = args
                    .get("command")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "command is required".to_string()))?;
                let modifier = args.get("modifier").and_then(Value::as_str).unwrap_or("");
                self.host
                    .help(command, modifier)
                    .map(|report| {
                        json!({
                            "command": report.command,
                            "source": report.source,
                            "matches": report.matches,
                        })
                    })
                    .map_err(|error| (-32603, error))
            }
            TOOL_JOIN => {
                let document = args
                    .get("document")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "document is required".to_string()))?;
                let constants = args
                    .get("constants")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "constants is required".to_string()))?;
                let map = args
                    .get("map")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "map is required".to_string()))?;
                let root = self.host.root();
                let document_path = self.workspace_path(root, document)?;
                let constants_path = self.workspace_path(root, constants)?;
                let map_path = self.workspace_path(root, map)?;
                let (report, _text, _source) =
                    rheo_simplify::join::join_files(&document_path, &constants_path, &map_path)
                        .map_err(|error| (-32603, error))?;
                Ok(json!({
                    "exit": report.exit_code(),
                    "report": report.to_json(document, constants, map),
                }))
            }
            TOOL_CONNECT => {
                let targets: Vec<String> = match args.get("forms") {
                    Some(Value::Array(items)) => items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect(),
                    Some(Value::String(joined)) => joined
                        .split(',')
                        .map(str::trim)
                        .filter(|target| !target.is_empty())
                        .map(str::to_string)
                        .collect(),
                    _ => args
                        .get("form")
                        .and_then(Value::as_str)
                        .map(|form| vec![form.to_string()])
                        .unwrap_or_default(),
                };
                let root = self.host.root();
                let dir = match args.get("model_dir").and_then(Value::as_str) {
                    Some(dir) => root.join(dir),
                    None => match std::env::var_os("RHEO_MODEL_DIR") {
                        Some(dir) => PathBuf::from(dir),
                        None => root.join(rheo_host::model::MODEL_DIR_DEFAULT),
                    },
                };
                let snapshot = rheo_host::form_model::load_snapshot(Some(&dir))
                    .map_err(|error| (-32603, error))?;
                let request = args
                    .get("plan")
                    .or_else(|| args.get("request"))
                    .and_then(Value::as_str);
                let consumer = args
                    .get("consumer")
                    .and_then(Value::as_str)
                    .and_then(rheo_host::form_order::OrderConsumer::parse)
                    .unwrap_or(rheo_host::form_order::OrderConsumer::Plan);
                let report = rheo_host::form_order::connect_report_for_consumer(
                    &snapshot, &targets, request, consumer,
                )
                .map_err(|error| (-32602, error))?;
                serde_json::to_value(&report).map_err(|error| (-32603, error.to_string()))
            }
            TOOL_FILE_READ => {
                let meta_only = args
                    .get("meta_only")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                if let Some(reads_val) = args.get("reads").filter(|v| !v.is_null()) {
                    let items: Vec<rheo_host::insight::ReadBatchItem> =
                        serde_json::from_value(reads_val.clone())
                            .map_err(|error| (-32602, format!("invalid `reads`: {error}")))?;
                    rheo_host::insight::read_batch_report(self.host.root(), &items)
                        .map_err(|error| (-32602, error))
                } else if let Some(sections_val) = args.get("sections").filter(|v| !v.is_null()) {
                    let path = args
                        .get("path")
                        .and_then(Value::as_str)
                        .ok_or_else(|| (-32602, "path is required with `sections`".to_string()))?;
                    let arr = sections_val.as_array().ok_or_else(|| {
                        (
                            -32602,
                            "`sections` must be an array of slice objects".to_string(),
                        )
                    })?;
                    let mut items = Vec::with_capacity(arr.len());
                    for row in arr {
                        items.push(rheo_host::insight::ReadBatchItem {
                            path: path.to_string(),
                            start_line: row
                                .get("start_line")
                                .and_then(Value::as_u64)
                                .map(|v| v as usize),
                            end_line: row
                                .get("end_line")
                                .and_then(Value::as_u64)
                                .map(|v| v as usize),
                            function: row
                                .get("function")
                                .and_then(Value::as_str)
                                .map(str::to_string),
                            meta_only: row
                                .get("meta_only")
                                .and_then(Value::as_bool)
                                .unwrap_or(meta_only),
                        });
                    }
                    rheo_host::insight::read_batch_report(self.host.root(), &items)
                        .map_err(|error| (-32602, error))
                } else {
                    let path = args
                        .get("path")
                        .and_then(Value::as_str)
                        .ok_or_else(|| (-32602, "path (or reads) is required".to_string()))?;
                    let options = ReadOptions {
                        start_line: args
                            .get("start_line")
                            .and_then(Value::as_u64)
                            .map(|value| value as usize),
                        end_line: args
                            .get("end_line")
                            .and_then(Value::as_u64)
                            .map(|value| value as usize),
                        function: args
                            .get("function")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        meta_only,
                    };
                    rheo_host::insight::read_report(self.host.root(), path, &options)
                        .map_err(|error| (-32602, error))
                }
            }
            TOOL_GREP => {
                let default_path = args.get("path").and_then(Value::as_str).map(str::to_string);
                let default_regex = args.get("regex").and_then(Value::as_bool).unwrap_or(false);
                let default_ic = args
                    .get("ignore_case")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let default_limit = args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or(50)
                    .clamp(1, 200);
                let default_max_total = args
                    .get("max_total_matches")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or(rheo_host::insight::DEFAULT_MAX_TOTAL_MATCHES)
                    .clamp(1, 300);
                let default_ctx = args
                    .get("context_lines")
                    .and_then(Value::as_u64)
                    .map(|v| v as usize)
                    .unwrap_or(0)
                    .min(3);
                if let Some(greps_val) = args.get("greps").filter(|v| !v.is_null()) {
                    let items: Vec<rheo_host::insight::GrepBatchItem> =
                        serde_json::from_value(greps_val.clone())
                            .map_err(|error| (-32602, format!("invalid `greps`: {error}")))?;
                    rheo_host::insight::grep_batch_report(self.host.root(), &items)
                        .map_err(|error| (-32602, error))
                } else if let Some(patterns_val) = args.get("patterns").filter(|v| !v.is_null()) {
                    let arr = patterns_val.as_array().ok_or_else(|| {
                        (-32602, "`patterns` must be an array of strings".to_string())
                    })?;
                    let mut items = Vec::with_capacity(arr.len());
                    for row in arr {
                        let pat = row.as_str().filter(|s| !s.is_empty()).ok_or_else(|| {
                            (
                                -32602,
                                "`patterns` entries must be non-empty strings".to_string(),
                            )
                        })?;
                        items.push(rheo_host::insight::GrepBatchItem {
                            pattern: pat.to_string(),
                            path: default_path.clone(),
                            regex: default_regex,
                            ignore_case: default_ic,
                            limit: default_limit,
                            max_total_matches: default_max_total,
                            context_lines: default_ctx,
                        });
                    }
                    rheo_host::insight::grep_batch_report(self.host.root(), &items)
                        .map_err(|error| (-32602, error))
                } else {
                    let pattern = args.get("pattern").and_then(Value::as_str).ok_or_else(|| {
                        (
                            -32602,
                            "pattern (or patterns/greps) is required".to_string(),
                        )
                    })?;
                    let options = GrepOptions {
                        path: default_path,
                        regex: default_regex,
                        ignore_case: default_ic,
                        limit: default_limit,
                        max_total_matches: default_max_total,
                        context_lines: default_ctx,
                    };
                    rheo_host::insight::grep_report(self.host.root(), pattern, &options)
                        .map_err(|error| (-32602, error))
                }
            }
            TOOL_LIST => self.list_resources(),
            TOOL_READ => {
                if let Some(uri) = args.get("uri").and_then(Value::as_str) {
                    self.read_uri(uri)
                        .map(|document| json!({"uri": document.uri, "text": document.text}))
                        .map_err(|error| (-32603, error))
                } else if let Some(path) = args.get("path").and_then(Value::as_str) {
                    self.document_at(path)
                        .map(|document| json!({"uri": document.uri, "text": document.text}))
                        .map_err(|error| (-32603, error))
                } else {
                    Err((-32602, "uri or path is required".to_string()))
                }
            }
            _ => return Err((-32602, format!("tool_undeclared: `{name}` is not declared"))),
        };
        match result {
            Ok(value) if tool_base(name) == TOOL_WRITE => Ok(json!({
                "content": [{"type":"text","text": rheo_host::write_report::render_value_text(&value)}],
                "structuredContent": value,
                "isError": false,
            })),
            Ok(value) if tool_base(name) == TOOL_FILE_READ => {
                let text = if value.get("batch").and_then(Value::as_bool) == Some(true) {
                    rheo_host::insight::render_read_batch(&value)
                } else {
                    rheo_host::insight::render_read(&value)
                };
                Ok(json!({
                    "content": [{"type":"text","text": text}],
                    "structuredContent": value,
                    "isError": false,
                }))
            }
            Ok(value) if tool_base(name) == TOOL_GREP => {
                let text = if value.get("batch").and_then(Value::as_bool) == Some(true) {
                    rheo_host::insight::render_grep_batch(&value)
                } else {
                    rheo_host::insight::render_grep(&value)
                };
                Ok(json!({
                    "content": [{"type":"text","text": text}],
                    "structuredContent": value,
                    "isError": false,
                }))
            }
            Ok(value) => Ok(json!({
                "content": [{"type":"text","text": serde_json::to_string(&value).unwrap_or_default()}],
                "isError": false,
            })),
            Err((code, message)) => Ok(json!({
                "content": [{"type":"text","text": message}],
                "isError": true,
                "_code": code,
            })),
        }
    }

    fn list_resources(&self) -> Result<Value, (i32, String)> {
        let resources: Vec<Value> = self
            .host
            .resources()
            .map_err(|error| (-32603, error))?
            .into_iter()
            .map(|resource| {
                json!({
                    "uri": resource.uri,
                    "name": resource.name,
                    "mimeType": resource.mime,
                })
            })
            .collect();
        Ok(json!({"resources": resources}))
    }

    fn read_resource(&self, params: &Value) -> Result<Value, (i32, String)> {
        let uri = params
            .get("uri")
            .and_then(Value::as_str)
            .ok_or_else(|| (-32602, "uri is required".to_string()))?;
        let document = self.read_uri(uri).map_err(|error| (-32603, error))?;
        Ok(json!({
            "contents": [{
                "uri": document.uri,
                "mimeType": document.mime,
                "text": document.text,
            }]
        }))
    }

    fn new_call_id(&self) -> String {
        let n = self.counter.fetch_add(1, Ordering::Relaxed);
        format!("call_{}_{}", now(), n)
    }
}

/// A bounded truth-value query over an attached prose document, with the same
/// propositional/first-order split as the CLI and the V11 hypothetical probe
/// cells carried in JSON.
fn truth_query_intent(prompt: &str, documents: &[Document], json_mode: bool) -> Option<Intent> {
    let statement = rheo_reason::propositional::truth_query(prompt)?;
    let inline_premises = if documents.is_empty() {
        let lower = prompt.to_ascii_lowercase();
        let cue = "true, false, or uncertain:";
        lower
            .find(cue)
            .map(|idx| prompt[..idx].trim())
            .filter(|prefix| !prefix.is_empty())
            .map(str::to_string)
    } else {
        None
    };
    let (text, source_name) = match documents
        .iter()
        .find(|document| !is_code_document(document))
    {
        Some(document) => (document.text.as_str(), document.name.as_str()),
        None => (inline_premises.as_deref()?, "prompt"),
    };
    if rheo_reason::first_order::looks_first_order(text, &statement)
        && let Ok(outcome) = rheo_reason::first_order::evaluate_document(text, &statement)
    {
        return Some({
            let label = outcome.truth.label();
            let explanation = match outcome.truth {
                rheo_reason::propositional::Truth::True => "the premises entail the statement",
                rheo_reason::propositional::Truth::False => {
                    "the premises entail the negation of the statement"
                }
                rheo_reason::propositional::Truth::Uncertain => {
                    "the premises entail neither the statement nor its negation; models exist for both sides"
                }
            };
            let mut lines: Vec<usize> = outcome.premises.clone();
            lines.sort_unstable();
            lines.dedup();
            let spans: Vec<String> = lines.iter().map(|line| format!("p{line}")).collect();
            if json_mode {
                let row = json!({
                    "label": "answer",
                    "detail": label,
                    "answer": label,
                    "basis": "first_order_tableau",
                    "explanation": explanation,
                    "proof_kind": outcome.proof_kind,
                    "predicates": outcome.predicates,
                    "terms": outcome.terms,
                    "steps": outcome.steps,
                    "branches": outcome.branches,
                    "readings": outcome.readings,
                    "model_terms": outcome.model_terms,
                    "spans": spans,
                    "missing_links": outcome.missing_links.iter().map(|link| json!({
                        "kind": link.kind.code(),
                        "detail": link.detail,
                        "frames": link.frame_keys,
                    })).collect::<Vec<_>>(),
                    "abductive_probes": outcome.probes.probes.iter().map(|probe| probe.to_json()).collect::<Vec<_>>(),
                    "reading_digest": outcome.reading_digest,
                });
                Intent::Direct(json!({
                    "status": "ok",
                    "reason_code": "answered",
                    "rows": [row],
                    "source": {"kind": "explicit", "target": source_name},
                }))
            } else {
                let mut text = format!(
                    "answer: {label}\nbasis: first-order {} over {} predicate(s), {} constant(s); {explanation}",
                    outcome.proof_kind, outcome.predicates, outcome.terms
                );
                if outcome.proof_kind == "model-pair" {
                    text.push_str(&format!(
                        "\nmodels: both sides satisfiable with {} and {} term(s)",
                        outcome.model_terms.first().copied().unwrap_or(0),
                        outcome.model_terms.get(1).copied().unwrap_or(0)
                    ));
                }
                if outcome.readings > 1 {
                    text.push_str(&format!(
                        "\nreadings: {} agreeing reading(s)",
                        outcome.readings
                    ));
                }
                for link in &outcome.missing_links {
                    text.push_str(&format!("\nmissing: {}", link.detail));
                }
                for probe in &outcome.probes.probes {
                    text.push_str(&format!(
                        "\nprobe: {} · {} · hypothetical",
                        probe.kind.label(),
                        probe.gap
                    ));
                }
                if !spans.is_empty() {
                    text.push_str(&format!("\nspans: {}", spans.join(", ")));
                }
                Intent::Observed(text)
            }
        });
    }
    Some(
        match rheo_reason::propositional::evaluate_document(text, &statement) {
            Ok(outcome) => {
                let label = outcome.truth.label();
                let explanation = match outcome.truth {
                    rheo_reason::propositional::Truth::True => "the premises entail the statement",
                    rheo_reason::propositional::Truth::False => {
                        "the premises entail the negation of the statement"
                    }
                    rheo_reason::propositional::Truth::Uncertain => {
                        "the premises entail neither the statement nor its negation"
                    }
                };
                let mut lines: Vec<usize> = outcome.premises.clone();
                lines.sort_unstable();
                lines.dedup();
                let spans: Vec<String> = lines.iter().map(|line| format!("p{line}")).collect();
                let probes: Vec<Value> =
                    outcome.probes.iter().map(|probe| probe.to_json()).collect();
                if json_mode {
                    let row = json!({
                        "label": "answer",
                        "detail": label,
                        "answer": label,
                        "basis": "propositional_entailment",
                        "explanation": explanation,
                        "atoms": outcome.atoms,
                        "spans": spans,
                        "abductive_probes": probes,
                    });
                    Intent::Direct(json!({
                        "status": "ok",
                        "reason_code": "answered",
                        "rows": [row],
                        "source": {"kind": "explicit", "target": source_name},
                    }))
                } else {
                    let mut text = format!(
                        "answer: {label}\nbasis: propositional entailment over {} atom(s); {explanation}",
                        outcome.atoms
                    );
                    for probe in &outcome.probes {
                        text.push_str(&format!(
                            "\nprobe: {} · {} · hypothetical",
                            probe.kind.label(),
                            probe.gap
                        ));
                    }
                    if !spans.is_empty() {
                        text.push_str(&format!("\nspans: {}", spans.join(", ")));
                    }
                    Intent::Observed(text)
                }
            }
            Err(error) => {
                if json_mode {
                    Intent::Direct(json!({
                        "status": "refused",
                        "reason_code": "propositional_out_of_fragment",
                        "reason": format!("propositional fragment: {error}"),
                        "next": ["Restate each premise without quantifiers or idioms outside propositional frames"],
                    }))
                } else {
                    Intent::Refuse(format!("propositional fragment: {error}"))
                }
            }
        },
    )
}

enum Intent {
    Final(String),
    /// An observed answer (a retrieved form, a reader passage). It is evidence,
    /// not draft prose, so the writing step never rewrites it.
    Observed(String),
    ToolCall {
        name: String,
        arguments: Value,
    },
    Direct(Value),
    Refuse(String),
}

fn observe_intent(intent: &Intent) -> TurnObservation {
    match intent {
        Intent::Final(text) | Intent::Observed(text) => TurnObservation::from_text(text),
        Intent::Direct(value) => TurnObservation::from_json(value),
        Intent::Refuse(text) => {
            let mut observation = TurnObservation::from_text(text);
            observation.status = rheo_host::conversation::TurnStatus::Refused;
            observation.reason_code = Some("refused".to_string());
            observation
        }
        Intent::ToolCall { .. } => TurnObservation {
            status: rheo_host::conversation::TurnStatus::Answered,
            reason_code: None,
            rows: Vec::new(),
            candidates: Vec::new(),
        },
    }
}

struct Completion {
    content: Option<String>,
    tool_calls: Vec<Value>,
    finish_reason: &'static str,
}

/// The verified snapshot digest, cached by model-directory file metadata.
/// Loading and replaying the 7 MB ledger on every chat turn costs seconds;
/// model files change only on training, and an edit changes size or mtime.
type ModelStamp = Vec<(String, u64, u128)>;
type ModelSnapshotCache = std::collections::BTreeMap<PathBuf, (ModelStamp, Option<String>)>;

fn cached_model_snapshot(root: &Path) -> Option<String> {
    static CACHE: OnceLock<Mutex<ModelSnapshotCache>> = OnceLock::new();
    static COMPUTE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    let dir = match std::env::var_os("RHEO_MODEL_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => root.join(rheo_host::model::MODEL_DIR_DEFAULT),
    };
    let stamp = model_dir_stamp(&dir);
    let cache = CACHE.get_or_init(|| Mutex::new(std::collections::BTreeMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some((known, digest)) = guard.get(&dir)
        && *known == stamp
    {
        return digest.clone();
    }
    // Never pile up duplicate cold replays or stall the first turn while the
    // background startup warmup is still running.
    let compute = COMPUTE_LOCK.get_or_init(|| Mutex::new(()));
    let Ok(_guard) = compute.try_lock() else {
        return None;
    };
    if let Ok(guard) = cache.lock()
        && let Some((known, digest)) = guard.get(&dir)
        && *known == stamp
    {
        return digest.clone();
    }
    let digest = rheo_host::form_model::receipt_snapshot_digest(root);
    if let Ok(mut guard) = cache.lock() {
        guard.insert(dir, (stamp, digest.clone()));
    }
    digest
}

fn model_dir_stamp(dir: &Path) -> Vec<(String, u64, u128)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut stamp = Vec::new();
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let modified = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        stamp.push((
            entry.file_name().to_string_lossy().to_string(),
            metadata.len(),
            modified,
        ));
    }
    stamp.sort();
    stamp
}

const DOCUMENT_GAP_HINT: &str = "To fill this gap, provide a document that covers this topic (attach it to the chat or add it to the library), then ask again.";
const ATTACHED_DOCUMENT_GAP_HINT: &str = "The provided document does not cover this topic. Provide or attach a document that covers it to fill this gap, then ask again.";

fn is_unknown_answer(text: &str) -> bool {
    let trimmed = text.trim_start();
    trimmed.starts_with("unknown:")
        || trimmed.lines().any(|line| {
            let line = line.trim();
            line == "status: unknown" || line.ends_with(": unknown") || line.contains(": unknown;")
        })
        || trimmed.contains("\"status\":\"unknown\"")
        || trimmed.contains("\"status\": \"unknown\"")
}

fn with_document_gap_hint(text: String, has_documents: bool) -> String {
    if !is_unknown_answer(&text) || text.contains("provide a document") {
        return text;
    }
    let hint = if has_documents {
        ATTACHED_DOCUMENT_GAP_HINT
    } else {
        DOCUMENT_GAP_HINT
    };
    format!("{}\n\n{hint}", text.trim_end())
}

/// Check constructed prose against the writing book. An observed quote never
/// passes through here; callers use `Intent::Observed` for evidence.
fn reflect_answer(text: &str, enabled: bool) -> String {
    if enabled {
        rheo_host::reflect::answer(text).to_string()
    } else {
        text.to_string()
    }
}

impl Completion {
    fn text(content: String) -> Self {
        Self {
            content: Some(content),
            tool_calls: Vec::new(),
            finish_reason: "stop",
        }
    }

    /// JSON mode for a text answer: if the content is not already a JSON
    /// value, wrap it as `{"answer": "..."}`. Tool calls are unchanged.
    fn into_json(mut self) -> Self {
        if let Some(content) = self.content.take() {
            let value = serde_json::from_str::<Value>(&content)
                .unwrap_or_else(|_| json!({"answer": content}));
            self.content = Some(serde_json::to_string(&value).unwrap_or(content));
        }
        self
    }

    /// Pin the verified model snapshot on a JSON answer object without
    /// changing a text answer's shape.
    fn pin_model_snapshot(&mut self, digest: &str) {
        let Some(content) = self.content.as_mut() else {
            return;
        };
        let Ok(mut value) = serde_json::from_str::<Value>(content) else {
            return;
        };
        let Some(object) = value.as_object_mut() else {
            return;
        };
        object
            .entry("model_snapshot".to_string())
            .or_insert_with(|| json!(digest));
        if let Ok(text) = serde_json::to_string(&value) {
            *content = text;
        }
    }

    fn tool_call(id: String, name: String, arguments: Value) -> Self {
        Self {
            content: None,
            tool_calls: vec![json!({
                "id": id,
                "type": "function",
                "function": {
                    "name": name,
                    "arguments": serde_json::to_string(&arguments).unwrap_or_else(|_| "{}".to_string()),
                },
            })],
            finish_reason: "tool_calls",
        }
    }

    fn message(&self) -> Value {
        if self.tool_calls.is_empty() {
            json!({"role":"assistant","content":self.content})
        } else {
            json!({"role":"assistant","content":null,"tool_calls":self.tool_calls})
        }
    }

    fn json(&self, model: &str, created: u64) -> Value {
        json!({
            "id": format!("chatcmpl-{created}"),
            "object": "chat.completion",
            "created": created,
            "model": model,
            "choices": [{
                "index": 0,
                "message": self.message(),
                "finish_reason": self.finish_reason,
            }],
            "usage": {"prompt_tokens":0,"completion_tokens":0,"total_tokens":0},
        })
    }

    fn sse(&self, model: &str, created: u64, model_snapshot: Option<&str>) -> Vec<String> {
        let id = format!("chatcmpl-{created}");
        let mut chunks = Vec::new();
        let delta = if self.tool_calls.is_empty() {
            json!({"role":"assistant","content":self.content})
        } else {
            json!({"role":"assistant","content":null,"tool_calls":self.tool_calls})
        };
        let mut first = json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": model,
            "choices": [{"index":0,"delta":delta,"finish_reason":null}],
        });
        let mut last = json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": model,
            "choices": [{"index":0,"delta":{},"finish_reason":self.finish_reason}],
        });
        if let Some(digest) = model_snapshot {
            first["model_snapshot"] = json!(digest);
            last["model_snapshot"] = json!(digest);
        }
        chunks.push(first.to_string());
        chunks.push(last.to_string());
        chunks
    }
}

fn tool_base(name: &str) -> &'static str {
    if name.ends_with(TOOL_QUERY) {
        TOOL_QUERY
    } else if name.ends_with(TOOL_ADD_FN) {
        TOOL_ADD_FN
    } else if name.ends_with(TOOL_MODIFY_FN) {
        TOOL_MODIFY_FN
    } else if name.ends_with(TOOL_WRITE) {
        TOOL_WRITE
    } else if name.ends_with(TOOL_CONTRACT) {
        TOOL_CONTRACT
    } else if name.ends_with(TOOL_CHECK) {
        TOOL_CHECK
    } else if name.ends_with(TOOL_GREP) {
        TOOL_GREP
    } else if name.ends_with(TOOL_FILE_READ) {
        TOOL_FILE_READ
    } else if name.ends_with(TOOL_READ) {
        TOOL_READ
    } else if name.ends_with(TOOL_LIST) {
        TOOL_LIST
    } else if name.ends_with(TOOL_PLAN) {
        TOOL_PLAN
    } else if name.ends_with(TOOL_RHEO_HELP) {
        TOOL_RHEO_HELP
    } else if name.ends_with(TOOL_HELP) {
        TOOL_HELP
    } else if name.ends_with(TOOL_BUILD) {
        TOOL_BUILD
    } else if name.ends_with(TOOL_JOIN) {
        TOOL_JOIN
    } else if name.ends_with(TOOL_CONNECT) {
        TOOL_CONNECT
    } else {
        ""
    }
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": TOOL_QUERY,
            "description": "Answer a ground query against a .rhl program. Provide program or program_path and query.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "program": {"type":"string", "description":"inline .rhl program"},
                    "program_path": {"type":"string", "description":"workspace-relative .rhl path"},
                    "query": {"type":"string", "description":"ground atom query"},
                    "as_of": {"type":"string", "description":"optional span label"},
                    "proof": {"type":"boolean", "description":"include rendered proof"}
                },
                "required": ["query"]
            }
        },
        {
            "name": TOOL_CHECK,
            "description": "Verify a .rheom certificate in the workspace root.",
            "inputSchema": {
                "type": "object",
                "properties": {"path": {"type":"string"}},
                "required": ["path"]
            }
        },
        {
            "name": TOOL_CONTRACT,
            "description": "Check one function against its documented contract (and round-trip fidelity) in the workspace. Returns the check envelope; a violated contract is status refused. Writes nothing.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type":"string", "description":"workspace-relative source path"},
                    "name": {"type":"string", "description":"function name as printed by audit/explain"}
                },
                "required": ["path", "name"]
            }
        },
        {
            "name": TOOL_ADD_FN,
            "description": "Add a function by mechanism sentence (preview by default; apply=true writes through the same compile/test/revert gate as the CLI). Unsupported languages are an error naming the adapter's capabilities.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type":"string", "description":"workspace-relative target file"},
                    "name": {"type":"string", "description":"function name to add"},
                    "signature": {"type":"string", "description":"optional declared signature tail, e.g. (text: string): number or (values: &[i64]) -> i64"},
                    "mechanism": {"type":"string", "description":"what it returns/does, e.g. returns the number of words in text"},
                    "apply": {"type":"boolean", "description":"false (default): preview only, nothing written; true: write through verification"}
                },
                "required": ["path", "name", "mechanism"]
            }
        },
        {
            "name": TOOL_MODIFY_FN,
            "description": "Modify an existing function by mechanism sentence (preview by default; apply=true writes only if the project's tests stay green, else reverts with the diagnostic). Unsupported languages are an error.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type":"string", "description":"workspace-relative target file"},
                    "name": {"type":"string", "description":"existing function name"},
                    "mechanism": {"type":"string", "description":"what it should return/do instead"},
                    "apply": {"type":"boolean", "description":"false (default): preview only; true: guarded apply"}
                },
                "required": ["path", "name", "mechanism"]
            }
        },
        {
            "name": TOOL_WRITE,
            "description": "Write a whole file or unified patch through the shared write gate. Preview by default; write=true applies through ChangePlan with backup, undo, checks, oracle evidence, warnings, and hash-guarded next actions. Code edits default red_before optional (green suite + weak-oracle warning); set required to demand a covering red test. Args: path+content (whole file) or content patch, optional goal, intent, suite, red_before, write, suggest.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type":"string", "description":"workspace-relative file for a whole-file write; omit for a patch"},
                    "content": {"type":"string", "description":"whole file content or unified patch"},
                    "goal": {"type":"string", "description":"optional checked claim"},
                    "intent": {"type":"string", "description":"short write intent"},
                    "write": {"type":"boolean", "description":"false (default): preview; true: apply through the gate"},
                    "suite": {"type":"string", "description":"optional verification command; 60s timeout"},
                    "red_before": {"type":"string", "enum":["optional","required"], "description":"code edits: optional (default) writes on a green suite with a weak-oracle warning; required refuses until a covering test fails on the old production"},
                    "suggest": {"type":"boolean", "description":"append follow-up hints after write (default true)"}
                },
                "required": ["content"]
            }
        },
        {
            "name": TOOL_FILE_READ,
            "description": "Read a workspace file or directory with structural insight: code outline, function contracts/coverage, document headings, hashes, and next calls. Supports start_line/end_line or function.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {"type": "string"},
                    "start_line": {"type": "integer", "minimum": 1},
                    "end_line": {"type": "integer", "minimum": 1},
                    "function": {"type": "string"},
                    "meta_only": {"type": "boolean", "default": false},
                    "sections": {"type": "array", "items": {"type": "object"}},
                    "reads": {"type": "array", "items": {"type": "object"}}
                }
            }
        },
        {
            "name": TOOL_GREP,
            "description": "Search workspace files and group matches by enclosing function or Markdown section, with per-file insight and next read/review calls. Supports `patterns`, `greps`, and `max_total_matches` (default 32).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "pattern": {"type": "string"},
                    "patterns": {"type": "array", "items": {"type": "string"}},
                    "greps": {"type": "array", "items": {"type": "object"}},
                    "path": {"type": "string"},
                    "regex": {"type": "boolean"},
                    "ignore_case": {"type": "boolean"},
                    "limit": {"type": "integer", "minimum": 1, "maximum": 200},
                    "max_total_matches": {"type": "integer", "minimum": 1, "maximum": 300, "default": 32},
                    "context_lines": {"type": "integer", "minimum": 0, "maximum": 3}
                }
            }
        },
        {
            "name": TOOL_READ,
            "description": "Read a workspace resource by rheo:/// URI or relative path.",
            "inputSchema": {
                "type": "object",
                "properties": {"uri": {"type":"string"}, "path": {"type":"string"}}
            }
        },
        {
            "name": TOOL_BUILD,
            "description": "Compose a typed artifact from one sentence. Returns the rendered artifact and an optional destination; writes nothing. A sentence that names a source kind but no document uses the one `document` argument.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "prompt": {"type":"string"},
                    "document": {"type":"string", "description":"the one document in scope for an unnamed source"}
                },
                "required": ["prompt"]
            }
        },
        {
            "name": TOOL_HELP,
            "description": "Look up a command's own --help/man page and return only attested flags or subcommands.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "command": {"type":"string"},
                    "modifier": {"type":"string"}
                },
                "required": ["command"]
            }
        },
        {
            "name": TOOL_RHEO_HELP,
            "description": "Return the build git hash and a compact MCP operating guide; pass full:true for README.md. Read-only.",
            "inputSchema": {"type": "object", "properties": {"full": {"type": "boolean", "description": "Return the full README instead of the compact guide. Default false.", "default": false}}}
        },
        {
            "name": TOOL_PLAN,
            "description": "Plan a bash action. Returns commands only; the client executes them and the service changes no files.",
            "inputSchema": {
                "type": "object",
                "properties": {"prompt": {"type":"string"}},
                "required": ["prompt"]
            }
        },
        {
            "name": TOOL_JOIN,
            "description": "Join named quantities in a workspace document to Rust constants through a declared map (term<TAB>SYMBOL). Refuses unmapped terms and opaque values.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "document": {"type":"string", "description":"workspace-relative document path"},
                    "constants": {"type":"string", "description":"workspace-relative Rust source path"},
                    "map": {"type":"string", "description":"workspace-relative term<TAB>SYMBOL map"}
                },
                "required": ["document", "constants", "map"]
            }
        },
        {
            "name": TOOL_CONNECT,
            "description": "Return the highest connecting form for catalog forms: found, frontier or named refusal, with common core, differences, parent bindings and active-information receipt.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "forms": {"type":"array", "items":{"type":"string"}, "description":"catalog form ids or keys (at least two)"},
                    "plan": {"type":"string", "description":"optional request; ranks connectors by the selected consumer counterfactual"},
                    "consumer": {"type":"string", "enum":["plan","answer","test"], "description":"consumer projection; default plan"},
                    "model_dir": {"type":"string", "description":"optional model directory relative to the workspace root"}
                },
                "required": ["forms"]
            }
        },
        {
            "name": TOOL_LIST,
            "description": "List workspace resources exposed as rheo:/// URIs.",
            "inputSchema": {"type": "object", "properties": {}}
        }
    ])
}

fn apply_soft_facts(
    messages: &[Value],
) -> (
    Vec<Value>,
    Vec<SoftFact>,
    Vec<SoftAssertion>,
    Option<SoftSeed>,
    bool,
) {
    let mut out = messages.to_vec();
    let last_user = messages
        .iter()
        .rposition(|message| message.get("role").and_then(Value::as_str) == Some("user"));
    let mut facts = Vec::new();
    let mut assertions = Vec::new();
    let mut seed: Option<SoftSeed> = None;
    let mut fact_only = false;
    let user_indices: Vec<usize> = messages
        .iter()
        .enumerate()
        .filter(|(_, message)| message.get("role").and_then(Value::as_str) == Some("user"))
        .map(|(index, _)| index)
        .collect();
    let start = session_start(messages);
    for &index in user_indices.iter().filter(|index| **index >= start) {
        let message = &messages[index];
        let Some(content) = message.get("content").and_then(Value::as_str) else {
            continue;
        };
        // Soft facts belong to the prompt, never to an attached document.
        let prompt_head = prompt_text(content);
        // A prompt-only complex question/riddle is a self-contained prompt:
        // its declarative premises are premises of the question, not session
        // soft facts to strip out of the turn. A single-premise yes/no over a
        // declared fact is the soft-assertion path, not a detective riddle.
        let logic_prompt = match rheo_reason::logic_question::parse_logic_question(&prompt_head) {
            Some(rheo_reason::logic_question::LogicQuestion::Deduction(question)) => {
                question.premises.len() > 1
            }
            Some(_) => true,
            None => false,
        };
        let preserve_prompt = logic_prompt
            || rheo_reason::propositional::truth_query(&prompt_head).is_some()
            || rheo_reason::inquiry::parse_choice_question(&prompt_head).is_some()
            || !matches!(
                plugin_linalg::answer(&prompt_head),
                plugin_linalg::Answer::NotLinearAlgebra
            );
        let (remaining, found_seed) = rheo_host::soft::extract_seed(&prompt_head);
        if let Some(found) = found_seed {
            seed = Some(found);
        }
        let (remaining, found, mut asserted) = if preserve_prompt {
            (prompt_head.clone(), Vec::new(), Vec::new())
        } else {
            extract_soft_all(&remaining)
        };
        // The declared citation is the turn that carries the assertion.
        for assertion in &mut asserted {
            assertion.turn = index + 1;
        }
        let room = MAX_SOFT_FACTS.saturating_sub(facts.len());
        facts.extend(found.into_iter().take(room));
        let room = MAX_SOFT_FACTS.saturating_sub(assertions.len());
        assertions.extend(asserted.into_iter().take(room));
        if Some(index) == last_user {
            let mut remaining = remaining;
            fact_only = remaining.trim().is_empty()
                && (!facts.is_empty() || !assertions.is_empty() || seed.is_some());
            if !fact_only
                && let Some(seed) = &seed
                && rheo_probability::recognizes(&remaining)
                && !remaining.to_lowercase().contains("seed")
            {
                remaining.push_str(&format!(" seed {}", seed.seed));
            }
            out[index]["content"] = json!(remaining);
        }
    }
    if !fact_only
        && let Some(index) = last_user
        && let Some(content) = out[index].get("content").and_then(Value::as_str)
    {
        out[index]["content"] = json!(apply_soft(content, &facts));
    }
    (out, facts, assertions, seed, fact_only)
}

fn attach_serve_self_heal(root: &Path, party: &str, value: &mut Value) {
    let text = value
        .get("reason")
        .and_then(Value::as_str)
        .or_else(|| value.get("answer").and_then(Value::as_str))
        .or_else(|| {
            value
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
        });
    let Some(text) = text else {
        return;
    };
    let is_refusal = value.get("status").and_then(Value::as_str) == Some("refused")
        || text.starts_with("unknown:")
        || text.starts_with("refused:");
    if !is_refusal {
        return;
    }
    let Some(failure) = rheo_host::holon_router::extract_failure_signature("serve", text) else {
        return;
    };
    let recalled = rheo_host::holon_router::recall_causal_rules(root, party).unwrap_or_default();
    let Some(proposal) = rheo_host::holon_router::plan_self_heal(&failure, &recalled) else {
        return;
    };
    if let Some(object) = value.as_object_mut() {
        object
            .entry("self_heal".to_string())
            .or_insert_with(|| serde_json::to_value(&proposal).unwrap_or(Value::Null));
    }
}

fn last_user_content(messages: &[Value]) -> Option<String> {
    messages
        .iter()
        .rev()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("user"))
        .and_then(content_text)
}

fn is_user_message(message: &Value) -> bool {
    message.get("role").and_then(Value::as_str) == Some("user")
}

/// A whole-message session command. `clear cache` is a command; `clear the
/// cache in nginx` is a sentence and stays a question.
fn session_command(text: &str) -> bool {
    let lower = text
        .trim()
        .trim_end_matches(['.', '!'])
        .trim()
        .to_ascii_lowercase();
    let mut lower = lower.as_str();
    for cue in ["please ", "can you ", "could you ", "would you "] {
        lower = lower.strip_prefix(cue).unwrap_or(lower).trim();
    }
    lower = lower.strip_suffix(" please").unwrap_or(lower).trim();
    matches!(
        lower,
        "clear"
            | "clear cache"
            | "clear the cache"
            | "clear facts"
            | "clear the facts"
            | "clear soft facts"
            | "clear the soft facts"
            | "clear history"
            | "clear the history"
            | "clear memory"
            | "clear the memory"
            | "reset chat"
            | "reset the chat"
            | "reset conversation"
            | "reset the conversation"
            | "forget everything"
            | "forget all facts"
    )
}

/// The message index after the last clear command. Facts and constructions
/// before it are in the past of this chat; the command is the tombstone, so
/// no server-side session id is needed.
fn session_start(messages: &[Value]) -> usize {
    messages
        .iter()
        .rposition(|message| {
            is_user_message(message)
                && content_text(message).is_some_and(|text| session_command(&text))
        })
        .map_or(0, |index| index + 1)
}

/// The effective construction request from the turns before the current one.
/// Each follow-up is applied to the previous effective request, so a chain
/// resolves without server state: the client's own history is the memory.
fn prior_construction(messages: &[Value]) -> Option<String> {
    let session = session_start(messages);
    let users: Vec<&Value> = messages[session..]
        .iter()
        .filter(|message| is_user_message(message))
        .collect();
    let start = users.len().saturating_sub(MAX_FOLLOWUP_TURNS);
    let mut effective: Option<String> = None;
    for message in &users[start..] {
        let Some(text) = content_text(message) else {
            continue;
        };
        if let Some(previous) = effective.as_deref()
            && let Some(next) = rheo_build::apply_followup(previous, &text)
        {
            effective = Some(next);
            continue;
        }
        if rheo_build::recognizes(&text) {
            effective = Some(text);
        }
    }
    effective
}

fn last_tool_content(messages: &[Value]) -> Option<String> {
    messages
        .iter()
        .rev()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("tool"))
        .and_then(content_text)
}

/// A lookup request: a URL plus a fetch/search cue, or a bare URL. Without a
/// cue the prompt is prose, not a tool plan.
fn lookup_slots(prompt: &str) -> Option<rheo_tool::plan::Slots> {
    let url = first_url(prompt)?;
    let lower = prompt.to_ascii_lowercase();
    let cue = ["fetch", "look up", "lookup", "search", "find"]
        .iter()
        .any(|cue| lower.contains(cue));
    if !cue && prompt.trim() != url {
        return None;
    }
    let without_url = prompt.replace(&url, " ");
    let rest = strip_lookup_cue(&without_url);
    let rest = rest.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(rheo_tool::plan::Slots {
        url: Some(url),
        query: (!rest.is_empty()).then_some(rest),
    })
}

/// Drop the leading lookup cue, so the search query is the resource phrase,
/// not the verb. The cue class is closed and named.
fn strip_lookup_cue(text: &str) -> &str {
    let lower = text.to_ascii_lowercase();
    for cue in ["look up", "lookup", "fetch", "search", "find"] {
        if lower.starts_with(cue) {
            return text[cue.len()..]
                .trim_start_matches(|ch: char| ch.is_whitespace() || ch == ':' || ch == '-');
        }
    }
    text
}

fn first_url(prompt: &str) -> Option<String> {
    let start = prompt.find("http://").or_else(|| prompt.find("https://"))?;
    let rest = &prompt[start..];
    let end = rest
        .find(|ch: char| ch.is_whitespace() || matches!(ch, '<' | '>' | '"' | '\'' | ')' | ']'))
        .unwrap_or(rest.len());
    let url = rest[..end].trim_end_matches(['.', ',', ';', ':']);
    (!url.is_empty()).then(|| url.to_string())
}

/// The web fetches already requested in this payload. A third is refused before
/// the service asks the client to fetch it.
fn web_fetch_count(catalog: &tooling::catalog::Catalog, messages: &[Value]) -> usize {
    messages
        .iter()
        .filter_map(|message| message.get("tool_calls").and_then(Value::as_array))
        .flatten()
        .filter(|call| {
            call.get("function")
                .and_then(|function| function.get("name"))
                .and_then(Value::as_str)
                .is_some_and(|name| {
                    catalog
                        .get(name)
                        .is_ok_and(|spec| spec.capability == tooling::catalog::Capability::WebFetch)
                })
        })
        .count()
}

/// An explicit `{"tool": name, "arguments": {...}}` turn.
fn explicit_tool_call(prompt: &str) -> Option<(String, Value)> {
    let value: Value = serde_json::from_str(prompt.trim()).ok()?;
    let name = value.get("tool").and_then(Value::as_str)?;
    let arguments = value.get("arguments").cloned().unwrap_or_else(|| json!({}));
    Some((name.to_string(), arguments))
}

/// The last assistant tool call: its exact name and arguments.
fn last_tool_call(messages: &[Value]) -> Option<(String, Value)> {
    messages
        .iter()
        .rev()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("assistant"))
        .and_then(|message| message.get("tool_calls"))
        .and_then(Value::as_array)
        .and_then(|calls| calls.first())
        .and_then(|call| call.get("function"))
        .and_then(|function| {
            let name = function.get("name").and_then(Value::as_str)?;
            let arguments = function
                .get("arguments")
                .map(|arguments| {
                    arguments
                        .as_str()
                        .and_then(|text| serde_json::from_str::<Value>(text).ok())
                        .unwrap_or_else(|| arguments.clone())
                })
                .unwrap_or_else(|| json!({}));
            Some((name.to_string(), arguments))
        })
}

/// An external tool result is its own envelope: `External`, never `Observed`.
fn external_result(tool: &str, arguments: &Value, content: &str) -> Intent {
    let uri = arguments
        .get("url")
        .and_then(Value::as_str)
        .or_else(|| arguments.get("uri").and_then(Value::as_str))
        .map(str::to_string);
    external_result_at(tool, uri, content)
}

/// The MCP result's text parts, or the raw JSON when the server sends no text.
fn tool_content(value: &Value) -> String {
    let text = value
        .get("content")
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter_map(|part| part.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    if text.is_empty() {
        serde_json::to_string(value).unwrap_or_default()
    } else {
        text
    }
}

fn external_result_at(tool: &str, uri: Option<String>, content: &str) -> Intent {
    let envelope = rheo_effect::Envelope::rows(
        None,
        rheo_effect::Basis::External {
            tool: tool.to_string(),
            uri,
        },
        vec![rheo_effect::row("external", content)],
    );
    let value = serde_json::from_str::<Value>(&envelope.render())
        .unwrap_or_else(|_| json!({"status": "ok", "source": {"kind": "external", "tool": tool}}));
    Intent::Direct(value)
}

fn system_program(messages: &[Value]) -> Option<String> {
    messages
        .iter()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("system"))
        .and_then(content_text)
        .filter(|text| text.contains("pred ") || text.contains("fact ") || text.contains("rule "))
}

fn split_attached_documents(text: &str) -> (String, Vec<Document>) {
    let Some(marker) = text.find("Attached document(s):") else {
        return (text.to_string(), Vec::new());
    };
    let before = text[..marker].trim_end();
    let after_marker = &text[marker + "Attached document(s):".len()..];
    let after_marker = after_marker.trim_start_matches(['\r', '\n', ' ', '\t']);
    let (body, after) = if let Some(rest) = after_marker.strip_prefix("```") {
        let content_start = rest.find('\n').map(|i| i + 1).unwrap_or(rest.len());
        let fenced = &rest[content_start..];
        let mut in_inner_fence = false;
        let mut close_byte = None;
        let mut after_start = fenced.len();
        let mut offset = 0usize;
        for line in fenced.split_inclusive('\n') {
            let trimmed = line.trim();
            if let Some(tag) = trimmed.strip_prefix("```") {
                if !in_inner_fence && tag.trim().is_empty() {
                    close_byte = Some(offset);
                    after_start = offset + line.len();
                    break;
                } else if !in_inner_fence {
                    in_inner_fence = true;
                } else if tag.trim().is_empty() {
                    in_inner_fence = false;
                }
            }
            offset += line.len();
        }
        let body = match close_byte {
            Some(end) => fenced[..end].trim_end_matches(['\r', '\n']),
            None => fenced.trim_end(),
        };
        let after = fenced[after_start..].trim();
        (body, after)
    } else {
        (after_marker, "")
    };

    let remaining = match (before.is_empty(), after.is_empty()) {
        (true, true) => String::new(),
        (false, true) => before.to_string(),
        (true, false) => after.to_string(),
        (false, false) => format!("{before}\n{after}"),
    };

    let mut docs = Vec::new();
    let mut current_name: Option<String> = None;
    let mut current_lines: Vec<&str> = Vec::new();
    let flush = |name: Option<String>, lines: &mut Vec<&str>, out: &mut Vec<Document>| {
        if let Some(name) = name {
            let text = lines.join("\n");
            let mime = if name.to_ascii_lowercase().ends_with(".md") {
                "text/markdown"
            } else {
                "text/plain"
            };
            out.push(Document {
                uri: format!("upload://{name}"),
                name,
                text,
                mime,
            });
            lines.clear();
        }
    };
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("# \"")
            && let Some(name) = rest.strip_suffix('"')
            && !name.is_empty()
        {
            flush(current_name.take(), &mut current_lines, &mut docs);
            current_name = Some(name.to_string());
            continue;
        }
        if current_name.is_some() {
            current_lines.push(line);
        }
    }
    flush(current_name, &mut current_lines, &mut docs);
    if docs.is_empty() && !body.trim().is_empty() {
        docs.push(Document {
            uri: "upload://attached.md".to_string(),
            name: "attached.md".to_string(),
            text: body.to_string(),
            mime: "text/markdown",
        });
    }
    (remaining, docs)
}

/// A document small enough to be a prompt is still a prompt: only a block of at
/// least this many characters and eight lines, or one with a Markdown heading,
/// counts as an inlined document.
const INLINE_DOCUMENT_MIN_CHARS: usize = 400;
/// A prompt line beside an inlined document is short and interrogative.
const INLINE_QUESTION_MAX_CHARS: usize = 160;

/// A client may inline a file without the `Attached document(s):` marker. Split
/// the prompt line (leading or trailing) from the document body so the
/// attachment wins over the configured library reader (decision 0134).
fn split_fenced_attachment(text: &str) -> Option<(String, Document)> {
    let fence_start = text.find("```")?;
    let after_open = &text[fence_start + 3..];
    let nl = after_open.find('\n')?;
    let info = after_open[..nl]
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let (filename, mime) = match info.as_str() {
        "markdown" | "md" => ("attached.md", "text/markdown"),
        "text" | "txt" => ("attached.txt", "text/plain"),
        "rust" | "rs" => ("attached.rs", "text/plain"),
        "python" | "py" => ("attached.py", "text/plain"),
        "typescript" | "ts" => ("attached.ts", "text/plain"),
        "javascript" | "js" => ("attached.js", "text/plain"),
        "wgsl" => ("attached.wgsl", "text/plain"),
        _ => return None,
    };
    let body_start = fence_start + 3 + nl + 1;
    let rest = &text[body_start..];
    let close = rest
        .find("\n```")
        .or_else(|| rest.strip_prefix("```").map(|_| 0usize))?;
    let body = rest[..close].trim_end();
    if body.is_empty() {
        return None;
    }
    let after_close_start = if rest[close..].starts_with("\n```") {
        close + 4
    } else {
        close + 3
    };
    let after_close = rest[after_close_start..]
        .find('\n')
        .map(|i| &rest[after_close_start + i + 1..])
        .unwrap_or("");
    let before = text[..fence_start].trim();
    let after = after_close.trim();
    let prompt = match (before.is_empty(), after.is_empty()) {
        (true, true) => String::new(),
        (false, true) => before.to_string(),
        (true, false) => after.to_string(),
        (false, false) => format!("{before}\n{after}"),
    };
    Some((
        prompt,
        Document {
            uri: format!("upload://{filename}"),
            name: filename.to_string(),
            text: body.to_string(),
            mime,
        },
    ))
}

fn split_inline_document(text: &str) -> (String, Option<String>) {
    let trimmed = text.trim();
    if let Some((first, rest)) = trimmed.split_once('\n') {
        let first = first.trim();
        if is_inline_question(first) && is_inline_document(rest) {
            return (first.to_string(), Some(rest.trim_start().to_string()));
        }
    }
    if let Some((body, last)) = trimmed.rsplit_once('\n') {
        let last = last.trim();
        if is_inline_question(last) && is_inline_document(body) {
            return (last.to_string(), Some(body.trim_end().to_string()));
        }
    }
    // No prompt line: only a headed block stands alone as a document.
    let headed = trimmed.starts_with("# ") || trimmed.contains("\n# ");
    if headed && is_inline_document(trimmed) {
        return (String::new(), Some(trimmed.to_string()));
    }
    (text.to_string(), None)
}

fn is_inline_question(line: &str) -> bool {
    line.ends_with('?') && line.chars().count() <= INLINE_QUESTION_MAX_CHARS
}

fn is_inline_document(text: &str) -> bool {
    text.chars().count() >= INLINE_DOCUMENT_MIN_CHARS
        && (text.lines().count() >= 8 || text.starts_with("# ") || text.contains("\n# "))
}

/// The prompt of a text part: an attached document is removed, and an inlined
/// document leaves only its question line.
/// A construction artifact is code or markup: the OpenAI response fences it so
/// a client renders it as a block, not as prose.
fn fence(artifact: &rheo_build::Artifact, rendered: String) -> String {
    let language = match artifact {
        rheo_build::Artifact::Rust(_) => "rust",
        rheo_build::Artifact::Code { language, .. } => language.as_str(),
        rheo_build::Artifact::Html(_) => "html",
        rheo_build::Artifact::Markdown(_) => "markdown",
        rheo_build::Artifact::Text(_) => "",
    };
    format!("```{language}\n{rendered}\n```")
}

fn prompt_text(text: &str) -> String {
    let (head, _) = split_attached_documents(text);
    if let Some((prompt, _)) = split_fenced_attachment(&head) {
        prompt
    } else {
        split_inline_document(&head).0
    }
}

fn content_text(message: &Value) -> Option<String> {
    let content = message.get("content")?;
    let user = message.get("role").and_then(Value::as_str) == Some("user");
    let prompt = |text: &str| {
        let (head, _) = split_attached_documents(text);
        if user {
            if let Some((prompt, _)) = split_fenced_attachment(&head) {
                prompt
            } else {
                split_inline_document(&head).0
            }
        } else {
            head
        }
    };
    if let Some(text) = content.as_str() {
        return Some(prompt(text));
    }
    content.as_array().map(|parts| {
        parts
            .iter()
            .filter_map(|part| {
                part.get("text").and_then(|v| {
                    v.as_str()
                        .or_else(|| v.get("value").and_then(Value::as_str))
                })
            })
            .map(prompt)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    })
}

struct RawImage {
    filename: String,
    bytes: Vec<u8>,
    mime: String,
}

fn file_part_filename(part: &Value) -> String {
    let file = part.get("file").unwrap_or(part);
    file.get("filename")
        .or_else(|| part.get("filename"))
        .and_then(Value::as_str)
        .unwrap_or("upload.bin")
        .to_string()
}

fn file_part_data(part: &Value) -> Option<&str> {
    let file = part.get("file").unwrap_or(part);
    file.get("file_data")
        .or_else(|| part.get("file_data"))
        .or_else(|| file.get("data"))
        .or_else(|| part.get("data"))
        .and_then(Value::as_str)
}

fn data_url_mime(data: &str) -> Option<&str> {
    data.strip_prefix("data:")
        .and_then(|rest| rest.split_once(',').map(|(meta, _)| meta))
        .map(|meta| meta.split(';').next().unwrap_or(""))
        .filter(|mime| !mime.is_empty())
}

fn is_imageish_extension(extension: &str) -> bool {
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "heic" | "avif"
    )
}

fn file_part_is_image(part: &Value) -> bool {
    let filename = file_part_filename(part);
    let mime = file_part_data(part).and_then(data_url_mime);
    mime.is_some_and(|mime| mime.to_ascii_lowercase().starts_with("image/"))
        || Path::new(&filename)
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(is_imageish_extension)
}

fn image_part_data(part: &Value, kind: &str) -> Result<Option<RawImage>, String> {
    match kind {
        "image_url" | "input_image" => {
            let url = part
                .get("image_url")
                .and_then(|value| {
                    value
                        .as_str()
                        .or_else(|| value.get("url").and_then(Value::as_str))
                })
                .or_else(|| part.get("url").and_then(Value::as_str))
                .ok_or_else(|| format!("{kind}: missing `image_url.url`"))?;
            let (bytes, mime) = decode_image_url(url)?;
            let filename = part
                .get("filename")
                .or_else(|| part.get("name"))
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| default_image_filename(&mime));
            let filename = normalize_image_filename(&filename, &mime, &bytes);
            let mime = image_mime(&filename);
            Ok(Some(RawImage {
                filename,
                bytes,
                mime,
            }))
        }
        "image" => {
            let filename = part
                .get("filename")
                .or_else(|| part.get("name"))
                .and_then(Value::as_str)
                .map(str::to_string);
            if let Some(source) = part.get("source") {
                let data = source
                    .get("data")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "image attachment: missing `source.data`".to_string())?;
                let bytes = decode_base64(data)?;
                let mime = source
                    .get("media_type")
                    .or_else(|| source.get("mime_type"))
                    .and_then(Value::as_str)
                    .unwrap_or("image/png")
                    .to_string();
                let filename = filename.unwrap_or_else(|| default_image_filename(&mime));
                let filename = normalize_image_filename(&filename, &mime, &bytes);
                let mime = image_mime(&filename);
                return Ok(Some(RawImage {
                    filename,
                    bytes,
                    mime,
                }));
            }
            if let Some(url) = part
                .get("image_url")
                .and_then(|value| {
                    value
                        .as_str()
                        .or_else(|| value.get("url").and_then(Value::as_str))
                })
                .or_else(|| part.get("url").and_then(Value::as_str))
            {
                let (bytes, mime) = decode_image_url(url)?;
                let filename = filename.unwrap_or_else(|| default_image_filename(&mime));
                let filename = normalize_image_filename(&filename, &mime, &bytes);
                let mime = image_mime(&filename);
                return Ok(Some(RawImage {
                    filename,
                    bytes,
                    mime,
                }));
            }
            if let Some(data) = part.get("data").and_then(Value::as_str) {
                let bytes = decode_base64(data)?;
                let mime = part
                    .get("mime_type")
                    .or_else(|| part.get("media_type"))
                    .and_then(Value::as_str)
                    .unwrap_or("image/png")
                    .to_string();
                let filename = filename.unwrap_or_else(|| default_image_filename(&mime));
                let filename = normalize_image_filename(&filename, &mime, &bytes);
                let mime = image_mime(&filename);
                return Ok(Some(RawImage {
                    filename,
                    bytes,
                    mime,
                }));
            }
            Err("image attachment: missing `source` or `image_url`".to_string())
        }
        "file" | "input_file" => {
            let filename = file_part_filename(part);
            let Some(data) = file_part_data(part) else {
                if file_part_is_image(part) {
                    return Err(format!("image attachment `{filename}` has no file_data"));
                }
                return Ok(None);
            };
            let mime = data_url_mime(data).map(str::to_string);
            let image_name = Path::new(&filename)
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(is_imageish_extension);
            if !(mime
                .as_deref()
                .is_some_and(|mime| mime.to_ascii_lowercase().starts_with("image/"))
                || image_name)
            {
                return Ok(None);
            }
            let (bytes, mime) = if data.starts_with("data:") {
                decode_image_url(data)?
            } else {
                (
                    decode_base64(data)?,
                    mime.unwrap_or_else(|| "image/png".to_string()),
                )
            };
            let filename = normalize_image_filename(&filename, &mime, &bytes);
            let mime = image_mime(&filename);
            Ok(Some(RawImage {
                filename,
                bytes,
                mime,
            }))
        }
        _ => Ok(None),
    }
}

fn decode_image_url(url: &str) -> Result<(Vec<u8>, String), String> {
    if let Some(rest) = url.strip_prefix("data:") {
        let (meta, body) = rest
            .split_once(',')
            .ok_or_else(|| "image data URL is missing `,`".to_string())?;
        if !meta
            .split(';')
            .any(|part| part.eq_ignore_ascii_case("base64"))
        {
            return Err("image data URL must be base64-encoded".to_string());
        }
        let mime = meta
            .split(';')
            .next()
            .filter(|mime| !mime.is_empty())
            .unwrap_or("image/png")
            .to_string();
        return Ok((decode_base64(body)?, mime));
    }
    if url.starts_with("http://") || url.starts_with("https://") {
        return Err(
            "remote image URLs are not fetched; send a base64 image_url data URL or a file part"
                .to_string(),
        );
    }
    Err("image_url must be a base64 data URL".to_string())
}

fn default_image_filename(mime: &str) -> String {
    let lower = mime.to_ascii_lowercase();
    match lower.as_str() {
        "image/jpeg" | "image/jpg" => "image.jpg".to_string(),
        "image/png" => "image.png".to_string(),
        "image/webp" => "image.webp".to_string(),
        "image/gif" => "image.gif".to_string(),
        other if other.starts_with("image/") => {
            let extension: String = other
                .trim_start_matches("image/")
                .chars()
                .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.'))
                .collect();
            if extension.is_empty() {
                "image.png".to_string()
            } else {
                format!("image.{extension}")
            }
        }
        _ => "image.png".to_string(),
    }
}

fn normalize_image_filename(filename: &str, mime: &str, bytes: &[u8]) -> String {
    let path = Path::new(filename);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("image");
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    if let Some(extension) = extension {
        if is_imageish_extension(&extension) {
            return filename.to_string();
        }
        if let Some(chosen) = choose_image_extension(mime, bytes) {
            return format!("{stem}.{chosen}");
        }
        return filename.to_string();
    }
    match choose_image_extension(mime, bytes) {
        Some(chosen) => format!("{stem}.{chosen}"),
        None => format!("{stem}.bin"),
    }
}

fn choose_image_extension(mime: &str, bytes: &[u8]) -> Option<String> {
    let lower = mime.to_ascii_lowercase();
    match lower.as_str() {
        "image/png" => return Some("png".to_string()),
        "image/jpeg" | "image/jpg" => return Some("jpg".to_string()),
        _ => {}
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Some("png".to_string());
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some("jpg".to_string());
    }
    let subtype = lower.strip_prefix("image/")?;
    let clean: String = subtype
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.'))
        .collect();
    (!clean.is_empty()).then_some(clean)
}

fn image_mime(filename: &str) -> String {
    match Path::new(filename)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png".to_string(),
        Some("jpg" | "jpeg") => "image/jpeg".to_string(),
        Some("webp") => "image/webp".to_string(),
        Some("gif") => "image/gif".to_string(),
        Some(other) if !other.is_empty() => format!("image/{other}"),
        _ => "application/octet-stream".to_string(),
    }
}

fn image_assessment_text(value: &Value) -> String {
    let shown = value
        .get("image")
        .and_then(Value::as_str)
        .unwrap_or("image");
    let dimensions = match (
        value.get("width").and_then(Value::as_u64),
        value.get("height").and_then(Value::as_u64),
    ) {
        (Some(width), Some(height)) => format!(" ({width}x{height})"),
        _ => String::new(),
    };
    let mut lines = vec![format!("image: {shown}{dimensions}")];
    let question = value
        .get("question")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if !question.is_empty() {
        lines.push(format!("question: {question}"));
    }
    let model = value
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("Gemma-4-12B");
    let runtime = value
        .get("runtime")
        .and_then(Value::as_str)
        .unwrap_or("llama.cpp");
    lines.push(format!(
        "model: {model} via {runtime} (local; advisory, not attested; boxes are estimates)"
    ));
    lines.push(String::new());
    lines.push(
        value
            .get("assessment")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string(),
    );
    lines.join("\n")
}

fn names_an_image(prompt: &str, images: &[ImageAttachment]) -> bool {
    const NOUNS: [&str; 16] = [
        "image",
        "images",
        "picture",
        "pictures",
        "photo",
        "photos",
        "photograph",
        "screenshot",
        "screenshots",
        "attachment",
        "attachments",
        "attached",
        "upload",
        "uploads",
        "uploaded",
        "file",
    ];
    let lower = prompt.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if words.iter().any(|word| NOUNS.contains(word)) {
        return true;
    }
    images.iter().any(|image| {
        let name = image
            .name
            .rsplit('/')
            .next()
            .unwrap_or(&image.name)
            .to_ascii_lowercase();
        let stem = name.split('.').next().unwrap_or(&name);
        words.contains(&name.as_str()) || (stem.chars().count() >= 3 && words.contains(&stem))
    })
}

fn follows_image_turn(messages: &[Value]) -> bool {
    messages
        .iter()
        .rev()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("assistant"))
        .and_then(content_text)
        .is_some_and(|text| {
            text.contains("advisory, not attested")
                || text.contains("Gemma-4-12B")
                || text.contains("\"advisory\"")
        })
}

fn atom_text(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches('.');
    parse_atom(text).ok().map(|_| text.to_string())
}

fn strip_prefix(text: &str, prefixes: &[&str]) -> Option<String> {
    prefixes.iter().find_map(|prefix| {
        text.strip_prefix(prefix)
            .map(str::trim)
            .filter(|rest| !rest.is_empty())
            .map(str::to_string)
    })
}

fn split_in(text: &str) -> (String, Option<String>) {
    for marker in [" in ", " from "] {
        if let Some((left, right)) = text.split_once(marker) {
            return (left.trim().to_string(), Some(right.trim().to_string()));
        }
    }
    (text.trim().to_string(), None)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn read_request(stream: &mut TcpStream) -> Result<Request, String> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(position) = find(&buffer, b"\r\n\r\n") {
            break position;
        }
        if buffer.len() > MAX_HEADER {
            return Err("request headers too large".to_string());
        }
        let read = stream.read(&mut chunk).map_err(|error| error.to_string())?;
        if read == 0 {
            return Err("empty request".to_string());
        }
        buffer.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().ok_or("missing request line")?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().ok_or("missing method")?.to_string();
    let path = parts
        .next()
        .ok_or("missing path")?
        .split('?')
        .next()
        .unwrap_or("/")
        .to_string();
    let mut content_length = 0usize;
    for line in lines {
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            content_length = value.trim().parse().map_err(|_| "invalid content-length")?;
        }
    }
    if content_length > MAX_BODY {
        return Err("request body too large".to_string());
    }
    let mut body = buffer[header_end + 4..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut chunk).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(content_length);
    Ok(Request { method, path, body })
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn write_reply(stream: &mut TcpStream, reply: Reply) -> Result<(), String> {
    let (status, content_type, body) = match reply {
        Reply::Json(status, value) => (
            status,
            "application/json",
            serde_json::to_vec(&value).map_err(|error| error.to_string())?,
        ),
        Reply::Empty(status) => (status, "application/json", Vec::new()),
        Reply::Stream(chunks) => {
            let mut body = String::new();
            for chunk in chunks {
                body.push_str("data: ");
                body.push_str(&chunk);
                body.push_str("\n\n");
            }
            body.push_str("data: [DONE]\n\n");
            (200, "text/event-stream", body.into_bytes())
        }
    };
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "Error",
    };
    let headers = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Connection: close\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type, Authorization, Mcp-Session-Id\r\n\
         Mcp-Session-Id: rheo-local\r\n\
         \r\n",
        body.len()
    );
    stream
        .write_all(headers.as_bytes())
        .and_then(|_| stream.write_all(&body))
        .and_then(|_| stream.flush())
        .map_err(|error| error.to_string())
}

fn json_error(status: u16, message: &str) -> Reply {
    Reply::Json(
        status,
        json!({"error":{"message":message,"type":"invalid_request_error"}}),
    )
}

fn jsonrpc_error(id: Value, code: i32, message: &str) -> Reply {
    Reply::Json(
        200,
        json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}),
    )
}

fn split_help(text: &str) -> (String, String) {
    let text = text.trim();
    if let Some((command, modifier)) = text.split_once(" -- ") {
        return (command.trim().to_string(), modifier.trim().to_string());
    }
    let mut words = text.split_whitespace();
    let command = words.next().unwrap_or("").to_string();
    let modifier = words.collect::<Vec<_>>().join(" ");
    (command, modifier)
}

/// A revision verb opens an imperative on the previous artifact. A prose
/// question in the same session is not a revision and still reaches the
/// reader.
/// A prompt that explicitly asks for a write (`overwrite`, `--yes`, `save`).
fn wants_write(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "and overwrite",
        " overwrite",
        "and save",
        "--yes",
        "apply the change",
    ]
    .iter()
    .any(|suffix| lower.contains(suffix))
}

/// Remove the write suffix so the mechanism parser sees only the mechanism.
fn strip_write_suffix(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    for suffix in [
        " and apply the change",
        " apply the change",
        " and apply",
        " and overwrite",
        " and save",
        " overwrite",
        " --yes",
    ] {
        if lower.ends_with(suffix) {
            return text[..text.len() - suffix.len()].trim_end().to_string();
        }
    }
    text.trim().to_string()
}

fn revise_verb(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    [
        "make", "change", "update", "set", "edit", "have", "add", "remove", "replace",
    ]
    .iter()
    .any(|verb| lower.starts_with(&format!("{verb} ")))
}

fn looks_like_question(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    if lower.ends_with('?') {
        return true;
    }
    const STARTS: &[&str] = &[
        "who ",
        "what ",
        "when ",
        "where ",
        "why ",
        "how ",
        "which ",
        "whose ",
        "is ",
        "are ",
        "was ",
        "were ",
        "does ",
        "did ",
        "can ",
        "could ",
        "should ",
        "would ",
        "will ",
        "tell me ",
        "explain ",
        "define ",
        "summarize ",
        "summarise ",
        "list ",
        "show ",
        "give ",
    ];
    STARTS.iter().any(|start| lower.starts_with(start))
}

fn research_text(text: &str) -> Option<String> {
    strip_prefix(text, &["research ", "look up ", "lookup "])
}

fn research_request(user: &str) -> Option<String> {
    let value: Value = serde_json::from_str(user).ok()?;
    let research = value.get("research")?;
    if let Some(query) = research.as_str() {
        return Some(query.to_string());
    }
    if research.as_bool() == Some(true) {
        return value
            .get("query")
            .and_then(Value::as_str)
            .map(str::to_string);
    }
    None
}

/// The one search implementer: the catalog's `WebSearch` capability first, so
/// the harness `websearch` is selected without a name heuristic. A legacy
/// `perplexity_*` row remains the fallback.
/// An explicit `{"read": path, "query": atom, "research": text}` request: the
/// document the reasoner reads, the atom it answers, and the optional search.
fn read_chain_request(user: &str) -> Option<(String, String, Option<String>)> {
    let value: Value = serde_json::from_str(user).ok()?;
    Some((
        value.get("read")?.as_str()?.to_string(),
        value.get("query")?.as_str()?.to_string(),
        value
            .get("research")
            .and_then(Value::as_str)
            .map(str::to_string),
    ))
}

/// The one local read implementer.
fn read_tool(catalog: &tooling::catalog::Catalog) -> Option<String> {
    match catalog
        .implementers(tooling::catalog::Capability::FileRead)
        .as_slice()
    {
        [spec] => Some(spec.name.clone()),
        _ => None,
    }
}

/// The reasoner program a read result carries: a `.rhl` file is the program,
/// a prose document contributes its first fenced `rhl` block.
fn rhl_program(path: &str, content: &str) -> Option<String> {
    if Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension == "rhl" || extension == "rheom")
    {
        return Some(content.to_string());
    }
    let start = content.find("```rhl")?;
    let rest = &content[start + "```rhl".len()..];
    let end = rest.find("```")?;
    Some(rest[..end].trim().to_string())
}

fn research_tool(catalog: &tooling::catalog::Catalog) -> Option<String> {
    let searches = catalog.implementers(tooling::catalog::Capability::WebSearch);
    if let [spec] = searches.as_slice() {
        return Some(spec.name.clone());
    }
    catalog
        .names()
        .into_iter()
        .find(|name| {
            name.contains("perplexity") && (name.ends_with("search") || name.ends_with("ask"))
        })
        .or_else(|| {
            catalog
                .names()
                .into_iter()
                .find(|name| name.contains("perplexity"))
        })
}

fn research_arguments(name: &str, query: &str) -> Value {
    if name.ends_with("ask") {
        json!({"messages":[{"role":"user","content":query}]})
    } else {
        json!({"query": query})
    }
}

fn is_document_name(value: &str) -> bool {
    let path = Path::new(value);
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("rhl" | "rheom" | "txt" | "md" | "pdf" | "json" | "tsv" | "lex")
    )
}

fn looks_like_read_target(root: &Path, raw: &str) -> bool {
    let path = raw.trim().trim_matches(['"', '\'']);
    if path.is_empty() || path.starts_with("rheo://") || path.starts_with("library://") {
        return false;
    }
    let candidate = Path::new(path);
    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        root.join(candidate)
    };
    joined.exists() || path.contains('/') || path.contains('\\') || path.contains('.')
}

/// Whether a turn names a document. The cached last attachment is inherited
/// only by a turn that says which document it means: a bare noun for a
/// document, or the document's own name. A prompt that names nothing is
/// answered on its own terms, never through an attachment it did not ask for.
fn names_a_document(prompt: &str, documents: &[Document]) -> bool {
    const NOUNS: [&str; 10] = [
        "document",
        "documents",
        "attachment",
        "attachments",
        "attached",
        "upload",
        "uploads",
        "uploaded",
        "file",
        "files",
    ];
    let lower = prompt.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if words.iter().any(|word| NOUNS.contains(word)) {
        return true;
    }
    documents
        .iter()
        .any(|document| document_names(&lower, document))
}

/// The codegen envelope as a readable preview: the plan, the generated
/// source, and the next step. A refusal is the CLI's own reason.
fn codegen_text(value: &Value) -> String {
    let reason = value.get("reason").and_then(Value::as_str).unwrap_or("");
    let code = value
        .get("reason_code")
        .and_then(Value::as_str)
        .unwrap_or("");
    if value.get("status").and_then(Value::as_str) == Some("refused") {
        return format!("refused: {reason}");
    }
    let mut lines = Vec::new();
    if let Some(rows) = value.get("rows").and_then(Value::as_array) {
        for row in rows {
            if let Some(detail) = row.get("detail").and_then(Value::as_str)
                && !detail.is_empty()
            {
                lines.push(detail.to_string());
            }
            if let Some(step) = row.get("step") {
                for file in step
                    .get("files")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let path = file.get("path").and_then(Value::as_str).unwrap_or("");
                    for edit in file
                        .get("edits")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        if let Some(source) = edit.get("new").and_then(Value::as_str)
                            && !source.trim().is_empty()
                        {
                            lines.push(format!("--- {path}\n{}", source.trim_end()));
                        }
                    }
                }
            }
        }
    }
    if code == "confirmation_required" {
        lines.push("next: --yes (or say `and overwrite`)".to_string());
    }
    lines.join("\n")
}

/// The envelope's rows as `label: detail` lines, shared by the workspace and
/// attached checks so both surfaces print one checker.
fn check_lines(value: &Value) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(rows) = value.get("rows").and_then(Value::as_array) {
        for row in rows {
            let detail = row.get("detail").and_then(Value::as_str).unwrap_or("");
            if detail.is_empty() {
                continue;
            }
            match row.get("label").and_then(Value::as_str) {
                Some(label) if !label.is_empty() => lines.push(format!("{label}: {detail}")),
                _ => lines.push(detail.to_string()),
            }
        }
    }
    lines
}

/// Rewrite a scratch-path citation to the attachment's own name in every
/// string of the envelope. The checker's law is unchanged; only the cite is.
fn rewrite_json_strings(value: &mut Value, from: &str, to: &str) {
    match value {
        Value::String(text) => *text = text.replace(from, to),
        Value::Array(items) => {
            for item in items {
                rewrite_json_strings(item, from, to);
            }
        }
        Value::Object(fields) => {
            for item in fields.values_mut() {
                rewrite_json_strings(item, from, to);
            }
        }
        _ => {}
    }
}

/// The code-reader verbs the service answers over an attached code document.
/// `simplify` belongs to the compaction route, so it is not here.
const CODE_VERBS: [&str; 5] = ["code review ", "explain ", "describe ", "audit ", "review "];

/// The rest of a code-reader question (`explain <rest>`), or `None` when the
/// prompt is not one of the closed code verbs.
/// Remove the first token that names one of the attached documents. The
/// service resolves the document relative to its root, so `@docs/a.md` and
/// `docs/a.md` are both targets even when the process cwd differs.
fn question_without_document(prompt: &str, documents: &[Document]) -> String {
    rheo_effect::request::strip_named_target(prompt, |bare| {
        documents.iter().any(|document| {
            let basename = document.name.rsplit('/').next().unwrap_or(&document.name);
            document_names(bare, document)
                || bare.ends_with(&document.name)
                || bare.ends_with(basename)
        })
    })
}

fn code_question(prompt: &str) -> Option<&str> {
    let text = prompt.trim();
    let lower = text.to_ascii_lowercase();
    if let Some(found) = CODE_VERBS.iter().find_map(|verb| {
        lower
            .strip_prefix(verb)
            .map(|_| text[verb.len()..].trim().trim_matches('"').trim())
    }) {
        return Some(found);
    }
    for (prefix, suffix) in [
        ("what does ", " do"),
        ("what does ", " return"),
        ("how does ", " work"),
        ("what is ", " for"),
    ] {
        let Some(rest) = lower.strip_prefix(prefix) else {
            continue;
        };
        let Some(core) = rest
            .strip_suffix(suffix)
            .or_else(|| rest.strip_suffix(&format!("{suffix}?")))
        else {
            continue;
        };
        let start = prefix.len();
        let end = start + core.len();
        let Some(found) = text.get(start..end) else {
            continue;
        };
        let found = found.trim().trim_matches(['`', '"', '\'']).trim();
        if !found.is_empty() {
            return Some(found);
        }
    }
    None
}

fn is_code_document(document: &Document) -> bool {
    rheo_code::code_reader::adapter_for(Path::new(&document.name)).is_some()
}

/// Whether a prompt names this document by its stem (or full name). The stem
/// must be at least three characters, so `a.rs` cannot match the article `a`.
fn document_names(target: &str, document: &Document) -> bool {
    let lower = target.to_ascii_lowercase();
    let words: Vec<&str> = lower
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let name = document.name.to_ascii_lowercase();
    let basename = name.rsplit('/').next().unwrap_or(&name);
    let stem = basename.split('.').next().unwrap_or(basename);
    words.contains(&name.as_str())
        || words.contains(&basename)
        || (stem.chars().count() >= 3 && words.contains(&stem))
}

fn code_document<'a>(target: &str, documents: &[&'a Document]) -> Option<&'a Document> {
    documents
        .iter()
        .copied()
        .find(|document| document_names(target, document))
}

/// A code-reader prompt names a function of the single saved code document:
/// the session-inheritance trigger for a follow-up that drops the file part.
fn code_function_named(prompt: &str, document: &Document) -> bool {
    if !is_code_document(document) {
        return false;
    }
    let Some(rest) = code_question(prompt) else {
        return false;
    };
    let (name, target) = match rest.rsplit_once(" in ") {
        Some((name, target)) if !name.trim().is_empty() => (name.trim(), Some(target.trim())),
        _ => (rest, None),
    };
    if let Some(target) = target
        && !document_names(target, document)
    {
        return false;
    }
    if name.is_empty() {
        return true;
    }
    let language = rheo_code::code_reader::language_of(Path::new(&document.name));
    rheo_code::code_reader::function_names(language, &document.text)
        .iter()
        .any(|function| function == name)
}

/// The diff under the name the caller cites: a workspace path or an
/// attachment's own name, never the scratch upload path.
fn unified_diff_named(name: &str, before: &str, after: &str) -> String {
    let old: Vec<&str> = before.trim_matches('\n').lines().collect();
    let new: Vec<&str> = after.trim_matches('\n').lines().collect();
    let name = name.strip_prefix("/").unwrap_or(name);
    let mut out = format!(
        "--- a/{name}\n+++ b/{name}\n@@ -1,{} +1,{} @@\n",
        old.len(),
        new.len()
    );
    for line in &old {
        out.push_str(&format!("-{line}\n"));
    }
    for line in &new {
        out.push_str(&format!("+{line}\n"));
    }
    out
}

struct SimplifyOutcome {
    text: String,
    compacted: String,
    orig_path: Option<PathBuf>,
    sound: bool,
}

/// The automatic library selection: the entry name for attribution and the
/// absolute text path for the reader.
#[derive(Clone, Debug)]
struct LibraryScope {
    entry: String,
    path: std::path::PathBuf,
}

/// One reader pack response: the first receipt and the two counts that prove
/// a shared content key entered once.
#[allow(dead_code)] // `signed`/`scopes` are the proof counts the pack test reads.
struct PackReport {
    receipt: Option<String>,
    signed: usize,
    scopes: usize,
}

impl SimplifyOutcome {
    fn try_explicit_save(&self, prompt: &str) -> Result<Option<String>, String> {
        let Some(orig_path) = self.orig_path.as_ref() else {
            return Ok(None);
        };
        if !self.sound || self.compacted.is_empty() {
            return Ok(None);
        }
        let tokens: Vec<String> = prompt.split_whitespace().map(str::to_string).collect();
        let low = prompt.to_lowercase();
        let mut synthetic = Vec::new();
        if tokens.iter().any(|t| t == "--overwrite") || low.contains("overwrite") {
            synthetic.push("--overwrite".to_string());
        } else if tokens.iter().any(|t| t == "--save-condensed")
            || low.contains("save as new file")
            || low.contains("save condensed")
        {
            synthetic.push("--save-condensed".to_string());
        } else if let Some(pair) = tokens.windows(2).find(|w| w[0] == "--out") {
            synthetic.push("--out".to_string());
            synthetic.push(pair[1].clone());
        } else {
            return Ok(None);
        }
        let (saved, _) =
            rheo_simplify::offer_or_save_condensed(orig_path, &self.compacted, &synthetic, false)?;
        let mut out = self.text.clone();
        if let Some(path) = saved {
            out.push_str(&format!("\nsaved: {path}\n"));
        }
        Ok(Some(out))
    }

    fn format_with_save_options(&self) -> String {
        let mut out = self.text.clone();
        if let Some(orig_path) = self.orig_path.as_ref()
            && self.sound
            && !self.compacted.is_empty()
        {
            let condensed = rheo_simplify::condensed_output_path(orig_path);
            out.push_str(&format!(
                "\nsave options: overwrite {} | save as {} (re-run with --overwrite, --save-condensed, or --out <file>)\n",
                orig_path.display(),
                condensed.display()
            ));
        }
        out
    }
}

fn is_ask_user_tool_name(name: &str) -> bool {
    let low = name.to_lowercase();
    low == "ask_user_question"
        || low.ends_with("_ask_user_question")
        || low == "ask_user"
        || low.ends_with("_ask_user")
}

fn ask_user_tool(tools: &[String]) -> Option<&str> {
    tools
        .iter()
        .map(String::as_str)
        .find(|name| is_ask_user_tool_name(name))
}

fn last_tool_call_name(messages: &[Value]) -> Option<String> {
    messages
        .iter()
        .rev()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("assistant"))
        .and_then(|message| message.get("tool_calls"))
        .and_then(Value::as_array)
        .and_then(|calls| calls.first())
        .and_then(|call| call.get("function"))
        .and_then(|func| func.get("name"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn ask_user_save_arguments(orig_path: &Path) -> Value {
    let condensed = rheo_simplify::condensed_output_path(orig_path);
    let condensed_name = condensed
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("condensed");
    let orig_name = orig_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("original");
    json!({
        "questions": [{
            "header": "Save condensed output",
            "question": format!("How would you like to save the condensed output for `{}`?", orig_path.display()),
            "options": [
                {
                    "label": format!("Save as {condensed_name}"),
                    "description": format!("Write to {} without overwriting the original", condensed.display())
                },
                {
                    "label": format!("Overwrite {orig_name}"),
                    "description": format!("Replace {} in place", orig_path.display())
                },
                {
                    "label": "Do not save",
                    "description": "Return the condensed output in chat only"
                }
            ]
        }]
    })
}

fn apply_save_choice(outcome: SimplifyOutcome, choice: &str) -> Result<String, String> {
    let Some(orig_path) = outcome.orig_path.as_ref() else {
        return Ok(outcome.text);
    };
    let low = choice.to_lowercase();
    let flag = if low.contains("overwrite") {
        Some("--overwrite")
    } else if low.contains("save as") || low.contains("condensed") || low.contains("new file") {
        Some("--save-condensed")
    } else {
        None
    };
    let mut out = outcome.text;
    if let Some(flag) = flag
        && outcome.sound
        && !outcome.compacted.is_empty()
    {
        let (saved, _) = rheo_simplify::offer_or_save_condensed(
            orig_path,
            &outcome.compacted,
            &[flag.to_string()],
            false,
        )?;
        if let Some(path) = saved {
            out.push_str(&format!("\nsaved: {path}\n"));
        }
    } else {
        out.push_str("\nnot saved (view only)\n");
    }
    Ok(out)
}

/// Whether the reader classifies the question as a term comparison (two
/// terms, not two documents): the shape that routes to one guessed document
/// instead of folding over a configured scope.
fn routes_as_term_comparison(question: &str) -> bool {
    rheo_read::query::is_term_comparison(question)
}

/// The reader's wire envelope as the chat answer: the rows' details are the
/// rendered answer, and the source entry (or target) is the citation.
/// Whether a reader answer reports that the scoped text attests nothing.
fn reader_unattested(answer: &str) -> bool {
    let trimmed = answer.trim_start();
    trimmed.starts_with("unknown:")
        || trimmed.starts_with("refused:")
        || trimmed.contains("\"status\":\"unknown\"")
        || trimmed.contains("\"status\": \"unknown\"")
        || trimmed.contains("\"status\":\"refused\"")
        || trimmed.contains("\"status\": \"refused\"")
}

fn turn_has_attachment(messages: &[Value]) -> bool {
    let Some(message) = messages
        .iter()
        .rev()
        .find(|message| is_user_message(message))
    else {
        return false;
    };
    let Some(content) = message.get("content") else {
        return false;
    };
    match content {
        Value::String(text) => {
            let (_, attached) = split_attached_documents(text);
            if !attached.is_empty() {
                return true;
            }
            let (_, inline) = split_inline_document(text);
            if inline.is_some() {
                return true;
            }
            split_fenced_attachment(text).is_some()
        }
        Value::Array(parts) => parts.iter().any(|part| {
            let kind = part.get("type").and_then(Value::as_str).unwrap_or("");
            (kind == "file" || kind == "input_file") && !file_part_is_image(part)
        }),
        _ => false,
    }
}

fn documents_in_scope(prompt: &str, turn_attached: bool, documents: &[Document]) -> bool {
    if documents.is_empty() {
        return false;
    }
    if turn_attached || names_a_document(prompt, documents) {
        return true;
    }
    if rheo_read::discourse::is_shaped(prompt) {
        return true;
    }
    if matches!(
        rheo_simplify::classify_intent(prompt),
        rheo_simplify::AskIntent::Compact | rheo_simplify::AskIntent::AuditLogic
    ) {
        return true;
    }
    if documents
        .iter()
        .any(|document| code_function_named(prompt, document))
    {
        return true;
    }
    documents.iter().any(is_code_document)
        && CODE_VERBS
            .iter()
            .any(|verb| prompt.trim_start().to_ascii_lowercase().starts_with(verb))
}

/// Map internal scratch upload paths (`.../cache/reader/(src/)?doc{i}.{ext}`)
/// back to the caller's original document filename so internal cache layout
/// never leaks into replies or citations.
fn mask_upload_paths(text: &str, documents: &[Document], cache_dir: &Path) -> String {
    let mut out = text.to_string();
    let reader_dir = cache_dir.join("reader");
    for (index, document) in documents.iter().enumerate() {
        let ext = Path::new(&document.name)
            .extension()
            .and_then(|ext| ext.to_str())
            .filter(|ext| ext.len() <= 5)
            .unwrap_or("txt");
        let stem = format!("doc{index}.{ext}");
        let candidates = [
            reader_dir.join("src").join(&stem).display().to_string(),
            reader_dir.join(&stem).display().to_string(),
            format!("cache/reader/src/{stem}"),
            format!("cache/reader/{stem}"),
        ];
        for candidate in candidates {
            if out.contains(&candidate) {
                out = out.replace(&candidate, &document.name);
            }
        }
    }
    out
}

/// Structural cue that the user wants a diff/comparison across attached
/// documents (any domain: contracts, specs, RFCs, changelogs, policies).
fn is_document_diff_question(prompt: &str) -> bool {
    let lower = prompt.to_ascii_lowercase();
    const PHRASES: &[&str] = &[
        "what changed",
        "changed between",
        "changes between",
        "difference between",
        "differences between",
        "diff between",
        "compare ",
        "comparison between",
        "what differs",
        "how do they differ",
        "how does it differ",
        "what was modified",
        "what was revised",
        "what was updated",
        "what is different",
    ];
    if PHRASES.iter().any(|phrase| lower.contains(phrase)) {
        return true;
    }
    lower
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|word| matches!(word, "diff" | "changelog" | "amendment" | "redline"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct DiffClause {
    page: usize,
    raw: String,
    key: String,
    value: String,
    polarity: bool,
    numbers: Vec<String>,
}

/// Canonical `(subject, predicate)` split over a prose sentence for general
/// structural diffing and secondary cross-checks. Zero domain vocabulary:
/// splits only on syntactic copulas, modals, and auxiliary verbs.
fn split_clause_key_value(sentence: &str) -> Option<(String, String, bool)> {
    const PIVOTS: &[&str] = &[
        " shall not ",
        " must not ",
        " may not ",
        " will not ",
        " does not ",
        " do not ",
        " did not ",
        " cannot ",
        " is not ",
        " are not ",
        " was not ",
        " were not ",
        " has not ",
        " have not ",
        " can not ",
        " shall ",
        " must ",
        " may ",
        " will ",
        " should ",
        " applies ",
        " governs ",
        " last for ",
        " lasts for ",
        " expires ",
        " terminates ",
        " requires ",
        " includes ",
        " excludes ",
        " is ",
        " are ",
        " was ",
        " were ",
        " has ",
        " have ",
        " costs ",
        " equals ",
        " takes ",
    ];
    let compact = sentence
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches(['.', '!', '?'])
        .to_string();
    let lower = compact.to_ascii_lowercase();
    for pivot in PIVOTS {
        if let Some(at) = lower.find(pivot) {
            let subject = lower[..at]
                .trim()
                .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != ' ')
                .split_whitespace()
                .filter(|w| !matches!(*w, "the" | "a" | "an" | "this" | "that" | "each" | "all"))
                .collect::<Vec<_>>()
                .join(" ");
            let rest = lower[at + pivot.len()..].trim().to_string();
            if subject.len() < 3 || rest.is_empty() {
                continue;
            }
            let polarity = !pivot.contains("not");
            let pred_base = pivot.trim().trim_end_matches(" not").trim().to_string();
            // Include a trailing passive participle (`is entered` vs `is governed`)
            // so distinct passive predicates never collide under `{subject}|is`.
            let first_rest = rest
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_matches(|ch: char| !ch.is_alphanumeric());
            let key = if matches!(pred_base.as_str(), "is" | "are" | "was" | "were")
                && first_rest.len() >= 4
                && first_rest.ends_with("ed")
            {
                format!("{subject}|{pred_base} {first_rest}")
            } else {
                format!("{subject}|{pred_base}")
            };
            return Some((key, rest, polarity));
        }
    }
    None
}

fn extract_numbers(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit()
            || (ch == '.' && !current.is_empty())
            || (ch == ',' && !current.is_empty())
        {
            current.push(ch);
        } else if !current.is_empty() {
            let cleaned = current
                .trim_matches(|c| c == '.' || c == ',')
                .replace(',', "");
            if !cleaned.is_empty() {
                out.push(cleaned);
            }
            current.clear();
        }
    }
    if !current.is_empty() {
        let cleaned = current
            .trim_matches(|c| c == '.' || c == ',')
            .replace(',', "");
        if !cleaned.is_empty() {
            out.push(cleaned);
        }
    }
    out
}

fn extract_diff_clauses(document: &Document) -> Vec<DiffClause> {
    let mut clauses = Vec::new();
    for page in rheo_read::reader::pages(&document.text) {
        for sentence in rheo_read::reader::sentences(&page.text) {
            let compact = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
            if compact.len() < 8 {
                continue;
            }
            let (key, value, polarity) = match split_clause_key_value(&compact) {
                Some(parts) => parts,
                None => (compact.to_ascii_lowercase(), String::new(), true),
            };
            let numbers = extract_numbers(&compact);
            clauses.push(DiffClause {
                page: page.number,
                raw: compact,
                key,
                value,
                polarity,
                numbers,
            });
        }
    }
    clauses
}

/// General structural diff over two attached prose documents. Reports
/// `shared`, `revised` (same normalized `(subject, predicate)` key or high
/// token overlap with changed value/polarity/number), `removed`, and `added`,
/// citing both caller filenames and page numbers.
fn two_doc_structural_diff(documents: &[Document], json: bool) -> Intent {
    let left = &documents[0];
    let right = &documents[1];
    let left_clauses = extract_diff_clauses(left);
    let right_clauses = extract_diff_clauses(right);

    let mut matched_right = vec![false; right_clauses.len()];
    let mut shared = 0usize;
    let mut revised: Vec<(String, String, String)> = Vec::new();
    let mut removed: Vec<String> = Vec::new();

    let norm_raw = |s: &str| {
        s.to_ascii_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };

    let token_set = |s: &str| -> std::collections::BTreeSet<String> {
        s.to_ascii_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|w| {
                w.len() >= 3
                    && !matches!(
                        *w,
                        "the"
                            | "and"
                            | "for"
                            | "with"
                            | "from"
                            | "that"
                            | "this"
                            | "shall"
                            | "must"
                            | "are"
                            | "was"
                            | "were"
                    )
            })
            .map(str::to_string)
            .collect()
    };

    for lc in &left_clauses {
        let lnorm = norm_raw(&lc.raw);
        // 1. Exact sentence match.
        if let Some((ri, _)) = right_clauses
            .iter()
            .enumerate()
            .find(|(ri, rc)| !matched_right[*ri] && norm_raw(&rc.raw) == lnorm)
        {
            matched_right[ri] = true;
            shared += 1;
            continue;
        }
        // 2. Shared canonical (subject, predicate) key with changed value/polarity.
        if lc.key.contains('|')
            && let Some((ri, rc)) = right_clauses
                .iter()
                .enumerate()
                .find(|(ri, rc)| !matched_right[*ri] && rc.key == lc.key)
        {
            matched_right[ri] = true;
            if rc.value == lc.value && rc.polarity == lc.polarity {
                shared += 1;
            } else {
                revised.push((
                    format!("{} p{}: \"{}\"", left.name, lc.page, lc.raw),
                    format!("{} p{}: \"{}\"", right.name, rc.page, rc.raw),
                    format!(
                        "{}: {}",
                        lc.key.replace('|', " "),
                        if lc.polarity != rc.polarity {
                            "polarity changed"
                        } else if lc.numbers != rc.numbers {
                            "value changed"
                        } else {
                            "text revised"
                        }
                    ),
                ));
            }
            continue;
        }
        // 3. Fallback: high lexical overlap (>= 0.5 Jaccard) with changed number/text.
        let ltoks = token_set(&lc.raw);
        if ltoks.len() >= 3 {
            let mut best: Option<(usize, usize, usize)> = None;
            for (ri, rc) in right_clauses.iter().enumerate() {
                if matched_right[ri] {
                    continue;
                }
                let rtoks = token_set(&rc.raw);
                let inter = ltoks.intersection(&rtoks).count();
                let union = ltoks.union(&rtoks).count();
                if union > 0 && inter * 2 >= union {
                    let replace = best.is_none_or(|(_, bi, bu)| inter * bu > bi * union);
                    if replace {
                        best = Some((ri, inter, union));
                    }
                }
            }
            if let Some((ri, _, _)) = best {
                matched_right[ri] = true;
                let rc = &right_clauses[ri];
                revised.push((
                    format!("{} p{}: \"{}\"", left.name, lc.page, lc.raw),
                    format!("{} p{}: \"{}\"", right.name, rc.page, rc.raw),
                    if lc.numbers != rc.numbers {
                        "value changed".to_string()
                    } else {
                        "clause revised".to_string()
                    },
                ));
                continue;
            }
        }
        removed.push(format!("{} p{}: \"{}\"", left.name, lc.page, lc.raw));
    }

    let added: Vec<String> = right_clauses
        .iter()
        .enumerate()
        .filter(|(ri, _)| !matched_right[*ri])
        .map(|(_, rc)| format!("{} p{}: \"{}\"", right.name, rc.page, rc.raw))
        .collect();

    let differs = !revised.is_empty() || !removed.is_empty() || !added.is_empty();
    let interference =
        rheo_host::holon_router::compare_sources(&left.name, &left.text, &right.name, &right.text);
    let interference_text = rheo_host::holon_router::render_interference(&interference);
    let mut lines = vec![format!(
        "comparison: {} vs {} (coverage 2/2)",
        left.name, right.name
    )];
    lines.push(format!("shared: {shared}"));
    for (old, new, reason) in &revised {
        lines.push(format!("revised ({reason}): {old} -> {new}"));
    }
    for line in &removed {
        lines.push(format!("removed: {line}"));
    }
    for line in &added {
        lines.push(format!("added: {line}"));
    }
    if !interference_text.is_empty() {
        lines.push(format!("interference:\n{interference_text}"));
    }
    lines.push(format!(
        "verdict: {}",
        if differs { "differs" } else { "same" }
    ));
    let text = lines.join("\n");

    if json {
        Intent::Direct(json!({
            "status": "supported",
            "kind": "comparison",
            "answer": text,
            "shared": shared,
            "revised": revised.iter().map(|(o, n, r)| json!({"from": o, "to": n, "reason": r})).collect::<Vec<_>>(),
            "removed": removed,
            "added": added,
            "interference": interference,
            "differs": differs,
            "cites": [left.name, right.name],
            "source": {"kind": "explicit", "target": format!("{} vs {}", left.name, right.name)},
        }))
    } else {
        Intent::Observed(text)
    }
}

/// Separate `Attributed` (reported speech: claimed/alleged/said/stated/rumored)
/// from `Observed` (direct observation: observed/measured/verified/confirmed)
/// sentences in a single attached document when the prompt asks about truth,
/// contradiction, reliability, or what happened.
fn attribution_tier_answer(prompt: &str, document: &Document, json: bool) -> Option<Intent> {
    const ATTRIBUTED_CUES: &[&str] = &[
        " claimed that ",
        " alleged that ",
        " said that ",
        " stated that ",
        " reported that ",
        " rumored that ",
        " suggested that ",
        " asserted that ",
        " believes that ",
        " believed that ",
    ];
    const OBSERVED_CUES: &[&str] = &[
        " observed that ",
        " measured that ",
        " verified that ",
        " confirmed that ",
        " logged that ",
        " recorded that ",
        " witnessed that ",
    ];
    let lower_prompt = prompt.to_ascii_lowercase();
    let asks_about_tier = [
        "contradict",
        "conflict",
        "true",
        "false",
        "reliable",
        "trust",
        "observed",
        "claimed",
        "actually",
        "evidence",
        "happened",
        "status",
        "tier",
        "consistent",
        "what do we know",
    ]
    .iter()
    .any(|cue| lower_prompt.contains(cue));
    if !asks_about_tier {
        return None;
    }
    let mut attributed: Vec<(usize, String, String)> = Vec::new();
    let mut observed: Vec<(usize, String, String)> = Vec::new();
    for page in rheo_read::reader::pages(&document.text) {
        for sentence in rheo_read::reader::sentences(&page.text) {
            let compact = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
            let lower = compact.to_ascii_lowercase();
            if let Some(cue) = ATTRIBUTED_CUES.iter().find(|cue| lower.contains(**cue)) {
                let inner = lower
                    .split_once(cue)
                    .map(|(_, rest)| rest.trim().trim_end_matches(['.', '!', '?']).to_string())
                    .unwrap_or_default();
                attributed.push((page.number, compact, inner));
            } else if let Some(cue) = OBSERVED_CUES.iter().find(|cue| lower.contains(**cue)) {
                let inner = lower
                    .split_once(cue)
                    .map(|(_, rest)| rest.trim().trim_end_matches(['.', '!', '?']).to_string())
                    .unwrap_or_default();
                observed.push((page.number, compact, inner));
            }
        }
    }
    if attributed.is_empty() || observed.is_empty() {
        return None;
    }
    let mut conflicts = Vec::new();
    for (op, os, oi) in &observed {
        let Some((ok, ov, opol)) = split_clause_key_value(oi) else {
            continue;
        };
        for (ap, a_s, ai) in &attributed {
            let Some((ak, av, apol)) = split_clause_key_value(ai) else {
                continue;
            };
            if ok == ak && (opol != apol || (ov != av && !extract_numbers(oi).is_empty())) {
                conflicts.push(format!(
                    "conflict (observed overrides attributed): {} p{}: \"{os}\" vs {} p{}: \"{a_s}\"",
                    document.name, op, document.name, ap
                ));
            }
        }
    }
    let mut lines = vec![format!("source: {}", document.name)];
    for (page, sentence, _) in &observed {
        lines.push(format!("observed ({} p{page}): {sentence}", document.name));
    }
    for (page, sentence, _) in &attributed {
        lines.push(format!(
            "attributed ({} p{page}, unverified report): {sentence}",
            document.name
        ));
    }
    for conflict in &conflicts {
        lines.push(conflict.clone());
    }
    lines.push(
        "note: attributed speech is never upgraded to observed fact; observed evidence takes precedence on direct conflict"
            .to_string(),
    );
    let text = lines.join("\n");
    if json {
        Some(Intent::Direct(json!({
            "status": "supported",
            "kind": "attribution_tiers",
            "answer": text,
            "observed": observed.iter().map(|(p, s, _)| json!({"page": p, "sentence": s, "tier": "Observed"})).collect::<Vec<_>>(),
            "attributed": attributed.iter().map(|(p, s, _)| json!({"page": p, "sentence": s, "tier": "Attributed"})).collect::<Vec<_>>(),
            "conflicts": conflicts,
            "cites": [document.name],
            "source": {"kind": "explicit", "target": document.name},
        })))
    } else {
        Some(Intent::Observed(text))
    }
}

struct CrossCheckClaim {
    subject: String,
    predicate: String,
    value: String,
    polarity: bool,
    numbers: Vec<String>,
}

fn extract_cross_check_claims(answer: &str) -> Vec<CrossCheckClaim> {
    let mut out = Vec::new();
    for line in answer.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("note:")
            || trimmed.starts_with("source:")
            || trimmed.starts_with("cross-reference")
            || trimmed.starts_with("coverage:")
        {
            continue;
        }
        // Strip leading labels like `answer: `, `- p1: `, etc.
        let candidate = trimmed
            .split_once("—")
            .map(|(_, rest)| rest.trim())
            .or_else(|| trimmed.split_once(':').map(|(_, rest)| rest.trim()))
            .unwrap_or(trimmed);
        if let Some((key, value, polarity)) = split_clause_key_value(candidate)
            && let Some((subject, predicate)) = key.split_once('|')
        {
            let subject = subject.trim();
            let predicate = predicate.trim();
            if subject.len() >= 5
                && !matches!(
                    subject,
                    "there"
                        | "these"
                        | "those"
                        | "their"
                        | "study"
                        | "trial"
                        | "results"
                        | "agreement"
                        | "document"
                        | "section"
                        | "company"
                        | "party"
                )
                && predicate.len() >= 2
                && !value.is_empty()
            {
                let numbers = extract_numbers(&value);
                out.push(CrossCheckClaim {
                    subject: subject.to_string(),
                    predicate: predicate.to_string(),
                    value,
                    polarity,
                    numbers,
                });
            }
        }
    }
    out.truncate(3);
    out
}

fn compare_claim_to_sentence(claim: &CrossCheckClaim, sentence: &str) -> Option<&'static str> {
    let (key, value, polarity) = split_clause_key_value(sentence)?;
    let (subject, predicate) = key.split_once('|')?;
    if subject.trim() != claim.subject || predicate.trim() != claim.predicate {
        return None;
    }
    let other_numbers = extract_numbers(&value);
    if claim.polarity != polarity {
        return Some("contradicts");
    }
    if !claim.numbers.is_empty() && !other_numbers.is_empty() {
        return if claim.numbers == other_numbers {
            Some("corroborates")
        } else {
            Some("contradicts")
        };
    }
    let norm = |s: &str| {
        s.split(|ch: char| !ch.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    if norm(&value) == norm(&claim.value) {
        Some("corroborates")
    } else {
        None
    }
}

fn reader_envelope_view(value: &Value) -> (String, Vec<String>) {
    let mut lines = Vec::new();
    let mut cites = Vec::new();
    if let Some(rows) = value.get("rows").and_then(Value::as_array) {
        // A labeled answer row already carries the full reply; the witness
        // rows repeat member reasons and quotes for machine clients. The
        // chat answer keeps only the answer row (and cites every row).
        let labeled_answer = rows
            .iter()
            .any(|row| row.get("label").and_then(Value::as_str) == Some("answer"));
        for row in rows {
            let is_answer = row.get("label").and_then(Value::as_str) == Some("answer");
            if (!labeled_answer || is_answer)
                && let Some(detail) = row.get("detail").and_then(Value::as_str)
                && !detail.is_empty()
                && !lines.iter().any(|line| line == detail)
            {
                lines.push(detail.to_string());
            }
            if let Some(spans) = row.get("spans").and_then(Value::as_array) {
                for span in spans.iter().filter_map(Value::as_str) {
                    cites.push(span.to_string());
                }
            }
        }
    }
    if cites.is_empty() {
        if let Some(entry) = value
            .get("source")
            .and_then(|source| source.get("entry"))
            .and_then(Value::as_str)
        {
            cites.push(entry.to_string());
        } else if let Some(target) = value.get("target").and_then(Value::as_str) {
            cites.push(target.to_string());
        }
    }
    (lines.join("\n"), cites)
}

impl Server {
    fn simplify_for_chat(
        &self,
        prompt: &str,
        system_program: Option<&str>,
        documents: &[Document],
    ) -> Option<Result<SimplifyOutcome, String>> {
        // A document-level consistency question is a reader query, not a
        // compaction request, even though both registers mention contradictions.
        if rheo_read::query::is_consistency_question(prompt) {
            return None;
        }
        let intent = rheo_simplify::classify_intent(prompt);
        if !matches!(
            intent,
            rheo_simplify::AskIntent::Compact | rheo_simplify::AskIntent::AuditLogic
        ) {
            return None;
        }
        let tokens: Vec<String> = prompt
            .split_whitespace()
            .flat_map(|t| {
                // Extract target from markdown links like `[label](path)` as well as plain tokens.
                let mut out = Vec::new();
                if let Some(start) = t.find("](")
                    && let Some(end) = t[start + 2..].find(')')
                {
                    out.push(t[start + 2..start + 2 + end].to_string());
                }
                let trimmed =
                    t.trim_matches(|c: char| matches!(c, ',' | ';' | '"' | '\'' | '`' | '(' | ')'));
                if !trimmed.is_empty() {
                    out.push(trimmed.to_string());
                }
                out
            })
            .collect();

        // 1. Look for a `.rhl` or prose file token in the prompt (workspace-relative or absolute).
        let mut rhl_path: Option<PathBuf> = None;
        let mut prose_path: Option<PathBuf> = None;
        let mut code_path: Option<(PathBuf, bool)> = None;
        for tok in &tokens {
            if tok.starts_with('-') {
                continue;
            }
            let candidate = Path::new(tok);
            let resolved = if candidate.is_absolute() || candidate.exists() {
                candidate.to_path_buf()
            } else {
                self.host.root().join(candidate)
            };
            if !resolved.is_file() {
                continue;
            }
            let ext = resolved
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext == "rhl" {
                rhl_path = Some(resolved);
                break;
            } else if rheo_code::code_reader::adapter_for(&resolved).is_some() {
                let workspace =
                    candidate.is_absolute() || self.host.root().join(candidate).is_file();
                code_path = Some((resolved, workspace));
                break;
            } else if matches!(ext.as_str(), "txt" | "md" | "pdf") {
                prose_path = Some(resolved);
                break;
            }
        }

        // 2. `.rhl` file or inline `system_program`.
        if let Some(path) = rhl_path {
            return Some(simplify_rhl_file(Some(path), None, prompt));
        }
        if let Some(program) = system_program {
            return Some(simplify_rhl_file(None, Some(program.to_string()), prompt));
        }
        if let Some((path, workspace)) = code_path {
            return Some(self.code_simplify(&path, workspace, prompt, None));
        }

        // 3. Prose file or uploaded document.
        let doc_target = if let Some(path) = prose_path {
            Some((path, true, None))
        } else if !documents.is_empty() {
            match self.upload_paths(documents) {
                Ok(mut paths) => paths
                    .pop()
                    .map(|p| (p, false, documents.last().map(|d| d.name.as_str()))),
                Err(e) => return Some(Err(e)),
            }
        } else {
            None
        };
        if let Some((path, is_workspace_file, display)) = doc_target {
            if rheo_code::code_reader::adapter_for(&path).is_some() {
                return Some(self.code_simplify(&path, is_workspace_file, prompt, display));
            }
            if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("rhl"))
            {
                return Some(simplify_rhl_file(
                    is_workspace_file.then(|| path.clone()),
                    (!is_workspace_file)
                        .then(|| fs::read_to_string(&path).ok())
                        .flatten(),
                    prompt,
                ));
            }
            let mut effective_tokens = tokens;
            let has_scope_flag = effective_tokens.iter().any(|a| {
                a == "--chapter"
                    || a == "--pages"
                    || a.starts_with("--chapter=")
                    || a.starts_with("--pages=")
            });
            if !has_scope_flag && let Some(ch) = rheo_simplify::extract_chapter_cue(prompt) {
                effective_tokens.push("--chapter".to_string());
                effective_tokens.push(ch);
            }
            let mut result =
                self.compact_prose_for_chat(&path, is_workspace_file, &effective_tokens, display);
            if let Ok(ref mut outcome) = result
                && !rheo_simplify::wants_page_numbers(prompt)
            {
                outcome.text = rheo_simplify::strip_page_markers(&outcome.text);
            }
            return Some(result);
        }
        None
    }

    /// A code question over an attached code document: the reader's audit or
    /// one function's explanation, with the attachment's name and declaration
    /// line as the citation. The scratch upload is an implementation detail,
    /// never the cite. The reader owns the law; this only routes and formats.
    fn attached_code_answer(
        &self,
        user: &str,
        documents: &[Document],
        json: bool,
    ) -> Option<Result<Intent, String>> {
        let rest = code_question(user)?;
        let code: Vec<&Document> = documents.iter().filter(|d| is_code_document(d)).collect();
        if code.is_empty() {
            return None;
        }
        let (name, target) = match rest.rsplit_once(" in ") {
            Some((name, target)) if !name.trim().is_empty() => {
                (Some(name.trim()), Some(target.trim()))
            }
            _ => (None, None),
        };
        let identifier = !rest.is_empty()
            && rest
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ':' | '.'));
        let (function, document) = match target {
            Some(target) => {
                // A target that is not an attached code document is another
                // route's question (a prose document, a workspace path).
                let document = code_document(target, &code)?;
                (name, document)
            }
            None => {
                if let Some(document) = code_document(rest, &code) {
                    (None, document)
                } else if code.len() == 1 && (rest.is_empty() || identifier) {
                    (if rest.is_empty() { None } else { Some(rest) }, code[0])
                } else if code.len() > 1 && identifier {
                    return Some(Err(format!(
                        "refused: name the code document: {}",
                        code.iter()
                            .map(|document| document.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )));
                } else {
                    return None;
                }
            }
        };
        let paths = match self.upload_paths(std::slice::from_ref(document)) {
            Ok(paths) => paths,
            Err(reason) => return Some(Err(reason)),
        };
        let Some(path) = paths.first() else {
            return Some(Err(
                "the attached code document could not be written".to_string()
            ));
        };
        let source = match fs::read_to_string(path) {
            Ok(source) => source,
            Err(error) => return Some(Err(format!("{}: {error}", document.name))),
        };
        let language = rheo_code::code_reader::language_of(path);
        let cited = |name: &str| {
            rheo_code::code_reader::declaration_signature(language, &source, name)
                .ok()
                .map(|(_, line)| format!("{}:{line}", document.name))
                .unwrap_or_else(|| document.name.clone())
        };
        let (text, cites) = match function {
            Some(name) => match rheo_code::code_reader::explain(language, &source, name) {
                Ok(sentence) => {
                    let cite = cited(name);
                    (format!("{name}: {sentence} [{cite}]"), vec![cite])
                }
                Err(reason) => return Some(Ok(Intent::Refuse(reason))),
            },
            None => {
                let report = rheo_code::code_reader::audit(language, &source);
                let explained = report.iter().filter(|f| f.outcome.is_ok()).count();
                let plural = if report.len() == 1 { "" } else { "s" };
                let mut text = format!(
                    "{}: {} function{plural}, {explained} explained, {} refused\n",
                    document.name,
                    report.len(),
                    report.len() - explained
                );
                let mut cites = Vec::new();
                for function in &report {
                    let cite = cited(&function.name);
                    match &function.outcome {
                        Ok(outcome) => {
                            text.push_str(&format!("  {} [{}]: {outcome}\n", function.name, cite));
                        }
                        Err(reason) => {
                            text.push_str(&format!(
                                "  {} [{}] refused: {reason}\n",
                                function.name, cite
                            ));
                        }
                    }
                    cites.push(cite);
                }
                (text, cites)
            }
        };
        let text = text.trim_end().to_string();
        if json {
            let status = if cites.is_empty() {
                "refused"
            } else {
                "supported"
            };
            return Some(Ok(Intent::Direct(json!({
                "status": status,
                "kind": "code",
                "answer": text,
                "cites": cites,
            }))));
        }
        Some(Ok(Intent::Observed(text)))
    }

    /// A code document or a named code file: the optimizer's unified diff,
    /// read-only by default. A workspace file is written only with `--write`,
    /// `--yes`, or an overwrite/save word; an uploaded code document has no
    /// persistent path, so its diff is the answer.
    fn code_simplify(
        &self,
        path: &Path,
        workspace: bool,
        prompt: &str,
        display: Option<&str>,
    ) -> Result<SimplifyOutcome, String> {
        let low = prompt.to_ascii_lowercase();
        let write = low.contains("overwrite")
            || low.contains("--write")
            || low.contains("--yes")
            || prompt
                .split_whitespace()
                .any(|token| matches!(token, "--write" | "--yes" | "-y"));
        let report = if write && workspace {
            rheo_host::update::optimize_file(path)?
        } else {
            rheo_host::update::preview_file(path)?
        };
        let name = display
            .map(str::to_string)
            .unwrap_or_else(|| path.display().to_string());
        let mut text = format!(
            "{name}: {} rewrite{} proposed, {} refused\n",
            report.edits.len(),
            if report.edits.len() == 1 { "" } else { "s" },
            report.refused.len()
        );
        for edit in &report.edits {
            text.push_str(&format!("  {}\n", edit.name));
            text.push_str(&unified_diff_named(&name, &edit.before, &edit.after));
        }
        for (name, reason) in &report.refused {
            text.push_str(&format!("  {name:<24} refused: {reason}\n"));
        }
        Ok(SimplifyOutcome {
            text,
            compacted: String::new(),
            orig_path: None,
            sound: true,
        })
    }

    /// The persistent reader cache for chat documents: the sidecar's root.
    /// `serve clear cache` removes this directory already.
    fn reader_cache(&self) -> std::path::PathBuf {
        self.host.cache_dir().join("reader")
    }

    /// The one `rheo-read --compact` command for a chat document.
    fn compact_command(
        &self,
        reader: &Path,
        path: &Path,
        wordnet: &Path,
        tokens: &[String],
        json: bool,
    ) -> Command {
        let mut cmd = Command::new(reader);
        rheo_effect::reader_contract(&mut cmd);
        cmd.arg("--compact")
            .arg("--text")
            .arg(path)
            .arg("--wordnet")
            .arg(wordnet)
            // The service's persistent reader cache: graphs and derived
            // knowledge survive a turn, and `serve clear cache` removes it.
            .arg("--cache")
            .arg(self.reader_cache());
        for flag in ["--chapter", "--pages", "--roster"] {
            if let Some(pair) = tokens.windows(2).find(|w| w[0] == flag) {
                cmd.arg(flag).arg(&pair[1]);
            }
        }
        if json {
            cmd.arg("--json");
        }
        cmd
    }

    /// The reader's own pack proof for one declared claim against one
    /// document. The service does not re-implement the contradiction: it asks
    /// the reader for the pack receipt and returns it.
    /// The automatic global-library scope: the same ranked entry the CLI
    /// selects, when no configured reader source exists.
    fn library_scope(&self, question: &str) -> Option<LibraryScope> {
        if self.reader.is_some() || !self.host.library_enabled() {
            return None;
        }
        rheo_library::resolve_question(&rheo_library::retrieval_hint(question), 5)
            .ok()
            .map(|outcome| LibraryScope {
                entry: outcome.winner_relpath,
                path: outcome.winner_path,
            })
    }

    /// A term comparison (`difference between the liver and the kidney`)
    /// or a profile match (`what diseases does this person most likely
    /// have?`) names terms/findings, not documents: the ranked library
    /// entry is the document, even when a reader scope is configured.
    /// Folding either over every configured book answers a
    /// document-comparison question nobody asked, at scope-fold cost,
    /// aggregating per-book fallback passages into noise.
    fn term_comparison_scope(&self, question: &str) -> Option<LibraryScope> {
        if !self.host.library_enabled()
            || !(routes_as_term_comparison(question)
                || rheo_read::query::is_profile_match_question(question))
        {
            return None;
        }
        rheo_library::resolve_question(&rheo_library::retrieval_hint(question), 5)
            .ok()
            .map(|outcome| LibraryScope {
                entry: outcome.winner_relpath,
                path: outcome.winner_path,
            })
    }

    /// Answer a term comparison from attached documents first, then from the
    /// configured/global catalog scope when the attachment does not attest both
    /// terms. A conversational attachment must not shadow the global catalog.
    fn term_comparison_answer(
        &self,
        question: &str,
        documents: &[Document],
        json: bool,
    ) -> Option<Intent> {
        let mut attached_unknown = None;
        if !documents.is_empty()
            && let Ok(paths) = self.upload_paths(documents)
            && !paths.is_empty()
        {
            match self.reader_answer_paths(&paths, question, documents, json, None) {
                Ok(answer) if !reader_unattested(&answer) => {
                    return Some(self.comparison_intent(answer, json, None));
                }
                Ok(answer) => attached_unknown = Some(answer),
                Err(_) => {}
            }
        }
        let catalog_paths = if let Some(reader) = self.reader.as_deref() {
            self.reader_paths(reader).ok()
        } else if self.host.library_enabled() {
            Some(self.library_text_paths().unwrap_or_default())
        } else {
            None
        };
        if let Some(paths) = catalog_paths
            && !paths.is_empty()
        {
            match self.reader_answer_paths(&paths, question, &[], json, None) {
                Ok(answer) if !reader_unattested(&answer) => {
                    return Some(self.comparison_intent(answer, json, None));
                }
                Ok(_) | Err(_) => {}
            }
        }
        attached_unknown.map(|answer| self.comparison_intent(answer, json, None))
    }

    fn comparison_intent(
        &self,
        answer: String,
        json: bool,
        library: Option<&LibraryScope>,
    ) -> Intent {
        if json {
            let value: Value = serde_json::from_str(&answer).unwrap_or(Value::Null);
            let (text, cites) = reader_envelope_view(&value);
            let status = if value.get("status").and_then(Value::as_str) == Some("ok") {
                "supported"
            } else {
                "refused"
            };
            let source = value.get("source").cloned().unwrap_or(Value::Null);
            return Intent::Direct(json!({
                "status": status,
                "kind": "comparison",
                "answer": text,
                "cites": cites,
                "source": source,
            }));
        }
        match library {
            Some(scope) => Intent::Observed(format!("source: library {}\n{answer}", scope.entry)),
            None => Intent::Observed(answer),
        }
    }

    /// The reader's own pack proof for one declared claim against the session
    /// documents and an optional library entry. The service does not
    /// re-implement the contradiction: it asks the reader for the pack receipt.
    fn reader_pack(
        &self,
        documents: &[Document],
        library: Option<&Path>,
        fact: &rheo_host::soft::SoftAssertion,
    ) -> Option<PackReport> {
        let (subject, predicate) = fact.normalized_terms();
        if subject.contains('|') || predicate.contains('|') {
            return None;
        }
        let reader = reader_binary()?;
        let mut paths = if documents.is_empty() {
            Vec::new()
        } else {
            self.upload_paths(documents).ok()?
        };
        // The configured reader source is the library scope; otherwise the
        // automatic ranked entry is the library scope. The attachment paths are
        // the session scope. One pack deduplicates a shared content key.
        if let Some(path) = library {
            paths.push(path.to_path_buf());
        } else if let Some(source) = self.reader.as_deref()
            && let Ok(mut library) = self.reader_paths(source)
        {
            paths.append(&mut library);
        }
        if paths.is_empty() {
            return None;
        }
        let (wordnet, _) = find_lexicons()?;
        let declare = format!("{subject}|{predicate}|{}|is|{}", fact.polarity, fact.turn);
        let _guard = self.reader_lock.lock().ok()?;
        let mut command = Command::new(reader);
        command
            .env("RHEO_READER_MODE", "1")
            .arg("--pack")
            .arg("--declare")
            .arg(&declare)
            .arg("--wordnet")
            .arg(&wordnet)
            .arg("--json");
        for path in &paths {
            command.arg("--scope-text").arg(path);
        }
        let output = run_bounded(command, reader_timeout(), "rheo-read").ok()?;
        let parsed: Value = serde_json::from_slice(&output.stdout).ok()?;
        let signed = parsed.get("signed").and_then(Value::as_u64).unwrap_or(0) as usize;
        let scopes = parsed.get("scopes").and_then(Value::as_u64).unwrap_or(0) as usize;
        if scopes == 0 || signed == 0 {
            return None;
        }
        let receipt = parsed
            .get("contradictions")
            .and_then(Value::as_array)
            .and_then(|rows| rows.first())
            .and_then(|row| row.get("receipt"))
            .and_then(Value::as_str)
            .map(str::to_string);
        Some(PackReport {
            receipt,
            signed,
            scopes,
        })
    }

    fn compact_prose_for_chat(
        &self,
        path: &Path,
        is_workspace_file: bool,
        tokens: &[String],
        display: Option<&str>,
    ) -> Result<SimplifyOutcome, String> {
        let reader = reader_binary().ok_or_else(|| {
            "cannot find `rheo-read`; build the workspace or set RHEO_READ_BIN".to_string()
        })?;
        let (wordnet, _) =
            find_lexicons().ok_or_else(|| "no WordNet found; set RHEO_LEXICONS".to_string())?;
        let _guard = self
            .reader_lock
            .lock()
            .map_err(|_| "reader lock poisoned".to_string())?;
        let json_out = run_bounded(
            self.compact_command(&reader, path, &wordnet, tokens, true),
            reader_timeout(),
            "rheo-read",
        )?;
        if let Some(problem) = rheo_effect::stale_reader(&String::from_utf8_lossy(&json_out.stderr))
        {
            return Err(problem);
        }
        let text_out = run_bounded(
            self.compact_command(&reader, path, &wordnet, tokens, false),
            reader_timeout(),
            "rheo-read",
        )?;
        drop(_guard);
        let json_str = String::from_utf8_lossy(&json_out.stdout);
        let parsed: Value = serde_json::from_str(&json_str)
            .map_err(|e| format!("invalid rheo-read --compact json: {e}"))?;
        let sound = parsed
            .get("invariance")
            .and_then(|v| v.get("sound"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let compacted = parsed
            .get("compacted_text")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let mut text = String::from_utf8_lossy(&text_out.stdout).into_owned();
        if let Some(display) = display {
            let scratch = path.display().to_string();
            text = text.replace(&scratch, display);
        }
        Ok(SimplifyOutcome {
            text,
            compacted,
            orig_path: is_workspace_file.then(|| path.to_path_buf()),
            sound,
        })
    }
}

fn simplify_rhl_file(
    path: Option<PathBuf>,
    inline: Option<String>,
    prompt: &str,
) -> Result<SimplifyOutcome, String> {
    let source = match (&path, inline) {
        (Some(p), _) => fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?,
        (None, Some(s)) => s,
        (None, None) => return Err("no .rhl source".to_string()),
    };
    if let Some(pair) = prompt
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|w| w[0] == "-p")
        && parse_atom(pair[1]).is_ok()
    {
        let min = rheo_reason::simplify::minimal_for_query(&source, pair[1])?;
        let mut text = format!(
            "query: {}\nsupports: {} -> {}, kept_rules: {}/{}, check: {}, irreducible: {}\n",
            min.query,
            min.supports_before,
            min.supports_after,
            min.kept_rules,
            min.total_rules,
            min.verified,
            min.irreducible
        );
        let core = min.core_program.trim();
        if !core.is_empty() {
            text.push_str("\n--- minimal .rhl ---\n");
            text.push_str(core);
            text.push('\n');
        }
        return Ok(SimplifyOutcome {
            text,
            compacted: min.core_program,
            orig_path: path,
            sound: min.verified,
        });
    }
    let report = rheo_reason::simplify::simplify_program(&source)?;
    let compacted = report.render_compacted()?;
    let mut text = report.format_text();
    text.push('\n');
    let trimmed = compacted.trim();
    if !trimmed.is_empty() {
        text.push_str("\n--- condensed .rhl ---\n");
        text.push_str(trimmed);
        text.push('\n');
    }
    Ok(SimplifyOutcome {
        text,
        compacted,
        orig_path: path,
        sound: true,
    })
}

fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut output = Vec::with_capacity(input.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0u8;
    for byte in input.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return Err("invalid base64 upload".to_string()),
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            output.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Ok(output)
}

/// A profile question about Rheo, answered from the declared persona.
fn profile_answer(user: &str) -> Option<String> {
    personality_plugin::respond(user).map(|answer| answer.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Serialize the two tests that set the process-global library directory.
    static LIBRARY_ENV: Mutex<()> = Mutex::new(());

    #[test]
    fn an_unknown_answer_asks_for_a_document_to_fill_the_gap() {
        let plain = with_document_gap_hint(
            "unknown: no cited passage in any of 29 documents (coverage 29/29)".to_string(),
            false,
        );
        assert!(plain.contains("provide a document"), "{plain}");
        assert!(plain.contains("fill this gap"), "{plain}");
        let attached =
            with_document_gap_hint("unknown: no definition for `quokka`".to_string(), true);
        assert!(
            attached.contains("provided document does not cover"),
            "{attached}"
        );
        assert!(attached.contains("fill this gap"), "{attached}");
        let known = with_document_gap_hint("the door is open".to_string(), false);
        assert_eq!(known, "the door is open");
    }

    #[test]
    fn a_reader_envelope_view_is_the_clean_chat_answer() {
        let value = json!({
            "status": "ok",
            "source": {"kind": "library", "entry": "book.md"},
            "rows": [
                {"detail": "the liver is a gland"},
                {"detail": "the kidney excretes urine"}
            ],
            "target": "/tmp/book.txt"
        });
        let (text, cites) = reader_envelope_view(&value);
        assert_eq!(text, "the liver is a gland\nthe kidney excretes urine");
        assert_eq!(cites, vec!["book.md"]);
        let refused = json!({
            "status": "refused",
            "source": {"entry": "book.md"},
            "rows": [{"detail": "no attested difference"}]
        });
        let (text, cites) = reader_envelope_view(&refused);
        assert_eq!(text, "no attested difference");
        assert_eq!(cites, vec!["book.md"]);
        // A scope refusal has one answer row and one member row per book;
        // the chat answer must not repeat the same member reason 29 times.
        let scope = json!({
            "status": "unknown",
            "source": {"kind": "library"},
            "rows": [
                {"label": "answer", "detail": "unknown: no cited passage in any of 29 documents (coverage 29/29)"},
                {"label": "witness", "detail": "`Hamlet` is not an entity in this document\n\n`Hamlet` is not an entity in this document"}
            ]
        });
        let (text, _) = reader_envelope_view(&scope);
        assert_eq!(
            text,
            "unknown: no cited passage in any of 29 documents (coverage 29/29)"
        );
        assert_eq!(text.matches("Hamlet").count(), 0);
    }

    #[test]
    fn term_comparisons_route_to_one_document() {
        for question in [
            "difference between the liver and the kidney",
            "What is the difference between the liver and the kidney?",
            "how do pneumonia and bronchitis differ?",
            "compare the symptoms of pneumonia and bronchitis",
            "pneumonia vs bronchitis",
        ] {
            assert!(routes_as_term_comparison(question), "{question}");
        }
        for question in [
            "what is cancer?",
            "what does the kidney do?",
            "How do these documents differ?",
        ] {
            assert!(!routes_as_term_comparison(question), "{question}");
        }
        // Profile matches route the same way, via the reader's own cue.
        assert!(rheo_read::query::is_profile_match_question(
            "A patient has fever and cough. What two diseases does this person most likely have?"
        ));
    }

    #[test]
    fn profile_questions_answer_before_any_document() {
        for (question, expected) in [
            ("What is your name?", "Rheo"),
            ("who are you?", "reasoning engine"),
            ("What do you like?", "well-formed proof"),
            ("hello", "Hello"),
            ("what can you do?", "claims"),
        ] {
            let text = profile_answer(question).unwrap_or_else(|| panic!("{question}"));
            assert!(text.contains(expected), "{question}: {text}");
        }
        // A document question is not a profile question.
        assert_eq!(profile_answer("what is a widget?"), None);
        assert_eq!(
            profile_answer("does this document contradict itself?"),
            None
        );
    }

    #[test]
    fn tools_list_has_the_engine_tools() {
        let definitions = tool_definitions();
        let names: Vec<_> = definitions
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| tool["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            vec![
                TOOL_QUERY,
                TOOL_CHECK,
                TOOL_CONTRACT,
                TOOL_ADD_FN,
                TOOL_MODIFY_FN,
                TOOL_WRITE,
                TOOL_FILE_READ,
                TOOL_GREP,
                TOOL_READ,
                TOOL_BUILD,
                TOOL_HELP,
                TOOL_RHEO_HELP,
                TOOL_PLAN,
                TOOL_JOIN,
                TOOL_CONNECT,
                TOOL_LIST
            ]
        );
    }

    #[test]
    fn tool_names_may_be_prefixed() {
        assert_eq!(tool_base("rheo_rheo_query"), TOOL_QUERY);
        assert_eq!(tool_base("other_rheo_check"), TOOL_CHECK);
        // The contract tool must not collapse into the certificate check:
        // `rheo_contract_check` does not end with `rheo_check`, and the
        // contract branch is matched first regardless.
        assert_eq!(tool_base("rheo_contract_check"), TOOL_CONTRACT);
        assert_eq!(tool_base("x_rheo_contract_check"), TOOL_CONTRACT);
        assert_eq!(tool_base("rheo_add_function"), TOOL_ADD_FN);
        assert_eq!(tool_base("rheo_modify_function"), TOOL_MODIFY_FN);
        assert_eq!(tool_base("rheo_write"), TOOL_WRITE);
        assert_eq!(tool_base("rheo_read"), TOOL_FILE_READ);
        assert_eq!(tool_base("rheo_grep"), TOOL_GREP);
        assert_eq!(tool_base("rheo_connect"), TOOL_CONNECT);
        assert_eq!(tool_base("rheo_rheo_connect"), TOOL_CONNECT);
        assert_eq!(tool_base("rheo-help"), TOOL_RHEO_HELP);
        assert_eq!(tool_base("rheo_rheo-help"), TOOL_RHEO_HELP);
    }

    #[test]
    fn codegen_gate_names_unsupported_languages() {
        let dir = rheo_host::test_support::temp_crate("serve-gate", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let go = service
            .codegen_gate("main.go", rheo_code::code_reader::Verb::Synthesize)
            .expect_err("go is unsupported");
        assert!(go.1.contains("Go has no adapter yet"), "{go:?}");
        let txt = service
            .codegen_gate("notes.txt", rheo_code::code_reader::Verb::Synthesize)
            .expect_err("text is not code");
        assert!(txt.1.contains("no code adapter"), "{txt:?}");
        assert!(
            service
                .codegen_gate("words.py", rheo_code::code_reader::Verb::Synthesize)
                .is_ok()
        );
        assert!(
            service
                .codegen_gate("../outside.py", rheo_code::code_reader::Verb::Synthesize)
                .is_err()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn openai_requests_write_full_params_and_output_sample_to_trace() {
        struct EnvGuard(Option<std::ffi::OsString>);
        impl Drop for EnvGuard {
            fn drop(&mut self) {
                match &self.0 {
                    Some(value) => unsafe { std::env::set_var("RHEO_TRACE_LOG", value) },
                    None => unsafe { std::env::remove_var("RHEO_TRACE_LOG") },
                }
            }
        }
        let trace = std::env::temp_dir().join(format!("rheo-serve-trace-{}", std::process::id()));
        let _ = fs::remove_dir_all(&trace);
        fs::create_dir_all(&trace).unwrap();
        fs::write(trace.join("trace-2000-01-01.jsonl"), "{}\n").unwrap();
        let _guard = EnvGuard(std::env::var_os("RHEO_TRACE_LOG"));
        unsafe { std::env::set_var("RHEO_TRACE_LOG", &trace) };
        let dir = rheo_host::test_support::temp_crate("serve-trace", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let worker = std::thread::spawn(move || {
            let (stream, _) = listener.accept().expect("accept");
            service.handle(stream).expect("handle");
        });
        let body = r#"{"model":"rheo-llm","messages":"not-an-array","probe":"trace-probe"}"#;
        let request = format!(
            "POST /v1/chat/completions HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let mut stream = TcpStream::connect(addr).expect("connect");
        stream.write_all(request.as_bytes()).expect("write");
        let mut response = String::new();
        stream.read_to_string(&mut response).expect("read");
        assert!(response.contains("400"), "{response}");
        worker.join().expect("worker");
        assert!(!trace.join("trace-2000-01-01.jsonl").exists());
        let daily: Vec<_> = fs::read_dir(&trace)
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("trace-") && name.ends_with(".jsonl"))
            })
            .collect();
        assert_eq!(daily.len(), 1, "{daily:?}");
        let rows: Vec<Value> = fs::read_to_string(&daily[0])
            .unwrap()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let row = rows
            .iter()
            .find(|row| row["surface"] == "openai")
            .unwrap_or_else(|| panic!("missing openai trace: {rows:?}"));
        assert_eq!(row["method"], "POST /v1/chat/completions", "{row:?}");
        assert_eq!(row["params"]["probe"], "trace-probe", "{row:?}");
        assert_eq!(row["params"]["messages"], "not-an-array", "{row:?}");
        let sample = row["output_sample"].as_str().expect("sample");
        assert!(sample.contains("messages"), "{row:?}");
        assert!(sample.chars().count() <= 144, "{row:?}");
        let raw_file = row["raw_answer_file"].as_str().expect("raw answer file");
        let raw = fs::read_to_string(raw_file).expect("raw answer text");
        assert!(raw.contains("messages"), "{raw}");
        assert_eq!(
            raw.chars().count() as u64,
            row["output_chars"].as_u64().expect("output chars")
        );
        assert_eq!(row["error"], true, "{row:?}");
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&trace);
    }

    #[test]
    fn finds_the_listener_pid_from_ss() {
        let line = "LISTEN 0 128 127.0.0.1:8787 0.0.0.0:* users:((\"rheo-llm\",pid=4242,fd=20))";
        assert_eq!(parse_ss_pid(line, 8787), Some(4242));
        assert_eq!(parse_ss_pid(line, 8788), None);
        assert_eq!(parse_ss_pid("", 8787), None);
    }

    #[test]
    fn knowledge_dir_names_the_library_root() {
        let options = parse_options(
            &["--knowledge-dir".to_string(), "/tmp/rheo-lib".to_string()],
            false,
        )
        .expect("options");
        assert_eq!(options.knowledge_dir, Some(PathBuf::from("/tmp/rheo-lib")));
        assert!(parse_options(&["--knowledge-dir".to_string()], false).is_err());
    }

    #[test]
    fn plain_disables_answer_reflection() {
        let options = parse_options(&["--plain".to_string()], false).expect("options");
        assert!(options.plain);
        assert!(reflect_answer("A and then B and then C", false) == "A and then B and then C");
    }

    #[test]
    fn json_mode_wraps_a_text_answer() {
        let completion = Completion::text("hello cats".to_string()).into_json();
        assert_eq!(
            completion.content.as_deref(),
            Some(r#"{"answer":"hello cats"}"#)
        );
        let structured = Completion::text(r#"{"status":"ok"}"#.to_string()).into_json();
        assert_eq!(structured.content.as_deref(), Some(r#"{"status":"ok"}"#));
    }

    #[test]
    fn join_tool_cites_a_document_quantity_and_a_constant() {
        let dir = rheo_host::test_support::temp_crate(
            "serve-join",
            &[
                (
                    "doc.txt",
                    "=== page 1 ===\nThe retry budget is three.\nThe request timeout is 30 seconds.\n",
                ),
                (
                    "consts.rs",
                    "const RETRY_BUDGET: u32 = 3;\nconst TIMEOUT_SECS: u64 = 60;\n",
                ),
                (
                    "map.tsv",
                    "retry budget\tRETRY_BUDGET\nrequest timeout\tTIMEOUT_SECS\n",
                ),
            ],
        );
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let result = service
            .call_tool(&json!({
                "name": "rheo_join",
                "arguments": {
                    "document": "doc.txt",
                    "constants": "consts.rs",
                    "map": "map.tsv"
                }
            }))
            .expect("join tool");
        let text = result["content"][0]["text"].as_str().expect("text");
        let parsed: Value = serde_json::from_str(text).expect("json");
        assert_eq!(parsed["exit"], 2);
        assert_eq!(parsed["report"]["agree"][0]["term"], "retry budget");
        assert_eq!(parsed["report"]["contradict"][0]["term"], "request timeout");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn connect_tool_returns_the_highest_connector_or_refusal() {
        let dir = rheo_host::test_support::temp_crate("serve-connect", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let call = |forms: Value| -> Value {
            let result = service
                .call_tool(&json!({
                    "name": "rheo_connect",
                    "arguments": {"forms": forms, "model_dir": "models"}
                }))
                .expect("connect tool");
            let text = result["content"][0]["text"].as_str().expect("text");
            serde_json::from_str(text).expect("json")
        };
        let found = call(json!(["maze", "collect"]));
        assert_eq!(found["status"], "found");
        assert_eq!(found["connector"]["tier"], "inferred");
        assert_eq!(found["active_information"]["causal"], false);
        assert_eq!(found["active_information"]["status"], "not_selected");
        let refused = call(json!(["game_loop", "terminal_render"]));
        assert_eq!(refused["status"], "refused");
        assert_eq!(refused["refusal"]["kind"], "no_common_form");
        let ranked = service
            .call_tool(&json!({
                "name": "rheo_connect",
                "arguments": {
                    "forms": ["game_loop", "maze"],
                    "plan": "a 12x12 maze where a player moves with arrow keys and avoids walls",
                    "model_dir": "models"
                }
            }))
            .expect("ranked connect tool");
        let text = ranked["content"][0]["text"].as_str().expect("text");
        let parsed: Value = serde_json::from_str(text).expect("json");
        assert_eq!(parsed["status"], "found");
        assert_eq!(parsed["active_information"]["causal"], true);
        assert_eq!(parsed["active_information"]["status"], "causal");
        assert!(
            parsed["active_information"]["changed_artifacts"]
                .as_array()
                .is_some_and(|artifacts| !artifacts.is_empty())
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_pragmatic_turn_is_answered_like_the_cli() {
        let dir = rheo_host::test_support::temp_crate(
            "serve-pragmatic",
            &[("a.rs", "fn main() {\n    println!(\"hi\");\n}\n")],
        );
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let chat = |prompt: &str| -> String {
            let body = json!({
                "model": "rheo",
                "messages": [{"role": "user", "content": prompt}]
            });
            let req = Request {
                method: "POST".to_string(),
                path: "/v1/chat/completions".to_string(),
                body: serde_json::to_vec(&body).unwrap(),
            };
            let Reply::Json(200, reply) = service.chat(&req) else {
                panic!("expected 200 json");
            };
            reply["choices"][0]["message"]["content"]
                .as_str()
                .expect("content")
                .to_string()
        };
        assert_eq!(chat("what is 2+2?"), "= 4\n2+2 = 4");
        let roll = chat("roll 2d6 seed 42");
        assert!(roll.starts_with("rolled 2d6:"), "{roll}");
        assert!(roll.contains("seed: 42 (explicit)"), "{roll}");
        let batch = chat("roll 3d6 5 times seed 42");
        assert!(batch.contains("×5"), "{batch}");
        assert!(batch.contains("  5:"), "{batch}");
        let probability = chat("What is the chance a six sided die roles a 1 or 2");
        assert!(
            probability.starts_with("probability: 1/3 (33.33%)"),
            "{probability}"
        );
        let audit = chat("explain a.rs");
        assert!(
            audit.contains("1 functions, 1 explained, 0 refused"),
            "{audit}"
        );
        assert!(audit.contains("main"), "{audit}");
        assert_eq!(
            chat("describe main in a.rs"),
            "main: `main` then `println!(\"hi\")`.\n"
        );
        assert_eq!(chat("explain a.rs:main"), chat("describe main in a.rs"));
        let os = chat("what is my current operating system?");
        assert!(os.contains("operating system:"), "{os}");
        assert!(os.contains("kernel:"), "{os}");
        let cwd = chat("what is my current working directory?");
        assert!(cwd.starts_with("current directory:"), "{cwd}");
        let write = chat("write a hello world program in Rust");
        assert!(!write.contains("missing shape"), "{write}");
        // The boundary is unchanged: general knowledge still refuses.
        assert!(
            chat("what is the capital of France").contains("exact engine"),
            "a general question must not become an answer"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_chat_followup_revises_the_previous_construction() {
        let dir = rheo_host::test_support::temp_crate("serve-followup", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let messages = json!([
            {"role": "user", "content": "Code me a Rust server that root api call returns html with the text hello world"},
            {"role": "assistant", "content": "```rust\n...\n```"},
            {"role": "user", "content": "Now make it say hello cat instead of hello world."}
        ]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(content.contains("Hello Cat"), "{content}");
        assert!(!content.contains("Hello, world!"), "{content}");

        let messages = json!([
            {"role": "user", "content": "Code me a Rust server that root api call returns html with the text hello world"},
            {"role": "assistant", "content": "```rust\n...\n```"},
            {"role": "user", "content": "Now add a view counter."}
        ]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(content.contains("static VIEWS"), "{content}");
        assert!(content.contains("Page rendered"), "{content}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_code_revision_outside_the_grammar_refuses() {
        let dir = rheo_host::test_support::temp_crate("serve-revision", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let messages = json!([
            {"role": "user", "content": "Code me a Rust server that root api call returns html with the text hello world"},
            {"role": "assistant", "content": "```rust\n...\n```"},
            {"role": "user", "content": "Now add a view counter."},
            {"role": "assistant", "content": "```rust\n...\n```"},
            {"role": "user", "content": "Make the views only increment by 1 and multiplied by 1.5."}
        ]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(
            content.contains("revises the previous artifact"),
            "{content}"
        );
        assert!(!content.contains("no attested event kind"), "{content}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn trailing_shape_question_does_not_surface_a_writing_model_error() {
        let dir = rheo_host::test_support::temp_crate("serve-writing-fallback", &[]);
        std::fs::create_dir_all(dir.join("models")).expect("models");
        std::fs::write(dir.join("models/domain-model.rheom"), "not json").expect("broken model");
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({
                "model": "rheo",
                "messages": [{"role": "user", "content": "What does a kidney do in 3 paragraphs?"}]
            }))
            .unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or_default();
        assert!(!content.contains("writing:"), "{content}");
        assert!(!content.contains("domain model"), "{content}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn chat_attaches_grounded_guidance_and_keeps_session_private_facts_out_of_other_sessions() {
        let dir = rheo_host::test_support::temp_crate("serve-guidance", &[]);
        std::fs::create_dir_all(dir.join("models")).expect("models");
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let chat = |session: &str, prompt: &str| {
            let req = Request {
                method: "POST".to_string(),
                path: "/v1/chat/completions".to_string(),
                body: serde_json::to_vec(&json!({
                    "model": "rheo",
                    "session_id": session,
                    "messages": [{"role": "user", "content": prompt}]
                }))
                .unwrap(),
            };
            match service.chat(&req) {
                Reply::Json(200, reply) => reply,
                _ => panic!("expected 200 json"),
            }
        };
        let first = chat("alice-session", "what is ALICE_ZEPHYR_SECRET?");
        let follow = first["suggested_follow_ups"]
            .as_array()
            .expect("suggested_follow_ups");
        assert!((1..=3).contains(&follow.len()), "{follow:?}");
        assert!(first.get("insights").is_some(), "{first}");
        for text in follow.iter().filter_map(Value::as_str) {
            assert!(
                rheo_effect::response::render::check_data_register(text).is_ok(),
                "{text}"
            );
            assert!(
                !text.contains("I'm") && !text.contains("certainly"),
                "{text}"
            );
        }
        let second = chat("bob-session", "what is a closure?");
        let second_text = serde_json::to_string(&second).unwrap();
        assert!(
            !second_text.contains("ALICE_ZEPHYR_SECRET"),
            "other session leaked private fact: {second_text}"
        );
        let episodes =
            std::fs::read_to_string(dir.join("models/episodes.jsonl")).expect("episode stream");
        assert!(!episodes.contains("ALICE_ZEPHYR_SECRET"), "{episodes}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_chat_compact_cache_is_the_service_reader_cache() {
        let dir = rheo_host::test_support::temp_crate("serve-cache", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        assert_eq!(service.reader_cache(), dir.join("cache/reader"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_soft_assertion_survives_turns_and_answers_a_related_question() {
        let dir = rheo_host::test_support::temp_crate("serve-soft", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let messages = json!([
            {"role": "user", "content": "A FLIPFLIP is a kind of yellow horse."},
            {"role": "assistant", "content": "soft fact recorded"},
            {"role": "user", "content": "Are flipflips related to horses?"}
        ]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(
            content.contains("answer: yes — declared by you (session turn 1"),
            "{content}"
        );
        assert!(
            content.contains("A FLIPFLIP is a kind of yellow horse"),
            "{content}"
        );
        assert!(!content.contains("Observed"), "{content}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_clarification_answer_reasks_the_original_question_with_the_assertion() {
        let messages = json!([
            {"role": "user", "content": "Why is a raven like a quokka?"},
            {"role": "assistant", "content": "I have no admitted kind for quokka, so no property of quokka can be demonstrated from the premises.\nnext: Supply an admitted kind for quokka"},
            {"role": "user", "content": "A quokka is an animal."}
        ]);
        let combined = Server::clarification_continuation(messages.as_array().expect("messages"))
            .expect("continuation");
        assert_eq!(
            combined,
            "A quokka is an animal. Why is a raven like a quokka?"
        );
        // A fresh question is not a clarification answer, and a proven
        // prior turn (no disconnect marker) never continues.
        let fresh = json!([
            {"role": "user", "content": "Why is a raven like a quokka?"},
            {"role": "assistant", "content": "I have no admitted kind for quokka."},
            {"role": "user", "content": "Why is a crow like a raven?"}
        ]);
        assert!(Server::clarification_continuation(fresh.as_array().expect("messages")).is_none());
        let proven = json!([
            {"role": "user", "content": "Why is a raven like a crow?"},
            {"role": "assistant", "content": "raven and crow share an admitted kind: bird."},
            {"role": "user", "content": "A quokka is an animal."}
        ]);
        assert!(Server::clarification_continuation(proven.as_array().expect("messages")).is_none());
    }

    #[test]
    fn a_clarification_chain_accumulates_assertions_to_the_original_question() {
        // Two premises, two turns: the second disconnect still carries the
        // first assertion into the re-ask instead of losing it.
        let messages = json!([
            {"role": "user", "content": "Why is a raven like a quokka?"},
            {"role": "assistant", "content": "I have no admitted kind for quokka, so no property of quokka can be demonstrated from the premises.\nnext: Supply an admitted kind for quokka"},
            {"role": "user", "content": "A quokka is an animal."},
            {"role": "assistant", "content": "I have no admitted kind for raven, so no property of raven can be demonstrated from the premises.\nnext: Supply an admitted kind for raven"},
            {"role": "user", "content": "A raven is a bird."}
        ]);
        let combined = Server::clarification_continuation(messages.as_array().expect("messages"))
            .expect("continuation");
        assert_eq!(
            combined,
            "A quokka is an animal. A raven is a bird. Why is a raven like a quokka?"
        );
    }

    #[test]
    fn an_update_request_returns_a_proposal_without_writing() {
        let original = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";
        let dir = rheo_host::test_support::temp_crate("serve-update", &[("src/lib.rs", original)]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let body = json!({
            "model": "rheo",
            "messages": [{
                "role": "user",
                "content": "update function total in src/lib.rs to return the product of xs"
            }]
        });
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&body).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let text = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(
            text.contains("pub fn total(values: &[i64]) -> i64"),
            "{text}"
        );
        assert!(text.contains("values.iter().copied().product()"), "{text}");
        assert!(text.contains("total_tests"), "{text}");
        assert!(text.contains("unchanged"), "{text}");
        let after = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
        assert_eq!(after, original, "the service must not write");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_update_with_overwrite_runs_the_suite_and_restores_a_red_one() {
        let original = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n\n#[cfg(test)]\nmod total_tests {\n    use super::*;\n    #[test]\n    fn derived() {\n        assert_eq!(total(&[1, 2, 3]), 6);\n        assert_eq!(total(&[2, 3, 4]), 9);\n    }\n}\n";
        let dir = rheo_host::test_support::temp_crate(
            "serve-heal",
            &[
                (
                    "Cargo.toml",
                    &rheo_host::test_support::cargo_toml("serve-heal"),
                ),
                ("src/lib.rs", original),
            ],
        );
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let chat = |prompt: &str| -> String {
            let body = json!({
                "model": "rheo",
                "messages": [{"role": "user", "content": prompt}]
            });
            let req = Request {
                method: "POST".to_string(),
                path: "/v1/chat/completions".to_string(),
                body: serde_json::to_vec(&body).unwrap(),
            };
            let Reply::Json(200, reply) = service.chat(&req) else {
                panic!("expected 200 json");
            };
            reply["choices"][0]["message"]["content"]
                .as_str()
                .expect("content")
                .to_string()
        };
        let applied =
            chat("update function total in src/lib.rs to return the sum of xs and overwrite");
        assert!(applied.contains("updated `total`"), "{applied}");
        let after = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
        assert!(after.contains("values.iter().copied().sum()"), "{after}");
        let refused =
            chat("update function total in src/lib.rs to return the product of xs and overwrite");
        assert!(
            refused.contains("reverted") && refused.contains("new failing tests"),
            "{refused}"
        );
        let restored = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
        assert!(restored.contains(".sum()"), "{restored}");
        assert!(!restored.contains(".product()"), "{restored}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_dynamic_page_is_refused_not_staticized() {
        let dir = rheo_host::test_support::temp_crate("serve-dynamic", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let body = json!({
            "model": "rheo",
            "messages": [{
                "role": "user",
                "content": "Code a rust web server that returns a dynamic page with has a counter and a form with a button to increment counter on submit."
            }]
        });
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&body).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let text = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        // The builder's refusal names the missing state; a dynamic page with a
        // counter needs a declared template the service does not have. The
        // point of the test is that no static Rust is emitted in its place.
        assert!(text.contains("needs state"), "{text}");
        assert!(!text.contains("```rust"), "{text}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_code_artifact_fences_by_its_language() {
        let go = rheo_build::Artifact::Code {
            language: "go".to_string(),
            source: "package main".to_string(),
        };
        assert!(fence(&go, "package main".to_string()).starts_with("```go"));
        let ts = rheo_build::Artifact::Code {
            language: "typescript".to_string(),
            source: "export const x = 1;".to_string(),
        };
        assert!(fence(&ts, "export const x = 1;".to_string()).starts_with("```typescript"));
    }

    #[test]
    fn a_web_server_artifact_is_fenced_and_names_the_page() {
        let dir = rheo_host::test_support::temp_crate("serve-construct", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let body = json!({
            "model": "rheo",
            "messages": [{
                "role": "user",
                "content": "Code a rust web server that returns a static hello cats on the page"
            }]
        });
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&body).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let text = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(text.starts_with("```rust"), "{text}");
        assert!(text.contains("<h1>Hello Cats On The Page</h1>"), "{text}");
        assert!(!text.contains("<h1>Hello Cats On The</h1>"), "{text}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn simplify_prompt_in_chat_returns_full_text_and_ask_user_save_flow() {
        let dir = rheo_host::test_support::temp_crate(
            "serve-simplify",
            &[(
                "logic.rhl",
                "sort item.\n\
             pred p(item).\n\
             pred q(item).\n\
             fact @src(\"f1\") p(a).\n\
             rule @src(\"r1\") q(?x) :- p(?x).\n\
             rule @src(\"r2\") q(?y) :- p(?y).\n",
            )],
        );
        let rhl = dir.join("logic.rhl");

        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let call_chat = |payload: &Value| -> Value {
            let req = Request {
                method: "POST".to_string(),
                path: "/v1/chat/completions".to_string(),
                body: serde_json::to_vec(payload).unwrap(),
            };
            let Reply::Json(200, reply) = service.chat(&req) else {
                panic!("expected 200 json");
            };
            reply
        };

        // 1. Without ask_user_question tool: returns full compacted .rhl + save options.
        let body = json!({
            "model": "rheo",
            "messages": [{"role": "user", "content": format!("simplify {}", rhl.display())}]
        });
        let reply = call_chat(&body);
        let text = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(text.contains("--- condensed .rhl ---"), "{text}");
        assert!(text.contains("rule @src(\"r1\")"), "{text}");
        assert!(text.contains("save options:"), "{text}");

        // 2. With ask_user_question declared: pauses with tool_call, then resumes to save.
        let tools = json!([{
            "type": "function",
            "function": {
                "name": "ask_user_question",
                "description": "Ask user",
                "parameters": {"type": "object"}
            }
        }]);
        let body2 = json!({
            "model": "rheo",
            "tools": tools,
            "messages": [{"role": "user", "content": format!("simplify {}", rhl.display())}]
        });
        let call_reply = call_chat(&body2);
        let tool_call = &call_reply["choices"][0]["message"]["tool_calls"][0];
        assert_eq!(tool_call["function"]["name"], "ask_user_question");
        let call_id = tool_call["id"].as_str().unwrap().to_string();

        let resumed = json!({
            "model": "rheo",
            "tools": tools,
            "messages": [
                {"role": "user", "content": format!("simplify {}", rhl.display())},
                call_reply["choices"][0]["message"].clone(),
                {"role": "tool", "tool_call_id": call_id, "content": "Save as logic.condensed.rhl"}
            ]
        });
        let final_reply = call_chat(&resumed);
        let final_text = final_reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("final content");
        assert!(
            final_text.contains("--- condensed .rhl ---"),
            "{final_text}"
        );
        assert!(final_text.contains("saved:"), "{final_text}");
        let condensed = dir.join("logic.condensed.rhl");
        assert!(condensed.is_file(), "condensed file should be written");
        let saved_body = fs::read_to_string(&condensed).unwrap();
        assert!(saved_body.contains("r1"), "{saved_body}");
        assert!(!saved_body.contains("r2"), "{saved_body}");

        // 3. "Summarize this file" with an attached document also routes to simplify.
        let attached = json!({
            "model": "rheo",
            "messages": [
                {"role": "system", "content": "pred p(item).\npred q(item).\nfact @src(\"f1\") p(a).\nrule @src(\"r1\") q(?x) :- p(?x).\nrule @src(\"r2\") q(?y) :- p(?y)."},
                {"role": "user", "content": "Summarize this file"}
            ]
        });
        let sum_reply = call_chat(&attached);
        let sum_text = sum_reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("summary content");
        assert!(sum_text.contains("--- condensed .rhl ---"), "{sum_text}");
        assert!(sum_text.contains("rule @src(\"r1\")"), "{sum_text}");

        // 4. LibreChat inline `Attached document(s):` block before OR after the prompt
        //    is extracted as a Document and stripped from the user prompt.
        let inline_after = "Summarize chapter 1\n\nAttached document(s):\n```md\n# \"book.md\"\nChapter 1\nAlice went to Rome.\nChapter 2\nBob went to Paris.\n```";
        let (head, docs) = split_attached_documents(inline_after);
        assert_eq!(head, "Summarize chapter 1");
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].name, "book.md");
        assert!(docs[0].text.contains("Alice went to Rome."));
        assert!(docs[0].text.contains("Chapter 2"));

        let inline_before = "Attached document(s):\n```md\n# \"book.md\"\nChapter 1\nAlice went to Rome.\n```\n\nSummarize chapter 1";
        let (head2, docs2) = split_attached_documents(inline_before);
        assert_eq!(head2, "Summarize chapter 1");
        assert_eq!(docs2.len(), 1);
        assert_eq!(docs2[0].name, "book.md");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_inlined_document_is_split_from_its_question() {
        let body = format!(
            "--- page 1 ---\n# Rheo\n\n{}",
            "Rheo is a marble statue. The statue is blue. ".repeat(20)
        );
        let trailing = format!("{body}\nWhat is Rheo?");
        let (prompt, document) = split_inline_document(&trailing);
        assert_eq!(prompt, "What is Rheo?");
        assert!(document.expect("document").contains("marble statue"));

        let leading = format!("What is Rheo?\n{body}");
        let (prompt, document) = split_inline_document(&leading);
        assert_eq!(prompt, "What is Rheo?");
        assert!(document.expect("document").contains("marble statue"));

        // A short prompt stays a prompt.
        let (prompt, document) = split_inline_document("What is Rheo?");
        assert_eq!(prompt, "What is Rheo?");
        assert!(document.is_none());
    }

    #[test]
    fn a_conversation_without_an_id_gets_a_stable_fingerprint() {
        let a = json!({"messages":[{"role":"user","content":"hello"}]});
        let b = json!({"messages":[{"role":"user","content":"hello"}]});
        let c = json!({"messages":[{"role":"user","content":"different"}]});
        assert_eq!(session_id(&a), session_id(&b));
        assert_ne!(session_id(&a), session_id(&c));
        assert!(session_id(&a).starts_with("auto-"), "{}", session_id(&a));
        let explicit = json!({"user":"alice","messages":[{"role":"user","content":"hello"}]});
        assert_eq!(session_id(&explicit), "alice");
    }

    #[test]
    fn last_documents_survive_a_reload() {
        let dir = rheo_host::test_support::temp_crate("last-docs", &[]);
        let host = Host::new(HostOptions {
            root: dir.clone(),
            cache_dir: dir.join("cache"),
            pdf_script: dir.join("pdf.sh"),
            library: false,
        });
        let documents = vec![Document {
            uri: "upload://whitepaper.md".to_string(),
            name: "whitepaper.md".to_string(),
            text: "Rheo performs one act.".to_string(),
            mime: "text/markdown",
        }];
        save_last_documents(&host, &documents);
        let loaded = load_last_documents(&host);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].name, "whitepaper.md");
        assert_eq!(loaded[0].text, "Rheo performs one act.");
        assert_eq!(loaded[0].mime, "text/markdown");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_negative_declaration_answers_no_to_the_positive_question() {
        let dir = rheo_host::test_support::temp_crate("negative", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let messages = json!([
            {"role": "user", "content": "The door is not red."},
            {"role": "assistant", "content": "soft fact recorded"},
            {"role": "user", "content": "Is the door red?"}
        ]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(
            content.contains(
                "answer: no — declared by you (session turn 1; soft fact: The door is not red)"
            ),
            "{content}"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn an_attached_text_answers_a_discourse_question() {
        let dir = rheo_host::test_support::temp_crate("discourse", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let text = "In *Wholeness and the Implicate Order*, David Bohm develops a distinction between **explicate order**, in which things appear as separately located forms, and **implicate order**, in which their relationships are enfolded within a wider organization.";
        let content = format!(
            "Attached document(s):\n```md\n# \"philosophy.md\"\n{text}\n```\n\nHow does the implicate order differ from the explicate order?"
        );
        let messages = json!([{"role": "user", "content": content}]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(content.contains("distinction between"), "{content}");
        assert!(content.contains("philosophy.md:"), "{content}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_named_document_is_removed_from_the_discourse_question() {
        let dir = rheo_host::test_support::temp_crate("named-discourse", &[]);
        let text = "In *Wholeness and the Implicate Order*, David Bohm develops a distinction between **explicate order**, in which things appear as separately located forms, and **implicate order**, in which their relationships are enfolded within a wider organization.";
        std::fs::create_dir_all(dir.join("docs")).expect("docs");
        std::fs::write(dir.join("docs/philosophy.md"), text).expect("document");
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let messages = json!([{"role": "user", "content": "@docs/philosophy.md How does the implicate order differ from the explicate order?"}]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(content.contains("philosophy.md:"), "{content}");
        assert!(content.contains("distinction between"), "{content}");
        assert!(!content.contains("does not interpret prose"), "{content}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_service_reader_pack_is_live() {
        let dir = rheo_host::test_support::temp_crate("pack", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let document = Document {
            uri: "upload://door.txt".to_string(),
            name: "door.txt".to_string(),
            text: "The door is not red.\n".to_string(),
            mime: "text/plain",
        };
        let fact = rheo_host::soft::SoftAssertion {
            subject: "door".to_string(),
            predicate: "red".to_string(),
            polarity: "positive".to_string(),
            sentence: "The door is red.".to_string(),
            turn: 1,
        };
        let report = service
            .reader_pack(std::slice::from_ref(&document), None, &fact)
            .expect("pack");
        let receipt = report.receipt;
        eprintln!("PACK RECEIPT {receipt:?}");
        assert!(
            receipt
                .as_deref()
                .is_some_and(|receipt| receipt.contains("session turn 1")),
            "{receipt:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_shared_content_key_enters_the_service_pack_once() {
        let _env = LIBRARY_ENV.lock().unwrap();
        let dir = rheo_host::test_support::temp_crate(
            "shared",
            &[("library/door.md", "The door is not red.\n")],
        );
        let library_dir = dir.join("library");
        let library_path = library_dir.join("door.md");
        unsafe { std::env::set_var("RHEO_LIBRARY_DIR", &library_dir) };
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: true,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        if reader_binary().is_none() {
            eprintln!("skip: no rheo-read binary");
            unsafe { std::env::remove_var("RHEO_LIBRARY_DIR") };
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        let document = Document {
            uri: "upload://door.txt".to_string(),
            name: "door.txt".to_string(),
            text: "The door is not red.\n".to_string(),
            mime: "text/plain",
        };
        let fact = rheo_host::soft::SoftAssertion {
            subject: "door".to_string(),
            predicate: "red".to_string(),
            polarity: "positive".to_string(),
            sentence: "The door is red.".to_string(),
            turn: 1,
        };
        let report = service
            .reader_pack(std::slice::from_ref(&document), Some(&library_path), &fact)
            .expect("pack");
        assert_eq!(report.scopes, 2, "two scope entries");
        assert_eq!(report.signed, 1, "the shared content key enters once");
        assert!(report.receipt.is_some());
        unsafe { std::env::remove_var("RHEO_LIBRARY_DIR") };
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_automatic_library_entry_is_the_pack_scope() {
        let _env = LIBRARY_ENV.lock().unwrap();
        let dir = rheo_host::test_support::temp_crate(
            "auto-lib",
            &[("library/door.md", "The door is not red.\n")],
        );
        let library_dir = dir.join("library");
        unsafe { std::env::set_var("RHEO_LIBRARY_DIR", &library_dir) };
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: true,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        if reader_binary().is_none() {
            eprintln!("skip: no rheo-read binary");
            unsafe { std::env::remove_var("RHEO_LIBRARY_DIR") };
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        let messages = json!([
            {"role": "user", "content": "The door is red."},
            {"role": "assistant", "content": "soft fact recorded"},
            {"role": "user", "content": "Is the door red?"}
        ]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(content.contains("contradicts observed"), "{content}");
        assert!(content.contains("door.md"), "{content}");
        unsafe { std::env::remove_var("RHEO_LIBRARY_DIR") };
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_plain_question_answers_from_the_global_library() {
        let _env = LIBRARY_ENV.lock().unwrap();
        let dir = rheo_host::test_support::temp_crate(
            "auto-answer",
            &[("library/door.md", "The door is open.\n")],
        );
        let library_dir = dir.join("library");
        unsafe { std::env::set_var("RHEO_LIBRARY_DIR", &library_dir) };
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: true,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        if reader_binary().is_none() {
            eprintln!("skip: no rheo-read binary");
            unsafe { std::env::remove_var("RHEO_LIBRARY_DIR") };
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        let messages = json!([
            {"role": "user", "content": "What is the door?"}
        ]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(content.contains("source: global library"), "{content}");
        assert!(content.contains("definition: door = open"), "{content}");
        assert!(!content.contains("exact engine"), "{content}");
        unsafe { std::env::remove_var("RHEO_LIBRARY_DIR") };
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_library_how_to_answers_with_cited_aspects_not_a_code_example_refusal() {
        let _env = LIBRARY_ENV.lock().unwrap();
        let dir = rheo_host::test_support::temp_crate(
            "howto-evidence",
            &[
                (
                    "library/clifford.md",
                    "Clifford algebra uses a rotor to perform a rotational transformation of a vector.\n",
                ),
                (
                    "library/rust_guide.md",
                    "Rust programs manage ownership and borrowing without a garbage collector.\n",
                ),
            ],
        );
        let library_dir = dir.join("library");
        let ledger_dir = dir.join("ledger");
        let text_dir = dir.join("text");
        unsafe {
            std::env::set_var("RHEO_LIBRARY_DIR", &library_dir);
            std::env::set_var("RHEO_LEDGER_DIR", &ledger_dir);
            std::env::set_var("RHEO_TEXT_DIR", &text_dir);
        }
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: true,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        if rheo_binary().is_none() {
            eprintln!("skip: no rheo binary");
            unsafe {
                std::env::remove_var("RHEO_LIBRARY_DIR");
                std::env::remove_var("RHEO_LEDGER_DIR");
                std::env::remove_var("RHEO_TEXT_DIR");
            }
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        let messages = json!([
            {"role": "user", "content": "how to make a Clifford rotational transform in rust?"}
        ]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(
            content.contains("aspect concept (clifford, rotational, transform)"),
            "{content}"
        );
        assert!(content.contains("passages, not a procedure"), "{content}");
        assert!(content.contains("no attested Rust procedure"), "{content}");
        assert!(!content.contains("no code example"), "{content}");
        unsafe {
            std::env::remove_var("RHEO_LIBRARY_DIR");
            std::env::remove_var("RHEO_LEDGER_DIR");
            std::env::remove_var("RHEO_TEXT_DIR");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_json_automatic_library_answer_names_the_scope_in_its_basis() {
        let _env = LIBRARY_ENV.lock().unwrap();
        let dir = rheo_host::test_support::temp_crate(
            "auto-json",
            &[("library/door.md", "The door is open.\n")],
        );
        let library_dir = dir.join("library");
        unsafe { std::env::set_var("RHEO_LIBRARY_DIR", &library_dir) };
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: true,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        if reader_binary().is_none() {
            eprintln!("skip: no rheo-read binary");
            unsafe { std::env::remove_var("RHEO_LIBRARY_DIR") };
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        let messages = json!([
            {"role": "user", "content": "What is the door? Respond in JSON."}
        ]);
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        let envelope: Value = serde_json::from_str(content).expect("reader envelope");
        assert_eq!(envelope["status"], "supported", "{content}");
        assert_eq!(envelope["source"]["kind"], "explicit", "{content}");
        let target = envelope["source"]["target"]
            .as_str()
            .expect("source target");
        assert!(target.ends_with("library/door.md"), "{content}");
        unsafe { std::env::remove_var("RHEO_LIBRARY_DIR") };
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_declared_fact_that_contradicts_the_document_is_a_two_citation_receipt() {
        let dir = rheo_host::test_support::temp_crate(
            "declared",
            &[("door.txt", "The door is not red.\n")],
        );
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let messages = json!([
            {"role": "user", "content": "The door is red."},
            {"role": "assistant", "content": "soft fact recorded"},
            {"role": "user", "content": [
                {"type": "file", "file": {"filename": "door.txt"}},
                {"type": "text", "text": "Is the door red?"}
            ]}
        ]);
        if reader_binary().is_none() {
            eprintln!("skip: no rheo-read binary");
            let _ = fs::remove_dir_all(dir);
            return;
        }
        let req = Request {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
        };
        let Reply::Json(200, reply) = service.chat(&req) else {
            panic!("expected 200 json");
        };
        let content = reply["choices"][0]["message"]["content"]
            .as_str()
            .expect("content");
        assert!(
            content.contains("declared `door is red` at session turn 1"),
            "{content}"
        );
        assert!(content.contains("contradicts observed"), "{content}");
        assert!(content.contains("(document door.txt)"), "{content}");
        assert!(!content.contains("answer: yes"), "{content}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_named_session_persists_its_documents_and_knowledge_keys() {
        let dir = rheo_host::test_support::temp_crate("session-docs", &[]);
        let host = Host::new(HostOptions {
            root: dir.clone(),
            cache_dir: dir.join("cache"),
            pdf_script: dir.join("pdf.sh"),
            library: false,
        });
        let text = "Rheo performs one act.\nA body is a projection.\n";
        let documents = vec![Document {
            uri: "upload://book.pdf".to_string(),
            name: "book.pdf".to_string(),
            text: text.to_string(),
            mime: "text/plain",
        }];
        save_session_documents(&host, "alpha_team", &documents, 0x2a);
        let loaded = load_session_documents(&host, "alpha_team");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].text, text);
        let raw = fs::read_to_string(session_path(&host, "alpha_team")).unwrap();
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        let key = parsed[0]["knowledge"].as_str().unwrap();
        assert!(
            key.starts_with(&format!(
                "knowledge-{:016x}-0-l{:016x}-r",
                rheo_effect::document_hash(text),
                0x2a
            )),
            "{key}"
        );
        assert!(
            key.ends_with(&format!(
                "-c{}-k{}",
                rheo_effect::ENVELOPE_CONTRACT,
                rheo_effect::KNOWLEDGE_VERSION
            )),
            "{key}"
        );
        assert_eq!(
            session_id(&json!({"session_id": "Alpha Team"})),
            "alpha_team"
        );
        assert_eq!(session_id(&json!({"user": "bob"})), "bob");
        assert_eq!(session_id(&json!({})), "default");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_reader_commands_carry_the_service_cache() {
        let dir = rheo_host::test_support::temp_crate("commands", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let reader = Path::new("/bin/true");
        let args = |command: &Command| -> Vec<String> {
            command
                .get_args()
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect()
        };
        let ask = service.reader_command(
            reader,
            "q",
            &[std::path::PathBuf::from("a.md")],
            Path::new("/wn"),
            None,
            true,
            None,
        );
        let ask = args(&ask);
        let at = ask
            .iter()
            .position(|arg| arg == "--cache")
            .expect("ask cache");
        assert_eq!(ask[at + 1], service.reader_cache().to_string_lossy());
        let library = service.reader_command(
            reader,
            "q",
            &[std::path::PathBuf::from("a.md")],
            Path::new("/wn"),
            None,
            true,
            Some("door.md"),
        );
        let env: Vec<(String, String)> = library
            .get_envs()
            .filter_map(|(key, value)| {
                Some((
                    key.to_string_lossy().into_owned(),
                    value?.to_string_lossy().into_owned(),
                ))
            })
            .collect();
        assert!(
            env.contains(&("RHEO_LIBRARY_ENTRY".to_string(), "door.md".to_string())),
            "{env:?}"
        );
        let compact =
            service.compact_command(reader, Path::new("a.md"), Path::new("/wn"), &[], true);
        let compact = args(&compact);
        let at = compact
            .iter()
            .position(|arg| arg == "--cache")
            .expect("compact cache");
        assert_eq!(compact[at + 1], service.reader_cache().to_string_lossy());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restart_inherits_the_run_flags() {
        let parts: Vec<String> = [
            "rheo-serve",
            "serve",
            "run",
            "--bind",
            "127.0.0.1:8787",
            "--reader",
            "books",
        ]
        .iter()
        .map(|part| part.to_string())
        .collect();
        assert_eq!(
            run_args(&parts),
            vec!["--bind", "127.0.0.1:8787", "--reader", "books"]
        );
        assert!(run_args(&parts[..2]).is_empty());
    }

    #[test]
    fn soft_facts_do_not_consume_an_inlined_document() {
        let body = format!(
            "--- page 1 ---\n# Rheo\n\n{}",
            "Rheo is a marble statue. The statue is blue. ".repeat(20)
        );
        let text = format!("{body}\nWhat is Rheo?");
        let messages = vec![json!({"role": "user", "content": text})];
        let (out, _, _, _, _) = apply_soft_facts(&messages);
        assert_eq!(
            content_text(&out[0]).as_deref(),
            Some("What is Rheo?"),
            "the question survives the soft-fact pass"
        );
    }

    #[test]
    fn a_seed_is_a_session_soft_fact() {
        for (text, remaining) in [
            ("roll 2d6. Seed 42.", "roll 2d6 seed 42"),
            ("Seed 42. Roll 2d6", "Roll 2d6 seed 42"),
        ] {
            let messages = vec![json!({"role": "user", "content": text})];
            let (out, _, _, seed, fact_only) = apply_soft_facts(&messages);
            assert_eq!(seed.map(|seed| seed.seed), Some(42), "{text}");
            assert!(!fact_only, "{text}");
            assert_eq!(content_text(&out[0]).as_deref(), Some(remaining), "{text}");
        }

        let messages = vec![
            json!({"role": "user", "content": "Seed 42."}),
            json!({"role": "assistant", "content": "soft fact recorded: seed 42"}),
            json!({"role": "user", "content": "roll 2d6"}),
        ];
        let (out, _, _, seed, fact_only) = apply_soft_facts(&messages);
        assert_eq!(seed.map(|seed| seed.seed), Some(42));
        assert!(!fact_only);
        assert_eq!(
            content_text(&out[2]).as_deref(),
            Some("roll 2d6 seed 42"),
            "a later roll infers the session seed"
        );
    }

    #[test]
    fn document_bounds_refuse_an_unbounded_turn() {
        let document = |index: usize| Document {
            uri: format!("upload://{index}"),
            name: format!("{index}.md"),
            text: "x".to_string(),
            mime: "text/markdown",
        };
        let many: Vec<Document> = (0..MAX_CHAT_DOCUMENTS + 1).map(document).collect();
        assert!(document_bounds(&many).is_err());
        let ok: Vec<Document> = (0..MAX_CHAT_DOCUMENTS).map(document).collect();
        assert!(document_bounds(&ok).is_ok());
    }

    #[test]
    fn soft_facts_cover_all_turns_and_are_capped() {
        let mut messages = Vec::new();
        messages.push(json!({"role": "user", "content": "Old is a fact."}));
        for index in 0..MAX_SOFT_FACTS + 1 {
            messages.push(json!({
                "role": "user",
                "content": format!("Fact{index} is a thing.")
            }));
        }
        let (_, facts, assertions, _, _) = apply_soft_facts(&messages);
        assert!(facts.len() <= MAX_SOFT_FACTS, "{}", facts.len());
        assert_eq!(assertions.len(), MAX_SOFT_FACTS, "the list is capped");
        assert!(
            assertions
                .iter()
                .any(|assertion| assertion.subject == "Old"),
            "a fact from the first turn survives"
        );
    }

    #[test]
    fn the_debug_clear_endpoint_drops_the_document_cache() {
        let dir =
            rheo_host::test_support::temp_crate("serve-clear", &[("cache/reader/index", "x")]);
        let cache = dir.join("cache");
        fs::write(cache.join(LAST_DOCUMENTS), "[]").unwrap();
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: cache.clone(),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: false,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(vec![Document {
                uri: "upload://a.md".to_string(),
                name: "a.md".to_string(),
                text: "hello".to_string(),
                mime: "text/markdown",
            }]),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let request = Request {
            method: "POST".to_string(),
            path: "/debug/clear".to_string(),
            body: br#"{"reader":true}"#.to_vec(),
        };
        let Reply::Json(200, reply) = service.route(&request) else {
            panic!("expected 200 json");
        };
        assert_eq!(reply["status"], "cleared");
        assert_eq!(reply["reader"], true);
        assert!(service.last_documents.lock().unwrap().is_empty());
        assert!(!cache.join(LAST_DOCUMENTS).exists());
        assert!(!cache.join("reader").exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_clear_command_is_a_tombstone() {
        assert!(session_command("clear facts"));
        assert!(session_command("Please clear the cache."));
        assert!(session_command("Can you clear facts please"));
        assert!(!session_command("clear the cache in nginx"));
        let messages = vec![
            json!({"role": "user", "content": "A FLIPFLIP is a kind of yellow horse."}),
            json!({"role": "assistant", "content": "soft fact recorded"}),
            json!({"role": "user", "content": "clear facts"}),
            json!({"role": "assistant", "content": "cleared"}),
            json!({"role": "user", "content": "Are flipflips related to horses?"}),
        ];
        let (_, _, assertions, _, _) = apply_soft_facts(&messages);
        assert!(assertions.is_empty(), "{assertions:?}");
        assert_eq!(session_start(&messages), 3);
        let prior = [
            json!({"role": "user", "content": "Code me a Rust server that root api call returns html with the text hello world"}),
            json!({"role": "user", "content": "clear cache"}),
            json!({"role": "user", "content": "Now make it say hello cat instead of hello world."}),
        ];
        assert!(prior_construction(&prior[..2]).is_none());
    }

    #[test]
    fn a_chat_clear_command_drops_earlier_facts() {
        let dir = rheo_host::test_support::temp_crate("serve-clear-chat", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let chat = |messages: Value| -> String {
            let req = Request {
                method: "POST".to_string(),
                path: "/v1/chat/completions".to_string(),
                body: serde_json::to_vec(&json!({"model": "rheo", "messages": messages})).unwrap(),
            };
            let Reply::Json(200, reply) = service.chat(&req) else {
                panic!("expected 200 json");
            };
            reply["choices"][0]["message"]["content"]
                .as_str()
                .expect("content")
                .to_string()
        };
        assert!(
            chat(json!([{"role": "user", "content": "clear facts"}])).contains("cleared"),
            "the command is acknowledged"
        );
        let stale = chat(json!([
            {"role": "user", "content": "A FLIPFLIP is a kind of yellow horse."},
            {"role": "assistant", "content": "soft fact recorded"},
            {"role": "user", "content": "clear facts"},
            {"role": "assistant", "content": "cleared"},
            {"role": "user", "content": "Are flipflips related to horses?"}
        ]));
        assert!(!stale.contains("declared by you"), "{stale}");
        let fresh = chat(json!([
            {"role": "user", "content": "A FLIPFLIP is a kind of yellow horse."},
            {"role": "assistant", "content": "soft fact recorded"},
            {"role": "user", "content": "clear facts"},
            {"role": "assistant", "content": "cleared"},
            {"role": "user", "content": "A GRUMP is a kind of green frog."},
            {"role": "assistant", "content": "soft fact recorded"},
            {"role": "user", "content": "Are grumps related to frogs?"}
        ]));
        assert!(fresh.contains("answer: yes"), "{fresh}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_clear_command_drops_earlier_attachments() {
        let dir = rheo_host::test_support::temp_crate("serve-clear-doc", &[]);
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let body = format!(
            "--- page 1 ---\n# Rheo\n\n{}\nWhat is Rheo?",
            "Rheo is a marble statue. The statue is blue. ".repeat(20)
        );
        let attached = json!({"role": "user", "content": body});
        assert_eq!(
            service
                .documents(std::slice::from_ref(&attached))
                .unwrap()
                .len(),
            1,
            "the inline document is in scope"
        );
        assert!(
            service
                .documents(&[attached, json!({"role": "user", "content": "clear cache"}),])
                .unwrap()
                .is_empty(),
            "the clear command is a barrier"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn both_entry_points_dispatch_help_without_binding() {
        assert_eq!(command(&["--help".to_string()]).unwrap(), ExitCode::SUCCESS);
        assert_eq!(
            cli_command(&["--help".to_string()]).unwrap(),
            ExitCode::SUCCESS
        );
    }
    #[test]
    fn a_form_attested_only_by_unconverted_sources_names_the_remedy() {
        let _env = LIBRARY_ENV.lock().unwrap();
        let dir = rheo_host::test_support::temp_crate("form-unreadable", &[]);
        let library_dir = dir.join("library");
        let books = dir.join("books");
        fs::create_dir_all(&library_dir).unwrap();
        fs::create_dir_all(&books).unwrap();
        // A poems PDF with no converted-text mirror: the source attests the
        // form by name but cannot be read.
        fs::write(books.join("poems-test.pdf"), b"%PDF-junk").unwrap();
        std::os::unix::fs::symlink(&books, library_dir.join("books")).unwrap();
        unsafe { std::env::set_var("RHEO_LIBRARY_DIR", &library_dir) };
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: true,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let error = service
            .form_answer("Tell me a poem.")
            .expect_err("poem form");
        assert!(error.contains("converted text is missing"), "{error}");
        assert!(error.contains("poems-test.pdf"), "{error}");
        assert!(error.contains("rheo ls --index"), "{error}");
        unsafe { std::env::remove_var("RHEO_LIBRARY_DIR") };
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_form_attested_by_an_unconverted_source_converts_on_demand() {
        let _env = LIBRARY_ENV.lock().unwrap();
        let dir = rheo_host::test_support::temp_crate("form-convert", &[]);
        let library_dir = dir.join("library");
        let books = dir.join("books");
        fs::create_dir_all(&library_dir).unwrap();
        fs::create_dir_all(&books).unwrap();
        fs::write(books.join("poems-test.pdf"), b"%PDF-junk").unwrap();
        std::os::unix::fs::symlink(&books, library_dir.join("books")).unwrap();
        // A fake converter: whatever the input, it writes one poem page.
        let script = dir.join("pdf.sh");
        fs::write(
            &script,
            "#!/usr/bin/env bash\nout=\"\"\nwhile [ $# -gt 0 ]; do case \"$1\" in --output) out=$2; shift 2;; *) shift;; esac; done\ncat > \"$out\" <<'EOF'\n=== page 1 ===\nThe Parrot and the Grocer\n\nThere was once a grocer who owned a handsome green parrot. The parrot spoke most eloquently and kept watch over the shop all day.\nEOF\n",
        )
        .unwrap();
        unsafe { std::env::set_var("RHEO_LIBRARY_DIR", &library_dir) };
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: script,
                library: true,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let answer = service
            .form_answer("Tell me a poem.")
            .expect("converted poem");
        assert!(answer.contains("Parrot and the Grocer"), "{answer}");
        assert!(answer.contains("green parrot"), "{answer}");
        let mirror = rheo_library::text_mirror("books/poems-test.pdf");
        assert!(mirror.is_file(), "mirror written at {}", mirror.display());
        assert!(
            fs::read_to_string(&mirror).is_ok_and(|text| text.contains("Parrot")),
            "mirror holds the converted text"
        );
        unsafe { std::env::remove_var("RHEO_LIBRARY_DIR") };
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_suffix_strips_the_apply_phrase_without_touching_the_mechanism() {
        let prompt = "add a function named doubled(values: &[i64]) -> Vec<i64> that maps each value in values to value * 2 to src/lib.rs and apply the change";
        assert!(wants_write(prompt));
        assert_eq!(
            strip_write_suffix(prompt),
            "add a function named doubled(values: &[i64]) -> Vec<i64> that maps each value in values to value * 2 to src/lib.rs"
        );
        assert_eq!(
            strip_write_suffix(
                "update function total in src/lib.rs to returns the product of values and overwrite"
            ),
            "update function total in src/lib.rs to returns the product of values"
        );
    }

    #[test]
    fn attached_truth_queries_use_the_engine_and_carry_hypothetical_probes() {
        let first_order = Document {
            uri: "upload://logic.md".to_string(),
            name: "logic.md".to_string(),
            text: "All rabbits are cute.\nSome turtles exist.\nRock is still.\n".to_string(),
            mime: "text/markdown",
        };
        let Some(Intent::Direct(value)) = truth_query_intent(
            "true, false, or uncertain: Rock is a turtle.",
            std::slice::from_ref(&first_order),
            true,
        ) else {
            panic!("first-order truth query should answer directly");
        };
        assert_eq!(value["status"], "ok", "{value}");
        assert_eq!(value["rows"][0]["answer"], "UNCERTAIN", "{value}");
        let probes = value["rows"][0]["abductive_probes"]
            .as_array()
            .expect("probes");
        assert!(!probes.is_empty(), "{value}");
        assert!(
            probes.iter().all(|probe| probe["tier"] == "hypothetical"),
            "{value}"
        );

        let propositional = Document {
            uri: "upload://simple.md".to_string(),
            name: "simple.md".to_string(),
            text: "It is a fact that the lamp is on.\n".to_string(),
            mime: "text/markdown",
        };
        let Some(Intent::Direct(value)) = truth_query_intent(
            "true, false, or uncertain: The door is open.",
            &[propositional],
            true,
        ) else {
            panic!("propositional truth query should answer directly");
        };
        assert_eq!(value["rows"][0]["basis"], "propositional_entailment");
        assert_eq!(value["rows"][0]["answer"], "UNCERTAIN");
        assert_eq!(value["rows"][0]["abductive_probes"][0]["kind"], "question");
        assert_eq!(
            value["rows"][0]["abductive_probes"][0]["tier"],
            "hypothetical"
        );
    }

    #[test]
    fn markdown_paragraphs_double_space_with_an_nbsp_line() {
        // One blank line between paragraphs; no spacer token (measured
        // over-spaced twice in LibreChat: own-paragraph, then head-of-next).
        assert_eq!(
            Server::markdown_paragraphs("First paragraph.\n\n\nSecond paragraph."),
            "First paragraph.\n\nSecond paragraph."
        );
        assert_eq!(
            Server::markdown_paragraphs("One paragraph only."),
            "One paragraph only."
        );
    }

    #[test]
    fn turn_has_attachment_detects_fenced_markdown() {
        let messages = vec![json!({
            "role": "user",
            "content": "Analyze this:\n```markdown\n# Spec\nIf A, B. A.\n```\n"
        })];
        assert!(turn_has_attachment(&messages));
    }

    #[test]
    fn mask_upload_paths_replaces_cache_paths_with_user_filenames() {
        let cache = Path::new("/home/u/.local/state/rheo/cache");
        let docs = vec![
            Document {
                uri: "upload://mutual_nda.pdf".to_string(),
                name: "mutual_nda.pdf".to_string(),
                mime: "application/pdf",
                text: "a".to_string(),
            },
            Document {
                uri: "upload://nda_amendment.pdf".to_string(),
                name: "nda_amendment.pdf".to_string(),
                mime: "application/pdf",
                text: "b".to_string(),
            },
        ];
        let raw =
            "unknown: /home/u/.local/state/rheo/cache/reader/doc0.pdf vs cache/reader/doc1.pdf";
        assert_eq!(
            mask_upload_paths(raw, &docs, cache),
            "unknown: mutual_nda.pdf vs nda_amendment.pdf"
        );
    }

    #[test]
    fn two_doc_structural_diff_reports_revised_added_and_removed() {
        let docs = vec![
            Document {
                uri: "upload://base.pdf".to_string(),
                name: "base.pdf".to_string(),
                mime: "application/pdf",
                text: "Confidentiality shall last for 3 years. Governing law is Delaware. Old clause applies only in 2020.".to_string(),
            },
            Document {
                uri: "upload://amendment.pdf".to_string(),
                name: "amendment.pdf".to_string(),
                mime: "application/pdf",
                text: "Confidentiality shall last for 5 years. Governing law is Delaware. New notice requirement is 30 days.".to_string(),
            },
        ];
        let Intent::Observed(text) = two_doc_structural_diff(&docs, false) else {
            panic!("expected observed text diff");
        };
        assert!(text.contains("base.pdf vs amendment.pdf"), "{text}");
        assert!(text.contains("shared: 1"), "{text}");
        assert!(text.contains("revised"), "{text}");
        assert!(
            text.contains("3 years") && text.contains("5 years"),
            "{text}"
        );
        assert!(
            text.contains("removed:") && text.contains("added:"),
            "{text}"
        );
        assert!(
            text.contains("interference:") && text.contains("constructive:"),
            "{text}"
        );
        assert!(!text.contains("/cache/"), "{text}");

        let Intent::Direct(payload) = two_doc_structural_diff(&docs, true) else {
            panic!("expected direct json diff");
        };
        assert!(
            payload["interference"]["constructive"]
                .as_array()
                .is_some_and(|rows| !rows.is_empty()),
            "{payload}"
        );
    }

    #[test]
    fn serve_routes_distill_and_inline_task_preview() {
        let dir = rheo_host::test_support::temp_crate("serve-holon", &[]);
        std::fs::create_dir_all(dir.join("models")).unwrap();
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };

        let distilled = service
            .holon_task_or_distill_answer(
                "distill: code=E0425, target=secret_file.rs, action=snapshot_files, arg=overlay(secret_file.rs), party=serve_a",
                true,
            )
            .expect("distill intent");
        let Intent::Direct(payload) = distilled else {
            panic!("expected direct distill payload");
        };
        assert_eq!(payload["action_template"], "overlay(?file)", "{payload}");
        assert!(!payload.to_string().contains("secret_file"), "{payload}");

        let task = service
            .holon_task_or_distill_answer(
                "- `[ ]` **S1 — Check.** Run check. Falsifier: `true`.",
                true,
            )
            .expect("task intent");
        let Intent::Direct(task_payload) = task else {
            panic!("expected direct task payload");
        };
        assert_eq!(task_payload["status"], "preview", "{task_payload}");
        assert_eq!(task_payload["id"], "S1", "{task_payload}");

        let natural = service
            .holon_task_or_distill_answer(
                "remember fix: missing_mechanism on kidney -> reframe_query(What is kidney?)",
                true,
            )
            .expect("natural remember fix");
        let Intent::Direct(nat_payload) = natural else {
            panic!("expected direct remember_fix payload");
        };
        assert_eq!(
            nat_payload["action_template"], "What is ?subject?",
            "{nat_payload}"
        );

        let recalled = service
            .holon_task_or_distill_answer("recall rules", true)
            .expect("recall rules");
        let Intent::Direct(rec_payload) = recalled else {
            panic!("expected direct recall payload");
        };
        assert_eq!(rec_payload["count"], 1, "{rec_payload}");

        let batch = service
            .holon_task_or_distill_answer(
                "- `[ ]` **B1 — Check.** Action: check missing.txt.\n- `[ ]` **B2 — Falsify.** Falsifier: `true`.",
                true,
            )
            .expect("batch preview");
        let Intent::Direct(batch_payload) = batch else {
            panic!("expected direct batch payload");
        };
        assert_eq!(
            batch_payload["kind"], "task_batch_preview",
            "{batch_payload}"
        );
        assert_eq!(batch_payload["previewed"], 2, "{batch_payload}");

        let mut refused = json!({
            "status": "refused",
            "reason": "missing_mechanism: retrieved passages mention `liver` without describing what it does"
        });
        attach_serve_self_heal(&dir, "serve_a", &mut refused);
        assert_eq!(
            refused["self_heal"]["action_kind"], "reframe_query",
            "{refused}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v21_5_serve_and_kernel_parity_with_abductive_probe() {
        let dir = rheo_host::test_support::temp_crate("serve-v21-5", &[]);
        std::fs::create_dir_all(dir.join("models")).unwrap();
        std::fs::write(dir.join("a.md"), "The cache is bounded.\n").unwrap();
        std::fs::write(dir.join("b.md"), "The cache is not bounded.\n").unwrap();
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let model_dir = rheo_host::privacy::model_dir_for(Some(&dir));
        for prompt in ["compare a.md b.md", "build a token bucket rate limiter"] {
            let Intent::Direct(serve_payload) = service
                .holon_task_or_distill_answer(prompt, true)
                .expect("serve answer")
            else {
                panic!("expected direct payload for `{prompt}`");
            };
            let outcome = rheo_host::holon_kernel::evaluate(&rheo_host::holon_kernel::TurnInput {
                prompt,
                source: None,
                root: &dir,
                model_dir: model_dir.as_deref(),
                party: "serve",
                allow_write: false,
            })
            .expect("kernel outcome");
            assert_eq!(serve_payload["status"], outcome.status, "{prompt}");
            assert_eq!(serve_payload["kind"], outcome.kind, "{prompt}");
            let kernel_payload = outcome.payload;
            assert_eq!(
                serve_payload["status"], kernel_payload["status"],
                "{prompt}"
            );
            assert_eq!(serve_payload["kind"], kernel_payload["kind"], "{prompt}");
            if prompt.starts_with("build ") {
                assert_eq!(kernel_payload["reason_code"], "uninterpretable_task");
                assert!(
                    kernel_payload["abductive_probe"]["probe_question"]
                        .as_str()
                        .is_some_and(|q| !q.is_empty()),
                    "{kernel_payload}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v23_service_chat_reads_grep_and_optimize_share_core() {
        let source = "/// Returns the sum of values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n";
        let manifest = rheo_host::test_support::cargo_toml("serve-v23");
        let dir = rheo_host::test_support::temp_crate(
            "serve-v23",
            &[
                ("Cargo.toml", manifest.as_str()),
                ("src/lib.rs", source),
                (
                    "docs/guide.md",
                    "# Guide\n\n## Setup\n\nThe cache is bounded by configuration.\n",
                ),
            ],
        );
        let service = Server {
            host: Host::new(HostOptions {
                root: dir.clone(),
                cache_dir: dir.join("cache"),
                pdf_script: dir.join("pdf.sh"),
                library: false,
            }),
            reader: None,
            profile: None,
            plain: true,
            reader_lock: Mutex::new(()),
            last_documents: Mutex::new(Vec::new()),
            mcp: Mutex::new(Registry::new()),
            counter: AtomicU64::new(1),
        };
        let ask = |prompt: &str, json_mode: bool| {
            let mut body = json!({
                "model": "rheo",
                "messages": [{"role": "user", "content": prompt}]
            });
            if json_mode {
                body["response_format"] = json!({"type": "json_object"});
            }
            let request = Request {
                method: "POST".to_string(),
                path: "/v1/chat/completions".to_string(),
                body: serde_json::to_vec(&body).unwrap(),
            };
            service.chat(&request)
        };
        let content = |reply: Reply| {
            let Reply::Json(200, value) = reply else {
                panic!("expected 200 json");
            };
            value["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or_default()
                .to_string()
        };

        let read = content(ask("read src/lib.rs", false));
        assert!(read.contains("pub fn total"), "{read}");
        assert!(!read.contains("not an allowed resource"), "{read}");
        let read_json = content(ask("read src/lib.rs", true));
        let nested: Value = serde_json::from_str(&read_json).expect("read json");
        assert_eq!(nested["kind"], "read", "{nested}");
        assert!(
            nested["answer"]
                .as_str()
                .is_some_and(|answer| answer.contains("pub fn total")),
            "{nested}"
        );

        for prompt in [
            "grep cache docs",
            "search cache docs",
            "search for cache",
            "find cache in docs/guide.md",
        ] {
            let grep = content(ask(prompt, false));
            assert!(
                grep.contains("docs/guide.md") && grep.contains("purpose:"),
                "{prompt}: {grep}"
            );
        }
        let natural_grep = content(ask("find an API to write a file", false));
        assert!(!natural_grep.contains("purpose:"), "{natural_grep}");
        let natural_read = content(ask("read the docs", false));
        assert!(
            !natural_read.contains("not an allowed resource"),
            "{natural_read}"
        );

        let optimize = content(ask("optimize src/lib.rs", false));
        assert!(
            optimize.contains("proposed") && !optimize.contains("missing_knowledge"),
            "{optimize}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn attribution_tier_answer_separates_observed_and_attributed() {
        let doc = Document {
            uri: "upload://notes.md".to_string(),
            name: "notes.md".to_string(),
            mime: "text/markdown",
            text:
                "Bob claimed that the service is down. Alice observed that the service is not down."
                    .to_string(),
        };
        let Some(Intent::Observed(text)) =
            attribution_tier_answer("Is there a contradiction in what happened?", &doc, false)
        else {
            panic!("expected attribution tier answer");
        };
        assert!(text.contains("observed (notes.md p1)"), "{text}");
        assert!(
            text.contains("attributed (notes.md p1, unverified report)"),
            "{text}"
        );
        assert!(text.contains("observed overrides attributed"), "{text}");
    }

    #[test]
    fn cross_check_claims_match_shared_subject_and_predicate_only() {
        let claims = extract_cross_check_claims("answer: Water boils is 100 C.");
        assert_eq!(claims.len(), 1);
        assert_eq!(
            compare_claim_to_sentence(&claims[0], "Water boils is 100 C at sea level."),
            Some("corroborates")
        );
        assert_eq!(
            compare_claim_to_sentence(&claims[0], "Water boils is 80 C at altitude."),
            Some("contradicts")
        );
        assert_eq!(
            compare_claim_to_sentence(&claims[0], "Geometric algebra has blades."),
            None
        );
    }
}
