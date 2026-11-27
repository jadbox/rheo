//! Held-out prose↔code signatures: derive name, arity, and return kind from a
//! documentation sentence, compare with a real declaration, and cite both.
//!
//! The motivating pair is the Rust book's `first_word`: the prose says it
//! returns the first word, the early listing returns `usize`, the later listing
//! returns `&str`. The first is a mismatch, the second a match.

use rheo_reason::signature::{Verdict, compare};
use std::path::PathBuf;

#[test]
fn the_heldout_signature_gold_is_exact() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/gold/signature-gold.tsv");
    let text = std::fs::read_to_string(&path).expect("signature gold");
    let mut lines = text.lines().filter(|line| !line.trim().is_empty());
    let header = lines.next().expect("header");
    let columns: Vec<&str> = header.split('\t').collect();
    assert_eq!(columns.len(), 8, "{columns:?}");

    let mut mismatches = 0usize;
    let mut false_mismatches = 0usize;
    let mut missed = 0usize;
    let mut matches = 0usize;
    let mut refusals = 0usize;
    let mut refusals_expected = 0usize;
    let mut failures: Vec<String> = Vec::new();
    for line in lines {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 8, "{line}");
        let (id, expected, want_field, name, doc, source, doc_span, _source_span) = (
            fields[0], fields[1], fields[2], fields[3], fields[4], fields[5], fields[6], fields[7],
        );
        let verdict = compare(doc, source, name, doc_span);
        match (expected, &verdict) {
            (
                "mismatch",
                Verdict::Mismatch {
                    field,
                    doc_span,
                    source_span,
                    ..
                },
            ) => {
                mismatches += 1;
                if *field != want_field {
                    failures.push(format!("`{id}` field {field} != {want_field}"));
                }
                if doc_span.is_empty() || source_span.is_empty() {
                    failures.push(format!("`{id}` does not cite both sides"));
                }
            }
            ("mismatch", _) => {
                missed += 1;
                failures.push(format!("`{id}` missed a mismatch: {verdict:?}"));
            }
            ("match", Verdict::Match) => matches += 1,
            ("match", Verdict::Mismatch { .. }) => {
                false_mismatches += 1;
                failures.push(format!("`{id}` false mismatch"));
            }
            ("match", Verdict::Refusal(reason)) => {
                failures.push(format!("`{id}` refused a match: {reason}"));
            }
            ("refusal", Verdict::Refusal(_)) => {
                refusals += 1;
                refusals_expected += 1;
            }
            ("refusal", _) => {
                refusals_expected += 1;
                failures.push(format!("`{id}` did not refuse: {verdict:?}"));
            }
            (other, _) => failures.push(format!("`{id}` unknown expectation {other}")),
        }
    }
    let precision = mismatches as f64 / (mismatches + false_mismatches) as f64;
    let recall = mismatches as f64 / (mismatches + missed) as f64;
    let refusal_rate = refusals as f64 / refusals_expected as f64;
    println!(
        "signature-gold: mismatches={mismatches} matches={matches} refusals={refusals} \
         precision={precision:.4} recall={recall:.4} refusal_rate={refusal_rate:.4}"
    );
    assert!(failures.is_empty(), "{failures:#?}");
}
