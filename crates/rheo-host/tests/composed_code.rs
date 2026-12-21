//! P8.00: a new reasoning mechanism at the code level (measured 2026-12-08).
//!
//! Compose a caller's guard with the callee's returned predicate into one
//! sentence, project it to a `Spec`, synthesize a body, and read the body
//! back; the keys must match for the composition to be a law. The census
//! publishes every stage, so a refusal names the stage it failed at.

use rheo_host::docdrift::{operation_graph, report};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn guard_at(file: &Path, line: usize, name: &str) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let start: usize = text.lines().take(line - 1).map(|l| l.len() + 1).sum();
    let at = start + text[start..].find(name)?;
    rheo_rust::core_ast::guard_span(&text, at)
}

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn caller_guard_and_callee_contract_compose() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let drift = report(&root);
    let graph = operation_graph(&drift, &root, &[]);
    let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
    let (mut tried, mut projected, mut synthesized, mut readback) =
        (0usize, 0usize, 0usize, 0usize);
    let mut failures: Vec<String> = Vec::new();
    for node in &graph.operations {
        if tried >= 20 {
            break;
        }
        if node.name.is_empty() || node.callers.is_empty() {
            continue;
        }
        let file = PathBuf::from(&node.file);
        let text = texts
            .entry(file.clone())
            .or_insert_with(|| std::fs::read_to_string(&file).unwrap_or_default())
            .clone();
        let Some((body_pred, _)) = rheo_reason::contract::returned_predicate(&text, &node.name)
        else {
            continue;
        };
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
        // A `let` or an assignment is a statement, not a condition; only a
        // condition can be composed as a guard.
        let guard = guard.trim().to_string();
        if guard.starts_with("let ") || guard.contains(" = ") || guard.starts_with("match ") {
            continue;
        }
        tried += 1;
        // A guarded return is a *dispatch*: the engine's law requires the
        // `otherwise` arm, so this census measures the else-less form and
        // records the refusal rather than pretending it is composable.
        let sentence = format!("returns {} when {guard}", body_pred.trim());
        let Ok(spec) = rheo_reason::spec::project_prose("composed", &sentence) else {
            failures.push(format!("{}: `{sentence}` does not project", node.id));
            continue;
        };
        projected += 1;
        let signature = rheo_reason::adapter::declared_signature(
            rheo_reason::code_source::function_slice(&text, &node.name).unwrap_or_default(),
        );
        let Ok(made) = rheo_rust::spec_rust::synth_with(&spec, signature.as_deref()) else {
            failures.push(format!("{}: does not synthesize", node.id));
            continue;
        };
        synthesized += 1;
        // Read the emitted body back into a spec and compare the law sets.
        let Ok(explained) = rheo_rust::code_prose::explain_function(&made.source) else {
            failures.push(format!("{}: emitted body does not explain", node.id));
            continue;
        };
        let Ok(back) = rheo_reason::spec::project_prose("back", &explained) else {
            failures.push(format!("{}: explanation does not project", node.id));
            continue;
        };
        let is_verb = |_: &str| false;
        let forward = rheo_reason::core_ir::compare_laws(
            &rheo_reason::core_ir::laws_from_spec(&spec),
            &rheo_reason::core_ir::laws_from_spec(&back),
            &is_verb,
        );
        if matches!(forward, rheo_reason::core_ir::ClaimComparison::Supported) {
            readback += 1;
        } else {
            failures.push(format!("{}: read-back differs", node.id));
        }
    }
    for failure in failures.iter().take(8) {
        eprintln!("COMPOSE-REFUSED {failure}");
    }
    eprintln!(
        "COMPOSE-TOTAL tried={tried} projected={projected} synthesized={synthesized} readback={readback} (else-less form; the dispatch form is pinned in crates/rheo-rust/tests/composed_dispatch.rs)"
    );
    assert!(tried > 0, "expected callers with guards and predicates");
}
