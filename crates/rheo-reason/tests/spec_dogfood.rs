//! Dogfood: the spec loop on this repository's own prose.
//!
//! Each row is a real sentence from the repository (plus one declared
//! mechanism as a control). The loop must either synthesize a function that
//! compiles, passes its test, and projects back to the same spec, or refuse
//! with a named reason. A silent wrong synthesis is a failure.

use rheo_reason::spec::{Verdict, compare, project_code_source, project_prose, render_prose};
use rheo_reason::spec_rust::{synth};
use std::path::Path;
use std::process::Command;

const ROWS: [(&str, &str); 5] = [
    (
        "README.md:125",
        "The strict gate turns absence into a failure.",
    ),
    (
        "README.md:123",
        "Tests skip when these resources are absent.",
    ),
    (
        "docs/tasks-archive/2026-11-27-tasks.md:133",
        "The disk floor refuses a repair before it starts when the volume has less free space than the named floor.",
    ),
    (
        "crates/plugin-formalities/src/lib.rs:4",
        "A leading courtesy is stripped before routing.",
    ),
    (
        "control (declared mechanism)",
        "The pump stops when the pressure exceeds the limit.",
    ),
];

#[test]
fn the_spec_loop_faces_the_repositorys_own_prose() {
    let ok = Command::new("rustc").arg("--version").output().is_ok();
    let dir = std::env::temp_dir().join(format!("rheo-dogfood-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let mut exact = 0usize;
    let mut refused = 0usize;
    let mut wrong = 0usize;
    for (index, (source, sentence)) in ROWS.iter().enumerate() {
        let spec = match project_prose(source, sentence) {
            Ok(spec) => spec,
            Err(reason) => {
                refused += 1;
                println!("{source}\trefused(translate)\t{reason}\t{sentence}");
                continue;
            }
        };
        let generated = match synth(&spec) {
            Ok(generated) => generated,
            Err(reason) => {
                refused += 1;
                println!("{source}\trefused(synth)\t{reason}\t{sentence}");
                continue;
            }
        };
        if !ok {
            refused += 1;
            println!("{source}\trefused(no rustc)\t-\t{sentence}");
            continue;
        }
        let file = dir.join(format!("row{index}.rs"));
        let binary = dir.join(format!("row{index}"));
        std::fs::write(&file, &generated.source).expect("write");
        let compiled = Command::new("rustc")
            .args(["--edition", "2024", "--test", "-o"])
            .arg(&binary)
            .arg(&file)
            .output()
            .expect("rustc");
        if !compiled.status.success() {
            refused += 1;
            println!(
                "{source}\trefused(compile)\t{}\t{sentence}",
                String::from_utf8_lossy(&compiled.stderr)
                    .lines()
                    .next()
                    .unwrap_or("-")
            );
            continue;
        }
        let run = Command::new(&binary).output().expect("run");
        if !run.status.success() {
            refused += 1;
            println!("{source}\trefused(test)\t-\t{sentence}");
            continue;
        }
        let code = match project_code_source("generated", &generated.source) {
            Ok(code) => code,
            Err(reason) => {
                refused += 1;
                println!("{source}\trefused(project)\t{reason}\t{sentence}");
                continue;
            }
        };
        match compare(&spec, &code) {
            Verdict::Satisfies => {
                // The code and the prose must also survive the prose projection:
                // render the spec, read it back, and compare again.
                let round_trip = render_prose(&spec)
                    .and_then(|rendered| project_prose("rendered", &rendered))
                    .map(|back| compare(&spec, &back));
                if !matches!(round_trip, Ok(Verdict::Satisfies)) {
                    wrong += 1;
                    println!("{source}\twrong-render\t-\t{sentence}");
                    continue;
                }
                exact += 1;
                println!("{source}\texact\t{}\t{sentence}", generated.name);
            }
            Verdict::Violates(reason) => {
                wrong += 1;
                println!("{source}\twrong\t{reason}\t{sentence}");
            }
            Verdict::Refuses(reason) => {
                refused += 1;
                println!("{source}\trefused(compare)\t{reason}\t{sentence}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!(
        "spec-dogfood: rows={} exact={exact} refused={refused} wrong={wrong}",
        ROWS.len()
    );
    assert!(Path::new(".").exists());
    assert_eq!(wrong, 0, "a dogfood row synthesized a wrong contract");
    assert_eq!(exact + refused, ROWS.len());
}
