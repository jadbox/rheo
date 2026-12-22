//! `rheo move`: one compound movement over the existing act gates.
//!
//! The command parses a bounded typed plan, captures one exact workspace
//! transaction, runs each step through the same CLI act implementation in a
//! child process with provisional ledger writes suppressed, verifies the
//! whole tree, and records one linked outcome chain. Any failure restores the
//! exact pre-plan workspace image before emitting a restored receipt.

use crate::json_out;
use rheo_host::movement::{
    MAX_MOVEMENT_STEPS, MovementPlan, MovementReceipt, MovementStep, MovementStepReceipt,
    WorkspaceTransaction, parse_movement_plan,
};
use rheo_host::session::ProjectSession;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};

pub(crate) fn command(args: &[String]) -> Result<ExitCode, String> {
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_usage();
        return Ok(ExitCode::SUCCESS);
    }
    let (root, json, text) = parse_args(args)?;
    run_operation(&root, &text, json)
}

pub(crate) fn run_operation(root: &Path, text: &str, json: bool) -> Result<ExitCode, String> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    if !root.is_dir() {
        return Err(format!("--root is not a directory: {}", root.display()));
    }
    let plan = parse_movement_plan(text)?;
    if let Some(replayed) = replay_receipt(&root, &plan)? {
        let ok = replayed.status == "verified";
        emit_receipt(&root, &replayed, json)?;
        return Ok(ExitCode::from(if ok { 0 } else { 1 }));
    }
    let receipt = execute(&root, &plan)?;
    let ok = receipt.status == "verified";
    if ok {
        write_receipt(&root, &receipt)?;
    }
    emit_receipt(&root, &receipt, json)?;
    Ok(ExitCode::from(if ok { 0 } else { 1 }))
}

fn print_usage() {
    println!("usage: rheo move [--root DIR] [--json] \"<steps>\"");
    println!("steps are separated by `;` or newline (max {MAX_MOVEMENT_STEPS}):");
    println!("  answer <question>");
    println!("  write <path> [goal \"...\"] with \"<content>\"");
    println!("  generate <feature> into <dir>");
    println!("  fix <reproduction command>");
    println!("  verify <command>");
}

fn parse_args(args: &[String]) -> Result<(PathBuf, bool, String), String> {
    let mut root = PathBuf::from(".");
    let mut json = false;
    let mut parts = Vec::new();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--root` requires a directory".to_string())?;
                root = PathBuf::from(value);
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "-p" | "--question" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a plan".to_string())?;
                parts.push(value.clone());
                index += 2;
            }
            "--" => {
                parts.extend(args.iter().skip(index + 1).cloned());
                break;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown move option `{value}`"));
            }
            value => {
                parts.push(value.to_string());
                index += 1;
            }
        }
    }
    let text = parts.join(" ");
    if text.trim().is_empty() {
        return Err("move requires a plan; see `rheo move --help`".to_string());
    }
    Ok((root, json, text))
}

fn receipt_path(root: &Path, digest: &str) -> PathBuf {
    root.join(".rheo/movements").join(format!("{digest}.json"))
}

fn replay_receipt(root: &Path, plan: &MovementPlan) -> Result<Option<MovementReceipt>, String> {
    let path = receipt_path(root, &plan.digest());
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    let mut receipt: MovementReceipt = serde_json::from_str(&text)
        .map_err(|error| format!("movement receipt `{}`: {error}", path.display()))?;
    if receipt.plan_digest != plan.digest() {
        return Err(format!(
            "movement receipt `{}` does not match plan digest `{}`",
            path.display(),
            plan.digest()
        ));
    }
    if receipt.status != "verified" {
        return Ok(None);
    }
    let session = ProjectSession::open(root)?;
    if receipt.snapshot_after != session.snapshot_id() {
        return Ok(Some(MovementReceipt {
            schema: rheo_host::movement::MOVEMENT_RECEIPT_SCHEMA.to_string(),
            plan_digest: plan.digest(),
            root: root.display().to_string(),
            status: "refused".to_string(),
            steps: Vec::new(),
            snapshot_before: session.snapshot_id().to_string(),
            snapshot_after: session.snapshot_id().to_string(),
            outcome_event: None,
            receipt: Some(
                path.strip_prefix(root)
                    .unwrap_or(&path)
                    .display()
                    .to_string(),
            ),
            replayed: false,
            reason: Some("stale_plan: workspace changed after the recorded movement".to_string()),
        }));
    }
    receipt.replayed = true;
    Ok(Some(receipt))
}

fn write_receipt(root: &Path, receipt: &MovementReceipt) -> Result<(), String> {
    let path = receipt_path(root, &receipt.plan_digest);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    let temp = path.with_extension(format!("json.tmp-{}", std::process::id()));
    fs::write(
        &temp,
        serde_json::to_string_pretty(&receipt.to_json()).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("{}: {error}", temp.display()))?;
    fs::rename(&temp, &path).map_err(|error| {
        let _ = fs::remove_file(&temp);
        format!("{}: {error}", path.display())
    })
}

fn emit_receipt(root: &Path, receipt: &MovementReceipt, json: bool) -> Result<(), String> {
    if json {
        json_out::print(receipt.to_json(), root)?;
        return Ok(());
    }
    println!(
        "movement: {} · plan {} · root {}",
        receipt.status, receipt.plan_digest, receipt.root
    );
    for step in &receipt.steps {
        println!(
            "  {}. {} {} — {}",
            step.index + 1,
            step.kind,
            step.status,
            step.description
        );
        if !step.changed_files.is_empty() {
            println!("     files: {}", step.changed_files.join(", "));
        }
        if let Some(detail) = &step.detail {
            println!("     detail: {detail}");
        }
    }
    println!(
        "snapshot: {} -> {}",
        receipt.snapshot_before, receipt.snapshot_after
    );
    if let Some(event) = &receipt.outcome_event {
        println!("outcome: {event}");
    }
    if receipt.replayed {
        println!("replayed: true");
    }
    if let Some(reason) = &receipt.reason {
        println!("reason: {reason}");
    }
    Ok(())
}

struct StepExecution {
    ok: bool,
    witness: String,
    detail: Option<String>,
    json: Option<Value>,
    output_status: Option<String>,
}

struct PendingOutcome {
    index: usize,
    act: &'static str,
    request: String,
    witness: String,
    changed_files: Vec<String>,
    connectors: Vec<String>,
    revision_targets: Vec<String>,
    participation: Option<rheo_reason::form_spec::FormParticipation>,
    failed_status: Option<String>,
}

fn execute(root: &Path, plan: &MovementPlan) -> Result<MovementReceipt, String> {
    let model_dir = model_dir_for(root);
    let catalog = rheo_host::form_model::load_snapshot(Some(&model_dir))
        .ok()
        .map(|snapshot| snapshot.compiled.catalog);
    let tx = WorkspaceTransaction::capture(root)?;
    let snapshot_before = ProjectSession::open(tx.root())?.snapshot_id().to_string();
    let movement_session = format!("movement-{}-{}", plan.digest(), std::process::id());
    let mut mark = tx.snapshot_hashes()?;
    let mut receipts: Vec<MovementStepReceipt> = Vec::new();
    let mut pending: Vec<PendingOutcome> = Vec::new();
    let mut failure: Option<(usize, String)> = None;

    for (index, step) in plan.steps.iter().enumerate() {
        let step_before = ProjectSession::open(tx.root())?.snapshot_id().to_string();
        let execution = run_step(root, step, &movement_session);
        let after_hashes = tx.snapshot_hashes()?;
        let changed_files =
            visible_changed(WorkspaceTransaction::changed_between(&mark, &after_hashes));
        mark = after_hashes;
        let step_after = ProjectSession::open(tx.root())?.snapshot_id().to_string();
        let failed_status = if execution.ok {
            None
        } else if !changed_files.is_empty() {
            Some("restored".to_string())
        } else {
            Some(
                execution
                    .output_status
                    .clone()
                    .filter(|status| {
                        matches!(status.as_str(), "unknown" | "refused" | "contradiction")
                    })
                    .unwrap_or_else(|| "refused".to_string()),
            )
        };
        let status = failed_status
            .clone()
            .unwrap_or_else(|| "verified".to_string());
        let connectors = execution
            .json
            .as_ref()
            .map(extract_connectors)
            .unwrap_or_default()
            .into_iter()
            .collect::<Vec<_>>();
        let revision_targets = execution
            .json
            .as_ref()
            .map(|value| revision_targets_from_output(value, catalog.as_ref()))
            .unwrap_or_default();
        let request = step_request(step);
        let participation = catalog
            .as_ref()
            .map(|catalog| catalog.participation_from_prompt(&request));
        let act = step_act(step);
        receipts.push(MovementStepReceipt {
            index,
            kind: step.kind().to_string(),
            description: step.description(),
            status: status.clone(),
            witness: execution.witness.clone(),
            snapshot_before: step_before,
            snapshot_after: step_after,
            changed_files: changed_files.clone(),
            outcome_event: None,
            detail: execution.detail.clone(),
        });
        pending.push(PendingOutcome {
            index,
            act,
            request,
            witness: execution.witness.clone(),
            changed_files,
            connectors,
            revision_targets,
            participation,
            failed_status,
        });
        if !execution.ok {
            failure = Some((
                index,
                execution
                    .detail
                    .unwrap_or_else(|| "step failed".to_string()),
            ));
            break;
        }
    }

    if let Some((failed_index, reason)) = failure {
        if let Err(error) = tx.restore() {
            let _ = tx.finish();
            return Err(format!("movement rollback failed: {error}"));
        }
        let _ = tx.finish();
        cleanup_movement_state(root, &movement_session);
        let restored_snapshot = ProjectSession::open(root)
            .map(|session| session.snapshot_id().to_string())
            .unwrap_or_else(|_| snapshot_before.clone());
        let mutated = receipts.iter().any(|step| !step.changed_files.is_empty());
        for receipt in &mut receipts {
            if receipt.index < failed_index && mutated {
                receipt.status = "restored".to_string();
            }
        }
        let step_event_ids = record_failure_outcomes(
            &model_dir,
            plan,
            &mut receipts,
            &pending,
            failed_index,
            mutated,
        );
        let top_status = if mutated { "restored" } else { "refused" };
        let mut receipt = MovementReceipt {
            schema: rheo_host::movement::MOVEMENT_RECEIPT_SCHEMA.to_string(),
            plan_digest: plan.digest(),
            root: root.display().to_string(),
            status: top_status.to_string(),
            steps: receipts,
            snapshot_before: snapshot_before.clone(),
            snapshot_after: restored_snapshot,
            outcome_event: None,
            receipt: None,
            replayed: false,
            reason: Some(reason),
        };
        receipt.outcome_event = record_composite_outcome(
            &model_dir,
            plan,
            &receipt,
            top_status,
            &pending
                .iter()
                .map(|item| item.witness.clone())
                .collect::<Vec<_>>(),
            vec![format!("plan:{}", plan.digest())],
        );
        let _ = step_event_ids;
        return Ok(receipt);
    }

    let mut step_event_ids = Vec::new();
    for (receipt, item) in receipts.iter_mut().zip(&pending) {
        let draft = rheo_host::outcome::OutcomeDraft::new(
            item.act,
            &item.request,
            "verified",
            &item.witness,
        )
        .with_plan_digest(plan.digest())
        .with_connectors(item.connectors.clone())
        .with_artifacts(file_artifacts(&item.changed_files));
        let draft = if let Some(participation) = &item.participation {
            draft.with_participation(participation)
        } else {
            draft
        };
        if let Ok(Some(event)) = rheo_host::outcome::record_outcome(Some(&model_dir), draft) {
            receipt.outcome_event = Some(event.clone());
            step_event_ids.push(event);
        }
    }
    let changed_all = visible_changed(tx.changed_files()?);
    let mut receipt = MovementReceipt {
        schema: rheo_host::movement::MOVEMENT_RECEIPT_SCHEMA.to_string(),
        plan_digest: plan.digest(),
        root: root.display().to_string(),
        status: "verified".to_string(),
        steps: receipts,
        snapshot_before,
        snapshot_after: ProjectSession::open(tx.root())?.snapshot_id().to_string(),
        outcome_event: None,
        receipt: Some(format!(".rheo/movements/{}.json", plan.digest())),
        replayed: false,
        reason: None,
    };
    receipt.outcome_event = record_composite_outcome(
        &model_dir,
        plan,
        &receipt,
        "verified",
        &pending
            .iter()
            .map(|item| item.witness.clone())
            .collect::<Vec<_>>(),
        file_artifacts(&changed_all),
    );
    receipt.snapshot_after = ProjectSession::open(tx.root())?.snapshot_id().to_string();
    tx.finish()?;
    Ok(receipt)
}

fn cleanup_movement_state(root: &Path, session: &str) {
    for base in root.ancestors() {
        let mut touched = false;
        for kind in ["undo", "plans"] {
            let dir = base.join(".rheo").join(kind);
            let session_dir = dir.join(session);
            if session_dir.exists() {
                let _ = fs::remove_dir_all(&session_dir);
                touched = true;
            }
            if touched {
                let _ = fs::remove_dir(&dir);
            }
        }
        if touched {
            let _ = fs::remove_dir(base.join(".rheo"));
        }
    }
}

fn record_failure_outcomes(
    model_dir: &Path,
    plan: &MovementPlan,
    receipts: &mut [MovementStepReceipt],
    pending: &[PendingOutcome],
    failed_index: usize,
    mutated: bool,
) -> Vec<String> {
    let mut event_ids = Vec::new();
    for item in pending {
        let status = if item.index < failed_index {
            if mutated { "restored" } else { "verified" }
        } else {
            item.failed_status.as_deref().unwrap_or("restored")
        };
        let draft =
            rheo_host::outcome::OutcomeDraft::new(item.act, &item.request, status, &item.witness)
                .with_plan_digest(plan.digest())
                .with_connectors(item.connectors.clone())
                .with_artifacts(file_artifacts(&item.changed_files))
                .with_revision_targets(item.revision_targets.clone());
        let draft = if let Some(participation) = &item.participation {
            draft.with_participation(participation)
        } else {
            draft
        };
        if let Ok(Some(event)) = rheo_host::outcome::record_outcome(Some(model_dir), draft) {
            if let Some(receipt) = receipts.get_mut(item.index) {
                receipt.outcome_event = Some(event.clone());
            }
            event_ids.push(event);
        }
    }
    event_ids
}

fn record_composite_outcome(
    model_dir: &Path,
    plan: &MovementPlan,
    receipt: &MovementReceipt,
    status: &str,
    witnesses: &[String],
    artifacts: Vec<String>,
) -> Option<String> {
    let witness = format!(
        "movement:{}:{:016x}",
        plan.digest(),
        rheo_effect::document_hash(&format!(
            "{}|{}|{}",
            receipt.status,
            receipt.snapshot_before,
            witnesses.join("|")
        ))
    );
    let mut artifacts = artifacts;
    if let Some(reason) = &receipt.reason {
        artifacts.push(format!("reason:{}", rheo_host::learn::short_digest(reason)));
    }
    let draft = rheo_host::outcome::OutcomeDraft::new(
        "movement",
        format!("movement:{}:{}", plan.digest(), receipt.root),
        status,
        &witness,
    )
    .with_plan_digest(plan.digest())
    .with_artifacts(artifacts)
    .with_steps(
        receipt
            .steps
            .iter()
            .filter_map(|step| step.outcome_event.clone())
            .collect(),
    );
    rheo_host::outcome::record_outcome(Some(model_dir), draft)
        .ok()
        .flatten()
}

fn model_dir_for(root: &Path) -> PathBuf {
    match std::env::var_os("RHEO_MODEL_DIR") {
        Some(dir) => {
            let path = PathBuf::from(dir);
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        }
        None => root.join("models"),
    }
}

fn visible_changed(files: Vec<String>) -> Vec<String> {
    files
        .into_iter()
        .filter(|file| {
            file != ".rheo"
                && !file.starts_with(".rheo/")
                && !file.contains("/.rheo/")
                && !file.ends_with("/.rheo")
        })
        .collect()
}

fn file_artifacts(files: &[String]) -> Vec<String> {
    files.iter().map(|file| format!("file:{file}")).collect()
}

fn step_act(step: &MovementStep) -> &'static str {
    match step {
        MovementStep::Answer { .. } => "answer",
        MovementStep::Write { path, .. } => {
            if rheo_code::code_reader::is_code_path(Path::new(path)) {
                "code"
            } else {
                "document"
            }
        }
        MovementStep::Generate { .. } => "generate",
        MovementStep::Fix { .. } => "fix",
        MovementStep::Verify { .. } => "code",
    }
}

fn step_request(step: &MovementStep) -> String {
    match step {
        MovementStep::Answer { question } => question.clone(),
        MovementStep::Write {
            path,
            goal,
            content,
        } => match goal {
            Some(goal) => format!("{path} {goal} {}", &content[..content.len().min(120)]),
            None => format!("{path} {}", &content[..content.len().min(120)]),
        },
        MovementStep::Generate { feature, .. } => feature.clone(),
        MovementStep::Fix { repro } => repro.clone(),
        MovementStep::Verify { command } => command.clone(),
    }
}

fn run_step(root: &Path, step: &MovementStep, session: &str) -> StepExecution {
    match step {
        MovementStep::Answer { question } => {
            run_child_json(root, "answer", &["ask", "--json", "-p", question], session)
        }
        MovementStep::Write {
            path,
            goal,
            content,
        } => {
            let mut args = vec![
                "heal".to_string(),
                path.clone(),
                "--content".to_string(),
                content.clone(),
                "--write".to_string(),
                "--json".to_string(),
            ];
            if let Some(goal) = goal {
                args.push("--goal".to_string());
                args.push(goal.clone());
            }
            let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
            run_child_json(root, "write", &borrowed, session)
        }
        MovementStep::Generate { feature, into } => {
            let target = resolve_inside(root, into);
            let target = match target {
                Ok(path) => path,
                Err(reason) => return failed_spawn("generate", &reason),
            };
            let document = resolve_inside(root, feature)
                .ok()
                .filter(|path| path.is_file());
            let args: Vec<String> = if let Some(document) = document {
                vec![
                    "generate".to_string(),
                    document.display().to_string(),
                    "--root".to_string(),
                    target.display().to_string(),
                    "--write".to_string(),
                    "--json".to_string(),
                ]
            } else {
                vec![
                    "generate".to_string(),
                    "--prompt".to_string(),
                    generate_prompt(feature),
                    "--root".to_string(),
                    target.display().to_string(),
                    "--write".to_string(),
                    "--json".to_string(),
                ]
            };
            let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
            run_child_json(root, "generate", &borrowed, session)
        }
        MovementStep::Fix { repro } => run_child_json(
            root,
            "fix",
            &[
                "ask",
                "--json",
                "--root",
                root.to_str().unwrap_or("."),
                "--repro",
                repro,
                "-p",
                "Fix the failing request",
            ],
            session,
        ),
        MovementStep::Verify { command } => run_verify(root, command),
    }
}

fn generate_prompt(feature: &str) -> String {
    let trimmed = feature.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("feature:")
        || ["build ", "create ", "make "]
            .iter()
            .any(|prefix| lower.starts_with(prefix))
    {
        return trimmed.to_string();
    }
    format!("build {trimmed}")
}

fn resolve_inside(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute() {
        return Err("path must be relative to the movement root".to_string());
    }
    let existing = root.join(relative_path);
    if existing.exists() {
        let canonical = existing
            .canonicalize()
            .map_err(|error| format!("{}: {error}", existing.display()))?;
        if !canonical.starts_with(root) {
            return Err(format!("{} escapes the movement root", relative));
        }
        return Ok(canonical);
    }
    let mut ancestor = existing.clone();
    while !ancestor.exists() {
        if !ancestor.pop() {
            return Err(format!("{relative} escapes the movement root"));
        }
    }
    let canonical = ancestor
        .canonicalize()
        .map_err(|error| format!("{}: {error}", ancestor.display()))?;
    if !canonical.starts_with(root) {
        return Err(format!("{relative} escapes the movement root"));
    }
    // Rebuild the non-existent suffix from the requested relative path.
    Ok(root.join(relative_path))
}

fn child_command(root: &Path, program: &str, args: &[&str], session: &str) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(root)
        .env("RHEO_MOVEMENT_CHILD", "1")
        .env("RHEO_MOVEMENT_ROOT", root)
        .env("RHEO_SESSION", session);
    command
}

fn run_child_json(root: &Path, kind: &str, args: &[&str], session: &str) -> StepExecution {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(error) => return failed_spawn(kind, &format!("current executable: {error}")),
    };
    let output = match child_command(root, &exe.to_string_lossy(), args, session).output() {
        Ok(output) => output,
        Err(error) => return failed_spawn(kind, &format!("spawn: {error}")),
    };
    let stdout = output.stdout;
    let stderr = output.stderr;
    let digest = output_digest(&stdout);
    let parsed = serde_json::from_slice::<Value>(&stdout).ok();
    if output.status.success() && parsed.is_some() {
        return StepExecution {
            ok: true,
            witness: format!("step:{kind}:{digest}"),
            detail: None,
            json: parsed,
            output_status: None,
        };
    }
    let detail = failure_detail(&stdout, &stderr, parsed.as_ref(), output.status.code());
    let status = parsed
        .as_ref()
        .and_then(|value| value.get("status").and_then(Value::as_str))
        .map(str::to_string);
    StepExecution {
        ok: false,
        witness: format!(
            "failed:{kind}:{}:{digest}",
            output.status.code().unwrap_or(-1)
        ),
        detail: Some(detail),
        json: parsed,
        output_status: status,
    }
}

fn run_verify(root: &Path, command: &str) -> StepExecution {
    let seconds = std::env::var("RHEO_MOVEMENT_TIMEOUT_SECS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(120)
        .clamp(1, 600)
        .to_string();
    let timeout = Command::new("timeout")
        .args(["-k", "5", &seconds, "bash", "-lc", command])
        .current_dir(root)
        .env_remove("RHEO_MOVEMENT_CHILD")
        .env_remove("RHEO_MOVEMENT_ROOT")
        .output();
    let result: Result<Output, std::io::Error> = match timeout {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Command::new("sh")
            .args(["-lc", command])
            .current_dir(root)
            .env_remove("RHEO_MOVEMENT_CHILD")
            .output(),
        other => other,
    };
    let output = match result {
        Ok(output) => output,
        Err(error) => return failed_spawn("verify", &format!("spawn: {error}")),
    };
    let combined = [
        output.stdout.as_slice(),
        b"\n--stderr--\n".as_slice(),
        output.stderr.as_slice(),
    ]
    .concat();
    let digest = output_digest(&combined);
    if output.status.success() {
        StepExecution {
            ok: true,
            witness: format!("verify:exit=0:{digest}"),
            detail: None,
            json: None,
            output_status: None,
        }
    } else {
        let code = output.status.code().unwrap_or(-1);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = format!(
            "verify exited {code}: {}",
            excerpt(&format!("{stdout}\n{stderr}"), 320)
        );
        StepExecution {
            ok: false,
            witness: format!("verify:exit={code}:{digest}"),
            detail: Some(detail),
            json: None,
            output_status: Some(if code == 124 { "unknown" } else { "refused" }.to_string()),
        }
    }
}

fn failed_spawn(kind: &str, reason: &str) -> StepExecution {
    StepExecution {
        ok: false,
        witness: format!(
            "spawn_failed:{kind}:{:016x}",
            rheo_effect::document_hash(reason)
        ),
        detail: Some(reason.to_string()),
        json: None,
        output_status: Some("refused".to_string()),
    }
}

fn output_digest(bytes: &[u8]) -> String {
    format!(
        "{:016x}",
        rheo_effect::document_hash(&String::from_utf8_lossy(bytes))
    )
}

fn failure_detail(
    stdout: &[u8],
    stderr: &[u8],
    parsed: Option<&Value>,
    code: Option<i32>,
) -> String {
    if let Some(value) = parsed {
        for key in ["reason", "refusal", "detail", "status"] {
            if let Some(text) = value.get(key).and_then(Value::as_str)
                && !text.trim().is_empty()
            {
                return format!("exit {}: {}", code.unwrap_or(-1), excerpt(text, 320));
            }
        }
        if let Some(refusals) = value.get("refusals").and_then(Value::as_array) {
            let text = refusals
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("; ");
            if !text.is_empty() {
                return format!("exit {}: {}", code.unwrap_or(-1), excerpt(&text, 320));
            }
        }
    }
    let out = String::from_utf8_lossy(stdout);
    let err = String::from_utf8_lossy(stderr);
    let text = if err.trim().is_empty() { out } else { err };
    format!("exit {}: {}", code.unwrap_or(-1), excerpt(&text, 320))
}

fn excerpt(text: &str, limit: usize) -> String {
    let clean = text.trim().replace('\n', " ");
    if clean.chars().count() <= limit {
        return clean;
    }
    let mut out: String = clean.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn extract_connectors(value: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    collect_connector_strings(value, &mut out);
    out
}

fn collect_connector_strings(value: &Value, out: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => {
            if let Some(connector) = text.strip_prefix("order_contract:")
                && !connector.is_empty()
            {
                out.insert(connector.to_string());
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_connector_strings(item, out);
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                collect_connector_strings(item, out);
            }
        }
        _ => {}
    }
}

fn revision_targets_from_output(
    value: &Value,
    catalog: Option<&rheo_reason::form_spec::FormCatalog>,
) -> Vec<String> {
    let status = value.get("status").and_then(Value::as_str).unwrap_or("");
    let reason_code = value
        .get("reason_code")
        .and_then(Value::as_str)
        .unwrap_or("");
    let internal_form_failure = matches!(
        reason_code,
        "parse_back_failed" | "style_violation" | "style_refused" | "render_refused"
    );
    if status != "refused" && reason_code.is_empty() || !internal_form_failure {
        return Vec::new();
    }
    let Some(shape) = value.get("shape").and_then(Value::as_str) else {
        return Vec::new();
    };
    if catalog.is_some_and(|catalog| catalog.find(shape).is_none()) {
        return Vec::new();
    }
    vec![shape.to_string()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_act_and_artifacts_are_deterministic() {
        let doc = MovementStep::Write {
            path: "docs/a.md".to_string(),
            goal: None,
            content: "x".to_string(),
        };
        assert_eq!(step_act(&doc), "document");
        let code = MovementStep::Write {
            path: "src/lib.rs".to_string(),
            goal: None,
            content: "x".to_string(),
        };
        assert_eq!(step_act(&code), "code");
        assert_eq!(
            step_act(&MovementStep::Generate {
                feature: "x".to_string(),
                into: "g".to_string()
            }),
            "generate"
        );
        assert_eq!(
            file_artifacts(&["a".to_string(), "b".to_string()]),
            vec!["file:a", "file:b"]
        );
        assert_eq!(
            visible_changed(vec![".rheo/plans/x.json".to_string(), "a.md".to_string()]),
            vec!["a.md"]
        );
        assert_eq!(
            generate_prompt("a 20x20 maze with ghosts, pellets, score, arrows"),
            "build a 20x20 maze with ghosts, pellets, score, arrows"
        );
        assert_eq!(
            generate_prompt("Feature: maze; Inputs: keys; Outputs: game; Acceptance: tests"),
            "Feature: maze; Inputs: keys; Outputs: game; Acceptance: tests"
        );
        assert_eq!(generate_prompt("build a maze"), "build a maze");
    }

    #[test]
    fn failed_step_revision_targets_re_enfold_feedback_through_the_ledger() {
        let root = std::env::temp_dir().join(format!(
            "rheo-move-revision-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        rheo_host::ledger::save(&root, &rheo_host::ledger::LearningLedger::default()).unwrap();
        let plan = parse_movement_plan("verify \"false\"").unwrap();
        let mut receipts = vec![MovementStepReceipt {
            index: 0,
            kind: "answer".to_string(),
            description: "answer".to_string(),
            status: "refused".to_string(),
            witness: "witness".to_string(),
            snapshot_before: "a".to_string(),
            snapshot_after: "a".to_string(),
            changed_files: Vec::new(),
            outcome_event: None,
            detail: Some("bad form".to_string()),
        }];
        let pending = vec![PendingOutcome {
            index: 0,
            act: "document",
            request: "draft document".to_string(),
            witness: "witness".to_string(),
            changed_files: Vec::new(),
            connectors: Vec::new(),
            revision_targets: vec!["game_loop".to_string()],
            participation: None,
            failed_status: Some("refused".to_string()),
        }];
        let events = record_failure_outcomes(&root, &plan, &mut receipts, &pending, 0, false);
        assert_eq!(events.len(), 1);
        assert_eq!(
            receipts[0].outcome_event.as_deref(),
            Some(events[0].as_str())
        );
        let ledger = rheo_host::ledger::load(&root).unwrap().unwrap();
        assert_eq!(ledger.outcomes().len(), 1);
        assert!(
            ledger
                .feedback()
                .iter()
                .any(|feedback| feedback.target == "game_loop"
                    && feedback.removed.iter().any(|id| id == "maze")),
            "{:?}",
            ledger.feedback()
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn connector_and_revision_targets_are_extracted_from_child_json() {
        let value = serde_json::json!({
            "status": "refused",
            "reason_code": "parse_back_failed",
            "shape": "doc_procedure",
            "derived": ["order_contract:higher_1", "other"],
        });
        assert!(extract_connectors(&value).contains("higher_1"));
        assert_eq!(
            revision_targets_from_output(&value, None),
            vec!["doc_procedure"]
        );
        let ok = serde_json::json!({"status": "ok", "shape": "doc_procedure"});
        assert!(revision_targets_from_output(&ok, None).is_empty());
    }
}
