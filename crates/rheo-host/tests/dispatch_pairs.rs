//! P8.00 (2026-12-08): real pairs for the composed dispatch shape.
//!
//! The lawful composed form is `returns <then> when <guard>; otherwise
//! <else>`. A real pair needs a callee whose own body supplies both arms and
//! a caller whose guard supplies the condition. This census publishes the
//! available-pair denominator and, for each pair, whether it synthesizes and
//! reads back — nothing is wired.

use rheo_host::docdrift::{operation_graph, report};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `A` and `B` from "`f` returns `A` when `C`; otherwise `B`."
fn arms_of(sentence: &str) -> Option<(String, String)> {
    // A top-level dispatch has exactly one `when` and one `otherwise`, and
    // neither arm nests a statement, a bracket, or a second guard. A long
    // multi-effect sentence that merely contains the words is not a
    // dispatch — the first measurement counted two of those as losses.
    if sentence.matches(" when ").count() != 1 || sentence.matches("otherwise").count() != 1 {
        return None;
    }
    let then = sentence.split(" returns ").nth(1)?;
    let then = then.split(" when ").next()?.trim().trim_matches('`');
    let otherwise = sentence.split("otherwise").nth(1)?.trim();
    let otherwise = otherwise.trim_end_matches('.').trim().trim_matches('`');
    let simple = |arm: &str| {
        !arm.is_empty()
            && arm.len() < 200
            && !arm.contains(';')
            && !arm.contains('[')
            && !arm.contains(']')
            && !arm.contains(" then ")
    };
    if !simple(then) || !simple(otherwise) {
        return None;
    }
    Some((then.to_string(), otherwise.to_string()))
}

fn guard_at(file: &Path, line: usize, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let start: usize = text.lines().take(line - 1).map(|l| l.len() + 1).sum();
    let at = start + text[start..].find(name)?;
    let guard = rheo_rust::core_ast::guard_span(&text, at)?;
    let guard = guard.trim();
    if guard.starts_with("let ")
        || guard.contains(" = ")
        || guard.starts_with("match ")
        || guard.contains(';')
    {
        return None;
    }
    Some(guard.to_string())
}

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn dispatch_pairs() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    // A hermetic caller-condition corpus: six callers place their call in an
    // `if` condition, each callee states both arms. Written per run so the
    // measurement is reproducible (the authored `tmpagent` copy is ignored).
    let fixture = std::env::temp_dir().join(format!("rheo-dispatch-{}", std::process::id()));
    std::fs::create_dir_all(fixture.join("src")).expect("fixture");
    std::fs::write(
        fixture.join("Cargo.toml"),
        "[package]\nname = \"dispatch-fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    let mut source = String::from("//! Caller-condition dispatch fixtures.\n\n");
    for i in 1..=6 {
        source.push_str(&format!(
            "/// The ledger is stale when the cache is absent.\npub fn pick_{i}(x: i32) -> i32 {{\n    if x > {i} {{\n        {i}\n    }} else {{\n        0\n    }}\n}}\n\n"
        ));
        source.push_str(&format!(
            "/// The ledger is stale when the cache is absent.\npub fn use_{i}(y: i32) -> i32 {{\n    if pick_{i}(y) > 0 {{\n        1\n    }} else {{\n        2\n    }}\n}}\n\n"
        ));
    }
    std::fs::write(fixture.join("src/lib.rs"), source).expect("fixture source");
    // The local workspace plus two read-only corpora, so the sample is not
    // four bodies wide.
    let roots: Vec<PathBuf> = [
        fixture.clone(),
        repo.join("crates"),
        repo.join("../dzog3d/crates"),
        repo.join("../dzoglang2d/crates"),
        repo.join("tmpagent"),
    ]
    .into_iter()
    .filter(|root| root.is_dir())
    .collect();
    let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
    let (mut with_arms, mut with_guard, mut composed, mut synthesized, mut readback) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    // Body-side direction: the callee's own two-arm sentence is the
    // dispatch, and the caller supplies only the arms. Measured by its own
    // round trip, with the same signature.
    let (mut body_synth, mut body_readback) = (0usize, 0usize);
    // The promoted engine law: every dispatch body through
    // `dispatch_round_trip` (explain → project → synthesize → explain).
    let (mut law_tried, mut law_holds, mut law_refused) = (0usize, 0usize, 0usize);
    let mut nodes: Vec<rheo_host::docdrift::OperationNode> = Vec::new();
    for root in &roots {
        let drift = report(root);
        nodes.extend(operation_graph(&drift, root, &[]).operations);
    }
    for node in &nodes {
        if node.name.is_empty() {
            continue;
        }
        let file = PathBuf::from(&node.file);
        let text = texts
            .entry(file.clone())
            .or_insert_with(|| std::fs::read_to_string(&file).unwrap_or_default())
            .clone();
        let Some(slice) = rheo_reason::code_source::function_slice(&text, &node.name) else {
            continue;
        };
        let Ok(sentence) = rheo_rust::code_prose::explain_function(slice) else {
            continue;
        };
        let Some((then, otherwise)) = arms_of(&sentence) else {
            continue;
        };
        with_arms += 1;
        law_tried += 1;
        match rheo_rust::dispatch::dispatch_round_trip(&text, &node.name) {
            Ok(verdict) if verdict.holds => law_holds += 1,
            Ok(_) => {}
            Err(_) => law_refused += 1,
        }
        if let Ok(spec) = rheo_reason::spec::project_prose("body", &sentence) {
            let signature = rheo_reason::adapter::declared_signature(slice);
            if let Ok(made) = rheo_rust::spec_rust::synth_with(&spec, signature.as_deref()) {
                body_synth += 1;
                if let Ok(back) = rheo_rust::code_prose::explain_function(&made.source) {
                    if back.trim() == sentence.trim() {
                        body_readback += 1;
                    } else {
                        eprintln!(
                            "DISPATCH-BACK {}:\n  want {sentence}\n  got  {back}",
                            node.name
                        );
                    }
                }
            }
        }
        let Some(caller) = node.callers.first() else {
            continue;
        };
        let Some((cfile, cline)) = caller.cite.rsplit_once(':') else {
            continue;
        };
        let Ok(line) = cline.parse::<usize>() else {
            continue;
        };
        let Some(guard) = guard_at(Path::new(cfile), line, &node.name) else {
            continue;
        };
        with_guard += 1;
        let composed_sentence = format!(
            "`{}` returns `{then}` when `{guard}`; otherwise `{otherwise}`.",
            node.name
        );
        let Ok(spec) = rheo_reason::spec::project_prose("composed", &composed_sentence) else {
            eprintln!("DISPATCH-PROJ {}: {composed_sentence}", node.name);
            continue;
        };
        composed += 1;
        let signature = rheo_reason::adapter::declared_signature(slice);
        let Ok(made) = rheo_rust::spec_rust::synth_with(&spec, signature.as_deref()) else {
            continue;
        };
        synthesized += 1;
        let Ok(back) = rheo_rust::code_prose::explain_function(&made.source) else {
            continue;
        };
        let Ok(back_spec) = rheo_reason::spec::project_prose("back", &back) else {
            continue;
        };
        if back.trim() == composed_sentence.trim() {
            readback += 1;
            continue;
        }
        let forward = rheo_reason::core_ir::compare_laws(
            &rheo_reason::core_ir::laws_from_spec(&spec),
            &rheo_reason::core_ir::laws_from_spec(&back_spec),
            &|_: &str| false,
        );
        if matches!(forward, rheo_reason::core_ir::ClaimComparison::Supported) {
            readback += 1;
        }
    }
    eprintln!(
        "DISPATCH-TOTAL with_arms={with_arms} law_tried={law_tried} law_holds={law_holds} law_refused={law_refused} body_synth={body_synth} body_readback={body_readback} with_guard={with_guard} composed={composed} synthesized={synthesized} readback={readback}"
    );
    assert!(with_arms > 0, "expected two-arm bodies");
}
