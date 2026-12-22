//! `rheo gate`: the read-only witnessed-change check on the working diff.
//!
//! It is the commit-time trigger for the same engine as `heal --diff --check`:
//! take `git diff HEAD` (or a patch), run the covering suite, revert the
//! changed production functions in a throwaway worktree, and report
//! `witnessed`, `weak`, `compile`, or `partial`. It never writes.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

pub(crate) struct GateRequest<'a> {
    pub root: &'a Path,
    pub base: Option<&'a str>,
    pub suite: Option<&'a str>,
    pub diff: Option<&'a str>,
    pub plan: Option<&'a str>,
    pub receipt: Option<&'a str>,
    pub json: bool,
}

pub(crate) fn execute_plan_gate(
    root: &std::path::Path,
    plan_path: &str,
) -> Result<serde_json::Value, String> {
    let resolved = {
        let p = std::path::Path::new(plan_path);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            root.join(p)
        }
    };
    let value = crate::plan::verify_receipt_path(&resolved, false)?;
    let status = value
        .get("status")
        .and_then(|value| value.as_str())
        .unwrap_or("unknown");
    if status != "applied" {
        return Err(format!(
            "gate: plan receipt status `{status}` is not an applied change"
        ));
    }
    if value
        .get("oracle_error")
        .and_then(|value| value.as_str())
        .is_some()
    {
        return Err("gate: plan receipt has a failed oracle".to_string());
    }
    let witness = value
        .get("witness")
        .and_then(|witness| rheo_host::witness::Witness::from_json(witness).ok())
        .ok_or("gate: plan receipt has no witness")?;
    if !witness.passed() {
        return Err(format!(
            "gate: plan witness did not pass ({})",
            witness.summary
        ));
    }
    let plan_id = value
        .get("plan_id")
        .and_then(|value| value.as_str())
        .unwrap_or("unknown");
    let plan_hash = value
        .get("plan_hash")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let files = value
        .get("files")
        .and_then(|value| value.as_array())
        .map(Vec::len)
        .unwrap_or(0);
    Ok(serde_json::json!({
        "status": "witnessed",
        "source": "plan",
        "plan_id": plan_id,
        "plan_hash": plan_hash,
        "files": files,
    }))
}

pub(crate) fn gate_command(args: &[String]) -> Result<ExitCode, String> {
    let mut root = PathBuf::from(".");
    let mut base: Option<String> = None;
    let mut suite: Option<String> = None;
    let mut diff: Option<String> = None;
    let mut plan: Option<String> = None;
    let mut receipt: Option<String> = None;
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                index += 1;
                root = PathBuf::from(args.get(index).ok_or("gate: `--root` needs a directory")?);
            }
            "--base" => {
                index += 1;
                base = Some(
                    args.get(index)
                        .ok_or("gate: `--base` needs a revision")?
                        .clone(),
                );
            }
            "--test" => {
                index += 1;
                suite = Some(
                    args.get(index)
                        .ok_or("gate: `--test` needs a command")?
                        .clone(),
                );
            }
            "--diff" => {
                index += 1;
                diff = Some(
                    args.get(index)
                        .ok_or("gate: `--diff` needs a patch or `-`")?
                        .clone(),
                );
            }
            "--plan" => {
                index += 1;
                plan = Some(
                    args.get(index)
                        .ok_or("gate: `--plan` needs a receipt path")?
                        .clone(),
                );
            }
            "--receipt" => {
                index += 1;
                receipt = Some(
                    args.get(index)
                        .ok_or("gate: `--receipt` needs a receipt path")?
                        .clone(),
                );
            }
            "--json" => json = true,
            "--help" | "-h" => {
                println!(
                    "usage: rheo gate [--root DIR] [--base REV] [--test CMD] [--diff PATCH|-] [--plan RECEIPT] [--receipt RECEIPT] [--json]"
                );
                println!(
                    "  read-only: run the suite, revert the production, report witnessed/weak/compile"
                );
                println!(
                    "  --plan accepts a verified applied change-plan/v1 receipt as the witness"
                );
                println!("  --receipt verifies a persisted receipt or plan against current files");
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(format!("gate: unexpected `{other}`")),
        }
        index += 1;
    }
    run_operation(GateRequest {
        root: &root,
        base: base.as_deref(),
        suite: suite.as_deref(),
        diff: diff.as_deref(),
        plan: plan.as_deref(),
        receipt: receipt.as_deref(),
        json,
    })
}

pub(crate) fn run_operation(request: GateRequest<'_>) -> Result<ExitCode, String> {
    let GateRequest {
        root,
        base,
        suite,
        diff,
        plan,
        receipt,
        json,
    } = request;
    if let Some(receipt_path) = receipt {
        let path = Path::new(receipt_path);
        let resolved = if path.is_absolute() {
            path.to_path_buf()
        } else {
            root.join(path)
        };
        return crate::receipt::verify_receipt_operation(&resolved, json, false);
    }
    if let Some(plan_path) = plan {
        let report = execute_plan_gate(root, plan_path)?;
        let plan_id = report["plan_id"].as_str().unwrap_or("unknown");
        let files = report["files"].as_u64().unwrap_or(0);
        if json {
            let resolved = {
                let path = Path::new(plan_path);
                if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    root.join(path)
                }
            };
            crate::json_out::print_compact(report, &resolved)?;
        } else {
            println!("gate: witnessed (plan {plan_id}, {files} file(s) match the receipt)");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let root = crate::worktree::git_toplevel(root)?;
    // The working diff is against HEAD; the base lets the gate read a dirty
    // tree without refusing it.
    let base = base.or(Some("HEAD"));
    let patch = match diff {
        Some("-") => {
            let mut text = String::new();
            std::io::stdin()
                .read_to_string(&mut text)
                .map_err(|error| format!("gate: stdin: {error}"))?;
            text
        }
        Some(path) => {
            let path_buf = PathBuf::from(path);
            let resolved = if path_buf.is_absolute() {
                path_buf
            } else {
                root.join(path_buf)
            };
            std::fs::read_to_string(&resolved).map_err(|error| format!("gate: {path}: {error}"))?
        }
        None => working_diff(&root)?,
    };
    if patch.trim().is_empty() {
        if json {
            crate::json_out::print_compact(
                serde_json::json!({"status": "clean", "reason": "no changes"}),
                &root,
            )?;
        } else {
            println!("gate: no changes");
            println!("next: pass `diff` for a patch, or `plan`/`receipt` to check a saved change");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let patch_path = std::env::temp_dir().join(format!(
        "rheo-gate-{}-{:016x}.patch",
        std::process::id(),
        rheo_read::index::document_hash(&patch)
    ));
    std::fs::write(&patch_path, &patch).map_err(|error| format!("gate: {error}"))?;
    let code = crate::content_gate::heal_diff(crate::content_gate::DiffWrite {
        patch: patch_path.to_str().unwrap_or_default(),
        root: Some(root.to_str().unwrap_or_default()),
        scopes: &[],
        base,
        strict: false,
        goal: None,
        intent: None,
        write: false,
        as_json: json,
        suite,
        suite_timeout_ms: None,
        snapshot_files: &[],
        check: true,
        red_required: true,
    });
    let _ = std::fs::remove_file(&patch_path);
    code
}

/// The working diff against HEAD, staged and unstaged. Untracked files are not
/// included: `git add -N` names them. A repository with no commit falls back to
/// the index/worktree diff.
fn working_diff(root: &std::path::Path) -> Result<String, String> {
    let run = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .map_err(|error| format!("gate: git: {error}"))
    };
    let head = run(&["diff", "HEAD"])?;
    if head.status.success() {
        return Ok(String::from_utf8_lossy(&head.stdout).into_owned());
    }
    let unstaged = run(&["diff"])?;
    let staged = run(&["diff", "--cached"])?;
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&unstaged.stdout),
        String::from_utf8_lossy(&staged.stdout)
    ))
}
