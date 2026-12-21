//! P8.00 (2026-12-08): authored flow-supplying regression corpus.
//!
//! Twelve fixtures in which a doc states a condition its own body never
//! tests. Six callers state that condition in their guard (equivalent); six
//! state a different binding or the opposite stance (not equivalent). The
//! Clause IR must ground exactly the six, with negation, subject-swap and
//! caller-swap mutants dead. This is an **authored** corpus: it proves the
//! law, not its prevalence.

use rheo_host::docdrift::{operation_graph, report};
use rheo_reason::clause::{TermPack, from_condition, grounded_by_any};
use std::collections::BTreeMap;

/// (condition clause, handle param, handle type, caller guard, equivalent?)
const CASES: [(&str, &str, &str, &str, bool); 12] = [
    (
        "the cache is present",
        "cache",
        "Option<i32>",
        "cache.is_some()",
        true,
    ),
    (
        "the token is present",
        "token",
        "Option<i32>",
        "token.is_some()",
        true,
    ),
    (
        "the ledger is missing",
        "ledger",
        "Option<i32>",
        "ledger.is_none()",
        true,
    ),
    (
        "the index has entries",
        "index",
        "Vec<i32>",
        "!index.is_empty()",
        true,
    ),
    (
        "the policy is provided",
        "policy",
        "Option<i32>",
        "policy.is_some()",
        true,
    ),
    (
        "the sources are present",
        "sources",
        "Option<i32>",
        "sources.is_some()",
        true,
    ),
    (
        "the cache is present",
        "cache",
        "Option<i32>",
        "policy.is_some()",
        false,
    ),
    (
        "the token is present",
        "token",
        "Option<i32>",
        "token.is_none()",
        false,
    ),
    (
        "the ledger is missing",
        "ledger",
        "Option<i32>",
        "ledger.is_some()",
        false,
    ),
    (
        "the index has entries",
        "index",
        "Vec<i32>",
        "index.is_empty()",
        false,
    ),
    (
        "the policy is provided",
        "policy",
        "Option<i32>",
        "other.is_some()",
        false,
    ),
    (
        "the sources are present",
        "sources",
        "Option<i32>",
        "sources.is_none()",
        false,
    ),
];

fn fixture_source() -> String {
    let mut source = String::from("//! Authored flow-supplying fixtures.\n\n");
    for (index, (condition, param, ty, guard, _)) in CASES.iter().enumerate() {
        let i = index + 1;
        source.push_str(&format!(
            "/// The handle is ready when {condition}.\npub fn handle_{i}({param}: {ty}) -> i32 {{\n    {i}\n}}\n\n"
        ));
        source.push_str(&format!(
            "pub fn use_{i}({param}: {ty}, policy: Option<i32>, other: Option<i32>) -> i32 {{\n    if {guard} {{\n        handle_{i}({param})\n    }} else {{\n        0\n    }}\n}}\n\n"
        ));
    }
    source
}

#[test]
fn authored_flow_corpus_passes_the_clause_ir_gate() {
    let dir = std::env::temp_dir().join(format!("rheo-flow-regression-{}", std::process::id()));
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("fixture");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"flow-regression\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    std::fs::write(src.join("lib.rs"), fixture_source()).expect("fixture source");
    let drift = report(&dir);
    let graph = operation_graph(&drift, &dir, &[]);
    let pack = TermPack::default();
    let (mut tp, mut fp, mut fn_, mut tn) = (0usize, 0usize, 0usize, 0usize);
    let (mut neg_dead, mut swap_dead, mut caller_dead, mut mutant_total) =
        (0usize, 0usize, 0usize, 0usize);
    let mut texts: BTreeMap<std::path::PathBuf, String> = BTreeMap::new();
    for doc in drift.candidate_docs() {
        let Some(node) = graph.node_for_cite(&doc.cite) else {
            continue;
        };
        let file = std::path::PathBuf::from(&node.file);
        let text = texts
            .entry(file.clone())
            .or_insert_with(|| std::fs::read_to_string(&file).unwrap_or_default())
            .clone();
        let Some(slice) = rheo_reason::code_source::function_slice(&text, &node.name) else {
            continue;
        };
        let index: usize = node
            .name
            .rsplit('_')
            .next()
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let Some(case) = index.checked_sub(1).and_then(|i| CASES.get(i)) else {
            continue;
        };
        let condition = case.0;
        let truth = case.4;
        let clause = from_condition(condition);
        let own_lines: Vec<&str> = slice.lines().collect();
        let own = grounded_by_any(&clause, &own_lines, &pack);
        let mut flow: Vec<&str> = own_lines.clone();
        let mut caller_lines: Vec<String> = Vec::new();
        for caller in node.callers.iter().take(4) {
            if let Some((cfile, cline)) = caller.cite.rsplit_once(':')
                && let Ok(cline) = cline.parse::<usize>()
                && let Ok(ctext) = std::fs::read_to_string(cfile)
            {
                let start: usize = ctext.lines().take(cline - 1).map(|l| l.len() + 1).sum();
                if let Some(at) = ctext[start..].find(&node.name)
                    && let Some(guard) =
                        rheo_rust::core_ast::enclosing_condition(&ctext, start + at)
                {
                    let guard = guard.trim();
                    if !guard.starts_with("let ") && !guard.contains(';') {
                        caller_lines.push(guard.to_string());
                    }
                }
            }
        }
        for line in &caller_lines {
            flow.push(line);
        }
        let relational = grounded_by_any(&clause, &flow, &pack);
        assert!(!own, "the fixture body must not state the condition");
        match (relational, truth) {
            (true, true) => tp += 1,
            (true, false) => {
                fp += 1;
                eprintln!("FP case={index} cond={condition:?} guards={caller_lines:?}");
            }
            (false, true) => {
                fn_ += 1;
                eprintln!("FN case={index} cond={condition:?} guards={caller_lines:?}");
            }
            (false, false) => tn += 1,
        }
        if relational {
            mutant_total += 3;
            let negated = from_condition(&format!("not {condition}"));
            neg_dead += (!grounded_by_any(&negated, &flow, &pack)) as usize;
            let stripped: String = condition
                .split_whitespace()
                .map(|word| if word.len() >= 4 { "zzz" } else { word })
                .collect::<Vec<_>>()
                .join(" ");
            swap_dead += (!grounded_by_any(&from_condition(&stripped), &flow, &pack)) as usize;
            caller_dead += (!grounded_by_any(&clause, &own_lines, &pack)) as usize;
        }
    }
    std::fs::remove_dir_all(&dir).ok();
    let precision = if tp + fp == 0 {
        0.0
    } else {
        tp as f64 / (tp + fp) as f64
    };
    let recall = if tp + fn_ == 0 {
        0.0
    } else {
        tp as f64 / (tp + fn_) as f64
    };
    eprintln!(
        "FLOWGATE tp={tp} fp={fp} fn={fn_} tn={tn} precision={precision:.2} recall={recall:.2} mutants neg={neg_dead} swap={swap_dead} caller={caller_dead} of {mutant_total}"
    );
    assert!(
        precision >= 0.9 && recall >= 0.9,
        "the gate requires 90/90: {precision:.2}/{recall:.2}"
    );
    assert_eq!(
        neg_dead + swap_dead + caller_dead,
        mutant_total,
        "every mutant must die"
    );
    assert!(mutant_total >= 18, "six equivalents × three mutants");
}
