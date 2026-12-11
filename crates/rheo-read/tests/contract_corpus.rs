//! The contract corpus census: does a real rustdoc-bearing crate supply
//! checkable contracts? Read-only, and the denominator for the Understand
//! faculty (rule 21: a gate reports its denominator).
//!
//! Run with `RHEO_CONTRACT_DIR=<crate src> cargo test -p rheo-read --test
//! contract_corpus -- --ignored --nocapture`.

use std::path::Path;

#[test]
#[ignore]
fn the_contract_corpus_census() {
    let Ok(dir) = std::env::var("RHEO_CONTRACT_DIR") else {
        eprintln!("CONTRACT no RHEO_CONTRACT_DIR");
        return;
    };
    let report = rheo_read::contracts::report(Path::new(&dir));
    let engaged = report.proofs.len() + report.findings.len() + report.refusals.len();
    eprintln!(
        "CONTRACT dir={dir} engaged={engaged} proofs={} findings={} refusals={} disengaged={}",
        report.proofs.len(),
        report.findings.len(),
        report.refusals.len(),
        report.disengaged.len()
    );
    for (cause, count) in &report.disengaged_causes {
        eprintln!("  disengaged {cause}={count}");
    }
    if std::env::var_os("RHEO_PRINT_DISENGAGED").is_some() {
        for disengaged in &report.disengaged {
            eprintln!("DISENGAGED\t{}\t{}", disengaged.cause, disengaged.doc);
        }
    }
    for proof in report.proofs.iter().take(20000) {
        eprintln!(
            "  proof {} [{}] {} vs {}",
            proof.name, proof.law, proof.doc, proof.body
        );
    }
    for finding in report.findings.iter().take(20) {
        eprintln!(
            "  finding [{}] {} vs {}",
            finding.law, finding.doc, finding.body
        );
    }
}
