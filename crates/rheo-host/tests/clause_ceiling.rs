//! P8.00: the synthesizable clause table's ceiling (measured 2026-12-08).
//!
//! Every composition refusal named one cause: the mechanism is outside the
//! clause table. This census measures that ceiling directly — for each real
//! function body, explain it, project the sentence to a `Spec`, and try to
//! synthesize. The four stages are the denominator; a body that explains but
//! does not project is unprojectable, one that projects but does not
//! synthesize is outside the table, one that synthesizes and reads back is a
//! member.

use std::collections::BTreeMap;

#[test]
#[ignore = "corpus census: run with --ignored --nocapture"]
fn clause_table_ceiling() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("crates");
    let (mut bodies, mut explained, mut projected, mut synthesized, mut readback) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut refusals: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut samples: Vec<String> = Vec::new();
    'files: for path in rheo_read::contracts::rust_files(&root) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for name in
            rheo_code::code_reader::function_names(rheo_code::code_reader::Language::Rust, &text)
        {
            if bodies >= 400 {
                break 'files;
            }
            let Some(slice) = rheo_reason::code_source::function_slice(&text, &name) else {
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
                if samples.len() < 6 {
                    samples.push(format!("PROJ {}: {sentence}", name));
                }
                continue;
            };
            projected += 1;
            // A quoted body needs its declared signature: the census
            // first passed `None` and under-measured delegation.
            let signature = rheo_reason::adapter::declared_signature(slice);
            let Ok(made) = rheo_rust::spec_rust::synth_with(&spec, signature.as_deref()) else {
                *refusals.entry("outside the table").or_default() += 1;
                if samples.len() < 6 {
                    samples.push(format!("SYNTH {}: {sentence}", name));
                }
                continue;
            };
            synthesized += 1;
            // Read back only when the emitter produced a function.
            let Ok(back) = rheo_rust::code_prose::explain_function(&made.source) else {
                *refusals.entry("emitted body does not explain").or_default() += 1;
                continue;
            };
            let Ok(back_spec) = rheo_reason::spec::project_prose("back", &back) else {
                *refusals.entry("emitted body does not project").or_default() += 1;
                continue;
            };
            let wanted_laws = rheo_reason::core_ir::laws_from_spec(&spec);
            let back_laws = rheo_reason::core_ir::laws_from_spec(&back_spec);
            // A quote-only spec has no `Law` node; its read-back is the
            // sentence itself, not a law comparison (which refuses).
            let forward = if wanted_laws.is_empty() && back_laws.is_empty() {
                if sentence.trim() == back.trim() {
                    rheo_reason::core_ir::ClaimComparison::Supported
                } else {
                    rheo_reason::core_ir::ClaimComparison::Unknown(
                        rheo_reason::core_ir::ClaimUnknown::NoDocLaws,
                    )
                }
            } else {
                rheo_reason::core_ir::compare_laws(&wanted_laws, &back_laws, &|_: &str| false)
            };
            if matches!(forward, rheo_reason::core_ir::ClaimComparison::Supported) {
                readback += 1;
            } else {
                *refusals.entry("read-back differs").or_default() += 1;
                if samples.len() < 12 {
                    samples.push(format!("BACK {name}: want `{sentence}` got `{back}`"));
                }
            }
        }
    }
    for sample in &samples {
        eprintln!("CEILING-SAMPLE {sample}");
    }
    eprintln!("CEILING-REFUSALS {refusals:?}");
    eprintln!(
        "CEILING-TOTAL bodies={bodies} explained={explained} projected={projected} synthesized={synthesized} readback={readback}"
    );
    assert!(bodies > 0, "expected function bodies");
}
