//! Glam's 270 `nonboolean_return` disengagements, run through the checker.
//!
//! The gate for widening the contract fragment to conditional non-bool
//! returns: a law must satisfy rows in `gold/nonboolean-returns.tsv` at
//! precision 1.00 with zero body-swap survivors (each satisfied doc judged
//! against the next function's body). The select-return law satisfies the
//! 15 `step` rows and the delegated-check law the 19 `try_inverse` rows;
//! the other 236 stay refused with this denominator.

use std::path::PathBuf;

fn resolve(cite: &str) -> Option<PathBuf> {
    let cited = cite.rsplit_once(':')?.0;
    let rest = cited.strip_prefix("registry/")?;
    let (crate_name, rel) = rest.split_once('/')?;
    let home = std::env::var("HOME").ok()?;
    let base = std::path::Path::new(&home).join(".cargo/registry/src");
    for entry in std::fs::read_dir(base).ok()? {
        let candidate = entry.ok()?.path().join(crate_name).join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[test]
fn the_nonboolean_returns_stay_disengaged_until_a_gated_law() {
    let text = include_str!("gold/nonboolean-returns.tsv");
    let mut rows = 0usize;
    let mut satisfied = 0usize;
    let mut refused = 0usize;
    let mut violated = 0usize;
    let mut survivors = 0usize;
    for line in text.lines() {
        if line.starts_with('#') || line.starts_with("cite\t") || line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 2 {
            continue;
        }
        let (cite, function) = (fields[0], fields[1]);
        let Some(path) = resolve(cite) else {
            continue;
        };
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Some(located) = rheo_read::contracts::located_in(&path, &source)
            .into_iter()
            .find(|located| located.name == function)
        else {
            continue;
        };
        rows += 1;
        let verdict =
            rheo_reason::contract::check_in_file(&located.doc, &source, function, cite);
        match &verdict {
            rheo_reason::contract::Verdict::Satisfied => satisfied += 1,
            rheo_reason::contract::Verdict::Refused(_) => refused += 1,
            rheo_reason::contract::Verdict::Violated { .. } => violated += 1,
        }
        // Body-swap mutant: the next located function in the same file.
        if matches!(verdict, rheo_reason::contract::Verdict::Satisfied) {
            let located_all = rheo_read::contracts::located_in(&path, &source);
            let at = located_all.iter().position(|one| one.name == function);
            if let Some(at) = at
                && let Some(next) = located_all.get(at + 1)
                && matches!(
                    rheo_reason::contract::check_in_file(
                        &located.doc,
                        &source,
                        &next.name,
                        cite
                    ),
                    rheo_reason::contract::Verdict::Satisfied
                )
            {
                survivors += 1;
            }
        }
    }
    eprintln!(
        "NONBOOLEAN rows={rows} satisfied={satisfied} refused={refused} violated={violated} survivors={survivors}"
    );
    assert!(rows >= 250, "the nonboolean gold has 270 rows, read {rows}");
    assert_eq!(survivors, 0, "a satisfied doc must not survive a body swap");
    assert_eq!(
        satisfied, 34,
        "select (15 step) + delegated-check (19 try_inverse); update with evidence"
    );
}
