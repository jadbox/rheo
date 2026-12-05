//! S2.4: abductive inquiry over a closed .rhl pack. Read-only.
//!
//!   rheo-abduce --base facts.rhl --query h(a) --assume q(a) [--assume q(b) ...]

use rheo_reason::{Abduction, GroundAtom, abduce, evaluate, parse_atom, parse_program};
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
            other => return Err(format!("unknown option {other}")),
        }
    }
    let base = base.ok_or("--base is required")?;
    let query = ground(&query.ok_or("--query is required")?)?;
    let knowledge = evaluate(&parse_program(&read(&base)?).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    match abduce(&knowledge, &query, &candidates)? {
        Abduction::AlreadyProven { tier } => {
            println!("abduction: already proven tier={tier:?}");
        }
        Abduction::Refused { reason } => println!("abduction: refused {reason}"),
        Abduction::Found {
            missing,
            consequence,
            shared,
        } => println!(
            "abduction: found missing={} consequence={consequence:?} shared={shared}",
            missing.key()
        ),
        Abduction::NoSinglePremise { tried } => {
            println!("abduction: no single premise tried={tried}");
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
