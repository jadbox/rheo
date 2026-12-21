//! P9.1 (2026-12-08): normalization — fold every program to its canonical
//! spec form. For each documented function: explain → project → synthesize
//! (with its declared signature) → explain again. Identical read-back makes
//! the synthesized body the same program in canonical form; *simpler* counts
//! strictly fewer lines. Nothing is replaced: this is the denominator.

use std::collections::BTreeMap;

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn normalization_census() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let located = rheo_read::contracts::locate(&root);
    let (mut bodies, mut explained, mut projected, mut synthesized, mut readback) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    // Covering-test evidence: any test-region mention of the fn name.
    let mut test_text = String::new();
    for path in rheo_read::contracts::rust_files(&root) {
        let in_tests = path.components().any(|c| c.as_os_str() == "tests");
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if in_tests {
                test_text.push_str(&raw);
            } else if let Some(at) = raw.find("#[cfg(test)]") {
                test_text.push_str(&raw[at..]);
            }
        }
    }
    let mut candidates: Vec<(String, usize, usize, bool)> = Vec::new();
    let (mut identical, mut simpler, mut longer) = (0usize, 0usize, 0usize);
    let (mut char_simpler, mut char_longer) = (0usize, 0usize);
    let (mut stmt_simpler, mut stmt_same, mut stmt_more) = (0usize, 0usize, 0usize);
    let mut refusals: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut samples: Vec<String> = Vec::new();
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    for item in &located {
        let text = texts
            .entry(item.path.clone())
            .or_insert_with(|| std::fs::read_to_string(&item.path).unwrap_or_default())
            .clone();
        let Some(slice) = rheo_reason::code_source::function_slice(&text, &item.name) else {
            continue;
        };
        bodies += 1;
        let Ok(sentence) = rheo_rust::code_prose::explain_function(slice) else {
            *refusals.entry("does not explain").or_default() += 1;
            continue;
        };
        explained += 1;
        let Ok(spec) = rheo_reason::spec::project_prose("body", &sentence) else {
            *refusals.entry("does not project").or_default() += 1;
            continue;
        };
        projected += 1;
        let signature = rheo_reason::adapter::declared_signature(slice);
        let Ok(made) = rheo_rust::spec_rust::synth_with(&spec, signature.as_deref()) else {
            *refusals.entry("does not synthesize").or_default() += 1;
            continue;
        };
        synthesized += 1;
        let Ok(back) = rheo_rust::code_prose::explain_function(&made.source) else {
            *refusals.entry("emitted body does not explain").or_default() += 1;
            continue;
        };
        if back.trim() != sentence.trim() {
            *refusals.entry("read-back differs").or_default() += 1;
            continue;
        }
        readback += 1;
        let before = slice.lines().count();
        let after = made.source.lines().count();
        if made.source.len() < slice.len() {
            char_simpler += 1;
        } else if made.source.len() > slice.len() {
            char_longer += 1;
        }
        // Semantic size: statement count, not formatting.
        let before_stmts = slice.matches(';').count();
        let after_stmts = made.source.matches(';').count();
        if after_stmts < before_stmts {
            stmt_simpler += 1;
            candidates.push((
                format!("{}::{}", item.path.display(), item.name),
                before_stmts,
                after_stmts,
                test_text.contains(&format!("{}(", item.name)) || test_text.contains(&item.name),
            ));
        } else if after_stmts > before_stmts {
            stmt_more += 1;
        } else {
            stmt_same += 1;
        }
        if after < before {
            simpler += 1;
            if samples.len() < 10 {
                samples.push(format!(
                    "SIMPLER {} {}:{} {} -> {} lines: {}",
                    item.path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default(),
                    item.fn_cite,
                    item.name,
                    before,
                    after,
                    sentence.chars().take(90).collect::<String>()
                ));
            }
        } else if after > before {
            longer += 1;
        } else {
            identical += 1;
        }
    }
    for sample in &samples {
        eprintln!("NORM-{sample}");
    }
    for (name, before, after, covered) in candidates.iter().take(20) {
        eprintln!("CANDIDATE {name} stmts {before}->{after} covered={covered}");
    }
    let covered = candidates
        .iter()
        .filter(|(_, _, _, covered)| *covered)
        .count();
    eprintln!(
        "CANDIDATES total={} covered={covered} uncovered={}",
        candidates.len(),
        candidates.len() - covered
    );
    eprintln!("NORM-REFUSALS {refusals:?}");
    eprintln!(
        "NORM-TOTAL bodies={bodies} explained={explained} projected={projected} synthesized={synthesized} readback={readback} identical={identical} simpler_lines={simpler} longer_lines={longer} simpler_chars={char_simpler} longer_chars={char_longer} simpler_stmts={stmt_simpler} same_stmts={stmt_same} more_stmts={stmt_more}"
    );
    assert!(bodies > 0, "expected documented functions");
}
