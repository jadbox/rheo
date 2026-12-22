//! `rheo demo <DIR>` — one command, six acts, one ledger.
//!
//! The pinned repo names its target in `demo.json`: the file, the function,
//! the goal, and one generation request. The demo runs the shipped binary for
//! each act, so the ledger is the real CLI surface, not a second implementation.

use std::path::Path;
use std::process::{Command, ExitCode};

struct Act {
    name: &'static str,
    status: String,
    detail: String,
    cite: String,
}

impl Act {
    fn line(&self) -> String {
        format!(
            "{}: {} — {} [{}]",
            self.name, self.status, self.detail, self.cite
        )
    }

    fn supported(&self) -> bool {
        !self.status.is_empty() && !self.detail.is_empty() && !self.cite.is_empty()
    }
}

pub(crate) fn demo_command(args: &[String]) -> Result<ExitCode, String> {
    let mut dir: Option<String> = None;
    let mut as_json = false;
    for arg in args {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("usage: rheo demo <DIR> [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => as_json = true,
            other if other.starts_with('-') => {
                return Err(format!("demo: unknown argument `{other}`"));
            }
            other => dir = Some(other.to_string()),
        }
    }
    let dir = dir.ok_or("demo: <DIR> is required")?;
    run_operation(&dir, as_json)
}

pub(crate) fn run_operation(dir: &str, as_json: bool) -> Result<ExitCode, String> {
    // The child runs with `current_dir(root)`; `--root` must be absolute or it
    // resolves against that dir a second time.
    let absolute = std::fs::canonicalize(dir)
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| dir.to_string());
    let root = Path::new(&absolute);
    let manifest = root.join("demo.json");
    let text = std::fs::read_to_string(&manifest)
        .map_err(|error| format!("demo: {}: {error}", manifest.display()))?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| format!("demo: {}: {error}", manifest.display()))?;
    let file = value
        .get("file")
        .and_then(|value| value.as_str())
        .ok_or("demo.json: missing `file`")?;
    let function = value
        .get("function")
        .and_then(|value| value.as_str())
        .ok_or("demo.json: missing `function`")?;
    let goal = value
        .get("goal")
        .and_then(|value| value.as_str())
        .ok_or("demo.json: missing `goal`")?;
    let generate = value
        .get("generate")
        .and_then(|value| value.as_str())
        .ok_or("demo.json: missing `generate`")?;
    let exe = std::env::current_exe().map_err(|error| format!("demo: {error}"))?;
    let run = |args: &[&str]| -> (bool, String) {
        match Command::new(&exe).args(args).current_dir(root).output() {
            Ok(output) => {
                let mut text = String::from_utf8_lossy(&output.stdout).to_string();
                text.push_str(&String::from_utf8_lossy(&output.stderr));
                (output.status.success(), text)
            }
            Err(error) => (false, format!("demo: {error}")),
        }
    };
    let first = |text: &str, needle: &str| -> String {
        text.lines()
            .find(|line| line.contains(needle))
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let mut acts = Vec::new();

    // Observe and summarize share the read-only report: the bodies are the
    // observation, the contract ledger is the essential form.
    let (report_ok, report) = run(&["ask", "-p", "report ."]);
    let bodies = first(&report, "bodies:");
    acts.push(Act {
        name: "observe",
        status: if report_ok && !bodies.is_empty() {
            "ok".to_string()
        } else {
            "refused".to_string()
        },
        detail: if bodies.is_empty() {
            first(&report, "rheo:")
        } else {
            bodies
        },
        cite: file.to_string(),
    });
    let contracts = first(&report, "contracts:");
    acts.push(Act {
        name: "summarize",
        status: if contracts.is_empty() {
            "refused".to_string()
        } else {
            "ok".to_string()
        },
        detail: if contracts.is_empty() {
            first(&report, "rheo:")
        } else {
            contracts
        },
        cite: file.to_string(),
    });

    // Verify: the goal/change comparison is the finding.
    let target = format!("{file}:{function}");
    let (_, verify) = run(&["receipt", "--assess", &target, "--goal", goal]);
    let goal_line = first(&verify, "goal:");
    let status = if goal_line.contains("finding") {
        "finding"
    } else if goal_line.contains("proved") {
        "proved"
    } else if goal_line.contains("refused") {
        "refused"
    } else {
        "unknown"
    };
    acts.push(Act {
        name: "verify",
        status: status.to_string(),
        detail: goal_line,
        cite: target.clone(),
    });

    // Compact: the local simplify is read-only; it either rewrites or says
    // the body is already canonical.
    let simplify = format!("simplify {file}");
    let (compact_ok, compact) = run(&["ask", "-p", &simplify]);
    let compact_line = if compact.contains("already canonical") {
        first(&compact, "already canonical")
    } else {
        first(&compact, "---")
    };
    let status = if compact.contains("already canonical") {
        "canonical"
    } else if compact_ok {
        "cut"
    } else {
        "refused"
    };
    acts.push(Act {
        name: "compact",
        status: status.to_string(),
        detail: if compact_line.is_empty() {
            first(&compact, "rheo:")
        } else {
            compact_line
        },
        cite: file.to_string(),
    });

    // Heal: the write path runs the crate suite and restores on red.
    let (_, heal) = run(&["heal", &target, "--goal", goal, "--write"]);
    // The preview prints `heal: preview` first; the result is the later line.
    let heal_line = [
        "heal: admitted",
        "heal: restored",
        "heal: refused",
        "heal: none",
    ]
    .iter()
    .find_map(|needle| heal.lines().find(|line| line.contains(needle)))
    .unwrap_or("")
    .trim()
    .to_string();
    let receipt_line = first(&heal, "receipt:");
    let status = if heal_line.contains("admitted") {
        "admitted"
    } else if heal_line.contains("restored") {
        "restored"
    } else if heal_line.contains("refused") {
        "refused"
    } else if heal_line.contains("none") {
        "none"
    } else {
        "unknown"
    };
    let detail = if receipt_line.is_empty() {
        heal_line
    } else {
        format!("{heal_line}; {receipt_line}")
    };
    acts.push(Act {
        name: "heal",
        status: status.to_string(),
        detail,
        cite: target.clone(),
    });

    // Generate: the codegen add writes the function and its test, then runs
    // the crate suite.
    let (generate_ok, generated) = run(&["-y", "--root", absolute.as_str(), "-p", generate]);
    let edited = first(&generated, "edited");
    let verify_line = first(&generated, "verify: behavior");
    let status = if generate_ok && !edited.is_empty() {
        "ok"
    } else {
        "refused"
    };
    let detail = if verify_line.is_empty() {
        edited
    } else {
        format!("{edited}; {verify_line}")
    };
    acts.push(Act {
        name: "generate",
        status: status.to_string(),
        detail,
        cite: file.to_string(),
    });

    let unsupported = acts.iter().filter(|act| !act.supported()).count();
    let passed = acts
        .iter()
        .filter(|act| act.status != "refused" && act.status != "unknown")
        .count();
    if as_json {
        crate::json_out::print(
            serde_json::json!({
                "demo": root,
                "acts": acts.iter().map(|act| serde_json::json!({
                    "name": act.name,
                    "status": act.status,
                    "detail": act.detail,
                    "cite": act.cite,
                })).collect::<Vec<_>>(),
                "unsupported": unsupported,
                "acts_ok": passed,
            }),
            root,
        )
        .map_err(|error| format!("demo: {error}"))?;
    } else {
        println!("demo: {}", root.display());
        for act in &acts {
            println!("{}", act.line());
        }
        println!("unsupported: {unsupported}");
        let summary: Vec<String> = acts
            .iter()
            .map(|act| format!("{}={}", act.name, act.status))
            .collect();
        println!("acts: {passed}/6 ({})", summary.join(", "));
    }
    Ok(if unsupported == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}
