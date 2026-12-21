//! Test-driven edit search on one function.
//!
//! `rheo-repair-search --file <path> --fn <name> --dir <crate> --test "<cmd>"`
//!
//! The witness is the command: each candidate edit is written and the test is
//! run. The first green edit is kept; a search with no green candidate restores
//! the file and exits 1 (a named refusal, never a guess).

use std::path::PathBuf;
use std::process::Command;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|value| value == name)
        .and_then(|at| args.get(at + 1))
        .cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = PathBuf::from(arg(&args, "--file").expect("--file"));
    let name = arg(&args, "--fn").expect("--fn");
    let dir = PathBuf::from(arg(&args, "--dir").expect("--dir"));
    let test = arg(&args, "--test").expect("--test");
    let source = std::fs::read_to_string(&file).expect("the file reads");

    let mut tried = 0usize;
    let found = rheo_host::repair::search(&source, &name, |candidate| {
        tried += 1;
        std::fs::write(&file, candidate).expect("the candidate writes");
        let ok = Command::new("sh")
            .args(["-c", &test])
            .current_dir(&dir)
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false);
        eprintln!("  candidate {tried}: {}", if ok { "green" } else { "red" });
        ok
    });
    match found {
        Ok(found) => {
            std::fs::write(&file, &found.source).expect("the repair writes");
            println!(
                "repaired: {} after {} run(s) of {} candidates",
                found.label, tried, found.tried
            );
        }
        Err(refusal) => {
            std::fs::write(&file, &source).expect("the original restores");
            println!("refused: {refusal:?}");
            std::process::exit(1);
        }
    }
}
