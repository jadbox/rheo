//! Dogfood: judge workspace functions against their own literal-argument
//! `assert_eq!` tests. A violation is the test's own witness.
//!
//! Run: `cargo test -p rheo-reason --test test_contracts -- --nocapture`

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rheo_reason::test_contract::{TestVerdict, check};

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            // A `tests/` fixture may assert a deliberate disagreement; the
            // measurement is over library code.
            if path.file_name().is_some_and(|name| name == "tests") {
                continue;
            }
            collect(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The callee of an `assert_eq!(callee(…)` on one line.
fn callee(line: &str) -> Option<&str> {
    let rest = line.split("assert_eq!(").nth(1)?.trim_start();
    let end = rest.find('(')?;
    let name = rest[..end].trim();
    (!name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_'))
    .then_some(name)
}

#[test]
fn workspace_functions_are_judged_against_their_own_tests() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    collect(&root.join("crates"), &mut files);
    let (mut satisfies, mut violates, mut refused) = (0usize, 0usize, 0usize);
    let mut examples = Vec::new();
    for file in &files {
        let Ok(source) = std::fs::read_to_string(file) else {
            continue;
        };
        let mut seen = BTreeSet::new();
        for line in source.lines() {
            let Some(name) = callee(line) else {
                continue;
            };
            if !seen.insert(name.to_string()) {
                continue;
            }
            match check(&source, name) {
                TestVerdict::Satisfies { checked, .. } => {
                    satisfies += 1;
                    if examples.len() < 5 {
                        examples.push(format!(
                            "{}: {} satisfies {checked} assert(s)",
                            file.display(),
                            name
                        ));
                    }
                }
                TestVerdict::Violates { call, got, want } => {
                    violates += 1;
                    println!(
                        "violation\t{}: {call} = {got}, test expects {want}",
                        file.display()
                    );
                }
                TestVerdict::Refused(_) => refused += 1,
            }
        }
    }
    for example in &examples {
        println!("satisfies: {example}");
    }
    println!("test-contracts: satisfies={satisfies} violates={violates} refused={refused}");
    assert_eq!(violates, 0, "a body disagreed with its own test");
}
