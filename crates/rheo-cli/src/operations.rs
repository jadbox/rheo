//! One typed operation registry for the CLI and MCP server.
//!
//! Each capability is declared once: canonical name, aliases, read/write
//! class, MCP tool schema/description, and typed argument parser. MCP calls
//! parse into the same typed request the CLI route uses; the fallback child
//! invocation is built from that typed request, not hand-assembled strings.

use serde_json::{Value, json};
use std::path::PathBuf;

/// An explicit MCP write suite is cancelled after this default limit (one
/// minute, enough for a Rust build); the write still lands and the response
/// carries a stern cancellation warning. `RHEO_MCP_SUITE_TIMEOUT_MS` overrides
/// the limit for tests or a stricter operator.
pub(crate) const MCP_SUITE_TIMEOUT_MS: u64 = 60_000;

pub(crate) fn mcp_suite_timeout_ms() -> u64 {
    std::env::var("RHEO_MCP_SUITE_TIMEOUT_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(MCP_SUITE_TIMEOUT_MS)
}

#[derive(Clone, Debug)]
pub(crate) struct AskArgs {
    pub question: String,
    pub source: Option<String>,
    pub panels: Option<String>,
    pub region: Option<String>,
    pub roles: Option<String>,
    pub root: Option<String>,
    pub session: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct ReadArgs {
    pub path: String,
    pub start_line: Option<usize>,
    pub end_line: Option<usize>,
    pub function: Option<String>,
    pub root: Option<String>,
    pub json: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct GrepArgs {
    pub pattern: String,
    pub path: Option<String>,
    pub regex: bool,
    pub ignore_case: bool,
    pub limit: usize,
    pub context_lines: usize,
    pub root: Option<String>,
    pub json: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct ReviewArgs {
    pub path: String,
    pub mode: String,
    pub function: Option<String>,
    pub root: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct EditArgs {
    pub path: Option<String>,
    pub content: String,
    pub old_string: Option<String>,
    pub new_string: Option<String>,
    pub replace_all: bool,
    pub snapshot_files: Vec<String>,
    pub goal: Option<String>,
    pub intent: Option<String>,
    pub base: Option<String>,
    pub suite: Option<String>,
    pub root: Option<String>,
    pub is_patch: bool,
    pub write: bool,
    pub suggest: bool,
    pub json: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct OptimizeArgs {
    pub target: String,
    pub write: bool,
    pub lossy: bool,
    pub json: bool,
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
pub(crate) struct MoveArgs {
    pub plan: String,
    pub root: Option<String>,
    pub json: bool,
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
    Read(ReadArgs),
    Grep(GrepArgs),
    Review(ReviewArgs),
    Edit(EditArgs),
    Optimize(OptimizeArgs),
    Summarize(SummarizeArgs),
    GenerateCode(GenerateArgs),
    Move(MoveArgs),
    InspectMedia(InspectMediaArgs),
    Undo(UndoArgs),
    Verify(VerifyArgs),
    Gate(GateArgs),
    Help { full: bool },
    Demo { dir: String },
}

impl Operation {
    pub(crate) fn canonical_name(&self) -> &'static str {
        match self {
            Self::Ask(_) => "ask",
            Self::Read(_) => "read",
            Self::Grep(_) => "grep",
            Self::Review(_) => "review",
            Self::Edit(_) => "edit",
            Self::Optimize(_) => "optimize",
            Self::Summarize(_) => "summarize",
            Self::GenerateCode(_) => "generate_code",
            Self::Move(_) => "move",
            Self::InspectMedia(_) => "inspect_media",
            Self::Undo(_) => "undo",
            Self::Verify(_) => "verify",
            Self::Gate(_) => "gate",
            Self::Help { .. } => "rheo-help",
            Self::Demo { .. } => "demo",
        }
    }

    pub(crate) fn root(&self) -> Option<&str> {
        match self {
            Self::Ask(args) => args.root.as_deref(),
            Self::Read(args) => args.root.as_deref(),
            Self::Grep(args) => args.root.as_deref(),
            Self::Review(args) => args.root.as_deref(),
            Self::Edit(args) => args.root.as_deref(),
            Self::Optimize(args) => args.root.as_deref(),
            Self::Summarize(args) => args.root.as_deref(),
            Self::GenerateCode(args) => args.root.as_deref(),
            Self::Move(args) => args.root.as_deref(),
            Self::InspectMedia(args) => args.root.as_deref(),
            Self::Undo(args) => args.root.as_deref(),
            Self::Verify(args) => args.root.as_deref(),
            Self::Gate(args) => args.root.as_deref(),
            Self::Help { .. } => None,
            Self::Demo { .. } => None,
        }
    }

    pub(crate) fn prepare_cli(&self) -> Result<(Vec<String>, Option<PathBuf>), String> {
        if let Self::Edit(args) = self {
            let content = match (&args.old_string, &args.new_string) {
                (Some(old), Some(new)) => {
                    let path = args
                        .path
                        .as_deref()
                        .ok_or_else(|| "`path` is required for an old/new replacement".to_string())?;
                    let source = std::fs::read_to_string(path)
                        .map_err(|error| format!("edit: {path}: {error}"))?;
                    let matches = source.matches(old).count();
                    if matches == 0 {
                        return Err(format!(
                            "old_string was not found in {path}; read the file and retry with the exact current text"
                        ));
                    }
                    if matches > 1 && !args.replace_all {
                        return Err(format!(
                            "old_string matches {matches} times in {path}; include more context or set replace_all:true"
                        ));
                    }
                    if args.replace_all {
                        source.replace(old, new)
                    } else {
                        source.replacen(old, new, 1)
                    }
                }
                _ => args.content.clone(),
            };
            let proposed = content_file(&content)?;
            let cli = if args.is_patch {
                let mut out = vec![
                    "heal".to_string(),
                    "--diff".to_string(),
                    proposed.display().to_string(),
                ];
                if args.write {
                    out.push("--write".to_string());
                } else {
                    out.push("--check".to_string());
                }
                if let Some(goal) = &args.goal {
                    out.push("--goal".to_string());
                    out.push(goal.clone());
                }
                if let Some(intent) = &args.intent {
                    out.push("--intent".to_string());
                    out.push(intent.clone());
                }
                if let Some(base) = &args.base {
                    out.push("--base".to_string());
                    out.push(base.clone());
                }
                if let Some(suite) = &args.suite {
                    out.push("--test".to_string());
                    out.push(suite.clone());
                    out.push("--test-timeout-ms".to_string());
                    out.push(mcp_suite_timeout_ms().to_string());
                }
                out
            } else {
                let path = args.path.clone().unwrap_or_default();
                let mut out = vec![
                    "heal".to_string(),
                    path,
                    "--from".to_string(),
                    proposed.display().to_string(),
                ];
                if args.write {
                    out.push("--write".to_string());
                }
                if let Some(goal) = &args.goal {
                    out.push("--goal".to_string());
                    out.push(goal.clone());
                }
                if let Some(intent) = &args.intent {
                    out.push("--intent".to_string());
                    out.push(intent.clone());
                }
                if let Some(suite) = &args.suite {
                    out.push("--test".to_string());
                    out.push(suite.clone());
                    out.push("--test-timeout-ms".to_string());
                    out.push(mcp_suite_timeout_ms().to_string());
                }
                out
            };
            let mut cli = cli;
            for snapshot in &args.snapshot_files {
                cli.push("--snapshot-file".to_string());
                cli.push(snapshot.clone());
            }
            if args.json {
                cli.push("--json".to_string());
            }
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
            Self::Read(args) => {
                let mut out = vec!["read".to_string(), args.path.clone()];
                if let Some(start) = args.start_line {
                    out.push("--start".to_string());
                    out.push(start.to_string());
                }
                if let Some(end) = args.end_line {
                    out.push("--end".to_string());
                    out.push(end.to_string());
                }
                if let Some(function) = &args.function {
                    out.push("--function".to_string());
                    out.push(function.clone());
                }
                if args.json {
                    out.push("--json".to_string());
                }
                out
            }
            Self::Grep(args) => {
                let mut out = vec!["grep".to_string(), args.pattern.clone()];
                if let Some(path) = &args.path {
                    out.push(path.clone());
                }
                if args.regex {
                    out.push("--regex".to_string());
                }
                if args.ignore_case {
                    out.push("--ignore-case".to_string());
                }
                if args.limit != 50 {
                    out.push("--limit".to_string());
                    out.push(args.limit.to_string());
                }
                if args.context_lines > 0 {
                    out.push("--context".to_string());
                    out.push(args.context_lines.to_string());
                }
                if args.json {
                    out.push("--json".to_string());
                }
                out
            }
            Self::Review(args) => vec!["ask".to_string(), review_question(args)],
            Self::Edit(args) => {
                // Edit content is materialized by `prepare_cli`; this branch
                // keeps the argument shape for inspect/debug callers.
                if args.is_patch {
                    let mut out = vec![
                        "heal".to_string(),
                        "--diff".to_string(),
                        "{content}".to_string(),
                    ];
                    if args.write {
                        out.push("--write".to_string());
                    } else {
                        out.push("--check".to_string());
                    }
                    if let Some(goal) = &args.goal {
                        out.push("--goal".to_string());
                        out.push(goal.clone());
                    }
                    if let Some(intent) = &args.intent {
                        out.push("--intent".to_string());
                        out.push(intent.clone());
                    }
                    if let Some(base) = &args.base {
                        out.push("--base".to_string());
                        out.push(base.clone());
                    }
                    if let Some(suite) = &args.suite {
                        out.push("--test".to_string());
                        out.push(suite.clone());
                        out.push("--test-timeout-ms".to_string());
                        out.push(mcp_suite_timeout_ms().to_string());
                    }
                    out
                } else {
                    let path = args.path.clone().unwrap_or_default();
                    let mut out = vec![
                        "heal".to_string(),
                        path,
                        "--from".to_string(),
                        "{content}".to_string(),
                    ];
                    if args.write {
                        out.push("--write".to_string());
                    }
                    if let Some(goal) = &args.goal {
                        out.push("--goal".to_string());
                        out.push(goal.clone());
                    }
                    if let Some(intent) = &args.intent {
                        out.push("--intent".to_string());
                        out.push(intent.clone());
                    }
                    if let Some(suite) = &args.suite {
                        out.push("--test".to_string());
                        out.push(suite.clone());
                        out.push("--test-timeout-ms".to_string());
                        out.push(mcp_suite_timeout_ms().to_string());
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
                if args.json {
                    out.push("--json".to_string());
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
            Self::Move(args) => {
                let mut out = vec!["move".to_string()];
                if args.json {
                    out.push("--json".to_string());
                }
                out.push(args.plan.clone());
                out
            }
            Self::Help { .. } => vec!["help".to_string()],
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
        "read" => Some("read"),
        "grep" => Some("grep"),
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
        "move" => Some("move"),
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
        "ask" | "rheo_ask" | "rheo-ask" => Some("ask"),
        "read" | "rheo_read" | "rheo-read" => Some("read"),
        "grep" | "rheo_grep" | "rheo-grep" => Some("grep"),
        "review" | "rheo_review" | "rheo-review" | "code_review" => Some("review"),
        "edit" | "rheo_write" | "rheo-edit" => Some("edit"),
        "optimize" | "rheo_optimize" | "rheo-optimize" => Some("optimize"),
        "summarize" | "summarise" | "rheo_summarize" | "rheo_summarise"
        | "rheo-summarize" | "rheo-summarise" => Some("summarize"),
        "generate_code" | "rheo_generate_code" | "rheo-generate-code" => {
            Some("generate_code")
        }
        "move" | "rheo_move" | "rheo-move" => Some("move"),
        "inspect_media" | "inspect" | "rheo_inspect_img" | "rheo_inspect_video"
        | "rheo-inspect-media" | "read_image" | "read_screenshot" => Some("inspect_media"),
        "undo" | "rheo_undo" | "rheo-undo" => Some("undo"),
        "change" | "rheo_change" | "rheo-change" => Some("change"),
        "verify" | "rheo_verify" | "rheo-verify" => Some("verify"),
        "gate" | "rheo_gate" | "rheo-gate" => Some("gate"),
        "rheo-help" | "rheo_help" | "help" => Some("rheo-help"),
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

fn optional_usize(arguments: &Value, key: &str) -> Result<Option<usize>, String> {
    let Some(value) = arguments.get(key) else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    if let Some(number) = value.as_u64() {
        return Ok(Some(number as usize));
    }
    if let Some(text) = value.as_str() {
        return text
            .parse::<usize>()
            .map(Some)
            .map_err(|_| format!("`{key}` expects a non-negative integer, got `{text}`"));
    }
    Err(format!("`{key}` expects a non-negative integer"))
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
    // Content, old_string, and new_string keep trailing newlines and
    // indentation verbatim: trimming them rewrites the file.
    let content_arg = text(arguments, "content").map(str::to_string);
    let old_string = text(arguments, "old_string")
        .or_else(|| text(arguments, "old"))
        .map(str::to_string);
    let new_string = text(arguments, "new_string")
        .or_else(|| text(arguments, "new"))
        .map(str::to_string);
    let replace_all = optional_bool(arguments, "replace_all");
    let snapshot_files = arguments
        .get("snapshot_files")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|row| !row.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let path = optional_text(arguments, "path");
    let base = optional_text(arguments, "base");
    if content_arg.is_some() && (old_string.is_some() || new_string.is_some()) {
        return Err("give `content` (whole file or patch) or `old_string`+`new_string`, not both".to_string());
    }
    if old_string.is_some() != new_string.is_some() {
        return Err("`old_string` and `new_string` must be given together".to_string());
    }
    if old_string.as_deref() == Some("") {
        return Err("`old_string` cannot be empty".to_string());
    }
    if old_string.is_none() && new_string.is_none() && content_arg.is_none() {
        return Err("`content` is required, or give `old_string` and `new_string` with `path`".to_string());
    }
    if (old_string.is_some() || new_string.is_some()) && base.is_some() {
        return Err("`base` applies to a patch; omit it for an old/new replacement".to_string());
    }
    let content = content_arg.unwrap_or_default();
    let is_patch = old_string.is_none()
        && (content.trim_start().starts_with("diff --git ")
            || content
                .lines()
                .next()
                .is_some_and(|line| line.trim_start().starts_with("--- ")));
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
        old_string,
        new_string,
        replace_all,
        snapshot_files,
        goal: optional_text(arguments, "goal"),
        intent: optional_text(arguments, "intent"),
        base,
        suite: optional_text(arguments, "suite"),
        root: optional_text(arguments, "root"),
        is_patch,
        write: true,
        suggest: arguments
            .get("suggest")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        json: false,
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
        let inferred = if probe.get("content").is_some()
            || probe.get("old_string").is_some()
            || probe.get("old").is_some()
            || probe.get("new_string").is_some()
            || probe.get("new").is_some()
        {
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
        if inferred == "edit" {
            let mut edit = parse_edit(arguments)?;
            edit.write = optional_bool(arguments, "write");
            return Ok(Operation::Edit(edit));
        }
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
            session: optional_text(arguments, "session"),
        }),
        "read" => Operation::Read(ReadArgs {
            path: required_text(arguments, "path")
                .or_else(|_| required_text(arguments, "filePath"))?,
            start_line: optional_usize(arguments, "start_line")?,
            end_line: optional_usize(arguments, "end_line")?,
            function: optional_text(arguments, "function"),
            root,
            json: arguments
                .get("json")
                .and_then(Value::as_bool)
                .unwrap_or(true),
        }),
        "grep" => Operation::Grep(GrepArgs {
            pattern: required_text(arguments, "pattern")?,
            path: optional_text(arguments, "path").or_else(|| optional_text(arguments, "directory")),
            regex: optional_bool(arguments, "regex"),
            ignore_case: optional_bool(arguments, "ignore_case"),
            limit: optional_usize(arguments, "limit")?.unwrap_or(50).clamp(1, 200),
            context_lines: optional_usize(arguments, "context_lines")?
                .unwrap_or(0)
                .min(3),
            root,
            json: arguments
                .get("json")
                .and_then(Value::as_bool)
                .unwrap_or(true),
        }),
        "review" => Operation::Review(parse_review(arguments, root)?),
        "edit" => Operation::Edit(parse_edit(arguments)?),
        "optimize" => Operation::Optimize(OptimizeArgs {
            target: optional_text(arguments, "target")
                .or_else(|| optional_text(arguments, "path"))
                .ok_or_else(|| "`target` (or `path`) is required".to_string())?,
            write: optional_bool(arguments, "write"),
            lossy: optional_bool(arguments, "lossy"),
            json: optional_bool(arguments, "json"),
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
        "move" => Operation::Move(MoveArgs {
            plan: optional_text(arguments, "plan")
                .or_else(|| optional_text(arguments, "steps"))
                .ok_or_else(|| "`plan` is required".to_string())?,
            root,
            json: true,
        }),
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
        "rheo-help" => Operation::Help {
            full: optional_bool(arguments, "full"),
        },
        "demo" => Operation::Demo {
            dir: required_text(arguments, "dir")?,
        },
        other => return Err(format!("unknown tool `{other}`")),
    };
    Ok(operation)
}

fn parse_review(arguments: &Value, root: Option<String>) -> Result<ReviewArgs, String> {
    let path = required_text(arguments, "path")?;
    if path.trim().is_empty() {
        return Err("`path` is required".to_string());
    }
    let mode = required_text(arguments, "mode")?.trim().to_ascii_lowercase();
    if !matches!(mode.as_str(), "audit" | "explain" | "check" | "report") {
        return Err(format!(
            "`mode` must be audit, explain, check, or report; got `{mode}`"
        ));
    }
    let function = optional_text(arguments, "function");
    if function.is_some() && !matches!(mode.as_str(), "explain" | "check") {
        return Err(
            "`function` applies to `explain` or `check`; use `audit` or `report` for a whole path"
                .to_string(),
        );
    }
    Ok(ReviewArgs {
        path,
        mode,
        function,
        root,
    })
}

fn review_question(args: &ReviewArgs) -> String {
    let target = match &args.function {
        Some(function) => format!("{}:{function}", args.path),
        None => args.path.clone(),
    };
    format!("{} {target}", args.mode)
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
    if matches!(operation, Operation::Help { .. }) {
        return Ok(InProcessResult {
            code: Ok(std::process::ExitCode::SUCCESS),
            stdout: if matches!(operation, Operation::Help { full: true }) {
                rheo_host::readme_text()
            } else {
                rheo_host::mcp_guide()
            },
            stderr: String::new(),
        });
    }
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
        "ask" | "review" => crate::ask::ask_command(&args),
        "read" => crate::insight::read_command(&args),
        "grep" => crate::insight::grep_command(&args),
        "inspect_media" => crate::image::inspect_media_command(&args),
        "edit" => crate::receipt::heal_command(&args),
        "move" => crate::movement::command(&args),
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
            name: "rheo-help",
            description: "Return the build git hash and a compact MCP operating guide: start with read/grep, use review/ask for contracts and citations, preview with change before write:true. Call once when entering a project. Pass `full:true` for the complete README.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "full": {"type": "boolean", "description": "Return the full README instead of the compact guide. Default false.", "default": false}
                    }),
                    &[],
                )
            },
        },
        ToolSpec {
            name: "read",
            description: "Read a file or directory and return the requested content plus structural insight: code language/outline and function contract, coverage and duplicate findings; document headings and section span; content hashes for `expect_hashes`; and concrete `next` calls. Use this instead of a plain file read when working in Rheo: one call returns the bytes and the context needed to edit safely. Supports a line range or a function name.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "path": {"type": "string", "description": "File or directory path relative to `root`."},
                        "start_line": {"type": "integer", "minimum": 1, "description": "Optional 1-based first line."},
                        "end_line": {"type": "integer", "minimum": 1, "description": "Optional 1-based inclusive last line."},
                        "function": {"type": "string", "description": "Optional function name; returns its full body range and contract/coverage insight."},
                        "root": root_property()
                    }),
                    &["path"],
                )
            },
        },
        ToolSpec {
            name: "grep",
            description: "Search file contents under `root` or a path. Returns matches grouped by file, with enclosing function (range + contract/mechanism) or Markdown section for each match, per-file insight, and concrete `next` read/review calls. Default is fixed-string; set `regex` for regular expressions or `ignore_case` for case folding. Prefer this over a plain grep in Rheo sessions.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "pattern": {"type": "string", "description": "Literal text, or a regular expression when `regex` is true."},
                        "path": {"type": "string", "description": "Optional file or directory scope relative to `root`."},
                        "regex": {"type": "boolean", "description": "Treat `pattern` as a regular expression. Default false.", "default": false},
                        "ignore_case": {"type": "boolean", "description": "Case-insensitive match. Default false.", "default": false},
                        "limit": {"type": "integer", "minimum": 1, "maximum": 200, "description": "Maximum matches per file. Default 50."},
                        "context_lines": {"type": "integer", "minimum": 0, "maximum": 3, "description": "Optional surrounding lines per match. Default 0."},
                        "root": root_property()
                    }),
                    &["pattern"],
                )
            },
        },
        ToolSpec {
            name: "ask",
            description: "Read-only code and prose checks with citations. While coding, use the typed `review` tool (`path`, `mode`, optional `function`) or `ask` with `audit <path>`, `explain <path>[:<fn>]`, `check <path>[:<fn>]`, and `report <dir>`; `check` is round-trip and documented-contract only and never runs tests (use `gate` or the shell suite for tests). It also answers cited document/library questions (report, audit, explain, check, simplify). It never changes the tree. Do not use for arithmetic, general knowledge, or edits; use native tools for edits.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "question": {"type": "string", "description": "The question or command prompt."},
                        "source": {"type": "string", "description": "Optional document or code path; a relative path resolves under `root` or the server's working directory."},
                        "session": {"type": "string", "description": "Optional conversation session key for typed follow-ups; defaults to `default` for this server."},
                        "root": root_property()
                    }),
                    &["question"],
                )
            },
        },
        ToolSpec {
            name: "review",
            description: "Typed read-only code review over the same `ask` prompt surface. `mode` selects `audit` (function inventory), `explain` (one body's contract/mechanism or a file summary), `check` (round-trip fidelity plus documented contract; never runs tests), or `report` (project inventory). `function` narrows `explain` or `check` to one printed body name. Never writes.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "path": {"type": "string", "description": "File, directory, or project path relative to `root` or the current directory."},
                        "mode": {
                            "type": "string",
                            "enum": ["audit", "explain", "check", "report"],
                            "description": "Review mode."
                        },
                        "function": {"type": "string", "description": "Optional body name for `explain` or `check`, as printed by `audit`/`explain`."},
                        "root": root_property()
                    }),
                    &["path", "mode"],
                )
            },
        },
        ToolSpec {
            name: "edit",
            description: "One gated mutation that applies immediately. Give `path` + `content` (whole file), `path` + `old_string` + `new_string` (exact incremental replacement; set `replace_all` for every occurrence), or a unified `git diff` patch in `content` for multi-file changes. Include a short `intent` on writes (free-text metadata; omitted writes record `intent: unset`; `goal` remains the checked claim). `suite` is an optional test command override; omitted, the covering command is derived from the changed files. A suite run over 60s is cancelled and the write still lands with a warning. Use only for a tracked file in a clean tree when a change needs a test that fails on the reverted production; on a dirty tree pass `snapshot_files` listing the working files to overlay into the gate worktree (labelled non-clean), and for new/untracked scaffolding use native writes and the suite, then commit first. To preview before applying, call `change` with the same arguments and `write: false` (its default): a whole file shows the diff and planned red-before, a patch runs the read-only gate check. After a successful code write `suggest` (default true) appends change-anchored read-only hints (rewrite, duplicate group, contract finding, coverage) as structured candidates with ids, diffs, and hash-guarded apply arguments; it never applies them. `expect_hashes` refuses a stale hint before writing. Rheo keeps an undo backup, runs the covering test, reverts the production, and refuses unless the test discriminates the change (red-before); a contradiction or a frozen path also refuses. Returns written or refused with a receipt, actual backup directory, the exact oracle command/cwd/staging, and restore command.",
            read_only: false,
            schema: || {
                (
                    json!({
                        "path": {"type": "string", "description": "The file to write; omit for a patch."},
                        "content": {"type": "string", "description": "The whole file, or a unified patch. Use `old_string`/`new_string` instead for an incremental single-file edit."},
                        "old_string": {"type": "string", "description": "Exact existing text to replace; requires `path` and `new_string`. Must be unique unless `replace_all` is true."},
                        "new_string": {"type": "string", "description": "Replacement text for `old_string`."},
                        "replace_all": {"type": "boolean", "description": "Replace every occurrence of `old_string` instead of requiring one. Default false.", "default": false},
                        "snapshot_files": {"type": "array", "items": {"type": "string"}, "description": "Explicit working-tree file paths (relative to root) to overlay from a dirty tree into the detached gate worktree. Required to apply on a dirty tree; the receipt is labelled non-clean."},
                        "intent": {"type": "string", "description": "Short summary of what and why; recommended metadata recorded in output/receipt. Omitted writes record `intent: unset`."},
                        "goal": {"type": "string", "description": "Optional checked claim in Rheo grammar (for example `returns the sum of values`); free-form prose may remain unread."},
                        "base": {"type": "string", "description": "For a patch, the clean git revision to apply against (default HEAD)."},
                        "suite": {"type": "string", "description": "Optional verification command override, e.g. `cargo test --features v7`; the derived command is used for code when omitted, and prose/structured writes run it as their oracle. A run over 60s is cancelled and the write still lands with a warning."},
                        "suggest": {"type": "boolean", "description": "After a successful code write, append change-anchored read-only hints. Default true.", "default": true},
                        "expect_hashes": {"type": "object", "additionalProperties": {"type": "string"}, "description": "Optional `path[:function]` / `path#section` / `path:claim@line` -> digest map; a changed hash refuses the operation as stale_hint before writing."},
                        "root": root_property()
                    }),
                    &[],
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
                        "target": {"type": "string", "description": "A file, directory, `FILE:FN`, or `fn NAME in FILE` (`path` is accepted as an alias)."},
                        "path": {"type": "string", "description": "Alias for `target`."},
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
            description: "Read-only quick digest: for a code file, one line per function (arguments, return, mechanism); for a document, the labelled lossy condensation with reduction. Never writes and never calls a lossy read sound. Use `ask` when the answer needs cited evidence or contract checks.",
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
            name: "move",
            description: "One bounded compound movement transaction: parse typed steps separated by `;` or newline (max 8): `answer <question>`, `write <path> [goal \"...\"] with \"<content>\"`, `generate <feature|document> into <dir>`, `fix <reproduction>`, `verify <command>`. Per-step gates run under one exact workspace snapshot; any failure restores every earlier mutation byte-for-byte. Emits one linked receipt/outcome chain and replays an unchanged applied movement idempotently, refusing a stale workspace.",
            read_only: false,
            schema: || {
                (
                    json!({
                        "plan": {"type": "string", "description": "Typed steps separated by `;` or newline (max 8)."},
                        "root": root_property()
                    }),
                    &["plan"],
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
            description: "One gated mutation over the shared ChangePlan writer. Give `content` (+ `path`) for a whole-file or patch edit, `old_string`+`new_string` (+ `path`) for an exact incremental replacement, `target` for an optimize rewrite/dead cut, or `document`/`prompt` for generate code. On a dirty tree, pass `snapshot_files` listing the working files to overlay into the gate worktree; the receipt is labelled non-clean. Include a short `intent` on writes (free-text metadata; omitted writes record `intent: unset`; `goal` remains the checked claim). For edits, `suite` is an optional test command override; a suite run over 60s is cancelled and the write still lands with a warning. Preview is the default; set `write: true` to apply through the plan transaction. After a successful code write `suggest` (default true) appends change-anchored read-only hints (rewrite, duplicate group, contract finding, coverage) with hash-guarded apply arguments. `expect_hashes` refuses stale hints before writing. Existing `edit`, `optimize`, and `generate_code` names remain aliases.",
            read_only: true,
            schema: || (
                json!({
                    "path": {"type": "string", "description": "File to write for a whole-file edit; omit for a patch."},
                    "content": {"type": "string", "description": "Whole file or unified patch for an edit."},
                    "old_string": {"type": "string", "description": "Exact existing text to replace; requires `path` and `new_string`."},
                    "new_string": {"type": "string", "description": "Replacement text for `old_string`."},
                    "replace_all": {"type": "boolean", "description": "Replace every occurrence of `old_string`. Default false.", "default": false},
                    "snapshot_files": {"type": "array", "items": {"type": "string"}, "description": "Explicit working-tree files to overlay from a dirty tree into the gate worktree; required to apply on a dirty tree."},
                    "intent": {"type": "string", "description": "Short summary of what and why; recommended metadata recorded in output/receipt."},
                    "goal": {"type": "string", "description": "Optional checked claim in Rheo grammar (for example `returns the sum of values`); free-form prose may remain unread."},
                    "suggest": {"type": "boolean", "description": "After a successful code write, append change-anchored read-only hints. Default true.", "default": true},
                    "expect_hashes": {"type": "object", "additionalProperties": {"type": "string"}, "description": "Optional `path[:function]` / `path#section` / `path:claim@line` -> digest map; a changed hash refuses before writing."},
                    "base": {"type": "string", "description": "Patch base revision."},
                    "suite": {"type": "string", "description": "Optional verification command override; the derived command is used for code when omitted, and prose/structured writes run it as their oracle. A run over 60s is cancelled and the write still lands with a warning."},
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
    fn hyphenated_tool_aliases_resolve_to_their_operations() {
        for (alias, canonical) in [
            ("rheo-ask", "ask"),
            ("rheo-review", "review"),
            ("rheo_review", "review"),
            ("code_review", "review"),
            ("rheo-edit", "edit"),
            ("rheo-optimize", "optimize"),
            ("rheo-summarize", "summarize"),
            ("rheo-generate-code", "generate_code"),
            ("rheo-inspect-media", "inspect_media"),
            ("rheo-change", "change"),
            ("rheo-undo", "undo"),
            ("rheo-verify", "verify"),
            ("rheo-gate", "gate"),
            ("rheo-help", "rheo-help"),
            ("rheo_help", "rheo-help"),
        ] {
            assert_eq!(canonical_name(alias), Some(canonical), "{alias}");
        }
        let help = parse("rheo-help", &json!({})).expect("help");
        assert_eq!(help.canonical_name(), "rheo-help");
        assert_eq!(
            parse("rheo-ask", &json!({"question": "audit src/lib.rs"}))
                .expect("ask alias")
                .canonical_name(),
            "ask"
        );
    }

    #[test]
    fn mcp_write_forwards_a_suite_override() {
        let args = json!({
            "path": "src/lib.rs",
            "content": "fn f() {}",
            "suite": "cargo test --workspace"
        });
        let op = parse("edit", &args).expect("edit");
        let Operation::Edit(edit) = &op else {
            panic!("edit operation");
        };
        assert_eq!(edit.suite.as_deref(), Some("cargo test --workspace"));
        let (cli, cleanup) = op.prepare_cli().expect("edit cli");
        assert!(
            cli.windows(2)
                .any(|pair| pair[0] == "--test" && pair[1] == "cargo test --workspace"),
            "{cli:?}"
        );
        assert!(
            cli.windows(2).any(|pair| {
                pair[0] == "--test-timeout-ms" && pair[1] == MCP_SUITE_TIMEOUT_MS.to_string()
            }),
            "{cli:?}"
        );
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let patch = json!({
            "content": "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-a\n+b\n",
            "suite": "cargo test --features v7",
            "write": true
        });
        let op = parse("change", &patch).expect("patch change");
        let (cli, cleanup) = op.prepare_cli().expect("patch cli");
        assert!(
            cli.windows(2)
                .any(|pair| pair[0] == "--test" && pair[1] == "cargo test --features v7"),
            "{cli:?}"
        );
        assert!(
            cli.windows(2).any(|pair| {
                pair[0] == "--test-timeout-ms" && pair[1] == MCP_SUITE_TIMEOUT_MS.to_string()
            }),
            "{cli:?}"
        );
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn change_previews_an_edit_unless_write_is_true() {
        let args = json!({"path": "src/lib.rs", "content": "fn f() {}"});
        let preview = parse("change", &args).expect("change preview");
        assert_eq!(preview.canonical_name(), "edit");
        let (cli, cleanup) = preview.prepare_cli().expect("preview cli");
        assert!(
            !cli.contains(&"--write".to_string()),
            "change preview must not write: {cli:?}"
        );
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let explicit = parse("change", &json!({"path": "src/lib.rs", "content": "fn f() {}", "write": true}))
            .expect("change write");
        let (cli, cleanup) = explicit.prepare_cli().expect("write cli");
        assert!(cli.contains(&"--write".to_string()), "{cli:?}");
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let direct = parse("edit", &args).expect("edit");
        let (cli, cleanup) = direct.prepare_cli().expect("edit cli");
        assert!(cli.contains(&"--write".to_string()), "{cli:?}");
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let with_intent = parse(
            "change",
            &json!({"path": "src/lib.rs", "content": "fn f() {}", "intent": "add f"}),
        )
        .expect("intent");
        let (cli, cleanup) = with_intent.prepare_cli().expect("intent cli");
        assert!(
            cli.windows(2)
                .any(|pair| pair[0] == "--intent" && pair[1] == "add f"),
            "{cli:?}"
        );
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let patch = json!({"content": "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-a\n+b\n"});
        let preview = parse("change", &patch).expect("patch preview");
        let (cli, cleanup) = preview.prepare_cli().expect("patch preview cli");
        assert!(cli.contains(&"--check".to_string()), "{cli:?}");
        assert!(!cli.contains(&"--write".to_string()), "{cli:?}");
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let write = parse("change", &json!({"content": "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-a\n+b\n", "write": true}))
            .expect("patch write");
        let (cli, cleanup) = write.prepare_cli().expect("patch write cli");
        assert!(cli.contains(&"--write".to_string()), "{cli:?}");
        assert!(!cli.contains(&"--check".to_string()), "{cli:?}");
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn incremental_edit_materializes_unique_old_new_and_forwards_snapshot_files() {
        let dir = std::env::temp_dir().join(format!("rheo-op-oldnew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("lib.rs");
        std::fs::write(&file, "fn a() {}\nfn b() {}\n").expect("write");
        let path = file.display().to_string();
        let args = json!({
            "path": path,
            "old_string": "fn b() {}",
            "new_string": "fn b() { let x = 1; }",
            "snapshot_files": ["lib.rs"],
            "write": true
        });
        let op = parse("change", &args).expect("change old/new");
        let Operation::Edit(edit) = &op else {
            panic!("edit operation");
        };
        assert!(edit.snapshot_files == vec!["lib.rs".to_string()]);
        let (cli, cleanup) = op.prepare_cli().expect("old/new cli");
        assert!(cli.contains(&"--write".to_string()), "{cli:?}");
        assert!(
            cli.windows(2)
                .any(|pair| pair[0] == "--snapshot-file" && pair[1] == "lib.rs"),
            "{cli:?}"
        );
        let proposed = cli
            .windows(2)
            .find_map(|pair| (pair[0] == "--from").then(|| pair[1].clone()))
            .expect("from temp");
        assert_eq!(
            std::fs::read_to_string(&proposed).expect("proposed"),
            "fn a() {}\nfn b() { let x = 1; }\n"
        );
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        std::fs::write(&file, "a a").expect("ambiguous");
        let ambiguous = parse(
            "change",
            &json!({"path": path, "old_string": "a", "new_string": "b"}),
        )
        .expect("parse ambiguous");
        let error = ambiguous.prepare_cli().expect_err("ambiguous replacement");
        assert!(error.contains("matches 2 times"), "{error}");
        let all = parse(
            "change",
            &json!({"path": path, "old_string": "a", "new_string": "b", "replace_all": true}),
        )
        .expect("replace all");
        let (cli, cleanup) = all.prepare_cli().expect("replace all cli");
        let proposed = cli
            .windows(2)
            .find_map(|pair| (pair[0] == "--from").then(|| pair[1].clone()))
            .expect("from temp");
        assert_eq!(std::fs::read_to_string(&proposed).expect("proposed"), "b b");
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn review_modes_build_the_typed_ask_prompt() {
        for (arguments, expected) in [
            (json!({"path": "src/lib.rs", "mode": "audit"}), "audit src/lib.rs"),
            (
                json!({"path": "src/lib.rs", "mode": "explain", "function": "count"}),
                "explain src/lib.rs:count",
            ),
            (
                json!({"path": "src/lib.rs", "mode": "check", "function": "count"}),
                "check src/lib.rs:count",
            ),
            (json!({"path": ".", "mode": "report"}), "report ."),
        ] {
            let operation = parse("review", &arguments).expect("review");
            assert_eq!(operation.canonical_name(), "review");
            assert_eq!(
                operation.cli_args(),
                vec!["ask".to_string(), expected.to_string()]
            );
        }
        let bad_mode = parse("review", &json!({"path": "src/lib.rs", "mode": "bogus"}))
            .expect_err("bad mode");
        assert!(bad_mode.contains("mode"), "{bad_mode}");
        let bad_function = parse(
            "review",
            &json!({"path": "src/lib.rs", "mode": "audit", "function": "count"}),
        )
        .expect_err("function with audit");
        assert!(bad_function.contains("function"), "{bad_function}");
    }

    #[test]
    fn media_aliases_resolve_to_inspect_media() {
        for name in ["inspect_media", "read_image", "read_screenshot"] {
            assert_eq!(canonical_name(name), Some("inspect_media"), "{name}");
            let operation = parse(name, &json!({"path": "image.png"})).unwrap();
            assert_eq!(operation.canonical_name(), "inspect_media", "{name}");
        }
    }

    #[test]
    fn optimize_accepts_path_as_alias_for_target() {
        let operation = parse("optimize", &json!({"path": "src/lib.rs"})).expect("optimize");
        assert_eq!(operation.canonical_name(), "optimize");
        assert_eq!(operation.cli_args(), vec!["optimize", "src/lib.rs"]);
    }
}
