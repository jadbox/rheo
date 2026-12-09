//! The derived-contract census: how much of an operation's law the body states.
//!
//! The doc-side wall is that 80–89% of docs state no contract. This harness
//! measures the other direction: `contract::derived_contract` reads the body's
//! own return law (candidate tier, cited), and `doc_matches_derived` compares it
//! with the doc's stated facts through the organ's one comparator. A comparison
//! only becomes a verdict when it survives the doc-swap mutant (the same doc
//! against the next operation's body) and the body-swap mutant (a flipped
//! comparison in the body).
//!
//! Run with `RHEO_BODY_CONTRACT_DIR=<crate src> cargo test -p rheo-read --test
//! body_contract -- --ignored --nocapture`.

use std::path::{Path, PathBuf};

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

fn flip_comparison(condition: &str) -> Option<String> {
    for (from, to) in [
        (" <= ", " > "),
        (" >= ", " < "),
        (" == ", " != "),
        (" != ", " == "),
        (" < ", " > "),
        (" > ", " < "),
    ] {
        if condition.contains(from) {
            return Some(condition.replacen(from, to, 1));
        }
    }
    None
}

#[test]
#[ignore]
fn the_derived_contract_census() {
    let Ok(dir) = std::env::var("RHEO_BODY_CONTRACT_DIR") else {
        eprintln!("BODY_CONTRACT no RHEO_BODY_CONTRACT_DIR");
        return;
    };
    let mut documented = 0usize;
    let mut derived = 0usize;
    let mut decided = 0usize;
    let mut agrees = 0usize;
    let mut doc_swaps = 0usize;
    let mut body_swaps = 0usize;
    let mut causes: std::collections::BTreeMap<&'static str, usize> =
        std::collections::BTreeMap::new();
    let mut samples: Vec<String> = Vec::new();
    for path in rheo_read::contracts::rust_files(Path::new(&dir)) {
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let located = rheo_read::contracts::located_in(&path, &source);
        for (index, one) in located.iter().enumerate() {
            documented += 1;
            let contract = match rheo_reason::contract::derived_contract_cause(&source, &one.name)
            {
                Ok(contract) => contract,
                Err(cause) => {
                    *causes.entry(cause).or_insert(0usize) += 1;
                    continue;
                }
            };
            derived += 1;
            if samples.len() < 5 && rheo_reason::contract::doc_matches_derived(
                &one.doc,
                &source,
                &one.name,
            )
            .is_none()
            {
                samples.push(format!(
                    "{}:{} {} -> {}",
                    path.display(),
                    one.fn_cite.rsplit(':').next().unwrap_or("0"),
                    one.name,
                    rheo_reason::contract::derived_sentence(&contract)
                ));
            }
            let Some(verdict) =
                rheo_reason::contract::doc_matches_derived(&one.doc, &source, &one.name)
            else {
                continue;
            };
            decided += 1;
            if !verdict {
                continue;
            }
            agrees += 1;
            // Doc-swap: the same doc against the next operation's body.
            if let Some(next) = located.get(index + 1)
                && matches!(
                    rheo_reason::contract::doc_matches_derived(&one.doc, &source, &next.name),
                    Some(true)
                )
            {
                doc_swaps += 1;
            }
            // Body-swap: a flipped comparison in the derived condition must
            // stop the agreement (the comparator reads the condition).
            if let Some(flipped) = flip_comparison(&contract.condition)
                && rheo_reason::contract::condition_agrees(&one.doc, &flipped)
            {
                body_swaps += 1;
            }
        }
    }
    eprintln!(
        "BODY_CONTRACT dir={dir} documented={documented} derived={derived} decided={decided} agrees={agrees} doc_swap_survivors={doc_swaps} body_swap_survivors={body_swaps}"
    );
    for (cause, count) in &causes {
        eprintln!("  refused {cause}={count}");
    }
    for sample in &samples {
        eprintln!("  spec {sample}");
    }
    assert!(documented > 0, "the census read no documented operations");
}
