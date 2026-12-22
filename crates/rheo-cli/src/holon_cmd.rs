//! Thin CLI/MCP handlers for the undivided V16 holon core:
//! - `rheo task` (`run_task`): parse and run a `tasks.md` outline falsifier
//! - `rheo distill` (`distill`): record a 1-shot parametric `CausalRule`
//! - `rheo compare` (`compare`): two-slit cross-source interference projection

use rheo_host::holon_router::{
    FailureSignature, compare_sources, compile_causal_rule, parse_tasks_md, recall_causal_rules,
    record_causal_rule, render_interference, run_task_batch, run_task_item_for_party,
};
use rheo_host::privacy::StageOutcome;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn resolve_path(root: &Path, path: &str) -> PathBuf {
    let p = Path::new(path);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    }
}

fn default_root(root: Option<String>) -> Result<PathBuf, String> {
    match root {
        Some(dir) => Ok(PathBuf::from(dir)),
        None => std::env::current_dir().map_err(|error| format!("cwd: {error}")),
    }
}

pub(crate) fn task_command(args: &[String]) -> Result<ExitCode, String> {
    let mut target: Option<String> = None;
    let mut task_id: Option<String> = None;
    let mut root: Option<String> = None;
    let mut party = "default".to_string();
    let mut write = false;
    let mut all = false;
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                i += 1;
                root = Some(
                    args.get(i)
                        .ok_or_else(|| "task: --root requires a directory".to_string())?
                        .clone(),
                );
            }
            "--id" => {
                i += 1;
                task_id = Some(
                    args.get(i)
                        .ok_or_else(|| "task: --id requires a task id".to_string())?
                        .clone(),
                );
            }
            "--party" => {
                i += 1;
                if let Some(p) = args.get(i) {
                    party = p.clone();
                }
            }
            "--all" => all = true,
            "--write" => write = true,
            "--json" => as_json = true,
            other if !other.starts_with('-') => {
                if target.is_none() {
                    target = Some(other.to_string());
                } else if task_id.is_none() {
                    task_id = Some(other.to_string());
                } else {
                    return Err(format!("task: unexpected argument `{other}`"));
                }
            }
            other => return Err(format!("task: unknown flag `{other}`")),
        }
        i += 1;
    }
    let root = default_root(root)?;
    let (tasks_path, id_filter) = match (target, task_id) {
        (Some(t), Some(id)) => (resolve_path(&root, &t), Some(id)),
        (Some(t), None) => {
            let candidate = resolve_path(&root, &t);
            if candidate.exists() {
                (candidate, None)
            } else {
                (root.join("tasks.md"), Some(t))
            }
        }
        (None, id) => (root.join("tasks.md"), id),
    };
    let text = std::fs::read_to_string(&tasks_path)
        .map_err(|error| format!("task: {}: {error}", tasks_path.display()))?;
    let items = parse_tasks_md(&text);
    if all && id_filter.is_none() {
        let batch = run_task_batch(&root, Some(&tasks_path), &items, write, &party)?;
        let exit = if batch.failed > 0 {
            ExitCode::from(1)
        } else {
            ExitCode::SUCCESS
        };
        if as_json {
            println!(
                "{}",
                json!({
                    "status": if batch.failed > 0 { "failed" } else if batch.passed > 0 { "passed" } else { "preview" },
                    "passed": batch.passed,
                    "failed": batch.failed,
                    "previewed": batch.previewed,
                    "stopped_at": batch.stopped_at,
                    "digest": batch.digest,
                    "reports": batch.reports,
                    "tasks_file": tasks_path.display().to_string(),
                })
            );
        } else {
            println!("{}", batch.digest);
        }
        return Ok(exit);
    }
    let selected = if let Some(ref id) = id_filter {
        items
            .into_iter()
            .find(|item| item.id.eq_ignore_ascii_case(id))
            .ok_or_else(|| format!("task: id `{id}` not found in {}", tasks_path.display()))?
    } else {
        items
            .into_iter()
            .find(|item| item.status != "done")
            .ok_or_else(|| format!("task: no open task found in {}", tasks_path.display()))?
    };
    let report = run_task_item_for_party(&root, Some(&tasks_path), &selected, write, &party)?;
    let exit = if report.status == "failed" {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    };
    if as_json {
        println!(
            "{}",
            json!({
                "status": report.status,
                "id": report.id,
                "title": selected.title,
                "action": report.action,
                "command": report.command,
                "witness": report.witness,
                "self_heal": report.self_heal,
                "updated_file": report.updated_file,
                "tasks_file": tasks_path.display().to_string(),
            })
        );
    } else {
        println!("task {} ({}): {}", report.id, report.status, selected.title);
        if let Some(action) = &report.action {
            println!("action: {action}");
        }
        if let Some(cmd) = &report.command {
            println!("falsifier: `{cmd}`");
        }
        println!("witness: {}", report.witness);
        if let Some(heal) = &report.self_heal {
            println!(
                "self-heal: {}({}) — {}",
                heal.action_kind, heal.argument, heal.rationale
            );
        }
        if report.updated_file {
            println!("updated: {}", tasks_path.display());
        }
    }
    Ok(exit)
}

pub(crate) fn distill_command(args: &[String]) -> Result<ExitCode, String> {
    let mut code: Option<String> = None;
    let mut target: Option<String> = None;
    let mut action: Option<String> = None;
    let mut arg: Option<String> = None;
    let mut outcome = "verified".to_string();
    let mut party = "default".to_string();
    let mut root: Option<String> = None;
    let mut recall = false;
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--code" => {
                i += 1;
                code = args.get(i).cloned();
            }
            "--target" => {
                i += 1;
                target = args.get(i).cloned();
            }
            "--action" => {
                i += 1;
                action = args.get(i).cloned();
            }
            "--arg" => {
                i += 1;
                arg = args.get(i).cloned();
            }
            "--outcome" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    outcome = v.clone();
                }
            }
            "--party" => {
                i += 1;
                if let Some(v) = args.get(i) {
                    party = v.clone();
                }
            }
            "--root" => {
                i += 1;
                root = args.get(i).cloned();
            }
            "--list" | "--recall" => recall = true,
            "--json" => as_json = true,
            other => return Err(format!("distill: unknown argument `{other}`")),
        }
        i += 1;
    }
    let root = default_root(root)?;
    if recall {
        let rules = recall_causal_rules(&root, &party)?;
        if as_json {
            println!(
                "{}",
                json!({
                    "status": "ok",
                    "mode": "recall",
                    "party": party,
                    "count": rules.len(),
                    "rules": rules,
                })
            );
        } else if rules.is_empty() {
            println!("distill: 0 rules recalled for party `{party}`");
        } else {
            for rule in &rules {
                println!(
                    "{}: {} -> {}({}) [{}]",
                    rule.key(),
                    rule.code,
                    rule.action_kind,
                    rule.action_template,
                    rule.postcondition
                );
            }
        }
        return Ok(ExitCode::SUCCESS);
    }
    let code = code.ok_or_else(|| "distill: --code is required".to_string())?;
    let target = target.unwrap_or_default();
    let action = action.ok_or_else(|| "distill: --action is required".to_string())?;
    let arg = arg.unwrap_or_else(|| target.clone());
    let failure = FailureSignature::new(&code, &target, "");
    let rule = compile_causal_rule(&failure, &action, &arg, &outcome);
    let model_dir = rheo_host::privacy::model_dir_for(Some(&root));
    let stage = record_causal_rule(&root, model_dir.as_deref(), &party, &rule)?;
    let stage_status = match stage {
        Some(StageOutcome::Promoted(_)) => "promoted",
        Some(StageOutcome::Staged) => "staged",
        Some(StageOutcome::AlreadySeen) => "already_seen",
        None => "private_only",
    };
    if as_json {
        println!(
            "{}",
            json!({
                "status": "ok",
                "key": rule.key(),
                "code": rule.code,
                "action_kind": rule.action_kind,
                "action_template": rule.action_template,
                "postcondition": rule.postcondition,
                "stage": stage_status,
            })
        );
    } else {
        println!(
            "distilled {} ({}): {} -> {}({}) [{}]",
            rule.key(),
            stage_status,
            rule.code,
            rule.action_kind,
            rule.action_template,
            rule.postcondition
        );
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn compare_command(args: &[String]) -> Result<ExitCode, String> {
    let mut paths: Vec<String> = Vec::new();
    let mut root: Option<String> = None;
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                i += 1;
                root = args.get(i).cloned();
            }
            "--json" => as_json = true,
            other if !other.starts_with('-') => paths.push(other.to_string()),
            other => return Err(format!("compare: unknown flag `{other}`")),
        }
        i += 1;
    }
    if paths.len() != 2 {
        return Err(
            "compare: expected two source paths: `rheo compare <left> <right>`".to_string(),
        );
    }
    let root = default_root(root)?;
    let left_path = resolve_path(&root, &paths[0]);
    let right_path = resolve_path(&root, &paths[1]);
    let left_text = std::fs::read_to_string(&left_path)
        .map_err(|error| format!("compare: {}: {error}", left_path.display()))?;
    let right_text = std::fs::read_to_string(&right_path)
        .map_err(|error| format!("compare: {}: {error}", right_path.display()))?;
    let report = compare_sources(&paths[0], &left_text, &paths[1], &right_text);
    if as_json {
        println!(
            "{}",
            json!({
                "status": "ok",
                "left": paths[0],
                "right": paths[1],
                "constructive": report.constructive,
                "destructive": report.destructive,
                "left_only": report.left_only,
                "right_only": report.right_only,
            })
        );
    } else {
        let rendered = render_interference(&report);
        if rendered.is_empty() {
            println!(
                "compare: {} vs {} (no extracted claims)",
                paths[0], paths[1]
            );
        } else {
            println!("compare: {} vs {}\n{rendered}", paths[0], paths[1]);
        }
    }
    Ok(if report.destructive.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    })
}
