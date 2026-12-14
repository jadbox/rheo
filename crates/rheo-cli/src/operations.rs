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
pub(crate) enum Operation {
    Ask(AskArgs),
    Edit(EditArgs),
    Optimize(OptimizeArgs),
    Summarize(SummarizeArgs),
    GenerateCode(GenerateArgs),
    InspectMedia(InspectMediaArgs),
    Undo(UndoArgs),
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
                let mut out = vec!["ask".to_string(), args.path.clone()];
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
            Self::Demo { dir } => vec!["demo".to_string(), dir.clone()],
        }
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
        "inspect_media" | "inspect" | "rheo_inspect_img" | "rheo_inspect_video" => {
            Some("inspect_media")
        }
        "undo" | "rheo_undo" => Some("undo"),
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

fn optional_panels(arguments: &Value) -> Option<String> {
    let panels = arguments.get("panels").and_then(Value::as_u64)?;
    if (1..=2).contains(&panels) {
        Some(panels.to_string())
    } else {
        None
    }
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
    let operation = match canonical {
        "ask" => Operation::Ask(AskArgs {
            question: required_text(arguments, "question")?,
            source: optional_text(arguments, "source"),
            panels: optional_panels(arguments),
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
            panels: optional_panels(arguments),
            region: optional_text(arguments, "region"),
            roles: optional_roles(arguments),
            root,
        }),
        "undo" => Operation::Undo(UndoArgs {
            root,
            session: optional_text(arguments, "session"),
            json: true,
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
            description: "Assess a local image or a short video (advisory, not attested). Images: .jpg/.jpeg/.png; `panels` splits a two-panel contact sheet and `roles` labels it. Video: .mp4/.webm up to 4 seconds. Boxes are estimates. Each panel is assessed independently; a comparison question refuses. Use for screenshots, renders, and frames; use `ask` for source code or docs.",
            read_only: true,
            schema: || {
                (
                    json!({
                        "path": {"type": "string", "description": "Media path, relative to `root` or the server's working directory."},
                        "question": {"type": "string", "description": "Optional focus question; omit for the default overall/objects/oddities review."},
                        "panels": {"type": "integer", "minimum": 1, "maximum": 2, "description": "For an image, split a contact sheet into a two-panel strip (1 or 2)."},
                        "region": {"type": "string", "description": "Optional focus box `x1,y1,x2,y2` in pixels."},
                        "roles": {"type": "array", "items": {"type": "string"}, "maxItems": 2, "description": "For a two-panel split, one role per panel left to right."},
                        "root": root_property()
                    }),
                    &["path"],
                )
            },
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
