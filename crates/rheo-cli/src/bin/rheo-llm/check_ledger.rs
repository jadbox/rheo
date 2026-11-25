//! Verify a persisted evidence ledger without rerunning.

use rheo_reason::json::Json;
use std::path::PathBuf;
use std::process::ExitCode;

pub(crate) fn command(args: &[String]) -> Result<ExitCode, String> {
    let mut root = PathBuf::from(".");
    let mut plan: Option<String> = None;
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                root = PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--root` requires a directory".to_string())?,
                );
                index += 2;
            }
            "--plan" => {
                plan = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--plan` requires a plan id".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "-h" | "--help" => {
                println!("usage: rheo-llm check-ledger --root DIR --plan ID [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            value => return Err(format!("unknown check-ledger argument `{value}`")),
        }
    }
    let plan = plan.ok_or_else(|| "`check-ledger` requires `--plan ID`".to_string())?;
    let path = root.join(".rheo/ledger").join(format!("{plan}.json"));
    let ledger = crate::ledger_io::read(&path)?;
    let result = match ledger.semantics.as_str() {
        "repair/v1" => crate::repair_ledger::pack()?.verify(&ledger),
        "repair-plan/v1" => rheo_repair::planner::pack()?.verify(&ledger),
        other => Err(format!("unsupported ledger semantics `{other}`")),
    };
    match result {
        Ok(()) => {
            if json {
                println!(
                    "{}",
                    Json::object(vec![
                        ("status", Json::string("valid")),
                        ("plan_id", Json::string(&plan)),
                        ("semantics", Json::string(&ledger.semantics)),
                        ("claim", Json::string(ledger.claim.key())),
                    ])
                    .render()
                );
            } else {
                println!(
                    "ledger: valid {} [{}]",
                    ledger.claim.key(),
                    ledger.semantics
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => {
            if json {
                println!(
                    "{}",
                    Json::object(vec![
                        ("status", Json::string("invalid")),
                        ("plan_id", Json::string(&plan)),
                        ("reason", Json::string(&error)),
                    ])
                    .render()
                );
            } else {
                println!("ledger: invalid ({error})");
            }
            Ok(ExitCode::from(1))
        }
    }
}
