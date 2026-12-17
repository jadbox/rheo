//! One typed operation registry for the CLI and MCP server.
//!
//! Each capability is declared once: canonical name, aliases, read/write
//! class, MCP tool schema/description, and typed argument parser. MCP calls
//! parse into the same typed request the CLI route uses; the fallback child
//! invocation is built from that typed request, not hand-assembled strings.

use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub(crate) struct AskArgs {
    pub question: String,
    pub source: Option<String>,
    pub panels: Option<String>,
    pub region: Option<String>,
    pub roles: Option<String>,
    pub root: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct EditArgs {
    pub path: Option<String>,
    pub content: String,
    pub goal: Option<String>,
    pub base: Option<String>,
    pub suite: Option<String>,
    pub root: Option<String>,
    pub is_patch: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct OptimizeArgs {
    pub target: String,
    pub write: bool,
    pub lossy: bool,
    pub root: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct SummarizeArgs {
    pub path: String,
    pub root: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct GenerateArgs {
    pub document: Option<String>,
    pub prompt: Option<String>,
    pub write: bool,
    pub root: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct InspectMediaArgs {
    pub path: String,
    pub question: Option<String>,
    pub panels: Option<String>,
    pub region: Option<String>,
    pub roles: Option<String>,
    pub root: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct UndoArgs {
    pub root: Option<String>,
    pub session: Option<String>,
    pub json: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct VerifyArgs {
    pub path: String,
    pub root: Option<String>,
    pub json: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct GateArgs {
    pub root: Option<String>,
    pub plan: Option<String>,
    pub diff: Option<String>,
    pub base: Option<String>,
    pub test: Option<String>,
    pub json: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum Operation {
    Ask(AskArgs),
    Edit(EditArgs),
    Optimize(OptimizeArgs),
    Summarize(SummarizeArgs),
    GenerateCode(GenerateArgs),
    InspectMedia(InspectMediaArgs),
    Undo(UndoArgs),
    Verify(VerifyArgs),
    Gate(GateArgs),
    Demo { dir: String },
}

impl Operation {
    pub(crate) fn canonical_name(&self) -> &'static str {
        match self {
            Self::Ask(_) => "ask",
            Self::Edit(_) => "edit",
            Self::Optimize(_) => "optimize",
            Self::Summarize(_) => "summarize",
            Self::GenerateCode(_) => "generate_code",
            Self::InspectMedia(_) => "inspect_media",
            Self::Undo(_) => "undo",
            Self::Verify(_) => "verify",
            Self::Gate(_) => "gate",
            Self::Demo { .. } => "demo",
        }
    }

    pub(crate) fn root(&self) -> Option<&str> {
        match self {
            Self::Ask(args) => args.root.as_deref(),
            Self::Edit(args) => args.root.as_deref(),
            Self::Optimize(args) => args.root.as_deref(),
            Self::Summarize(args) => args.root.as_deref(),
            Self::GenerateCode(args) => args.root.as_deref(),
            Self::InspectMedia(args) => args.root.as_deref(),
            Self::Undo(args) => args.root.as_deref(),
            Self::Verify(args) => args.root.as_deref(),
            Self::Gate(args) => args.root.as_deref(),
            Self::Demo { .. } => None,
        }
    }

    pub(crate) fn prepare_cli(&self) -> Result<(Vec<String>, Option<PathBuf>), String> {
        if let Self::Edit(args) = self {
            let proposed = content_file(&args.content)?;
            let cli = if args.is_patch {
                let mut out = vec![
                    "heal".to_string(),
                    "--diff".to_string(),
                    proposed.display().to_string(),
                    "--write".to_string(),
                ];
                if let Some(goal) = &args.goal {
                    out.push("--goal".to_string());
                    out.push(goal.clone());
                }
                if let Some(base) = &args.base {
                    out.push("--base".to_string());
                    out.push(base.clone());
                }
                if let Some(suite) = &args.suite {
                    out.push("--test".to_string());
                    out.push(suite.clone());
                }
                out
            } else {
                let path = args.path.clone().unwrap_or_default();
                let mut out = vec![
                    "heal".to_string(),
                    path,
                    "--from".to_string(),
                    proposed.display().to_string(),
                    "--write".to_string(),
                ];
                if let Some(goal) = &args.goal {
                    out.push("--goal".to_string());
                    out.push(goal.clone());
                }
                out
            };
            return Ok((cli, Some(proposed)));
        }
        Ok((self.cli_args(), None))
    }

    pub(crate) fn cli_args(&self) -> Vec<String> {
        match self {
            Self::Ask(args) => {
                let mut args_out = match &args.source {
                    Some(source) => vec!["ask".to_string(), source.clone(), args.question.clone()],
                    None => vec!["ask".to_string(), args.question.clone()],
                };
                if let Some(panels) = &args.panels {
                    args_out.push("--panels".to_string());
                    args_out.push(panels.clone());
                }
                if let Some(region) = &args.region {
                    args_out.push("--region".to_string());
                    args_out.push(region.clone());
                }
                if let Some(roles) = &args.roles {
                    args_out.push("--roles".to_string());
                    args_out.push(roles.clone());
                }
                args_out
            }
            Self::Edit(args) => {
                // Edit content is materialized by `prepare_cli`; this branch
                // keeps the argument shape for inspect/debug callers.
                if args.is_patch {
                    let mut out = vec![
                        "heal".to_string(),
                        "--diff".to_string(),
                        "{content}".to_string(),
                        "--write".to_string(),
                    ];
                    if let Some(goal) = &args.goal {
                        out.push("--goal".to_string());
                        out.push(goal.clone());
                    }
                    if let Some(base) = &args.base {
                        out.push("--base".to_string());
                        out.push(base.clone());
                    }
                    if let Some(suite) = &args.suite {
                        out.push("--test".to_string());
                        out.push(suite.clone());
                    }
                    out
                } else {
                    let path = args.path.clone().unwrap_or_default();
                    let mut out = vec![
                        "heal".to_string(),
                        path,
                        "--from".to_string(),
                        "{content}".to_string(),
                        "--write".to_string(),
                    ];
                    if let Some(goal) = &args.goal {
                        out.push("--goal".to_string());
                        out.push(goal.clone());
                    }
                    out
                }
            }
            Self::Optimize(args) => {
                let mut out = vec!["optimize".to_string(), args.target.clone()];
                if args.write {
                    out.push("--write".to_string());
                }
                if args.lossy {
                    out.push("--lossy".to_string());
                }
                out
            }
            Self::Summarize(args) => vec!["summarize".to_string(), args.path.clone()],
            Self::GenerateCode(args) => {
                let mut out = vec!["generate".to_string()];
                if let Some(document) = &args.document {
                    out.push("--document".to_string());
                    out.push(document.clone());
                }
                if let Some(prompt) = &args.prompt {
                    out.push("--prompt".to_string());
                    out.push(prompt.clone());
                }
                out.push("--json".to_string());
                if args.write {
                    out.push("--write".to_string());
                }
                out
            }
            Self::InspectMedia(args) => {
                let mut out = vec!["inspect-media".to_string(), args.path.clone()];
                if let Some(question) = &args.question {
                    out.push(question.clone());
                }
                let video = matches!(
                    std::path::Path::new(&args.path)
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .map(str::to_ascii_lowercase)
                        .as_deref(),
                    Some("mp4" | "webm")
                );
                if !video {
                    if let Some(panels) = &args.panels {
                        out.push("--panels".to_string());
                        out.push(panels.clone());
                    }
                    if let Some(roles) = &args.roles {
                        out.push("--roles".to_string());
                        out.push(roles.clone());
                    }
                }
                if let Some(region) = &args.region {
                    out.push("--region".to_string());
                    out.push(region.clone());
                }
                out
            }
            Self::Undo(args) => {
                let mut out = vec!["undo".to_string()];
                if let Some(session) = &args.session {
                    out.push("--session".to_string());
                    out.push(session.clone());
                }
                if args.json {
                    out.push("--json".to_string());
                }
                out
            }
            Self::Verify(args) => {
                let mut out = vec![
                    "receipt".to_string(),
                    "--verify".to_string(),
                    args.path.clone(),
                ];
                if args.json {
                    out.push("--json".to_string());
                }
                out
            }
            Self::Gate(args) => {
                let mut out = vec!["gate".to_string()];
                if let Some(plan) = &args.plan {
                    out.push("--plan".to_string());
                    out.push(plan.clone());
                }
                if let Some(diff) = &args.diff {
                    out.push("--diff".to_string());
                    out.push(diff.clone());
                }
                if let Some(base) = &args.base {
                    out.push("--base".to_string());
                    out.push(base.clone());
                }
                if let Some(test) = &args.test {
                    out.push("--test".to_string());
                    out.push(test.clone());
                }
                if args.json {
                    out.push("--json".to_string());
                }
                out
            }
            Self::Demo { dir } => vec!["demo".to_string(), dir.clone()],
        }
    }
}

/// CLI alias table: the one place a verb alias becomes its canonical command.
pub(crate) fn canonical_cli_verb(word: &str) -> Option<&'static str> {
    match word {
        "optimize" | "simplify" | "condense" => Some("optimize"),
        "summarize" | "summarise" | "overview" => Some("summarize"),
        "ask" => Some("ask"),
        "inspect-media" | "inspect_media" => Some("inspect-media"),
        "tool" => Some("tool"),
        "audit" => Some("audit"),
        "add" => Some("add"),
        "rm" => Some("rm"),
        "ls" => Some("ls"),
        "ledger" => Some("ledger"),
        "receipt" => Some("receipt"),
        "heal" => Some("heal"),
        "gate" => Some("gate"),
        "generate" => Some("generate"),
        "demo" => Some("demo"),
        "mcp" => Some("mcp"),
        "logs" => Some("logs"),
        "suggest" => Some("suggest"),
        "clarify" => Some("clarify"),
        "doctor" => Some("doctor"),
        "update" => Some("update"),
        "undo" => Some("undo"),
        "serve" => Some("serve"),
        "help" => Some("help"),
        "version" => Some("version"),
        _ => None,
    }
}

/// Canonical operation name for a tool alias; `None` means unknown.
pub(crate) fn canonical_name(name: &str) -> Option<&'static str> {
    match name {
        "ask" | "rheo_ask" => Some("ask"),
        "edit" | "rheo_write" => Some("edit"),
        "optimize" | "rheo_optimize" => Some("optimize"),
        "summarize" | "summarise" | "rheo_summarize" | "rheo_summarise" => Some("summarize"),
        "generate_code" | "rheo_generate_code" => Some("generate_code"),
        "inspect_media" | "inspect" | "rheo_inspect_img" | "rheo_inspect_video"
        | "read_image" | "read_screenshot" => Some("inspect_media"),
        "undo" | "rheo_undo" => Some("undo"),
        "change" | "rheo_change" => Some("change"),
        "verify" | "rheo_verify" => Some("verify"),
        "gate" | "rheo_gate" => Some("gate"),
        "rheo_demo" => Some("demo"),
        _ => None,
    }
}

fn text<'a>(arguments: &'a Value, key: &str) -> Option<&'a str> {
    arguments.get(key).and_then(Value::as_str)
}

fn required_text(arguments: &Value, key: &str) -> Result<String, String> {
    text(arguments, key)
        .map(str::to_string)
        .ok_or_else(|| format!("`{key}` is required"))
}

fn optional_text(arguments: &Value, key: &str) -> Option<String> {
    text(arguments, key)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn optional_bool(arguments: &Value, key: &str) -> bool {
    arguments.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn optional_panels(arguments: &Value) -> Result<Option<String>, String> {
    const LIMIT: &str = "Rheo image assessment accepts one or two frames max per request";
    let Some(value) = arguments.get("panels") else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let text = match value {
        Value::Number(number) => number.as_u64().map(|number| number.to_string()),
        Value::String(text) => Some(text.trim().to_string()),
        _ => None,
    };
    let Some(text) = text.filter(|text| !text.is_empty()) else {
        return Err(format!("{LIMIT}: `panels` must be 1, 2, or 2x1; got {value}"));
    };
    let normalized = text.to_ascii_lowercase();
    let (cols, rows) = match normalized.split_once('x') {
        Some((cols, rows)) => (cols, rows),
        None => (normalized.as_str(), "1"),
    };
    let parse = |part: &str| {
        part.parse::<usize>()
            .map_err(|_| format!("{LIMIT}: `panels` got `{text}` (use 1, 2, or 2x1)"))
    };
    let cols = parse(cols)?;
    let rows = parse(rows)?;
    if cols < 1 || rows != 1 || cols > 2 {
        return Err(format!(
            "{LIMIT}: `panels` got `{text}` (use 1, 2, or 2x1)"
        ));
    }
    Ok(Some(text))
}

fn optional_roles(arguments: &Value) -> Option<String> {
    let roles: Vec<&str> = arguments
        .get("roles")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|role| !role.is_empty())
        .take(2)
        .collect();
    (!roles.is_empty()).then(|| roles.join(","))
}

fn parse_edit(arguments: &Value) -> Result<EditArgs, String> {
    let content = required_text(arguments, "content")?;
    let is_patch = content.trim_start().starts_with("diff --git ")
        || content
            .lines()
            .next()
            .is_some_and(|line| line.trim_start().starts_with("--- "));
    let base = optional_text(arguments, "base");
    let path = optional_text(arguments, "path");
    if is_patch {
        // A patch names its own files; a redundant `path` is ignored.
    } else {
        if base.is_some() {
            return Err("`base` applies to a patch; omit it for a whole-file write".to_string());
        }
        if path.is_none() {
            return Err("`path` is required for a whole-file write".to_string());
        }
    }
    Ok(EditArgs {
        path,
        content,
        goal: optional_text(arguments, "goal"),
        base,
        suite: optional_text(arguments, "suite"),
        root: optional_text(arguments, "root"),
        is_patch,
    })
}

pub(crate) fn parse(name: &str, arguments: &Value) -> Result<Operation, String> {
    let canonical = canonical_name(name).ok_or_else(|| format!("unknown tool `{name}`"))?;
    let root = optional_text(arguments, "root");
    if canonical == "change" {
        let mut probe = arguments.clone();
        if let Some(object) = probe.as_object_mut() {
            object.remove("root");
        }
        let inferred = if probe.get("content").is_some() {
            "edit"
        } else if probe.get("document").is_some() || probe.get("prompt").is_some() {
            "generate_code"
        } else if probe.get("target").is_some() {
            "optimize"
        } else {
            return Err(
                "`change` needs `content` (edit), `target` (optimize), or `document`/`prompt` (generate)"
                    .to_string(),
            );
        };
        return parse(inferred, arguments);
    }
    let operation = match canonical {
        "ask" => Operation::Ask(AskArgs {
            question: required_text(arguments, "question")?,
            source: optional_text(arguments, "source"),
            panels: optional_panels(arguments)?,
            region: optional_text(arguments, "region"),
            roles: optional_roles(arguments),
            root,
        }),
        "edit" => Operation::Edit(parse_edit(arguments)?),
        "optimize" => Operation::Optimize(OptimizeArgs {
            target: required_text(arguments, "target")?,
            write: optional_bool(arguments, "write"),
            lossy: optional_bool(arguments, "lossy"),
            root,
        }),
        "summarize" => Operation::Summarize(SummarizeArgs {
            path: required_text(arguments, "path")?,
            root,
        }),
        "generate_code" => {
            let document = optional_text(arguments, "document");
            let prompt = optional_text(arguments, "prompt");
            match (&document, &prompt) {
                (Some(_), Some(_)) => {
                    return Err("give `document` or `prompt`, not both".to_string());
                }
                (None, None) => return Err("`document` or `prompt` is required".to_string()),
                _ => {}
            }
            Operation::GenerateCode(GenerateArgs {
                document,
                prompt,
                write: optional_bool(arguments, "write"),
                root,
            })
        }
        "inspect_media" => Operation::InspectMedia(InspectMediaArgs {
            path: required_text(arguments, "path")?,
            question: optional_text(arguments, "question"),
            panels: optional_panels(arguments)?,
            region: optional_text(arguments, "region"),
            roles: optional_roles(arguments),
            root,
        }),
        "undo" => Operation::Undo(UndoArgs {
            root,
            session: optional_text(arguments, "session"),
            json: true,
        }),
        "verify" => Operation::Verify(VerifyArgs {
            path: required_text(arguments, "path")?,
            root,
            json: arguments
                .get("json")
                .and_then(Value::as_bool)
                .unwrap_or(true),
        }),
        "gate" => Operation::Gate(GateArgs {
            root,
            plan: optional_text(arguments, "plan").or_else(|| optional_text(arguments, "receipt")),
            diff: optional_text(arguments, "diff"),
            base: optional_text(arguments, "base"),
            test: optional_text(arguments, "test"),
            json: optional_bool(arguments, "json"),
        }),
        "demo" => Operation::Demo {
            dir: required_text(arguments, "dir")?,
        },
        other => return Err(format!("unknown tool `{other}`")),
    };
    Ok(operation)
}

fn content_file(content: &str) -> Result<PathBuf, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let path =
        std::env::temp_dir().join(format!("rheo-content-{}-{stamp}.tmp", std::process::id()));
    std::fs::write(&path, content)
        .map_err(|error| format!("content: {}: {error}", path.display()))?;
    Ok(path)
}

pub(crate) fn is_vision_source(path: &str) -> bool {
    matches!(
        std::path::Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("jpg" | "jpeg" | "png" | "mp4" | "webm")
    )
}

pub(crate) struct InProcessResult {
    pub code: Result<std::process::ExitCode, String>,
    pub stdout: String,
    pub stderr: String,
}

struct CurrentDirGuard {
    original: PathBuf,
}

impl Drop for CurrentDirGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.original);
    }
}

fn capture_io<F>(action: F) -> Result<(Result<std::process::ExitCode, String>, String, String), String>
where
    F: FnOnce() -> Result<std::process::ExitCode, String>,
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
    let out_path = dir.join(format!("rheo-mcp-out-{}-{stamp}", std::process::id()));
    let err_path = dir.join(format!("rheo-mcp-err-{}-{stamp}", std::process::id()));
    let out_file = std::fs::OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(&out_path)
        .map_err(|error| format!("capture stdout: {error}"))?;
    let err_file = std::fs::OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(&err_path)
        .map_err(|error| format!("capture stderr: {error}"))?;
    let out_fd = out_file.as_raw_fd();
    let err_fd = err_file.as_raw_fd();
    let saved_out = unsafe { libc::dup(libc::STDOUT_FILENO) };
    let saved_err = unsafe { libc::dup(libc::STDERR_FILENO) };
    if saved_out < 0 || saved_err < 0 {
        let _ = std::fs::remove_file(&out_path);
        let _ = std::fs::remove_file(&err_path);
        return Err("capture: dup failed".to_string());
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
    let stdout = std::fs::read_to_string(&out_path).unwrap_or_default();
    let stderr = std::fs::read_to_string(&err_path).unwrap_or_default();
    let _ = std::fs::remove_file(&out_path);
    let _ = std::fs::remove_file(&err_path);
    match outcome {
        Ok(result) => Ok((result, stdout, stderr)),
        Err(_) => Err("operation panicked".to_string()),
    }
}

/// Execute one typed operation in-process for the resident MCP server.
pub(crate) fn execute_in_process(operation: &Operation) -> Result<InProcessResult, String> {
    let original = std::env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    if let Some(root) = operation.root() {
        std::env::set_current_dir(root)
            .map_err(|error| format!("root `{root}`: {error}"))?;
    }
    let _guard = CurrentDirGuard { original };
    let (cli, cleanup) = operation.prepare_cli()?;
    if matches!(operation, Operation::InspectMedia(_))
        || matches!(operation, Operation::Ask(args) if args.source.as_deref().is_some_and(is_vision_source))
    {
        // The long-lived MCP owns the vision session lease.
        unsafe {
            std::env::set_var("RHEO_VISION_SESSION", std::process::id().to_string());
        }
    }
    let args = cli
        .get(1..)
        .ok_or_else(|| "operation has no CLI arguments".to_string())?
        .to_vec();
    let canonical = operation.canonical_name();
    let (result, stdout, stderr) = capture_io(|| match canonical {
        "ask" => crate::ask::ask_command(&args),
        "inspect_media" => crate::image::inspect_media_command(&args),
        "edit" => crate::receipt::heal_command(&args),
        "optimize" => crate::optimize::optimize_command(&args),
        "summarize" => crate::summary::summary_command(&args),
        "undo" => crate::undo::undo_command(&args),
        "verify" => crate::receipt::receipt_command(&args),
        "gate" => crate::gate::gate_command(&args),
        "demo" => crate::demo::demo_command(&args),
        other => Err(format!("operation `{other}` is not in-process yet")),
    })?;
    if let Some(path) = cleanup {
        let _ = std::fs::remove_file(path);
    }
    Ok(InProcessResult {
        code: result,
        stdout,
        stderr,
    })
}

pub(crate) struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub read_only: bool,
    pub schema: fn() -> (Value, &'static [&'static str]),
}

pub(crate) fn tools() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            name: "ask",
            description: "Read-only, cited answers over local sources. Use when the answer must cite a file, document, or the local library (report, audit, explain, check, simplify). Do not use for arithmetic, general knowledge, or edits; use your native tools for those. Returns text with spans, or a named refusal; it never changes the tree.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "question": {"type": "string", "description": "The question or command prompt."},
                        "source": {"type": "string", "description": "Optional document or code path; a relative path resolves under `root` or the server's working directory."},
                        "root": root_property()
                    }),
                    &["question"],
                )
            },
        },
        ToolSpec {
            name: "edit",
            description: "One gated mutation. `content` is a whole file or a unified patch. Use when a code change needs a test that fails on the reverted production and the tree is clean; for a working diff use `rheo heal --diff <patch> --check` in the shell instead. Rheo keeps a backup, runs the covering test, reverts the production, and refuses unless the test discriminates the change (red-before); a contradiction or a frozen path also refuses. Returns written or refused with a receipt.",
            read_only: false,
            schema: || {
                (
                    json!({
                        "path": {"type": "string", "description": "The file to write; omit for a patch."},
                        "content": {"type": "string", "description": "The whole file, or a unified patch. Required."},
                        "goal": {"type": "string", "description": "Optional claim; narrows the checked function."},
                        "base": {"type": "string", "description": "For a patch, the clean git revision to apply against (default HEAD)."},
                        "suite": {"type": "string", "description": "Optional test command, e.g. `cargo test --features v7`; the default is derived from the changed files."},
                        "root": root_property()
                    }),
                    &["content"],
                )
            },
        },
        ToolSpec {
            name: "optimize",
            description: "Preview or apply a fold-aware rewrite. A code file/directory/function returns certified, law-witnessed, and peephole rewrites plus duplicate folds; WGSL takes static safe cuts (unreachable helpers, duplicate pure lets); a prose document returns the invariance-witnessed condensation. The preview is the default and never writes. Set `write` for a gated code write; for prose, `lossy` previews the labelled lossy reading and `write` saves it beside the source. Do not use for formatting or general knowledge.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "target": {"type": "string", "description": "A file, directory, `FILE:FN`, or `fn NAME in FILE`."},
                        "write": {"type": "boolean", "description": "Apply the gated code rewrite, or save the prose copy. Default false.", "default": false},
                        "lossy": {"type": "boolean", "description": "For a prose document, return a shortened reading summary. It drops detail, is never sound, and with `write` is saved beside the source, never over it. Default false.", "default": false},
                        "root": root_property()
                    }),
                    &["target"],
                )
            },
        },
        ToolSpec {
            name: "summarize",
            description: "Read-only condensed prose for one document or code file. A document returns the reader's labelled lossy condensation with its reduction; a code file returns its contract/mechanism prose. It never writes and never calls a lossy read sound. Use `ask` when the answer needs cited evidence.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "path": {"type": "string", "description": "One document or code file, relative to `root` or the server's working directory."},
                        "root": root_property()
                    }),
                    &["path"],
                )
            },
        },
        ToolSpec {
            name: "generate_code",
            description: "Preview or apply additive code generated from a feature document or an explicit Feature:/Inputs:/Outputs:/Acceptance: prompt. Returns status, feature review rows, cited Generate rows, oracle and write receipt. Preview is the default and never writes. Set `write` to apply through the ChangeSet gate. Ambiguous input returns a clarify response. It never deletes code, never overwrites an existing file, and never uses a lossy prose summary.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "document": {"type": "string", "description": "Path to a feature document, relative to `root` or absolute."},
                        "prompt": {"type": "string", "description": "An explicit feature prompt with Feature:, Inputs:, Outputs:, and Acceptance: fields."},
                        "write": {"type": "boolean", "description": "Apply the cited Generate rows through the gate. Default false.", "default": false},
                        "root": root_property()
                    }),
                    &[],
                )
            },
        },
        ToolSpec {
            name: "inspect_media",
            description: "Assess a local image or a short video (advisory, not attested). Images: .jpg/.jpeg/.png; one or two frames max per request — `panels` splits a two-panel strip and `roles` labels it, and composite images with more than two frames refuse. Video: .mp4/.webm up to 4 seconds. Boxes are estimates. Each panel is assessed independently; a comparison question uses the full sheet with the supplied roles. Use for screenshots, renders, and frames; use `ask` for source code or docs.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "path": {"type": "string", "description": "Media path, relative to `root` or the server's working directory."},
                        "question": {"type": "string", "description": "Optional focus question; omit for the default overall/objects/oddities review."},
                        "panels": {"type": "integer", "minimum": 1, "maximum": 2, "description": "For an image, split a contact sheet into at most two frames (1 or 2). More than two frames refuses."},
                        "region": {"type": "string", "description": "Optional focus box `x1,y1,x2,y2` in pixels."},
                        "roles": {"type": "array", "items": {"type": "string"}, "maxItems": 2, "description": "For a two-panel split, one role per panel left to right."},
                        "root": root_property()
                    }),
                    &["path"],
                )
            },
        },
        ToolSpec {
            name: "change",
            description: "One gated mutation over the shared ChangePlan writer. Give `content` (+ `path`) for a whole-file or patch edit, `target` for an optimize rewrite/dead cut, or `document`/`prompt` for generate code. Preview is the default; set `write: true` to apply through the plan transaction. Existing `edit`, `optimize`, and `generate_code` names remain aliases.",
            read_only: true,
            schema: || (
                json!({
                    "path": {"type": "string", "description": "File to write for a whole-file edit; omit for a patch."},
                    "content": {"type": "string", "description": "Whole file or unified patch for an edit."},
                    "goal": {"type": "string", "description": "Optional claim for an edit."},
                    "base": {"type": "string", "description": "Patch base revision."},
                    "suite": {"type": "string", "description": "Optional test command."},
                    "target": {"type": "string", "description": "Optimize target: file, directory, or FILE:FN."},
                    "lossy": {"type": "boolean", "description": "Labelled lossy prose summary for optimize.", "default": false},
                    "document": {"type": "string", "description": "Feature document for generate."},
                    "prompt": {"type": "string", "description": "Explicit Feature: prompt for generate."},
                    "write": {"type": "boolean", "description": "Apply the plan; preview is the default.", "default": false},
                    "root": root_property()
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "verify",
            description: "Verify a persisted receipt or `change-plan/v1` plan: recompute the plan hash, check current file after-images, and report verified or the named mismatch. Read-only.",
            read_only: true,
            schema: || (
                json!({
                    "path": {"type": "string", "description": "Receipt file path."},
                    "json": {"type": "boolean", "description": "Return JSON. Default true.", "default": true},
                    "root": root_property()
                }),
                &["path"],
            ),
        },
        ToolSpec {
            name: "gate",
            description: "Read-only witnessed-change gate over a working diff or a verified applied `change-plan/v1` receipt (`plan`). Reports witnessed/weak/compile or the named refusal.",
            read_only: true,
            schema: || (
                json!({
                    "plan": {"type": "string", "description": "An applied change-plan/v1 receipt path."},
                    "diff": {"type": "string", "description": "Patch file path or `-` for stdin."},
                    "base": {"type": "string", "description": "Base revision for a working diff."},
                    "test": {"type": "string", "description": "Optional suite command."},
                    "json": {"type": "boolean", "description": "Return JSON.", "default": false},
                    "root": root_property()
                }),
                &[],
            ),
        },
        ToolSpec {
            name: "undo",
            description: "Restore the latest session-local plan when its post-plan hashes still match. Version control remains durable recovery; undo is the last-plan safety net.",
            read_only: false,
            schema: || {
                (
                    json!({
                        "session": {"type": "string", "description": "Optional session id; defaults to RHEO_SESSION or `default`."},
                        "root": root_property()
                    }),
                    &[],
                )
            },
        },
    ]
}

fn root_property() -> Value {
    json!({"type": "string", "description": "Workspace root; defaults to the server's current directory."})
}

pub(crate) fn tool_json(spec: &ToolSpec) -> Value {
    let (properties, required) = (spec.schema)();
    json!({
        "name": spec.name,
        "description": spec.description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required
        }
    })
}

pub(crate) fn help_lines() -> Vec<String> {
    tools()
        .into_iter()
        .map(|spec| {
            format!(
                "  rheo {:<14} {} ({})",
                spec.name.replace('_', "-"),
                spec.description.split('.').next().unwrap_or(""),
                if spec.read_only {
                    "read-only"
                } else {
                    "gated write"
                }
            )
        })
        .collect()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_than_two_frames_is_refused_by_name() {
        for panels in [json!(3), json!(4), json!("2x2"), json!("4x4")] {
            let error = parse(
                "inspect_media",
                &json!({"path": "sheet.png", "panels": panels}),
            )
            .expect_err("more than two frames");
            assert!(
                error.contains("one or two frames max per request"),
                "{panels}: {error}"
            );
            let ask = parse(
                "ask",
                &json!({"question": "assess", "source": "sheet.png", "panels": panels}),
            )
            .expect_err("ask panels");
            assert!(
                ask.contains("one or two frames max per request"),
                "{panels}: {ask}"
            );
        }
        assert!(parse("inspect_media", &json!({"path": "strip.png", "panels": 2})).is_ok());
        assert!(parse("inspect_media", &json!({"path": "strip.png", "panels": "2x1"})).is_ok());
    }

    #[test]
    fn media_aliases_resolve_to_inspect_media() {
        for name in ["inspect_media", "read_image", "read_screenshot"] {
            assert_eq!(canonical_name(name), Some("inspect_media"), "{name}");
            let operation = parse(name, &json!({"path": "image.png"})).unwrap();
            assert_eq!(operation.canonical_name(), "inspect_media", "{name}");
        }
    }
}
