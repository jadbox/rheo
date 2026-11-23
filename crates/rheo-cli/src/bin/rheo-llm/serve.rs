//! Local HTTP service: an OpenAI-compatible chat endpoint and an MCP
//! JSON-RPC endpoint over the same exact engine.
//!
//! The service is an adapter, never a second implementation:
//! - answers come from `crate::answer_json` and `rheo-reason`;
//! - certificates come from `rheo_reason::rheom`;
//! - bash plans come from `plugin_host::plan_shell`;
//! - documents are loaded by `ask::load_document`.
//!
//! A chat request either answers an explicit `{program, query}` request or
//! returns a tool call for one of the engine tools. MCP exposes `tools/list`,
//! `tools/call`, `resources/list`, and `resources/read`. Prose uploads stay
//! resources; the one document reader remains `rheo-read`.

use rheo_library as lib;
use rheo_reason::{evaluate, ground, parse_atom, parse_program};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEFAULT_BIND: &str = "127.0.0.1:8787";
const MAX_BODY: usize = 8 * 1024 * 1024;
const MAX_HEADER: usize = 64 * 1024;
const MAX_RESOURCES: usize = 1000;
const LIBRARY_URI: &str = "rheo-library:///";
const TOOL_QUERY: &str = "rheo_query";
const TOOL_CHECK: &str = "rheo_check";
const TOOL_READ: &str = "rheo_read_resource";
const TOOL_LIST: &str = "rheo_list_resources";
const TOOL_PLAN: &str = "rheo_plan";

pub(crate) fn command(args: &[String]) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        Some("start") => start(&args[1..]),
        Some("stop") => stop(&args[1..]),
        Some("status") => status(&args[1..]),
        Some("run") => run(&args[1..]),
        None | Some("-h") | Some("--help") => {
            print_help();
            Ok(ExitCode::SUCCESS)
        }
        Some(other) => Err(format!(
            "unknown `serve` command `{other}`; use start, stop, status, or run"
        )),
    }
}

fn print_help() {
    println!(
        "\
Usage: rheo-llm serve <start|stop|status|run> [options]

  start    start a background service
  stop     stop the service recorded for the bind address
  status   report whether it is running
  run      run in the foreground

Options:
  --bind ADDR       listen address (default: {DEFAULT_BIND})
  --root DIR        workspace root for resources and program paths (default: .)
  --state-dir DIR   PID and log directory (default: XDG state or ~/.local/state/rheo)
  --log FILE        start: service log file
  --library         expose the global library as resources (default: on)
  --no-library      do not expose the global library
  -h, --help        show this help

Chat: OpenAI /v1/chat/completions with tools and SSE streaming.
MCP:  /mcp tools/list, tools/call, resources/list, resources/read.
Tools: rheo_query, rheo_check, rheo_read_resource, rheo_list_resources,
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
    library: bool,
}

fn parse_options(args: &[String], allow_log: bool) -> Result<Options, String> {
    let mut options = Options {
        bind: DEFAULT_BIND.to_string(),
        root: PathBuf::from("."),
        state_dir: default_state_dir(),
        log: None,
        library: true,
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
            "--library" => {
                options.library = true;
                index += 1;
            }
            "--no-library" => {
                options.library = false;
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

fn default_state_dir() -> PathBuf {
    if let Some(value) = std::env::var_os("XDG_STATE_HOME") {
        return PathBuf::from(value).join("rheo");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local/state/rheo");
    }
    std::env::temp_dir().join("rheo")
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

fn start(args: &[String]) -> Result<ExitCode, String> {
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
        && alive(pid)
    {
        return Err(format!(
            "rheo-serve is already running at {} (pid {pid})",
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
    let mut command = if Path::new("/usr/bin/setsid").is_file() {
        let mut command = Command::new("/usr/bin/setsid");
        command.arg(&exe);
        command
    } else {
        Command::new(&exe)
    };
    let mut child = command
        .args(["serve", "run", "--bind", &options.bind, "--root"])
        .arg(&root)
        .arg("--state-dir")
        .arg(&options.state_dir)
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
    let Some(pid) = read_pid(&pid_file)? else {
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
        for _ in 0..100 {
            if !alive(pid) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let _ = fs::remove_file(&pid_file);
    println!("rheo-serve stopped pid={pid}");
    Ok(ExitCode::SUCCESS)
}

fn status(args: &[String]) -> Result<ExitCode, String> {
    let options = match parse_options(args, false) {
        Ok(options) => options,
        Err(error) if error == "help" => return Ok(ExitCode::SUCCESS),
        Err(error) => return Err(error),
    };
    let pid_file = pid_path(&options)?;
    let Some(pid) = read_pid(&pid_file)? else {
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
    let listener =
        TcpListener::bind(&options.bind).map_err(|error| format!("{}: {error}", options.bind))?;
    let addr = listener
        .local_addr()
        .map_err(|error| format!("local address: {error}"))?;
    fs::write(&pid_file, std::process::id().to_string())
        .map_err(|error| format!("{}: {error}", pid_file.display()))?;
    eprintln!("rheo-serve listening on http://{addr}");
    eprintln!("  root: {}", root.display());
    if !addr.ip().is_loopback() {
        eprintln!("warning: the service is bound to a non-loopback address");
    }
    let server = Arc::new(Server {
        root,
        state_dir: options.state_dir.clone(),
        library: options.library,
        counter: AtomicU64::new(1),
    });
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let server = Arc::clone(&server);
                std::thread::spawn(move || {
                    let _ = server.handle(stream);
                });
            }
            Err(error) => eprintln!("accept: {error}"),
        }
    }
    Ok(ExitCode::SUCCESS)
}

struct Server {
    root: PathBuf,
    state_dir: PathBuf,
    library: bool,
    counter: AtomicU64,
}

#[derive(Clone)]
struct Document {
    uri: String,
    name: String,
    text: String,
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
        let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
        let request = read_request(&mut stream)?;
        let reply = self.route(&request);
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
                    "root": self.root.display().to_string(),
                }),
            ),
            ("GET", "/v1/models") => Reply::Json(
                200,
                json!({
                    "object": "list",
                    "data": [{
                        "id": "rheo-llm",
                        "object": "model",
                        "created": 0,
                        "owned_by": "rheo",
                    }],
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
            ("POST", "/mcp") | ("POST", "/v1/mcp") => self.mcp(request),
            _ => json_error(404, "not found"),
        }
    }

    fn chat(&self, request: &Request) -> Reply {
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
        let Some(messages) = body.get("messages").and_then(Value::as_array) else {
            return json_error(400, "`messages` must be an array");
        };
        let tools = declared_tools(body.get("tools"));
        if std::env::var_os("RHEO_SERVE_DEBUG").is_some() {
            eprintln!("chat tools: {tools:?}");
        }
        let documents = match self.documents(messages) {
            Ok(documents) => documents,
            Err(error) => return json_error(400, &error),
        };
        let tool_choice = body.get("tool_choice").cloned().unwrap_or(json!("auto"));
        let intent = match self.intent(messages, &tools, &tool_choice, &documents) {
            Ok(intent) => intent,
            Err(error) => return json_error(400, &error),
        };
        let completion = match intent {
            Intent::Final(content) => Completion::text(content),
            Intent::ToolCall { name, arguments } => {
                Completion::tool_call(self.new_call_id(), name, arguments)
            }
            Intent::Direct(value) => {
                Completion::text(serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_string()))
            }
            Intent::Refuse(message) => Completion::text(message),
        };
        if stream {
            Reply::Stream(completion.sse(&model, now()))
        } else {
            Reply::Json(200, completion.json(&model, now()))
        }
    }

    fn intent(
        &self,
        messages: &[Value],
        tools: &[String],
        tool_choice: &Value,
        documents: &[Document],
    ) -> Result<Intent, String> {
        if let Some(content) = last_tool_content(messages) {
            return Ok(Intent::Final(content));
        }
        let user = last_user_content(messages).unwrap_or_default();
        let system_program = system_program(messages);
        let allow_tools = !matches!(tool_choice.as_str(), Some("none"));
        if allow_tools
            && let Some(query) = research_text(&user)
            && let Some(name) = research_tool(tools)
        {
            return Ok(Intent::ToolCall {
                name: name.to_string(),
                arguments: research_arguments(name, &query),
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
            && let Some(name) = research_tool(tools)
            && let Some(Ok(value)) = self.direct_query(&user, system_program.as_deref(), documents)
            && value.get("status").and_then(Value::as_str) == Some("unknown")
        {
            return Ok(Intent::ToolCall {
                name: name.to_string(),
                arguments: research_arguments(name, &query),
            });
        }
        if allow_tools
            && let Some((base, arguments)) = self.detect_tool(&user, system_program.as_deref())
            && let Some(name) = pick_tool(tools, base)
        {
            return Ok(Intent::ToolCall {
                name: name.to_string(),
                arguments,
            });
        }
        if forced.as_deref() == Some("required") {
            if let (Some(program), Some(query)) = (system_program.as_deref(), atom_text(&user))
                && let Some(name) = pick_tool(tools, TOOL_QUERY)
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
        if let Some(value) = self.direct_query(&user, system_program.as_deref(), documents) {
            let value = value?;
            if value.get("status").and_then(Value::as_str) == Some("unknown")
                && let Some(query) = research_request(&user)
                && let Some(name) = research_tool(tools)
            {
                return Ok(Intent::ToolCall {
                    name: name.to_string(),
                    arguments: research_arguments(name, &query),
                });
            }
            return Ok(Intent::Direct(self.with_documents(value, documents)));
        }
        if let Some(query) = research_request(&user)
            && let Some(name) = research_tool(tools)
        {
            return Ok(Intent::ToolCall {
                name: name.to_string(),
                arguments: research_arguments(name, &query),
            });
        }
        if allow_tools
            && let Some((base, arguments)) = self.detect_tool(&user, system_program.as_deref())
            && tools.iter().any(|tool| tool == base)
        {
            return Ok(Intent::ToolCall {
                name: base.to_string(),
                arguments,
            });
        }
        if allow_tools
            && looks_like_question(&user)
            && let Some(name) = research_tool(tools)
        {
            return Ok(Intent::ToolCall {
                name: name.to_string(),
                arguments: research_arguments(name, &user),
            });
        }
        Ok(Intent::Refuse(
            "rheo-llm is an exact engine, not a generative model. Send a JSON \
             {\"program\":\"...\",\"query\":\"...\"} request or enable a rheo tool."
                .to_string(),
        ))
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
        if let Some(path) = strip_prefix(text, &["read ", "show ", "cat "]) {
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
        if plugin_bash::recognizes(&crate::plugin_host::clean_action_prompt(text)) {
            return Some((TOOL_PLAN, json!({"prompt": text})));
        }
        None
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
            return Some(self.plan_bash(&prompt));
        }
        if plugin_bash::recognizes(&crate::plugin_host::clean_action_prompt(user.trim())) {
            return Some(self.plan_bash(user.trim()));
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
        if let Some(path) = strip_prefix(user.trim(), &["read ", "show ", "cat "]) {
            return Some(
                self.read_uri(&path)
                    .map(|document| json!({"uri": document.uri, "text": document.text})),
            );
        }
        if let Some(path) = strip_prefix(user.trim(), &["check ", "verify "]) {
            return Some(self.check(&path).map(|_| json!({"status": "valid"})));
        }
        if !documents.is_empty() {
            return Some(Ok(self.document_report(documents)));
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
        let program = parse_program(program).map_err(|error| error.to_string())?;
        let as_of = match as_of {
            Some(source) => program
                .span_order(source)
                .ok_or_else(|| format!("unknown span `{source}`"))?,
            None => usize::MAX,
        };
        let knowledge = evaluate(&program).map_err(|error| error.to_string())?;
        let atom = parse_atom(query).map_err(|error| error.to_string())?;
        let grounded =
            ground(&atom, &BTreeMap::new()).ok_or_else(|| "query must be ground".to_string())?;
        let (json, code) = crate::answer_json(&knowledge, &grounded, as_of, proof);
        let value = serde_json::from_str(&json.render()).map_err(|error| error.to_string())?;
        Ok((value, code))
    }

    fn plan_bash(&self, prompt: &str) -> Result<Value, String> {
        let steps = crate::plugin_host::plan_shell(prompt, &self.root)?;
        Ok(json!({
            "plan_only": true,
            "note": "execute these commands in the client; the service has not changed any files",
            "steps": steps.into_iter().map(|step| json!({
                "command": step.command,
                "basis": step.basis,
            })).collect::<Vec<_>>(),
        }))
    }

    fn documents(&self, messages: &[Value]) -> Result<Vec<Document>, String> {
        let mut documents = Vec::new();
        for message in messages {
            if let Some(content) = message.get("content") {
                self.collect_content(content, &mut documents)?;
            }
        }
        let mut seen = BTreeSet::new();
        documents.retain(|document| seen.insert(document.uri.clone()));
        Ok(documents)
    }

    fn collect_content(&self, content: &Value, out: &mut Vec<Document>) -> Result<(), String> {
        match content {
            Value::String(text) => self.collect_text(text, out),
            Value::Array(parts) => {
                for part in parts {
                    if let Some(kind) = part.get("type").and_then(Value::as_str) {
                        if kind == "text" {
                            if let Some(text) = part.get("text").and_then(Value::as_str) {
                                self.collect_text(text, out)?;
                            }
                        } else if kind == "file" || kind == "input_file" {
                            self.collect_file_part(part, out)?;
                        }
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
            let document = self.document_at_path(&path)?;
            out.push(document);
            return Ok(());
        }
        self.document_at(filename)
            .map(|document| out.push(document))
    }

    fn collect_text(&self, text: &str, out: &mut Vec<Document>) -> Result<(), String> {
        let mut candidates = Vec::new();
        for token in text.split_whitespace() {
            let token = token.trim_matches(|ch: char| {
                matches!(
                    ch,
                    ',' | ';' | ':' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>' | '"' | '\''
                )
            });
            let token = token.strip_prefix("file://").unwrap_or(token);
            if token.starts_with("http") {
                continue;
            }
            if is_document_name(token) {
                candidates.push(token.to_string());
            }
        }
        for quote in ['"', '\''] {
            let mut parts = text.split(quote);
            let _ = parts.next();
            for (index, part) in parts.enumerate() {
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
        let path = self.resolve(
            name,
            &["rhl", "rheom", "txt", "md", "pdf", "json", "tsv", "lex"],
        )?;
        self.document_at_path(&path)
    }

    fn document_at_path(&self, path: &Path) -> Result<Document, String> {
        let canonical = path
            .canonicalize()
            .map_err(|error| format!("{}: {error}", path.display()))?;
        if !canonical.starts_with(&self.root) {
            return Err("documents must stay inside the workspace root".to_string());
        }
        let relative = canonical
            .strip_prefix(&self.root)
            .unwrap_or(&canonical)
            .display()
            .to_string();
        let cache = self.state_dir.join("cache").to_string_lossy().to_string();
        let text = crate::ask::load_document(&canonical.to_string_lossy(), Some(&cache), false)?;
        Ok(Document {
            uri: resource_uri(&relative),
            name: relative,
            text,
        })
    }

    fn save_upload(&self, filename: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let dir = self.root.join("uploads");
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
        let mut path = dir.join(name);
        let mut index = 1usize;
        while path.exists() {
            let stem = Path::new(name)
                .file_stem()
                .and_then(|value| value.to_str())
                .unwrap_or("upload");
            let extension = Path::new(name)
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            let candidate = if extension.is_empty() {
                format!("{stem}-{index}")
            } else {
                format!("{stem}-{index}.{extension}")
            };
            path = dir.join(candidate);
            index += 1;
        }
        fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(path)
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

    fn library_resources(&self) -> Result<Vec<Value>, String> {
        let mut resources = Vec::new();
        for entry in lib::enumerate()? {
            match entry.kind {
                lib::EntryKind::File => {
                    if lib::entry::supported_extension(&entry.path) {
                        resources.push(library_resource(&entry.name));
                    }
                }
                lib::EntryKind::Folder => {
                    for doc in entry.docs {
                        if lib::entry::supported_extension(&doc.path) {
                            resources.push(library_resource(&doc.relpath));
                        }
                    }
                }
            }
            if resources.len() >= MAX_RESOURCES {
                break;
            }
        }
        resources.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        Ok(resources)
    }

    fn library_document(&self, relpath: &str) -> Result<Document, String> {
        if !self.library {
            return Err("global library access is disabled".to_string());
        }
        for entry in lib::enumerate()? {
            if entry.kind == lib::EntryKind::File && entry.name == relpath {
                return self.library_document_at(&entry.path, relpath);
            }
            for doc in &entry.docs {
                if doc.relpath == relpath {
                    let path = if doc.is_text {
                        &doc.text_path
                    } else {
                        &doc.path
                    };
                    return self.library_document_at(path, relpath);
                }
            }
        }
        Err(format!("library resource not found: {relpath}"))
    }

    fn library_document_at(&self, path: &Path, relpath: &str) -> Result<Document, String> {
        let cache = self.state_dir.join("cache").to_string_lossy().to_string();
        let text = crate::ask::load_document(&path.to_string_lossy(), Some(&cache), false)?;
        Ok(Document {
            uri: library_uri(relpath),
            name: format!("library/{relpath}"),
            text,
        })
    }

    fn read_uri(&self, uri: &str) -> Result<Document, String> {
        if let Some(relative) = uri.strip_prefix(LIBRARY_URI) {
            let relative = decode_uri(relative).ok_or_else(|| "invalid library uri".to_string())?;
            return self.library_document(&relative);
        }
        let relative = uri_path(uri).unwrap_or_else(|| uri.to_string());
        self.document_at(&relative)
    }

    fn read_program(&self, path: &str) -> Result<String, String> {
        let path = self.resolve(path, &["rhl"])?;
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn check(&self, path: &str) -> Result<(), String> {
        let path = self.resolve(path, &["rheom"])?;
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        rheo_reason::rheom::read_rheom(&text).map_err(|error| error.to_string())?;
        Ok(())
    }

    fn resolve(&self, path: &str, extensions: &[&str]) -> Result<PathBuf, String> {
        let relative = Path::new(path);
        if relative.is_absolute() {
            return Err("absolute paths are not allowed".to_string());
        }
        for component in relative.components() {
            match component {
                Component::Normal(_) | Component::CurDir => {}
                _ => return Err("paths must stay inside the workspace root".to_string()),
            }
        }
        let candidate = self.root.join(relative);
        let canonical = candidate
            .canonicalize()
            .map_err(|error| format!("{}: {error}", candidate.display()))?;
        if !canonical.starts_with(&self.root) {
            return Err("paths must stay inside the workspace root".to_string());
        }
        allowed_extension(&canonical, extensions)?;
        Ok(canonical)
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
                "instructions": "Exact Datalog reasoner. Call rheo_query with a program and query; use resources/read for workspace files.",
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tool_definitions()})),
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

    fn call_tool(&self, params: &Value) -> Result<Value, (i32, String)> {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return Err((-32602, "missing tool name".to_string()));
        };
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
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
            TOOL_PLAN => {
                let prompt = args
                    .get("prompt")
                    .and_then(Value::as_str)
                    .ok_or_else(|| (-32602, "prompt is required".to_string()))?;
                self.plan_bash(prompt).map_err(|error| (-32603, error))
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
            _ => return Err((-32602, format!("unknown tool `{name}`"))),
        };
        match result {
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
        let mut paths = Vec::new();
        collect_resources(&self.root, &self.root, &mut paths).map_err(|error| (-32603, error))?;
        paths.sort();
        let mut resources: Vec<Value> = paths
            .into_iter()
            .map(|relative| {
                json!({
                    "uri": resource_uri(&relative),
                    "name": relative,
                    "mimeType": mime_type(Path::new(&relative)),
                })
            })
            .collect();
        if self.library {
            resources.extend(self.library_resources().map_err(|error| (-32603, error))?);
        }
        Ok(json!({"resources": resources}))
    }

    fn read_resource(&self, params: &Value) -> Result<Value, (i32, String)> {
        let uri = params
            .get("uri")
            .and_then(Value::as_str)
            .ok_or_else(|| (-32602, "uri is required".to_string()))?;
        let document = self.read_uri(uri).map_err(|error| (-32603, error))?;
        let mime = if uri.starts_with(LIBRARY_URI) {
            "text/plain"
        } else {
            mime_type(Path::new(&document.name))
        };
        Ok(json!({
            "contents": [{
                "uri": document.uri,
                "mimeType": mime,
                "text": document.text,
            }]
        }))
    }

    fn new_call_id(&self) -> String {
        let n = self.counter.fetch_add(1, Ordering::Relaxed);
        format!("call_{}_{}", now(), n)
    }
}

enum Intent {
    Final(String),
    ToolCall { name: String, arguments: Value },
    Direct(Value),
    Refuse(String),
}

struct Completion {
    content: Option<String>,
    tool_calls: Vec<Value>,
    finish_reason: &'static str,
}

impl Completion {
    fn text(content: String) -> Self {
        Self {
            content: Some(content),
            tool_calls: Vec::new(),
            finish_reason: "stop",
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

    fn sse(&self, model: &str, created: u64) -> Vec<String> {
        let id = format!("chatcmpl-{created}");
        let mut chunks = Vec::new();
        let delta = if self.tool_calls.is_empty() {
            json!({"role":"assistant","content":self.content})
        } else {
            json!({"role":"assistant","content":null,"tool_calls":self.tool_calls})
        };
        chunks.push(
            json!({
                "id": id,
                "object": "chat.completion.chunk",
                "created": created,
                "model": model,
                "choices": [{"index":0,"delta":delta,"finish_reason":null}],
            })
            .to_string(),
        );
        chunks.push(
            json!({
                "id": id,
                "object": "chat.completion.chunk",
                "created": created,
                "model": model,
                "choices": [{"index":0,"delta":{},"finish_reason":self.finish_reason}],
            })
            .to_string(),
        );
        chunks
    }
}

fn declared_tools(tools: Option<&Value>) -> Vec<String> {
    tools
        .and_then(Value::as_array)
        .map(|tools| {
            tools
                .iter()
                .filter_map(|tool| {
                    tool.get("function")
                        .and_then(|function| function.get("name"))
                        .and_then(Value::as_str)
                })
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn pick_tool<'a>(tools: &'a [String], base: &str) -> Option<&'a str> {
    tools
        .iter()
        .map(String::as_str)
        .find(|name| *name == base || name.ends_with(&format!("_{base}")))
}

fn tool_base(name: &str) -> &'static str {
    if name.ends_with(TOOL_QUERY) {
        TOOL_QUERY
    } else if name.ends_with(TOOL_CHECK) {
        TOOL_CHECK
    } else if name.ends_with(TOOL_READ) {
        TOOL_READ
    } else if name.ends_with(TOOL_LIST) {
        TOOL_LIST
    } else if name.ends_with(TOOL_PLAN) {
        TOOL_PLAN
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
            "name": TOOL_READ,
            "description": "Read a workspace resource by rheo:/// URI or relative path.",
            "inputSchema": {
                "type": "object",
                "properties": {"uri": {"type":"string"}, "path": {"type":"string"}}
            }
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
            "name": TOOL_LIST,
            "description": "List workspace resources exposed as rheo:/// URIs.",
            "inputSchema": {"type": "object", "properties": {}}
        }
    ])
}

fn last_user_content(messages: &[Value]) -> Option<String> {
    messages
        .iter()
        .rev()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("user"))
        .and_then(content_text)
}

fn last_tool_content(messages: &[Value]) -> Option<String> {
    messages
        .iter()
        .rev()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("tool"))
        .and_then(content_text)
}

fn system_program(messages: &[Value]) -> Option<String> {
    messages
        .iter()
        .find(|message| message.get("role").and_then(Value::as_str) == Some("system"))
        .and_then(content_text)
        .filter(|text| text.contains("pred ") || text.contains("fact ") || text.contains("rule "))
}

fn content_text(message: &Value) -> Option<String> {
    let content = message.get("content")?;
    if let Some(text) = content.as_str() {
        return Some(text.to_string());
    }
    content.as_array().map(|parts| {
        parts
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n")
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

fn collect_resources(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    if out.len() >= MAX_RESOURCES {
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if out.len() >= MAX_RESOURCES {
            break;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || matches!(name.as_str(), "target" | "node_modules" | "vendor") {
            continue;
        }
        let path = entry.path();
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if file_type.is_dir() {
            collect_resources(root, &path, out)?;
        } else if file_type.is_file()
            && allowed_extension(
                &path,
                &["rhl", "rheom", "txt", "md", "pdf", "json", "tsv", "lex"],
            )
            .is_ok()
            && let Ok(relative) = path.strip_prefix(root)
        {
            out.push(relative.display().to_string());
        }
    }
    Ok(())
}

fn allowed_extension(path: &Path, extensions: &[&str]) -> Result<(), String> {
    let extension = path.extension().and_then(|value| value.to_str());
    if extension.is_some_and(|extension| extensions.contains(&extension)) {
        Ok(())
    } else {
        Err(format!("not an allowed resource: {}", path.display()))
    }
}

fn mime_type(path: &Path) -> &'static str {
    match path.extension().and_then(|value| value.to_str()) {
        Some("json") => "application/json",
        Some("pdf") => "application/pdf",
        Some("rhl" | "rheom" | "txt" | "md" | "tsv" | "lex") | None => "text/plain",
        _ => "application/octet-stream",
    }
}

fn library_resource(relative: &str) -> Value {
    json!({
        "uri": library_uri(relative),
        "name": format!("library/{relative}"),
        "mimeType": "text/plain",
    })
}

fn library_uri(relative: &str) -> String {
    format!("{LIBRARY_URI}{}", encode_uri(relative))
}

fn decode_uri(value: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut chars = value.bytes();
    while let Some(byte) = chars.next() {
        if byte == b'%' {
            let hi = chars.next()?;
            let lo = chars.next()?;
            let value = u8::from_str_radix(&format!("{}{}", hi as char, lo as char), 16).ok()?;
            bytes.push(value);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

fn resource_uri(relative: &str) -> String {
    format!("rheo:///{}", encode_uri(relative))
}

fn encode_uri(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn uri_path(uri: &str) -> Option<String> {
    let rest = uri
        .strip_prefix("rheo:///")
        .or_else(|| uri.strip_prefix("rheo://"))?;
    decode_uri(rest)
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

fn research_tool(tools: &[String]) -> Option<&str> {
    tools
        .iter()
        .find(|name| {
            name.contains("perplexity") && (name.ends_with("search") || name.ends_with("ask"))
        })
        .or_else(|| tools.iter().find(|name| name.contains("perplexity")))
        .map(String::as_str)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_uris_round_trip() {
        let uri = resource_uri("a b/c.rhl");
        assert_eq!(uri, "rheo:///a%20b/c.rhl");
        assert_eq!(uri_path(&uri).as_deref(), Some("a b/c.rhl"));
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
            vec![TOOL_QUERY, TOOL_CHECK, TOOL_READ, TOOL_PLAN, TOOL_LIST]
        );
    }

    #[test]
    fn tool_names_may_be_prefixed() {
        assert_eq!(tool_base("rheo_rheo_query"), TOOL_QUERY);
        assert_eq!(tool_base("other_rheo_check"), TOOL_CHECK);
    }
}
