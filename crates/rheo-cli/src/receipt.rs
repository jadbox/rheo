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

pub(crate) fn receipt_command(args: &[String]) -> Result<ExitCode, String> {
    let mut ledger_path: Option<String> = None;
    let mut as_json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--ledger" => {
                let value = args
                    .get(index + 1)
                    .ok_or("receipt: --ledger needs a path")?;
                ledger_path = Some(value.clone());
                index += 2;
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
    let path = ledger_path.ok_or("receipt: --ledger <path> is required")?;
    let ledger = ledger_io::read(Path::new(&path))?;
    if ledger.semantics != "repair/v1" {
        return Err(format!(
            "receipt: `{}` is not a repair ledger (semantics `{}`)",
            path, ledger.semantics
        ));
    }
    crate::repair_ledger::pack()?.verify(&ledger)?;

    let changed = ledger
        .steps
        .iter()
        .filter(|step| step.rule == "edit_applied")
        .count();
    let changed_at = ledger
        .observations
        .iter()
        .find(|observation| observation.id == "edit")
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

    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ledger": path,
                "verified": true,
                "changed": changed,
                "changed_at": changed_at,
                "frozen": [],
                "tests": tests,
                "live": live_text,
                "unknown": unknown,
            }))
            .map_err(|error| format!("receipt: {error}"))?
        );
    } else {
        println!("changed: {changed} ({changed_at})");
        println!("frozen: none (repair/v1)");
        println!("tests: {tests}");
        println!("live: {live_text}");
        println!("unknown: {unknown}");
    }
    Ok(ExitCode::SUCCESS)
}
