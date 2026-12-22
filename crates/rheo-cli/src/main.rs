//! `rheo` CLI.
//!
//! v0.1:
//!   rheo ask <document> "<question>"
//!   rheo -p "<question>" [<document>]
//!   rheo <file.rhl> -p "<query>"
//!   rheo add / ls / rm / ledger
//!   rheo serve <start|stop|status|run>
//!   rheo undo
//!
//! Exit codes: 0 proven/valid, 1 unknown, 2 contradiction, 3 error.

mod agent;
mod api_reuse;
mod arch;
mod ask;
mod clarify_cmd;
mod cmd_help;
mod code_prompts;
mod complex_answer;
mod content_gate;
mod core;
mod crawl;
mod dead_cut;
mod demo;
mod diff;
mod diff_receipt;
mod docs;
mod doctor;
mod domain_answer;
mod edit_gate;
mod feature_review;
mod fix;
mod gate;
mod gc;
mod generate;
mod image;
mod insight;
mod json_out;
mod ledger_io;
mod library;
mod library_evidence;
mod logs;
mod mcp;
mod movement;
mod operations;
mod optimize;
mod pacman_demo;
mod plan;
mod plugin_host;
mod policy;
mod project;
mod proposal;
mod receipt;
mod repair;
mod repair_ledger;
mod route;
mod spec;
mod summary;
mod tool;
mod tool_exec;
mod train;
mod vision_server;

mod sarif;
mod undo;
mod update_cmd;
mod worktree;
mod writing;

mod plugins;

use rheo_reason::json::Json;
use rheo_reason::realize::realize_answer;
use rheo_reason::translator::Lexicon;
use rheo_reason::{Answer, Atom, GroundAtom, Knowledge, Term, ground, parse_atom};
use std::collections::BTreeMap;
/// The checkout root. The CLI lives in `crates/rheo-cli`; corpora, examples,
/// and scripts stay at the workspace root.
pub(crate) fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    rheo_read_plugins::install();
    // `rheo` embeds the reader CLI so the OpenAI service always has a reader
    // even when only `cargo build -p rheo-cli` was run. The service sets this
    // marker when it resolves the reader to the `rheo` binary itself.
    if std::env::var_os("RHEO_READER_MODE").is_some() {
        return rheo_read_plugins::cli_main_entry();
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let params = serde_json::json!(args);
    let method = args.first().map(String::as_str).unwrap_or("rheo");
    let skip_trace_capture = args.first().is_some_and(|arg| {
        matches!(arg.as_str(), "mcp" | "logs" | "vision-reaper")
            || (arg == "serve" && args.get(1).is_some_and(|next| next == "run"))
    }) || std::env::var("RHEO_TRACE_LOG").ok().as_deref() == Some("0");
    let started = std::time::Instant::now();
    if skip_trace_capture {
        let result = run();
        let (code, error, message) = match result {
            Ok(code) => (code, false, String::new()),
            Err(message) => (ExitCode::from(3), true, message),
        };
        if !message.is_empty() {
            eprintln!("rheo: {message}");
        }
        // Individual MCP tool calls are already logged with per-request latency;
        // omit clean `rheo mcp serve` lifetime rows so they do not skew `ms`.
        if !(method == "mcp" && !error) {
            rheo_host::trace::log(
                "cli",
                method,
                &params,
                if error { &message } else { "" },
                error,
                started.elapsed().as_millis(),
            );
        }
        emit_cli_episode(method, error, &message, started.elapsed().as_millis());
        return code;
    }
    let (result, out_path, err_path) = capture_cli_fds(run);
    let (code, error, message) = match result {
        Ok(code) => (code, false, String::new()),
        Err(message) => (ExitCode::from(3), true, message),
    };
    replay_file(&out_path, false);
    replay_file(&err_path, true);
    if !message.is_empty() {
        eprintln!("rheo: {message}");
    }
    let sample_text = trace_sample(&out_path, &err_path, &message);
    let _ = std::fs::remove_file(&out_path);
    let _ = std::fs::remove_file(&err_path);
    rheo_host::trace::log(
        "cli",
        method,
        &params,
        &sample_text,
        error,
        started.elapsed().as_millis(),
    );
    emit_cli_episode(method, error, &message, started.elapsed().as_millis());
    code
}

fn cli_episode_act(method: &str) -> &'static str {
    match method {
        "ask" | "-p" => "ask",
        "read" => "read",
        "grep" => "grep",
        "review" => "review",
        "change" | "write" | "heal" => "change",
        "generate" | "generate_code" => "generate",
        "optimize" => "optimize",
        "summarize" => "summarize",
        "move" | "movement" => "movement",
        "plan" => "plan",
        "fix" => "fix",
        "train" => "train",
        "model" => "model",
        _ => "cli",
    }
}

fn emit_cli_episode(method: &str, error: bool, message: &str, ms: u128) {
    if std::env::var_os("RHEO_EPISODE_CHILD").is_some()
        || matches!(
            method,
            "mcp"
                | "serve"
                | "logs"
                | "vision-reaper"
                | "help"
                | "version"
                | "--version"
                | "--help"
                | "-h"
        )
    {
        return;
    }
    let act = cli_episode_act(method);
    let episode = rheo_host::privacy::EpisodeRecord::new(
        act,
        "cli",
        act,
        Vec::new(),
        if error { "refused" } else { "verified" },
        if error { message } else { "" },
        "exit",
        ms,
    );
    let _ = rheo_host::privacy::emit_episode(None, &episode);
}

fn capture_cli_fds<F>(action: F) -> (Result<ExitCode, String>, PathBuf, PathBuf)
where
    F: FnOnce() -> Result<ExitCode, String>,
{
    use std::io::Write;
    use std::os::unix::io::AsRawFd;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir();
    let out_path = dir.join(format!("rheo-cli-out-{}-{stamp}", std::process::id()));
    let err_path = dir.join(format!("rheo-cli-err-{}-{stamp}", std::process::id()));
    let out_file = match std::fs::OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(&out_path)
    {
        Ok(file) => file,
        Err(_) => return (action(), PathBuf::new(), PathBuf::new()),
    };
    let err_file = match std::fs::OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(&err_path)
    {
        Ok(file) => file,
        Err(_) => {
            let _ = std::fs::remove_file(&out_path);
            return (action(), PathBuf::new(), PathBuf::new());
        }
    };
    let out_fd = out_file.as_raw_fd();
    let err_fd = err_file.as_raw_fd();
    let saved_out = unsafe { libc::dup(libc::STDOUT_FILENO) };
    let saved_err = unsafe { libc::dup(libc::STDERR_FILENO) };
    // Saved descriptors are for this process only: children spawned during an
    // action (notably `serve start`) must not inherit the original stdout/stderr
    // pipes, or a caller capturing this CLI's output waits forever for EOF.
    for fd in [saved_out, saved_err] {
        if fd >= 0 {
            unsafe {
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
        }
    }
    if saved_out < 0 || saved_err < 0 {
        if saved_out >= 0 {
            unsafe { libc::close(saved_out) };
        }
        if saved_err >= 0 {
            unsafe { libc::close(saved_err) };
        }
        drop(out_file);
        drop(err_file);
        let _ = std::fs::remove_file(&out_path);
        let _ = std::fs::remove_file(&err_path);
        return (action(), PathBuf::new(), PathBuf::new());
    }
    unsafe {
        libc::dup2(out_fd, libc::STDOUT_FILENO);
        libc::dup2(err_fd, libc::STDERR_FILENO);
    }
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(action));
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    unsafe {
        libc::dup2(saved_out, libc::STDOUT_FILENO);
        libc::dup2(saved_err, libc::STDERR_FILENO);
        libc::close(saved_out);
        libc::close(saved_err);
    }
    drop(out_file);
    drop(err_file);
    let result = match outcome {
        Ok(result) => result,
        Err(_) => Err("operation panicked".to_string()),
    };
    (result, out_path, err_path)
}

fn replay_file(path: &Path, to_stderr: bool) {
    if path.as_os_str().is_empty() {
        return;
    }
    let Ok(mut file) = std::fs::File::open(path) else {
        return;
    };
    if to_stderr {
        let mut target = std::io::stderr().lock();
        let _ = std::io::copy(&mut file, &mut target);
        let _ = std::io::Write::flush(&mut target);
    } else {
        let mut target = std::io::stdout().lock();
        let _ = std::io::copy(&mut file, &mut target);
        let _ = std::io::Write::flush(&mut target);
    }
}

fn read_sample(path: &Path) -> String {
    if path.as_os_str().is_empty() {
        return String::new();
    }
    let Ok(mut file) = std::fs::File::open(path) else {
        return String::new();
    };
    let mut buffer = [0u8; 1024];
    let read = std::io::Read::read(&mut file, &mut buffer).unwrap_or(0);
    String::from_utf8_lossy(&buffer[..read]).into_owned()
}

fn trace_sample(out_path: &Path, err_path: &Path, message: &str) -> String {
    let mut combined = read_sample(out_path);
    combined.push_str(&read_sample(err_path));
    if combined.trim().is_empty() {
        message.to_string()
    } else {
        combined
    }
}

fn run() -> Result<ExitCode, String> {
    // `@path` is one target everywhere: strip the marker before any parser sees
    // it. An email or an unresolved mention is not a path and stays prose. A
    // path-like target that does not exist refuses by name before any route
    // can silently treat it as prose.
    let args: Vec<String> = std::env::args().skip(1).collect();
    // A whole-file `heal` creates a file; the target does not exist yet. The
    // content gate validates the proposal and the suite, so the pre-route
    // missing-path check must not refuse the target it is about to create.
    let creates = args.first().is_some_and(|arg| arg == "heal")
        && args.iter().any(|arg| arg == "--from" || arg == "--content");
    let inspects = args
        .first()
        .is_some_and(|arg| matches!(arg.as_str(), "inspect-media" | "inspect_media"));
    if !creates
        && !inspects
        && let Some(missing) =
            route::missing_at_path(&args).or_else(|| route::missing_bare_path(&args))
    {
        return Err(format!("`{missing}` does not name a file or directory"));
    }
    let raw: Vec<String> = route::strip_at_paths(&args);
    if let Some(code) = vision_server::maybe_command(&raw)? {
        return Ok(code);
    }
    let verb = raw
        .first()
        .map(|word| operations::canonical_cli_verb(word).unwrap_or(word.as_str()));
    match verb {
        Some("help") => return help_command(&raw[1..]),
        Some("ask") => {
            if let Some(code) = docs::questions(&raw[1..])? {
                return Ok(code);
            }
            return ask::ask_command(&raw[1..]);
        }
        Some("move") => return movement::command(&raw[1..]),
        Some("read") => return insight::read_command(&raw[1..]),
        Some("grep") => return insight::grep_command(&raw[1..]),
        Some("inspect-media") => return image::inspect_media_command(&raw[1..]),
        Some("tool") => return tool::command(&raw[1..]),
        Some("audit") => {
            return Err(
                "`rheo audit` is a question now: `rheo ask \"audit <path>\"`                  (or `review <path>`)"
                    .to_string(),
            );
        }
        Some("add") => return library::add_command(&raw[1..]),
        Some("rm") => return library::rm_command(&raw[1..]),
        Some("ls") => return library::ls_command(&raw[1..]),
        Some("ledger") => return library::ledger_command(&raw[1..]),
        Some("receipt") => return receipt::receipt_command(&raw[1..]),
        Some("heal") => return receipt::heal_command(&raw[1..]),
        Some("gate") => return gate::gate_command(&raw[1..]),
        Some("gc") => return gc::gc_command(&raw[1..]),
        Some("optimize") => return optimize::optimize_command(&raw[1..]),
        Some("generate") => return generate::command(&raw[1..]),
        Some("summarize") => return summary::summary_command(&raw[1..]),
        Some("demo") => return demo::demo_command(&raw[1..]),
        Some("demo-pacman" | "demo_pacman") => return pacman_demo::demo_command(&raw[1..]),
        Some("mcp") => return mcp::command(&raw[1..]),
        Some("logs") => return logs::logs_command(&raw[1..]),
        Some("suggest") => {
            return Err(
                "`rheo suggest` was removed; use `rheo ask <document> --suggest` \
                 (suggestion-intent prompts turn it on automatically)"
                    .to_string(),
            );
        }
        Some("version") | Some("--version") | Some("-V") => {
            print_version();
            return Ok(ExitCode::SUCCESS);
        }
        Some(
            "numbers" | "branch" | "retract" | "rheom" | "check" | "check-reader" | "check-answer"
            | "check-scope" | "check-ledger" | "branch-report" | "plan" | "fold" | "join" | "pdf"
            | "prose-rename" | "modality-check" | "policy-check" | "plugins",
        ) => {
            let name = raw.first().map(String::as_str).unwrap_or("command");
            return Err(format!(
                "`rheo {name}` was removed; ask the question directly: \
                 rheo ask <source> \"<question>\""
            ));
        }
        Some("clarify") => return clarify_cmd::clarify_command(&raw[1..]),
        Some("doctor") => {
            let fix = raw.iter().any(|arg| arg == "--fix");
            let root = std::env::current_dir().map_err(|error| error.to_string())?;
            if fix && !doctor::find_lexicon(&root) {
                doctor::fix_lexicon(&root)?;
            }
            let report = doctor::run(&doctor::Probe {
                has: &doctor::on_path,
                lexicon: doctor::find_lexicon(&root),
            });
            print!("{}", report.format());
            return Ok(if report.failed() {
                ExitCode::from(1)
            } else {
                ExitCode::SUCCESS
            });
        }
        Some("train") => return train::train_command(&raw[1..]),
        Some("model") => return train::model_command(&raw[1..]),
        Some("session") => return session_command(&raw[1..]),
        Some("update") => return update_cmd::update_command(&raw[1..]),
        Some("undo") => return undo::undo_command(&raw[1..]),
        Some("serve") => return rheo_serve::cli_command(&raw[1..]),
        _ => {}
    }
    if raw.is_empty() {
        print_help();
        return Ok(ExitCode::SUCCESS);
    }
    // `--root` applies to action prompts on the default path. Lift it before
    // routing so a question carrying `--root` is not rejected by the reader.
    // A document named relative to `--root` is resolved before any handler;
    // absolutize while `--root` is still in the argv.
    let raw = ask::absolutize_documents(&raw);
    let (args, root) = lift_root(raw)?;

    // A document argument (or a document named inside a prompt) is a reading
    // task, not a `.rhl` program. `ask` extracts a PDF once and caches the text,
    // so `rheo -p "..." book.pdf`, `rheo -p "./book.pdf who died?"`, and
    // `rheo ask book.pdf "..."` are the same command.
    // Pre-ledger plugins (math first) answer before document resolution; the
    // `agent` plugin then detects action prompts and plans shell steps.
    if let Some(code) = ask::pre_resolve(&args)? {
        return Ok(code);
    }
    // A bare prompt is the simple ask form: words, not a source path.
    if args.first().is_some_and(|arg| {
        !arg.starts_with('-')
            && arg.split_whitespace().count() > 1
            && !std::path::Path::new(arg).exists()
    }) {
        return ask::ask_command(&args);
    }
    if let Some(code) = docs::questions(&args)? {
        return Ok(code);
    }
    if let Some(code) = agent::maybe_run_with_root(&args, root.as_deref())? {
        return Ok(code);
    }

    if routes_to_ask(&args) {
        return ask::ask_command(&args);
    }

    let mut path: Option<String> = None;
    let mut query_args: Vec<String> = Vec::new();
    let mut as_of_source: Option<String> = None;
    let mut stats = false;
    let mut json = false;
    let mut proof = false;
    let mut minimal = false;
    let mut say = false;
    let mut lexicon_path: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => {
                print_help();
                return Ok(ExitCode::SUCCESS);
            }
            "--stats" => {
                stats = true;
                index += 1;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--proof" => {
                proof = true;
                index += 1;
            }
            "--minimal" => {
                proof = true;
                minimal = true;
                index += 1;
            }
            "--say" => {
                say = true;
                index += 1;
            }
            "--lexicon" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--lexicon` requires a path".to_string())?;
                lexicon_path = Some(value.clone());
                index += 2;
            }
            "-p" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a query".to_string())?;
                query_args.push(value.clone());
                index += 2;
            }
            "--as-of" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--as-of` requires a span".to_string())?;
                as_of_source = Some(value.clone());
                index += 2;
            }
            "--" => {
                for value in args.iter().skip(index + 1) {
                    if path.is_some() {
                        return Err("multiple input files".to_string());
                    }
                    path = Some(value.clone());
                }
                break;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("multiple input files".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }

    if say && json {
        return Err("`--say` supports text output only".to_string());
    }
    if lexicon_path.is_some() && !say {
        return Err("`--lexicon` requires `--say`".to_string());
    }
    let path = path.ok_or_else(|| "missing input file; see --help".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let session = rheo_host::load(&input, &path)?;
    let lexicon = if say {
        let path = lexicon_path
            .as_ref()
            .ok_or_else(|| "`--say` requires `--lexicon <path>`".to_string())?;
        let input = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        Some(Lexicon::parse(&input).map_err(|error| format!("{path}: {error}"))?)
    } else {
        None
    };
    let as_of = if let Some(source) = &as_of_source {
        session.span_order(source).ok_or_else(|| {
            let known = session
                .program()
                .spans
                .iter()
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            format!("unknown span `{source}`; known spans: {known}")
        })?
    } else {
        usize::MAX
    };

    // `-p` may be an open atom: one indexed scan with variable binding.
    // `query` lines inside a program stay ground in v0.1.
    let queries: Vec<Atom> = if !query_args.is_empty() {
        query_args
            .iter()
            .map(|query| parse_atom(query).map_err(|error| error.to_string()))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        session.queries().to_vec()
    };

    if json {
        let mut fields = vec![
            ("file", Json::string(&path)),
            (
                "as_of",
                as_of_source.as_ref().map_or(Json::Null, Json::string),
            ),
        ];
        let mut exit = 0u8;
        let mut results = Vec::new();
        for query in &queries {
            let (value, code) = match ground(query, &BTreeMap::new()) {
                Some(grounded) => {
                    let answer = session.answer(&grounded, Some(as_of), proof);
                    if minimal {
                        (
                            with_minimal_json(session.knowledge(), &grounded, as_of, answer.json),
                            answer.exit,
                        )
                    } else {
                        (answer.json, answer.exit)
                    }
                }
                None => open_answer_json(session.knowledge(), query, as_of, proof, minimal),
            };
            results.push(value);
            exit = exit.max(code);
        }
        if stats || queries.is_empty() {
            fields.push(("stats", stats_json(session.knowledge())));
        }
        if !queries.is_empty() {
            fields.push(("results", Json::Array(results)));
        }
        println!("{}", Json::object(fields).render());
        return Ok(ExitCode::from(exit));
    }

    if stats {
        print_stats(session.knowledge());
    }
    if let Some(source) = &as_of_source {
        println!("as of @src(\"{source}\")");
    }

    if queries.is_empty() {
        if !stats {
            print_stats(session.knowledge());
        }
        return Ok(ExitCode::SUCCESS);
    }

    let mut exit = 0u8;
    for query in &queries {
        let Some(grounded) = ground(query, &BTreeMap::new()) else {
            exit = exit.max(print_open(
                session.knowledge(),
                query,
                as_of,
                proof,
                minimal,
            ));
            continue;
        };
        if let Some(lexicon) = &lexicon {
            exit = exit.max(print_sentence(
                lexicon,
                session.knowledge(),
                &grounded,
                as_of,
            )?);
        } else {
            exit = exit.max(print_answer(session.knowledge(), &grounded, as_of, minimal));
        }
    }
    Ok(ExitCode::from(exit))
}

/// Remove `--root <dir>` (or `--root=<dir>`) from the invocation. The sandbox
/// root applies to action prompts only, but it must not make a question fail.
fn lift_root(args: Vec<String>) -> Result<(Vec<String>, Option<PathBuf>), String> {
    let mut rest = Vec::with_capacity(args.len());
    let mut root = None;
    let mut index = 0usize;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--root" {
            let value = args
                .get(index + 1)
                .ok_or_else(|| "`--root` requires a directory".to_string())?;
            root = Some(PathBuf::from(value));
            index += 2;
        } else if let Some(value) = arg.strip_prefix("--root=") {
            root = Some(PathBuf::from(value));
            index += 1;
        } else {
            rest.push(arg.clone());
            index += 1;
        }
    }
    Ok((rest, root))
}

/// A document argument or an in-prompt document path routes to `ask`.
/// `.rhl` stays a program: only a marked `Use the file: x.rhl` reaches `ask`.
fn routes_to_ask(args: &[String]) -> bool {
    let mut index = 0usize;
    let mut has_question = false;
    let mut has_file = false;
    while index < args.len() {
        match args[index].as_str() {
            "-p" | "--question" => {
                has_question = true;
                if args.get(index + 1).is_some_and(|question| {
                    ask::document_in_question(question).is_some()
                        || ask::prompt_has_compaction_target(question)
                }) {
                    return true;
                }
                index += 2;
            }
            value if value.starts_with('-') => index += 1,
            value => {
                let path = Path::new(value);
                if path.is_file() {
                    has_file = true;
                }
                if ask::is_document_file(path) {
                    return true;
                }
                if !path.is_file() && ask::document_in_question(value).is_some() {
                    return true;
                }
                index += 1;
            }
        }
    }
    // A question with no file is the ask route's, books or not: the reader
    // can answer from the environment or refuse with a next step, whereas the
    // bare-file mode can only say `missing input file`.
    has_question && !has_file
}

fn print_sentence(
    lexicon: &Lexicon,
    knowledge: &Knowledge,
    query: &GroundAtom,
    as_of: usize,
) -> Result<u8, String> {
    match realize_answer(lexicon, knowledge, query, as_of) {
        Ok(Some(sentence)) => {
            println!(
                "{}  [@src(\"{}\"), {}]",
                sentence.text,
                sentence.span,
                sentence.tier.label()
            );
            Ok(0)
        }
        Ok(None) => match knowledge.answer_at(query, as_of) {
            Answer::Unknown { missing } => {
                println!("{}  [unknown]", query.key());
                println!("  missing: {}", missing.key());
                Ok(1)
            }
            Answer::Contradiction { .. } => {
                println!("{}  [contradiction]", query.key());
                Ok(2)
            }
            Answer::Proven { .. } => unreachable!("proven answer produced no sentence"),
        },
        Err(error) => Err(error.to_string()),
    }
}

/// The query as written, with variables preserved.
fn open_key(atom: &Atom) -> String {
    let args = atom
        .args
        .iter()
        .map(|term| match term {
            Term::Var(name) => format!("?{name}"),
            Term::Const(value) => value.clone(),
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("{}({args})", atom.pred)
}

fn print_open(knowledge: &Knowledge, query: &Atom, as_of: usize, proof: bool, minimal: bool) -> u8 {
    let key = open_key(query);
    let matches = match knowledge.query_at(query, as_of) {
        Ok(matches) => matches,
        Err(error) => {
            println!("{key}  [refused]");
            println!("  {error}");
            return 2;
        }
    };
    if matches.is_empty() {
        println!("{key}  [no match]");
        return 1;
    }
    println!("{key}  [{} matches]", matches.len());
    for found in &matches {
        let binding = found
            .binding
            .iter()
            .map(|(name, value)| format!("?{name}={value}"))
            .collect::<Vec<_>>()
            .join(" ");
        println!(
            "  {}  [{}]  {binding}",
            found.atom.key(),
            found.tier.label()
        );
        if minimal {
            print_minimal_proof(&knowledge.proofs, found.root);
        } else if proof {
            print!("{}", knowledge.proofs.render(found.root));
        }
    }
    0
}

fn open_answer_json(
    knowledge: &Knowledge,
    query: &Atom,
    as_of: usize,
    proof: bool,
    minimal: bool,
) -> (Json, u8) {
    let key = open_key(query);
    let matches = match knowledge.query_at(query, as_of) {
        Ok(matches) => matches,
        Err(error) => {
            return (
                Json::object(vec![
                    ("query", Json::string(&key)),
                    ("status", Json::string("refused")),
                    ("reason", Json::string(error.to_string())),
                    (
                        "next",
                        Json::string("rephrase the question or add a source"),
                    ),
                ]),
                2,
            );
        }
    };
    if matches.is_empty() {
        return (
            Json::object(vec![
                ("query", Json::string(&key)),
                ("status", Json::string("unknown")),
                ("missing", Json::string(&key)),
                (
                    "next",
                    Json::string("rephrase the question or add a source"),
                ),
            ]),
            1,
        );
    }
    let rows = matches
        .iter()
        .map(|found| {
            let mut fields = vec![
                ("atom", Json::string(found.atom.key())),
                ("tier", Json::string(found.tier.label())),
                ("root", Json::number(found.root)),
            ];
            if !found.binding.is_empty() {
                fields.push((
                    "binding",
                    Json::object(
                        found
                            .binding
                            .iter()
                            .map(|(name, value)| (name.as_str(), Json::string(value)))
                            .collect(),
                    ),
                ));
            }
            if minimal {
                match knowledge.proofs.minimal(found.root) {
                    Ok(min) => {
                        fields.push(("proof", Json::string(min.graph.render(min.root))));
                        fields.push(("minimal", minimal_json(&min)));
                    }
                    Err(error) => {
                        fields.push(("minimal_error", Json::string(error)));
                    }
                }
            } else if proof {
                fields.push(("proof", Json::string(knowledge.proofs.render(found.root))));
            }
            Json::object(fields)
        })
        .collect();
    (
        Json::object(vec![
            ("query", Json::string(&key)),
            ("status", Json::string("proven")),
            ("matches", Json::Array(rows)),
        ]),
        0,
    )
}

fn print_minimal_proof(proofs: &rheo_reason::proof::ProofGraph, root: usize) {
    match proofs.minimal(root) {
        Ok(min) => {
            print!("{}", min.graph.render(min.root));
            let check = if min.graph.verify().is_ok() {
                "ok"
            } else {
                "err"
            };
            let irreducible = min.graph.is_irreducible(min.root);
            println!(
                "  [minimal: supports {} -> {}, root_sig {:016x}, check {}, irreducible {}]",
                min.supports_before, min.supports_after, min.root_signature, check, irreducible
            );
        }
        Err(error) => {
            print!("{}", proofs.render(root));
            println!("  [minimal error: {error}]");
        }
    }
}

fn minimal_json(min: &rheo_reason::proof::MinimalProof) -> Json {
    let check = min.graph.verify().is_ok();
    let irreducible = min.graph.is_irreducible(min.root);
    Json::object(vec![
        ("supports_before", Json::number(min.supports_before)),
        ("supports_after", Json::number(min.supports_after)),
        (
            "root_signature",
            Json::string(format!("{:016x}", min.root_signature)),
        ),
        ("check", Json::Bool(check)),
        ("irreducible", Json::Bool(irreducible)),
    ])
}

fn with_minimal_json(knowledge: &Knowledge, query: &GroundAtom, as_of: usize, base: Json) -> Json {
    let Answer::Proven { tier: _, root } = knowledge.answer_at(query, as_of) else {
        return base;
    };
    let Json::Object(mut fields) = base else {
        return base;
    };
    match knowledge.proofs.minimal(root) {
        Ok(min) => {
            fields.insert(
                "proof".to_string(),
                Json::string(min.graph.render(min.root)),
            );
            fields.insert("minimal".to_string(), minimal_json(&min));
        }
        Err(error) => {
            fields.insert("minimal_error".to_string(), Json::string(error));
        }
    }
    Json::Object(fields)
}

fn print_answer(knowledge: &Knowledge, query: &GroundAtom, as_of: usize, minimal: bool) -> u8 {
    match knowledge.answer_at(query, as_of) {
        Answer::Proven { tier: _, root } => {
            if minimal {
                print_minimal_proof(&knowledge.proofs, root);
            } else {
                // The proof root already carries the atom, tier, and span.
                print!("{}", knowledge.proofs.render(root));
            }
            0
        }
        Answer::Unknown { missing } => {
            println!("{}  [unknown]", query.key());
            println!("  missing: {}", missing.key());
            1
        }
        Answer::Contradiction { positive, negative } => {
            println!("{}  [contradiction]", query.key());
            println!("  positive:");
            if minimal {
                print_minimal_proof(&knowledge.proofs, positive);
            } else {
                print!("{}", knowledge.proofs.render(positive));
            }
            println!("  negative:");
            if minimal {
                print_minimal_proof(&knowledge.proofs, negative);
            } else {
                print!("{}", knowledge.proofs.render(negative));
            }
            2
        }
    }
}

fn stats_json(knowledge: &Knowledge) -> Json {
    let stats = &knowledge.stats;
    Json::object(vec![
        ("facts", Json::number(stats.facts)),
        ("observed", Json::number(stats.observed)),
        ("inferred", Json::number(stats.inferred)),
        ("predicted", Json::number(stats.predicted)),
        ("hypothesized", Json::number(stats.hypothesized)),
        ("hypothetical", Json::number(stats.hypothetical)),
        ("rules", Json::number(stats.rules)),
        ("raw_rules", Json::number(stats.raw_rules)),
        ("subsumed_rules", Json::number(stats.subsumed_rules)),
        ("declared_facts", Json::number(stats.declared_facts)),
        ("observed_atoms", Json::number(stats.observed_atoms)),
        ("raw_body_literals", Json::number(stats.raw_body_literals)),
        (
            "canonical_body_literals",
            Json::number(stats.canonical_body_literals),
        ),
        ("propagated_guards", Json::number(stats.propagated_guards)),
        ("join_body_literals", Json::number(stats.join_body_literals)),
        ("join_nodes", Json::number(stats.join_nodes)),
        ("alias_edges", Json::number(stats.alias_edges)),
        ("merged_terms", Json::number(stats.merged_terms)),
        ("iterations", Json::number(stats.iterations)),
        ("term_components", Json::number(stats.term_components)),
        ("elapsed_ms", Json::float(stats.elapsed_ms)),
        (
            "state_hash",
            Json::string(format!("{:016x}", knowledge.state_hash())),
        ),
        (
            "pointwise_hash",
            Json::string(format!("{:016x}", knowledge.pointwise_hash())),
        ),
        (
            "proof_hash",
            Json::string(format!("{:016x}", knowledge.proof_hash())),
        ),
    ])
}

fn render_audit(audit: &plugin_lp::prose::Audit, json: bool) -> (String, u8) {
    let exit = if audit.contradicts() {
        2
    } else if audit.clean() {
        0
    } else {
        1
    };
    if !json {
        return (audit.render(), exit);
    }
    use plugin_lp::prose::Finding;
    let claims: Vec<Json> = audit
        .claims
        .iter()
        .map(|claim| {
            Json::object(vec![
                ("section", Json::string(&claim.section)),
                ("sentence", Json::string(&claim.sentence)),
                ("unit", Json::string(&claim.unit)),
                ("value", Json::string(claim.value_text())),
                (
                    "role",
                    Json::string(match claim.role {
                        plugin_lp::prose::Role::Part => "part",
                        plugin_lp::prose::Role::Bound => "bound",
                    }),
                ),
            ])
        })
        .collect();
    let findings: Vec<Json> = audit
        .findings
        .iter()
        .map(|finding| match finding {
            Finding::DimensionError {
                section,
                sentence,
                left_unit,
                left_dimension,
                right_unit,
                right_dimension,
            } => Json::object(vec![
                ("kind", Json::string("dimension_error")),
                ("section", Json::string(section)),
                ("sentence", Json::string(sentence)),
                ("left_unit", Json::string(left_unit)),
                (
                    "left_dimension",
                    Json::string(format!("{left_dimension:?}")),
                ),
                ("right_unit", Json::string(right_unit)),
                (
                    "right_dimension",
                    Json::string(format!("{right_dimension:?}")),
                ),
            ]),
            Finding::Overrun(overrun) => Json::object(vec![
                ("kind", Json::string("overrun")),
                ("unit", Json::string(&overrun.unit)),
                ("total", Json::string(overrun.total_text())),
                ("limit", Json::string(overrun.limit_text())),
                (
                    "conflict",
                    Json::array(
                        overrun
                            .conflict(&audit.claims)
                            .into_iter()
                            .map(|claim| {
                                Json::object(vec![
                                    ("section", Json::string(&claim.section)),
                                    ("sentence", Json::string(&claim.sentence)),
                                ])
                            })
                            .collect(),
                    ),
                ),
                (
                    "cuts",
                    Json::array(
                        overrun
                            .cuts
                            .iter()
                            .map(|cut| {
                                Json::object(vec![
                                    ("section", Json::string(&cut.section)),
                                    ("sentence", Json::string(&cut.sentence)),
                                    ("remaining", Json::string(cut.remaining_text())),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ]),
            Finding::Unattributed { unit, bounds } => Json::object(vec![
                ("kind", Json::string("unattributed")),
                ("unit", Json::string(unit)),
                (
                    "sections",
                    Json::array(
                        bounds
                            .iter()
                            .map(|index| Json::string(&audit.claims[*index].section))
                            .collect(),
                    ),
                ),
            ]),
        })
        .collect();
    let status = if audit.contradicts() {
        "inconsistent"
    } else if audit.clean() {
        "consistent"
    } else {
        "ambiguous"
    };
    let out = Json::object(vec![
        ("status", Json::string(status)),
        ("sections", Json::number(audit.sections as f64)),
        ("skipped", Json::number(audit.skipped as f64)),
        ("claims", Json::array(claims)),
        ("findings", Json::array(findings)),
    ])
    .render();
    (format!("{out}\n"), exit)
}

/// A question about contradictions with a real document is answered from the
/// numeric audit, and says so: non-numeric claims are out of scope.
pub(crate) fn numeric_questions(args: &[String]) -> Result<Option<ExitCode>, String> {
    let asks = args.iter().any(|arg| {
        let lower = arg.to_lowercase();
        !arg.starts_with('-') && (lower.contains("inconsisten") || lower.contains("contradict"))
    });
    if !asks {
        return Ok(None);
    }
    let Some(path) = args.iter().find(|arg| {
        !arg.starts_with('-') && std::path::Path::new(arg).is_file() && !arg.ends_with(".rhl")
    }) else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let audit = plugin_lp::prose::audit(&text);
    // A logical inconsistency question belongs to the reader unless the numbers
    // themselves conflict; otherwise `ask` keeps its existing answer.
    if audit.clean() {
        return Ok(None);
    }
    let json = args.iter().any(|arg| arg == "--json");
    let (out, exit) = render_audit(&audit, json);
    print!("{out}");
    if !json {
        println!("scope: numeric claims only; non-numeric contradictions are not checked");
    }
    Ok(Some(ExitCode::from(exit)))
}

fn print_stats(knowledge: &Knowledge) {
    let stats = &knowledge.stats;
    println!(
        "facts: {} (observed {}, inferred {}, predicted {}, hypothesized {}, hypothetical {})",
        stats.facts,
        stats.observed,
        stats.inferred,
        stats.predicted,
        stats.hypothesized,
        stats.hypothetical
    );
    println!(
        "rules: {} (raw {}, subsumed {})",
        stats.rules, stats.raw_rules, stats.subsumed_rules
    );
    println!(
        "body literals: {} (raw {})",
        stats.canonical_body_literals, stats.raw_body_literals
    );
    println!(
        "declared facts: {} (observed atoms {})",
        stats.declared_facts, stats.observed_atoms
    );
    println!(
        "aliases: {} (merged terms {})",
        stats.alias_edges, stats.merged_terms
    );
    println!(
        "compaction: {:.2}x (fact {:.2}x, rule {:.2}x, body {:.2}x)",
        stats.clause_reduction(),
        stats.fact_reduction(),
        stats.rule_reduction(),
        stats.body_reduction()
    );
    println!("iterations: {}", stats.iterations);
    println!(
        "join plan: {} guards, {} residual literals, {} nodes",
        stats.propagated_guards, stats.join_body_literals, stats.join_nodes
    );
    println!("term components: {}", stats.term_components);
    println!("elapsed: {:.2} ms", stats.elapsed_ms);
    println!("state hash: {:016x}", knowledge.state_hash());
    println!("pointwise hash: {:016x}", knowledge.pointwise_hash());
    println!("proof hash: {:016x}", knowledge.proof_hash());
}

fn session_command(args: &[String]) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        Some("rules") => {
            let mut party = "default".to_string();
            let mut root = std::env::current_dir().map_err(|error| error.to_string())?;
            let mut as_json = false;
            let mut index = 1usize;
            while index < args.len() {
                match args[index].as_str() {
                    "--root" => {
                        let value = args
                            .get(index + 1)
                            .ok_or_else(|| "`--root` requires a directory".to_string())?;
                        root = PathBuf::from(value);
                        index += 2;
                    }
                    "--party" => {
                        let value = args
                            .get(index + 1)
                            .ok_or_else(|| "`--party` requires a party id".to_string())?;
                        party = value.clone();
                        index += 2;
                    }
                    "--json" => {
                        as_json = true;
                        index += 1;
                    }
                    other => return Err(format!("session rules: unknown argument `{other}`")),
                }
            }
            let rules = rheo_host::holon_router::recall_causal_rules(&root, &party)?;
            let field = rheo_host::privacy::model_dir_for(Some(&root))
                .map(|dir| rheo_host::holon_router::render_field_summary(&dir))
                .unwrap_or_default();
            if as_json {
                let (latent, active, quiescent) = rheo_host::privacy::model_dir_for(Some(&root))
                    .and_then(|dir| rheo_host::privacy::field_counts(&dir).ok())
                    .unwrap_or((0, 0, 0));
                println!(
                    "{}",
                    serde_json::json!({
                        "status": "ok",
                        "party": party,
                        "count": rules.len(),
                        "rules": rules,
                        "field": {"latent": latent, "active": active, "quiescent": quiescent},
                    })
                );
            } else {
                println!(
                    "{}",
                    rheo_host::holon_router::render_causal_rules(&rules, &party)
                );
                if !field.is_empty() {
                    println!("{field}");
                }
            }
            return Ok(ExitCode::SUCCESS);
        }
        Some("forget") => {}
        _ => {
            return Err(
                "usage: rheo session <forget <party> | rules [--party P] [--json]> [--root DIR]"
                    .to_string(),
            );
        }
    }
    let mut party: Option<String> = None;
    let mut root = std::env::current_dir().map_err(|error| error.to_string())?;
    let mut index = 1usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--root` requires a directory".to_string())?;
                root = PathBuf::from(value);
                index += 2;
            }
            other if party.is_none() => {
                party = Some(other.to_string());
                index += 1;
            }
            other => return Err(format!("session forget: unknown argument `{other}`")),
        }
    }
    let party = party.ok_or("usage: rheo session forget <party> [--root DIR]")?;
    let removed = rheo_host::privacy::PrivateStore::forget_party(&root, &party)?;
    println!(
        "{}",
        if removed {
            format!("forgot private session store for {party}")
        } else {
            format!("no private session store for {party}")
        }
    );
    Ok(ExitCode::SUCCESS)
}

fn print_version() {
    println!("rheo {}", env!("CARGO_PKG_VERSION"));
}

fn help_command(args: &[String]) -> Result<ExitCode, String> {
    let Some(command) = args.first().map(String::as_str) else {
        print_help();
        return Ok(ExitCode::SUCCESS);
    };
    let help = vec!["--help".to_string()];
    match command {
        "help" | "query" => {
            print_help();
            Ok(ExitCode::SUCCESS)
        }
        "version" => {
            print_version();
            Ok(ExitCode::SUCCESS)
        }
        "ask" => ask::ask_command(&help),
        "read" => insight::read_command(&help),
        "grep" => insight::grep_command(&help),
        "add" => library::add_command(&help),
        "ls" => library::ls_command(&help),
        "rm" => library::rm_command(&help),
        "ledger" => library::ledger_command(&help),
        "serve" => rheo_serve::cli_command(&help),
        "undo" => undo::undo_command(&help),
        "gc" => gc::gc_command(&help),
        "receipt" => receipt::receipt_command(&help),
        "heal" => receipt::heal_command(&help),
        "demo" => demo::demo_command(&help),
        "doctor" => {
            println!("usage: rheo doctor [--fix]");
            Ok(ExitCode::SUCCESS)
        }
        "session" => {
            println!("usage: rheo session forget <party> [--root DIR]");
            Ok(ExitCode::SUCCESS)
        }
        "mcp" => mcp::command(&help),
        other => Err(format!("unknown command `{other}`; see --help")),
    }
}

fn print_help() {
    println!(
        "rheo {} — exact, provenance-native reasoning over a discourse complex",
        env!("CARGO_PKG_VERSION")
    );
    print!(
        r#"
Usage:
  rheo "<question>" [--root DIR]          the simple question form
  rheo tool <verb> ...                    read/grep/glob/plan/replace/download/fetch/search
  rheo read <path> [--start N] [--end N] [--function NAME] [--root DIR] [--json]
  rheo grep <pattern> [path] [--regex] [--ignore-case] [--limit N] [--context N] [--root DIR] [--json]
  rheo ask <source> "<question>" [-p "<question>" ...] [options]
  rheo -p "<question>" [<source>] [options]
  rheo <file.rhl> -p "<query>" [--json] [--proof]

Library:
  rheo add <file|folder> [--name <alias>]
  rheo ls [--index] [--json]
  rheo rm <name>
  rheo ledger [add <name>|reindex]
  rheo train library [--skip-existing] [--model-dir DIR] [--json]
  rheo train <dir> [--model-dir DIR] [--json]
  rheo train usage [--root DIR] [--model-dir DIR] [--json]
  rheo model verify|stats|show|construction|domains|movement|connect <form>... [--model-dir DIR] [--json]
  rheo receipt --ledger <path> [--json]
  rheo receipt --assess <FILE[:FN]> [--prose] [--core] [--goal CLAIM] [--heal] [--json]
  rheo receipt --diff <PATCH|-> [--root DIR] [--base REV] [--scope PATH]... [--strict] [--json]
  rheo heal <FILE:FN> --goal CLAIM [--write] [--json]
  rheo heal <FILE> --claim SENTENCE [--replace OLD] [--write] [--json]
  rheo gate [--root DIR] [--base REV] [--test CMD] [--diff PATCH|-] [--json]
  rheo optimize <project|dir|file|fn> [--root DIR] [--lossy] [--write] [--json]
  rheo summarize <document|code> [--json]
  rheo generate <document|prompt> [--root DIR] [--write] [--json]
  rheo generate --review <document> [--root DIR] [--json]
  rheo move [--root DIR] [--json] "<steps>"   compound transaction over answer/write/generate/fix/verify
  rheo heal --diff <PATCH|-> [--goal CLAIM] [--test CMD] [--check] [--write] [--json]
  rheo heal <FILE.json|FILE.yaml> --content DOC|--from PATH|- [--write] [--json]
  rheo demo <DIR> [--json]
  rheo demo-pacman [--out DIR] [--model-dir DIR] [--json]
  rheo mcp serve                       the stdio MCP server (tools are rheo_*)
  rheo logs tail [PATTERN] [-f]        read/follow today's trace log

Service and recovery:
  rheo serve <start|stop|status|clear|run> [--bind ADDR] [--root DIR]
  rheo undo [--root DIR] [--session ID] [--json]
  rheo gc [--root DIR] [--keep N] [--max-age-days N] [--dry-run] [--json]

Other:
  rheo doctor [--fix]                  check tools and lexicons; --fix fetches them
  rheo help [command]
  rheo --version

Ask options (debugging essentials):
      --profile DIR      Profile directory (default: auto-detect by title)
      --as-of N          Answer a state relation at page N
      --through-page N   Scope events through this page
      --through-scope ID Scope events through this profile scope
      --limit N          Entity proxy size
      --against FILE     Validate the answer against a narrative .rhl
      --timeout SECS     Wall-clock budget for one external phase (repair, LSP, cargo)
      --constants FILE   Rust source for a cross-domain join
      --map FILE         `term<TAB>SYMBOL` map for the join
      --json             Machine-readable answer: status, reason, rows
      --model-only       Answer a bare question from domain-model.rheom, ignoring the library
      --library-only     Force the library answer path (default when library has books)
      --seed N           Fix the seed for a roll (dice or coin prompts)
      --explain          Show profile, method, gate counts, refused candidates
      --why              Show why the first witness won
  -p, --question Q       Ask another question in the same invocation
  -h, --help             Show this help

A source is a document, folder, path glob, or library entry. The document
profile defines relations, cues, roles, entities, and labels; the CLI
hard-codes none of them. The answer is proven rows with citations, or unknown.

Probability and rolls (exact spaces):
  rheo ask 2d6
  rheo ask "2d6: sum 7"
  rheo ask "1d6 + 1d8: sum 7"
  rheo ask "3 coins: exactly 2 heads"
  rheo ask "roll 3d6 5 times"
  rheo ask "roll 2d6" --seed 42
"#
    );
    println!("Operations (typed registry):");
    for line in operations::help_lines() {
        println!("{line}");
    }
}
