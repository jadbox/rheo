//! One typed operation registry for the CLI and MCP server.
//!
//! Each capability is declared once: canonical name, aliases, read/write
//! class, MCP tool schema/description, and typed argument parser. MCP calls
//! parse into the same typed request the CLI route uses; the fallback child
//! invocation is built from that typed request, not hand-assembled strings.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// An explicit MCP write suite is cancelled after this default limit per
/// witness run (red-before and after, three minutes each, enough for a Rust
/// compile/test pair); the write still lands and the response carries a stern
/// cancellation warning. `RHEO_MCP_SUITE_TIMEOUT_MS` overrides the limit.
pub(crate) const MCP_SUITE_TIMEOUT_MS: u64 = 180_000;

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
    pub meta_only: bool,
    pub reads: Vec<rheo_host::insight::ReadBatchItem>,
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
    pub max_total_matches: usize,
    pub context_lines: usize,
    pub greps: Vec<rheo_host::insight::GrepBatchItem>,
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
    pub symbol: Option<String>,
    pub content: String,
    pub old_string: Option<String>,
    pub new_string: Option<String>,
    pub replace_all: bool,
    pub snapshot_files: Vec<String>,
    pub goal: Option<String>,
    pub intent: Option<String>,
    pub base: Option<String>,
    pub suite: Option<String>,
    pub red_before: String,
    pub root: Option<String>,
    pub edits: Vec<EditOp>,
    pub create: bool,
    pub is_patch: bool,
    pub write: bool,
    pub suggest: bool,
    pub json: bool,
}

/// One item in a multi-file `change` transaction.
#[derive(Clone, Debug)]
pub(crate) struct EditOp {
    pub path: String,
    pub symbol: Option<String>,
    pub content: Option<String>,
    pub old_string: Option<String>,
    pub new_string: Option<String>,
    pub replace_all: bool,
    pub create: bool,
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
    pub paths: Vec<String>,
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
    pub receipt: Option<String>,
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
    InspectImage(InspectMediaArgs),
    InspectVideo(InspectMediaArgs),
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
            Self::InspectImage(_) => "inspect_image",
            Self::InspectVideo(_) => "inspect_video",
            Self::Undo(_) => "undo",
            Self::Verify(_) => "verify",
            Self::Gate(_) => "gate",
            Self::Help { .. } => "help",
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
            Self::InspectImage(args) | Self::InspectVideo(args) => args.root.as_deref(),
            Self::Undo(args) => args.root.as_deref(),
            Self::Verify(args) => args.root.as_deref(),
            Self::Gate(args) => args.root.as_deref(),
            Self::Help { .. } => None,
            Self::Demo { .. } => None,
        }
    }

    pub(crate) fn prepare_cli(&self) -> Result<(Vec<String>, Option<PathBuf>), String> {
        let cwd = std::env::current_dir().map_err(|error| format!("edit: cwd: {error}"))?;
        self.prepare_cli_at(&cwd, false)
    }

    fn prepare_cli_at(
        &self,
        base_dir: &Path,
        absolute: bool,
    ) -> Result<(Vec<String>, Option<PathBuf>), String> {
        if let Self::Edit(args) = self {
            let prepared = prepare_edit_at(args, base_dir)?;
            let proposed = content_file(&prepared.content)?;
            let include_root = !args.edits.is_empty() || absolute;
            let cli = edit_cli(&prepared, &proposed, include_root);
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
                if !args.reads.is_empty() {
                    let batch_json = serde_json::to_string(&args.reads).unwrap_or_default();
                    let mut out = vec!["read".to_string(), "--batch-json".to_string(), batch_json];
                    if args.json {
                        out.push("--json".to_string());
                    }
                    return out;
                }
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
                if args.meta_only {
                    out.push("--meta-only".to_string());
                }
                if args.json {
                    out.push("--json".to_string());
                }
                out
            }
            Self::Grep(args) => {
                if !args.greps.is_empty() {
                    let batch_json = serde_json::to_string(&args.greps).unwrap_or_default();
                    let mut out = vec!["grep".to_string(), "--batch-json".to_string(), batch_json];
                    if args.json {
                        out.push("--json".to_string());
                    }
                    return out;
                }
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
                if args.max_total_matches != rheo_host::insight::DEFAULT_MAX_TOTAL_MATCHES {
                    out.push("--max-total".to_string());
                    out.push(args.max_total_matches.to_string());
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
            Self::InspectImage(args) | Self::InspectVideo(args) => {
                let image = matches!(self, Self::InspectImage(_));
                let mut out = vec!["inspect-media".to_string()];
                out.extend(args.paths.iter().cloned());
                if let Some(question) = &args.question {
                    out.push(question.clone());
                }
                if image {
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
                if let Some(receipt) = &args.receipt {
                    out.push("--receipt".to_string());
                    out.push(receipt.clone());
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
        "ask" | "rheo_ask" | "rheo-ask" | "agent_task" | "rheo_agent_task" | "rheo-agent-task" => {
            Some("ask")
        }
        "read" | "rheo_read" | "rheo-read" => Some("read"),
        "grep" | "rheo_grep" | "rheo-grep" => Some("grep"),
        "review" | "rheo_review" | "rheo-review" | "code_review" => Some("review"),
        "edit" | "rheo-edit" => Some("edit"),
        "optimize" | "rheo_optimize" | "rheo-optimize" => Some("optimize"),
        "summarize" | "summarise" | "rheo_summarize" | "rheo_summarise" | "rheo-summarize"
        | "rheo-summarise" => Some("summarize"),
        "generate_code" | "rheo_generate_code" | "rheo-generate-code" => Some("generate_code"),
        "move" | "rheo_move" | "rheo-move" => Some("move"),
        "inspect_media" | "inspect" | "rheo-inspect-media" => Some("inspect_media"),
        "inspect_image" | "rheo_inspect_image" | "rheo-inspect-image" | "inspect_img"
        | "rheo_inspect_img" | "read_image" | "read_screenshot" => Some("inspect_image"),
        "inspect_video" | "rheo_inspect_video" | "rheo-inspect-video" => Some("inspect_video"),
        "undo" | "rheo_undo" | "rheo-undo" => Some("undo"),
        "change" | "write" | "rheo_change" | "rheo-change" | "rheo_write" | "rheo-write" => {
            Some("change")
        }
        "verify" | "rheo_verify" | "rheo-verify" => Some("verify"),
        "gate" | "rheo_gate" | "rheo-gate" => Some("gate"),
        "help" | "rheo-help" | "rheo_help" => Some("help"),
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
    let Some(value) = arguments.get("panels") else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let text = match value {
        Value::Number(number) => number.as_u64().map(|number| number.to_string()),
        Value::String(text) => Some(
            text.trim()
                .trim_matches(|ch| matches!(ch, '"' | '\'' | '`'))
                .trim()
                .to_string(),
        ),
        _ => None,
    };
    let Some(text) = text.filter(|text| !text.is_empty()) else {
        return Err(format!(
            "{}: `panels` got {value} (use {})",
            crate::image::panel_limit(),
            crate::image::panel_choices()
        ));
    };
    crate::image::parse_panel_grid(&text)?;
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
        .take(3)
        .collect();
    (!roles.is_empty()).then(|| roles.join(","))
}

fn is_video_path(path: &str) -> bool {
    matches!(
        Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("mp4" | "webm")
    )
}

fn is_image_path(path: &str) -> bool {
    matches!(
        Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("jpg" | "jpeg" | "png")
    )
}

fn inspect_argument_paths(arguments: &Value) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    if let Some(value) = arguments.get("paths").filter(|value| !value.is_null()) {
        let rows = value
            .as_array()
            .ok_or_else(|| "`paths` must be an array of image paths".to_string())?;
        for row in rows {
            let path = row
                .as_str()
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .ok_or_else(|| "`paths` entries must be non-empty strings".to_string())?;
            paths.push(path.to_string());
        }
    }
    if let Some(path) = optional_text(arguments, "path") {
        if !paths.is_empty() {
            return Err("pass either `path` or `paths`, not both".to_string());
        }
        paths.push(path);
    }
    if paths.is_empty() {
        return Err("`path` or `paths` is required".to_string());
    }
    Ok(paths)
}

fn parse_inspect(
    arguments: &Value,
    root: Option<String>,
    video: bool,
) -> Result<InspectMediaArgs, String> {
    let paths = inspect_argument_paths(arguments)?;
    if video {
        if paths.len() > 1 {
            return Err("`inspect_video` accepts one video path per call".to_string());
        }
        let path = &paths[0];
        if !is_video_path(path) {
            return Err(if is_image_path(path) {
                format!("`inspect_video` accepts .mp4/.webm; use `inspect_image` for `{path}`")
            } else {
                format!("`inspect_video` supports .mp4 and .webm; `{path}` is not one")
            });
        }
        if arguments
            .get("panels")
            .is_some_and(|value| !value.is_null())
        {
            return Err("`panels` belongs to `inspect_image`, not `inspect_video`".to_string());
        }
        if arguments.get("roles").is_some_and(|value| !value.is_null()) {
            return Err("`roles` belongs to `inspect_image`, not `inspect_video`".to_string());
        }
        return Ok(InspectMediaArgs {
            paths,
            question: optional_text(arguments, "question"),
            panels: None,
            region: optional_text(arguments, "region"),
            roles: None,
            root,
        });
    }
    for path in &paths {
        if is_video_path(path) {
            return Err(format!(
                "`inspect_image` accepts .jpg/.jpeg/.png; use `inspect_video` for `{path}`"
            ));
        }
        if !is_image_path(path) {
            return Err(format!(
                "`inspect_image` supports .jpg, .jpeg, and .png; `{path}` is not one"
            ));
        }
    }
    if paths.len() > crate::image::MAX_FRAMES_PER_REQUEST {
        return Err(
            "Rheo image review accepts at most 3 images per call; pass 2-3 image paths or use one single-strip image with `panels` (1, 2x1, 1x2, 3x1, or 1x3)"
                .to_string(),
        );
    }
    let panels = optional_panels(arguments)?;
    if paths.len() > 1 && panels.is_some() {
        return Err(
            "`panels` is for one composite image; pass separate images with `paths` without `panels`"
                .to_string(),
        );
    }
    Ok(InspectMediaArgs {
        paths,
        question: optional_text(arguments, "question"),
        panels,
        region: optional_text(arguments, "region"),
        roles: optional_roles(arguments),
        root,
    })
}

fn parse_snapshot_files(arguments: &Value) -> Vec<String> {
    arguments
        .get("snapshot_files")
        .or_else(|| arguments.get("snapshotFiles"))
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|row| !row.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

fn parse_red_before(arguments: &Value) -> Result<String, String> {
    let red_before = optional_text(arguments, "red_before")
        .or_else(|| optional_text(arguments, "redBefore"))
        .unwrap_or_else(|| "optional".to_string())
        .trim()
        .to_ascii_lowercase();
    if !matches!(red_before.as_str(), "optional" | "required") {
        return Err(format!(
            "`red_before` must be optional or required; got `{red_before}`"
        ));
    }
    Ok(red_before)
}

fn parse_edit_op(value: &Value, index: usize) -> Result<EditOp, String> {
    let label = format!("edits[{index}]");
    let object = value
        .as_object()
        .ok_or_else(|| format!("{label} must be an object"))?;
    let path = optional_text(value, "path")
        .or_else(|| optional_text(value, "filePath"))
        .ok_or_else(|| format!("{label}: `path` is required"))?;
    let symbol = optional_text(value, "symbol")
        .map(|symbol| symbol.trim().to_string())
        .filter(|symbol| !symbol.is_empty());
    let content = object
        .get("content")
        .and_then(Value::as_str)
        .map(str::to_string);
    let old_string = object
        .get("old_string")
        .or_else(|| object.get("oldString"))
        .or_else(|| object.get("old"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let new_string = object
        .get("new_string")
        .or_else(|| object.get("newString"))
        .or_else(|| object.get("new"))
        .and_then(Value::as_str)
        .map(str::to_string);
    let create = optional_bool(value, "create");
    let replace_all = optional_bool(value, "replace_all") || optional_bool(value, "replaceAll");
    if content.is_some() && (old_string.is_some() || new_string.is_some()) {
        return Err(format!(
            "{label}: give `content` or `old_string`+`new_string`, not both"
        ));
    }
    if old_string.is_some() != new_string.is_some() {
        return Err(format!(
            "{label}: `old_string` and `new_string` must be given together{}",
            if symbol.is_some() {
                " (or give `content` with `symbol` to replace the whole symbol)"
            } else {
                ""
            }
        ));
    }
    if old_string.as_deref() == Some("") {
        return Err(format!("{label}: `old_string` cannot be empty"));
    }
    if old_string.is_none() && new_string.is_none() && content.is_none() {
        return Err(format!(
            "{label}: `content` is required, or give `old_string` and `new_string`"
        ));
    }
    if create && (old_string.is_some() || symbol.is_some()) {
        return Err(format!(
            "{label}: `create` applies to a whole-file `content` edit"
        ));
    }
    Ok(EditOp {
        path,
        symbol,
        content,
        old_string,
        new_string,
        replace_all,
        create,
    })
}

fn parse_edit(arguments: &Value) -> Result<EditArgs, String> {
    let edits = match arguments.get("edits") {
        None => Vec::new(),
        Some(Value::Array(rows)) => {
            if rows.is_empty() {
                return Err("`edits` cannot be empty".to_string());
            }
            for key in [
                "path",
                "filePath",
                "content",
                "old_string",
                "oldString",
                "old",
                "new_string",
                "newString",
                "new",
            ] {
                if arguments.get(key).is_some() {
                    return Err(format!("give `edits` or top-level `{key}`, not both"));
                }
            }
            rows.iter()
                .enumerate()
                .map(|(index, row)| parse_edit_op(row, index))
                .collect::<Result<Vec<_>, _>>()?
        }
        Some(_) => return Err("`edits` must be an array of edit objects".to_string()),
    };
    if !edits.is_empty() {
        return Ok(EditArgs {
            path: None,
            symbol: None,
            content: String::new(),
            old_string: None,
            new_string: None,
            replace_all: false,
            snapshot_files: parse_snapshot_files(arguments),
            goal: optional_text(arguments, "goal"),
            intent: optional_text(arguments, "intent"),
            base: optional_text(arguments, "base"),
            suite: optional_text(arguments, "suite"),
            red_before: parse_red_before(arguments)?,
            root: optional_text(arguments, "root"),
            edits,
            create: false,
            is_patch: false,
            write: true,
            suggest: arguments
                .get("suggest")
                .and_then(Value::as_bool)
                .unwrap_or(true),
            json: false,
        });
    }
    // Content, old_string, and new_string keep trailing newlines and
    // indentation verbatim: trimming them rewrites the file.
    let content_arg = text(arguments, "content").map(str::to_string);
    let old_string = text(arguments, "old_string")
        .or_else(|| text(arguments, "oldString"))
        .or_else(|| text(arguments, "old"))
        .map(str::to_string);
    let new_string = text(arguments, "new_string")
        .or_else(|| text(arguments, "newString"))
        .or_else(|| text(arguments, "new"))
        .map(str::to_string);
    let replace_all =
        optional_bool(arguments, "replace_all") || optional_bool(arguments, "replaceAll");
    let create = optional_bool(arguments, "create");
    let snapshot_files = parse_snapshot_files(arguments);
    let base = optional_text(arguments, "base");
    let raw_symbol = optional_text(arguments, "symbol")
        .map(|symbol| symbol.trim().to_string())
        .filter(|symbol| !symbol.is_empty());
    let mut path =
        optional_text(arguments, "path").or_else(|| optional_text(arguments, "filePath"));
    let symbol = match raw_symbol {
        Some(raw) => {
            if let Some((file, name)) = raw.split_once("::").filter(|(file, name)| {
                !file.is_empty() && !name.is_empty() && (file.contains('/') || file.contains('.'))
            }) {
                if let Some(given) = &path
                    && given != file
                {
                    return Err(format!(
                        "`path` `{given}` and `symbol` path `{file}` disagree; pass one path"
                    ));
                }
                path.get_or_insert_with(|| file.to_string());
                Some(name.to_string())
            } else {
                Some(raw)
            }
        }
        None => None,
    };
    if symbol.is_some() && path.is_none() {
        return Err("`symbol` needs `path`, or use `path::symbol`".to_string());
    }
    if content_arg.is_some() && (old_string.is_some() || new_string.is_some()) {
        return Err("give `content` (whole file, patch, or symbol replacement) or `old_string`+`new_string`, not both".to_string());
    }
    if old_string.is_some() != new_string.is_some() {
        return Err(format!(
            "`old_string` and `new_string` must be given together{}",
            if symbol.is_some() {
                " (or give `content` with `symbol` to replace the whole symbol)"
            } else {
                ""
            }
        ));
    }
    if old_string.as_deref() == Some("") {
        return Err("`old_string` cannot be empty".to_string());
    }
    if old_string.is_none() && new_string.is_none() && content_arg.is_none() {
        return Err("`content` is required, or give `old_string` and `new_string` with `path`, or give `edits`".to_string());
    }
    if create && (old_string.is_some() || symbol.is_some()) {
        return Err(
            "`create` applies to a whole-file write; omit old_string/new_string/symbol".to_string(),
        );
    }
    if (old_string.is_some() || new_string.is_some() || symbol.is_some()) && base.is_some() {
        return Err(
            "`base` applies to a patch; omit it for an old/new or symbol replacement".to_string(),
        );
    }
    let red_before = parse_red_before(arguments)?;
    let content = content_arg.unwrap_or_default();
    let is_patch = symbol.is_none()
        && old_string.is_none()
        && (content.trim_start().starts_with("diff --git ")
            || content
                .lines()
                .next()
                .is_some_and(|line| line.trim_start().starts_with("--- ")));
    if is_patch {
        if create {
            return Err("`create` applies to a whole-file write, not a patch".to_string());
        }
        // A patch names its own files; a redundant `path` is ignored.
    } else {
        if base.is_some() {
            return Err("`base` applies to a patch; omit it for a whole-file write".to_string());
        }
        if path.is_none() {
            return Err(if create {
                "`path` is required for a whole-file write; `create: true` needs the target path (or use `edits:[{path, content, create: true}]` for multiple files)".to_string()
            } else {
                "`path` is required for a whole-file write".to_string()
            });
        }
    }
    Ok(EditArgs {
        path,
        symbol,
        content,
        old_string,
        new_string,
        replace_all,
        snapshot_files,
        goal: optional_text(arguments, "goal"),
        intent: optional_text(arguments, "intent"),
        base,
        suite: optional_text(arguments, "suite"),
        red_before,
        root: optional_text(arguments, "root"),
        edits: Vec::new(),
        create,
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
            || probe.get("oldString").is_some()
            || probe.get("old").is_some()
            || probe.get("new_string").is_some()
            || probe.get("newString").is_some()
            || probe.get("new").is_some()
            || probe.get("symbol").is_some()
            || probe.get("edits").is_some()
        {
            "edit"
        } else if probe.get("document").is_some() || probe.get("prompt").is_some() {
            "generate_code"
        } else if probe.get("target").is_some() {
            "optimize"
        } else {
            return Err(
                "`change` needs `content` (whole file, patch, or symbol replacement), `symbol`, `old_string`+`new_string`, or `edits`; use `optimize` or `generate_code` for their writes"
                    .to_string(),
            );
        };
        if inferred == "edit" {
            let mut edit = parse_edit(arguments)?;
            // Legacy `rheo_write` callers omitted `write` and expected a direct
            // write; keep that default while honoring an explicit `write:false`.
            edit.write = if name == "rheo_write" {
                arguments
                    .get("write")
                    .and_then(Value::as_bool)
                    .unwrap_or(true)
            } else {
                optional_bool(arguments, "write")
            };
            return Ok(Operation::Edit(edit));
        }
        return parse(inferred, arguments);
    }
    let operation = match canonical {
        "ask" => Operation::Ask(AskArgs {
            question: optional_text(arguments, "question")
                .or_else(|| optional_text(arguments, "task"))
                .or_else(|| optional_text(arguments, "prompt"))
                .ok_or_else(|| "`question` (or `task`) is required".to_string())?,
            source: optional_text(arguments, "source"),
            panels: optional_panels(arguments)?,
            region: optional_text(arguments, "region"),
            roles: optional_roles(arguments),
            root,
            session: optional_text(arguments, "session"),
        }),
        "read" => Operation::Read(parse_read(arguments, root)?),
        "grep" => Operation::Grep(parse_grep(arguments, root)?),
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
        "inspect_media" => {
            let paths = inspect_argument_paths(arguments)?;
            if paths.len() == 1 && is_video_path(&paths[0]) {
                Operation::InspectVideo(parse_inspect(arguments, root, true)?)
            } else {
                Operation::InspectImage(parse_inspect(arguments, root, false)?)
            }
        }
        "inspect_image" => Operation::InspectImage(parse_inspect(arguments, root, false)?),
        "inspect_video" => Operation::InspectVideo(parse_inspect(arguments, root, true)?),
        "undo" => Operation::Undo(UndoArgs {
            root,
            session: optional_text(arguments, "session"),
            json: optional_bool(arguments, "json"),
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
            plan: optional_text(arguments, "plan"),
            receipt: optional_text(arguments, "receipt")
                .or_else(|| optional_text(arguments, "path")),
            diff: optional_text(arguments, "diff"),
            base: optional_text(arguments, "base"),
            test: optional_text(arguments, "test"),
            json: optional_bool(arguments, "json"),
        }),
        "help" => Operation::Help {
            full: optional_bool(arguments, "full"),
        },
        "demo" => Operation::Demo {
            dir: required_text(arguments, "dir")?,
        },
        other => return Err(format!("unknown tool `{other}`")),
    };
    Ok(operation)
}

fn parse_read(arguments: &Value, root: Option<String>) -> Result<ReadArgs, String> {
    let meta_only = optional_bool(arguments, "meta_only");
    let json = arguments
        .get("json")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let path = optional_text(arguments, "path").or_else(|| optional_text(arguments, "filePath"));
    let start_line = optional_usize(arguments, "start_line")?;
    let end_line = optional_usize(arguments, "end_line")?;
    let function = optional_text(arguments, "function");

    let has_reads = arguments.get("reads").is_some_and(|value| !value.is_null());
    let has_sections = arguments
        .get("sections")
        .is_some_and(|value| !value.is_null());

    if has_reads && has_sections {
        return Err("use either `reads` or `sections`, not both".to_string());
    }
    if has_reads {
        if path.is_some() || start_line.is_some() || end_line.is_some() || function.is_some() {
            return Err(
                "`reads` cannot be combined with top-level `path`, `start_line`, `end_line`, or `function`"
                    .to_string(),
            );
        }
        let array = arguments
            .get("reads")
            .and_then(Value::as_array)
            .ok_or_else(|| "`reads` must be an array of read objects".to_string())?;
        if array.is_empty() {
            return Err("`reads` must contain at least one item".to_string());
        }
        let mut reads = Vec::with_capacity(array.len());
        for (index, item) in array.iter().enumerate() {
            if !item.is_object() {
                return Err(format!("`reads[{index}]` must be an object"));
            }
            let item_path = required_text(item, "path")
                .or_else(|_| required_text(item, "filePath"))
                .map_err(|_| format!("`reads[{index}].path` is required"))?;
            reads.push(rheo_host::insight::ReadBatchItem {
                path: item_path,
                start_line: optional_usize(item, "start_line")?,
                end_line: optional_usize(item, "end_line")?,
                function: optional_text(item, "function"),
                meta_only: if item.get("meta_only").is_some() {
                    optional_bool(item, "meta_only")
                } else {
                    meta_only
                },
            });
        }
        return Ok(ReadArgs {
            path: String::new(),
            start_line: None,
            end_line: None,
            function: None,
            meta_only,
            reads,
            root,
            json,
        });
    }
    if has_sections {
        let path = path.ok_or_else(|| "`path` is required with `sections`".to_string())?;
        if start_line.is_some() || end_line.is_some() || function.is_some() {
            return Err(
                "`sections` cannot be combined with top-level `start_line`, `end_line`, or `function`"
                    .to_string(),
            );
        }
        let array = arguments
            .get("sections")
            .and_then(Value::as_array)
            .ok_or_else(|| "`sections` must be an array of slice objects".to_string())?;
        if array.is_empty() {
            return Err("`sections` must contain at least one item".to_string());
        }
        let mut reads = Vec::with_capacity(array.len());
        for (index, item) in array.iter().enumerate() {
            if !item.is_object() {
                return Err(format!("`sections[{index}]` must be an object"));
            }
            reads.push(rheo_host::insight::ReadBatchItem {
                path: path.clone(),
                start_line: optional_usize(item, "start_line")?,
                end_line: optional_usize(item, "end_line")?,
                function: optional_text(item, "function"),
                meta_only: if item.get("meta_only").is_some() {
                    optional_bool(item, "meta_only")
                } else {
                    meta_only
                },
            });
        }
        return Ok(ReadArgs {
            path,
            start_line: None,
            end_line: None,
            function: None,
            meta_only,
            reads,
            root,
            json,
        });
    }
    let path = path.ok_or_else(|| "`path` (or `reads`) is required".to_string())?;
    Ok(ReadArgs {
        path,
        start_line,
        end_line,
        function,
        meta_only,
        reads: Vec::new(),
        root,
        json,
    })
}

fn parse_grep(arguments: &Value, root: Option<String>) -> Result<GrepArgs, String> {
    let default_path =
        optional_text(arguments, "path").or_else(|| optional_text(arguments, "directory"));
    let default_regex = optional_bool(arguments, "regex");
    let default_ignore_case = optional_bool(arguments, "ignore_case");
    let default_limit = optional_usize(arguments, "limit")?
        .unwrap_or(50)
        .clamp(1, 200);
    let default_max_total = optional_usize(arguments, "max_total_matches")?
        .unwrap_or(rheo_host::insight::DEFAULT_MAX_TOTAL_MATCHES)
        .clamp(1, 300);
    let default_context = optional_usize(arguments, "context_lines")?
        .unwrap_or(0)
        .min(3);
    let json = arguments
        .get("json")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let single_pattern = optional_text(arguments, "pattern");
    let has_patterns = arguments
        .get("patterns")
        .is_some_and(|value| !value.is_null());
    let has_greps = arguments.get("greps").is_some_and(|value| !value.is_null());
    if has_patterns && has_greps {
        return Err("use either `patterns` or `greps`, not both".to_string());
    }
    if has_greps {
        if single_pattern.is_some() {
            return Err("`greps` cannot be combined with top-level `pattern`".to_string());
        }
        let array = arguments
            .get("greps")
            .and_then(Value::as_array)
            .ok_or_else(|| "`greps` must be an array of grep objects".to_string())?;
        if array.is_empty() {
            return Err("`greps` must contain at least one item".to_string());
        }
        let mut greps = Vec::with_capacity(array.len());
        for (index, item) in array.iter().enumerate() {
            if !item.is_object() {
                return Err(format!("`greps[{index}]` must be an object"));
            }
            let pat = required_text(item, "pattern")
                .map_err(|_| format!("`greps[{index}].pattern` is required"))?;
            let path = optional_text(item, "path")
                .or_else(|| optional_text(item, "directory"))
                .or_else(|| default_path.clone());
            greps.push(rheo_host::insight::GrepBatchItem {
                pattern: pat,
                path,
                regex: if item.get("regex").is_some() {
                    optional_bool(item, "regex")
                } else {
                    default_regex
                },
                ignore_case: if item.get("ignore_case").is_some() {
                    optional_bool(item, "ignore_case")
                } else {
                    default_ignore_case
                },
                limit: optional_usize(item, "limit")?
                    .unwrap_or(default_limit)
                    .clamp(1, 200),
                max_total_matches: optional_usize(item, "max_total_matches")?
                    .unwrap_or(default_max_total)
                    .clamp(1, 300),
                context_lines: optional_usize(item, "context_lines")?
                    .unwrap_or(default_context)
                    .min(3),
            });
        }
        return Ok(GrepArgs {
            pattern: String::new(),
            path: None,
            regex: default_regex,
            ignore_case: default_ignore_case,
            limit: default_limit,
            max_total_matches: default_max_total,
            context_lines: default_context,
            greps,
            root,
            json,
        });
    }
    if has_patterns {
        if single_pattern.is_some() {
            return Err("`patterns` cannot be combined with top-level `pattern`".to_string());
        }
        let array = arguments
            .get("patterns")
            .and_then(Value::as_array)
            .ok_or_else(|| "`patterns` must be an array of pattern strings".to_string())?;
        if array.is_empty() {
            return Err("`patterns` must contain at least one pattern".to_string());
        }
        let mut greps = Vec::with_capacity(array.len());
        for (index, item) in array.iter().enumerate() {
            let pat = item
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or_else(|| format!("`patterns[{index}]` must be a non-empty string"))?;
            greps.push(rheo_host::insight::GrepBatchItem {
                pattern: pat.to_string(),
                path: default_path.clone(),
                regex: default_regex,
                ignore_case: default_ignore_case,
                limit: default_limit,
                max_total_matches: default_max_total,
                context_lines: default_context,
            });
        }
        return Ok(GrepArgs {
            pattern: String::new(),
            path: default_path,
            regex: default_regex,
            ignore_case: default_ignore_case,
            limit: default_limit,
            max_total_matches: default_max_total,
            context_lines: default_context,
            greps,
            root,
            json,
        });
    }
    let pattern = single_pattern
        .ok_or_else(|| "`pattern` (or `patterns`/`greps`) is required".to_string())?;
    Ok(GrepArgs {
        pattern,
        path: default_path,
        regex: default_regex,
        ignore_case: default_ignore_case,
        limit: default_limit,
        max_total_matches: default_max_total,
        context_lines: default_context,
        greps: Vec::new(),
        root,
        json,
    })
}

fn parse_review(arguments: &Value, root: Option<String>) -> Result<ReviewArgs, String> {
    let path = required_text(arguments, "path")?;
    if path.trim().is_empty() {
        return Err("`path` is required".to_string());
    }
    let mode = required_text(arguments, "mode")?
        .trim()
        .to_ascii_lowercase();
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

struct SymbolSlice {
    name: String,
    start: usize,
    end: usize,
    line_start: usize,
    line_end: usize,
    text: String,
}

fn line_number_at(source: &str, offset: usize) -> usize {
    source.as_bytes()[..offset.min(source.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count()
        + 1
}

fn token_set(text: &str) -> std::collections::BTreeSet<String> {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect()
}

fn line_similarity(left: &str, right: &str) -> f32 {
    let left = token_set(left);
    let right = token_set(right);
    if left.is_empty() || right.is_empty() {
        return f32::from(left == right);
    }
    let common = left.intersection(&right).count() as f32;
    let union = left.union(&right).count() as f32;
    common / union
}

fn numbered_lines(lines: &[&str], start: usize, end: usize, first_line: usize) -> String {
    lines
        .iter()
        .enumerate()
        .skip(start)
        .take(end.saturating_sub(start))
        .map(|(index, line)| format!("{:>4}: {line}", index + first_line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn nearest_match_detail(source: &str, old: &str) -> Option<String> {
    nearest_match_detail_at(source, old, 1)
}

fn compact_window_diff(
    old_lines: &[&str],
    actual_lines: &[&str],
    window_start_line: usize,
) -> (usize, String) {
    let mut out = Vec::new();
    let mut shown = 0usize;
    let mut omitted = 0usize;
    let mut matched = 0usize;
    const MAX_DIFF_LINES: usize = 12;

    if old_lines.len() <= 80 && actual_lines.len() <= 80 {
        let m = old_lines.len();
        let n = actual_lines.len();
        let mut dp = vec![vec![0usize; n + 1]; m + 1];
        for i in (0..m).rev() {
            let ot = old_lines[i].trim();
            for j in (0..n).rev() {
                dp[i][j] = if ot == actual_lines[j].trim() {
                    dp[i + 1][j + 1] + 1
                } else {
                    dp[i + 1][j].max(dp[i][j + 1])
                };
            }
        }
        let (mut i, mut j) = (0usize, 0usize);
        while i < m && j < n {
            if old_lines[i].trim() == actual_lines[j].trim() {
                matched += 1;
                i += 1;
                j += 1;
            } else if dp[i + 1][j] >= dp[i][j + 1] {
                if shown < MAX_DIFF_LINES {
                    out.push(format!("  - {}", old_lines[i]));
                    shown += 1;
                } else {
                    omitted += 1;
                }
                i += 1;
            } else {
                if shown < MAX_DIFF_LINES {
                    out.push(format!(
                        "  + {:>4}: {}",
                        window_start_line + j,
                        actual_lines[j]
                    ));
                    shown += 1;
                } else {
                    omitted += 1;
                }
                j += 1;
            }
        }
        while i < m {
            if shown < MAX_DIFF_LINES {
                out.push(format!("  - {}", old_lines[i]));
                shown += 1;
            } else {
                omitted += 1;
            }
            i += 1;
        }
        while j < n {
            if shown < MAX_DIFF_LINES {
                out.push(format!(
                    "  + {:>4}: {}",
                    window_start_line + j,
                    actual_lines[j]
                ));
                shown += 1;
            } else {
                omitted += 1;
            }
            j += 1;
        }
    } else {
        for (idx, (o, a)) in old_lines.iter().zip(actual_lines.iter()).enumerate() {
            if o.trim() == a.trim() {
                matched += 1;
            } else if shown < MAX_DIFF_LINES {
                out.push(format!("  - {o}"));
                out.push(format!("  + {:>4}: {a}", window_start_line + idx));
                shown += 2;
            } else {
                omitted += 1;
            }
        }
    }
    if omitted > 0 {
        out.push(format!("  … {omitted} more differing line(s)"));
    }
    (matched, out.join("\n"))
}

fn nearest_match_detail_at(source: &str, old: &str, first_line: usize) -> Option<String> {
    let old_trimmed = old.trim();
    if old_trimmed.is_empty() {
        return None;
    }
    let lines: Vec<&str> = source.lines().collect();
    if lines.is_empty() {
        return None;
    }
    let old_raw_lines: Vec<&str> = old_trimmed.lines().collect();
    let old_lines: Vec<&str> = old_raw_lines.iter().map(|line| line.trim()).collect();
    if !old_lines.is_empty() {
        for start in 0..lines.len() {
            if start + old_lines.len() > lines.len() {
                break;
            }
            if lines[start..start + old_lines.len()]
                .iter()
                .map(|line| line.trim())
                .eq(old_lines.iter().copied())
            {
                let end = start + old_lines.len();
                return Some(format!(
                    "nearest match is line(s) {}-{} (differs only in whitespace/indentation):\n{}",
                    first_line + start,
                    first_line + end - 1,
                    numbered_lines(
                        &lines,
                        start.saturating_sub(1),
                        (end + 1).min(lines.len()),
                        first_line
                    )
                ));
            }
        }
    }
    let old_text = old_lines.join("\n");
    let old_first = old_lines.first().copied().unwrap_or("");
    let window = old_lines.len().max(1);
    let mut best: Option<(f32, bool, usize)> = None;
    for start in 0..=lines.len().saturating_sub(window) {
        let candidate = lines[start..start + window]
            .iter()
            .map(|line| line.trim())
            .collect::<Vec<_>>()
            .join("\n");
        let score = line_similarity(&candidate, &old_text);
        let first_match = !old_first.is_empty() && lines[start].trim() == old_first;
        let is_better = match best {
            None => true,
            Some((best_score, best_first, _)) => {
                score > best_score + f32::EPSILON
                    || ((score - best_score).abs() <= f32::EPSILON && first_match && !best_first)
            }
        };
        if is_better {
            best = Some((score, first_match, start));
        }
    }
    if let Some((score, _, index)) = best
        && score >= 0.5
    {
        let end = (index + window).min(lines.len());
        let actual_slice = &lines[index..end];
        let (matched, diff) = compact_window_diff(&old_raw_lines, actual_slice, first_line + index);
        let body = if diff.is_empty() {
            numbered_lines(
                &lines,
                index.saturating_sub(1),
                (end + 1).min(lines.len()),
                first_line,
            )
        } else {
            diff
        };
        return Some(format!(
            "nearest match is line(s) {}-{} ({matched} of {} lines match, {:.0}% similar; `-` old_string, `+` file):\n{body}",
            first_line + index,
            first_line + end.saturating_sub(1),
            old_raw_lines.len(),
            score * 100.0
        ));
    }
    None
}

fn match_lines(source: &str, old: &str) -> String {
    let mut lines = Vec::new();
    let mut from = 0usize;
    while let Some(offset) = source[from..].find(old) {
        let at = from + offset;
        lines.push(line_number_at(source, at).to_string());
        from = at + old.len().max(1);
        if lines.len() >= 6 {
            break;
        }
    }
    lines.join(", ")
}

fn replace_with_diagnostics(
    container: &str,
    label: &str,
    old: &str,
    new: &str,
    replace_all: bool,
) -> Result<String, String> {
    replace_with_diagnostics_at(container, label, old, new, replace_all, 1)
}

fn unescape_double_escaped(text: &str) -> Option<String> {
    if !text.contains("\\n")
        && !text.contains("\\r")
        && !text.contains("\\t")
        && !text.contains("\\\"")
    {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.peek() {
                Some('n') => {
                    chars.next();
                    out.push('\n');
                    continue;
                }
                Some('r') => {
                    chars.next();
                    out.push('\r');
                    continue;
                }
                Some('t') => {
                    chars.next();
                    out.push('\t');
                    continue;
                }
                Some('"') => {
                    chars.next();
                    out.push('"');
                    continue;
                }
                _ => {}
            }
        }
        out.push(ch);
    }
    (out != text).then_some(out)
}

fn literal_escape_lines(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| {
            line.contains("\\n")
                || line.contains("\\r")
                || line.contains("\\t")
                || line.contains("\\\"")
        })
        .take(4)
        .map(|(idx, line)| {
            let trimmed = line.trim();
            let snippet: String = trimmed.chars().take(100).collect();
            let suffix = if trimmed.chars().count() > 100 {
                "…"
            } else {
                ""
            };
            format!("  old_string line {}: `{snippet}{suffix}`", idx + 1)
        })
        .collect();
    if lines.is_empty() {
        String::new()
    } else {
        format!("\n{}", lines.join("\n"))
    }
}

fn double_escape_hint(container: &str, old: &str, first_line: usize) -> Option<String> {
    let unescaped = unescape_double_escaped(old)?;
    let where_hint = literal_escape_lines(old);
    if container.contains(&unescaped) {
        let lines = match_lines(container, &unescaped);
        let shifted = if first_line > 1 {
            lines
                .split(", ")
                .filter_map(|n| n.parse::<usize>().ok())
                .map(|n| (n + first_line - 1).to_string())
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            lines
        };
        return Some(format!(
            "note: `old_string` contains literal escape sequences (e.g. \\n or \\\"); unescaped text matches line(s) {shifted} — retry without double-escaping{where_hint}"
        ));
    }
    nearest_match_detail_at(container, &unescaped, first_line).map(|detail| {
        format!(
            "note: `old_string` contains literal escape sequences (e.g. \\n or \\\"); after unescaping:{where_hint}\n{detail}"
        )
    })
}

fn replace_with_diagnostics_at(
    container: &str,
    label: &str,
    old: &str,
    new: &str,
    replace_all: bool,
    first_line: usize,
) -> Result<String, String> {
    let matches = container.matches(old).count();
    if matches == 0 {
        let detail = double_escape_hint(container, old, first_line)
            .or_else(|| {
                if first_line == 1 {
                    nearest_match_detail(container, old)
                } else {
                    nearest_match_detail_at(container, old, first_line)
                }
            })
            .map(|detail| format!("\n{detail}"))
            .unwrap_or_default();
        return Err(format!(
            "old_string was not found in {label}{detail}\nread the file and retry with the exact current text"
        ));
    }
    if matches > 1 && !replace_all {
        let lines = match_lines(container, old);
        return Err(format!(
            "old_string matches {matches} times in {label} at line(s) {lines}; include more context, target a `symbol`, or set replace_all:true"
        ));
    }
    if replace_all {
        Ok(container.replace(old, new))
    } else {
        Ok(container.replacen(old, new, 1))
    }
}

fn symbol_start_line(source: &str, start: usize) -> usize {
    let mut range_start = source[..start.min(source.len())]
        .rfind('\n')
        .map(|index| index + 1)
        .unwrap_or(0);
    loop {
        if range_start == 0 {
            break;
        }
        let previous_end = range_start - 1;
        let previous_start = source[..previous_end]
            .rfind('\n')
            .map(|index| index + 1)
            .unwrap_or(0);
        let line = source[previous_start..previous_end].trim_start();
        let leading_comment = line.starts_with("///")
            || line.starts_with("#[")
            || line.starts_with('@')
            || line.starts_with("/**")
            || line.starts_with('*')
            || line.starts_with("*/");
        if leading_comment {
            range_start = previous_start;
        } else {
            break;
        }
    }
    range_start
}

fn resolve_symbol_slice(source: &str, file: &Path, requested: &str) -> Result<SymbolSlice, String> {
    let requested = requested.trim();
    if requested.is_empty() {
        return Err("`symbol` cannot be empty".to_string());
    }
    let adapter = rheo_code::code_reader::adapter_for(file).ok_or_else(|| {
        format!(
            "`symbol` edit needs a code file; `{}` has no code adapter",
            file.display()
        )
    })?;
    let language = adapter.language.ok_or_else(|| {
        format!(
            "`symbol` edit needs a code reader; `{}` is {}",
            file.display(),
            adapter.name
        )
    })?;
    let slices = rheo_code::code_reader::reader(language).symbol_slices(source);
    let exact: Vec<_> = slices
        .iter()
        .filter(|(name, _, _)| name == requested)
        .collect();
    let matched: Vec<_> = if exact.is_empty() {
        let bare = requested.rsplit(['.', ':']).next().unwrap_or(requested);
        let dot = format!(".{bare}");
        let colon = format!("::{bare}");
        slices
            .iter()
            .filter(|(name, _, _)| name == bare || name.ends_with(&dot) || name.ends_with(&colon))
            .collect()
    } else {
        exact
    };
    if matched.is_empty() {
        let available: Vec<String> = slices
            .iter()
            .take(12)
            .map(|(name, _, _)| name.clone())
            .collect();
        let lower = requested.to_lowercase();
        let close: Vec<String> = slices
            .iter()
            .map(|(name, _, _)| name.clone())
            .filter(|name| {
                let name_lower = name.to_lowercase();
                name_lower.contains(&lower) || lower.contains(&name_lower)
            })
            .take(6)
            .collect();
        let hint = if close.is_empty() {
            format!("available functions: {}", available.join(", "))
        } else {
            format!("closest names: {}", close.join(", "))
        };
        return Err(format!(
            "`symbol` `{requested}` was not found in {} ({hint}); use `read` to list function names",
            file.display()
        ));
    }
    if matched.len() > 1 {
        let list = matched
            .iter()
            .map(|(name, start, end)| {
                let line_start = line_number_at(source, *start);
                let line_end = line_number_at(source, end.saturating_sub(1).max(*start));
                let hash = rheo_host::session::content_digest(&source.as_bytes()[*start..*end]);
                format!("{name} (lines {line_start}-{line_end}, hash {hash})")
            })
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "`symbol` `{requested}` matches {} functions in {}: {list}; pass the qualified name",
            matched.len(),
            file.display()
        ));
    }
    let (name, raw_start, end) = matched[0];
    let (raw_start, end) = (*raw_start, *end);
    let start = symbol_start_line(source, raw_start);
    let text = source
        .get(start..end)
        .ok_or_else(|| format!("symbol `{name}` has an invalid range"))?
        .to_string();
    let line_start = line_number_at(source, start);
    let line_end = line_number_at(source, end.saturating_sub(1).max(start));
    Ok(SymbolSlice {
        name: name.clone(),
        start,
        end,
        line_start,
        line_end,
        text,
    })
}

fn apply_symbol_edit(
    source: &str,
    file: &Path,
    symbol: &str,
    content: Option<&str>,
    old_string: Option<&str>,
    new_string: Option<&str>,
    replace_all: bool,
) -> Result<String, String> {
    let target = resolve_symbol_slice(source, file, symbol)?;
    let mut replacement = if let Some(content) = content {
        if content.trim().is_empty() {
            return Err(format!(
                "`content` cannot be empty for symbol `{}`; give a replacement declaration or use `old_string`+`new_string` inside it",
                target.name
            ));
        }
        content.to_string()
    } else if let (Some(old), Some(new)) = (old_string, new_string) {
        let label = format!(
            "symbol `{}` ({}:{}-{})",
            target.name,
            file.display(),
            target.line_start,
            target.line_end
        );
        replace_with_diagnostics_at(
            &target.text,
            &label,
            old,
            new,
            replace_all,
            target.line_start,
        )?
    } else {
        return Err(format!(
            "with `symbol`, give `content` to replace the whole symbol or `old_string`+`new_string` scoped inside `{}`",
            target.name
        ));
    };
    if source[target.end..].starts_with('\n') && replacement.ends_with('\n') {
        replacement.pop();
    }
    let mut updated = String::with_capacity(source.len() - target.text.len() + replacement.len());
    updated.push_str(&source[..target.start]);
    updated.push_str(&replacement);
    updated.push_str(&source[target.end..]);
    Ok(updated)
}

/// `change edits:[...]`: materialize one multi-file patch from the current
/// working files and route it through the same `heal --diff` gate, backup, and
/// receipt as a hand-written patch.
#[cfg(test)]
fn prepare_multi_edit(args: &EditArgs) -> Result<(Vec<String>, Option<PathBuf>), String> {
    let cwd = std::env::current_dir().map_err(|error| format!("edit: cwd: {error}"))?;
    prepare_multi_edit_at(args, &cwd)
}

struct MultiEditPlan {
    patch: String,
    root: PathBuf,
    snapshots: Vec<String>,
    auto_base: bool,
}

fn multi_edit_plan(args: &EditArgs, cwd: &Path) -> Result<MultiEditPlan, String> {
    let base = edit_base_dir(cwd, args.root.as_deref());
    let base = base.canonicalize().unwrap_or(base);
    let git_root = if args.root.is_some() {
        base.clone()
    } else {
        crate::worktree::git_toplevel(&base)?
            .canonicalize()
            .map_err(|error| format!("edit: root {}: {error}", base.display()))?
    };
    let mut order: Vec<String> = Vec::new();
    let mut before: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut current: BTreeMap<String, Option<String>> = BTreeMap::new();
    let mut untracked: Vec<String> = Vec::new();
    let mut failed_files: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut edit_errors: Vec<String> = Vec::new();
    for (index, edit) in args.edits.iter().enumerate() {
        let label = format!("edits[{index}]");
        let raw = edit.path.trim();
        if raw.is_empty() {
            edit_errors.push(format!("{label}: `path` is required"));
            continue;
        }
        let absolute = resolve_edit_target(&base, raw);
        if absolute.is_dir() {
            edit_errors.push(format!("{label}: {} is a directory", edit.path));
            continue;
        }
        if let Err(reason) = ensure_edit_target_in_root(&git_root, &absolute, &edit.path) {
            edit_errors.push(format!("{label}: {reason}"));
            continue;
        }
        let relative = match relative_edit_path(&git_root, &absolute) {
            Ok(relative) => relative,
            Err(reason) => {
                edit_errors.push(format!("{label}: {reason}"));
                continue;
            }
        };
        if failed_files.contains(&relative) {
            continue;
        }
        if !before.contains_key(&relative) {
            let existing = if absolute.exists() {
                let text = match std::fs::read_to_string(&absolute) {
                    Ok(text) => text,
                    Err(error) => {
                        edit_errors.push(format!("{label}: {}: {error}", absolute.display()));
                        failed_files.insert(relative);
                        continue;
                    }
                };
                if !crate::worktree::tracked_at_head(&git_root, Path::new(&relative))? {
                    untracked.push(relative.clone());
                }
                Some(text)
            } else {
                None
            };
            order.push(relative.clone());
            before.insert(relative.clone(), existing.clone());
            current.insert(relative.clone(), existing);
        }
        if edit.create && current.get(&relative).and_then(Option::as_ref).is_some() {
            edit_errors.push(format!(
                "{label}: create refused: {} already exists; omit create or edit it",
                edit.path
            ));
            failed_files.insert(relative);
            continue;
        }
        let source = current.get(&relative).cloned().flatten();
        let next = if let Some(symbol) = &edit.symbol {
            let Some(source) = source else {
                edit_errors.push(format!(
                    "{label}: symbol `{symbol}` needs an existing file; {} does not exist",
                    edit.path
                ));
                failed_files.insert(relative);
                continue;
            };
            let whole = (edit.old_string.is_none())
                .then_some(edit.content.as_deref())
                .flatten();
            match apply_symbol_edit(
                &source,
                &absolute,
                symbol,
                whole,
                edit.old_string.as_deref(),
                edit.new_string.as_deref(),
                edit.replace_all,
            ) {
                Ok(next) => next,
                Err(reason) => {
                    edit_errors.push(format!("{label}: {reason}"));
                    failed_files.insert(relative);
                    continue;
                }
            }
        } else {
            match (&edit.old_string, &edit.new_string) {
                (Some(old), Some(new)) => {
                    let Some(source) = source else {
                        edit_errors.push(format!(
                            "{label}: `old_string` was not found in {}: the file does not exist; use `content` to create it",
                            edit.path
                        ));
                        failed_files.insert(relative);
                        continue;
                    };
                    match replace_with_diagnostics(&source, &edit.path, old, new, edit.replace_all)
                    {
                        Ok(next) => next,
                        Err(reason) => {
                            // Keep validating subsequent edits on the same unmodified file
                            // so every stale old_string in one file is reported together.
                            edit_errors.push(format!("{label}: {reason}"));
                            continue;
                        }
                    }
                }
                _ => match edit.content.clone() {
                    Some(content) => content,
                    None => {
                        edit_errors.push(format!(
                            "{label}: `content` is required, or give `old_string` and `new_string`"
                        ));
                        failed_files.insert(relative);
                        continue;
                    }
                },
            }
        };
        current.insert(relative, Some(next));
    }
    if !edit_errors.is_empty() {
        return Err(edit_errors.join("\n\n"));
    }
    let mut patch = String::new();
    let mut changed: Vec<String> = Vec::new();
    for relative in &order {
        let existed = before.get(relative).is_some_and(Option::is_some);
        let old = before.get(relative).and_then(Option::as_ref);
        let Some(new) = current.get(relative).and_then(Option::as_ref) else {
            continue;
        };
        if existed && old.is_some_and(|old| old == new) {
            continue;
        }
        patch.push_str(&file_patch(
            relative,
            existed.then(|| old.map(String::as_str).unwrap_or("")),
            new,
        )?);
        changed.push(relative.clone());
    }
    if changed.is_empty() {
        return Err("the edits make no change".to_string());
    }
    let mut snapshots = args.snapshot_files.clone();
    if crate::worktree::dirty(&git_root)? {
        for relative in &changed {
            if before.get(relative).is_some_and(Option::is_some)
                && crate::worktree::path_dirty(&git_root, Path::new(relative))?
                && !snapshots.iter().any(|existing| existing == relative)
            {
                snapshots.push(relative.clone());
            }
        }
    }
    for relative in &untracked {
        if !snapshots.contains(relative) {
            snapshots.push(relative.clone());
        }
    }
    snapshots.sort();
    snapshots.dedup();
    let auto_base =
        args.base.is_none() && snapshots.is_empty() && crate::worktree::dirty(&git_root)?;
    Ok(MultiEditPlan {
        patch,
        root: git_root,
        snapshots,
        auto_base,
    })
}

struct PreparedEdit {
    content: String,
    file: Option<String>,
    root: Option<PathBuf>,
    base: Option<String>,
    snapshots: Vec<String>,
    write: bool,
    goal: Option<String>,
    intent: Option<String>,
    suite: Option<String>,
    red_before: String,
    json: bool,
}

fn edit_cli(prepared: &PreparedEdit, proposed: &Path, include_root: bool) -> Vec<String> {
    let mut cli = if let Some(file) = &prepared.file {
        vec![
            "heal".to_string(),
            file.clone(),
            "--from".to_string(),
            proposed.display().to_string(),
        ]
    } else {
        vec![
            "heal".to_string(),
            "--diff".to_string(),
            proposed.display().to_string(),
        ]
    };
    if prepared.write {
        cli.push("--write".to_string());
    } else if prepared.file.is_none() {
        cli.push("--check".to_string());
    }
    if let Some(goal) = &prepared.goal {
        cli.push("--goal".to_string());
        cli.push(goal.clone());
    }
    if let Some(intent) = &prepared.intent {
        cli.push("--intent".to_string());
        cli.push(intent.clone());
    }
    if let Some(base) = &prepared.base {
        cli.push("--base".to_string());
        cli.push(base.clone());
    }
    if let Some(suite) = &prepared.suite {
        cli.push("--test".to_string());
        cli.push(suite.clone());
        cli.push("--test-timeout-ms".to_string());
        cli.push(mcp_suite_timeout_ms().to_string());
    }
    cli.push("--red-before".to_string());
    cli.push(prepared.red_before.clone());
    if include_root && let Some(root) = &prepared.root {
        cli.push("--root".to_string());
        cli.push(root.display().to_string());
    }
    for snapshot in &prepared.snapshots {
        cli.push("--snapshot-file".to_string());
        cli.push(snapshot.clone());
    }
    if prepared.json {
        cli.push("--json".to_string());
    }
    cli
}

fn prepare_edit_at(args: &EditArgs, base_dir: &Path) -> Result<PreparedEdit, String> {
    if !args.edits.is_empty() {
        let plan = multi_edit_plan(args, base_dir)?;
        return Ok(PreparedEdit {
            content: plan.patch,
            file: None,
            root: Some(plan.root),
            base: args
                .base
                .clone()
                .or_else(|| plan.auto_base.then(|| "HEAD".to_string())),
            snapshots: plan.snapshots,
            write: args.write,
            goal: args.goal.clone(),
            intent: args.intent.clone(),
            suite: args.suite.clone(),
            red_before: args.red_before.clone(),
            json: args.json,
        });
    }
    let path = args.path.clone().unwrap_or_default();
    let mut resolved = path.clone();
    let mut edit_root: Option<PathBuf> = None;
    if !args.is_patch
        && !path.is_empty()
        && !(args.root.is_none() && Path::new(&path).is_absolute())
    {
        let root = canonical_workspace_root(base_dir, args.root.as_deref())?;
        let target = resolve_edit_target(&root, &path);
        ensure_edit_target_in_root(&root, &target, &path)?;
        resolved = target.display().to_string();
        edit_root = Some(root);
    }
    if args.is_patch {
        edit_root = Some(
            crate::worktree::git_toplevel(base_dir).unwrap_or_else(|_| base_dir.to_path_buf()),
        );
    }
    if args.create && !args.is_patch && !path.is_empty() {
        let exists = if Path::new(&resolved).is_absolute() {
            Path::new(&resolved).exists()
        } else {
            base_dir.join(&resolved).exists()
        };
        if exists {
            return Err(format!(
                "create refused: {path} already exists; omit create or edit it"
            ));
        }
    }
    let read_path = if Path::new(&resolved).is_absolute() {
        PathBuf::from(&resolved)
    } else {
        base_dir.join(&resolved)
    };
    let content = if let Some(symbol) = &args.symbol {
        let path = args
            .path
            .as_deref()
            .ok_or_else(|| "`path` is required for a symbol edit".to_string())?;
        let source = std::fs::read_to_string(&read_path)
            .map_err(|error| format!("edit: {path}: {error}"))?;
        let whole = (args.old_string.is_none()).then_some(args.content.as_str());
        apply_symbol_edit(
            &source,
            Path::new(path),
            symbol,
            whole,
            args.old_string.as_deref(),
            args.new_string.as_deref(),
            args.replace_all,
        )?
    } else {
        match (&args.old_string, &args.new_string) {
            (Some(old), Some(new)) => {
                let path = args
                    .path
                    .as_deref()
                    .ok_or_else(|| "`path` is required for an old/new replacement".to_string())?;
                let source = std::fs::read_to_string(&read_path)
                    .map_err(|error| format!("edit: {path}: {error}"))?;
                replace_with_diagnostics(&source, path, old, new, args.replace_all)?
            }
            _ => args.content.clone(),
        }
    };
    Ok(PreparedEdit {
        content,
        file: (!args.is_patch).then_some(path),
        root: edit_root,
        base: args.base.clone(),
        snapshots: args.snapshot_files.clone(),
        write: args.write,
        goal: args.goal.clone(),
        intent: args.intent.clone(),
        suite: args.suite.clone(),
        red_before: args.red_before.clone(),
        json: args.json,
    })
}

fn execute_edit_direct(args: &EditArgs, base_dir: &Path) -> Result<InProcessResult, String> {
    let prepared = prepare_edit_at(args, base_dir)?;
    let root = prepared
        .root
        .as_ref()
        .map(|path| path.display().to_string());
    let timeout = prepared.suite.as_ref().map(|_| mcp_suite_timeout_ms());
    let red_required = prepared.red_before == "required";
    if let Some(file) = prepared.file.as_deref() {
        let (outcome, stdout, stderr) = crate::json_out::without_pin(|| {
            crate::out::capture(|| {
                crate::content_gate::content_heal(crate::content_gate::ContentHeal {
                    file,
                    content: &prepared.content,
                    goal: prepared.goal.as_deref(),
                    intent: prepared.intent.as_deref(),
                    suite: prepared.suite.as_deref(),
                    suite_timeout_ms: timeout,
                    snapshot_files: &prepared.snapshots,
                    write: prepared.write,
                    as_json: prepared.json,
                    red_required,
                    root: root.as_deref(),
                })
            })
        });
        let code = outcome.map_err(|_| "operation panicked".to_string())?;
        Ok(InProcessResult {
            code,
            stdout,
            stderr,
        })
    } else {
        let patch = content_file(&prepared.content)?;
        let patch_text = patch.display().to_string();
        let (outcome, stdout, stderr) = crate::json_out::without_pin(|| {
            crate::out::capture(|| {
                crate::content_gate::heal_diff(crate::content_gate::DiffWrite {
                    patch: &patch_text,
                    root: root.as_deref(),
                    scopes: &[],
                    base: prepared.base.as_deref(),
                    strict: false,
                    goal: prepared.goal.as_deref(),
                    intent: prepared.intent.as_deref(),
                    write: prepared.write,
                    as_json: prepared.json,
                    suite: prepared.suite.as_deref(),
                    suite_timeout_ms: timeout,
                    snapshot_files: &prepared.snapshots,
                    check: !prepared.write,
                    red_required,
                })
            })
        });
        let _ = std::fs::remove_file(&patch);
        let code = outcome.map_err(|_| "operation panicked".to_string())?;
        Ok(InProcessResult {
            code,
            stdout,
            stderr,
        })
    }
}

#[cfg(test)]
fn prepare_multi_edit_at(
    args: &EditArgs,
    cwd: &Path,
) -> Result<(Vec<String>, Option<PathBuf>), String> {
    let plan = multi_edit_plan(args, cwd)?;
    let prepared = PreparedEdit {
        content: plan.patch,
        file: None,
        root: Some(plan.root),
        base: args
            .base
            .clone()
            .or_else(|| plan.auto_base.then(|| "HEAD".to_string())),
        snapshots: plan.snapshots,
        write: args.write,
        goal: args.goal.clone(),
        intent: args.intent.clone(),
        suite: args.suite.clone(),
        red_before: args.red_before.clone(),
        json: args.json,
    };
    let proposed = content_file(&prepared.content)?;
    let cli = edit_cli(&prepared, &proposed, true);
    Ok((cli, Some(proposed)))
}

fn edit_base_dir(cwd: &Path, root: Option<&str>) -> PathBuf {
    let Some(raw) = root else {
        return cwd.to_path_buf();
    };
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        return path;
    }
    let joined = cwd.join(&path);
    if joined.is_dir() && joined != cwd {
        joined
    } else {
        cwd.to_path_buf()
    }
}

fn resolve_edit_target(base: &Path, raw: &str) -> PathBuf {
    let path = Path::new(raw);
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    };
    lexical_normalize(&joined)
}

fn canonical_workspace_root(cwd: &Path, root: Option<&str>) -> Result<PathBuf, String> {
    let base = match root {
        Some(raw) => {
            let path = PathBuf::from(raw);
            if path.is_absolute() {
                path
            } else {
                cwd.join(path)
            }
        }
        None => cwd.to_path_buf(),
    };
    let workspace = match root {
        Some(_) => base,
        None => crate::worktree::git_toplevel(&base).unwrap_or(base),
    };
    workspace
        .canonicalize()
        .map_err(|error| format!("edit: root {}: {error}", workspace.display()))
}

fn ensure_edit_target_in_root(root: &Path, target: &Path, label: &str) -> Result<(), String> {
    let escape = || {
        format!(
            "path_escape: `{label}` escapes workspace root {}",
            root.display()
        )
    };
    if target == root {
        return Err("edit path names the root directory".to_string());
    }
    let mut probe = target.to_path_buf();
    while !probe.exists() {
        if !probe.pop() {
            break;
        }
    }
    let canonical = if probe.as_os_str().is_empty() {
        root.to_path_buf()
    } else {
        probe
            .canonicalize()
            .map_err(|error| format!("edit: {label}: {error}"))?
    };
    if !canonical.starts_with(root) {
        return Err(escape());
    }
    if let Ok(existing) = target.canonicalize()
        && !existing.starts_with(root)
    {
        return Err(escape());
    }
    Ok(())
}

pub(crate) fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn relative_edit_path(root: &Path, absolute: &Path) -> Result<String, String> {
    let relative = absolute.strip_prefix(root).map_err(|_| {
        let error = format!(
            "`{}` is outside workspace root {}",
            absolute.display(),
            root.display()
        );
        match crate::worktree::enclosing_git_root(absolute) {
            Some(target) if target != root => format!(
                "{error}; target repo root is `{}` — pass `root: \"{}\"`",
                target.display(),
                target.display()
            ),
            _ => {
                format!("{error}; pass `root: \"<target-repo>\"` for files outside this workspace")
            }
        }
    })?;
    let parts: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect();
    if parts.is_empty() {
        return Err("edit path names the root directory".to_string());
    }
    Ok(parts.join("/"))
}

fn file_patch(relative: &str, before: Option<&str>, after: &str) -> Result<String, String> {
    use std::process::Command;
    let before_path = match before {
        Some(text) => Some(content_file(text)?),
        None => None,
    };
    let after_path = content_file(after)?;
    let before_arg = before_path
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "/dev/null".to_string());
    let output = Command::new("git")
        .args([
            "diff",
            "--no-index",
            "--no-color",
            "--unified=3",
            "--",
            &before_arg,
            &after_path.display().to_string(),
        ])
        .output()
        .map_err(|error| format!("diff: git: {error}"));
    if let Some(path) = &before_path {
        let _ = std::fs::remove_file(path);
    }
    let _ = std::fs::remove_file(&after_path);
    let output = output?;
    let code = output.status.code();
    if !output.status.success() && code != Some(1) {
        return Err(format!(
            "diff: git diff failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut out = String::new();
    let mut has_headers = false;
    for line in text.lines() {
        if line.starts_with("diff --git ") {
            out.push_str(&format!("diff --git a/{relative} b/{relative}\n"));
        } else if line.starts_with("--- ") && line != "--- /dev/null" {
            out.push_str(&format!("--- a/{relative}\n"));
            has_headers = true;
        } else if line.starts_with("+++ ") {
            out.push_str(&format!("+++ b/{relative}\n"));
            has_headers = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !has_headers && before.is_none() {
        out.push_str(&format!("--- /dev/null\n+++ b/{relative}\n"));
    }
    Ok(out)
}

fn content_file(content: &str) -> Result<PathBuf, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "rheo-content-{}-{stamp}-{sequence}.tmp",
        std::process::id()
    ));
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

fn operation_base_dir(operation: &Operation) -> Result<PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|error| format!("cwd: {error}"))?;
    match operation.root() {
        Some(raw) => {
            let path = if Path::new(raw).is_absolute() {
                PathBuf::from(raw)
            } else {
                cwd.join(raw)
            };
            path.canonicalize()
                .map_err(|error| format!("root `{raw}`: {error}"))
        }
        None => Ok(cwd),
    }
}

/// Execute one typed operation directly without mutating cwd or capturing fds.
/// Every operation variant has a native dispatch arm.
fn execute_native(
    operation: &Operation,
    confined: bool,
) -> Option<Result<InProcessResult, String>> {
    match operation {
        Operation::Ask(args) => {
            let base = match operation_base_dir(operation) {
                Ok(base) => base,
                Err(error) => {
                    return Some(Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }));
                }
            };
            let root = operation.root().map(|_| base);
            let (outcome, stdout, stderr) = crate::out::capture(|| {
                crate::ask::run_operation(
                    &args.question,
                    args.source.as_deref(),
                    args.panels.as_deref(),
                    args.region.as_deref(),
                    args.roles.as_deref(),
                    root.as_deref(),
                )
            });
            let code = outcome.map_err(|_| "operation panicked".to_string());
            Some(match code {
                Ok(code) => Ok(InProcessResult {
                    code,
                    stdout,
                    stderr,
                }),
                Err(error) => Ok(InProcessResult {
                    code: Err(error),
                    stdout,
                    stderr,
                }),
            })
        }
        Operation::Review(args) => {
            let base = match operation_base_dir(operation) {
                Ok(base) => base,
                Err(error) => {
                    return Some(Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }));
                }
            };
            let root = operation.root().map(|_| base);
            let prompt = review_question(args);
            let (outcome, stdout, stderr) =
                crate::out::capture(|| crate::ask::run_review(&prompt, root.as_deref()));
            let code = outcome.map_err(|_| "operation panicked".to_string());
            Some(match code {
                Ok(code) => Ok(InProcessResult {
                    code,
                    stdout,
                    stderr,
                }),
                Err(error) => Ok(InProcessResult {
                    code: Err(error),
                    stdout,
                    stderr,
                }),
            })
        }
        Operation::GenerateCode(args) => {
            let base = match operation_base_dir(operation) {
                Ok(base) => base,
                Err(error) => {
                    return Some(Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }));
                }
            };
            Some(
                match crate::generate::run_operation(
                    &base,
                    args.document.as_deref(),
                    args.prompt.as_deref(),
                    args.write,
                ) {
                    Ok(report) => {
                        let ok = report.ok();
                        let stdout = serde_json::to_string(&report.to_json()).unwrap_or_default();
                        Ok(InProcessResult {
                            code: Ok(if ok {
                                std::process::ExitCode::SUCCESS
                            } else {
                                std::process::ExitCode::from(1)
                            }),
                            stdout,
                            stderr: String::new(),
                        })
                    }
                    Err(error) => Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }),
                },
            )
        }
        Operation::Help { full } => Some(Ok(InProcessResult {
            code: Ok(std::process::ExitCode::SUCCESS),
            stdout: if *full {
                rheo_host::readme_text()
            } else {
                rheo_host::mcp_guide()
            },
            stderr: String::new(),
        })),
        Operation::Read(args) => {
            let root = Path::new(args.root.as_deref().unwrap_or("."));
            let result = if !args.reads.is_empty() {
                if confined {
                    rheo_host::insight::read_batch_report_confined(root, &args.reads)
                } else {
                    rheo_host::insight::read_batch_report(root, &args.reads)
                }
            } else {
                let options = rheo_host::insight::ReadOptions {
                    start_line: args.start_line,
                    end_line: args.end_line,
                    function: args.function.clone(),
                    meta_only: args.meta_only,
                };
                if confined {
                    rheo_host::insight::read_report_confined(root, &args.path, &options)
                } else {
                    rheo_host::insight::read_report(root, &args.path, &options)
                }
            };
            Some(match result {
                Ok(report) => {
                    let is_batch = !args.reads.is_empty();
                    let exit = if is_batch
                        && report.get("status").and_then(Value::as_str) == Some("error")
                    {
                        std::process::ExitCode::from(1)
                    } else {
                        std::process::ExitCode::SUCCESS
                    };
                    let stdout = if args.json {
                        serde_json::to_string(&report).unwrap_or_default()
                    } else if is_batch {
                        rheo_host::insight::render_read_batch(&report)
                    } else {
                        rheo_host::insight::render_read(&report)
                    };
                    Ok(InProcessResult {
                        code: Ok(exit),
                        stdout,
                        stderr: String::new(),
                    })
                }
                Err(error) => Ok(InProcessResult {
                    code: Err(error),
                    stdout: String::new(),
                    stderr: String::new(),
                }),
            })
        }
        Operation::Grep(args) => {
            let root = Path::new(args.root.as_deref().unwrap_or("."));
            let result = if !args.greps.is_empty() {
                if confined {
                    rheo_host::insight::grep_batch_report_confined(root, &args.greps)
                } else {
                    rheo_host::insight::grep_batch_report(root, &args.greps)
                }
            } else {
                let options = rheo_host::insight::GrepOptions {
                    path: args.path.clone(),
                    regex: args.regex,
                    ignore_case: args.ignore_case,
                    limit: args.limit,
                    max_total_matches: args.max_total_matches,
                    context_lines: args.context_lines,
                };
                if confined {
                    rheo_host::insight::grep_report_confined(root, &args.pattern, &options)
                } else {
                    rheo_host::insight::grep_report(root, &args.pattern, &options)
                }
            };
            Some(match result {
                Ok(report) => {
                    let is_batch = !args.greps.is_empty();
                    let exit = if is_batch
                        && report.get("status").and_then(Value::as_str) == Some("error")
                    {
                        std::process::ExitCode::from(1)
                    } else {
                        std::process::ExitCode::SUCCESS
                    };
                    let stdout = if args.json {
                        serde_json::to_string(&report).unwrap_or_default()
                    } else if is_batch {
                        rheo_host::insight::render_grep_batch(&report)
                    } else {
                        rheo_host::insight::render_grep(&report)
                    };
                    Ok(InProcessResult {
                        code: Ok(exit),
                        stdout,
                        stderr: String::new(),
                    })
                }
                Err(error) => Ok(InProcessResult {
                    code: Err(error),
                    stdout: String::new(),
                    stderr: String::new(),
                }),
            })
        }
        Operation::Edit(args) => {
            let base = match operation_base_dir(operation) {
                Ok(base) => base,
                Err(error) => {
                    return Some(Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }));
                }
            };
            Some(execute_edit_direct(args, &base))
        }
        Operation::InspectImage(args) | Operation::InspectVideo(args) => {
            let video = matches!(operation, Operation::InspectVideo(_));
            let base = match operation_base_dir(operation) {
                Ok(base) => base,
                Err(error) => {
                    return Some(Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }));
                }
            };
            let root = operation.root().map(|_| base);
            let (outcome, stdout, stderr) = crate::out::capture(|| {
                crate::image::run_operation(
                    video,
                    &args.paths,
                    args.question.as_deref().unwrap_or(""),
                    args.panels.as_deref(),
                    args.region.as_deref(),
                    args.roles.as_deref(),
                    root.as_deref(),
                )
            });
            let code = outcome.map_err(|_| "operation panicked".to_string());
            Some(match code {
                Ok(code) => Ok(InProcessResult {
                    code,
                    stdout,
                    stderr,
                }),
                Err(error) => Ok(InProcessResult {
                    code: Err(error),
                    stdout,
                    stderr,
                }),
            })
        }
        Operation::Optimize(args) => {
            let base = match operation_base_dir(operation) {
                Ok(base) => base,
                Err(error) => {
                    return Some(Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }));
                }
            };
            let root = operation.root().map(|_| base);
            let (outcome, stdout, stderr) = crate::json_out::without_pin(|| {
                crate::out::capture(|| {
                    crate::optimize::run_operation(
                        root.as_deref(),
                        &args.target,
                        args.write,
                        args.lossy,
                        args.json,
                    )
                })
            });
            let code = outcome.map_err(|_| "operation panicked".to_string());
            Some(match code {
                Ok(code) => Ok(InProcessResult {
                    code,
                    stdout,
                    stderr,
                }),
                Err(error) => Ok(InProcessResult {
                    code: Err(error),
                    stdout,
                    stderr,
                }),
            })
        }
        Operation::Summarize(args) => {
            let base = match operation_base_dir(operation) {
                Ok(base) => base,
                Err(error) => {
                    return Some(Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }));
                }
            };
            let path = Path::new(&args.path);
            let resolved = if path.is_absolute() {
                path.to_path_buf()
            } else {
                base.join(path)
            };
            Some(
                match crate::summary::run_summary(&args.path, &resolved, false) {
                    Ok((code, stdout, stderr)) => Ok(InProcessResult {
                        code: Ok(code),
                        stdout,
                        stderr,
                    }),
                    Err(error) => Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }),
                },
            )
        }
        Operation::Undo(args) => {
            let root = Path::new(args.root.as_deref().unwrap_or("."));
            Some(
                match crate::undo::execute_undo(root, args.session.as_deref()) {
                    Ok(report) => Ok(InProcessResult {
                        code: Ok(std::process::ExitCode::SUCCESS),
                        stdout: crate::undo::render_undo(&report, args.json),
                        stderr: String::new(),
                    }),
                    Err(error) => Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }),
                },
            )
        }
        Operation::Move(args) => {
            let base = match operation_base_dir(operation) {
                Ok(base) => base,
                Err(error) => {
                    return Some(Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }));
                }
            };
            let (outcome, stdout, stderr) = crate::json_out::without_pin(|| {
                crate::out::capture(|| crate::movement::run_operation(&base, &args.plan, args.json))
            });
            let code = outcome.map_err(|_| "operation panicked".to_string());
            Some(match code {
                Ok(code) => Ok(InProcessResult {
                    code,
                    stdout,
                    stderr,
                }),
                Err(error) => Ok(InProcessResult {
                    code: Err(error),
                    stdout,
                    stderr,
                }),
            })
        }
        Operation::Demo { dir } => {
            let (outcome, stdout, stderr) =
                crate::out::capture(|| crate::demo::run_operation(dir, false));
            let code = outcome.map_err(|_| "operation panicked".to_string());
            Some(match code {
                Ok(code) => Ok(InProcessResult {
                    code,
                    stdout,
                    stderr,
                }),
                Err(error) => Ok(InProcessResult {
                    code: Err(error),
                    stdout,
                    stderr,
                }),
            })
        }
        Operation::Verify(args) => {
            let base = match operation_base_dir(operation) {
                Ok(base) => base,
                Err(error) => {
                    return Some(Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }));
                }
            };
            let path = Path::new(&args.path);
            let resolved = if path.is_absolute() {
                path.to_path_buf()
            } else {
                base.join(path)
            };
            let (outcome, stdout, stderr) = crate::json_out::without_pin(|| {
                crate::out::capture(|| {
                    crate::receipt::verify_receipt_operation(&resolved, args.json, false)
                })
            });
            let code = outcome.map_err(|_| "operation panicked".to_string());
            Some(match code {
                Ok(code) => Ok(InProcessResult {
                    code,
                    stdout,
                    stderr,
                }),
                Err(error) => Ok(InProcessResult {
                    code: Err(error),
                    stdout,
                    stderr,
                }),
            })
        }
        Operation::Gate(args) => {
            let base = match operation_base_dir(operation) {
                Ok(base) => base,
                Err(error) => {
                    return Some(Ok(InProcessResult {
                        code: Err(error),
                        stdout: String::new(),
                        stderr: String::new(),
                    }));
                }
            };
            let (outcome, stdout, stderr) = crate::json_out::without_pin(|| {
                crate::out::capture(|| {
                    crate::gate::run_operation(crate::gate::GateRequest {
                        root: &base,
                        base: args.base.as_deref(),
                        suite: args.test.as_deref(),
                        diff: args.diff.as_deref(),
                        plan: args.plan.as_deref(),
                        receipt: args.receipt.as_deref(),
                        json: args.json,
                    })
                })
            });
            let code = outcome.map_err(|_| "operation panicked".to_string());
            Some(match code {
                Ok(code) => Ok(InProcessResult {
                    code,
                    stdout,
                    stderr,
                }),
                Err(error) => Ok(InProcessResult {
                    code: Err(error),
                    stdout,
                    stderr,
                }),
            })
        }
    }
}

/// Execute one typed operation in-process for the resident MCP server.
pub(crate) fn execute_in_process(operation: &Operation) -> Result<InProcessResult, String> {
    execute_in_process_with_mode(operation, false)
}

/// Execute one typed operation in-process, optionally confining file access
/// to the operation's `root`.
pub(crate) fn execute_in_process_with_mode(
    operation: &Operation,
    confined: bool,
) -> Result<InProcessResult, String> {
    if matches!(
        operation,
        Operation::InspectImage(_) | Operation::InspectVideo(_)
    ) || matches!(operation, Operation::Ask(args) if args.source.as_deref().is_some_and(is_vision_source))
    {
        // The long-lived MCP owns the vision session lease.
        unsafe {
            std::env::set_var("RHEO_VISION_SESSION", std::process::id().to_string());
        }
    }
    execute_native(operation, confined).unwrap_or_else(|| {
        Err(format!(
            "operation `{}` is not in-process yet",
            operation.canonical_name()
        ))
    })
}

pub(crate) struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub read_only: bool,
    pub schema: fn() -> (Value, &'static [&'static str]),
}

fn change_tool(name: &'static str, description: &'static str) -> ToolSpec {
    ToolSpec {
        name,
        description,
        read_only: false,
        schema: || {
            (
                json!({
                    "path": {"type": "string", "description": "File to write for a whole-file or symbol edit; omit for a patch or `edits`."},
                    "symbol": {"type": "string", "description": "Function/symbol name (e.g. `total`, `A.get`, `tests::name`, `mod::name`; `src/lib.rs::total` also sets path). With `content`, replaces the function declaration/body slice; with `old_string`+`new_string`, scopes the replacement inside that symbol. Pair with `expect_hashes: {\"path:function\": hash}` from `read`."},
                    "content": {"type": "string", "description": "Whole file, unified patch, or (with `symbol`) the replacement function declaration/body."},
                    "old_string": {"type": "string", "description": "Exact existing text to replace; requires `path` and `new_string`, or with `symbol` is scoped to that symbol. Must be unique unless `replace_all` is true. Misses report nearest lines."},
                    "new_string": {"type": "string", "description": "Replacement text for `old_string`."},
                    "replace_all": {"type": "boolean", "description": "Replace every occurrence of `old_string`. Default false.", "default": false},
                    "create": {"type": "boolean", "description": "Whole-file create guard: refuse if the file already exists. An absent path with `content` creates automatically. Default false.", "default": false},
                    "edits": {
                        "type": "array",
                        "description": "One atomic multi-file transaction: each item is `{path, symbol, content}` / `{path, symbol, old_string, new_string, replace_all}` or `{path, old_string, new_string, replace_all}` or `{path, content, create}`. One preview, diff, gate, and receipt across files; cannot combine with top-level path/content/old_string/new_string/symbol or base.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "path": {"type": "string", "description": "File path relative to `root`."},
                                "symbol": {"type": "string", "description": "Optional function/symbol target for this item (with `content` replaces the symbol; with `old_string`+`new_string` scopes inside it)."},
                                "content": {"type": "string", "description": "Whole replacement file, new-file content, or (with `symbol`) the replacement function declaration/body."},
                                "old_string": {"type": "string", "description": "Exact existing text to replace."},
                                "new_string": {"type": "string", "description": "Replacement text."},
                                "replace_all": {"type": "boolean", "description": "Replace every occurrence. Default false.", "default": false},
                                "create": {"type": "boolean", "description": "Refuse if the file already exists. Default false.", "default": false}
                            },
                            "required": ["path"]
                        }
                    },
                    "snapshot_files": {"type": "array", "items": {"type": "string"}, "description": "Working-tree files to overlay from a dirty tree into the gate worktree; the edited file itself is auto-included when dirty."},
                    "intent": {"type": "string", "description": "Short summary of what and why; recorded in output/receipt."},
                    "goal": {"type": "string", "description": "Optional checked claim in Rheo grammar (for example `returns the sum of values`); free-form prose may remain unread."},
                    "suggest": {"type": "boolean", "description": "After a successful write, append read-only follow-up hints. Default true.", "default": true},
                    "expect_hashes": {"type": "object", "additionalProperties": {"type": "string"}, "description": "Optional `path[:function]` / `path#section` / `path:claim@line` -> digest map; a changed hash refuses before writing."},
                    "base": {"type": "string", "description": "Patch base revision."},
                    "suite": {"type": "string", "description": "Optional verification command override; the derived command is used for code when omitted, and prose/structured writes run it as their oracle. Each red-before/after run over 180s is cancelled and the write still lands with a warning; the derived suite is uncapped."},
                    "red_before": {"type": "string", "enum": ["optional", "required"], "description": "For code edits: optional (default) writes on a green suite with a weak-oracle warning when no test fails on the old production; required refuses until a covering test fails on the old production.", "default": "optional"},
                    "write": {"type": "boolean", "description": "Set true to apply in one call; default false previews.", "default": false},
                    "root": root_property()
                }),
                &[],
            )
        },
    }
}

pub(crate) fn tools() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            name: "help",
            description: "Return the build hash and compact operating guide; pass `full:true` for the README. Call once when entering a project.",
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
            description: "Read one or more files/sections in one call: content plus code outline/contracts/hashes or document headings, concrete next calls, and (for a focused `function` read) a cross-file change-impact panel. Pass `path` for one read, `sections` for multiple ranges in one file, `reads:[...]` to batch files/sections with per-file dedup and merged `expect_hashes`, or `meta_only:true` for hash/outline probes without body bytes. Prefer over shell cat/head/sed.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "path": {"type": "string", "description": "File or directory path relative to `root`; omit when passing `reads`."},
                        "start_line": {"type": "integer", "minimum": 1, "description": "Optional 1-based first line."},
                        "end_line": {"type": "integer", "minimum": 1, "description": "Optional 1-based inclusive last line."},
                        "function": {"type": "string", "description": "Optional function name; returns its full body range and contract/coverage insight."},
                        "meta_only": {"type": "boolean", "description": "Return hash, `expect_hashes`, line count, outline, insights, and next calls without body content. Default false.", "default": false},
                        "sections": {
                            "type": "array",
                            "description": "Optional list of `{start_line, end_line}` (or `{function}`) slices to read from `path` in one call.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "start_line": {"type": "integer", "minimum": 1},
                                    "end_line": {"type": "integer", "minimum": 1},
                                    "function": {"type": "string"},
                                    "meta_only": {"type": "boolean", "default": false}
                                }
                            }
                        },
                        "reads": {
                            "type": "array",
                            "description": "Optional batch of up to 32 read items `{path, start_line?, end_line?, function?, meta_only?}`. Parses and hashes each file once and returns per-item errors plus merged `expect_hashes`.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "path": {"type": "string"},
                                    "start_line": {"type": "integer", "minimum": 1},
                                    "end_line": {"type": "integer", "minimum": 1},
                                    "function": {"type": "string"},
                                    "meta_only": {"type": "boolean", "default": false}
                                },
                                "required": ["path"]
                            }
                        },
                        "root": root_property()
                    }),
                    &[],
                )
            },
        },
        ToolSpec {
            name: "grep",
            description: "Search file contents with matches grouped by enclosing function or section plus insight and compact cross-file impact for up to three matched symbols. Prefer over shell grep/rg; fixed-string by default (set `regex:true` for `a|b`). Pass `patterns:[...]` for multiple patterns on one `path`, or `greps:[...]` to batch patterns/paths sharing file reads. Default cap is 32 total matches.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "pattern": {"type": "string", "description": "Literal text, or a regular expression when `regex` is true; omit when passing `patterns` or `greps`."},
                        "patterns": {"type": "array", "items": {"type": "string"}, "description": "Optional list of patterns to search under the same `path` in one call."},
                        "greps": {
                            "type": "array",
                            "description": "Optional batch of up to 16 grep items `{pattern, path?, regex?, ignore_case?, limit?, max_total_matches?, context_lines?}` sharing cached file reads.",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "pattern": {"type": "string"},
                                    "path": {"type": "string"},
                                    "regex": {"type": "boolean", "default": false},
                                    "ignore_case": {"type": "boolean", "default": false},
                                    "limit": {"type": "integer", "minimum": 1, "maximum": 200},
                                    "max_total_matches": {"type": "integer", "minimum": 1, "maximum": 300},
                                    "context_lines": {"type": "integer", "minimum": 0, "maximum": 3}
                                },
                                "required": ["pattern"]
                            }
                        },
                        "path": {"type": "string", "description": "Optional file or directory scope relative to `root`."},
                        "regex": {"type": "boolean", "description": "Treat `pattern` as a regular expression. Default false.", "default": false},
                        "ignore_case": {"type": "boolean", "description": "Case-insensitive match. Default false.", "default": false},
                        "limit": {"type": "integer", "minimum": 1, "maximum": 200, "description": "Maximum matches per file. Default 50."},
                        "max_total_matches": {"type": "integer", "minimum": 1, "maximum": 300, "description": "Maximum total matches across all files. Default 32.", "default": 32},
                        "context_lines": {"type": "integer", "minimum": 0, "maximum": 3, "description": "Optional surrounding lines per match. Default 0."},
                        "root": root_property()
                    }),
                    &[],
                )
            },
        },
        ToolSpec {
            name: "ask",
            description: "Read-only cited answers over prose, documents, library, or code. Use `review` for typed code review; never writes.",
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
            name: "agent_task",
            description: "Alias for `ask` for single prose tasks (code/doc requests, `train ./`, `learn src/`, `compare a and b`, `replace \"old\" with \"new\" in file`, `solve next open task` with `source: tasks.md`). Returns either the grounded result or a structured refusal naming what was uninterpretable or what knowledge is missing.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "task": {"type": "string", "description": "Single task prompt (`question` also accepted)."},
                        "question": {"type": "string", "description": "Alias for `task`."},
                        "source": {"type": "string", "description": "Optional document, code, or `tasks.md` path relative to `root`."},
                        "session": {"type": "string", "description": "Optional session key; defaults to `default`."},
                        "root": root_property()
                    }),
                    &[],
                )
            },
        },
        ToolSpec {
            name: "review",
            description: "Typed read-only code review: `audit`, `explain`, `check` (round-trip and documented contract; no tests), or `report`.",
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
        change_tool(
            "change",
            "Use this tool for all project-file edits (`write` is an equivalent alias): symbol+hash addressed edits (`symbol` + `content` replaces one function declaration/body, or `symbol` + `old_string`+`new_string` scopes a replacement inside it; guard with `expect_hashes: {\"path:function\": hash}` from `read` function_hashes), whole-file replacement/creation (`content`, `create`), focused `old_string`/`new_string`, multi-file `edits:[...]` transactions, and unified patches. Prefer `symbol` when editing a function so moved/duplicate text is unambiguous; `old_string` misses report the nearest line and whitespace-only matches, and `edits:[...]` reports all failing items at once across independent files. Do not use Bash, Python heredocs, sed, or redirection to modify project files; reserve shell for builds and tests. Preview with `write:false` only when inspecting a risky change; for routine edits call once with `write:true`. A dirty tree auto-snapshots the edited file itself; pass `snapshot_files` to overlay other dirty files (a new file needs no snapshot). `.sh`/`.bash` files are syntax-gated with `bash -n`; `.rs`/`.py`/`.ts`/`.md`/`.json` commands use their own gates. Small code edits default `red_before` optional: a green suite writes with a labelled weak-oracle warning instead of forcing a new test; set `red_before` required to demand a covering test that fails on the old production (existing functions need an assert-red; compile-red is accepted only for a new surface). `suite` overrides the derived test; runs are capped at 180s and cancelled runs still land with a warning. `suggest` adds ranked follow-up hints; `expect_hashes` refuses stale hints.",
        ),
        change_tool(
            "write",
            "Use this tool for all project-file edits (visible alias of `change`; identical schema and preview-first gate): whole-file, symbol+hash, `old_string`+`new_string`, multi-file `edits:[...]`, and unified patch writes. Do not use Bash, Python heredocs, sed, or redirection to modify project files; reserve shell for builds and tests. Preview with `write:false` only when inspecting a risky change; for routine edits call once with `write:true`.",
        ),
        ToolSpec {
            name: "optimize",
            description: "Preview or apply fold-aware rewrites and dead cuts for code, or invariance-witnessed condensation for prose. Set `write:true` to apply through the gate.",
            read_only: false,
            schema: || {
                (
                    json!({
                        "target": {"type": "string", "description": "A file, directory, `FILE:FN`, or `fn NAME in FILE` (`path` is accepted as an alias)."},
                        "path": {"type": "string", "description": "Alias for `target`."},
                        "write": {"type": "boolean", "description": "Apply the gated rewrite, or save a prose condensation copy. Default false.", "default": false},
                        "lossy": {"type": "boolean", "description": "For prose, save a labelled lossy summary beside the source instead of overwriting; never sound. Default false.", "default": false},
                        "expect_hashes": {"type": "object", "additionalProperties": {"type": "string"}, "description": "Optional stale-hint guard; a changed hash refuses before writing."},
                        "root": root_property()
                    }),
                    &["target"],
                )
            },
        },
        ToolSpec {
            name: "generate_code",
            description: "Preview or apply additive code from a feature `document` or explicit `prompt` (Feature/Inputs/Outputs/Acceptance). Set `write:true` to apply through the gate; never deletes or overwrites.",
            read_only: false,
            schema: || {
                (
                    json!({
                        "document": {"type": "string", "description": "Path to a feature document, relative to `root` or absolute."},
                        "prompt": {"type": "string", "description": "Explicit Feature:/Inputs:/Outputs:/Acceptance: prompt."},
                        "write": {"type": "boolean", "description": "Apply the cited Generate rows through the gate. Default false.", "default": false},
                        "root": root_property()
                    }),
                    &[],
                )
            },
        },
        ToolSpec {
            name: "gate",
            description: "Read-only check: witness a working diff/patch or applied `plan`, or verify a persisted `receipt`. Reports witnessed/verified/clean or the named refusal.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "plan": {"type": "string", "description": "An applied change-plan/v1 receipt path to witness."},
                        "receipt": {"type": "string", "description": "A persisted receipt or change-plan path to verify against current files."},
                        "diff": {"type": "string", "description": "Patch file path or `-` for stdin."},
                        "base": {"type": "string", "description": "Base revision for a working diff."},
                        "test": {"type": "string", "description": "Optional suite command."},
                        "json": {"type": "boolean", "description": "Return JSON.", "default": false},
                        "root": root_property()
                    }),
                    &[],
                )
            },
        },
        ToolSpec {
            name: "undo",
            description: "Restore the latest session-local plan when its post-plan hashes still match. Version control remains durable recovery.",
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
        ToolSpec {
            name: "inspect_image",
            description: "Assess local images (advisory, not attested). Stills: .jpg/.jpeg/.png. Pass `path` for one image, or `paths` for 2-3 images (optional `roles` labels); each image is assessed independently and the caller compares returned descriptions, never a model cross-image comparison. For one composite strip image, `panels` accepts at most 3 panels in a single horizontal or vertical strip (`1`, `2x1`, `1x2`, `3x1`, or `1x3`; never mixed grids like `2x2`) with optional `roles`; each panel is assessed separately. Comparison and side-by-side prompts are allowed and follow the same independent-description workflow. Use `inspect_video` for clips.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "path": {"type": "string", "description": "One image path, relative to `root` or the server's working directory."},
                        "paths": {"type": "array", "items": {"type": "string"}, "description": "2-3 image paths for side-by-side comparison requests; each gets its own labelled description and vision call(s), with no cross-image comparison."},
                        "question": {"type": "string", "description": "Optional focus question; omit for the default overall/objects/oddities review. Comparison prompts are allowed: each image or panel is assessed independently, with no model comparison across images/panels."},
                        "panels": {"type": ["string", "integer"], "description": "Optional single-strip grid for one composite image: `1`, `2x1`, `1x2`, `3x1`, or `1x3` (integer 2 is 2x1, 3 is 3x1); at most 3 panels per call, never mixed grids like `2x2`. Omit for a single frame; an auto-detected contact sheet asks for this option."},
                        "roles": {"type": "array", "items": {"type": "string"}, "description": "Optional labels for each panel or image (up to 3), e.g. [\"source\", \"render\"]."},
                        "region": {"type": "string", "description": "Optional focus box `x1,y1,x2,y2` in pixels."},
                        "root": root_property()
                    }),
                    &[],
                )
            },
        },
        ToolSpec {
            name: "inspect_video",
            description: "Assess a short local video clip (advisory, not attested). Clips: .mp4/.webm up to 4 seconds; sampled frame review. One video file per call; use `inspect_image` for stills and tile grids.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "path": {"type": "string", "description": "Video path, relative to `root` or the server's working directory."},
                        "question": {"type": "string", "description": "Optional focus question; omit for the default scene/motion/oddities review."},
                        "region": {"type": "string", "description": "Optional focus box `x1,y1,x2,y2` in pixels."},
                        "root": root_property()
                    }),
                    &["path"],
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
        "annotations": {
            "readOnlyHint": spec.read_only
        },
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
    fn explicit_strip_grids_accept_one_to_three_and_reject_mixed_or_bigger() {
        for panels in [
            json!(1),
            json!("1x1"),
            json!(2),
            json!("2x1"),
            json!("1x2"),
            json!(3),
            json!("3x1"),
            json!("1x3"),
        ] {
            assert!(
                parse(
                    "inspect_image",
                    &json!({"path": "sheet.png", "panels": panels})
                )
                .is_ok(),
                "{panels}"
            );
            assert!(
                parse(
                    "ask",
                    &json!({"question": "compare", "source": "sheet.png", "panels": panels})
                )
                .is_ok(),
                "{panels}"
            );
        }
        for panels in [
            json!("2x2"),
            json!(4),
            json!(5),
            json!("4x1"),
            json!("3x2"),
            json!("4x4"),
        ] {
            let error = parse(
                "inspect_image",
                &json!({"path": "sheet.png", "panels": panels}),
            )
            .expect_err("disallowed panels");
            assert!(
                error.contains("at most 3 panels per call"),
                "{panels}: {error}"
            );
            assert!(
                error.contains("single horizontal or vertical strip"),
                "{panels}: {error}"
            );
            assert!(
                error.contains("max 3 panels, single strip only"),
                "{panels}: {error}"
            );
        }
        let roles = parse(
            "inspect_image",
            &json!({
                "path": "sheet.png",
                "panels": "3x1",
                "roles": ["left", "mid", "right"]
            }),
        )
        .expect("three roles");
        let Operation::InspectImage(args) = roles else {
            panic!("inspect image");
        };
        assert_eq!(args.roles.as_deref(), Some("left,mid,right"));
        let quoted = parse(
            "inspect_image",
            &json!({"path": "sheet.png", "panels": "\"1x3\""}),
        )
        .expect("quoted panel grid");
        let Operation::InspectImage(args) = quoted else {
            panic!("inspect image");
        };
        assert_eq!(args.panels.as_deref(), Some("1x3"));
    }

    #[test]
    fn image_and_video_tools_are_separate() {
        let image = parse(
            "inspect_image",
            &json!({"path": "shot.png", "panels": "2x1", "roles": ["a", "b"]}),
        )
        .expect("image");
        assert_eq!(image.canonical_name(), "inspect_image");
        assert_eq!(
            image.cli_args(),
            vec![
                "inspect-media",
                "shot.png",
                "--panels",
                "2x1",
                "--roles",
                "a,b"
            ]
        );
        let video = parse("inspect_video", &json!({"path": "clip.mp4"})).expect("video");
        assert_eq!(video.canonical_name(), "inspect_video");
        assert_eq!(video.cli_args(), vec!["inspect-media", "clip.mp4"]);
        let wrong_image = parse("inspect_image", &json!({"path": "clip.mp4"}))
            .expect_err("video path on image tool");
        assert!(wrong_image.contains("use `inspect_video`"), "{wrong_image}");
        let wrong_video = parse("inspect_video", &json!({"path": "shot.png"}))
            .expect_err("image path on video tool");
        assert!(wrong_video.contains("use `inspect_image`"), "{wrong_video}");
        let panels = parse(
            "inspect_video",
            &json!({"path": "clip.webm", "panels": "2x1"}),
        )
        .expect_err("panels on video");
        assert!(panels.contains("belongs to `inspect_image`"), "{panels}");
        let compat_image =
            parse("inspect_media", &json!({"path": "shot.png"})).expect("compat image");
        assert_eq!(compat_image.canonical_name(), "inspect_image");
        let compat_video =
            parse("inspect_media", &json!({"path": "clip.mp4"})).expect("compat video");
        assert_eq!(compat_video.canonical_name(), "inspect_video");
    }

    #[test]
    fn inspect_image_accepts_multiple_paths_with_roles_and_refuses_conflicts() {
        let op = parse(
            "inspect_image",
            &json!({
                "paths": ["source.png", "render.png"],
                "roles": ["source", "render"],
                "question": "Compare side by side."
            }),
        )
        .expect("multi image");
        assert_eq!(op.canonical_name(), "inspect_image");
        assert_eq!(
            op.cli_args(),
            vec![
                "inspect-media",
                "source.png",
                "render.png",
                "Compare side by side.",
                "--roles",
                "source,render"
            ]
        );
        let both = parse(
            "inspect_image",
            &json!({"path": "a.png", "paths": ["b.png"]}),
        )
        .expect_err("path and paths");
        assert!(both.contains("either `path` or `paths`"), "{both}");
        let panels = parse(
            "inspect_image",
            &json!({"paths": ["a.png", "b.png"], "panels": "2x1"}),
        )
        .expect_err("panels with paths");
        assert!(panels.contains("without `panels`"), "{panels}");
        let four = parse(
            "inspect_image",
            &json!({"paths": ["a.png", "b.png", "c.png", "d.png"]}),
        )
        .expect_err("four images");
        assert!(four.contains("at most 3 images"), "{four}");
        let videos =
            parse("inspect_video", &json!({"paths": ["a.mp4", "b.mp4"]})).expect_err("two videos");
        assert!(videos.contains("one video path"), "{videos}");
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
            ("rheo-inspect-image", "inspect_image"),
            ("rheo-inspect-video", "inspect_video"),
            ("inspect_img", "inspect_image"),
            ("rheo-change", "change"),
            ("write", "change"),
            ("rheo-write", "change"),
            ("rheo_write", "change"),
            ("rheo-undo", "undo"),
            ("rheo-verify", "verify"),
            ("rheo-gate", "gate"),
            ("help", "help"),
            ("rheo-help", "help"),
            ("rheo_help", "help"),
        ] {
            assert_eq!(canonical_name(alias), Some(canonical), "{alias}");
        }
        let help = parse("help", &json!({})).expect("help");
        assert_eq!(help.canonical_name(), "help");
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
        let explicit = parse(
            "change",
            &json!({"path": "src/lib.rs", "content": "fn f() {}", "write": true}),
        )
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
        let alias_preview = parse("write", &args).expect("write alias preview");
        assert_eq!(alias_preview.canonical_name(), "edit");
        let (cli, cleanup) = alias_preview.prepare_cli().expect("write alias cli");
        assert!(!cli.contains(&"--write".to_string()), "{cli:?}");
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let alias_write = parse(
            "write",
            &json!({"path": "src/lib.rs", "content": "fn f() {}", "write": true}),
        )
        .expect("write alias apply");
        let (cli, cleanup) = alias_write.prepare_cli().expect("write alias apply cli");
        assert!(cli.contains(&"--write".to_string()), "{cli:?}");
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let legacy = parse("rheo_write", &args).expect("legacy rheo_write");
        let (cli, cleanup) = legacy.prepare_cli().expect("legacy cli");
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
        let patch =
            json!({"content": "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-a\n+b\n"});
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
    fn incremental_edit_accepts_camel_case_client_aliases() {
        let dir = std::env::temp_dir().join(format!("rheo-op-camel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("lib.rs");
        std::fs::write(&file, "fn a() {}\nfn b() {}\n").expect("write");
        let path = file.display().to_string();
        let op = parse(
            "change",
            &json!({
                "path": path,
                "oldString": "fn b() {}",
                "new_string": "fn b() { let y = 2; }",
                "write": true
            }),
        )
        .expect("camel oldString");
        let Operation::Edit(edit) = &op else {
            panic!("edit operation");
        };
        assert_eq!(edit.old_string.as_deref(), Some("fn b() {}"));
        assert_eq!(edit.new_string.as_deref(), Some("fn b() { let y = 2; }"));
        let (cli, cleanup) = op.prepare_cli().expect("old/new cli");
        let proposed = cli
            .windows(2)
            .find_map(|pair| (pair[0] == "--from").then(|| pair[1].clone()))
            .expect("from temp");
        assert_eq!(
            std::fs::read_to_string(&proposed).expect("proposed"),
            "fn a() {}\nfn b() { let y = 2; }\n"
        );
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let multi = parse(
            "change",
            &json!({
                "edits": [{
                    "filePath": path,
                    "oldString": "fn a() {}",
                    "newString": "fn a() { let x = 1; }",
                    "replaceAll": true
                }]
            }),
        )
        .expect("camel edit item");
        let Operation::Edit(edit) = &multi else {
            panic!("edit operation");
        };
        assert_eq!(edit.edits.len(), 1);
        assert_eq!(edit.edits[0].path, path);
        assert_eq!(edit.edits[0].old_string.as_deref(), Some("fn a() {}"));
        assert_eq!(
            edit.edits[0].new_string.as_deref(),
            Some("fn a() { let x = 1; }")
        );
        assert!(edit.edits[0].replace_all);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn review_modes_build_the_typed_ask_prompt() {
        for (arguments, expected) in [
            (
                json!({"path": "src/lib.rs", "mode": "audit"}),
                "audit src/lib.rs",
            ),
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
        let bad_mode =
            parse("review", &json!({"path": "src/lib.rs", "mode": "bogus"})).expect_err("bad mode");
        assert!(bad_mode.contains("mode"), "{bad_mode}");
        let bad_function = parse(
            "review",
            &json!({"path": "src/lib.rs", "mode": "audit", "function": "count"}),
        )
        .expect_err("function with audit");
        assert!(bad_function.contains("function"), "{bad_function}");
    }

    #[test]
    fn media_aliases_resolve_to_separate_image_and_video_operations() {
        assert_eq!(canonical_name("inspect_media"), Some("inspect_media"));
        for name in [
            "inspect_image",
            "rheo_inspect_image",
            "rheo-inspect-image",
            "rheo_inspect_img",
            "read_image",
            "read_screenshot",
        ] {
            assert_eq!(canonical_name(name), Some("inspect_image"), "{name}");
            let operation = parse(name, &json!({"path": "image.png"})).unwrap();
            assert_eq!(operation.canonical_name(), "inspect_image", "{name}");
        }
        for name in ["inspect_video", "rheo_inspect_video", "rheo-inspect-video"] {
            assert_eq!(canonical_name(name), Some("inspect_video"), "{name}");
            let operation = parse(name, &json!({"path": "clip.mp4"})).unwrap();
            assert_eq!(operation.canonical_name(), "inspect_video", "{name}");
        }
    }

    #[test]
    fn optimize_accepts_path_as_alias_for_target() {
        let operation = parse("optimize", &json!({"path": "src/lib.rs"})).expect("optimize");
        assert_eq!(operation.canonical_name(), "optimize");
        assert_eq!(operation.cli_args(), vec!["optimize", "src/lib.rs"]);
    }

    #[test]
    fn advertised_tools_are_the_compact_prefix_neutral_surface() {
        let names: Vec<&str> = tools().iter().map(|tool| tool.name).collect();
        assert_eq!(
            names,
            vec![
                "help",
                "read",
                "grep",
                "ask",
                "agent_task",
                "review",
                "change",
                "write",
                "optimize",
                "generate_code",
                "gate",
                "undo",
                "inspect_image",
                "inspect_video",
            ]
        );
        let change = tools()
            .into_iter()
            .find(|tool| tool.name == "change")
            .expect("change");
        let write_tool = tools()
            .into_iter()
            .find(|tool| tool.name == "write")
            .expect("write");
        assert_eq!((change.schema)().0, (write_tool.schema)().0);
        let (properties, _) = (change.schema)();
        for hidden in ["target", "lossy", "document", "prompt"] {
            assert!(properties.get(hidden).is_none(), "{hidden} leaked");
        }
        for alias in ["edit", "summarize", "move", "verify", "rheo-help"] {
            assert!(canonical_name(alias).is_some(), "hidden alias {alias}");
        }
        assert_eq!(canonical_name("write"), Some("change"));
        assert_eq!(canonical_name("help"), Some("help"));
        assert_eq!(canonical_name("rheo-help"), Some("help"));
    }

    #[test]
    fn edit_tools_describe_the_required_workflow_for_agents() {
        let tools = tools();
        let change = tools
            .iter()
            .find(|tool| tool.name == "change")
            .expect("change");
        assert!(
            change
                .description
                .contains("Do not use Bash, Python heredocs"),
            "{}",
            change.description
        );
        assert!(
            change.description.contains("call once with `write:true`"),
            "{}",
            change.description
        );
        let write = tools
            .iter()
            .find(|tool| tool.name == "write")
            .expect("write");
        assert!(
            write
                .description
                .contains("Do not use Bash, Python heredocs"),
            "{}",
            write.description
        );
        assert!(
            write.description.contains("call once with `write:true`"),
            "{}",
            write.description
        );
        for name in ["read", "grep"] {
            let tool = tools.iter().find(|tool| tool.name == name).expect(name);
            assert!(
                tool.description.contains("Prefer over shell"),
                "{}: {}",
                name,
                tool.description
            );
        }
    }

    #[test]
    fn gate_routes_receipt_verification_separately_from_plan_witness() {
        let gate = parse("gate", &json!({"receipt": "r.heal.json", "json": true})).expect("gate");
        assert_eq!(
            gate.cli_args(),
            vec![
                "gate".to_string(),
                "--receipt".to_string(),
                "r.heal.json".to_string(),
                "--json".to_string(),
            ]
        );
        let plan = parse("gate", &json!({"plan": "p.json"})).expect("plan");
        assert_eq!(
            plan.cli_args(),
            vec![
                "gate".to_string(),
                "--plan".to_string(),
                "p.json".to_string()
            ]
        );
    }

    #[test]
    fn edits_parse_as_one_transaction_and_reject_conflicts() {
        let operation = parse(
            "change",
            &json!({"edits": [
                {"path": "src/lib.rs", "old_string": "a", "new_string": "b"},
                {"path": "new.md", "content": "# New\n", "create": true}
            ]}),
        )
        .expect("multi-edit");
        let Operation::Edit(edit) = &operation else {
            panic!("edit operation");
        };
        assert_eq!(edit.edits.len(), 2);
        assert!(edit.edits[1].create);
        let dir = std::env::temp_dir().join(format!("rheo-op-edits-base-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).expect("dir");
        std::fs::write(dir.join("src/lib.rs"), "fn a() {}\n").expect("lib");
        std::fs::write(dir.join("notes.txt"), "base\n").expect("notes");
        for args in [
            vec!["init", "-q"],
            vec!["add", "."],
            vec![
                "-c",
                "user.email=fixture@example.com",
                "-c",
                "user.name=fixture",
                "commit",
                "-q",
                "-m",
                "base",
            ],
        ] {
            assert!(
                std::process::Command::new("git")
                    .arg("-C")
                    .arg(&dir)
                    .args(&args)
                    .status()
                    .expect("git")
                    .success()
            );
        }
        std::fs::write(dir.join("notes.txt"), "dirty\n").expect("dirty notes");
        let with_base = parse(
            "change",
            &json!({
                "root": dir.display().to_string(),
                "edits": [{"path": "src/lib.rs", "old_string": "fn a() {}", "new_string": "fn a() { }"}],
                "base": "HEAD"
            }),
        )
        .expect("base with edits");
        let Operation::Edit(edit) = &with_base else {
            panic!("edit operation");
        };
        assert_eq!(edit.base.as_deref(), Some("HEAD"));
        let (cli, cleanup) = with_base.prepare_cli().expect("edits cli");
        assert!(
            cli.windows(2)
                .any(|pair| pair[0] == "--base" && pair[1] == "HEAD"),
            "{cli:?}"
        );
        assert!(
            !cli.iter().any(|arg| arg == "--snapshot-file"),
            "clean target with base needs no snapshot: {cli:?}"
        );
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let auto_base = parse(
            "change",
            &json!({
                "root": dir.display().to_string(),
                "edits": [{"path": "src/lib.rs", "old_string": "fn a() {}", "new_string": "fn a() {  }"}]
            }),
        )
        .expect("dirty tree clean-target edits");
        let (cli, cleanup) = auto_base.prepare_cli().expect("auto base edits cli");
        assert!(
            cli.windows(2)
                .any(|pair| pair[0] == "--base" && pair[1] == "HEAD"),
            "{cli:?}"
        );
        assert!(
            !cli.iter().any(|arg| arg == "--snapshot-file"),
            "clean target needs no snapshot: {cli:?}"
        );
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        std::fs::write(dir.join("src/new.rs"), "fn a() -> i64 { 1 }\n").expect("untracked");
        let untracked = parse(
            "change",
            &json!({
                "root": dir.display().to_string(),
                "edits": [{"path": "src/new.rs", "old_string": "1", "new_string": "2"}],
                "base": "HEAD"
            }),
        )
        .expect("untracked edits");
        let (cli, cleanup) = untracked.prepare_cli().expect("untracked edits cli");
        assert!(
            cli.windows(2)
                .any(|pair| pair[0] == "--snapshot-file" && pair[1] == "src/new.rs"),
            "{cli:?}"
        );
        if let Some(path) = cleanup {
            let _ = std::fs::remove_file(path);
        }
        let _ = std::fs::remove_dir_all(&dir);
        let combined = parse(
            "change",
            &json!({"path": "src/lib.rs", "content": "x", "edits": [{"path": "a", "content": "b"}]}),
        )
        .expect_err("both shapes");
        assert!(combined.contains("not both"), "{combined}");
        let create_old = parse(
            "change",
            &json!({"edits": [{"path": "a", "old_string": "x", "new_string": "y", "create": true}]}),
        )
        .expect_err("create with old");
        assert!(create_old.contains("whole-file `content`"), "{create_old}");
        let both = parse(
            "change",
            &json!({"edits": [{"path": "a", "content": "x", "old_string": "y", "new_string": "z"}]}),
        )
        .expect_err("both fields");
        assert!(both.contains("not both"), "{both}");
    }

    #[test]
    fn multi_edit_patch_is_minimal_for_small_edits_and_creates_files() {
        let new_file = file_patch("scripts/new.sh", None, "echo ok").expect("new patch");
        assert!(
            new_file.contains("--- /dev/null\n+++ b/scripts/new.sh\n"),
            "{new_file}"
        );
        assert!(new_file.contains("+echo ok\n"), "{new_file}");
        assert!(
            new_file.contains("\\ No newline at end of file\n"),
            "{new_file}"
        );
        let before = (1..=50).map(|n| format!("line {n}\n")).collect::<String>();
        let after = before
            .replace("line 25\n", "line twenty-five\n")
            .replace("line 40\n", "line forty\n");
        let changed = file_patch("src/lib.rs", Some(&before), &after).expect("changed patch");
        assert!(
            changed.contains("--- a/src/lib.rs\n+++ b/src/lib.rs\n"),
            "{changed}"
        );
        assert!(
            changed.contains("-line 25\n+line twenty-five\n"),
            "{changed}"
        );
        assert!(changed.contains("-line 40\n+line forty\n"), "{changed}");
        let summary = rheo_host::write_report::diff_summary(&changed);
        assert_eq!(summary["added"], 2, "{changed}");
        assert_eq!(summary["removed"], 2, "{changed}");
        assert!(
            !changed.contains("-line 1\n"),
            "minimal diff must keep unchanged context: {changed}"
        );
        let empty = file_patch("empty.md", None, "").expect("empty patch");
        assert!(empty.contains("--- /dev/null\n+++ b/empty.md\n"), "{empty}");
        assert!(!empty.contains("@@"), "{empty}");
    }

    #[test]
    fn symbol_edits_are_scoped_and_near_matches_are_explained() {
        let dir = std::env::temp_dir().join(format!("rheo-symbol-edit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("lib.rs");
        let source = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += *value;\n    }\n    sum\n}\n\npub struct A;\nimpl A {\n    pub fn get(&self) -> i64 { 1 }\n}\n\npub struct B;\nimpl B {\n    pub fn get(&self) -> i64 { 2 }\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn total_adds() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n\nmod alpha {\n    pub fn shared() -> i64 { 1 }\n}\n\nmod beta {\n    pub fn shared() -> i64 { 2 }\n}\n";
        std::fs::write(&file, source).expect("write");
        let path = file.to_string_lossy().to_string();
        let proposed_from = |op: crate::operations::Operation| -> (String, Option<PathBuf>) {
            let (cli, cleanup) = op.prepare_cli().expect("prepare symbol edit");
            let from = cli
                .windows(2)
                .find_map(|pair| (pair[0] == "--from").then(|| pair[1].clone()))
                .expect("--from");
            let text = std::fs::read_to_string(&from).expect("proposed");
            (text, cleanup)
        };

        let op = parse(
            "change",
            &json!({
                "path": path,
                "symbol": "total",
                "content": "pub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}"
            }),
        )
        .expect("symbol replacement");
        let (proposed, cleanup) = proposed_from(op);
        assert!(proposed.contains("values.iter().sum()"), "{proposed}");
        assert!(
            proposed.contains("pub fn get(&self) -> i64 { 1 }"),
            "{proposed}"
        );
        if let Some(cleanup) = cleanup {
            let _ = std::fs::remove_file(cleanup);
        }

        let op = parse(
            "change",
            &json!({
                "path": path,
                "symbol": "total",
                "old_string": "sum += *value;",
                "new_string": "sum += *value * 2;"
            }),
        )
        .expect("scoped replacement");
        let (proposed, cleanup) = proposed_from(op);
        assert!(proposed.contains("sum += *value * 2;"), "{proposed}");
        assert!(
            proposed.contains("pub fn get(&self) -> i64 { 2 }"),
            "{proposed}"
        );
        if let Some(cleanup) = cleanup {
            let _ = std::fs::remove_file(cleanup);
        }

        let op = parse(
            "change",
            &json!({
                "symbol": format!("{path}::total"),
                "old_string": "sum += *value;",
                "new_string": "sum += *value * 3;"
            }),
        )
        .expect("path::symbol");
        let (proposed, cleanup) = proposed_from(op);
        assert!(proposed.contains("sum += *value * 3;"), "{proposed}");
        if let Some(cleanup) = cleanup {
            let _ = std::fs::remove_file(cleanup);
        }

        let ambiguous = parse(
            "change",
            &json!({"path": path, "symbol": "get", "content": "pub fn get() {}"}),
        )
        .expect("parse ambiguous symbol");
        let error = ambiguous.prepare_cli().expect_err("ambiguous symbol");
        assert!(error.contains("matches 2 functions"), "{error}");
        assert!(
            error.contains("A.get") && error.contains("B.get"),
            "{error}"
        );
        assert!(error.contains("hash "), "{error}");

        let scoped_miss = parse(
            "change",
            &json!({
                "path": path,
                "symbol": "total_adds",
                "old_string": "assert_eq!(super::total(&[1, 2]), 99);",
                "new_string": "assert_eq!(super::total(&[1, 2]), 3);"
            }),
        )
        .expect("parse scoped near miss");
        let error = scoped_miss.prepare_cli().expect_err("scoped near miss");
        assert!(error.contains("line(s) 23-23"), "{error}");

        let wrong = parse(
            "change",
            &json!({
                "path": path,
                "old_string": "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += *value;\n    }\n    sum + 1\n}",
                "new_string": "changed"
            }),
        )
        .expect("parse near miss");
        let error = wrong.prepare_cli().expect_err("near miss");
        assert!(error.contains("old_string was not found"), "{error}");
        assert!(error.contains("nearest match"), "{error}");
        assert!(error.contains("nearest match is line(s) 1-7"), "{error}");

        let whitespace = parse(
            "change",
            &json!({
                "path": path,
                "old_string": "let mut sum = 0;\nfor value in values {\n    sum += *value;\n}",
                "new_string": "values.iter().sum()"
            }),
        )
        .expect("parse whitespace miss");
        let error = whitespace.prepare_cli().expect_err("whitespace mismatch");
        assert!(
            error.contains("differs only in whitespace/indentation"),
            "{error}"
        );

        let duplicate = parse(
            "change",
            &json!({"path": path, "old_string": "pub fn get(&self) -> i64", "new_string": "pub fn put(&self) -> i64"})
        )
        .expect("parse duplicate old");
        let error = duplicate.prepare_cli().expect_err("duplicate old");
        assert!(error.contains("matches 2 times"), "{error}");
        assert!(error.contains("line(s) 11, 16"), "{error}");

        let op = parse(
            "change",
            &json!({
                "path": path,
                "symbol": "tests::total_adds",
                "old_string": "3",
                "new_string": "4"
            }),
        )
        .expect("test symbol");
        let (proposed, cleanup) = proposed_from(op);
        assert!(
            proposed.contains("assert_eq!(super::total(&[1, 2]), 4)"),
            "{proposed}"
        );
        if let Some(cleanup) = cleanup {
            let _ = std::fs::remove_file(cleanup);
        }

        let op = parse(
            "change",
            &json!({
                "path": path,
                "symbol": "alpha::shared",
                "content": "pub fn shared() -> i64 { 9 }"
            }),
        )
        .expect("module symbol");
        let (proposed, cleanup) = proposed_from(op);
        assert!(
            proposed.contains("pub fn shared() -> i64 { 9 }"),
            "{proposed}"
        );
        if let Some(cleanup) = cleanup {
            let _ = std::fs::remove_file(cleanup);
        }

        let ambiguous_shared = parse(
            "change",
            &json!({"path": path, "symbol": "shared", "content": "pub fn shared() {}"}),
        )
        .expect("parse ambiguous module symbol");
        let error = ambiguous_shared
            .prepare_cli()
            .expect_err("ambiguous module symbol");
        assert!(error.contains("matches 2 functions"), "{error}");
        assert!(
            error.contains("alpha::shared") && error.contains("beta::shared"),
            "{error}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nearest_match_prefers_the_whole_block_over_a_shared_first_line() {
        let source =
            "#[test]\nfn alpha() {\n    let x = 1;\n}\n\n#[test]\nfn beta() {\n    let y = 2;\n}\n";
        let detail = nearest_match_detail(source, "#[test]\nfn gamma() {\n    let y = 2;\n}")
            .expect("detail");
        assert!(detail.contains("3 of 4 lines match"), "{detail}");
        assert!(detail.contains("- fn gamma() {"), "{detail}");
        assert!(detail.contains("+    7: fn beta() {"), "{detail}");
        assert!(!detail.contains("fn alpha"), "{detail}");
        assert!(!detail.contains("similarity 100%"), "{detail}");
    }

    #[test]
    fn double_escaped_old_string_explains_the_unescaped_match() {
        let source = "alpha\n\"support_frames\": frames_json,\nbeta\n";
        let error = replace_with_diagnostics(
            source,
            "probe.rs",
            "\\\"support_frames\\\": frames_json,\\nbeta",
            "replaced",
            false,
        )
        .expect_err("double-escaped old_string must not silently match");
        assert!(error.contains("literal escape sequences"), "{error}");
        assert!(error.contains("line(s) 2"), "{error}");
        assert!(error.contains("old_string line 1:"), "{error}");
        assert!(error.contains("double-escaping"), "{error}");
    }

    #[test]
    fn multi_edit_reports_all_missing_old_strings_in_the_same_file() {
        let dir = std::env::temp_dir().join(format!("rheo-multi-same-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&dir)
            .status()
            .expect("git init");
        std::fs::write(dir.join("same.txt"), "one\ntwo\nthree\n").expect("same");
        std::process::Command::new("git")
            .args(["add", "."])
            .current_dir(&dir)
            .status()
            .expect("git add");
        std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "-m",
                "init",
            ])
            .current_dir(&dir)
            .status()
            .expect("git commit");
        let op = parse(
            "change",
            &json!({
                "root": dir.display().to_string(),
                "edits": [
                    {"path": "same.txt", "old_string": "MISS_1", "new_string": "a"},
                    {"path": "same.txt", "old_string": "MISS_2", "new_string": "b"}
                ]
            }),
        )
        .expect("parse");
        let Operation::Edit(edit) = op else {
            panic!("edit");
        };
        let error = prepare_multi_edit(&edit).expect_err("both edits fail");
        assert!(error.contains("edits[0]"), "{error}");
        assert!(error.contains("edits[1]"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_operation_parses_batch_sections_and_meta_only() {
        let meta =
            parse("read", &json!({"path": "src/lib.rs", "meta_only": true})).expect("meta_only");
        assert!(meta.cli_args().contains(&"--meta-only".to_string()));
        let Operation::Read(args) = meta else {
            panic!("read");
        };
        assert!(args.meta_only);
        assert!(args.reads.is_empty());

        let sections = parse(
            "read",
            &json!({
                "path": "src/lib.rs",
                "sections": [{"start_line": 1, "end_line": 2}, {"function": "alpha"}]
            }),
        )
        .expect("sections");
        assert!(sections.cli_args().contains(&"--batch-json".to_string()));
        let Operation::Read(args) = sections else {
            panic!("read");
        };
        assert_eq!(args.reads.len(), 2);
        assert_eq!(args.reads[0].path, "src/lib.rs");
        assert_eq!(args.reads[1].function.as_deref(), Some("alpha"));

        let batch = parse(
            "read",
            &json!({
                "reads": [
                    {"path": "a.rs", "start_line": 1, "end_line": 3},
                    {"path": "b.md", "meta_only": true}
                ]
            }),
        )
        .expect("reads");
        let Operation::Read(args) = batch else {
            panic!("read");
        };
        assert_eq!(args.reads.len(), 2);
        assert_eq!(args.reads[0].path, "a.rs");
        assert!(args.reads[1].meta_only);

        assert!(
            parse(
                "read",
                &json!({"path": "a.rs", "reads": [{"path": "b.rs"}]})
            )
            .is_err()
        );
        assert!(
            parse(
                "read",
                &json!({"sections": [{"start_line": 1, "end_line": 2}]})
            )
            .is_err()
        );
        assert!(parse("read", &json!({})).is_err());
    }

    #[test]
    fn multi_edit_reports_all_missing_old_strings_across_files() {
        let dir = std::env::temp_dir().join(format!("rheo-multi-edit-all-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(&dir)
            .status()
            .expect("git init");
        std::fs::write(dir.join("a.txt"), "alpha\n").expect("a");
        std::fs::write(dir.join("b.txt"), "beta\n").expect("b");
        std::process::Command::new("git")
            .args(["add", "."])
            .current_dir(&dir)
            .status()
            .expect("git add");
        std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-q",
                "-m",
                "init",
            ])
            .current_dir(&dir)
            .status()
            .expect("git commit");
        let op = parse(
            "change",
            &json!({
                "root": dir.display().to_string(),
                "edits": [
                    {"path": "a.txt", "old_string": "MISSING_A", "new_string": "x"},
                    {"path": "b.txt", "old_string": "MISSING_B", "new_string": "y"}
                ]
            }),
        )
        .expect("parse");
        let Operation::Edit(edit) = op else {
            panic!("edit");
        };
        let error = prepare_multi_edit(&edit).expect_err("both edits fail");
        assert!(error.contains("edits[0]"), "{error}");
        assert!(error.contains("edits[1]"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn relative_edit_path_normalizes_and_names_target_root() {
        let base = std::env::temp_dir().join(format!("rheo-relative-edit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let repo = base.join("repo");
        let sibling = base.join("sibling");
        std::fs::create_dir_all(repo.join(".git")).expect("repo");
        std::fs::create_dir_all(sibling.join(".git")).expect("sibling");
        std::fs::write(repo.join("doc.md"), "local\n").expect("local");
        std::fs::write(sibling.join("feedback.md"), "feedback\n").expect("sibling file");
        let repo = repo.canonicalize().expect("canonical repo");
        let sibling = sibling.canonicalize().expect("canonical sibling");
        let inside = resolve_edit_target(&repo, &format!("{}/../repo/doc.md", repo.display()));
        assert_eq!(
            relative_edit_path(&repo, &inside).expect("dotdot inside root"),
            "doc.md"
        );
        let outside = sibling.join("feedback.md");
        let error = relative_edit_path(&repo, &outside).expect_err("outside root");
        assert!(error.contains("outside workspace root"), "{error}");
        assert!(error.contains(&sibling.display().to_string()), "{error}");
        assert!(error.contains("root:"), "{error}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn grep_operation_parses_patterns_greps_and_max_total_default() {
        let single = parse("grep", &json!({"pattern": "foo"})).expect("single");
        let Operation::Grep(args) = single else {
            panic!("grep");
        };
        assert_eq!(args.max_total_matches, 32);
        assert!(args.greps.is_empty());

        let patterns = parse(
            "grep",
            &json!({"path": "src/lib.rs", "patterns": ["foo", "bar"], "max_total_matches": 10}),
        )
        .expect("patterns");
        assert!(patterns.cli_args().contains(&"--batch-json".to_string()));
        let Operation::Grep(args) = patterns else {
            panic!("grep");
        };
        assert_eq!(args.greps.len(), 2);
        assert_eq!(args.greps[0].path.as_deref(), Some("src/lib.rs"));
        assert_eq!(args.greps[0].max_total_matches, 10);

        let batch = parse(
            "grep",
            &json!({
                "greps": [
                    {"pattern": "a|b", "regex": true, "path": "a.rs"},
                    {"pattern": "c", "path": "b.rs"}
                ]
            }),
        )
        .expect("greps");
        let Operation::Grep(args) = batch else {
            panic!("grep");
        };
        assert_eq!(args.greps.len(), 2);
        assert!(args.greps[0].regex);
        assert_eq!(args.greps[1].path.as_deref(), Some("b.rs"));

        assert!(parse("grep", &json!({"pattern": "a", "patterns": ["b"]})).is_err());
        assert!(
            parse(
                "grep",
                &json!({"patterns": ["a"], "greps": [{"pattern": "b"}]})
            )
            .is_err()
        );
        assert!(parse("grep", &json!({})).is_err());
    }

    #[test]
    fn explicit_subdir_root_is_not_widened_to_parent_git_repo() {
        let base = std::env::temp_dir().join(format!(
            "rheo-explicit-root-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&base);
        let repo = base.join("repo");
        let nested = repo.join("tmpagents/test");
        std::fs::create_dir_all(&nested).expect("nested");
        let status = std::process::Command::new("git")
            .args(["init", "-q"])
            .arg(&repo)
            .status()
            .expect("git init");
        assert!(status.success(), "git init failed");
        let expected = nested.canonicalize().expect("canonical nested");
        let from_abs = canonical_workspace_root(&nested, Some(nested.to_str().unwrap())).unwrap();
        assert_eq!(from_abs, expected, "absolute root stays nested");
        let from_rel = canonical_workspace_root(&repo, Some("tmpagents/test")).unwrap();
        assert_eq!(from_rel, expected, "relative root stays nested");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn code_workspace_ask_refusal_is_captured_in_stdout() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-ask-refusal-capture-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("src/lib.rs"), "pub fn total() {}\n").unwrap();
        let op = parse(
            "ask",
            &json!({"question": "who is the main character?", "root": dir.to_string_lossy()}),
        )
        .expect("ask");
        let result = execute_in_process_with_mode(&op, false).expect("in-process ask");
        assert!(
            result.stdout.contains("refused:"),
            "captured stdout: {:?}, stderr: {:?}",
            result.stdout,
            result.stderr
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
