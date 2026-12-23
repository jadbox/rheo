//! `heal FILE --content NEW [--goal CLAIM] [--write]`: the whole-file gate.
//!
//! This is the mode a model naturally produces: the new file, not a diff. The
//! extension selects the law:
//!
//! - `.json`/`.yaml` — parse, shape, re-read (the structured gate);
//! - `.md`/`.txt` — the claim pack; a new contradiction refuses with two cites;
//! - `.rs` — the goal/body check, the crate suite, and a **red-before**: the
//!   test module is kept, the production is reverted, and the suite must fail.
//!
//! The write runs in a detached staging worktree inside the repository's git
//! directory (or a sibling when a relative path dependency escapes the repo);
//! the user's tree is copied only after green and red-before, with a backup
//! and a digest receipt.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

thread_local! {
    static EDIT_ROOT: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

struct EditRootGuard(Option<PathBuf>);

impl Drop for EditRootGuard {
    fn drop(&mut self) {
        EDIT_ROOT.with(|slot| *slot.borrow_mut() = self.0.take());
    }
}

fn with_edit_root<T>(root: Option<PathBuf>, action: impl FnOnce() -> T) -> T {
    let Some(root) = root else {
        return action();
    };
    let previous = EDIT_ROOT.with(|slot| slot.borrow_mut().replace(root));
    let _guard = EditRootGuard(previous);
    action()
}

/// Resolve a source path relative to the active edit root when one is set.
pub(crate) fn source_path(file: &str) -> PathBuf {
    let path = Path::new(file);
    if path.is_absolute() {
        return path.to_path_buf();
    }
    EDIT_ROOT.with(|slot| {
        slot.borrow()
            .as_ref()
            .map(|root| root.join(path))
            .unwrap_or_else(|| path.to_path_buf())
    })
}

pub(crate) fn resolve_source_path(file: &str) -> PathBuf {
    source_path(file)
}

use serde_json::json;

use crate::worktree::{Worktree, dirty, git_rev, git_toplevel, tracked_at_head};
use rheo_host::session::ProjectSession;
use rheo_host::witness::{
    BaselinePolicy, OracleSpec, RedBefore, RedRequirement, Witness, WitnessOutcome, finish_witness,
    probe_before,
};

fn intent_label(intent: Option<&str>) -> &str {
    intent.unwrap_or("unset")
}

fn print_uniform_report(value: &serde_json::Value) {
    let text = rheo_host::write_report::append_uniform_value_report(String::new(), value);
    if !text.trim().is_empty() {
        print!("{text}");
    }
}

/// One oracle policy for a write: an optional explicit verification command
/// and an optional timeout. A timeout applies only to an explicit override;
/// when it fires, the write still lands with a cancellation warning.
#[derive(Clone, Debug, Default)]
struct OraclePolicy {
    command: Option<String>,
    timeout_ms: Option<u64>,
}

impl OraclePolicy {
    fn new(command: Option<&str>, timeout_ms: Option<u64>) -> Self {
        Self {
            command: command.map(str::to_string),
            timeout_ms,
        }
    }

    fn cancels_on_timeout(&self) -> bool {
        self.command.is_some() && self.timeout_ms.is_some()
    }

    fn command_for(&self, root: &Path, file: &Path) -> Result<String, String> {
        match &self.command {
            Some(command) => Ok(command.clone()),
            None => test_command_for(root, file),
        }
    }

    fn apply_timeout(&self, mut spec: OracleSpec) -> OracleSpec {
        if self.cancels_on_timeout() {
            spec.timeout_ms = self.timeout_ms;
        }
        spec
    }

    fn warning(&self, cancelled: bool) -> Option<String> {
        cancelled.then(|| oracle_cancelled_warning(self.timeout_ms))
    }

    fn test_source(&self) -> &'static str {
        if self.command.is_some() {
            "override"
        } else {
            "derived"
        }
    }
}

/// The shared options of a whole-file content gate.
#[derive(Clone, Copy)]
struct GateOptions<'a> {
    goal: Option<&'a str>,
    intent: Option<&'a str>,
    suite: &'a OraclePolicy,
    snapshot_files: &'a [String],
    write: bool,
    as_json: bool,
    red_required: bool,
}

pub(crate) struct ContentHeal<'a> {
    pub file: &'a str,
    pub content: &'a str,
    pub goal: Option<&'a str>,
    pub intent: Option<&'a str>,
    pub suite: Option<&'a str>,
    pub suite_timeout_ms: Option<u64>,
    pub snapshot_files: &'a [String],
    pub write: bool,
    pub as_json: bool,
    pub red_required: bool,
    pub root: Option<&'a str>,
}

pub(crate) struct DiffWrite<'a> {
    pub patch: &'a str,
    pub root: Option<&'a str>,
    pub scopes: &'a [String],
    pub base: Option<&'a str>,
    pub strict: bool,
    pub goal: Option<&'a str>,
    pub intent: Option<&'a str>,
    pub write: bool,
    pub as_json: bool,
    pub suite: Option<&'a str>,
    pub suite_timeout_ms: Option<u64>,
    pub snapshot_files: &'a [String],
    pub check: bool,
    pub red_required: bool,
}

enum OracleVerdict {
    Passed { witness: Witness, red: &'static str },
    Cancelled { witness: Option<Witness> },
    WeakOracle { witness: Witness },
    Failed { witness: Witness },
}

impl OracleVerdict {
    fn cancelled(&self) -> bool {
        matches!(self, Self::Cancelled { .. })
    }

    fn witness(&self) -> Option<&Witness> {
        match self {
            Self::Passed { witness, .. }
            | Self::WeakOracle { witness }
            | Self::Failed { witness } => Some(witness),
            Self::Cancelled { witness } => witness.as_ref(),
        }
    }

    fn into_witness(self) -> Option<Witness> {
        match self {
            Self::Passed { witness, .. }
            | Self::WeakOracle { witness }
            | Self::Failed { witness } => Some(witness),
            Self::Cancelled { witness } => witness,
        }
    }
}

/// Run one red/green witness in a prepared worktree. The worktree already
/// holds the before (red) state; `write_after` switches it to the proposed
/// state. A timeout on an explicit suite with a timeout policy is a
/// cancellation verdict, not a failure: the caller writes through with a
/// warning. The weak-oracle and suite-failure refusals are verdicts too.
fn run_oracle_verdict(
    worktree: &Path,
    spec: OracleSpec,
    cancels_on_timeout: bool,
    write_after: impl FnOnce() -> Result<(), String>,
) -> Result<OracleVerdict, String> {
    let before_session = ProjectSession::open(worktree)?;
    let probe = probe_before(&before_session, &spec, Some(&[]))?;
    if cancels_on_timeout && probe.red_timed_out {
        return Ok(OracleVerdict::Cancelled { witness: None });
    }
    write_after()?;
    let after_session = ProjectSession::open(worktree)?;
    let witness = finish_witness(&before_session, &after_session, &spec, probe)?;
    if cancels_on_timeout && witness.timed_out() {
        return Ok(OracleVerdict::Cancelled {
            witness: Some(witness),
        });
    }
    let after_failed =
        !witness.after_failures.is_empty() || witness.exit_code.is_some_and(|code| code != 0);
    if after_failed {
        return Ok(OracleVerdict::Failed { witness });
    }
    if spec.red == RedRequirement::MustFail && witness.red_before == RedBefore::NotFailed {
        return Ok(OracleVerdict::WeakOracle { witness });
    }
    if !witness.passed() {
        return Ok(OracleVerdict::Failed { witness });
    }
    let red = if spec.red == RedRequirement::MustFail {
        if witness.red_compile {
            "compile"
        } else {
            "assert"
        }
    } else {
        "coverage"
    };
    Ok(OracleVerdict::Passed { witness, red })
}

/// A caller that opted out of requiring a red-before still gets the honest
/// probe: if the suite passes on both old and new production, keep the write
/// with a labelled weak-oracle warning instead of refusing for lack of a test.
fn accept_weak_oracle(verdict: OracleVerdict, red_required: bool) -> OracleVerdict {
    match verdict {
        OracleVerdict::WeakOracle { mut witness } if !red_required => {
            witness.outcome = WitnessOutcome::Passed;
            witness.summary =
                "suite green; the reverted production also passed (weak oracle; no covering test failed)"
                    .to_string();
            OracleVerdict::Passed {
                witness,
                red: "weak (no covering test)",
            }
        }
        other => other,
    }
}

/// Run one explicit verification command for a non-code write through the
/// same worktree/oracle runner as code suites. Timed-out commands cancel and
/// return `Cancelled`; the caller still writes with the shared warning.
#[allow(clippy::too_many_arguments)]
fn run_document_oracle(
    root: &Path,
    relative: &Path,
    before: &str,
    content: &str,
    label: &str,
    command: &str,
    policy: &OraclePolicy,
    snapshot_files: &[String],
) -> Result<OracleVerdict, String> {
    let worktree = gate_worktree(root, content, snapshot_files)?;
    write_at(worktree.dir(), relative, before)?;
    let spec = policy.apply_timeout(worktree_spec(
        label,
        worktree.dir(),
        root,
        command,
        vec![relative.display().to_string()],
        RedRequirement::NotRequired,
    ));
    run_oracle_verdict(worktree.dir(), spec, policy.cancels_on_timeout(), || {
        write_at(worktree.dir(), relative, content)
    })
}

/// One classified gate kind. The extension table lives here once; each kind
/// owns its validation, checks, oracle, and receipt fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditKind {
    Structured(&'static str),
    Prose,
    Rust,
    Script(rheo_code::code_reader::Language),
    Shell,
}

impl EditKind {
    fn classify(file: &str) -> Result<Self, String> {
        let extension = Path::new(file)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("");
        match extension {
            "json" => Ok(Self::Structured("json")),
            "yaml" | "yml" => Ok(Self::Structured("yaml")),
            "md" | "txt" => Ok(Self::Prose),
            "rs" => Ok(Self::Rust),
            "py" => Ok(Self::Script(rheo_code::code_reader::Language::Python)),
            "ts" | "tsx" | "js" | "mjs" | "cjs" => {
                Ok(Self::Script(rheo_code::code_reader::Language::TypeScript))
            }
            "sh" | "bash" => Ok(Self::Shell),
            "wgsl" => Err(
                "heal: WGSL reads; the adapter has no write pass. Use `audit` or `check` \
                 (read-only), or edit the file outside Rheo."
                    .to_string(),
            ),
            other => Err(format!(
                "heal: --content on .{other} has no gate; use --claim (prose), \
                 --goal (code), or --content on .json/.yaml/.md/.rs/.py/.ts/.sh"
            )),
        }
    }

    fn heal(self, file: &str, content: &str, options: GateOptions<'_>) -> Result<ExitCode, String> {
        match self {
            Self::Structured(format) => structured_content(file, content, format, options),
            Self::Prose => prose_content(file, content, options),
            Self::Rust => rust_content(file, content, options),
            Self::Script(language) => script_content(file, content, language, options),
            Self::Shell => shell_content(file, content, options),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn structured_output(
    file: &str,
    format: &str,
    status: &str,
    reason: &str,
    shape: &[String],
    restored: bool,
    checks: &[crate::edit_gate::GateCheck],
    changed_units: &[serde_json::Value],
    diff: &str,
    test_source: &str,
    diff_summary: &serde_json::Value,
    write: Option<&crate::edit_gate::AppliedWrite>,
    suite_cancelled: bool,
    warning: Option<&str>,
    as_json: bool,
) -> Result<ExitCode, String> {
    let checks_json: Vec<serde_json::Value> = checks
        .iter()
        .map(crate::edit_gate::GateCheck::to_json)
        .collect();
    let mut value = json!({
        "status": status,
        "file": file,
        "format": format,
        "reason": reason,
        "shape": shape,
        "restored": restored,
        "checks": checks_json,
        "changed_units": changed_units,
        "test_source": test_source,
        "diff_summary": diff_summary,
        "suite_cancelled": suite_cancelled,
        "warning": warning,
    });
    if !diff.is_empty()
        && let Some(object) = value.as_object_mut()
    {
        object.insert("diff".to_string(), json!(diff));
    }
    if let Some(write) = write
        && let Some(object) = value.as_object_mut()
    {
        object.insert(
            "backup".to_string(),
            json!(write.backup.display().to_string()),
        );
        object.insert("restore".to_string(), json!(write.restore));
        object.insert(
            "plan_receipt".to_string(),
            json!(write.applied.receipt.display().to_string()),
        );
        object.insert("receipt".to_string(), json!(write.receipt));
    }
    if as_json {
        crate::json_out::print(value, Path::new(file))?;
    } else {
        if status == "written" {
            println!("status: {status}");
        } else {
            println!("heal: {status}");
        }
        println!("file: {file}");
        println!("format: {format}");
        println!("reason: {reason}");
        for row in shape {
            println!("  shape: {row}");
        }
        if !diff.is_empty() {
            print!("{diff}");
            if !diff.ends_with('\n') {
                println!();
            }
        }
        if let Some(warning) = warning {
            println!("{warning}");
        }
        if let Some(write) = write {
            println!("backup: {}", write.backup.display());
            println!("restore: {}", write.restore);
            println!("plan receipt: {}", write.applied.receipt.display());
            println!("receipt: {}", write.receipt);
        }
    }
    Ok(if status == "refused" || status == "restored" {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn structured_content(
    file: &str,
    content: &str,
    format: &str,
    options: GateOptions<'_>,
) -> Result<ExitCode, String> {
    let GateOptions {
        goal,
        intent,
        suite,
        snapshot_files,
        write,
        as_json,
        red_required: _,
    } = options;
    let before = fs::read_to_string(source_path(file)).ok();
    let shape = match crate::receipt::structured_shape(format, before.as_deref(), content) {
        Ok(shape) => shape,
        Err(reason) => {
            return structured_output(
                file,
                format,
                "refused",
                &reason,
                &[],
                false,
                &[crate::edit_gate::GateCheck::new(
                    "structured_schema",
                    "violated",
                    reason.clone(),
                )],
                &[],
                "",
                suite.test_source(),
                &json!({"shape": []}),
                None,
                false,
                None,
                as_json,
            );
        }
    };
    let checks = vec![
        crate::edit_gate::GateCheck::new(
            "structured_schema",
            "holds",
            format!("parses; {} shape change(s)", shape.len()),
        )
        .with_span(file),
    ];
    let before_text = before.as_deref().unwrap_or("");
    let changed_units: Vec<serde_json::Value> =
        crate::edit_gate::structured_units(file, before_text, content, format, &shape)
            .iter()
            .map(crate::edit_gate::ChangedUnit::to_json)
            .collect();
    let diff_text = rheo_host::docdrift::unified_diff(Path::new(file), before_text, content);
    let mut diff_summary =
        rheo_host::write_report::diff_summary_between(&[file.to_string()], before_text, content);
    if let Some(object) = diff_summary.as_object_mut() {
        object.insert("shape_changes".to_string(), json!(shape.len()));
        object.insert("changed_paths".to_string(), json!(changed_units.len()));
    }
    if !write {
        return structured_output(
            file,
            format,
            "preview",
            "the document parses; preview only",
            &shape,
            false,
            &checks,
            &changed_units,
            &diff_text,
            suite.test_source(),
            &diff_summary,
            None,
            false,
            None,
            as_json,
        );
    }
    let (root, relative) = match movement_gate_locations(file) {
        Some(locations) => locations?,
        None => {
            let resolved_file = source_path(file);
            let parent = resolved_file.parent().unwrap_or(Path::new("."));
            let fallback = existing_dir(parent);
            let root = match git_toplevel(&fallback) {
                Ok(root) => root,
                Err(_) => fallback
                    .canonicalize()
                    .map_err(|error| format!("root: {}: {error}", fallback.display()))?,
            };
            let relative = relative_path(&root, file)?;
            (root, relative)
        }
    };
    let mut suite_cancelled = false;
    let mut suite_warning = None;
    let mut worktree_witness = None;
    if let Some(command) = suite.command.as_deref() {
        let file_exists = source_path(file).exists();
        let effective_snapshot_files =
            effective_snapshot_files(&root, Some(&relative), file_exists, snapshot_files)?;
        let verdict = run_document_oracle(
            &root,
            &relative,
            before.as_deref().unwrap_or(""),
            content,
            "structured-oracle",
            command,
            suite,
            &effective_snapshot_files,
        )?;
        match &verdict {
            OracleVerdict::Failed { witness } => {
                if as_json {
                    crate::json_out::print(
                        json!({
                            "status": "refused",
                            "file": file,
                            "format": format,
                            "reason": "the verification command failed on the content",
                            "test": command,
                            "stderr": witness_output(witness),
                            "witness": witness.to_json(),
                            "shape": shape,
                            "restored": false,
                        }),
                        Path::new(file),
                    )?;
                } else {
                    println!("heal: refused");
                    println!("file: {file}");
                    println!("format: {format}");
                    println!("reason: the verification command failed on the content");
                    println!("test: {command}");
                    println!("{}", witness_output(witness));
                }
                return Ok(ExitCode::from(1));
            }
            OracleVerdict::Cancelled { .. } => {
                suite_cancelled = true;
                suite_warning = suite.warning(true);
                worktree_witness = verdict.into_witness();
            }
            OracleVerdict::Passed { .. } | OracleVerdict::WeakOracle { .. } => {
                worktree_witness = verdict.into_witness();
            }
        }
    }
    let checks_json: Vec<serde_json::Value> = checks
        .iter()
        .map(crate::edit_gate::GateCheck::to_json)
        .collect();
    let write_result = crate::edit_gate::commit_file(
        &root,
        &relative,
        file,
        before.as_deref(),
        content,
        "structured content heal",
        crate::edit_gate::object(json!({
            "semantics": "content/v1",
            "file": file,
            "goal": goal,
            "intent": intent_label(intent),
            "kind": format,
            "format": format,
            "shape": shape,
            "changed_units": changed_units,
            "checks": checks_json,
            "test": suite.command,
            "test_source": suite.test_source(),
            "diff_summary": diff_summary,
            "suite_cancelled": suite_cancelled,
            "warning": suite_warning.as_deref(),
            "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
        })),
    );
    let write = match write_result {
        Ok(write) => write,
        Err(_) => {
            return structured_output(
                file,
                format,
                "restored",
                "the written file did not re-parse; restored",
                &shape,
                true,
                &checks,
                &changed_units,
                "",
                suite.test_source(),
                &diff_summary,
                None,
                false,
                None,
                as_json,
            );
        }
    };
    structured_output(
        file,
        format,
        "written",
        "the document parses and was written",
        &shape,
        false,
        &checks,
        &changed_units,
        "",
        suite.test_source(),
        &diff_summary,
        Some(&write),
        suite_cancelled,
        suite_warning.as_deref(),
        as_json,
    )
}

pub(crate) fn content_heal(request: ContentHeal<'_>) -> Result<ExitCode, String> {
    let ContentHeal {
        file,
        content,
        goal,
        intent,
        suite,
        suite_timeout_ms,
        snapshot_files,
        write,
        as_json,
        red_required,
        root,
    } = request;
    let root = root.map(|raw| {
        let path = PathBuf::from(raw);
        if path.is_absolute() {
            path
        } else {
            std::env::current_dir()
                .map(|cwd| cwd.join(&path))
                .unwrap_or(path)
        }
    });
    with_edit_root(root, || {
        let suite = OraclePolicy::new(suite, suite_timeout_ms);
        let options = GateOptions {
            goal,
            intent,
            suite: &suite,
            snapshot_files,
            write,
            as_json,
            red_required,
        };
        let kind = EditKind::classify(file)?;
        kind.heal(file, content, options)
    })
}

// ---------------------------------------------------------------- script

/// Shell scripts have a syntax check but no function contract or suite; the
/// syntax check is the whole gate.
fn shell_content(file: &str, content: &str, options: GateOptions<'_>) -> Result<ExitCode, String> {
    let before = match fs::read_to_string(source_path(file)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("heal: {file}: {error}")),
    };
    if before == content {
        return refused(
            file,
            options.goal,
            "the content is unchanged",
            options.as_json,
        );
    }
    if let Err(reason) = shell_syntax_check(content) {
        return refused(
            file,
            options.goal,
            &format!("bash syntax: {reason}"),
            options.as_json,
        );
    }
    syntax_only_content(file, content, &before, options, "shell")
}

fn shell_syntax_check(source: &str) -> Result<(), String> {
    use std::io::Write;
    let mut child = Command::new("bash")
        .arg("-n")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("bash is required for the syntax gate: {error}"))?;
    child
        .stdin
        .as_mut()
        .ok_or("bash has no stdin")?
        .write_all(source.as_bytes())
        .map_err(|error| format!("bash stdin: {error}"))?;
    drop(child.stdin.take());
    let output = child
        .wait_with_output()
        .map_err(|error| format!("bash: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let reason = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if reason.is_empty() {
            "bash -n failed".to_string()
        } else {
            reason
        })
    }
}

/// A new script file has no tracked before-image to revert; the adapter's
/// syntax check is the gate and the receipt says `red: none (syntax)`.
#[allow(clippy::too_many_arguments)]
fn syntax_only_content(
    file: &str,
    content: &str,
    before: &str,
    gate: GateOptions<'_>,
    kind: &str,
) -> Result<ExitCode, String> {
    let GateOptions {
        goal,
        intent,
        write,
        as_json,
        ..
    } = gate;
    if !write {
        let diff = rheo_host::docdrift::unified_diff(Path::new(file), before, content);
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "preview",
                    "file": file,
                    "goal": goal,
                    "intent": intent_label(intent),
                    "kind": kind,
                    "syntax": "ok",
                    "red": "none (syntax-only; no suite)",
                    "diff": diff,
                    "diff_summary": rheo_host::write_report::diff_summary_between(
                        &[file.to_string()],
                        before,
                        content,
                    ),
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("goal: {}", goal.unwrap_or("none"));
            println!("intent: {}", intent_label(intent));
            println!("syntax: ok");
            println!("red: none (syntax-only; no suite)");
            println!("status: preview (not applied)");
            print!("{diff}");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let (root, relative) = match movement_gate_locations(file) {
        Some(locations) => locations?,
        None => {
            let resolved_file = source_path(file);
            let parent = resolved_file.parent().unwrap_or(Path::new("."));
            let root = git_toplevel(&existing_dir(parent))?;
            let relative = relative_path(&root, file)?;
            (root, relative)
        }
    };
    let existed = source_path(file).exists();
    if existed && !tracked_at_head(&root, &relative)? {
        return Err(format!(
            "heal: {file} is not tracked in HEAD; commit it first so the write gate has a clean before-image (for bootstrap scaffolding, use your native editor and run the suite)"
        ));
    }
    let write = crate::edit_gate::commit_file(
        &root,
        &relative,
        file,
        existed.then_some(before),
        content,
        "script content heal",
        crate::edit_gate::object(json!({
            "semantics": "content/v1",
            "file": file,
            "goal": goal,
            "intent": intent_label(intent),
            "kind": kind,
            "syntax": "ok",
            "red": "none (syntax)",
            "test_source": "none",
            "diff_summary": rheo_host::write_report::diff_summary_between(
                &[file.to_string()],
                before,
                content,
            ),
        })),
    )?;
    let applied = write.applied;
    let backup = write.backup;
    let restore = write.restore;
    let receipt = write.receipt;
    if as_json {
        crate::json_out::print(
            json!({
                "status": "written",
                "file": file,
                "goal": goal,
                "intent": intent_label(intent),
                "kind": kind,
                "syntax": "ok",
                "red": "none (syntax)",
                "backup": backup.display().to_string(),
                "restore": restore,
                "plan_receipt": applied.receipt.display().to_string(),
                "receipt": receipt,
            }),
            Path::new(file),
        )?;
    } else {
        println!("content: {file}");
        println!("intent: {}", intent_label(intent));
        println!("status: written (syntax ok; no suite)");
        println!("backup: {}", backup.display());
        println!("restore: {restore}");
        println!("plan receipt: {}", applied.receipt.display());
        println!("receipt: {receipt}");
        print_uniform_report(&json!({"receipt": receipt}));
    }
    Ok(ExitCode::SUCCESS)
}

/// An existing script production write runs the shared gate: adapter syntax,
/// changed functions, contracts, explicit goal, suite, and red-before.
/// A test file is a coverage write. A new file keeps the syntax route.
fn script_content(
    file: &str,
    content: &str,
    language: rheo_code::code_reader::Language,
    options: GateOptions<'_>,
) -> Result<ExitCode, String> {
    let GateOptions {
        goal,
        intent,
        suite,
        snapshot_files,
        write,
        as_json,
        red_required,
    } = options;
    let before = match fs::read_to_string(source_path(file)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("heal: {file}: {error}")),
    };
    if before == content {
        return refused(file, goal, "the content is unchanged", as_json);
    }
    let adapter = rheo_code::code_reader::reader(language);
    let kind = adapter.name().to_ascii_lowercase();
    if let Err(reason) = adapter.syntax_check(content) {
        return refused(file, goal, &format!("{kind} syntax: {reason}"), as_json);
    }
    if !source_path(file).exists() || before.is_empty() {
        return syntax_only_content(
            file,
            content,
            &before,
            GateOptions {
                goal,
                intent,
                suite,
                snapshot_files,
                write,
                as_json,
                red_required,
            },
            &kind,
        );
    }
    if is_test_path(file) {
        return coverage_content(file, content, &before, options);
    }
    let changed = rheo_code::code_reader::changed_functions(language, &before, content);
    if changed.is_empty() {
        return content_witness_content(file, content, &before, options);
    }
    let named = goal.and_then(|goal| choose_function(&changed, Some(goal)));
    if goal.is_some() && named.is_none() {
        let detail = format!(
            "the goal names no changed function ({}); name it in the goal, or omit --goal to check each function's doc",
            changed.join(", ")
        );
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "clarify",
                    "file": file,
                    "goal": goal,
                    "functions": changed,
                    "reason": detail,
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("status: clarify");
            println!("functions: {}", changed.join(", "));
            println!("reason: {detail}");
        }
        return Ok(ExitCode::from(1));
    }
    use rheo_reason::contract::Verdict;
    let mut checks: Vec<(String, &'static str, String)> = Vec::new();
    for changed_name in &changed {
        let status = match rheo_code::code_reader::documented_contract_verdict(
            language,
            content,
            changed_name,
            Path::new(file),
        ) {
            Some(Verdict::Satisfied) => ("holds", "raises contract holds".to_string()),
            Some(Verdict::Violated {
                law,
                doc_span,
                source_span,
            }) => {
                let reason = format!("`{law}` at {source_span} (doc {doc_span})");
                if as_json {
                    crate::json_out::print(
                        json!({
                            "status": "refused",
                            "file": file,
                            "function": changed_name,
                            "goal": goal,
                            "reason": reason,
                        }),
                        Path::new(file),
                    )?;
                } else {
                    println!("content: {file}");
                    println!("function: {changed_name}");
                    println!("status: refused");
                    println!("reason: {reason}");
                }
                return Ok(ExitCode::from(2));
            }
            Some(Verdict::Refused(reason)) if reason.starts_with("no ") => continue,
            Some(Verdict::Refused(reason)) => ("refused", reason),
            None => continue,
        };
        checks.push((changed_name.clone(), status.0, status.1));
    }
    let goal_check = match (named.as_deref(), goal) {
        (Some(target), Some(claim)) => {
            let check = crate::receipt::goal_check(file, content, target, claim);
            if check.status() == "contradicted" {
                if as_json {
                    crate::json_out::print(
                        json!({
                            "status": "refused",
                            "file": file,
                            "function": target,
                            "goal": claim,
                            "goal_check": check.to_json(),
                            "reason": check.summary(),
                        }),
                        Path::new(file),
                    )?;
                } else {
                    println!("content: {file}");
                    println!("function: {target}");
                    println!("goal: {}", check.summary());
                    println!("status: refused");
                }
                return Ok(ExitCode::from(2));
            }
            Some((target.to_string(), check))
        }
        _ => None,
    };
    let role = |function: &str| -> &'static str {
        if named.as_deref() == Some(function) {
            "goal"
        } else if checks.iter().any(|(name, _, _)| name == function) {
            "documented"
        } else {
            "unchecked"
        }
    };
    let ledger_text = changed
        .iter()
        .map(|function| format!("{function} ({})", role(function)))
        .collect::<Vec<_>>()
        .join(", ");
    let ledger_json: Vec<serde_json::Value> = changed
        .iter()
        .map(|function| json!({"name": function, "role": role(function)}))
        .collect();
    let checks_json: Vec<serde_json::Value> = checks
        .iter()
        .map(|(name, status, detail)| json!({"name": name, "status": status, "detail": detail}))
        .collect();
    let changed_units_json: Vec<serde_json::Value> =
        crate::edit_gate::function_units(language, file, &before, content)
            .iter()
            .map(crate::edit_gate::ChangedUnit::to_json)
            .collect();
    let resolved_file = source_path(file);
    let parent = resolved_file.parent().unwrap_or(Path::new("."));
    let root = git_toplevel(&existing_dir(parent))?;
    let relative = relative_path(&root, file)?;
    let file_exists = source_path(file).exists();
    let effective_snapshot_files =
        effective_snapshot_files(&root, Some(&relative), file_exists, snapshot_files)?;
    let test = suite.command_for(&root, &source_path(file))?;
    let mut diffs = String::new();
    for name in &changed {
        let before_source =
            rheo_code::code_reader::function_source(language, &before, name).unwrap_or("");
        let after_source =
            rheo_code::code_reader::function_source(language, content, name).unwrap_or("");
        diffs.push_str(&rheo_host::docdrift::unified_diff(
            Path::new(&format!("{}:{name}", relative.display())),
            before_source,
            after_source,
        ));
    }
    let diff_summary = rheo_host::write_report::diff_summary_between(
        &[relative.display().to_string()],
        &before,
        content,
    );
    let preview_tree = tree_preview(&root, &effective_snapshot_files, file_exists)?;
    let preview_oracle = oracle_view(
        &test,
        suite.test_source(),
        &root,
        None,
        "planned: detached git worktree at HEAD; CARGO_TARGET_DIR=<root>/target",
    );
    if !write {
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "preview",
                    "file": file,
                    "goal": goal,
                    "intent": intent_label(intent),
                    "kind": kind,
                    "syntax": "ok",
                    "functions": ledger_json,
                    "changed_units": changed_units_json,
                    "checks": checks_json,
                    "goal_check": goal_check.as_ref().map(|(_, check)| check.to_json()),
                    "test": test,
                    "test_source": suite.test_source(),
                    "oracle": preview_oracle,
                    "tree": preview_tree,
                    "red": true,
                    "diff": diffs,
                    "diff_summary": diff_summary,
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("intent: {}", intent_label(intent));
            println!("functions: {ledger_text}");
            for (name, status, detail) in &checks {
                println!("contract: {name} {status} ({detail})");
            }
            if let Some((name, check)) = &goal_check {
                println!("goal: {name} {}", check.summary_tier(false));
            }
            println!("test: {test}");
            if preview_tree["clean"] == false {
                println!("tree: dirty (non-clean; pass snapshot_files to write through the gate)");
            }
            println!(
                "red-before: planned (assert required: the test is kept, the production is reverted)"
            );
            print!("{diffs}");
            println!("status: preview (not applied)");
            print_uniform_report(&json!({
                "status": "preview",
                "file": file,
                "goal": goal,
                "intent": intent_label(intent),
                "kind": kind,
                "changed_units": changed_units_json,
                "checks": checks_json,
                "goal_check": goal_check.as_ref().map(|(_, check)| check.to_json()),
                "test": test,
                "test_source": suite.test_source(),
                "oracle": preview_oracle,
                "tree": preview_tree,
                "diff": diffs,
                "diff_summary": diff_summary,
                "red": true,
            }));
        }
        return Ok(ExitCode::SUCCESS);
    }
    let tree = tree_state_for_write(
        &root,
        &relative,
        file,
        file_exists,
        &effective_snapshot_files,
    )?;
    let worktree = gate_worktree(&root, content, &effective_snapshot_files)?;
    let oracle = oracle_view(
        &test,
        suite.test_source(),
        &root,
        Some(worktree.dir()),
        "detached git worktree at HEAD; the production/test file is reverted there for red-before and copied back only after green",
    );
    write_at(worktree.dir(), &relative, &before)?;
    let spec = suite.apply_timeout(worktree_spec(
        "python-content",
        worktree.dir(),
        &root,
        &test,
        vec![relative.display().to_string()],
        RedRequirement::MustFail,
    ));
    let verdict = run_oracle_verdict(worktree.dir(), spec, suite.cancels_on_timeout(), || {
        write_at(worktree.dir(), &relative, content)
    })?;
    let verdict = accept_weak_oracle(verdict, red_required);
    let suite_cancelled = verdict.cancelled();
    let red_output = verdict
        .witness()
        .map(|witness| witness.red_stderr_tail.clone())
        .unwrap_or_default();
    let red = match &verdict {
        OracleVerdict::Passed { red, .. } => *red,
        OracleVerdict::Cancelled { .. } => "none (suite cancelled)",
        OracleVerdict::WeakOracle { witness } => {
            return refused_oracle(
                file,
                goal,
                "the test passes on the reverted production (UnknownWeakOracle)",
                &test,
                suite.test_source(),
                &oracle,
                Some(witness),
                as_json,
            );
        }
        OracleVerdict::Failed { witness } => {
            if as_json {
                crate::json_out::print(
                    json!({
                        "status": "refused",
                        "file": file,
                        "goal": goal,
                        "reason": "the suite failed on the proposed content",
                        "test": test,
                        "test_source": suite.test_source(),
                        "oracle": oracle,
                        "stderr": witness_output(witness),
                        "witness": witness.to_json(),
                    }),
                    Path::new(file),
                )?;
            } else {
                println!("content: {file}");
                println!("status: refused (the suite failed on the content)");
                println!("test: {test}");
                println!("{}", witness_output(witness));
                println!(
                    "next: fix the failing test named above, or run the changed test target locally"
                );
            }
            return Ok(ExitCode::from(1));
        }
    };
    let worktree_witness = verdict.into_witness();
    let suite_warning = suite.warning(suite_cancelled);
    let write = crate::edit_gate::commit_file(
        &root,
        &relative,
        file,
        Some(before.as_str()),
        content,
        "script content heal",
        crate::edit_gate::object(json!({
            "semantics": "content/v1",
            "file": file,
            "goal": goal,
            "intent": intent_label(intent),
            "kind": kind,
            "syntax": "ok",
            "functions": ledger_json,
            "changed_units": changed_units_json,
            "checks": checks_json,
            "goal_check": goal_check.as_ref().map(|(_, check)| check.to_json()),
            "test": test,
            "test_source": suite.test_source(),
            "oracle": oracle,
            "tree": tree.to_json(),
            "red": red,
            "diff_summary": diff_summary,
            "red_stderr": red_output,
            "suite_cancelled": suite_cancelled,
            "warning": suite_warning.as_deref(),
            "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
        })),
    )?;
    let applied = write.applied;
    let backup = write.backup;
    let restore = write.restore;
    let receipt = write.receipt;
    if as_json {
        crate::json_out::print(
            json!({
                "status": "written",
                "file": file,
                "goal": goal,
                "intent": intent_label(intent),
                "kind": kind,
                "syntax": "ok",
                "functions": ledger_json,
                "changed_units": changed_units_json,
                "checks": checks_json,
                "goal_check": goal_check.as_ref().map(|(_, check)| check.to_json()),
                "test": test,
                "test_source": suite.test_source(),
                "oracle": oracle,
                "tree": tree.to_json(),
                "red": red,
                "diff_summary": diff_summary,
                "suite_cancelled": suite_cancelled,
                "warning": suite_warning.as_deref(),
                "backup": backup.display().to_string(),
                "restore": restore,
                "plan_receipt": applied.receipt.display().to_string(),
                "receipt": receipt,
                "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
            }),
            Path::new(file),
        )?;
    } else {
        println!("content: {file}");
        println!("intent: {}", intent_label(intent));
        println!("functions: {ledger_text}");
        for (name, status, detail) in &checks {
            println!("contract: {name} {status} ({detail})");
        }
        if let Some((name, check)) = &goal_check {
            println!("goal: {name} {}", check.summary_tier(false));
        }
        println!("test: {test}");
        if let Some(warning) = &suite_warning {
            println!("{warning}");
            println!("status: written (suite cancelled; write was made to file)");
        } else {
            println!("status: written (suite green; red-before: {red})");
        }
        println!("backup: {}", backup.display());
        println!("restore: {restore}");
        println!("plan receipt: {}", applied.receipt.display());
        println!("receipt: {receipt}");
        print_uniform_report(&json!({"receipt": receipt}));
    }
    Ok(ExitCode::SUCCESS)
}

// ---------------------------------------------------------------- prose

fn print_library_context(checked: bool, hints: &[crate::library::LibraryPassage], compared: usize) {
    if !checked || compared == 0 {
        return;
    }
    if hints.is_empty() {
        println!("library: no matching passage");
        return;
    }
    println!("library citations (context; conflicts are checked below):");
    for passage in hints {
        let quote = rheo_effect::collapse_whitespace(&passage.quote);
        println!("  {} p{} — \"{quote}\"", passage.document, passage.page);
    }
}

#[derive(Clone, Debug)]
struct LibraryConflict {
    candidate_line: usize,
    candidate_claim: String,
    library_claim: String,
    document: String,
    page: usize,
    quote: String,
}

#[derive(Default)]
struct LibraryComparison {
    checked: bool,
    claims: usize,
    compared: usize,
    conflicts: Vec<LibraryConflict>,
    unknown: usize,
    not_queried: usize,
}

impl LibraryComparison {
    fn summary_json(&self) -> serde_json::Value {
        let note = if !self.checked {
            "library not checked"
        } else if self.claims == 0 && self.not_queried > 0 {
            "no changed claims to query against the library"
        } else if self.compared == 0 && self.conflicts.is_empty() {
            "no retrieved sentence matched the candidate subject and predicate"
        } else {
            ""
        };
        json!({
            "checked": self.checked,
            "claims": self.claims,
            "compared": self.compared,
            "conflicts": self.conflicts.len(),
            "unknown": self.unknown,
            "not_queried": self.not_queried,
            "note": note,
        })
    }

    fn summary_text(&self) -> String {
        if self.not_queried > 0 && self.claims == 0 {
            return format!(
                "0 changed candidate claims ({} unchanged not queried)",
                self.not_queried
            );
        }
        let base = format!(
            "{} candidate claims, {} compared, {} conflicts, {} unknown",
            self.claims,
            self.compared,
            self.conflicts.len(),
            self.unknown
        );
        if self.not_queried > 0 {
            format!(
                "{base} ({} unchanged/unqueried not checked)",
                self.not_queried
            )
        } else {
            base
        }
    }
}

const MAX_LIBRARY_CLAIMS: usize = 8;

fn is_structural_skip(reason: &str) -> bool {
    matches!(
        reason,
        "code fence" | "heading" | "horizontal rule" | "table row"
    )
}

fn changed_candidate_claims(
    before: &[CandidateClaim],
    after: &[CandidateClaim],
) -> Vec<CandidateClaim> {
    let existing: std::collections::BTreeSet<&str> =
        before.iter().map(|claim| claim.claim.as_str()).collect();
    after
        .iter()
        .filter(|claim| !existing.contains(claim.claim.as_str()))
        .cloned()
        .collect()
}

fn claim_words(text: &str) -> Vec<String> {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .map(str::to_ascii_lowercase)
        .filter(|word| !word.is_empty() && !matches!(word.as_str(), "the" | "a" | "an"))
        .collect()
}

/// A deterministic token-level fallback for a simple predicate the library
/// sentence states with a negation (`commutative` vs `non-commutative` /
/// `not commutative`). Returns `Some(negated)` only when the sentence contains
/// the candidate subject and every predicate token; unknown stays `None`.
fn lexical_negation(
    candidate: &rheo_reason::project_complex::SignedClaim,
    sentence: &str,
) -> Option<bool> {
    let subject = claim_words(&candidate.subject);
    let predicate = claim_words(&candidate.predicate);
    if subject.is_empty() || predicate.is_empty() {
        return None;
    }
    let tokens = claim_words(sentence);
    if !subject
        .iter()
        .all(|term| tokens.iter().any(|word| word == term))
    {
        return None;
    }
    if !predicate.iter().all(|term| {
        tokens
            .iter()
            .any(|word| word == term || (term.len() >= 4 && word.starts_with(term)))
    }) {
        return None;
    }
    let negated = tokens.iter().enumerate().any(|(index, word)| {
        let predicate_word = predicate
            .iter()
            .any(|term| word == term || (term.len() >= 4 && word.starts_with(term)));
        predicate_word
            && index > 0
            && matches!(
                tokens[index - 1].as_str(),
                "not" | "non" | "no" | "never" | "without" | "isnt" | "cannot" | "cant"
            )
    });
    Some(negated)
}

#[derive(Clone)]
struct CandidateClaim {
    signed: rheo_reason::project_complex::SignedClaim,
    sentence: String,
    claim: String,
    line: usize,
}

fn candidate_claims(
    document: &rheo_read::query::prose::Document,
    content: &str,
) -> Vec<CandidateClaim> {
    document
        .specs
        .iter()
        .filter_map(|spec| {
            let signed = rheo_reason::project_complex::signed_claim(spec)?;
            let line = spec
                .effects
                .iter()
                .find(|effect| effect.kind != "guard")
                .map(|effect| effect.span.line)
                .unwrap_or(1);
            let sentence = content
                .lines()
                .nth(line.saturating_sub(1))
                .unwrap_or(&spec.claim)
                .trim()
                .to_string();
            Some(CandidateClaim {
                signed,
                sentence,
                claim: spec.claim.clone(),
                line,
            })
        })
        .collect()
}

fn cite_line(text: &str, cite: &str) -> Option<(usize, String)> {
    let mut parts = cite.rsplit(':');
    let _order = parts.next()?;
    let line: usize = parts.next()?.parse().ok()?;
    let quote = text.lines().nth(line.saturating_sub(1))?.trim().to_string();
    Some((line, quote))
}

fn compare_library_claims(
    claims: &[CandidateClaim],
    found: &[Vec<crate::library::LibraryPassage>],
    checked: bool,
    not_queried: usize,
    is_verb: &dyn Fn(&str) -> bool,
) -> LibraryComparison {
    let checked_claims = claims.len().min(MAX_LIBRARY_CLAIMS);
    let mut comparison = LibraryComparison {
        checked,
        claims: checked_claims,
        not_queried: not_queried.saturating_add(claims.len().saturating_sub(checked_claims)),
        ..Default::default()
    };
    if !checked {
        return comparison;
    }
    for (index, candidate) in claims.iter().enumerate().take(checked_claims) {
        let found = found.get(index).map(Vec::as_slice).unwrap_or(&[]);
        let mut shared = false;
        for passage in found {
            let label = format!("library:{}:{}", passage.document, passage.page);
            let lib_doc = rheo_read::query::prose::read_document(&label, &passage.quote, is_verb);
            let mut exact = false;
            for spec in &lib_doc.specs {
                let Some(lib_claim) = rheo_reason::project_complex::signed_claim(spec) else {
                    continue;
                };
                if lib_claim.subject == candidate.signed.subject
                    && lib_claim.predicate == candidate.signed.predicate
                    && lib_claim.condition == candidate.signed.condition
                    && lib_claim.modality == candidate.signed.modality
                {
                    shared = true;
                    exact = true;
                    if lib_claim.polarity != candidate.signed.polarity
                        && !comparison.conflicts.iter().any(|conflict| {
                            conflict.candidate_line == candidate.line
                                && conflict.document == passage.document
                                && conflict.page == passage.page
                        })
                    {
                        comparison.conflicts.push(LibraryConflict {
                            candidate_line: candidate.line,
                            candidate_claim: candidate.sentence.clone(),
                            library_claim: spec.claim.clone(),
                            document: passage.document.clone(),
                            page: passage.page,
                            quote: passage.quote.clone(),
                        });
                    }
                }
            }
            if !exact && let Some(negated) = lexical_negation(&candidate.signed, &passage.quote) {
                shared = true;
                let candidate_negative = candidate.signed.polarity == "negative";
                if negated != candidate_negative
                    && !comparison.conflicts.iter().any(|conflict| {
                        conflict.candidate_line == candidate.line
                            && conflict.document == passage.document
                            && conflict.page == passage.page
                    })
                {
                    comparison.conflicts.push(LibraryConflict {
                        candidate_line: candidate.line,
                        candidate_claim: candidate.sentence.clone(),
                        library_claim: format!(
                            "library sentence {} `{}`",
                            if negated { "negates" } else { "states" },
                            candidate.signed.predicate
                        ),
                        document: passage.document.clone(),
                        page: passage.page,
                        quote: passage.quote.clone(),
                    });
                }
            }
        }
        if shared {
            comparison.compared += 1;
        } else {
            comparison.unknown += 1;
        }
    }
    comparison
}

fn conflicts_json(conflicts: &[LibraryConflict]) -> Vec<serde_json::Value> {
    conflicts
        .iter()
        .map(|conflict| {
            json!({
                "candidate_line": conflict.candidate_line,
                "candidate_claim": conflict.candidate_claim,
                "library_claim": conflict.library_claim,
                "document": conflict.document,
                "page": conflict.page,
                "quote": conflict.quote,
            })
        })
        .collect()
}

/// The library query is the document's title/first line when it names a topic,
/// not the whole body: body terms (space, matrix, spin) pull unrelated books
/// into the advisory context. Fall back to the body when the title is too thin.
fn prose_library_query(content: &str) -> String {
    let heading = content
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with('#'))
        .map(|line| line.trim_start_matches('#').trim())
        .filter(|line| !line.is_empty());
    let candidate = heading.map(str::to_string).unwrap_or_else(|| {
        content
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or(content)
            .chars()
            .take(240)
            .collect()
    });
    if crate::library::query_terms(&candidate).len() >= 2 {
        candidate
    } else {
        content.to_string()
    }
}

fn prose_content(file: &str, content: &str, options: GateOptions<'_>) -> Result<ExitCode, String> {
    let GateOptions {
        goal,
        intent,
        suite,
        snapshot_files,
        write,
        as_json,
        red_required: _,
    } = options;
    let before = match fs::read_to_string(source_path(file)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("heal: {file}: {error}")),
    };
    let wordnet = crate::receipt::prose_wordnet()?;
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    // Keep the same `"doc"` label for both parses so baseline and candidate
    // citations compare identically without parsing `before` twice.
    let before_doc = rheo_read::query::prose::read_document("doc", &before, &is_verb);
    let baseline = rheo_read::query::prose::claim_pack(&before_doc).contradictions();
    let candidate_doc = rheo_read::query::prose::read_document("doc", content, &is_verb);
    let candidate_pack = rheo_read::query::prose::claim_pack(&candidate_doc);
    let introduced: Vec<(String, String)> = candidate_pack
        .contradictions()
        .into_iter()
        .filter(|pair| !baseline.contains(pair))
        .collect();
    let parsed_claims = candidate_doc.specs.len();
    let structural_skipped = candidate_doc
        .skipped
        .iter()
        .filter(|skip| is_structural_skip(&skip.reason))
        .count();
    let unparsed_skips: Vec<_> = candidate_doc
        .skipped
        .iter()
        .filter(|skip| !is_structural_skip(&skip.reason))
        .collect();
    let skipped_claims = unparsed_skips.len();
    if !introduced.is_empty() {
        let rows: Vec<String> = introduced
            .iter()
            .flat_map(|(left, right)| {
                let show = |cite: &str| {
                    cite_line(content, cite)
                        .map(|(line, quote)| format!("{file}:{line} — \"{quote}\""))
                        .unwrap_or_else(|| cite.to_string())
                };
                [
                    format!("  candidate: {}", show(left)),
                    format!("  candidate: {}", show(right)),
                ]
            })
            .collect();
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "refused",
                    "file": file,
                    "goal": goal,
                    "intent": intent_label(intent),
                    "reason": "the content contradicts an attested claim",
                    "contradictions": introduced,
                    "next": "revise or remove one of the conflicting claims; nothing was written",
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("intent: {}", intent_label(intent));
            println!("status: refused");
            println!("reason: the content contradicts an attested claim");
            for row in rows {
                println!("{row}");
            }
            println!("next: revise or remove one of the conflicting claims; nothing was written");
        }
        return Ok(ExitCode::from(2));
    }
    let before_claim_list = candidate_claims(&before_doc, &before);
    let claims = candidate_claims(&candidate_doc, content);
    let changed_claims = changed_candidate_claims(&before_claim_list, &claims);
    let has_books = crate::library::has_books();
    let (library_checked, library_hints, comparison) = if !has_books {
        (
            false,
            Vec::new(),
            LibraryComparison {
                checked: false,
                ..Default::default()
            },
        )
    } else if changed_claims.is_empty() {
        (
            true,
            Vec::new(),
            LibraryComparison {
                checked: true,
                not_queried: claims.len(),
                ..Default::default()
            },
        )
    } else {
        let title_query = prose_library_query(content);
        let mut queries = vec![title_query];
        queries.extend(
            changed_claims
                .iter()
                .take(MAX_LIBRARY_CLAIMS)
                .map(|claim| claim.claim.clone()),
        );
        let mut library_cache = std::collections::BTreeMap::new();
        let (checked, mut batches) =
            crate::library::passages_for_many(&queries, 3, &mut library_cache);
        let hints = if batches.is_empty() {
            Vec::new()
        } else {
            batches.remove(0)
        };
        let unchanged = claims.len().saturating_sub(changed_claims.len());
        let comparison =
            compare_library_claims(&changed_claims, &batches, checked, unchanged, &is_verb);
        (checked, hints, comparison)
    };
    if !comparison.conflicts.is_empty() {
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "refused",
                    "file": file,
                    "goal": goal,
                    "intent": intent_label(intent),
                    "reason": "the content contradicts an attested library claim",
                    "conflicts": conflicts_json(&comparison.conflicts),
                    "library_comparison": comparison.summary_json(),
                    "next": "revise or qualify the conflicting claim; nothing was written",
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("intent: {}", intent_label(intent));
            println!("status: refused");
            println!("reason: the content contradicts an attested library claim");
            println!(
                "library comparison: {} candidate claims, {} compared, {} conflicts, {} unknown",
                comparison.claims,
                comparison.compared,
                comparison.conflicts.len(),
                comparison.unknown
            );
            for conflict in &comparison.conflicts {
                println!(
                    "  candidate: {file}:{} — \"{}\"",
                    conflict.candidate_line,
                    rheo_effect::collapse_whitespace(&conflict.candidate_claim)
                );
                println!(
                    "  library: {} p{} — \"{}\"",
                    conflict.document,
                    conflict.page,
                    rheo_effect::collapse_whitespace(&conflict.quote)
                );
                println!("    claim: {}", conflict.library_claim);
            }
            println!("next: revise or qualify the conflicting claim; nothing was written");
        }
        return Ok(ExitCode::from(2));
    }
    let library_json: Vec<serde_json::Value> = library_hints
        .iter()
        .map(|passage| {
            json!({
                "document": passage.document,
                "page": passage.page,
                "quote": passage.quote,
            })
        })
        .collect();
    let goal_check = goal.map(|claim| crate::receipt::prose_goal_check(file, content, claim));
    if let Some(check) = &goal_check
        && check.status() == "contradicted"
    {
        let reason = check.summary();
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "refused",
                    "file": file,
                    "goal": goal,
                    "goal_check": check.to_json(),
                    "reason": reason,
                    "next": "revise the document or the goal; nothing was written",
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("goal: {}", check.summary());
            println!("status: refused");
            println!("next: revise the document or the goal; nothing was written");
        }
        return Ok(ExitCode::from(2));
    }
    let before_claims: Vec<(String, usize)> = before_claim_list
        .into_iter()
        .map(|claim| (claim.sentence, claim.line))
        .collect();
    let after_claims: Vec<(String, usize)> = claims
        .iter()
        .map(|claim| (claim.sentence.clone(), claim.line))
        .collect();
    let changed_units =
        crate::edit_gate::prose_units(file, &before, content, &before_claims, &after_claims);
    let changed_units_json: Vec<serde_json::Value> = changed_units
        .iter()
        .map(crate::edit_gate::ChangedUnit::to_json)
        .collect();
    let mut gate_checks = vec![
        crate::edit_gate::GateCheck::new(
            "internal_contradictions",
            "holds",
            format!("{parsed_claims} parsed; {skipped_claims} skipped"),
        )
        .with_span(file),
        crate::edit_gate::GateCheck::new(
            "library_comparison",
            if !library_checked || (comparison.compared == 0 && comparison.conflicts.is_empty()) {
                "unknown"
            } else {
                "holds"
            },
            if comparison.checked {
                comparison.summary_text()
            } else {
                "not checked (no library books)".to_string()
            },
        ),
    ];
    if let Some(check) = &goal_check {
        gate_checks.push(crate::edit_gate::GateCheck::new(
            "goal",
            check.status(),
            check.summary_tier(false),
        ));
    }
    let gate_checks_json: Vec<serde_json::Value> = gate_checks
        .iter()
        .map(crate::edit_gate::GateCheck::to_json)
        .collect();
    let diff = rheo_host::docdrift::unified_diff(Path::new(file), &before, content);
    let diff_summary =
        rheo_host::write_report::diff_summary_between(&[file.to_string()], &before, content);
    let mut skipped_reasons: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for skip in &unparsed_skips {
        *skipped_reasons.entry(skip.reason.clone()).or_default() += 1;
    }
    let skipped_rows: Vec<serde_json::Value> = unparsed_skips
        .iter()
        .take(8)
        .map(|skip| {
            json!({
                "line": skip.span.line,
                "reason": skip.reason,
                "sentence": skip.sentence,
            })
        })
        .collect();
    let claims_json = json!({
        "parsed": parsed_claims,
        "skipped": skipped_claims,
        "structural": structural_skipped,
        "skipped_reasons": skipped_reasons,
        "skipped_rows": skipped_rows,
    });
    let print_claims = || {
        if structural_skipped > 0 {
            println!(
                "claims: {parsed_claims} parsed, {skipped_claims} skipped ({structural_skipped} structural)"
            );
        } else {
            println!("claims: {parsed_claims} parsed, {skipped_claims} skipped");
        }
        for skip in unparsed_skips.iter().take(3) {
            println!(
                "  skipped: {file}:{} — {} — \"{}\"",
                skip.span.line,
                skip.reason,
                rheo_effect::collapse_whitespace(&skip.sentence)
            );
        }
        if skipped_claims > 3 {
            println!("  skipped: … {} more", skipped_claims - 3);
        }
    };
    let print_library_comparison = || {
        if comparison.checked {
            println!("library comparison: {}", comparison.summary_text());
            if comparison.claims == 0 && comparison.not_queried > 0 {
                println!("  note: no changed claims to query against the library");
            } else if comparison.compared == 0 && comparison.conflicts.is_empty() {
                println!(
                    "  note: no retrieved sentence matched the candidate subject and predicate"
                );
            }
        } else {
            println!("library comparison: not checked (no library books)");
        }
    };
    let print_diff = || {
        if !diff.is_empty() {
            print!("{diff}");
            if !diff.ends_with('\n') {
                println!();
            }
        }
    };
    if !write {
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "preview",
                    "file": file,
                    "goal": goal,
                    "intent": intent_label(intent),
                    "contradictions": 0,
                    "contradictions_scope": "internal claims only",
                    "claims": claims_json,
                    "library_checked": library_checked,
                    "library_comparison": comparison.summary_json(),
                    "library": library_json,
                    "checks": gate_checks_json,
                    "goal_check": goal_check.as_ref().map(|check| check.to_json()),
                    "changed_units": changed_units_json,
                    "test": suite.command,
                    "test_source": suite.test_source(),
                    "diff": diff,
                    "diff_summary": diff_summary,
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("intent: {}", intent_label(intent));
            print_library_context(library_checked, &library_hints, comparison.compared);
            print_claims();
            println!("contradictions: none introduced (internal claims only)");
            print_library_comparison();
            if let Some(check) = &goal_check {
                println!("goal: {}", check.summary_tier(false));
            }
            print_diff();
            println!("status: preview");
            print_uniform_report(&json!({
                "status": "preview",
                "file": file,
                "goal": goal,
                "intent": intent_label(intent),
                "claims": claims_json,
                "library_checked": library_checked,
                "library_comparison": comparison.summary_json(),
                "library": library_json,
                "checks": gate_checks_json,
                "goal_check": goal_check.as_ref().map(|check| check.to_json()),
                "changed_units": changed_units_json,
                "test": suite.command,
                "test_source": suite.test_source(),
                "diff": diff,
                "diff_summary": diff_summary,
            }));
        }
        return Ok(ExitCode::SUCCESS);
    }
    let (root, relative) = match movement_gate_locations(file) {
        Some(locations) => locations?,
        None => {
            let resolved_file = source_path(file);
            let parent = resolved_file.parent().unwrap_or(Path::new("."));
            let root = git_toplevel(&existing_dir(parent))?;
            let relative = relative_path(&root, file)?;
            (root, relative)
        }
    };
    let mut suite_cancelled = false;
    let mut suite_warning = None;
    let mut worktree_witness = None;
    let mut tree_state = None;
    let file_exists = source_path(file).exists();
    let effective_snapshot_files =
        effective_snapshot_files(&root, Some(&relative), file_exists, snapshot_files)?;
    if let Some(command) = suite.command.as_deref() {
        let tree = tree_state_for_write(
            &root,
            &relative,
            file,
            file_exists,
            &effective_snapshot_files,
        )?;
        tree_state = Some(tree);
        let verdict = run_document_oracle(
            &root,
            &relative,
            &before,
            content,
            "doc-oracle",
            command,
            suite,
            &effective_snapshot_files,
        )?;
        match &verdict {
            OracleVerdict::Failed { witness } => {
                let reason = "the verification command failed on the content";
                if as_json {
                    crate::json_out::print(
                        json!({
                            "status": "refused",
                            "file": file,
                            "goal": goal,
                            "reason": reason,
                            "test": command,
                            "stderr": witness_output(witness),
                            "witness": witness.to_json(),
                        }),
                        Path::new(file),
                    )?;
                } else {
                    println!("content: {file}");
                    println!("status: refused ({reason})");
                    println!("{}", witness_output(witness));
                }
                return Ok(ExitCode::from(1));
            }
            OracleVerdict::Cancelled { .. } => {
                suite_cancelled = true;
                suite_warning = suite.warning(true);
                worktree_witness = verdict.into_witness();
            }
            OracleVerdict::Passed { .. } | OracleVerdict::WeakOracle { .. } => {
                worktree_witness = verdict.into_witness();
            }
        }
    }
    let regressions: Vec<(String, String)> =
        crate::receipt::prose_contradictions(content, &is_verb)
            .into_iter()
            .filter(|pair| !baseline.contains(pair))
            .collect();
    if !regressions.is_empty() {
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "restored",
                    "file": file,
                    "goal": goal,
                    "reason": "the written document regressed; restored",
                    "contradictions": regressions,
                    "backup": "",
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("status: restored");
            println!("reason: the written document regressed; restored");
        }
        return Ok(ExitCode::from(1));
    }
    let existed = source_path(file).exists();
    let write = crate::edit_gate::commit_file(
        &root,
        &relative,
        file,
        existed.then_some(before.as_str()),
        content,
        "prose content heal",
        crate::edit_gate::object(json!({
            "semantics": "content/v1",
            "file": file,
            "goal": goal,
            "intent": intent_label(intent),
            "kind": "prose",
            "contradictions": 0,
            "claims": claims_json,
            "checks": gate_checks_json,
            "goal_check": goal_check.as_ref().map(|check| check.to_json()),
            "changed_units": changed_units_json,
            "library_checked": library_checked,
            "library_comparison": comparison.summary_json(),
            "library": library_json,
            "test": suite.command,
            "test_source": suite.test_source(),
            "diff_summary": diff_summary,
            "tree": tree_state.as_ref().map(TreeState::to_json),
            "oracle": suite.command.as_deref().map(|command| json!({"kind": "command", "command": command, "result": if suite_cancelled { "cancelled" } else { "passed" }})),
            "suite_cancelled": suite_cancelled,
            "warning": suite_warning.as_deref(),
            "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
        })),
    )?;
    let applied = write.applied;
    let backup = write.backup;
    let restore = write.restore;
    let receipt = write.receipt;
    if as_json {
        crate::json_out::print(
            json!({
                "status": "written",
                "file": file,
                "goal": goal,
                "intent": intent_label(intent),
                "contradictions": 0,
                "contradictions_scope": "internal claims only",
                "claims": claims_json,
                "library_checked": library_checked,
                "library_comparison": comparison.summary_json(),
                "library": library_json,
                "checks": gate_checks_json,
                "goal_check": goal_check.as_ref().map(|check| check.to_json()),
                "changed_units": changed_units_json,
                "test": suite.command,
                "test_source": suite.test_source(),
                "tree": tree_state.as_ref().map(TreeState::to_json),
                "diff_summary": diff_summary,
                "suite_cancelled": suite_cancelled,
                "warning": suite_warning.as_deref(),
                "diff": diff,
                "backup": backup.display().to_string(),
                "restore": restore,
                "plan_receipt": applied.receipt.display().to_string(),
                "receipt": receipt,
            }),
            Path::new(file),
        )?;
    } else {
        println!("content: {file}");
        println!("intent: {}", intent_label(intent));
        print_library_context(library_checked, &library_hints, comparison.compared);
        print_claims();
        print_library_comparison();
        if let Some(check) = &goal_check {
            println!("goal: {}", check.summary_tier(false));
        }
        if let Some(warning) = &suite_warning {
            println!("{warning}");
        }
        print_diff();
        println!("status: written (re-read: no internal contradiction)");
        println!("contradictions_scope: internal claims only");
        println!("backup: {}", backup.display());
        println!("restore: {restore}");
        println!("plan receipt: {}", applied.receipt.display());
        println!("receipt: {receipt}");
        print_uniform_report(&json!({"receipt": receipt}));
    }
    Ok(ExitCode::SUCCESS)
}

// ---------------------------------------------------------------- rust

fn rust_content(file: &str, content: &str, options: GateOptions<'_>) -> Result<ExitCode, String> {
    let GateOptions {
        goal,
        intent,
        suite,
        snapshot_files,
        write,
        as_json,
        red_required,
    } = options;
    let before = match fs::read_to_string(source_path(file)) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(format!("heal: {file}: {error}")),
    };
    if before == content {
        return refused(file, goal, "the content is unchanged", as_json);
    }
    // An integration test (`tests/*.rs`) is a test target, not a production
    // function. Its suite is the gate; the inline `#[cfg(test)]` witness
    // shape does not apply.
    if is_test_path(file) {
        return coverage_content(file, content, &before, options);
    }
    let changed = changed_functions(&before, content);
    let tests_changed = test_module(&before) != test_module(content);
    if changed.is_empty() {
        let production_changed = rheo_reason::adapter::without_tests(&before)
            != rheo_reason::adapter::without_tests(content);
        if production_changed {
            return content_witness_content(file, content, &before, options);
        }
        if !tests_changed {
            return refused(file, goal, "no function or test changed", as_json);
        }
        return coverage_content(file, content, &before, options);
    }
    // The subject is every changed function's own doc; `--goal` narrows to the
    // one it names. A doc that arrives with the body is self-attested, not the
    // prior attestation `documented` promises.
    let named = goal.and_then(|goal| choose_function(&changed, Some(goal)));
    if goal.is_some() && named.is_none() {
        let detail = format!(
            "the goal names no changed function ({}); omit --goal to check each function's doc",
            changed.join(", ")
        );
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "clarify",
                    "file": file,
                    "goal": goal,
                    "functions": changed,
                    "reason": detail,
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("status: clarify");
            println!("functions: {}", changed.join(", "));
            println!("reason: {detail}");
        }
        return Ok(ExitCode::from(1));
    }
    let mut checks: Vec<(String, crate::receipt::GoalCheck, bool)> = Vec::new();
    for changed_name in &changed {
        let claim = match (named.as_deref(), goal) {
            (Some(target), Some(goal)) if target == changed_name => goal.to_string(),
            _ => match crate::receipt::doc_claim(content, changed_name) {
                Some((doc, _)) => as_goal(&doc),
                None => continue,
            },
        };
        let check = crate::receipt::goal_check(file, content, changed_name, &claim);
        // A doc-derived check whose prose is outside the claim grammar is not
        // worth a stray `docs: unread` line when the caller gave no goal; the
        // red-before suite is the witness and the function stays unchecked.
        let explicit_goal = goal.is_some() && named.as_deref() == Some(changed_name.as_str());
        if !explicit_goal
            && check.status() == "refused"
            && check.reason() == Some("goal text did not parse as a claim or mechanism")
        {
            continue;
        }
        // A claim the doc denies is a refusal; a body the reader cannot match
        // is unread, and the suite/red is the witness.
        if check.status() == "contradicted" {
            if as_json {
                crate::json_out::print(
                    json!({
                        "status": "refused",
                        "file": file,
                        "function": changed_name,
                        "goal": claim,
                        "goal_check": check.to_json(),
                        "reason": check.summary(),
                    }),
                    Path::new(file),
                )?;
            } else {
                println!("content: {file}");
                println!("function: {changed_name}");
                println!("goal: {}", check.summary());
                println!("status: refused");
            }
            return Ok(ExitCode::from(2));
        }
        let predates = match (
            crate::receipt::doc_claim(&before, changed_name),
            crate::receipt::doc_claim(content, changed_name),
        ) {
            (Some((base, _)), Some((after, _))) => base == after,
            _ => false,
        };
        checks.push((changed_name.clone(), check, predates));
    }
    let name = named
        .clone()
        .or_else(|| checks.first().map(|(checked, _, _)| checked.clone()))
        .unwrap_or_else(|| changed[0].clone());
    let role = |function: &str| -> &'static str {
        if named.as_deref() == Some(function) {
            "goal"
        } else if let Some((_, check, predates)) =
            checks.iter().find(|(name, _, _)| name == function)
        {
            check.tier(*predates)
        } else {
            "unchecked"
        }
    };
    let goal_status = checks
        .iter()
        .find(|(checked, _, _)| *checked == name)
        .map(|(_, check, predates)| check.tier(*predates))
        .unwrap_or("unread");
    let ledger = |_name: &str| {
        changed
            .iter()
            .map(|function| format!("{function} ({})", role(function)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let ledger_json = |_name: &str| {
        changed
            .iter()
            .map(|function| {
                json!({
                    "name": function,
                    "role": role(function),
                })
            })
            .collect::<Vec<_>>()
    };
    let named_check = checks
        .iter()
        .find(|(checked, _, _)| Some(checked.as_str()) == named.as_deref());
    let checks_json: Vec<serde_json::Value> = checks
        .iter()
        .map(|(checked, check, predates)| {
            json!({
                "name": checked,
                "tier": check.tier(*predates),
                "status": check.status(),
                "summary": check.summary_tier(*predates),
            })
        })
        .collect();
    let changed_units_json: Vec<serde_json::Value> = crate::edit_gate::function_units(
        rheo_code::code_reader::Language::Rust,
        file,
        &before,
        content,
    )
    .iter()
    .map(crate::edit_gate::ChangedUnit::to_json)
    .collect();
    let resolved_file = source_path(file);
    let root = git_toplevel(resolved_file.parent().unwrap_or(Path::new(".")))?;
    let relative = relative_path(&root, file)?;
    let file_exists = source_path(file).exists();
    let effective_snapshot_files =
        effective_snapshot_files(&root, Some(&relative), file_exists, snapshot_files)?;
    let base_test = suite.command_for(&root, &source_path(file))?;
    let test = if suite.test_source() == "derived" && !changed.is_empty() {
        let mut commands = rust_targeted_test_commands(&root, file, content, &changed, &base_test);
        for name in rheo_code::code_reader::changed_tests(
            rheo_code::code_reader::Language::Rust,
            &before,
            content,
        ) {
            let command = format!("{base_test} {name}");
            if !commands.contains(&command) {
                commands.push(command);
            }
        }
        combined_command(&commands)
    } else {
        base_test
    };
    let mut diff = String::new();
    for changed_name in &changed {
        let before_item = rheo_reason::code_source::function_item(&before, changed_name)
            .or_else(|| rheo_reason::adapter::function_slice(&before, changed_name))
            .unwrap_or("");
        let after_item = rheo_reason::code_source::function_item(content, changed_name)
            .or_else(|| rheo_reason::adapter::function_slice(content, changed_name))
            .unwrap_or("");
        diff.push_str(&rheo_host::docdrift::unified_diff(
            Path::new(&format!("{}:{changed_name}", relative.display())),
            before_item,
            after_item,
        ));
    }
    let before_tests = test_module(&before);
    let after_tests = test_module(content);
    let test_diff = (before_tests != after_tests).then(|| {
        rheo_host::docdrift::unified_diff(
            Path::new(&format!("{}:tests", relative.display())),
            before_tests,
            after_tests,
        )
    });
    let diff_summary = rheo_host::write_report::diff_summary_between(
        &[relative.display().to_string()],
        &before,
        content,
    );
    let preview_tree = tree_preview(&root, &effective_snapshot_files, file_exists)?;
    let preview_oracle = oracle_view(
        &test,
        suite.test_source(),
        &root,
        None,
        "planned: detached git worktree at HEAD; CARGO_TARGET_DIR=<root>/target",
    );
    if !write {
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "preview",
                    "file": file,
                    "function": name,
                    "goal": goal,
                    "intent": intent_label(intent),
                    "goal_status": goal_status,
                    "goal_check": named_check.map(|(_, check, _)| check.to_json()),
                    "checks": checks_json,
                    "functions": ledger_json(&name),
                    "changed_units": changed_units_json,
                    "test": test,
                    "test_source": suite.test_source(),
                    "oracle": preview_oracle,
                    "tree": preview_tree,
                    "red": red_content(&before, content).is_some(),
                    "diff": diff,
                    "diff_summary": diff_summary,
                    "test_diff": test_diff,
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("intent: {}", intent_label(intent));
            println!("function: {name}");
            println!("functions: {}", ledger(&name));
            if let Some((checked, check, predates)) = named_check {
                println!("goal: {checked} {}", check.summary_tier(*predates));
            } else if goal.is_some() {
                println!("goal: unread (the suite is the witness)");
            }
            for (checked, check, predates) in &checks {
                if Some(checked.as_str()) != named.as_deref() {
                    println!("docs: {checked} {}", check.summary_tier(*predates));
                }
            }
            println!("test: {test}");
            if preview_tree["clean"] == false {
                println!("tree: dirty (non-clean; pass snapshot_files to write through the gate)");
            }
            println!(
                "red-before: {}",
                if red_content(&before, content).is_some() {
                    if rheo_reason::adapter::function_slice(&before, &name).is_some() {
                        "planned (assert required: the function exists; the test module is kept, the production is reverted)"
                    } else {
                        "planned (compile-red is a new surface; the test module is kept, the production is reverted)"
                    }
                } else {
                    "none (the production change is not inside a function; a write would refuse)"
                }
            );
            print!("{diff}");
            if let Some(tests) = &test_diff {
                print!("{tests}");
            }
            println!("status: preview (not applied)");
            print_uniform_report(&json!({
                "status": "preview",
                "file": file,
                "function": name,
                "goal": goal,
                "intent": intent_label(intent),
                "goal_status": goal_status,
                "goal_check": named_check.map(|(_, check, _)| check.to_json()),
                "checks": checks_json,
                "functions": ledger_json(&name),
                "changed_units": changed_units_json,
                "test": test,
                "test_source": suite.test_source(),
                "oracle": preview_oracle,
                "tree": preview_tree,
                "red": red_content(&before, content).is_some(),
                "diff": diff,
                "diff_summary": diff_summary,
                "test_diff": test_diff,
            }));
        }
        return Ok(ExitCode::SUCCESS);
    }
    let tree = tree_state_for_write(
        &root,
        &relative,
        file,
        file_exists,
        &effective_snapshot_files,
    )?;
    let Some(red) = red_content(&before, content) else {
        return refused(
            file,
            goal,
            "the production change is not inside a function; the suite is green but the change is not witnessed",
            as_json,
        );
    };
    let existed = !changed.is_empty()
        && changed.iter().all(|changed_name| {
            rheo_reason::adapter::function_slice(&before, changed_name).is_some()
        });
    let worktree = gate_worktree(&root, content, &effective_snapshot_files)?;
    let oracle = oracle_view(
        &test,
        suite.test_source(),
        &root,
        Some(worktree.dir()),
        "detached git worktree at HEAD; the production is reverted to before while new tests stay for red-before, then the proposed content is staged and copied back only after green",
    );
    // Before state: the new tests with the production reverted. The probe
    // requires a red failure; the after state is the proposed content.
    write_at(worktree.dir(), &relative, &red)?;
    let spec = suite.apply_timeout(worktree_spec(
        "rust-content",
        worktree.dir(),
        &root,
        &test,
        vec![relative.display().to_string()],
        RedRequirement::MustFail,
    ));
    let verdict = run_oracle_verdict(worktree.dir(), spec, suite.cancels_on_timeout(), || {
        write_at(worktree.dir(), &relative, content)
    })?;
    let verdict = accept_weak_oracle(verdict, red_required);
    let suite_cancelled = verdict.cancelled();
    let red_output = verdict
        .witness()
        .map(|witness| witness.red_stderr_tail.clone())
        .unwrap_or_default();
    let red = match &verdict {
        OracleVerdict::Passed { red, .. } => *red,
        OracleVerdict::Cancelled { .. } => "none (suite cancelled)",
        OracleVerdict::WeakOracle { witness } => {
            return refused_oracle(
                file,
                goal,
                "the test passes on the reverted production (UnknownWeakOracle)",
                &test,
                suite.test_source(),
                &oracle,
                Some(witness),
                as_json,
            );
        }
        OracleVerdict::Failed { witness } => {
            if as_json {
                crate::json_out::print(
                    json!({
                        "status": "refused",
                        "file": file,
                        "function": name,
                        "goal": goal,
                        "reason": "the suite failed on the proposed content",
                        "test": test,
                        "test_source": suite.test_source(),
                        "oracle": oracle,
                        "stderr": witness_output(witness),
                        "witness": witness.to_json(),
                    }),
                    Path::new(file),
                )?;
            } else {
                println!("content: {file}");
                println!("status: refused (the suite failed on the content)");
                println!("test: {test}");
                println!("{}", witness_output(witness));
                println!(
                    "next: fix the failing test named above, or run the changed test target locally"
                );
            }
            return Ok(ExitCode::from(1));
        }
    };
    let worktree_witness = verdict.into_witness();
    if !suite_cancelled && existed && red == "compile" {
        return refused_oracle(
            file,
            goal,
            "the test did not compile against the reverted production; an existing function needs an assert-red (a compile-red is a new surface)",
            &test,
            suite.test_source(),
            &oracle,
            worktree_witness.as_ref(),
            as_json,
        );
    }
    let suite_warning = suite.warning(suite_cancelled);
    let existed_file = source_path(file).exists();
    let write = crate::edit_gate::commit_file(
        &root,
        &relative,
        file,
        existed_file.then_some(before.as_str()),
        content,
        "rust content heal",
        crate::edit_gate::object(json!({
            "semantics": "content/v1",
            "file": file,
            "function": name,
            "goal": goal,
            "intent": intent_label(intent),
            "kind": "rust",
            "test": test,
            "test_source": suite.test_source(),
            "oracle": oracle,
            "tree": tree.to_json(),
            "functions": ledger_json(&name),
            "changed_units": changed_units_json,
            "checks": checks_json,
            "red": red,
            "diff_summary": diff_summary,
            "red_new_surface": !suite_cancelled && !existed && red == "compile",
            "red_stderr": red_output,
            "suite_cancelled": suite_cancelled,
            "warning": suite_warning.as_deref(),
            "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
        })),
    )?;
    let applied = write.applied;
    let backup = write.backup;
    let restore = write.restore;
    let receipt = write.receipt;
    if as_json {
        crate::json_out::print(
            json!({
                "status": "written",
                "file": file,
                "function": name,
                "goal": goal,
                "intent": intent_label(intent),
                "changed_units": changed_units_json,
                "test": test,
                "test_source": suite.test_source(),
                "oracle": oracle,
                "tree": tree.to_json(),
                "red": red,
                "diff_summary": diff_summary,
                "suite_cancelled": suite_cancelled,
                "warning": suite_warning.as_deref(),
                "backup": backup.display().to_string(),
                "restore": restore,
                "plan_receipt": applied.receipt.display().to_string(),
                "receipt": receipt,
                "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
            }),
            Path::new(file),
        )?;
    } else {
        println!("content: {file}");
        println!("intent: {}", intent_label(intent));
        println!("function: {name}");
        println!("functions: {}", ledger(&name));
        if let Some((checked, check, predates)) = named_check {
            println!("goal: {checked} {}", check.summary_tier(*predates));
        } else if goal.is_some() {
            println!("goal: unread (the suite is the witness)");
        }
        for (checked, check, predates) in &checks {
            if Some(checked.as_str()) != named.as_deref() {
                println!("docs: {checked} {}", check.summary_tier(*predates));
            }
        }
        println!("test: {test}");
        if let Some(warning) = &suite_warning {
            println!("{warning}");
            println!("status: written (suite cancelled; write was made to file)");
        } else {
            println!("status: written (suite green; red-before: {red})");
        }
        println!("backup: {}", backup.display());
        println!("restore: {restore}");
        println!("plan receipt: {}", applied.receipt.display());
        println!("receipt: {receipt}");
        print_uniform_report(&json!({"receipt": receipt}));
    }
    Ok(ExitCode::SUCCESS)
}

/// A test-only edit is a **coverage** addition, not a production repair: the
/// suite must be green, but there is no production change to revert, so the
/// receipt says `coverage` and does not claim a red-before.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SuiteOnlyKind {
    TestCoverage,
    ContentWitness,
}

impl SuiteOnlyKind {
    fn coverage(self) -> bool {
        matches!(self, Self::TestCoverage)
    }

    fn red(self) -> &'static str {
        if self.coverage() {
            "not applicable (test-only)"
        } else {
            "none (content witness)"
        }
    }

    fn label(self) -> &'static str {
        if self.coverage() {
            "test-only coverage"
        } else {
            "content witness"
        }
    }

    fn failure(self) -> &'static str {
        if self.coverage() {
            "the suite failed on the test-only content"
        } else {
            "the suite failed on the content"
        }
    }

    fn plan_note(self) -> &'static str {
        if self.coverage() {
            "coverage content heal"
        } else {
            "content witness heal"
        }
    }

    fn staging(self) -> &'static str {
        if self.coverage() {
            "detached git worktree at HEAD; the test-only content is staged there and copied back only after green"
        } else {
            "detached git worktree at HEAD; the content is staged there and copied back only after green"
        }
    }
}

fn coverage_content(
    file: &str,
    content: &str,
    before: &str,
    options: GateOptions<'_>,
) -> Result<ExitCode, String> {
    suite_only_content(file, content, before, options, SuiteOnlyKind::TestCoverage)
}

fn content_witness_content(
    file: &str,
    content: &str,
    before: &str,
    options: GateOptions<'_>,
) -> Result<ExitCode, String> {
    suite_only_content(
        file,
        content,
        before,
        options,
        SuiteOnlyKind::ContentWitness,
    )
}

/// Shared suite-only gate: test-only coverage (no red-before exists) and
/// top-level/doc content witnesses (syntax/checks + green suite; behavior has
/// no function to revert). Both record the red label honestly.
fn suite_only_content(
    file: &str,
    content: &str,
    before: &str,
    options: GateOptions<'_>,
    suite_kind: SuiteOnlyKind,
) -> Result<ExitCode, String> {
    let GateOptions {
        goal,
        intent,
        suite,
        snapshot_files,
        write,
        as_json,
        red_required: _,
    } = options;
    let resolved_file = source_path(file);
    let parent = resolved_file.parent().unwrap_or(Path::new("."));
    let root = git_toplevel(&existing_dir(parent))?;
    let relative = relative_path(&root, file)?;
    let file_exists = source_path(file).exists();
    let effective_snapshot_files =
        effective_snapshot_files(&root, Some(&relative), file_exists, snapshot_files)?;
    let test = suite.command_for(&root, &source_path(file))?;
    let kind = rheo_code::code_reader::adapter_for(Path::new(file))
        .and_then(|adapter| adapter.language)
        .map(|language| language.name().to_ascii_lowercase())
        .unwrap_or_else(|| "code".to_string());
    let coverage = suite_kind.coverage();
    let preview_tree = tree_preview(&root, &effective_snapshot_files, file_exists)?;
    let preview_oracle = oracle_view(
        &test,
        suite.test_source(),
        &root,
        None,
        "planned: detached git worktree at HEAD; CARGO_TARGET_DIR=<root>/target",
    );
    let preview_diff = rheo_host::docdrift::unified_diff(
        Path::new(&relative.display().to_string()),
        before,
        content,
    );
    let preview_diff_summary = rheo_host::write_report::diff_summary_between(
        &[relative.display().to_string()],
        before,
        content,
    );
    if !write {
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "preview",
                    "file": file,
                    "goal": goal,
                    "intent": intent_label(intent),
                    "test": test,
                    "test_source": suite.test_source(),
                    "oracle": preview_oracle,
                    "tree": preview_tree,
                    "coverage": coverage,
                    "content_witness": !coverage,
                    "red": suite_kind.red(),
                    "diff": preview_diff,
                    "diff_summary": preview_diff_summary,
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("goal: {}", goal.unwrap_or("none"));
            println!("intent: {}", intent_label(intent));
            println!("test: {test}");
            println!("red-before: {}", suite_kind.red());
            print!("{preview_diff}");
            println!("status: preview (not applied)");
            print_uniform_report(&json!({
                "status": "preview",
                "file": file,
                "goal": goal,
                "intent": intent_label(intent),
                "test": test,
                "test_source": suite.test_source(),
                "oracle": preview_oracle,
                "tree": preview_tree,
                "coverage": coverage,
                "content_witness": !coverage,
                "red": suite_kind.red(),
                "diff": preview_diff,
                "diff_summary": preview_diff_summary,
            }));
        }
        return Ok(ExitCode::SUCCESS);
    }
    let tree = tree_state_for_write(
        &root,
        &relative,
        file,
        file_exists,
        &effective_snapshot_files,
    )?;
    let worktree = gate_worktree(&root, content, &effective_snapshot_files)?;
    let oracle = oracle_view(
        &test,
        suite.test_source(),
        &root,
        Some(worktree.dir()),
        suite_kind.staging(),
    );
    let spec = suite.apply_timeout(worktree_spec(
        "coverage-content",
        worktree.dir(),
        &root,
        &test,
        vec![relative.display().to_string()],
        RedRequirement::NotRequired,
    ));
    let verdict = run_oracle_verdict(worktree.dir(), spec, suite.cancels_on_timeout(), || {
        write_at(worktree.dir(), &relative, content)
    })?;
    let suite_cancelled = verdict.cancelled();
    if let OracleVerdict::Failed { witness } = &verdict {
        let reason = suite_kind.failure();
        if as_json {
            crate::json_out::print(
                json!({
                    "status": "refused",
                    "file": file,
                    "goal": goal,
                    "reason": reason,
                    "test": test,
                    "test_source": suite.test_source(),
                    "oracle": oracle,
                    "stderr": witness_output(witness),
                    "witness": witness.to_json(),
                }),
                Path::new(file),
            )?;
        } else {
            println!("content: {file}");
            println!("status: refused ({reason})");
            println!("{}", witness_output(witness));
        }
        return Ok(ExitCode::from(1));
    }
    let worktree_witness = verdict.into_witness();
    let suite_warning = suite.warning(suite_cancelled);
    let existed_file = source_path(file).exists();
    let diff_summary =
        rheo_host::write_report::diff_summary_between(&[file.to_string()], before, content);
    let red = if suite_cancelled {
        "none (suite cancelled)"
    } else {
        suite_kind.red()
    };
    let write = crate::edit_gate::commit_file(
        &root,
        &relative,
        file,
        existed_file.then_some(before),
        content,
        suite_kind.plan_note(),
        crate::edit_gate::object(json!({
            "semantics": "content/v1",
            "file": file,
            "goal": goal,
            "intent": intent_label(intent),
            "kind": kind,
            "coverage": coverage,
            "content_witness": !coverage,
            "test": test,
            "test_source": suite.test_source(),
            "oracle": oracle,
            "tree": tree.to_json(),
            "diff_summary": diff_summary,
            "red": red,
            "suite_cancelled": suite_cancelled,
            "warning": suite_warning.as_deref(),
            "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
        })),
    )?;
    let applied = write.applied;
    let backup = write.backup;
    let restore = write.restore;
    let receipt = write.receipt;
    if as_json {
        crate::json_out::print(
            json!({
                "status": "written",
                "file": file,
                "goal": goal,
                "intent": intent_label(intent),
                "test": test,
                "test_source": suite.test_source(),
                "oracle": oracle,
                "tree": tree.to_json(),
                "diff_summary": diff_summary,
                "coverage": coverage,
                "content_witness": !coverage,
                "red": red,
                "suite_cancelled": suite_cancelled,
                "warning": suite_warning.as_deref(),
                "backup": backup.display().to_string(),
                "restore": restore,
                "plan_receipt": applied.receipt.display().to_string(),
                "receipt": receipt,
                "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
            }),
            Path::new(file),
        )?;
    } else {
        println!("content: {file}");
        println!("intent: {}", intent_label(intent));
        if let Some(warning) = &suite_warning {
            println!("{warning}");
            println!("status: written (suite cancelled; write was made to file)");
        } else {
            println!("status: written ({}; suite green)", suite_kind.label());
        }
        println!("backup: {}", backup.display());
        println!("restore: {restore}");
        println!("plan receipt: {}", applied.receipt.display());
        println!("receipt: {receipt}");
        print_uniform_report(&json!({"receipt": receipt}));
    }
    Ok(ExitCode::SUCCESS)
}

/// A file the contract/suite law does not judge: manifests, data, benches,
/// examples, a build script. Named `unchecked` with a digest, never silent.
fn is_shell_path(path: &str) -> bool {
    matches!(
        Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str()),
        Some("sh" | "bash")
    )
}

/// A recognised source language with no behavioral diff gate (WGSL): the
/// file is still source, not a manifest or build script, so a patch gets a
/// content-witness receipt and the crate suite runs when another file needs
/// one, rather than an `unchecked` refusal.
fn content_witness_path(path: &str) -> bool {
    if path.starts_with("benches/") || path.starts_with("examples/") || path == "build.rs" {
        return false;
    }
    rheo_code::code_reader::adapter_for(Path::new(path))
        .is_some_and(|adapter| adapter.language.is_some() && !adapter.diff_gate)
}

fn unchecked_path(path: &str) -> bool {
    let prose = path.ends_with(".md") || path.ends_with(".txt");
    if prose || is_shell_path(path) || content_witness_path(path) {
        return false;
    }
    let gate = rheo_code::code_reader::adapter_for(Path::new(path))
        .is_some_and(|adapter| adapter.diff_gate);
    !gate || path.starts_with("benches/") || path.starts_with("examples/") || path == "build.rs"
}

fn test_module(source: &str) -> &str {
    source
        .find("#[cfg(test)]")
        .map(|at| &source[at..])
        .unwrap_or("")
}

/// One concrete next step for the common write refusals. The reason is the
/// verdict; the next is what a caller should change, so an agent does not have
/// to infer it from the prose.
fn next_step(reason: &str) -> Option<&'static str> {
    if reason.contains("UnknownWeakOracle") {
        Some(
            "add or strengthen a test that fails against the old production; or pass red_before:\"optional\" to write with a green-suite weak-oracle warning; a test-only change is a coverage write and needs no goal",
        )
    } else if reason.contains("the production change is not inside a function") {
        Some(
            "the production change is outside any function (for example a top-level const, struct, or derive); move it into a function-level change or edit the top-level item outside the diff gate",
        )
    } else if reason.contains("python syntax") {
        Some("fix the Python syntax named above; the file was not written")
    } else if reason.contains("bash syntax") {
        Some("fix the shell syntax named above; the file was not written")
    } else if reason.contains("the content is unchanged") {
        Some("edit the content before writing")
    } else if reason.contains("regressed") {
        Some("remove the introduced contradiction, or restore the prior text")
    } else if reason.contains("no production function") {
        Some("omit `goal` for a test-only/doc-only patch; the suite is the coverage gate")
    } else if reason.contains("goal names no changed function") {
        Some("name one of the changed functions in the goal, or omit `goal` for a coverage write")
    } else if reason.contains("no function or test changed") {
        Some("change a production function or a test; a doc-only edit has no witness")
    } else if reason.contains("did not compile against the reverted production") {
        Some(
            "use an assert-red that fails at runtime on the old body; a compile-red only witnesses a new surface",
        )
    } else if reason.contains("suite failed") {
        Some("fix the failing test named above, or run the changed test target locally")
    } else if reason.contains("does not apply") || reason.contains("corrupt patch") {
        Some("refresh the patch against the current base, or pass `--base REV`")
    } else if reason.contains("the patch names no file") {
        Some("include `---`/`+++` file headers in the patch")
    } else if reason.contains("the diff write handles") {
        Some("use `heal --content` for this file type")
    } else if reason.contains("frozen path") {
        Some("choose a non-frozen file, or update the frozen-path policy explicitly")
    } else {
        None
    }
}

fn refused(
    file: &str,
    goal: Option<&str>,
    reason: &str,
    as_json: bool,
) -> Result<ExitCode, String> {
    let next = next_step(reason);
    if as_json {
        crate::json_out::print(
            json!({
                "status": "refused",
                "file": file,
                "goal": goal,
                "reason": reason,
                "next": next,
            }),
            Path::new(file),
        )?;
    } else {
        println!("content: {file}");
        println!("status: refused");
        println!("reason: {reason}");
        if let Some(next) = next {
            println!("next: {next}");
        }
    }
    Ok(ExitCode::from(1))
}

#[allow(clippy::too_many_arguments)]
fn refused_oracle(
    file: &str,
    goal: Option<&str>,
    reason: &str,
    test: &str,
    test_source: &str,
    oracle: &serde_json::Value,
    witness: Option<&Witness>,
    as_json: bool,
) -> Result<ExitCode, String> {
    let next = next_step(reason);
    if as_json {
        crate::json_out::print(
            json!({
                "status": "refused",
                "file": file,
                "goal": goal,
                "reason": reason,
                "test": test,
                "test_source": test_source,
                "oracle": oracle,
                "witness": witness.map(Witness::to_json),
                "next": next,
            }),
            Path::new(file),
        )?;
    } else {
        println!("content: {file}");
        println!("status: refused");
        println!("reason: {reason}");
        println!("test: {test}");
        println!("test_source: {test_source}");
        if let Some(command) = oracle.get("command").and_then(serde_json::Value::as_str) {
            println!("oracle command: {command}");
        }
        if let Some(cwd) = oracle.get("cwd").and_then(serde_json::Value::as_str) {
            println!("oracle cwd: {cwd}");
        }
        if let Some(staging) = oracle.get("staging").and_then(serde_json::Value::as_str) {
            println!("oracle staging: {staging}");
        }
        if let Some(next) = next {
            println!("next: {next}");
        }
    }
    Ok(ExitCode::from(1))
}

/// The production functions whose body differs or was removed between the two
/// sources. A test function (after the first `#[cfg(test)]`) is not a goal
/// target. The after source with every changed production function reverted to
/// its before slice and deleted functions restored; tests anywhere in the file
/// are kept, not just a tail module. None when the production text changed
/// outside a function (unwitnessable).
fn revert_production_language(
    language: rheo_code::code_reader::Language,
    before: &str,
    after: &str,
) -> Option<String> {
    let changed = changed_functions_language(language, before, after);
    if changed.is_empty() {
        return None;
    }
    // Rust's red state is the old production text plus the new tests. A
    // function-only revert can leave after's struct/type fields next to
    // before's old struct literals, producing a false compile-red. Reverting
    // the whole production text keeps the old surface consistent while the
    // test still cannot compile against a genuinely new API.
    if language == rheo_code::code_reader::Language::Rust
        && let Some(tests) = rheo_reason::adapter::tests_source(after)
    {
        let mut out = rheo_reason::adapter::without_tests(before)
            .trim_end()
            .to_string();
        if !tests.trim().is_empty() {
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(&tests);
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        return Some(out);
    }
    if changed.iter().any(|name| {
        rheo_code::code_reader::function_source(language, before, name).is_some()
            && rheo_code::code_reader::function_source(language, after, name).is_none()
    }) {
        return Some(before.to_string());
    }
    let mut red = after.to_string();
    let existing: Vec<&String> = changed
        .iter()
        .filter(|name| rheo_code::code_reader::function_source(language, before, name).is_some())
        .collect();
    if existing.is_empty() {
        // Only new functions: remove them. The test cannot compile against
        // the old surface, which is the allowed compile witness of a new one.
        for name in &changed {
            let after_slice = rheo_code::code_reader::function_source(language, after, name)?;
            let at = red.find(after_slice)?;
            red.replace_range(at..at + after_slice.len(), "");
        }
        return Some(red);
    }
    // Revert the existing functions; keep new ones, which changed callers may
    // still reference. A test that exercises only the new surface is weak.
    for name in existing {
        let after_slice = rheo_code::code_reader::function_source(language, after, name)?;
        let before_slice = rheo_code::code_reader::function_source(language, before, name)?;
        let at = red.find(after_slice)?;
        red.replace_range(at..at + after_slice.len(), before_slice);
    }
    Some(red)
}

fn revert_production(before: &str, after: &str) -> Option<String> {
    revert_production_language(rheo_code::code_reader::Language::Rust, before, after)
}

fn changed_functions_language(
    language: rheo_code::code_reader::Language,
    before: &str,
    after: &str,
) -> Vec<String> {
    // `function_names` is the library list for Rust: it already drops
    // functions inside `#[cfg(test)]` modules. A second filter skipped real
    // production code below an early test module.
    rheo_code::code_reader::changed_functions(language, before, after)
}

fn changed_functions(before: &str, after: &str) -> Vec<String> {
    changed_functions_language(rheo_code::code_reader::Language::Rust, before, after)
}

/// A doc sentence is the goal when no goal was given: lowercase the opener so
/// the reader sees a claim, not a title.
fn as_goal(doc: &str) -> String {
    let mut chars = doc.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// One changed function is the target. Several require the goal to name one;
/// a bare goal is a clarification, not a guess.
fn choose_function(changed: &[String], goal: Option<&str>) -> Option<String> {
    if changed.len() == 1 {
        return Some(changed[0].clone());
    }
    let goal = goal?;
    let lower = goal.to_lowercase();
    let tokens: Vec<String> = lower
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect();
    // The goal's subject is the target: `step moves ...` names `step`, and
    // the object (`... not a wall`) does not steal it.
    let first = tokens.iter().find(|token| {
        !matches!(
            token.as_str(),
            "the" | "a" | "an" | "this" | "that" | "it" | "its"
        )
    });
    if let Some(first) = first
        && let Some(name) = changed.iter().find(|name| name.to_lowercase() == *first)
    {
        return Some(name.clone());
    }
    // A backticked name is explicit.
    let segments: Vec<&str> = goal.split('`').collect();
    for segment in segments.iter().skip(1).step_by(2) {
        let segment = segment.trim();
        if let Some(name) = changed.iter().find(|name| name.as_str() == segment) {
            return Some(name.clone());
        }
    }
    None
}

/// The changed production functions are reverted in place; every test is kept.
/// A test module in the middle is not split by guess.
fn red_content(before: &str, after: &str) -> Option<String> {
    // Revert the changed production functions, keep every test.
    revert_production(before, after)
}

fn test_command(root: &Path, file: &Path) -> Result<String, String> {
    let crate_dir = nearest_manifest(file)?;
    let manifest =
        fs::read_to_string(crate_dir.join("Cargo.toml")).map_err(|error| error.to_string())?;
    let name = package_name(&manifest)
        .ok_or_else(|| format!("{} has no package name", crate_dir.display()))?;
    let standalone = fs::read_to_string(crate_dir.join("Cargo.toml"))
        .map(|text| text.contains("[workspace]"))
        .unwrap_or(false);
    let workspace = fs::read_to_string(root.join("Cargo.toml"))
        .map(|text| text.contains("[workspace]"))
        .unwrap_or(false);
    if standalone {
        // A nested standalone workspace is its own root; select it by
        // manifest, not by a package name the enclosing workspace cannot see.
        Ok(format!(
            "cargo test --manifest-path {}",
            crate_dir.join("Cargo.toml").display()
        ))
    } else if workspace {
        Ok(format!("cargo test -p {name}"))
    } else if crate_dir == root {
        Ok("cargo test".to_string())
    } else {
        Ok(format!(
            "cargo test --manifest-path {}",
            crate_dir.join("Cargo.toml").display()
        ))
    }
}

/// Narrow a crate-wide test command to the target that can witness the
/// change: an integration file runs `--test stem`, a src file runs `--lib` or
/// `--bins`. A timing test in another module is not a red-before oracle.
fn suite_timeout_label(timeout_ms: Option<u64>) -> String {
    match timeout_ms {
        Some(ms) if ms % 1000 == 0 => format!("{}s", ms / 1000),
        Some(ms) => format!("{:.1}s", ms as f64 / 1000.0),
        None => "the suite timeout".to_string(),
    }
}

fn oracle_cancelled_warning(timeout_ms: Option<u64>) -> String {
    format!(
        "WARNING: suite was cancelled after running for too long ({} timeout); the write was made to the file anyway, without suite verification.",
        suite_timeout_label(timeout_ms)
    )
}

fn mentions_identifier(text: &str, name: &str) -> bool {
    let bare = name.rsplit('.').next().unwrap_or(name);
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .any(|token| token == bare)
}

fn rust_test_functions(text: &str) -> Vec<(String, String)> {
    rheo_reason::code_source::test_function_slices(text)
        .into_iter()
        .filter_map(|(name, start, end)| {
            text.get(start..end).map(|slice| (name, slice.to_string()))
        })
        .collect()
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with('.') || name == "target")
            {
                continue;
            }
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// Narrow a Rust suite to test functions that name one of the changed
/// functions: inline tests in the changed file and integration tests under
/// `tests/`. Falls back to the base command when no covering test is found.
fn rust_targeted_test_commands(
    root: &Path,
    file: &str,
    source: &str,
    names: &[String],
    base: &str,
) -> Vec<String> {
    if names.is_empty() {
        return vec![base.to_string()];
    }
    let mut commands: Vec<String> = Vec::new();
    let mut push = |command: String| {
        if !commands.contains(&command) {
            commands.push(command);
        }
    };
    let inline = rust_test_functions(source);
    for (test_name, body) in &inline {
        if names.iter().any(|name| mentions_identifier(body, name)) {
            push(format!("{base} {test_name}"));
        }
    }
    let source = source_path(file);
    let resolved_file = if source.is_absolute() || source.is_file() {
        source
    } else {
        root.join(file)
    };
    if let Ok(crate_dir) = nearest_manifest(&resolved_file) {
        let mut test_files = Vec::new();
        collect_rs_files(&crate_dir.join("tests"), &mut test_files);
        test_files.sort();
        for test_file in test_files {
            let Ok(text) = fs::read_to_string(&test_file) else {
                continue;
            };
            let tests = rust_test_functions(&text);
            for (test_name, body) in &tests {
                if !names.iter().any(|name| mentions_identifier(body, name)) {
                    continue;
                }
                if let Ok(command) = test_command_for(root, &test_file) {
                    push(format!("{command} {test_name}"));
                }
            }
        }
    }
    if commands.is_empty() {
        vec![base.to_string()]
    } else {
        commands
    }
}

fn test_command_for(root: &Path, file: &Path) -> Result<String, String> {
    if let Some(command) = rheo_code::code_reader::adapter_for(file)
        .and_then(|adapter| adapter.reader())
        .and_then(|reader| reader.test_command(root, file))
    {
        return Ok(command);
    }
    let base = test_command(root, file)?;
    let parent = file
        .parent()
        .and_then(|parent| parent.file_name())
        .and_then(|name| name.to_str());
    let scope = if parent == Some("tests") {
        file.file_stem()
            .and_then(|stem| stem.to_str())
            .map(|stem| format!("--test {stem}"))
    } else if file.components().any(|part| part.as_os_str() == "src") {
        let crate_dir = nearest_manifest(file).ok();
        let has_lib = crate_dir.as_ref().is_some_and(|dir| {
            dir.join("src/lib.rs").is_file() || dir.join("src/lib/mod.rs").is_file()
        });
        let is_bin = file.components().any(|part| part.as_os_str() == "bin")
            || file.file_name().is_some_and(|name| name == "main.rs")
            || !has_lib;
        if is_bin {
            Some("--bins".to_string())
        } else {
            Some("--lib".to_string())
        }
    } else {
        None
    };
    Ok(match scope {
        Some(scope) => format!("{base} {scope}"),
        None => base,
    })
}

fn nearest_manifest(file: &Path) -> Result<PathBuf, String> {
    let mut dir = file.parent().unwrap_or(Path::new("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return Ok(dir.to_path_buf());
        }
        dir = dir
            .parent()
            .ok_or_else(|| format!("no Cargo.toml above {}", file.display()))?;
    }
}

fn package_name(manifest: &str) -> Option<String> {
    manifest.lines().find_map(|line| {
        let line = line.trim();
        line.strip_prefix("name")
            .and_then(|rest| rest.trim_start().strip_prefix('='))
            .map(|value| value.trim().trim_matches('"').to_string())
            .filter(|name| !name.is_empty())
    })
}

fn worktree_spec(
    label: &str,
    worktree: &Path,
    real_root: &Path,
    command: &str,
    paths: Vec<String>,
    red: RedRequirement,
) -> OracleSpec {
    let command = command.replace(
        &real_root.display().to_string(),
        &worktree.display().to_string(),
    );
    OracleSpec::shell(label, "crate", command, paths, BaselinePolicy::Strict, red)
        .with_cwd(worktree.display().to_string())
        .with_env(
            "CARGO_TARGET_DIR",
            real_root.join("target").display().to_string(),
        )
}

fn combined_command(commands: &[String]) -> String {
    if commands.len() == 1 {
        return commands[0].clone();
    }
    commands
        .iter()
        .map(|command| format!("( {command} )"))
        .collect::<Vec<_>>()
        .join(" && ")
}

fn witness_output(witness: &Witness) -> String {
    let mut out = witness.stdout_tail.clone();
    if !witness.stderr_tail.is_empty() {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&witness.stderr_tail);
    }
    if out.is_empty() {
        out = witness.summary.clone();
    }
    out
}

fn has_shell_pipeline(command: &str) -> bool {
    let mut chars = command.chars().peekable();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    while let Some(ch) = chars.next() {
        if escaped {
            escaped = false;
            continue;
        }
        if !in_single && ch == '\\' {
            escaped = true;
            continue;
        }
        if !in_double && ch == '\'' {
            in_single = !in_single;
            continue;
        }
        if !in_single && ch == '"' {
            in_double = !in_double;
            continue;
        }
        if !in_single && !in_double && ch == '|' {
            if chars.peek() == Some(&'|') {
                let _ = chars.next();
            } else {
                return true;
            }
        }
    }
    false
}

#[allow(dead_code)]
fn run_suite(worktree: &Path, command: &str, real_root: &Path) -> Result<(bool, String), String> {
    // The command was built against the real root. Inside the worktree the
    // same relative layout exists, so an absolute `--manifest-path` must point
    // at the worktree, or the oracle compiles the wrong tree (and calls every
    // red-before green).
    let command = command.replace(
        &real_root.display().to_string(),
        &worktree.display().to_string(),
    );
    // A shell pipeline (`cargo test ... | rg ...`) masks a failing left-hand
    // exit status under plain `sh -c`. Run piped suites under `bash -o pipefail`
    // so a failing test never reports `outcome=passed`.
    let mut process = if has_shell_pipeline(&command) {
        let mut bash = Command::new("bash");
        bash.arg("-o").arg("pipefail").arg("-c").arg(&command);
        bash
    } else {
        let mut sh = Command::new("sh");
        sh.arg("-c").arg(&command);
        sh
    };
    process.current_dir(worktree);
    // The fixture's own target, always: inheriting the caller's shared target
    // let two tests compile over each other and fail under parallelism.
    process.env("CARGO_TARGET_DIR", real_root.join("target"));
    let output = process
        .output()
        .map_err(|error| format!("suite `{command}`: {error}"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok((output.status.success(), text))
}

/// A worktree has the tracked tree only. The lexicons, corpora, and local
/// papers are gitignored inputs the suite reads; link them from the real root
/// so a refusal is the change, not a missing lexicon.
fn link_local_inputs(root: &Path, worktree: &Path) {
    for name in [
        "training/lexicons",
        "corpora/text",
        "corpora/zim",
        "corpora/raw",
        "corpora/manifest.toml",
        "docs/papers",
    ] {
        let source = root.join(name);
        let target = worktree.join(name);
        if !source.exists() || target.exists() {
            continue;
        }
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = std::os::unix::fs::symlink(&source, &target);
    }
}

fn write_at(root: &Path, relative: &Path, content: &str) -> Result<(), String> {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("heal: {}: {error}", parent.display()))?;
    }
    fs::write(&path, content).map_err(|error| format!("heal: {}: {error}", path.display()))
}

/// A movement step runs under one outer workspace transaction. Content
/// writes scoped to a movement root keep their plan/undo/heal state there,
/// never in an enclosing git checkout outside the transaction.
fn movement_gate_locations(file: &str) -> Option<Result<(PathBuf, PathBuf), String>> {
    let root = std::env::var_os("RHEO_MOVEMENT_ROOT")?;
    let result = (|| {
        let root = PathBuf::from(root)
            .canonicalize()
            .map_err(|error| format!("movement root: {error}"))?;
        let relative = relative_path(&root, file)?;
        Ok((root, relative))
    })();
    Some(result)
}

fn existing_dir(path: &Path) -> PathBuf {
    let mut dir = if path.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        path.to_path_buf()
    };
    while !dir.exists() {
        match dir.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => dir = parent.to_path_buf(),
            _ => return PathBuf::from("."),
        }
    }
    dir
}

/// The working-tree state the gate is about to witness. A dirty tree is
/// admitted only when the caller names the working files to overlay into the
/// detached gate worktree; the receipt labels that snapshot non-clean.
#[derive(Clone, Debug, PartialEq, Eq)]
enum TreeState {
    Clean,
    DirtySnapshot(Vec<String>),
}

impl TreeState {
    fn label(&self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::DirtySnapshot(_) => "dirty-snapshot",
        }
    }

    fn files(&self) -> &[String] {
        match self {
            Self::Clean => &[],
            Self::DirtySnapshot(files) => files,
        }
    }

    fn to_json(&self) -> serde_json::Value {
        json!({
            "state": self.label(),
            "clean": matches!(self, Self::Clean),
            "snapshot_files": self.files(),
        })
    }
}

fn normalize_snapshot_files(root: &Path, snapshot_files: &[String]) -> Result<Vec<String>, String> {
    let mut files = Vec::new();
    for entry in snapshot_files {
        let trimmed = entry.trim();
        if trimmed.is_empty() {
            continue;
        }
        let path = Path::new(trimmed);
        if path.is_absolute()
            || path.components().any(|part| {
                matches!(
                    part,
                    Component::ParentDir | Component::RootDir | Component::Prefix(_)
                )
            })
        {
            return Err(format!(
                "snapshot file `{entry}` must be a path relative to {} without `..`",
                root.display()
            ));
        }
        let source = root.join(path);
        if source.is_dir() {
            return Err(format!(
                "snapshot file `{entry}` is a directory; list files, not directories"
            ));
        }
        let normalized = path.to_string_lossy().replace('\\', "/");
        if !files.contains(&normalized) {
            files.push(normalized);
        }
    }
    files.sort();
    Ok(files)
}

/// The explicit snapshot list plus the edited target itself when that target
/// differs from HEAD. Other dirty files are never pulled in silently.
fn effective_snapshot_files(
    root: &Path,
    relative: Option<&Path>,
    file_exists: bool,
    snapshot_files: &[String],
) -> Result<Vec<String>, String> {
    let mut files = normalize_snapshot_files(root, snapshot_files)?;
    if let Some(relative) = relative
        && file_exists
        && dirty(root)?
        && crate::worktree::path_dirty(root, relative)?
    {
        let normalized = relative.to_string_lossy().replace('\\', "/");
        if !files.contains(&normalized) {
            files.push(normalized);
            files.sort();
        }
    }
    Ok(files)
}

fn tree_preview(
    root: &Path,
    snapshot_files: &[String],
    file_exists: bool,
) -> Result<serde_json::Value, String> {
    if !dirty(root)? {
        return Ok(TreeState::Clean.to_json());
    }
    let files = normalize_snapshot_files(root, snapshot_files)?;
    let apply = files.is_empty() && file_exists;
    Ok(json!({
        "state": if files.is_empty() { "dirty" } else { "dirty-snapshot" },
        "clean": false,
        "snapshot_files": files,
        "apply": if apply {
            Some("the tree is dirty; pass snapshot_files (the working files to overlay) to write through the gate")
        } else {
            None
        },
    }))
}

fn dirty_snapshot_hint(root: &Path) -> String {
    let dirty_list = crate::worktree::dirty_paths(root).unwrap_or_default();
    if dirty_list.is_empty() {
        return String::new();
    }
    let sample = dirty_list
        .iter()
        .take(5)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let extra = dirty_list.len().saturating_sub(5);
    let summary = if extra > 0 {
        format!(" ({sample}, +{extra} more)")
    } else {
        format!(" ({sample})")
    };
    let overlay: Vec<&str> = dirty_list.iter().take(20).map(String::as_str).collect();
    let json_list = serde_json::to_string(&overlay).unwrap_or_default();
    format!("{summary}; try snapshot_files: {json_list}")
}

fn tree_state_for_write(
    root: &Path,
    relative: &Path,
    file: &str,
    file_exists: bool,
    snapshot_files: &[String],
) -> Result<TreeState, String> {
    if file_exists && !tracked_at_head(root, relative)? {
        return Err(format!(
            "heal: {file} is not tracked in HEAD; commit it first so the write gate has a clean before-image (for bootstrap scaffolding, use your native editor and run the suite)"
        ));
    }
    if !dirty(root)? {
        return Ok(TreeState::Clean);
    }
    let files = normalize_snapshot_files(root, snapshot_files)?;
    if files.is_empty() && file_exists {
        let shown = dirty_snapshot_hint(root);
        return Err(format!(
            "heal: the tree has uncommitted changes{shown}; commit first, pass `snapshot_files` listing the working files to overlay explicitly (labelled non-clean), or use your native editor for untracked scaffolding"
        ));
    }
    Ok(TreeState::DirtySnapshot(files))
}

pub(crate) fn overlay_snapshot(
    root: &Path,
    worktree: &Path,
    snapshot_files: &[String],
) -> Result<(), String> {
    for relative in snapshot_files {
        let source = root.join(relative);
        let target = worktree.join(relative);
        if source.is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("snapshot {}: {error}", target.display()))?;
            }
            fs::copy(&source, &target).map_err(|error| {
                format!(
                    "snapshot {} -> {}: {error}",
                    source.display(),
                    target.display()
                )
            })?;
        } else if !source.exists() && target.exists() {
            let _ = fs::remove_file(&target);
        }
    }
    Ok(())
}

fn gate_worktree(root: &Path, key: &str, snapshot_files: &[String]) -> Result<Worktree, String> {
    let worktree = Worktree::new(root, "HEAD", "proposal", key)?;
    link_local_inputs(root, worktree.dir());
    overlay_snapshot(root, worktree.dir(), snapshot_files)?;
    Ok(worktree)
}

/// The exact oracle view shown to a caller before and after a refusal: the
/// command as executed in the gate worktree, and the cwd/staging that make the
/// run reproducible by hand.
fn oracle_view(
    command: &str,
    source: &str,
    root: &Path,
    worktree: Option<&Path>,
    staging: &str,
) -> serde_json::Value {
    let resolved = worktree
        .map(|worktree| {
            command.replace(&root.display().to_string(), &worktree.display().to_string())
        })
        .unwrap_or_else(|| command.to_string());
    json!({
        "command": resolved,
        "command_template": command,
        "source": source,
        "root": root.display().to_string(),
        "cwd": worktree
            .map(|worktree| worktree.display().to_string())
            .unwrap_or_else(|| root.display().to_string()),
        "staging": staging,
        "env": {
            "CARGO_TARGET_DIR": root.join("target").display().to_string(),
        },
    })
}

/// The path relative to the repository root, for an existing or a new file.
fn relative_path(root: &Path, file: &str) -> Result<PathBuf, String> {
    let source = source_path(file);
    let absolute = if source.is_absolute() {
        source
    } else {
        std::env::current_dir()
            .map_err(|error| format!("heal: cwd: {error}"))?
            .join(source)
    };
    let absolute = crate::operations::lexical_normalize(&absolute);
    let root = crate::operations::lexical_normalize(root);
    absolute
        .strip_prefix(&root)
        .map(Path::to_path_buf)
        .map_err(|_| {
            let error = format!(
                "heal: {file} resolves outside workspace root {}",
                root.display()
            );
            match crate::worktree::enclosing_git_root(&absolute) {
                Some(target) if target != root => format!(
                    "{error}; target repo root is {} — pass --root or root: \"{}\"",
                    target.display(),
                    target.display()
                ),
                _ => format!("{error}; pass --root or root for a file in another workspace"),
            }
        })
}

pub(crate) fn digest(text: &str) -> u64 {
    rheo_read::index::document_hash(text)
}

/// `heal --diff PATCH --goal CLAIM [--write]`: the multi-file write.
///
/// The read-only receipt is the gate. On a clean patch, the write applies it
/// in a detached staging worktree, runs the changed crate's suite, keeps the tests and
/// reverts the production for the red-before, and copies the files back only
/// on green with a backup and a `diff/v1` receipt.
pub(crate) fn heal_diff(request: DiffWrite<'_>) -> Result<ExitCode, String> {
    let DiffWrite {
        patch: patch_arg,
        root: root_arg,
        scopes,
        base,
        strict,
        goal,
        intent,
        write,
        as_json,
        suite,
        suite_timeout_ms,
        snapshot_files,
        check,
        red_required,
    } = request;
    let suite = OraclePolicy::new(suite, suite_timeout_ms);
    let root = root_arg
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let root = git_toplevel(&root)?;
    let snapshot = normalize_snapshot_files(&root, snapshot_files)?;
    let effective_base = base.or_else(|| (!snapshot.is_empty()).then_some("HEAD"));
    // A check runs the same gate on the patch without copying it back; it does
    // not require a clean tree, because the patch is the caller's working diff
    // and the gate applies it in its own worktree.
    if !write && !check {
        let code = crate::diff_receipt::diff_receipt_with_snapshot(
            patch_arg,
            root_arg,
            scopes,
            effective_base,
            strict,
            false,
            as_json,
            &snapshot,
        )?;
        if !as_json {
            println!("intent: {}", intent_label(intent));
            println!("heal: preview (not applied)");
        }
        return Ok(ExitCode::from(code));
    }
    // The receipt is the gate; a finding or a refusal stops the write.
    let gate = crate::diff_receipt::diff_receipt_with_snapshot(
        patch_arg,
        root_arg,
        scopes,
        effective_base,
        strict,
        true,
        false,
        &snapshot,
    )?;
    if gate != 0 {
        let code = crate::diff_receipt::diff_receipt_with_snapshot(
            patch_arg,
            root_arg,
            scopes,
            effective_base,
            strict,
            false,
            as_json,
            &snapshot,
        )?;
        return Ok(ExitCode::from(code));
    }
    let patch_text = read_patch(patch_arg)?;
    let test_source = suite.test_source();
    let patch = crate::diff::parse(&patch_text)?;
    let files = patch.paths();
    if files.is_empty() {
        return diff_refused(patch_arg, "the patch names no file", None, 1, as_json);
    }
    let tree_dirty = dirty(&root)?;
    let creates_only = files.iter().all(|path| !root.join(path).exists());
    if !check && base.is_none() && snapshot.is_empty() && tree_dirty && !creates_only {
        let shown = dirty_snapshot_hint(&root);
        return Err(format!(
            "heal: the tree has uncommitted changes{shown}; commit first, pass --base REV, or pass snapshot_files listing the working files to overlay explicitly (labelled non-clean)"
        ));
    }
    let rev = git_rev(&root, base.unwrap_or("HEAD"))?;
    let code_files: Vec<String> = files
        .iter()
        .filter(|path| {
            rheo_code::code_reader::adapter_for(Path::new(path))
                .is_some_and(|adapter| adapter.diff_gate)
                && !unchecked_path(path)
        })
        .cloned()
        .collect();
    // A real diff touches manifests, benches, and data. Those files are not
    // gated by the contract/suite law; they are named `unchecked` with a
    // digest, and the verdict is `partial`. Never silent, never refused.
    let unchecked: Vec<String> = files
        .iter()
        .filter(|path| unchecked_path(path))
        .cloned()
        .collect();
    // The write gate lands only files it judged; a mixed diff can be checked
    // (partial) but not written as one.
    if !check && !unchecked.is_empty() {
        return diff_refused(
            patch_arg,
            &format!(
                "the diff has unchecked files ({}); run --check for a partial verdict, or land the code-only part",
                unchecked.join(", ")
            ),
            None,
            1,
            as_json,
        );
    }
    let worktree = Worktree::new(&root, &rev, "diff-write", &patch_text)?;
    link_local_inputs(&root, worktree.dir());
    overlay_snapshot(&root, worktree.dir(), &snapshot)?;
    let tree = if snapshot.is_empty() {
        if tree_dirty {
            TreeState::DirtySnapshot(Vec::new())
        } else {
            TreeState::Clean
        }
    } else {
        TreeState::DirtySnapshot(snapshot.clone())
    };
    let mut before: BTreeMap<String, Option<String>> = BTreeMap::new();
    for path in &files {
        before.insert(
            path.clone(),
            fs::read_to_string(worktree.dir().join(path)).ok(),
        );
    }
    crate::diff_receipt::apply(worktree.dir(), &patch_text)?;
    let mut after: BTreeMap<String, Option<String>> = BTreeMap::new();
    for path in &files {
        after.insert(
            path.clone(),
            fs::read_to_string(worktree.dir().join(path)).ok(),
        );
    }
    let changes: Vec<(String, Option<&str>, Option<&str>)> = files
        .iter()
        .map(|path| {
            (
                path.clone(),
                before.get(path).and_then(Option::as_deref),
                after.get(path).and_then(Option::as_deref),
            )
        })
        .collect();
    let diff_summary = rheo_host::write_report::diff_summary_changes(&changes);
    for path in &files {
        if is_shell_path(path)
            && let Some(Some(source)) = after.get(path)
            && let Err(reason) = shell_syntax_check(source)
        {
            return diff_refused(
                patch_arg,
                &format!("{path}: bash syntax: {reason}"),
                None,
                1,
                as_json,
            );
        }
    }
    // The changed production functions, excluding test files.
    let mut changed: Vec<(String, String)> = Vec::new();
    for path in &code_files {
        if is_test_path(path) {
            continue;
        }
        let Some(language) = rheo_code::code_reader::adapter_for(Path::new(path))
            .and_then(|adapter| adapter.language)
        else {
            continue;
        };
        if let (Some(b), Some(a)) = (
            before.get(path).and_then(|value| value.as_ref()),
            after.get(path).and_then(|value| value.as_ref()),
        ) {
            for name in changed_functions_language(language, b, a) {
                changed.push((path.clone(), name));
            }
        }
    }
    // A production change outside every recognized function (const, pub use,
    // script config list, doc comment) is a plain content witness: syntax +
    // gate checks + a green suite, never a fake red. Test-only/prose changes
    // stay coverage.
    let mut production_changed = false;
    let production_unchanged = files.iter().all(|path| {
        if is_test_path(path) || path.ends_with(".md") || path.ends_with(".txt") {
            return true;
        }
        if unchecked_path(path) {
            return true;
        }
        if content_witness_path(path) {
            let unchanged = before.get(path).and_then(|value| value.as_ref())
                == after.get(path).and_then(|value| value.as_ref());
            if !unchanged {
                production_changed = true;
            }
            return unchanged;
        }
        let Some(language) = rheo_code::code_reader::adapter_for(Path::new(path))
            .and_then(|adapter| adapter.language)
        else {
            return true;
        };
        match (
            before.get(path).and_then(|value| value.as_ref()),
            after.get(path).and_then(|value| value.as_ref()),
        ) {
            (Some(b), Some(a)) => {
                let unchanged = rheo_code::code_reader::production_source(language, b)
                    == rheo_code::code_reader::production_source(language, a);
                if !unchanged {
                    production_changed = true;
                }
                unchanged
            }
            (None, None) => true,
            _ => {
                production_changed = true;
                false
            }
        }
    });
    let content_only = changed.is_empty() && production_changed;
    // The subject is every changed function's own doc; `--goal` narrows to the
    // one it names. A doc that arrives with the body is self-attested. A
    // test-only/prose diff keeps the old "no production function" refusal.
    if changed.is_empty() && goal.is_some() && !content_only {
        return diff_refused(
            patch_arg,
            "the diff changes no production function; omit --goal for a coverage write",
            None,
            1,
            as_json,
        );
    }
    let mut changed_units: Vec<crate::edit_gate::ChangedUnit> = Vec::new();
    for path in &code_files {
        if is_test_path(path) {
            continue;
        }
        let Some(language) = rheo_code::code_reader::adapter_for(Path::new(path))
            .and_then(|adapter| adapter.language)
        else {
            continue;
        };
        if let (Some(b), Some(a)) = (
            before.get(path).and_then(|value| value.as_ref()),
            after.get(path).and_then(|value| value.as_ref()),
        ) {
            changed_units.extend(crate::edit_gate::function_units(language, path, b, a));
        }
    }
    for path in &files {
        if path.ends_with(".md") || path.ends_with(".txt") {
            let b = before
                .get(path)
                .and_then(|value| value.as_ref())
                .map(String::as_str)
                .unwrap_or("");
            let a = after
                .get(path)
                .and_then(|value| value.as_ref())
                .map(String::as_str)
                .unwrap_or("");
            changed_units.extend(crate::edit_gate::prose_units(path, b, a, &[], &[]));
        }
    }
    let changed_units_json: Vec<serde_json::Value> = changed_units
        .iter()
        .map(crate::edit_gate::ChangedUnit::to_json)
        .collect();
    let names: Vec<String> = changed.iter().map(|(_, name)| name.clone()).collect();
    let named = goal.and_then(|goal| choose_function(&names, Some(goal)));
    if !changed.is_empty() && goal.is_some() && named.is_none() {
        let detail = format!(
            "the goal names no changed function ({}); name it in the goal, or omit --goal to check each function's doc",
            names.join(", ")
        );
        return diff_refused(patch_arg, &detail, None, 1, as_json);
    }
    let mut checks: Vec<(String, String, crate::receipt::GoalCheck, bool)> = Vec::new();
    for (file, name) in &changed {
        let source = after
            .get(file)
            .and_then(|value| value.as_ref())
            .map(String::as_str)
            .unwrap_or("");
        let base_source = before
            .get(file)
            .and_then(|value| value.as_ref())
            .map(String::as_str)
            .unwrap_or("");
        let claim = match (named.as_deref(), goal) {
            (Some(target), Some(goal)) if target == name => goal.to_string(),
            _ => match crate::receipt::doc_claim(source, name) {
                Some((doc, _)) => as_goal(&doc),
                None => continue,
            },
        };
        let check = crate::receipt::goal_check(file, source, name, &claim);
        let explicit_goal = goal.is_some() && named.as_deref() == Some(name.as_str());
        if !explicit_goal
            && check.status() == "refused"
            && check.reason() == Some("goal text did not parse as a claim or mechanism")
        {
            continue;
        }
        if check.status() == "contradicted" {
            return diff_refused(patch_arg, check.summary().as_str(), None, 2, as_json);
        }
        let predates = match (
            crate::receipt::doc_claim(base_source, name),
            crate::receipt::doc_claim(source, name),
        ) {
            (Some((base, _)), Some((after, _))) => base == after,
            _ => false,
        };
        checks.push((file.clone(), name.clone(), check, predates));
    }
    let tier_of = |file: &str, name: &str| -> &'static str {
        if named.as_deref() == Some(name) {
            "goal"
        } else if let Some((_, _, check, predates)) = checks
            .iter()
            .find(|(checked_file, checked, _, _)| checked_file == file && checked == name)
        {
            check.tier(*predates)
        } else {
            "unchecked"
        }
    };
    let checks_json: Vec<serde_json::Value> = checks
        .iter()
        .map(|(file, name, check, predates)| {
            json!({
                "file": file,
                "name": name,
                "tier": check.tier(*predates),
                "status": check.status(),
                "summary": check.summary_tier(*predates),
            })
        })
        .collect();
    // Every changed crate's suite runs; the copy is already multi-file.
    // A changed integration test is the witness; run its test target, not
    // every test in the crate. A timing test in another module is not the
    // changed function's oracle.
    let test_files: Vec<&String> = code_files
        .iter()
        .filter(|path| is_test_path(path))
        .collect();
    let scoped: Vec<&String> = if test_files.is_empty() {
        code_files.iter().collect()
    } else {
        test_files
    };
    let tests = match &suite.command {
        // A feature-gated crate needs `cargo test --features …`; the derived
        // command runs the default set and cannot see the change.
        Some(command) => vec![command.clone()],
        None => {
            let mut commands: Vec<String> = Vec::new();
            for path in scoped {
                let command = test_command_for(&root, &root.join(path))?;
                let language = rheo_code::code_reader::adapter_for(&root.join(path))
                    .and_then(|adapter| adapter.language);
                let before_source = before
                    .get(path)
                    .and_then(|value| value.as_ref().map(String::as_str))
                    .unwrap_or("");
                let after_source = after
                    .get(path)
                    .and_then(|value| value.as_ref().map(String::as_str))
                    .unwrap_or("");
                let tests = language
                    .map(|language| {
                        rheo_code::code_reader::changed_tests(language, before_source, after_source)
                    })
                    .unwrap_or_default();
                let changed_names: Vec<String> = changed
                    .iter()
                    .filter(|(changed_file, _)| changed_file == path)
                    .map(|(_, name)| name.clone())
                    .collect();
                let narrowed: Vec<String> = if !tests.is_empty() {
                    tests
                        .iter()
                        .map(|name| format!("{command} {name}"))
                        .collect()
                } else if language == Some(rheo_code::code_reader::Language::Rust)
                    && !changed_names.is_empty()
                {
                    rust_targeted_test_commands(&root, path, after_source, &changed_names, &command)
                } else {
                    vec![command]
                };
                for narrowed_command in narrowed {
                    if !commands.contains(&narrowed_command) {
                        commands.push(narrowed_command);
                    }
                }
            }
            commands
        }
    };
    let test = tests.first().cloned();
    let coverage = production_unchanged && changed.is_empty() && goal.is_none();
    let shell_only = files.iter().all(|path| is_shell_path(path));
    let mut red_kind = if tests.is_empty() && !unchecked.is_empty() {
        "none (no suite; unchecked only)"
    } else if content_only {
        "none (content witness)"
    } else if tests.is_empty() && shell_only {
        "none (syntax)"
    } else if tests.is_empty() {
        "none (prose)"
    } else if coverage {
        "none (coverage)"
    } else {
        "assert"
    };
    let mut red_output = String::new();
    let mut worktree_witness: Option<Witness> = None;
    let mut suite_cancelled = false;
    if !tests.is_empty() {
        let command = combined_command(&tests);
        let paths: Vec<String> = files.clone();
        if coverage || content_only {
            let spec = suite.apply_timeout(worktree_spec(
                if content_only {
                    "diff-content"
                } else {
                    "diff-coverage"
                },
                worktree.dir(),
                &root,
                &command,
                paths,
                RedRequirement::NotRequired,
            ));
            let verdict =
                run_oracle_verdict(worktree.dir(), spec, suite.cancels_on_timeout(), || Ok(()))?;
            let verdict = accept_weak_oracle(verdict, red_required);
            suite_cancelled = verdict.cancelled();
            if let OracleVerdict::Failed { witness } = &verdict {
                let detail = witness_detail(&root, &snapshot, witness);
                return diff_refused(
                    patch_arg,
                    &format!("the suite failed on the patch ({})", tests[0]),
                    Some(&detail),
                    1,
                    as_json,
                );
            }
            if suite_cancelled {
                red_kind = "none (suite cancelled)";
            }
            worktree_witness = verdict.into_witness();
        } else {
            let red = match diff_red(&before, &after, &files) {
                Ok(red) => red,
                Err(reason) => return diff_refused(patch_arg, &reason, None, 1, as_json),
            };
            for (path, content) in &red {
                match content {
                    Some(content) => write_at(worktree.dir(), Path::new(path), content)?,
                    None => {
                        let _ = fs::remove_file(worktree.dir().join(path));
                    }
                }
            }
            let spec = suite.apply_timeout(worktree_spec(
                "diff-write",
                worktree.dir(),
                &root,
                &command,
                paths,
                RedRequirement::MustFail,
            ));
            let verdict =
                run_oracle_verdict(worktree.dir(), spec, suite.cancels_on_timeout(), || {
                    for path in &files {
                        match after.get(path).cloned().flatten() {
                            Some(content) => write_at(worktree.dir(), Path::new(path), &content)?,
                            None => {
                                let _ = fs::remove_file(worktree.dir().join(path));
                            }
                        }
                    }
                    Ok(())
                })?;
            let verdict = accept_weak_oracle(verdict, red_required);
            suite_cancelled = verdict.cancelled();
            if suite_cancelled {
                red_kind = "none (suite cancelled)";
            } else {
                match &verdict {
                    OracleVerdict::WeakOracle { witness } => {
                        return diff_refused(
                            patch_arg,
                            "the test passes on the reverted production (UnknownWeakOracle)",
                            Some(&witness_output(witness)),
                            1,
                            as_json,
                        );
                    }
                    OracleVerdict::Failed { witness } => {
                        let detail = witness_detail(&root, &snapshot, witness);
                        return diff_refused(
                            patch_arg,
                            &format!("the suite failed on the patch ({})", tests[0]),
                            Some(&detail),
                            1,
                            as_json,
                        );
                    }
                    OracleVerdict::Passed { witness, red } => {
                        red_output = witness.red_stderr_tail.clone();
                        red_kind = red;
                    }
                    OracleVerdict::Cancelled { .. } => {}
                }
            }
            worktree_witness = verdict.into_witness();
        }
    }
    let suite_warning = suite.warning(suite_cancelled);
    let existed = !changed.is_empty()
        && changed.iter().all(|(file, name)| {
            let Some(language) = rheo_code::code_reader::adapter_for(Path::new(file))
                .and_then(|adapter| adapter.language)
            else {
                return false;
            };
            before
                .get(file)
                .and_then(|value| value.as_ref())
                .and_then(|before| rheo_code::code_reader::function_source(language, before, name))
                .is_some()
        });
    if !suite_cancelled && red_kind == "compile" && existed {
        let detail = (!red_output.trim().is_empty()).then_some(red_output.as_str());
        return diff_refused(
            patch_arg,
            "the test did not compile against the reverted production; an existing function needs an assert-red (a compile-red is a new surface)",
            detail,
            1,
            as_json,
        );
    }
    let unchecked_json: Vec<serde_json::Value> = unchecked
        .iter()
        .map(|path| {
            let digest = after
                .get(path)
                .and_then(|value| value.as_ref())
                .map(|text| format!("{:016x}", digest(text)))
                .unwrap_or_default();
            json!({"path": path, "digest": digest})
        })
        .collect();
    if check {
        let status = if suite_cancelled {
            "cancelled"
        } else if !unchecked.is_empty() {
            "partial"
        } else if content_only {
            "content"
        } else if red_kind == "assert" || red_kind == "compile" {
            "witnessed"
        } else {
            "coverage"
        };
        if as_json {
            crate::json_out::print(
                json!({
                    "status": status,
                    "intent": intent_label(intent),
                    "red": red_kind,
                    "test": test,
                    "tests": tests,
                    "functions": changed
                        .iter()
                        .map(|(file, name)| format!("{file}:{name}"))
                        .collect::<Vec<_>>(),
                    "changed_units": changed_units_json,
                    "checks": checks_json,
                    "test_source": test_source,
                    "diff_summary": diff_summary,
                    "partial": !unchecked.is_empty(),
                    "unchecked": unchecked_json,
                    "suite_cancelled": suite_cancelled,
                    "warning": suite_warning.as_deref(),
                    "content_witness": content_only,
                    "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
                }),
                &root,
            )?;
        } else {
            println!("intent: {}", intent_label(intent));
            println!("status: {status} (red-before: {red_kind})");
            if let Some(warning) = &suite_warning {
                println!("{warning}");
            }
            if let Some(test) = &test {
                println!("test: {test}");
            }
            for (file, name) in &changed {
                println!("function: {file}:{name}");
            }
            for path in &unchecked {
                println!(
                    "unchecked: {path} (digest {})",
                    after
                        .get(path)
                        .and_then(|value| value.as_ref())
                        .map(|text| format!("{:016x}", digest(text)))
                        .unwrap_or_default()
                );
            }
        }
        return Ok(ExitCode::SUCCESS);
    }
    let digest = format!("{:016x}", digest(&patch_text));
    crate::receipt::ensure_ignore(&root);
    let backup_root = root.join(".rheo").join("proposal").join(&digest);
    let applied = copy_back(&root, &backup_root, &files, &before, &after)?;
    let functions: Vec<String> = changed
        .iter()
        .map(|(file, name)| format!("{file}:{name} ({})", tier_of(file, name)))
        .collect();
    let receipt = crate::edit_gate::finish_write_receipt(
        &root,
        &applied,
        &backup_root,
        crate::edit_gate::object(json!({
            "semantics": "diff/v1",
            "patch": patch_arg,
            "patch_digest": digest,
            "base": rev,
            "files": files,
            "functions": functions,
            "changed_units": changed_units_json,
            "checks": checks_json,
            "goal": goal,
            "intent": intent_label(intent),
            "test": test,
            "test_source": test_source,
            "tree": tree.to_json(),
            "diff_summary": diff_summary,
            "tests": tests,
            "red": red_kind,
            "coverage": coverage,
            "content_witness": content_only,
            "partial": !unchecked.is_empty(),
            "unchecked": unchecked_json,
            "production_unchanged": production_unchanged,
            "red_stderr": red_output,
            "suite_cancelled": suite_cancelled,
            "warning": suite_warning.as_deref(),
            "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
        })),
    )?;
    if as_json {
        crate::json_out::print(
            json!({
                "status": "written",
                "patch": patch_arg,
                "base": rev,
                "files": files,
                "functions": functions,
                "changed_units": changed_units_json,
                "checks": checks_json,
                "goal": goal,
                "intent": intent_label(intent),
                "test": test,
                "test_source": test_source,
                "tree": tree.to_json(),
                "diff_summary": diff_summary,
                "tests": tests,
                "red": red_kind,
                "coverage": coverage,
                "content_witness": content_only,
                "partial": !unchecked.is_empty(),
                "unchecked": unchecked_json,
                "production_unchanged": production_unchanged,
                "suite_cancelled": suite_cancelled,
                "warning": suite_warning.as_deref(),
                "backup": backup_root.display().to_string(),
                "plan_receipt": applied.receipt.display().to_string(),
                "receipt": receipt,
                "worktree_witness": worktree_witness.as_ref().map(Witness::to_json),
            }),
            &root,
        )?;
    } else {
        println!("patch: {patch_arg}");
        println!("base: {rev}");
        println!("intent: {}", intent_label(intent));
        println!("files: {}", files.len());
        if !functions.is_empty() {
            println!("functions: {}", functions.join(", "));
        }
        if let Some(name) = &named
            && let Some((file, _, check, predates)) =
                checks.iter().find(|(_, checked, _, _)| checked == name)
        {
            println!("goal: {file}:{name} {}", check.summary_tier(*predates));
        }
        for (file, name, check, predates) in &checks {
            if named.as_deref() != Some(name.as_str()) {
                println!("docs: {file}:{name} {}", check.summary_tier(*predates));
            }
        }
        if !tests.is_empty() {
            println!("test: {}", tests.join(", "));
        }
        println!("red: {red_kind}");
        if let Some(warning) = &suite_warning {
            println!("{warning}");
            println!("status: written (suite cancelled; write was made to file)");
        }
        println!(
            "written: {} file{}",
            files.len(),
            if files.len() == 1 { "" } else { "s" }
        );
        println!("backup: {}", backup_root.display());
        println!(
            "restore: {}",
            rheo_host::write_report::diff_restore_command(&backup_root, &root)
        );
        println!("plan receipt: {}", applied.receipt.display());
        println!("receipt: {receipt}");
        print_uniform_report(&json!({"receipt": receipt}));
    }
    Ok(ExitCode::SUCCESS)
}

fn read_patch(patch_arg: &str) -> Result<String, String> {
    if patch_arg == "-" {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
            .map_err(|error| format!("heal: stdin: {error}"))?;
        Ok(text)
    } else {
        fs::read_to_string(patch_arg).map_err(|error| format!("heal: {patch_arg}: {error}"))
    }
}

fn is_test_path(path: &str) -> bool {
    rheo_code::code_reader::is_test_path(Path::new(path))
}

fn witness_detail(root: &Path, snapshot_files: &[String], witness: &Witness) -> String {
    let mut detail = witness_output(witness);
    if let Some(hint) = untracked_gate_hint(root, snapshot_files) {
        detail.push('\n');
        detail.push_str(&hint);
    }
    if let Some(hint) = dirty_tracked_gate_hint(root, snapshot_files) {
        detail.push('\n');
        detail.push_str(&hint);
    }
    detail
}

fn dirty_tracked_gate_hint(root: &Path, snapshot_files: &[String]) -> Option<String> {
    let dirty = crate::worktree::dirty_paths(root).ok()?;
    let files: Vec<String> = dirty
        .into_iter()
        .filter(|path| !snapshot_files.iter().any(|known| known == path))
        .collect();
    if files.is_empty() {
        return None;
    }
    let shown: Vec<String> = files.iter().take(5).cloned().collect();
    let overlay: Vec<String> = shown.iter().map(|path| format!("\"{path}\"")).collect();
    let extra = files.len().saturating_sub(5);
    Some(format!(
        "note: dirty tracked files were not overlaid into the gate worktree: {}{}; pass `snapshot_files:[{}]` if this change depends on them",
        shown.join(", "),
        if extra > 0 {
            format!(" (+{extra} more)")
        } else {
            String::new()
        },
        overlay.join(", ")
    ))
}

fn untracked_gate_hint(root: &Path, snapshot_files: &[String]) -> Option<String> {
    let output =
        crate::worktree::git(root, &["ls-files", "--others", "--exclude-standard"]).ok()?;
    if !output.status.success() {
        return None;
    }
    let files: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|path| !path.is_empty() && !snapshot_files.iter().any(|known| known == path))
        .map(str::to_string)
        .collect();
    if files.is_empty() {
        return None;
    }
    let shown = files.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    let extra = files.len().saturating_sub(5);
    Some(format!(
        "note: untracked working files are absent from the gate worktree: {shown}{}; pass `snapshot_files` to overlay them or commit first",
        if extra > 0 {
            format!(" (+{extra} more)")
        } else {
            String::new()
        }
    ))
}

fn diff_refused(
    patch: &str,
    reason: &str,
    detail: Option<&str>,
    code: u8,
    as_json: bool,
) -> Result<ExitCode, String> {
    let next = next_step(reason);
    if as_json {
        crate::json_out::print(
            json!({
                "status": "refused",
                "patch": patch,
                "reason": reason,
                "detail": detail,
                "next": next,
            }),
            Path::new(patch),
        )?;
    } else {
        println!("patch: {patch}");
        println!("status: refused");
        println!("reason: {reason}");
        if let Some(detail) = detail {
            println!("{detail}");
        }
        if let Some(next) = next {
            println!("next: {next}");
        }
    }
    Ok(ExitCode::from(code))
}

/// The red map: the tests keep the after, the production takes the before. A
/// same-file test is split at the first `#[cfg(test)]`; a test module that is
/// not at the end is a named refusal.
fn strip_rust_use_items(source: &str) -> String {
    let mut out = Vec::new();
    let mut brace_depth = 0usize;
    let mut in_use = false;
    let mut use_braces = 0usize;
    for line in source.lines() {
        let trimmed = line.trim();
        if in_use {
            for ch in trimmed.chars() {
                match ch {
                    '{' => use_braces += 1,
                    '}' => use_braces = use_braces.saturating_sub(1),
                    _ => {}
                }
            }
            if use_braces == 0 && trimmed.ends_with(';') {
                in_use = false;
            }
            continue;
        }
        let is_use = brace_depth == 0
            && (trimmed.starts_with("use ")
                || trimmed.starts_with("pub use ")
                || trimmed.starts_with("pub(crate) use ")
                || trimmed.starts_with("pub(super) use "));
        if is_use {
            use_braces = 0;
            for ch in trimmed.chars() {
                match ch {
                    '{' => use_braces += 1,
                    '}' => use_braces = use_braces.saturating_sub(1),
                    _ => {}
                }
            }
            if use_braces > 0 || !trimmed.ends_with(';') {
                in_use = true;
            }
            continue;
        }
        if !trimmed.is_empty() {
            out.push(trimmed);
        }
        for ch in trimmed.chars() {
            match ch {
                '{' => brace_depth += 1,
                '}' => brace_depth = brace_depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    out.join("\n")
}

fn only_rust_use_imports_changed(before: &str, after: &str) -> bool {
    let b_prod = rheo_reason::adapter::without_tests(before);
    let a_prod = rheo_reason::adapter::without_tests(after);
    strip_rust_use_items(&b_prod) == strip_rust_use_items(&a_prod)
}

fn diff_red(
    before: &BTreeMap<String, Option<String>>,
    after: &BTreeMap<String, Option<String>>,
    files: &[String],
) -> Result<BTreeMap<String, Option<String>>, String> {
    let mut red = BTreeMap::new();
    for path in files {
        let b = before.get(path).and_then(|value| value.as_ref());
        let a = after.get(path).and_then(|value| value.as_ref());
        if unchecked_path(path) || content_witness_path(path) {
            red.insert(path.clone(), a.cloned());
            continue;
        }
        if is_test_path(path) || path.ends_with(".md") || path.ends_with(".txt") {
            red.insert(path.clone(), a.cloned());
        } else if let Some(language) = rheo_code::code_reader::adapter_for(Path::new(path))
            .and_then(|adapter| adapter.language)
        {
            match (b, a) {
                (Some(b), Some(a)) => {
                    let b_prod = rheo_code::code_reader::production_source(language, b);
                    let a_prod = rheo_code::code_reader::production_source(language, a);
                    if b_prod == a_prod
                        || (language == rheo_code::code_reader::Language::Rust
                            && only_rust_use_imports_changed(b, a))
                    {
                        red.insert(path.clone(), Some(a.to_string()));
                    } else if let Some(content) = revert_production_language(language, b, a) {
                        red.insert(path.clone(), Some(content));
                    } else {
                        let first_lines: Vec<String> = b
                            .lines()
                            .zip(a.lines())
                            .enumerate()
                            .filter(|(_, (bl, al))| bl != al)
                            .take(5)
                            .map(|(i, _)| (i + 1).to_string())
                            .collect();
                        let line_hint = if first_lines.is_empty() {
                            if b.lines().count() != a.lines().count() {
                                format!(
                                    " (around line {})",
                                    b.lines().count().min(a.lines().count()) + 1
                                )
                            } else {
                                String::new()
                            }
                        } else {
                            format!(" (changed line(s) {})", first_lines.join(", "))
                        };
                        return Err(format!(
                            "{path}: the production change is not inside a function{line_hint}; split top-level/const/struct edits from function edits, or pass `suite` with `edits`"
                        ));
                    }
                }
                (None, Some(_)) => {
                    red.insert(path.clone(), None);
                }
                (Some(b), None) => {
                    red.insert(path.clone(), Some(b.to_string()));
                }
                (None, None) => {}
            }
        } else {
            // Unchecked: keep the after file so the suite sees the manifest
            // or data it needs; the receipt says it was not judged.
            red.insert(path.clone(), a.cloned());
        }
    }
    Ok(red)
}

/// Copy the after files back, hash-pinned to the before. A failed write
/// restores the files already written.
fn copy_back(
    root: &Path,
    backup_root: &Path,
    files: &[String],
    before: &BTreeMap<String, Option<String>>,
    after: &BTreeMap<String, Option<String>>,
) -> Result<crate::plan::PlanApplied, String> {
    let mut rows = Vec::new();
    for path in files {
        let previous = before.get(path).cloned().flatten();
        let next = after.get(path).cloned().flatten();
        let real = root.join(path);
        let current = fs::read_to_string(&real).ok();
        if current != previous {
            return Err(format!("{path} changed after the plan; retry"));
        }
        if let Some(previous) = &previous {
            let backup = backup_root.join(path);
            if let Some(parent) = backup.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("heal backup {}: {error}", parent.display()))?;
            }
            fs::write(&backup, previous)
                .map_err(|error| format!("heal backup {}: {error}", backup.display()))?;
        }
        let kind = match (&previous, &next) {
            (_, None) => rheo_code::proposal::Kind::Delete,
            (None, Some(_)) => rheo_code::proposal::Kind::Generate,
            _ => rheo_code::proposal::Kind::Update,
        };
        rows.push(
            rheo_code::proposal::Change::new(
                kind,
                rheo_code::proposal::Citation::new(
                    PathBuf::from(path),
                    1,
                    "heal --diff patch".to_string(),
                ),
                rheo_code::proposal::Citation::new(
                    PathBuf::from(path),
                    1,
                    "applied patch file".to_string(),
                ),
                format!("heal --diff: {path}"),
                rheo_code::proposal::ProposalBasis::Observed,
                Default::default(),
                rheo_code::proposal::Oracle::Command(
                    "worktree covering suite + red-before".to_string(),
                ),
            )
            .with_files(vec![rheo_code::proposal::FileChange {
                path: PathBuf::from(path),
                before: previous,
                after: next,
            }]),
        );
    }
    let plan = crate::plan::ChangePlan::new(rows);
    let expected_hash = plan.plan_hash.clone();
    let mut expected = std::collections::BTreeMap::new();
    for path in files {
        let digest = match after.get(path).cloned().flatten() {
            Some(content) => rheo_host::session::content_digest(content.as_bytes()),
            None => "-".to_string(),
        };
        expected.insert(path.clone(), digest);
    }
    let spec = rheo_host::witness::OracleSpec::postconditions(expected);
    crate::plan::apply_with_witness(
        &plan,
        root,
        None,
        Some(&expected_hash),
        &std::collections::BTreeSet::new(),
        &spec,
        Some(&[]),
    )
    .map_err(|refusal| format!("{}: {}", refusal.code, refusal.detail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_kind_is_the_one_extension_table() {
        assert_eq!(EditKind::classify("a.rs").unwrap(), EditKind::Rust);
        assert_eq!(
            EditKind::classify("a.py").unwrap(),
            EditKind::Script(rheo_code::code_reader::Language::Python)
        );
        assert_eq!(
            EditKind::classify("a.ts").unwrap(),
            EditKind::Script(rheo_code::code_reader::Language::TypeScript)
        );
        assert_eq!(EditKind::classify("a.md").unwrap(), EditKind::Prose);
        assert_eq!(EditKind::classify("a.sh").unwrap(), EditKind::Shell);
        assert_eq!(EditKind::classify("a.bash").unwrap(), EditKind::Shell);
        assert_eq!(
            EditKind::classify("a.json").unwrap(),
            EditKind::Structured("json")
        );
        assert_eq!(
            EditKind::classify("a.yml").unwrap(),
            EditKind::Structured("yaml")
        );
        assert!(
            EditKind::classify("a.wgsl")
                .unwrap_err()
                .contains("has no write pass")
        );
        assert!(
            EditKind::classify("a.csv")
                .unwrap_err()
                .contains("has no gate")
        );
    }

    #[test]
    fn a_test_only_edit_has_no_production_target() {
        let before = "pub fn f() -> i64 { 1 }\n";
        let after = "pub fn f() -> i64 { 1 }\n#[cfg(test)]\nmod tests { #[test] fn t() { assert_eq!(super::f(), 1); } }\n";
        assert!(changed_functions(before, after).is_empty());
    }

    #[test]
    fn a_bin_only_crate_uses_bins_not_lib() {
        let dir = std::env::temp_dir().join(format!("rheo-bin-only-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"bin_only\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .unwrap();
        std::fs::write(dir.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(dir.join("src/operation.rs"), "fn f() {}\n").unwrap();
        let command = test_command_for(&dir, &dir.join("src/operation.rs")).expect("command");
        assert!(command.contains("--bins"), "{command}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_body_change_is_the_production_target() {
        let before = "pub fn f() -> i64 { 1 }\n";
        let after = "pub fn f() -> i64 { 2 }\n";
        assert_eq!(changed_functions(before, after), vec!["f"]);
    }

    #[test]
    fn a_deleted_function_is_a_production_target_and_restores_for_red() {
        let before = "pub fn f() -> i64 { 1 }\n\npub fn gone() -> i64 { 2 }\n";
        let after = "pub fn f() -> i64 { 1 }\n";
        assert_eq!(changed_functions(before, after), vec!["gone"]);
        assert_eq!(revert_production(before, after).as_deref(), Some(before));

        let py_before = "def f():\n    return 1\n\n\ndef gone():\n    return 2\n";
        let py_after = "def f():\n    return 1\n";
        let language = rheo_code::code_reader::Language::Python;
        assert_eq!(
            changed_functions_language(language, py_before, py_after),
            vec!["gone"]
        );
        assert_eq!(
            revert_production_language(language, py_before, py_after).as_deref(),
            Some(py_before)
        );
    }

    #[test]
    fn nested_helpers_and_visibility_changes_are_recognized() {
        let before = "fn main() {\n    fn carrier_world_ok() -> bool { true }\n    let _ = carrier_world_ok();\n}\n";
        let after = before.replace("true", "false");
        let changed = changed_functions(before, &after);
        assert!(
            changed.iter().any(|name| name == "carrier_world_ok"),
            "{changed:?}"
        );
        assert!(revert_production(before, &after).is_some());
        let hidden = "fn helper() -> i64 { 1 }\n";
        let exposed = "pub(crate) fn helper() -> i64 { 1 }\n";
        assert!(changed_functions(hidden, exposed).is_empty());
        assert_ne!(
            rheo_code::code_reader::production_source(
                rheo_code::code_reader::Language::Rust,
                hidden
            ),
            rheo_code::code_reader::production_source(
                rheo_code::code_reader::Language::Rust,
                exposed
            )
        );
    }

    #[test]
    fn a_top_level_const_change_is_not_a_function_target() {
        let before = "pub const N: usize = 1;\npub fn f() -> usize { N }\n";
        let after = "pub const N: usize = 2;\npub fn f() -> usize { N }\n";
        assert!(changed_functions(before, after).is_empty());
    }

    #[test]
    fn a_structural_refusal_next_step_names_top_level_items() {
        let hint = next_step(
            "crates/x.rs: the production change is not inside a function; split the change",
        )
        .expect("hint");
        assert!(hint.contains("outside any function"), "{hint}");
        assert!(hint.contains("top-level const"), "{hint}");
        assert!(!hint.contains("inline `#[cfg(test)]"), "{hint}");
    }

    #[test]
    fn piped_suites_fail_on_left_command_and_use_only_rust_edits_pass_diff_red() {
        let tmp = std::env::temp_dir();
        let (ok, _) = run_suite(&tmp, "false | true", &tmp).expect("run_suite");
        assert!(!ok, "piped suite must fail when left-hand command fails");

        let before_src = "use std::fs;\n\nfn run() -> usize { 1 }\n".to_string();
        let after_use = "use std::fs;\nuse std::path::{\n    Path,\n    PathBuf,\n};\n\nfn run() -> usize { 1 }\n".to_string();
        let after_const =
            "use std::fs;\nconst N: usize = 2;\nfn run() -> usize { 1 }\n".to_string();
        let mut before = BTreeMap::new();
        let mut after = BTreeMap::new();
        before.insert("src/lib.rs".to_string(), Some(before_src));
        after.insert("src/lib.rs".to_string(), Some(after_use.clone()));
        let red = diff_red(&before, &after, &["src/lib.rs".to_string()]).expect("use-only edit");
        assert_eq!(
            red.get("src/lib.rs").and_then(Option::as_deref),
            Some(after_use.as_str())
        );

        after.insert("src/lib.rs".to_string(), Some(after_const));
        assert!(diff_red(&before, &after, &["src/lib.rs".to_string()]).is_err());
    }

    #[test]
    fn the_first_word_names_the_target() {
        let changed = vec!["step".to_string(), "wall".to_string()];
        assert_eq!(
            choose_function(&changed, Some("step moves the player, not a wall")),
            Some("step".to_string())
        );
        assert_eq!(
            choose_function(&changed, Some("moves the player, not a wall")),
            None
        );
    }

    #[test]
    fn a_test_module_at_the_end_is_the_red_split() {
        let before = "pub fn f() -> i64 { 1 }\n";
        let after = "pub fn f() -> i64 { 2 }\n#[cfg(test)]\nmod tests { #[test] fn t() { assert_eq!(super::f(), 2); } }\n";
        let red = red_content(before, after).expect("red");
        assert!(red.contains("pub fn f() -> i64 { 1 }"), "{red}");
        assert!(red.contains("assert_eq!(super::f(), 2)"), "{red}");
    }

    #[test]
    fn a_struct_field_change_reverts_all_production_and_keeps_tests() {
        let before = "pub struct Config { pub value: i32 }\nimpl Config {\n    pub fn env() -> Self { Self { value: 1 } }\n    pub fn has_extra(&self) -> bool { false }\n}\n";
        let after = "pub struct Config { pub value: i32, pub extra: i32 }\nimpl Config {\n    pub fn env() -> Self { Self { value: 1, extra: 2 } }\n    pub fn has_extra(&self) -> bool { self.extra == 2 }\n}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn extra() { assert!(super::Config::env().has_extra()); }\n}\n";
        let red = red_content(before, after).expect("red");
        assert!(!red.contains("pub extra"), "{red}");
        assert!(!red.contains("extra: 2"), "{red}");
        assert!(red.contains("has_extra(&self) -> bool { false }"), "{red}");
        assert!(red.contains("mod tests"), "{red}");
        assert!(
            red.contains("assert!(super::Config::env().has_extra())"),
            "{red}"
        );
    }

    #[test]
    fn relative_path_normalizes_dotdot_and_suggests_target_root() {
        let base = std::env::temp_dir().join(format!("rheo-relative-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let repo = base.join("repo");
        let sibling = base.join("sibling");
        std::fs::create_dir_all(repo.join(".git")).expect("repo");
        std::fs::create_dir_all(sibling.join(".git")).expect("sibling");
        std::fs::write(repo.join("feedback.md"), "local\n").expect("local");
        std::fs::write(sibling.join("feedback.md"), "feedback\n").expect("sibling file");
        let repo = repo.canonicalize().expect("canonical repo");
        let sibling = sibling.canonicalize().expect("canonical sibling");
        let inside = format!("{}/../repo/feedback.md", repo.display());
        assert_eq!(
            relative_path(&repo, &inside).expect("dotdot inside root"),
            PathBuf::from("feedback.md")
        );
        let outside = sibling.join("feedback.md");
        let error = relative_path(&repo, outside.to_str().unwrap()).expect_err("outside root");
        assert!(error.contains("outside workspace root"), "{error}");
        assert!(error.contains(&sibling.display().to_string()), "{error}");
        assert!(error.contains("root:"), "{error}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
