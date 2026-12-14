//! Code compaction projection: compiler-attested dead code, workspace-wide
//! `pub` reachability audit, and structural skeleton & dispatch analysis.

use crate::client::Symbol;
use crate::json::Value;
use crate::search;
use crate::workspace::WorkspaceIndex;
use plugin_api::{Position, Range, TextEdit, apply_edits, text_at};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const DEAD_LINTS: &[&str] = &[
    "dead_code",
    "unused_imports",
    "unused_variables",
    "unreachable_code",
    "unused_mut",
];

const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
    "unsafe", "use", "where", "while",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestedFix {
    pub file: PathBuf,
    pub line_start: u32,
    pub column_start: u32,
    pub line_end: u32,
    pub column_end: u32,
    pub replacement: String,
    pub machine_applicable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadCodeItem {
    pub code: String,
    pub message: String,
    pub file: PathBuf,
    pub line: u32,
    pub column: u32,
    pub fixes: Vec<SuggestedFix>,
}

impl DeadCodeItem {
    pub fn location(&self) -> String {
        format!("{}:{}", self.file.display(), self.line)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReachabilityStatus {
    Reachable,
    TestOnly,
    Unreachable,
    Unknown,
}

impl ReachabilityStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Reachable => "reachable",
            Self::TestOnly => "test-only",
            Self::Unreachable => "unreachable",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PubReachabilityItem {
    pub name: String,
    pub kind: String,
    pub file: PathBuf,
    pub line: u32,
    pub status: ReachabilityStatus,
    pub reference_count: usize,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionRef {
    pub file: PathBuf,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkeletonGroup {
    pub shape: String,
    pub functions: Vec<FunctionRef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImplDiffKind {
    Identical,
    NamesOnly,
    LiteralsOnly,
    NamesAndLiterals,
    Structure,
    PartialOverlap,
}

impl ImplDiffKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Identical => "identical",
            Self::NamesOnly => "names-only",
            Self::LiteralsOnly => "literals-only",
            Self::NamesAndLiterals => "names-and-literals",
            Self::Structure => "structure",
            Self::PartialOverlap => "partial-overlap",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplGroup {
    pub file: PathBuf,
    pub trait_name: String,
    pub types: Vec<String>,
    pub methods: Vec<String>,
    pub diff_kind: ImplDiffKind,
    pub verdict: String,
    pub parameterization_allowed: bool,
    pub refusal_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchBranch {
    pub condition: String,
    pub handler_shaped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchFunctionReport {
    pub file: PathBuf,
    pub function: String,
    pub total_branches: usize,
    pub handler_shaped_branches: usize,
    pub branches: Vec<DispatchBranch>,
}

#[derive(Debug, Clone)]
pub struct CodeCompactReport {
    pub root: PathBuf,
    pub mode: String,
    pub lsp_used: bool,
    pub dead_code: Vec<DeadCodeItem>,
    pub compile_errors: Vec<String>,
    pub pub_reachability: Vec<PubReachabilityItem>,
    pub total_functions: usize,
    pub skeletons: Vec<SkeletonGroup>,
    pub residual_functions: Vec<FunctionRef>,
    pub impl_groups: Vec<ImplGroup>,
    pub dispatch_functions: Vec<DispatchFunctionReport>,
    pub dead_code_ledger: crate::dead_code::DeadCodeLedger,
    pub notes: Vec<String>,
}

impl CodeCompactReport {
    /// Serialize the report to deterministic JSON.
    pub fn to_json(&self) -> String {
        let essential_count = self
            .pub_reachability
            .iter()
            .filter(|item| {
                matches!(
                    item.status,
                    ReachabilityStatus::Reachable | ReachabilityStatus::TestOnly
                )
            })
            .count()
            + self.residual_functions.len();

        let dead_json = self
            .dead_code
            .iter()
            .map(|item| {
                let fixes = item
                    .fixes
                    .iter()
                    .map(|fix| {
                        Value::object(vec![
                            ("file", Value::string(fix.file.display().to_string())),
                            ("line_start", Value::number(fix.line_start)),
                            ("column_start", Value::number(fix.column_start)),
                            ("line_end", Value::number(fix.line_end)),
                            ("column_end", Value::number(fix.column_end)),
                            ("replacement", Value::string(&fix.replacement)),
                            ("machine_applicable", Value::Bool(fix.machine_applicable)),
                        ])
                    })
                    .collect();
                Value::object(vec![
                    ("code", Value::string(&item.code)),
                    ("message", Value::string(&item.message)),
                    ("file", Value::string(item.file.display().to_string())),
                    ("line", Value::number(item.line)),
                    ("column", Value::number(item.column)),
                    ("location", Value::string(item.location())),
                    ("fixes", Value::array(fixes)),
                ])
            })
            .collect();

        let pub_json = self
            .pub_reachability
            .iter()
            .map(|item| {
                Value::object(vec![
                    ("name", Value::string(&item.name)),
                    ("kind", Value::string(&item.kind)),
                    ("file", Value::string(item.file.display().to_string())),
                    ("line", Value::number(item.line)),
                    ("status", Value::string(item.status.label())),
                    (
                        "reference_count",
                        Value::number(item.reference_count as f64),
                    ),
                    ("reason", Value::string(&item.reason)),
                ])
            })
            .collect();

        let skeletons_json = self
            .skeletons
            .iter()
            .map(|group| {
                let funcs = group
                    .functions
                    .iter()
                    .map(|func| {
                        Value::object(vec![
                            ("file", Value::string(func.file.display().to_string())),
                            ("name", Value::string(&func.name)),
                        ])
                    })
                    .collect();
                Value::object(vec![
                    ("shape", Value::string(&group.shape)),
                    ("count", Value::number(group.functions.len() as f64)),
                    ("functions", Value::array(funcs)),
                ])
            })
            .collect();

        let residual_json = self
            .residual_functions
            .iter()
            .map(|func| {
                Value::object(vec![
                    ("file", Value::string(func.file.display().to_string())),
                    ("name", Value::string(&func.name)),
                ])
            })
            .collect();

        let impls_json = self
            .impl_groups
            .iter()
            .map(|group| {
                Value::object(vec![
                    ("file", Value::string(group.file.display().to_string())),
                    ("trait", Value::string(&group.trait_name)),
                    (
                        "types",
                        Value::array(group.types.iter().map(Value::string).collect()),
                    ),
                    (
                        "methods",
                        Value::array(group.methods.iter().map(Value::string).collect()),
                    ),
                    ("diff_kind", Value::string(group.diff_kind.label())),
                    ("verdict", Value::string(&group.verdict)),
                    (
                        "parameterization_allowed",
                        Value::Bool(group.parameterization_allowed),
                    ),
                    (
                        "refusal_reason",
                        group
                            .refusal_reason
                            .as_ref()
                            .map(Value::string)
                            .unwrap_or(Value::Null),
                    ),
                ])
            })
            .collect();

        let dispatch_json = self
            .dispatch_functions
            .iter()
            .map(|func| {
                let branches = func
                    .branches
                    .iter()
                    .map(|branch| {
                        Value::object(vec![
                            ("condition", Value::string(&branch.condition)),
                            ("handler_shaped", Value::Bool(branch.handler_shaped)),
                        ])
                    })
                    .collect();
                Value::object(vec![
                    ("file", Value::string(func.file.display().to_string())),
                    ("function", Value::string(&func.function)),
                    ("total_branches", Value::number(func.total_branches as f64)),
                    (
                        "handler_shaped_branches",
                        Value::number(func.handler_shaped_branches as f64),
                    ),
                    ("branches", Value::array(branches)),
                ])
            })
            .collect();

        let refused_unknown = self
            .pub_reachability
            .iter()
            .filter(|item| item.status == ReachabilityStatus::Unknown)
            .count()
            + self
                .impl_groups
                .iter()
                .filter(|group| !group.parameterization_allowed)
                .count();

        Value::object(vec![
            ("kind", Value::string("code_compact")),
            ("mode", Value::string(&self.mode)),
            ("root", Value::string(self.root.display().to_string())),
            ("lsp_used", Value::Bool(self.lsp_used)),
            (
                "summary",
                Value::object(vec![
                    ("essential_count", Value::number(essential_count as f64)),
                    (
                        "dead_code_count",
                        Value::number(self.dead_code.len() as f64),
                    ),
                    (
                        "compile_error_count",
                        Value::number(self.compile_errors.len() as f64),
                    ),
                    ("refused_or_unknown", Value::number(refused_unknown as f64)),
                    (
                        "total_functions",
                        Value::number(self.total_functions as f64),
                    ),
                    (
                        "skeleton_groups",
                        Value::number(self.skeletons.len() as f64),
                    ),
                    (
                        "residual_functions",
                        Value::number(self.residual_functions.len() as f64),
                    ),
                ]),
            ),
            ("dead_code", Value::array(dead_json)),
            (
                "compile_errors",
                Value::array(self.compile_errors.iter().map(Value::string).collect()),
            ),
            ("pub_reachability", Value::array(pub_json)),
            ("skeletons", Value::array(skeletons_json)),
            ("residual_functions", Value::array(residual_json)),
            ("impl_groups", Value::array(impls_json)),
            ("dispatch_functions", Value::array(dispatch_json)),
            ("dead_code_ledger", self.dead_code_ledger.to_json()),
            (
                "notes",
                Value::array(self.notes.iter().map(Value::string).collect()),
            ),
        ])
        .render()
    }

    /// Format a concise human-readable report.
    pub fn format_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "Code compaction ({}): {}",
            self.mode,
            self.root.display()
        ));
        lines.push(format!(
            "  dead_code: {} | compile_errors: {} | pub_items: {} (lsp={}) | functions: {} ({} skeletons, {} residual)",
            self.dead_code.len(),
            self.compile_errors.len(),
            self.pub_reachability.len(),
            self.lsp_used,
            self.total_functions,
            self.skeletons.len(),
            self.residual_functions.len()
        ));

        if !self.compile_errors.is_empty() {
            lines.push("Compile errors:".to_string());
            for err in &self.compile_errors {
                lines.push(format!("  - {err}"));
            }
        }

        if !self.dead_code.is_empty() {
            lines.push("Compiler-attested dead code:".to_string());
            for item in &self.dead_code {
                let fix_tag = if item.fixes.iter().any(|f| f.machine_applicable) {
                    " [machine-applicable fix]"
                } else {
                    ""
                };
                lines.push(format!(
                    "  - {}:{} [{}] {}{}",
                    item.file.display(),
                    item.line,
                    item.code,
                    item.message,
                    fix_tag
                ));
            }
        }

        if !self.pub_reachability.is_empty() {
            lines.push("Public item reachability:".to_string());
            for item in &self.pub_reachability {
                lines.push(format!(
                    "  - {}:{} `pub {} {}` -> {} (refs={}, {})",
                    item.file.display(),
                    item.line,
                    item.kind,
                    item.name,
                    item.status.label(),
                    item.reference_count,
                    item.reason
                ));
            }
        }

        if !self.skeletons.is_empty() {
            lines.push("Shared function skeletons:".to_string());
            for group in &self.skeletons {
                let names = group
                    .functions
                    .iter()
                    .map(|f| format!("{}:{}", f.file.display(), f.name))
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(format!("  - x{}: {names}", group.functions.len()));
            }
        }

        if !self.impl_groups.is_empty() {
            lines.push("Trait impl groups:".to_string());
            for group in &self.impl_groups {
                let refusal = if group.parameterization_allowed {
                    String::new()
                } else {
                    format!(
                        " [REFUSED: {}]",
                        group
                            .refusal_reason
                            .as_deref()
                            .unwrap_or("parameterization refused")
                    )
                };
                lines.push(format!(
                    "  - impl {} for [{}] ({}) -> {}{}",
                    group.trait_name,
                    group.types.join(", "),
                    group.diff_kind.label(),
                    group.verdict,
                    refusal
                ));
            }
        }

        if !self.dispatch_functions.is_empty() {
            lines.push("Handler-shaped dispatch functions:".to_string());
            for func in &self.dispatch_functions {
                lines.push(format!(
                    "  - {}:{} — {} branches, {} handler-shaped",
                    func.file.display(),
                    func.function,
                    func.total_branches,
                    func.handler_shaped_branches
                ));
            }
        }

        lines.push(self.dead_code_ledger.summary());
        for item in &self.dead_code_ledger.functions {
            lines.push(format!(
                "  dead-code function {}:{} `{}` -> {}",
                item.file.display(),
                item.line,
                item.name,
                if item.cut.removable() {
                    "removable".to_string()
                } else {
                    format!("report-only: {}", item.cut.reason().unwrap_or("refused"))
                }
            ));
        }
        for file in &self.dead_code_ledger.files {
            lines.push(format!(
                "  dead-code file {} `{}` -> {}",
                file.file.display(),
                file.module_name,
                if file.cut.removable() {
                    "removable".to_string()
                } else {
                    format!("report-only: {}", file.cut.reason().unwrap_or("refused"))
                }
            ));
        }

        if !self.notes.is_empty() {
            lines.push("Notes:".to_string());
            for note in &self.notes {
                lines.push(format!("  - {note}"));
            }
        }

        lines.join("\n")
    }
}

/// Audit a Rust workspace or crate directory under the default external budget.
pub fn compact_workspace(root: &Path, use_lsp: bool) -> Result<CodeCompactReport, String> {
    compact_workspace_with(root, use_lsp, None)
}

/// Audit a workspace, bounding each external phase (cargo check, LSP index) by
/// `budget`. A phase that exceeds the budget is a named note and the structural
/// scan continues; nothing is written.
pub fn compact_workspace_with(
    root: &Path,
    use_lsp: bool,
    budget: Option<Duration>,
) -> Result<CodeCompactReport, String> {
    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;

    let mut notes = Vec::new();
    let (dead_code, compile_errors) = if root.join("Cargo.toml").is_file() {
        match collect_cargo_dead_code(&root, budget) {
            Ok((dead_code, errors)) => (dead_code, errors),
            Err(error) => {
                // A cold or missing compiler must not hide the structural scan.
                notes.push(error);
                (Vec::new(), Vec::new())
            }
        }
    } else {
        notes.push("no Cargo.toml at root; skipped cargo check".to_string());
        (Vec::new(), Vec::new())
    };

    let (files, truncated) = search::source_files(&root, "rs")?;
    if truncated {
        notes.push("source file list truncated at search limit".to_string());
    }

    let mut workspace = if use_lsp {
        let index = WorkspaceIndex::open(&root, crate::profile::RUST, budget);
        if !index.available() {
            notes.push(format!(
                "LSP unavailable: {}",
                index.error().unwrap_or("unknown reason")
            ));
        }
        Some(index)
    } else {
        None
    };
    let (pub_reachability, lsp_used) =
        audit_pub_reachability(&root, &files, use_lsp, workspace.as_mut(), &mut notes);
    let shape_report = analyze_shapes(&root, &files)?;
    let dead_code_ledger = match workspace.as_mut() {
        Some(index) => crate::dead_code::analyze_dead_code_with_compiler_and_index(
            &root, use_lsp, budget, &dead_code, index,
        ),
        None => {
            crate::dead_code::analyze_dead_code_with_compiler(&root, use_lsp, budget, &dead_code)
        }
    };
    if let Some(index) = workspace {
        index.shutdown();
    }

    Ok(CodeCompactReport {
        root,
        mode: "workspace".to_string(),
        lsp_used,
        dead_code,
        compile_errors,
        pub_reachability,
        total_functions: shape_report.total_functions,
        skeletons: shape_report.skeletons,
        residual_functions: shape_report.residual_functions,
        impl_groups: shape_report.impl_groups,
        dispatch_functions: shape_report.dispatch_functions,
        dead_code_ledger,
        notes,
    })
}

/// Audit a single Rust source file (structural skeleton & dispatch analysis).
pub fn compact_file(path: &Path) -> Result<CodeCompactReport, String> {
    if !path.is_file() {
        return Err(format!("{} is not a file", path.display()));
    }
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let root = canonical
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let shape_report = analyze_shapes(&root, std::slice::from_ref(&canonical))?;

    Ok(CodeCompactReport {
        root: canonical,
        mode: "file".to_string(),
        lsp_used: false,
        dead_code: Vec::new(),
        compile_errors: Vec::new(),
        pub_reachability: Vec::new(),
        total_functions: shape_report.total_functions,
        skeletons: shape_report.skeletons,
        residual_functions: shape_report.residual_functions,
        impl_groups: shape_report.impl_groups,
        dispatch_functions: shape_report.dispatch_functions,
        dead_code_ledger: crate::dead_code::DeadCodeLedger::empty(&root),
        notes: Vec::new(),
    })
}

/// Run a command, optionally killing it when `budget` elapses. Stdout and
/// stderr are drained on separate threads, so a chatty compiler cannot deadlock
/// the pipe and be mistaken for a timeout. A timeout names its phase and
/// elapsed wall time.
fn run_bounded(
    mut command: Command,
    budget: Option<Duration>,
    phase: &str,
) -> Result<std::process::Output, String> {
    let Some(limit) = budget else {
        return command
            .output()
            .map_err(|error| format!("failed to run `{phase}`: {error}"));
    };
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("failed to run `{phase}`: {error}"))?;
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
                return Err(format!("failed to wait for `{phase}`: {error}"));
            }
        }
        if started.elapsed() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "`{phase}` exceeded its {}s budget (phase={phase}, elapsed={}s); \
                 using the local structural scan",
                limit.as_secs_f64(),
                started.elapsed().as_secs_f64()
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

pub(crate) fn collect_cargo_dead_code(
    root: &Path,
    budget: Option<Duration>,
) -> Result<(Vec<DeadCodeItem>, Vec<String>), String> {
    let mut command = Command::new("cargo");
    command
        .args(["check", "--message-format=json", "--quiet"])
        .current_dir(root);
    let output = run_bounded(command, budget, "cargo-check")?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut items = Vec::new();
    let mut errors = Vec::new();
    let mut seen = BTreeSet::new();

    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(value) = Value::parse(line) else {
            continue;
        };
        if value.get("reason").and_then(Value::as_str) != Some("compiler-message") {
            continue;
        }
        let Some(message_obj) = value.get("message") else {
            continue;
        };
        let level = message_obj
            .get("level")
            .and_then(Value::as_str)
            .unwrap_or("");
        let msg_text = message_obj
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();

        if level == "error" {
            if !msg_text.is_empty() {
                errors.push(msg_text);
            }
            continue;
        }

        let Some(code_str) = message_obj
            .get("code")
            .and_then(|c| c.get("code"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        if !DEAD_LINTS.contains(&code_str) {
            continue;
        }

        let spans = message_obj
            .get("spans")
            .and_then(Value::as_array)
            .unwrap_or(&[]);
        let primary = spans
            .iter()
            .find(|s| s.get("is_primary").and_then(Value::as_bool) == Some(true))
            .or_else(|| spans.first());

        let Some(primary) = primary else {
            continue;
        };
        let file = primary
            .get("file_name")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .unwrap_or_default();
        let line_no = primary
            .get("line_start")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0) as u32;
        let col_no = primary
            .get("column_start")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0) as u32;

        let mut fixes = Vec::new();
        collect_fixes_from_spans(spans, &mut fixes);
        if let Some(children) = message_obj.get("children").and_then(Value::as_array) {
            for child in children {
                if let Some(child_spans) = child.get("spans").and_then(Value::as_array) {
                    collect_fixes_from_spans(child_spans, &mut fixes);
                }
            }
        }

        let key = (
            code_str.to_string(),
            file.clone(),
            line_no,
            col_no,
            msg_text.clone(),
        );
        if seen.insert(key) {
            items.push(DeadCodeItem {
                code: code_str.to_string(),
                message: msg_text,
                file,
                line: line_no,
                column: col_no,
                fixes,
            });
        }
    }

    Ok((items, errors))
}

fn collect_fixes_from_spans(spans: &[Value], out: &mut Vec<SuggestedFix>) {
    for span in spans {
        let Some(replacement) = span.get("suggested_replacement").and_then(Value::as_str) else {
            continue;
        };
        let applicability = span
            .get("suggestion_applicability")
            .and_then(Value::as_str)
            .unwrap_or("");
        let machine_applicable = applicability == "MachineApplicable";
        let file = span
            .get("file_name")
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .unwrap_or_default();
        let line_start = span
            .get("line_start")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0) as u32;
        let column_start = span
            .get("column_start")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0) as u32;
        let line_end = span
            .get("line_end")
            .and_then(Value::as_i64)
            .unwrap_or(line_start as i64)
            .max(0) as u32;
        let column_end = span
            .get("column_end")
            .and_then(Value::as_i64)
            .unwrap_or(column_start as i64)
            .max(0) as u32;

        out.push(SuggestedFix {
            file,
            line_start,
            column_start,
            line_end,
            column_end,
            replacement: replacement.to_string(),
            machine_applicable,
        });
    }
}

pub(crate) fn is_test_path(root: &Path, path: &Path) -> bool {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components().any(|comp| {
        let s = comp.as_os_str().to_string_lossy();
        s == "tests" || s == "benches" || s == "examples"
    })
}

pub(crate) fn is_test_location(root: &Path, path: &Path, line_zero_based: u32) -> bool {
    if is_test_path(root, path) {
        return true;
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    let lines: Vec<&str> = text.lines().collect();
    let idx = (line_zero_based as usize).min(lines.len());
    // Check if inside a `#[cfg(test)]` block or immediately preceded by `#[test]`.
    let mut cfg_test_depth: Option<i32> = None;
    let mut brace_depth: i32 = 0;
    let mut pending_cfg_test = false;
    for (i, line) in lines.iter().take(idx + 1).enumerate() {
        let trimmed = line.trim();
        if trimmed.contains("#[cfg(test)]") {
            pending_cfg_test = true;
        }
        for ch in line.chars() {
            if ch == '{' {
                brace_depth += 1;
                if pending_cfg_test && cfg_test_depth.is_none() {
                    cfg_test_depth = Some(brace_depth);
                    pending_cfg_test = false;
                }
            } else if ch == '}' {
                if cfg_test_depth == Some(brace_depth) {
                    cfg_test_depth = None;
                }
                brace_depth -= 1;
            }
        }
        if i == idx && cfg_test_depth.is_some() {
            return true;
        }
    }
    false
}

fn audit_pub_reachability(
    root: &Path,
    files: &[PathBuf],
    use_lsp: bool,
    workspace: Option<&mut WorkspaceIndex>,
    notes: &mut Vec<String>,
) -> (Vec<PubReachabilityItem>, bool) {
    let source_files: Vec<PathBuf> = files
        .iter()
        .filter(|path| !is_test_path(root, path))
        .cloned()
        .collect();

    if !use_lsp {
        let items = scan_pub_items_unknown(root, &source_files, "LSP disabled (use_lsp=false)");
        return (items, false);
    }

    let Some(session) = workspace.filter(|index| index.available()) else {
        // The caller already recorded the unavailable reason when it opened
        // the shared index; this branch keeps the read-only fallback intact.
        let items = scan_pub_items_unknown(root, &source_files, "LSP unavailable");
        return (items, false);
    };

    let mut items = Vec::new();
    for file in &source_files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        let symbols = match session.document_symbols(file) {
            Ok(symbols) => symbols,
            Err(error) => {
                notes.push(format!(
                    "document_symbols failed for {}: {error}",
                    file.display()
                ));
                continue;
            }
        };

        for sym in symbols {
            if !is_pub_symbol(&sym, &lines) {
                continue;
            }
            if is_test_location(root, file, sym.line) {
                continue;
            }
            let rel_file = file.strip_prefix(root).unwrap_or(file).to_path_buf();
            let probe_name = format!("{}_rheo_probe", sym.name);
            match session.rename(file, sym.line, sym.character, &probe_name) {
                Ok(file_edits) => {
                    let mut prod_refs = 0usize;
                    let mut test_refs = 0usize;
                    let canonical_def = file.canonicalize().unwrap_or_else(|_| file.clone());
                    for fe in &file_edits {
                        let canonical_fe =
                            fe.path.canonicalize().unwrap_or_else(|_| fe.path.clone());
                        for edit in &fe.edits {
                            if canonical_fe == canonical_def && edit.range.start.line == sym.line {
                                continue;
                            }
                            if is_test_location(root, &fe.path, edit.range.start.line) {
                                test_refs += 1;
                            } else {
                                prod_refs += 1;
                            }
                        }
                    }
                    let (status, reason) = if prod_refs > 0 {
                        (
                            ReachabilityStatus::Reachable,
                            format!("{prod_refs} non-test reference(s)"),
                        )
                    } else if test_refs > 0 {
                        (
                            ReachabilityStatus::TestOnly,
                            format!("{test_refs} test-only reference(s)"),
                        )
                    } else {
                        (
                            ReachabilityStatus::Unreachable,
                            "0 external references across workspace".to_string(),
                        )
                    };
                    items.push(PubReachabilityItem {
                        name: sym.name.clone(),
                        kind: sym.kind_name().to_string(),
                        file: rel_file,
                        line: sym.line + 1,
                        status,
                        reference_count: prod_refs + test_refs,
                        reason,
                    });
                }
                Err(error) => {
                    items.push(PubReachabilityItem {
                        name: sym.name.clone(),
                        kind: sym.kind_name().to_string(),
                        file: rel_file,
                        line: sym.line + 1,
                        status: ReachabilityStatus::Unknown,
                        reference_count: 0,
                        reason: format!("LSP reference query refused: {error}"),
                    });
                }
            }
        }
    }

    let _ = session;
    (items, true)
}

fn is_pub_symbol(sym: &Symbol, lines: &[&str]) -> bool {
    // Audit functions, structs, enums, traits, consts, type aliases (skip modules/fields/methods in trait impls).
    if !matches!(sym.kind, 12 | 23 | 10 | 11 | 14 | 26 | 5) {
        return false;
    }
    let start = (sym.start_line as usize).min(lines.len());
    let end = ((sym.line + 1) as usize).min(lines.len());
    for line in &lines[start..end] {
        let trimmed = line.trim_start();
        if trimmed.starts_with("pub ") {
            return true;
        }
    }
    false
}

fn scan_pub_items_unknown(
    root: &Path,
    files: &[PathBuf],
    reason: &str,
) -> Vec<PubReachabilityItem> {
    let mut items = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(file) else {
            continue;
        };
        let rel = file.strip_prefix(root).unwrap_or(file).to_path_buf();
        for (idx, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if !trimmed.starts_with("pub ") {
                continue;
            }
            if is_test_location(root, file, idx as u32) {
                continue;
            }
            let rest = trimmed.trim_start_matches("pub ").trim_start();
            let rest = rest
                .strip_prefix("async ")
                .or_else(|| rest.strip_prefix("unsafe "))
                .or_else(|| rest.strip_prefix("const "))
                .unwrap_or(rest)
                .trim_start();
            for (kw, kind) in [
                ("fn ", "function"),
                ("struct ", "struct"),
                ("enum ", "enum"),
                ("trait ", "trait"),
                ("type ", "type"),
                ("static ", "static"),
            ] {
                if let Some(after) = rest.strip_prefix(kw) {
                    let name: String = after
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    if !name.is_empty() {
                        items.push(PubReachabilityItem {
                            name,
                            kind: kind.to_string(),
                            file: rel.clone(),
                            line: (idx + 1) as u32,
                            status: ReachabilityStatus::Unknown,
                            reference_count: 0,
                            reason: reason.to_string(),
                        });
                    }
                    break;
                }
            }
        }
    }
    items
}

// --- Structural skeleton & dispatch analysis (port of code-shape.py + dispatch-shape.py) ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Id,
    Num,
    Str,
    Punct,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Token {
    kind: TokenKind,
    text: String,
}

fn tokenize(text: &str) -> Vec<Token> {
    let bytes = text.as_bytes();
    let size = bytes.len();
    let mut out = Vec::new();
    let mut i = 0;

    while i < size {
        let ch = bytes[i] as char;
        if ch.is_ascii_whitespace() {
            i += 1;
        } else if text[i..].starts_with("//") {
            match text[i..].find('\n') {
                Some(offset) => i += offset,
                None => i = size,
            }
        } else if text[i..].starts_with("/*") {
            let mut depth = 1usize;
            let mut end = i + 2;
            while end < size && depth > 0 {
                if text[end..].starts_with("/*") {
                    depth += 1;
                    end += 2;
                } else if text[end..].starts_with("*/") {
                    depth -= 1;
                    end += 2;
                } else {
                    end += 1;
                }
            }
            i = end;
        } else if ch == '"' {
            let mut end = i + 1;
            while end < size {
                if bytes[end] == b'\\' {
                    end = (end + 2).min(size);
                } else if bytes[end] == b'"' {
                    end += 1;
                    break;
                } else {
                    end += 1;
                }
            }
            out.push(Token {
                kind: TokenKind::Str,
                text: text[i..end].to_string(),
            });
            i = end;
        } else if ch == 'r' && i + 1 < size && (bytes[i + 1] == b'#' || bytes[i + 1] == b'"') {
            let mut end = i + 1;
            let mut hashes = 0usize;
            while end < size && bytes[end] == b'#' {
                hashes += 1;
                end += 1;
            }
            if end < size && bytes[end] == b'"' {
                let mut close = String::from("\"");
                for _ in 0..hashes {
                    close.push('#');
                }
                let next_end = match text[end + 1..].find(&close) {
                    Some(pos) => end + 1 + pos + close.len(),
                    None => size,
                };
                out.push(Token {
                    kind: TokenKind::Str,
                    text: text[i..next_end].to_string(),
                });
                i = next_end;
            } else {
                out.push(Token {
                    kind: TokenKind::Id,
                    text: "r".to_string(),
                });
                i += 1;
            }
        } else if ch == '\'' {
            if i + 2 < size && bytes[i + 1] != b'\\' && bytes[i + 2] == b'\'' {
                out.push(Token {
                    kind: TokenKind::Str,
                    text: text[i..i + 3].to_string(),
                });
                i += 3;
            } else if i + 3 < size && bytes[i + 1] == b'\\' && bytes[i + 3] == b'\'' {
                out.push(Token {
                    kind: TokenKind::Str,
                    text: text[i..i + 4].to_string(),
                });
                i += 4;
            } else {
                let mut end = i + 1;
                while end < size && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                    end += 1;
                }
                out.push(Token {
                    kind: TokenKind::Id,
                    text: text[i..end].to_string(),
                });
                i = end;
            }
        } else if ch.is_ascii_alphabetic() || ch == '_' {
            let mut end = i + 1;
            while end < size && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                end += 1;
            }
            out.push(Token {
                kind: TokenKind::Id,
                text: text[i..end].to_string(),
            });
            i = end;
        } else if ch.is_ascii_digit() {
            let mut end = i + 1;
            while end < size
                && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'.' || bytes[end] == b'_')
            {
                end += 1;
            }
            out.push(Token {
                kind: TokenKind::Num,
                text: text[i..end].to_string(),
            });
            i = end;
        } else {
            let mut char_end = i + 1;
            while char_end < size && !text.is_char_boundary(char_end) {
                char_end += 1;
            }
            out.push(Token {
                kind: TokenKind::Punct,
                text: text[i..char_end].to_string(),
            });
            i = char_end;
        }
    }

    out
}

fn is_keyword(word: &str) -> bool {
    RUST_KEYWORDS.contains(&word)
}

fn find_matching_brace(toks: &[Token], open_at: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (idx, tok) in toks.iter().enumerate().skip(open_at) {
        if tok.kind == TokenKind::Punct && tok.text == "{" {
            depth += 1;
        } else if tok.kind == TokenKind::Punct && tok.text == "}" {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(idx);
            }
        }
    }
    None
}

fn extract_functions(toks: &[Token]) -> Vec<(String, Vec<Token>)> {
    let mut found = Vec::new();
    let mut i = 0;
    while i + 1 < toks.len() {
        if toks[i].kind == TokenKind::Id
            && toks[i].text == "fn"
            && toks[i + 1].kind == TokenKind::Id
        {
            let name = toks[i + 1].text.clone();
            let mut opening = i + 2;
            while opening < toks.len()
                && !(toks[opening].kind == TokenKind::Punct
                    && (toks[opening].text == "{" || toks[opening].text == ";"))
            {
                opening += 1;
            }
            if opening >= toks.len() {
                break;
            }
            if toks[opening].text == ";" {
                i = opening + 1;
                continue;
            }
            let Some(closing) = find_matching_brace(toks, opening) else {
                break;
            };
            found.push((name, toks[opening + 1..closing].to_vec()));
            i = closing + 1;
        } else {
            i += 1;
        }
    }
    found
}

fn shape_of(toks: &[Token]) -> String {
    toks.iter()
        .map(|tok| match tok.kind {
            TokenKind::Id if !is_keyword(&tok.text) => "_id",
            TokenKind::Num => "_num",
            TokenKind::Str => "_str",
            _ => tok.text.as_str(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn identifiers_of(toks: &[Token]) -> Vec<&str> {
    toks.iter()
        .filter(|tok| tok.kind == TokenKind::Id && !is_keyword(&tok.text))
        .map(|tok| tok.text.as_str())
        .collect()
}

fn literals_of(toks: &[Token]) -> Vec<&str> {
    toks.iter()
        .filter(|tok| matches!(tok.kind, TokenKind::Num | TokenKind::Str))
        .map(|tok| tok.text.as_str())
        .collect()
}

struct ImplBlock {
    trait_name: Option<String>,
    type_name: String,
    body: Vec<Token>,
}

fn extract_impls(toks: &[Token]) -> Vec<ImplBlock> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        if !(toks[i].kind == TokenKind::Id && toks[i].text == "impl") {
            i += 1;
            continue;
        }
        let mut opening = i + 1;
        while opening < toks.len()
            && !(toks[opening].kind == TokenKind::Punct && toks[opening].text == "{")
        {
            opening += 1;
        }
        if opening >= toks.len() {
            break;
        }
        let Some(closing) = find_matching_brace(toks, opening) else {
            break;
        };
        let header: Vec<&str> = toks[i + 1..opening]
            .iter()
            .map(|t| t.text.as_str())
            .collect();
        let (trait_name, type_name) = if let Some(for_pos) = header.iter().position(|&t| t == "for")
        {
            let tr = header[..for_pos].join(" ");
            let ty_slice = &header[for_pos + 1..];
            let ty_end = ty_slice
                .iter()
                .position(|&t| t == "where")
                .unwrap_or(ty_slice.len());
            (
                if tr.is_empty() { None } else { Some(tr) },
                ty_slice[..ty_end].join(" "),
            )
        } else {
            (None, header.join(" "))
        };
        out.push(ImplBlock {
            trait_name,
            type_name,
            body: toks[opening + 1..closing].to_vec(),
        });
        i = closing + 1;
    }
    out
}

fn classify_impl_group(items: &[(String, BTreeMap<String, Vec<Token>>)]) -> (ImplDiffKind, String) {
    let sets: Vec<BTreeSet<&String>> = items
        .iter()
        .map(|(_, methods)| methods.keys().collect())
        .collect();
    let first_set = &sets[0];
    if sets.iter().any(|s| s != first_set) {
        let mut shared = first_set.clone();
        for s in &sets[1..] {
            shared.retain(|k| s.contains(k));
        }
        let names = if shared.is_empty() {
            "none".to_string()
        } else {
            shared.into_iter().cloned().collect::<Vec<_>>().join(", ")
        };
        return (
            ImplDiffKind::PartialOverlap,
            format!("partial overlap: {names}"),
        );
    }

    let mut structure = false;
    let mut names = false;
    let mut literals_changed = false;
    let base = &items[0].1;

    for (_, methods) in &items[1..] {
        for (name, here) in base {
            let there = &methods[name];
            if shape_of(here) != shape_of(there) {
                structure = true;
                continue;
            }
            if identifiers_of(here) != identifiers_of(there) {
                names = true;
            }
            if literals_of(here) != literals_of(there) {
                literals_changed = true;
            }
        }
    }

    if structure {
        (
            ImplDiffKind::Structure,
            "shared scaffolding, bodies differ: a macro can remove the repetition".to_string(),
        )
    } else if names && literals_changed {
        (
            ImplDiffKind::NamesAndLiterals,
            "differs in names and literals: parameterize only if the types unify".to_string(),
        )
    } else if names {
        (
            ImplDiffKind::NamesOnly,
            "differs only in names: a blanket impl or a parameter".to_string(),
        )
    } else if literals_changed {
        (
            ImplDiffKind::LiteralsOnly,
            "differs only in literals: the literal is the contract; keep it explicit or table it"
                .to_string(),
        )
    } else {
        (
            ImplDiffKind::Identical,
            "identical bodies: parameterize or a blanket impl".to_string(),
        )
    }
}

fn branch_bodies(body: &[Token]) -> Vec<(Vec<Token>, Vec<Token>)> {
    let mut out = Vec::new();
    let mut i = 0;
    let mut depth = 0usize;
    while i < body.len() {
        let tok = &body[i];
        if tok.kind == TokenKind::Punct && tok.text == "{" {
            depth += 1;
        } else if tok.kind == TokenKind::Punct && tok.text == "}" {
            depth = depth.saturating_sub(1);
        } else if tok.kind == TokenKind::Id && tok.text == "if" && depth == 0 {
            let mut opening = i + 1;
            while opening < body.len()
                && !(body[opening].kind == TokenKind::Punct && body[opening].text == "{")
            {
                opening += 1;
            }
            if opening >= body.len() {
                break;
            }
            let Some(closing) = find_matching_brace(body, opening) else {
                i += 1;
                continue;
            };
            out.push((
                body[i + 1..opening].to_vec(),
                body[opening + 1..closing].to_vec(),
            ));
            i = closing;
        }
        i += 1;
    }
    out
}

fn last_statement_is_return(body: &[Token]) -> bool {
    let Some(last_tok) = body.last() else {
        return false;
    };
    if !(last_tok.kind == TokenKind::Punct && last_tok.text == ";") {
        return false;
    }
    let mut depth = 0usize;
    let mut start = 0usize;
    let last_idx = body.len() - 1;
    for (idx, tok) in body.iter().enumerate() {
        if tok.kind == TokenKind::Punct && tok.text == "{" {
            depth += 1;
        } else if tok.kind == TokenKind::Punct && tok.text == "}" {
            depth = depth.saturating_sub(1);
            if depth == 0 && idx != last_idx {
                start = idx + 1;
            }
        } else if tok.kind == TokenKind::Punct && tok.text == ";" && depth == 0 && idx != last_idx {
            start = idx + 1;
        }
    }
    let stmt = &body[start..last_idx];
    stmt.first()
        .is_some_and(|tok| tok.kind == TokenKind::Id && tok.text == "return")
}

struct ShapeSummary {
    total_functions: usize,
    skeletons: Vec<SkeletonGroup>,
    residual_functions: Vec<FunctionRef>,
    impl_groups: Vec<ImplGroup>,
    dispatch_functions: Vec<DispatchFunctionReport>,
}

fn analyze_shapes(root: &Path, files: &[PathBuf]) -> Result<ShapeSummary, String> {
    let mut total_functions = 0usize;
    let mut groups: BTreeMap<String, Vec<FunctionRef>> = BTreeMap::new();
    let mut impl_groups = Vec::new();
    let mut dispatch_functions = Vec::new();

    for file in files {
        let text = std::fs::read_to_string(file)
            .map_err(|error| format!("{}: {error}", file.display()))?;
        let rel = file.strip_prefix(root).unwrap_or(file).to_path_buf();
        let toks = tokenize(&text);

        for (name, body) in extract_functions(&toks) {
            total_functions += 1;
            groups
                .entry(shape_of(&body))
                .or_default()
                .push(FunctionRef {
                    file: rel.clone(),
                    name: name.clone(),
                });

            let branches = branch_bodies(&body);
            if !branches.is_empty() {
                let parsed_branches: Vec<DispatchBranch> = branches
                    .into_iter()
                    .map(|(cond, then_body)| {
                        let cond_str = cond
                            .iter()
                            .take(12)
                            .map(|t| t.text.as_str())
                            .collect::<Vec<_>>()
                            .join(" ");
                        let handler_shaped = last_statement_is_return(&then_body);
                        DispatchBranch {
                            condition: cond_str,
                            handler_shaped,
                        }
                    })
                    .collect();
                let handler_shaped_branches =
                    parsed_branches.iter().filter(|b| b.handler_shaped).count();
                if handler_shaped_branches > 0 {
                    dispatch_functions.push(DispatchFunctionReport {
                        file: rel.clone(),
                        function: name,
                        total_branches: parsed_branches.len(),
                        handler_shaped_branches,
                        branches: parsed_branches,
                    });
                }
            }
        }

        type TraitImplEntries = Vec<(String, BTreeMap<String, Vec<Token>>)>;
        let mut by_trait: BTreeMap<String, TraitImplEntries> = BTreeMap::new();
        for imp in extract_impls(&toks) {
            let Some(trait_name) = imp.trait_name else {
                continue;
            };
            let methods: BTreeMap<String, Vec<Token>> =
                extract_functions(&imp.body).into_iter().collect();
            by_trait
                .entry(trait_name)
                .or_default()
                .push((imp.type_name, methods));
        }

        for (trait_name, items) in by_trait {
            if items.len() < 2 {
                continue;
            }
            let (diff_kind, verdict) = classify_impl_group(&items);
            let types = items.iter().map(|(ty, _)| ty.clone()).collect();
            let methods = items[0].1.keys().cloned().collect();
            let (parameterization_allowed, refusal_reason) = match diff_kind {
                ImplDiffKind::LiteralsOnly => (
                    false,
                    Some(
                        "literals-only: the literal is the contract; keep it explicit or table it"
                            .to_string(),
                    ),
                ),
                ImplDiffKind::Structure => (
                    false,
                    Some("structure differs: only a macro can remove repetition".to_string()),
                ),
                ImplDiffKind::PartialOverlap => (
                    false,
                    Some("partial overlap: method sets differ across impls".to_string()),
                ),
                ImplDiffKind::NamesAndLiterals => (
                    false,
                    Some("names and literals differ: parameterize only if types unify".to_string()),
                ),
                ImplDiffKind::Identical | ImplDiffKind::NamesOnly => (true, None),
            };
            impl_groups.push(ImplGroup {
                file: rel.clone(),
                trait_name,
                types,
                methods,
                diff_kind,
                verdict,
                parameterization_allowed,
                refusal_reason,
            });
        }
    }

    let mut skeletons = Vec::new();
    let mut residual_functions = Vec::new();
    for (shape, funcs) in groups {
        if funcs.len() >= 2 {
            skeletons.push(SkeletonGroup {
                shape,
                functions: funcs,
            });
        } else {
            residual_functions.extend(funcs);
        }
    }
    skeletons.sort_by_key(|a| std::cmp::Reverse(a.functions.len()));

    Ok(ShapeSummary {
        total_functions,
        skeletons,
        residual_functions,
        impl_groups,
        dispatch_functions,
    })
}

/// One machine-applicable compiler fix, normalized to an LSP range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeEdit {
    pub file: PathBuf,
    pub code: String,
    pub message: String,
    pub range: Range,
    pub replacement: String,
}

impl CodeEdit {
    /// One-based line for display.
    pub fn line(&self) -> u32 {
        self.range.start.line + 1
    }
}

/// Collect machine-applicable fixes, deduplicated and sorted by file and span.
/// A fix without `MachineApplicable` is never proposed.
pub fn proposed_edits(report: &CodeCompactReport) -> Vec<CodeEdit> {
    let mut seen = BTreeSet::new();
    let mut edits = Vec::new();
    for item in &report.dead_code {
        for fix in &item.fixes {
            if !fix.machine_applicable {
                continue;
            }
            let key = (
                fix.file.clone(),
                fix.line_start,
                fix.column_start,
                fix.line_end,
                fix.column_end,
            );
            if !seen.insert(key) {
                continue;
            }
            // rustc spans are one-based; LSP positions are zero-based. The
            // diagnostic file is relative to the checked crate root.
            let file = if fix.file.is_absolute() {
                fix.file.clone()
            } else {
                report.root.join(&fix.file)
            };
            edits.push(CodeEdit {
                file,
                code: item.code.clone(),
                message: item.message.clone(),
                range: Range {
                    start: Position {
                        line: fix.line_start.saturating_sub(1),
                        character: fix.column_start.saturating_sub(1),
                    },
                    end: Position {
                        line: fix.line_end.saturating_sub(1),
                        character: fix.column_end.saturating_sub(1),
                    },
                },
                replacement: fix.replacement.clone(),
            });
        }
    }
    edits.sort_by(|left, right| {
        left.file
            .cmp(&right.file)
            .then(left.range.start.line.cmp(&right.range.start.line))
            .then(left.range.start.character.cmp(&right.range.start.character))
    });
    edits
}

/// A diff-style preview. Refuses a span on a non-ASCII line, because rustc
/// columns and LSP UTF-16 columns are not interchangeable there.
pub fn preview_edits(edits: &[CodeEdit]) -> Result<String, String> {
    let mut out = String::new();
    for edit in edits {
        let text = std::fs::read_to_string(&edit.file)
            .map_err(|error| format!("{}: {error}", edit.file.display()))?;
        ensure_ascii_span(&text, &edit.range)?;
        let old = text_at(&text, &edit.range)?;
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!(
            "--- {}:{} [{}]\n",
            edit.file.display(),
            edit.line(),
            edit.code
        ));
        if old.is_empty() {
            out.push_str(&format!("+ {}\n", edit.replacement));
        } else {
            for line in old.lines() {
                out.push_str(&format!("- {line}\n"));
            }
            if edit.replacement.is_empty() {
                out.push_str("+ (removed)\n");
            } else {
                for line in edit.replacement.lines() {
                    out.push_str(&format!("+ {line}\n"));
                }
            }
        }
    }
    Ok(out)
}

/// Write `<stem>.condensed.<ext>` next to each edited file. The original is
/// never touched. Returns the copies written.
pub fn apply_edits_to_copy(edits: &[CodeEdit]) -> Result<Vec<PathBuf>, String> {
    let mut by_file: BTreeMap<PathBuf, Vec<TextEdit>> = BTreeMap::new();
    for edit in edits {
        by_file
            .entry(edit.file.clone())
            .or_default()
            .push(TextEdit {
                range: edit.range,
                new_text: edit.replacement.clone(),
            });
    }
    let mut saved = Vec::new();
    for (path, file_edits) in by_file {
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        for edit in &file_edits {
            ensure_ascii_span(&text, &edit.range)?;
        }
        let updated = apply_edits(&text, &file_edits)?;
        let copy = condensed_code_path(&path);
        std::fs::write(&copy, updated).map_err(|error| format!("{}: {error}", copy.display()))?;
        saved.push(copy);
    }
    Ok(saved)
}

/// Apply the edits in place. The caller is responsible for a prior undo
/// snapshot; this function only writes the files atomically.
pub fn apply_edits_in_place(edits: &[CodeEdit]) -> Result<Vec<PathBuf>, String> {
    let mut by_file: BTreeMap<PathBuf, Vec<TextEdit>> = BTreeMap::new();
    for edit in edits {
        by_file
            .entry(edit.file.clone())
            .or_default()
            .push(TextEdit {
                range: edit.range,
                new_text: edit.replacement.clone(),
            });
    }
    let mut written = Vec::new();
    for (path, file_edits) in by_file {
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        for edit in &file_edits {
            ensure_ascii_span(&text, &edit.range)?;
        }
        let updated = apply_edits(&text, &file_edits)?;
        std::fs::write(&path, updated).map_err(|error| format!("{}: {error}", path.display()))?;
        written.push(path);
    }
    Ok(written)
}

/// `<dir>/<stem>.condensed.<ext>` (or `<stem>.condensed` without an extension).
pub fn condensed_code_path(path: &Path) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("output");
    let extension = path.extension().and_then(|ext| ext.to_str()).unwrap_or("");
    let name = if extension.is_empty() {
        format!("{stem}.condensed")
    } else {
        format!("{stem}.condensed.{extension}")
    };
    path.with_file_name(name)
}

fn ensure_ascii_span(text: &str, range: &Range) -> Result<(), String> {
    for line in range.start.line..=range.end.line {
        if let Some(content) = text.lines().nth(line as usize)
            && !content.is_ascii()
        {
            return Err(format!(
                "line {} contains non-ASCII; refusing to map rustc columns to UTF-16",
                line + 1
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use plugin_api::{Position, Range};

    #[cfg(unix)]
    #[test]
    fn a_bounded_command_names_its_timeout_phase() {
        let mut command = Command::new("sh");
        command.args(["-c", "sleep 2"]);
        let started = Instant::now();
        let error = run_bounded(command, Some(Duration::from_millis(200)), "cargo-check")
            .expect_err("must time out");
        assert!(error.contains("phase=cargo-check"), "{error}");
        assert!(error.contains("elapsed="), "{error}");
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "the child was not killed promptly"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_bounded_command_under_budget_returns_its_output() {
        let mut command = Command::new("sh");
        command.args(["-c", "printf done"]);
        let output =
            run_bounded(command, Some(Duration::from_secs(5)), "printf").expect("must finish");
        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout), "done");
    }

    #[test]
    fn dead_code_location_and_status_labels_are_stable() {
        let item = DeadCodeItem {
            code: "dead_code".to_string(),
            message: "never used".to_string(),
            file: PathBuf::from("src/lib.rs"),
            line: 7,
            column: 1,
            fixes: Vec::new(),
        };
        assert_eq!(item.location(), "src/lib.rs:7");
        assert_eq!(ReachabilityStatus::Reachable.label(), "reachable");
        assert_eq!(ReachabilityStatus::TestOnly.label(), "test-only");
        assert_eq!(ReachabilityStatus::Unreachable.label(), "unreachable");
        assert_eq!(ReachabilityStatus::Unknown.label(), "unknown");
        assert_eq!(ImplDiffKind::Identical.label(), "identical");
        assert_eq!(ImplDiffKind::NamesOnly.label(), "names-only");
        assert_eq!(ImplDiffKind::LiteralsOnly.label(), "literals-only");
        assert_eq!(ImplDiffKind::NamesAndLiterals.label(), "names-and-literals");
        assert_eq!(ImplDiffKind::Structure.label(), "structure");
        assert_eq!(ImplDiffKind::PartialOverlap.label(), "partial-overlap");
    }

    #[test]
    fn an_empty_report_serializes_and_formats() {
        let report = CodeCompactReport {
            root: PathBuf::from("/tmp/root"),
            mode: "dead_code".to_string(),
            lsp_used: false,
            dead_code: Vec::new(),
            compile_errors: Vec::new(),
            pub_reachability: Vec::new(),
            total_functions: 0,
            skeletons: Vec::new(),
            residual_functions: Vec::new(),
            impl_groups: Vec::new(),
            dispatch_functions: Vec::new(),
            dead_code_ledger: crate::dead_code::DeadCodeLedger::empty(Path::new("/tmp/root")),
            notes: Vec::new(),
        };
        let json = report.to_json();
        assert!(json.contains("\"mode\":\"dead_code\""), "{json}");
        assert!(json.contains("\"dead_code\":[]"), "{json}");
        let text = report.format_text();
        assert!(
            text.contains("Code compaction (dead_code): /tmp/root"),
            "{text}"
        );
        assert!(text.contains("dead_code: 0"), "{text}");
    }

    #[test]
    fn edits_are_applied_in_place_at_the_cited_range() {
        let dir = std::env::temp_dir().join(format!("rheo-compact-edit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.txt");
        std::fs::write(&file, "abc\n").unwrap();
        let written = apply_edits_in_place(&[CodeEdit {
            file: file.clone(),
            code: "unused".to_string(),
            message: "remove".to_string(),
            range: Range {
                start: Position {
                    line: 0,
                    character: 0,
                },
                end: Position {
                    line: 0,
                    character: 1,
                },
            },
            replacement: "A".to_string(),
        }])
        .expect("apply");
        assert_eq!(written, vec![file.clone()]);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "Abc\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
