//! Default `agent` plugin driver: plan sequential bash steps from a prompt,
//! show them for approval, then execute them in a sandbox and verify effects.
//!
//! Detection and planning live in `plugin_host::AgentPlugin`; this module
//! parses the CLI invocation, loads the optional basis document, and owns the
//! human approval and reporting surface.

use crate::ask;
use crate::plugin_host::{ActionContext, CliRegistry, FallbackContext};
use plugin_bash::{self, Step};
use rheo_reason::json::Json;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

struct Request {
    prompt: String,
    root: Option<PathBuf>,
    document: Option<String>,
    yes: bool,
    json: bool,
    cache_dir: Option<String>,
    refresh: bool,
    top: usize,
}

/// The prompt text from an invocation, when it can be parsed. Pre-ledger
/// plugins use it before any document resolution.
pub(crate) fn prompt(args: &[String]) -> Option<String> {
    parse_request(args)
        .ok()
        .flatten()
        .map(|request| request.prompt)
}

/// Run the agent plugin when the prompt is an action; return `None` otherwise
/// so the caller falls through to the normal answer path.
pub(crate) fn maybe_run(args: &[String]) -> Result<Option<ExitCode>, String> {
    maybe_run_with_root(args, None)
}

/// `root` is the global `--root` value lifted before argument routing.
pub(crate) fn maybe_run_with_root(
    args: &[String],
    root: Option<&Path>,
) -> Result<Option<ExitCode>, String> {
    let Some(mut request) = parse_request(args)? else {
        return Ok(None);
    };
    if let Some(root) = root {
        request.root = Some(root.to_path_buf());
    }
    let registry = CliRegistry::load();
    if !registry.detects_action(&request.prompt) {
        return Ok(None);
    }

    let root = request.root.clone().unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&root).map_err(|error| format!("{}: {error}", root.display()))?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;

    let doc_text = match &request.document {
        Some(path) => Some(ask::load_document(
            path,
            request.cache_dir.as_deref(),
            request.refresh,
        )?),
        None if plugin_bash::needs_evidence(&crate::plugin_host::clean_action_prompt(
            &request.prompt,
        )) && crate::library::has_books() =>
        {
            let picked = crate::library::resolve_for_basis(&request.prompt, request.top)?;
            Some(ask::load_document(
                &picked,
                request.cache_dir.as_deref(),
                request.refresh,
            )?)
        }
        None => None,
    };
    let pages: Vec<plugin_bash::Page> = doc_text
        .as_deref()
        .map(|text| {
            ask::parse_pages(text)
                .into_iter()
                .map(|page| plugin_bash::Page {
                    number: page.number,
                    text: page.text,
                })
                .collect()
        })
        .unwrap_or_default();

    let help = |cmd: &str, modifier: &str| registry.lookup_command_flags(cmd, modifier);
    let ctx = ActionContext {
        prompt: &request.prompt,
        root: &root,
        pages: &pages,
        help: &help,
    };
    let steps = match registry.plan_action(&ctx) {
        None => return Ok(None),
        Some(Ok(steps)) if !steps.is_empty() => steps,
        Some(Ok(_)) => return Ok(None),
        Some(Err(error)) => {
            // The planner could not resolve a help step; let the BashHelp
            // fallback answer with cited options rather than a hard error.
            if let Some(fallback) = registry.resolve_fallback(&FallbackContext {
                question: &request.prompt,
                suggest: false,
            }) {
                eprintln!("help: {}", fallback.source);
                for (line, quote) in fallback.lines {
                    println!("  {line} — {quote}");
                }
                return Ok(Some(ExitCode::SUCCESS));
            }
            return Err(error);
        }
    };
    run_plan(&request, &root, &steps)
}

fn parse_request(args: &[String]) -> Result<Option<Request>, String> {
    let mut root: Option<PathBuf> = None;
    let mut document: Option<String> = None;
    let mut prompts: Vec<String> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut yes = false;
    let mut json = false;
    let mut cache_dir: Option<String> = None;
    let mut refresh = false;
    let mut top = 5usize;

    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--yes" | "-y" => {
                yes = true;
                index += 1;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--refresh" => {
                refresh = true;
                index += 1;
            }
            "--top" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--top` requires a number".to_string())?;
                top = value
                    .parse()
                    .map_err(|_| "`--top` requires a positive number".to_string())?;
                if top == 0 {
                    return Err("`--top` requires a positive number".to_string());
                }
                index += 2;
            }
            "--root" => {
                root =
                    Some(PathBuf::from(args.get(index + 1).ok_or_else(|| {
                        "`--root` requires a directory".to_string()
                    })?));
                index += 2;
            }
            "--cache-dir" => {
                cache_dir = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--cache-dir` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "-p" | "--question" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a prompt".to_string())?;
                // A recognized action's file names are operands, not basis
                // documents: `append "x" to notes.txt` must not treat an
                // existing notes.txt as the document to read.
                if plugin_bash::recognizes(&crate::plugin_host::clean_action_prompt(value)) {
                    prompts.push(value.clone());
                } else if let Some((path, cleaned)) = ask::document_in_question(value) {
                    document.get_or_insert_with(|| path.display().to_string());
                    prompts.push(cleaned);
                } else {
                    prompts.push(value.clone());
                }
                index += 2;
            }
            "--agent" => {
                return Err("`--agent` was removed; action prompts are detected \
                     automatically (see `rheo ask --help`)"
                    .to_string());
            }
            // Any other flag belongs to the normal ask surface; do not hijack.
            value if value.starts_with('-') => return Ok(None),
            value => {
                if document.is_none() && ask::is_document_file(Path::new(value)) {
                    document = Some(value.to_string());
                } else if document.is_none()
                    && let Some((path, cleaned)) = ask::document_in_question(value)
                {
                    document = Some(path.display().to_string());
                    if !cleaned.is_empty() {
                        prompts.push(cleaned);
                    }
                } else {
                    words.push(value.to_string());
                }
                index += 1;
            }
        }
    }

    if !words.is_empty() {
        prompts.insert(0, words.join(" "));
    }
    let prompt = prompts
        .into_iter()
        .map(|prompt| prompt.trim().to_string())
        .filter(|prompt| !prompt.is_empty())
        .collect::<Vec<_>>()
        .join(" and ");
    if prompt.is_empty() {
        return Ok(None);
    }
    Ok(Some(Request {
        prompt,
        root,
        document,
        yes,
        json,
        cache_dir,
        refresh,
        top,
    }))
}

fn run_plan(request: &Request, root: &Path, steps: &[Step]) -> Result<Option<ExitCode>, String> {
    if request.json && !request.yes {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("confirmation_required")),
                ("root", Json::string(root.display().to_string())),
                ("steps", steps_json(steps)),
            ])
            .render()
        );
        return Ok(Some(ExitCode::from(1)));
    }

    if !request.json {
        print_plan(steps);
        println!("  root: {}", root.display());
    }

    if !request.yes {
        eprint!("Proceed? [y/N]: ");
        io::stderr().flush().ok();
        let mut line = String::new();
        io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|error| format!("stdin: {error}"))?;
        if !matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            println!("aborted: no commands executed");
            return Ok(Some(ExitCode::from(1)));
        }
    }

    let execution = plugin_bash::execute(root, steps)?;
    if request.json {
        let checks: Vec<Json> = execution
            .checks
            .iter()
            .map(|check| {
                Json::object(vec![
                    ("check", Json::string(&check.label)),
                    ("ok", Json::bool(check.ok)),
                ])
            })
            .collect();
        println!(
            "{}",
            Json::object(vec![
                (
                    "status",
                    Json::string(if execution.verified { "ok" } else { "failed" }),
                ),
                ("exit", Json::number(execution.exit)),
                ("root", Json::string(root.display().to_string())),
                ("stdout", Json::string(&execution.stdout)),
                ("stderr", Json::string(&execution.stderr)),
                ("steps", steps_json(steps)),
                ("checks", Json::array(checks)),
            ])
            .render()
        );
    } else {
        if !execution.stdout.is_empty() {
            println!("stdout: {}", execution.stdout);
        }
        if !execution.stderr.is_empty() {
            println!("stderr: {}", execution.stderr);
        }
        println!("exit: {}", execution.exit);
        for check in &execution.checks {
            println!(
                "verify {}: {}",
                check.label,
                if check.ok { "ok" } else { "FAILED" }
            );
        }
    }

    Ok(Some(if execution.verified {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }))
}

fn print_plan(steps: &[Step]) {
    println!("plan:");
    for (index, step) in steps.iter().enumerate() {
        let mut lines = step.command.lines();
        if let Some(first) = lines.next() {
            println!("  {}. {first}", index + 1);
        }
        for line in lines {
            println!("     {line}");
        }
        if let Some((source, quote)) = &step.basis {
            println!(
                "     basis: {source} — {}",
                plugin_bash::compact_quote(quote)
            );
        }
    }
}

fn steps_json(steps: &[Step]) -> Json {
    Json::array(
        steps
            .iter()
            .map(|step| {
                let basis = match &step.basis {
                    Some((source, quote)) => Json::object(vec![
                        ("source", Json::string(source)),
                        ("quote", Json::string(quote)),
                    ]),
                    None => Json::Null,
                };
                Json::object(vec![
                    ("command", Json::string(&step.command)),
                    ("basis", basis),
                ])
            })
            .collect(),
    )
}
