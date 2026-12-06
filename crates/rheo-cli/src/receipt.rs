//! `rheo receipt` — verify a persisted repair ledger and report its proof.
//!
//! The first receipt is deliberately small: changed / frozen / tests / live /
//! unknown. It does not rerun the search; it reads the ledger, verifies every
//! step against the `repair/v1` pack, and prints what the proof actually says.
//! A weak live test is reported as `unknown`, never as a green claim.

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;

use crate::ledger_io;

/// The next argument, its message, and the two-step advance (the arm inversion).
fn value(args: &[String], index: &mut usize, msg: &str) -> Result<String, String> {
    let value = args.get(*index + 1).ok_or_else(|| msg.to_string())?.clone();
    *index += 2;
    Ok(value)
}

pub(crate) fn receipt_command(args: &[String]) -> Result<ExitCode, String> {
    let mut ledger_path: Option<String> = None;
    let mut assess: Option<String> = None;
    let mut goal: Option<String> = None;
    let mut core = false;
    let mut as_json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--ledger" => {
                ledger_path = Some(value(args, &mut index, "receipt: --ledger needs a path")?)
            }
            "--assess" => {
                assess = Some(value(
                    args,
                    &mut index,
                    "receipt: --assess needs FILE[:FN]",
                )?)
            }
            "--goal" => goal = Some(value(args, &mut index, "receipt: --goal needs a claim")?),
            "--core" => {
                core = true;
                index += 1;
            }
            "--json" => {
                as_json = true;
                index += 1;
            }
            other if other.starts_with("--ledger=") => {
                ledger_path = Some(other["--ledger=".len()..].to_string());
                index += 1;
            }
            other => return Err(format!("receipt: unknown argument `{other}`")),
        }
    }
    if let Some(target) = assess {
        if ledger_path.is_some() {
            return Err("receipt: --assess and --ledger are separate receipts".to_string());
        }
        return assess_receipt(&target, goal.as_deref(), core, as_json);
    }
    let path = ledger_path.ok_or("receipt: --ledger <path> is required")?;
    let ledger = ledger_io::read(Path::new(&path))?;
    let pack = match ledger.semantics.as_str() {
        "repair/v1" => crate::repair_ledger::pack()?,
        "repair-plan/v1" => rheo_repair::planner::pack()?,
        other => {
            return Err(format!(
                "receipt: `{}` has unsupported ledger semantics `{other}`",
                path
            ));
        }
    };
    pack.verify(&ledger)?;

    let changed = ledger
        .steps
        .iter()
        .filter(|step| matches!(step.rule.as_str(), "edit_applied" | "repair_step"))
        .count();
    let changed_at = ledger
        .observations
        .iter()
        .find(|observation| observation.id == "edit" || observation.id == "action-0")
        .and_then(|observation| observation.span.as_ref())
        .map(|span| span.source.to_string())
        .unwrap_or_default();
    let tests = ledger
        .observations
        .iter()
        .find(|observation| observation.id == "green")
        .and_then(|observation| observation.payload.as_deref())
        .unwrap_or("unknown");
    let live = ledger
        .observations
        .iter()
        .find(|observation| observation.id == "live");
    let payload = live
        .and_then(|observation| observation.payload.as_deref())
        .unwrap_or("");
    let red = payload.split(';').any(|part| part == "red_before=true");
    let killed = payload.split(';').any(|part| part == "mutant_killed=true");
    let live_text = if red && killed {
        "red before; mutant killed"
    } else if red {
        "red before; mutant NOT killed (weak test)"
    } else {
        "unknown"
    };
    let unknown = if killed {
        "none"
    } else if payload.is_empty() {
        "no live observation"
    } else if red {
        "the frozen test did not kill the reverted body"
    } else {
        payload.strip_prefix("unknown: ").unwrap_or(payload)
    };
    let root = Path::new(&path)
        .parent()
        .and_then(|parent| parent.parent())
        .and_then(|parent| parent.parent());
    let policy = crate::policy::Policy::load(root.unwrap_or(Path::new(".")))?;
    let mut frozen = Vec::new();
    for observation in ledger
        .observations
        .iter()
        .filter(|observation| observation.scheme == "frozen")
    {
        let file = if Path::new(&observation.subject).is_absolute() {
            std::path::PathBuf::from(&observation.subject)
        } else {
            root.ok_or("receipt: cannot resolve the frozen path root")?
                .join(&observation.subject)
        };
        let digest = crate::repair_ledger::digest_file(&file)?;
        if observation.digest.as_deref() != Some(digest.as_str()) {
            return Err(format!(
                "receipt: frozen path `{}` changed (ledger {}, now {digest})",
                observation.subject,
                observation.digest.as_deref().unwrap_or("none")
            ));
        }
        frozen.push(json!({"path": observation.subject, "digest": digest}));
    }

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ledger": path,
                "verified": true,
                "changed": changed,
                "changed_at": changed_at,
                "frozen": frozen,
                "tests": tests,
                "live": live_text,
                "unknown": unknown,
                "policy": policy.as_ref().map(|policy| json!({
                    "digest": policy.digest(),
                    "frozen": policy.frozen,
                    "test": policy.test,
                    "write": policy.write,
                    "strict": policy.strict,
                })),
            }))
            .map_err(|error| format!("receipt: {error}"))?
        );
    } else {
        println!("changed: {changed} ({changed_at})");
        if frozen.is_empty() {
            println!("frozen: none (repair/v1)");
        } else {
            println!("frozen: {}", frozen.len());
            for frozen in &frozen {
                println!(
                    "  {} ({})",
                    frozen["path"].as_str().unwrap_or(""),
                    frozen["digest"].as_str().unwrap_or("")
                );
            }
        }
        match &policy {
            Some(policy) => println!("policy: {}", policy.digest()),
            None => println!("policy: none"),
        }
        println!("tests: {tests}");
        println!("live: {live_text}");
        println!("unknown: {unknown}");
    }
    Ok(ExitCode::SUCCESS)
}

/// Read-only assess receipt: the code reader's operation/contract line and the
/// declared goal. It never writes and never runs the suite.
fn assess_receipt(
    target: &str,
    goal: Option<&str>,
    core: bool,
    as_json: bool,
) -> Result<ExitCode, String> {
    let (file, name) = match target.rsplit_once(':') {
        Some((file, name))
            if !file.is_empty()
                && !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '#' | '$' | '.')) =>
        {
            (file, Some(name))
        }
        _ => (target, None),
    };
    let report = rheo_code::code_reader::audit_report(Path::new(file))?;
    let selected = if let Some(name) = name {
        let line = report
            .lines()
            .find(|line| line.trim_start().starts_with(name))
            .ok_or_else(|| format!("receipt: no function `{name}` in {file}"))?;
        let header = report.lines().next().unwrap_or("");
        format!("{header}\n{line}\n")
    } else {
        report
    };
    let refusal = selected
        .lines()
        .find_map(|line| {
            line.split_once("refused: ")
                .map(|(_, reason)| reason.trim())
        })
        .unwrap_or("none");
    let goal = goal
        .map(|claim| format!("declared: {claim} (not run)"))
        .unwrap_or_else(|| "none declared".to_string());
    let source_chars = std::fs::read_to_string(file)
        .map(|text| text.chars().count())
        .unwrap_or(0);
    let core_chars = selected.chars().count();
    let reduction = if source_chars == 0 {
        0.0
    } else {
        100.0 * (1.0 - core_chars as f64 / source_chars as f64)
    };
    let policy = crate::policy::Policy::load(workspace_root(Path::new(file)))?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "assess": file,
                "function": name,
                "report": selected,
                "goal": goal,
                "refusal": refusal,
                "read_only": true,
                "core": core,
                "lossy": core,
                "source_chars": source_chars,
                "core_chars": core_chars,
                "reduction_percent": reduction,
                "policy": policy.as_ref().map(|policy| json!({
                    "digest": policy.digest(),
                    "frozen": policy.frozen,
                    "test": policy.test,
                    "write": policy.write,
                    "strict": policy.strict,
                })),
            }))
            .map_err(|error| format!("receipt: {error}"))?
        );
    } else {
        if core {
            println!("core: {file} (lossy, {source_chars} -> {core_chars} chars, {reduction:.1}%)");
        } else {
            println!("assess: {file}");
        }
        print!("{selected}");
        println!("goal: {goal}");
        println!("refusal: {refusal}");
        match &policy {
            Some(policy) => println!("policy: {}", policy.digest()),
            None => println!("policy: none"),
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The nearest directory with a manifest or `.git`: the policy root.
fn workspace_root(file: &Path) -> &Path {
    let mut current = file.parent().unwrap_or(Path::new("."));
    loop {
        if current.join("Cargo.toml").exists() || current.join(".git").exists() {
            return current;
        }
        match current.parent() {
            Some(parent) if parent != current => current = parent,
            _ => return file.parent().unwrap_or(Path::new(".")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::receipt_command;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn every_value_flag_names_its_missing_argument() {
        for (flag, message) in [
            ("--ledger", "receipt: --ledger needs a path"),
            ("--assess", "receipt: --assess needs FILE[:FN]"),
            ("--goal", "receipt: --goal needs a claim"),
        ] {
            let error = match receipt_command(&args(&[flag])) {
                Ok(_) => panic!("expected a refusal"),
                Err(error) => error,
            };
            assert_eq!(error, message);
        }
    }

    #[test]
    fn a_value_flag_skips_its_argument() {
        // `--goal` consumes `claim`; the next decision is the missing ledger,
        // not an unknown argument named `claim`.
        let error = match receipt_command(&args(&["--goal", "claim"])) {
            Ok(_) => panic!("expected a refusal"),
            Err(error) => error,
        };
        assert_eq!(error, "receipt: --ledger <path> is required");
    }
}
