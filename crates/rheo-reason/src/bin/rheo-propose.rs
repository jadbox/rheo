//! S2.3: propose a candidate rule, or factor a declared set, over a closed
//! `.rhl` pack. Read-only: a proposal is never admitted.
//!
//!   rheo-propose --base facts.rhl --rule candidate.rhl
//!   rheo-propose --base facts.rhl --factor def:mammal:animal

use rheo_reason::{RuleProposal, evaluate, factor, parse_program, rederive};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rheo-propose: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut base = None;
    let mut rule = None;
    let mut factor_spec = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--base" => {
                base = args.get(index + 1).cloned();
                index += 2;
            }
            "--rule" => {
                rule = args.get(index + 1).cloned();
                index += 2;
            }
            "--factor" => {
                factor_spec = args.get(index + 1).cloned();
                index += 2;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    let base = base.ok_or("--base is required")?;
    let knowledge = evaluate(&parse_program(&read(&base)?).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if let Some(spec) = factor_spec {
        let parts: Vec<&str> = spec.split(':').collect();
        let [head, value, members] = parts.as_slice() else {
            return Err("--factor is head:value:members".to_string());
        };
        let factorization = factor(&knowledge, head, value, members)?;
        if factorization.is_lossless() {
            let rederived = rederive(&factorization)?;
            println!(
                "factor: lossless table={} covered={} rederived={}",
                factorization.table.len(),
                factorization.covered,
                rederived.len()
            );
        } else {
            println!(
                "factor: refused table={} covered={} refusals={}",
                factorization.table.len(),
                factorization.covered,
                factorization.refusals.len()
            );
            for refusal in &factorization.refusals {
                println!("  refusal: {}", refusal.key());
            }
        }
        return Ok(());
    }
    let rule_path = rule.ok_or("--rule or --factor is required")?;
    let candidate = parse_program(&read(&rule_path)?).map_err(|e| e.to_string())?;
    let candidate = candidate.rules.first().ok_or("the candidate has no rule")?;
    match knowledge.propose_rule(candidate)? {
        RuleProposal::Consistent { support } => {
            println!("proposal: consistent support={support} (hypothesized, not admitted)");
        }
        RuleProposal::Rejected { counterexample } => {
            println!("proposal: rejected counterexample={}", counterexample.key());
        }
        RuleProposal::Unattested { support, unknown } => {
            println!("proposal: unattested support={support} unknown={}", unknown.len());
            for atom in &unknown {
                println!("  unknown: {}", atom.key());
            }
        }
        RuleProposal::Vacuous => println!("proposal: vacuous (no attested member)"),
    }
    Ok(())
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
}

