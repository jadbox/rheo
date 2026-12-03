//! Oracle-backed repair planner command.

use plugin_api::SandboxPolicy;
use rheo_repair::planner::{Request, search};
use rheo_repair::provider::CompilerProvider;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut root = PathBuf::from(".");
    let mut repro = "cargo check".to_string();
    let mut diagnostics = "cargo check --message-format=json".to_string();
    let mut suite: Option<String> = None;
    let mut max_depth = 3usize;
    let mut sandbox = SandboxPolicy::Bwrap;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                root = PathBuf::from(args.get(index + 1).map(String::as_str).unwrap_or(""));
                index += 2;
            }
            "--repro" => {
                repro = args.get(index + 1).cloned().unwrap_or_default();
                index += 2;
            }
            "--diagnostics" => {
                diagnostics = args.get(index + 1).cloned().unwrap_or_default();
                index += 2;
            }
            "--suite" => {
                suite = Some(args.get(index + 1).cloned().unwrap_or_default());
                index += 2;
            }
            "--max-depth" => {
                max_depth = args
                    .get(index + 1)
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(3);
                index += 2;
            }
            "--allow-unsandboxed" => {
                sandbox = SandboxPolicy::None;
                index += 1;
            }
            "-h" | "--help" => {
                println!(
                    "usage: rheo-repair --root DIR [--repro CMD] [--suite CMD] [--diagnostics CMD] [--max-depth N] [--allow-unsandboxed]"
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument `{other}`");
                return ExitCode::from(2);
            }
        }
    }
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("{}: {error}", root.display());
            return ExitCode::from(2);
        }
    };
    let provider = CompilerProvider {
        command: diagnostics,
        sandbox,
    };
    let request = Request {
        root: &root,
        repro: &repro,
        provider: &provider,
        suite: suite.as_deref(),
        sandbox,
        frozen: &[],
        max_depth,
    };
    match search(&request) {
        Ok(Some(plan)) => {
            for (index, step) in plan.steps.iter().enumerate() {
                println!("{}. {}  [{}]", index + 1, step.diagnostic, step.span());
            }
            println!("ledger: {}", plan.ledger.claim.key());
            ExitCode::SUCCESS
        }
        Ok(None) => {
            println!("unknown: no multi-step repair within depth {max_depth}");
            ExitCode::from(1)
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
