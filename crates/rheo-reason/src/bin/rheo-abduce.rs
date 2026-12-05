//! S2.4: abductive inquiry and the associativity probe over a closed .rhl pack.
//!
//!   rheo-abduce --base facts.rhl --query h(a) --assume q(a) [--assume q(b)] [--max 2]
//!   rheo-abduce --probe add|sub|max

use rheo_reason::{
    Abduction, GroundAtom, PROBE_SAMPLES, Probe, abduce_set, evaluate, parse_atom, parse_program,
    probe_associativity,
};
use std::collections::BTreeMap;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rheo-abduce: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut base = None;
    let mut query = None;
    let mut candidates = Vec::new();
    let mut depth = 1usize;
    let mut probe = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--base" => {
                base = args.get(index + 1).cloned();
                index += 2;
            }
            "--query" => {
                query = args.get(index + 1).cloned();
                index += 2;
            }
            "--assume" => {
                if let Some(value) = args.get(index + 1) {
                    candidates.push(ground(value)?);
                }
                index += 2;
            }
            "--max" => {
                depth = args
                    .get(index + 1)
                    .and_then(|value| value.parse().ok())
                    .ok_or("--max is an integer")?;
                index += 2;
            }
            "--probe" => {
                probe = args.get(index + 1).cloned();
                index += 2;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    if let Some(name) = probe {
        let op: fn(f64, f64) -> f64 = match name.as_str() {
            "add" => |a, b| a + b,
            "sub" => |a, b| a - b,
            "max" => f64::max,
            other => return Err(format!("unknown probe {other}")),
        };
        match probe_associativity(op, &PROBE_SAMPLES) {
            Probe::Holds { cases } => println!("probe: {name} holds cases={cases}"),
            Probe::Falsified { left, right, third } => {
                println!("probe: {name} falsified a={left} b={right} c={third}");
            }
        }
        return Ok(());
    }
    let base = base.ok_or("--base is required")?;
    let query = ground(&query.ok_or("--query is required")?)?;
    let knowledge = evaluate(&parse_program(&read(&base)?).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    match abduce_set(&knowledge, &query, &candidates, depth)? {
        Abduction::AlreadyProven { tier } => {
            println!("abduction: already proven tier={tier:?}");
        }
        Abduction::Refused { reason } => println!("abduction: refused {reason}"),
        Abduction::Found {
            missing,
            consequence,
            shared,
        } => {
            let names: Vec<String> = missing.iter().map(GroundAtom::key).collect();
            println!(
                "abduction: found missing=[{}] consequence={consequence:?} shared={shared}",
                names.join(", ")
            );
        }
        Abduction::NoPremiseSet { tried, depth } => {
            println!("abduction: no premise set tried={tried} depth={depth}");
        }
    }
    Ok(())
}

fn ground(source: &str) -> Result<GroundAtom, String> {
    let atom = parse_atom(source).map_err(|error| error.to_string())?;
    rheo_reason::ground(&atom, &BTreeMap::new()).ok_or_else(|| format!("{source} is not ground"))
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
}
