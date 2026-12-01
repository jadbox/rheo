//! Scratch fixture: print the claims the prose audit reads from a document.

use std::fs;

#[test]
fn dump_claims() {
    let Ok(path) = std::env::var("RHEO_DUMP") else {
        return;
    };
    let text = fs::read_to_string(&path).unwrap();
    let audit = plugin_lp::prose::audit(&text);
    println!(
        "{path}: {} claims, {} skipped, {} findings",
        audit.claims.len(),
        audit.skipped,
        audit.findings.len()
    );
    for claim in &audit.claims {
        println!(
            "  §{:<18} {:<10} {:>8} {:<14} ratio={:<5} subj={:?} | {}",
            claim.section,
            claim.unit,
            claim.value_text(),
            format!("{:?}", claim.dimension),
            claim.ratio,
            claim.subject,
            claim.sentence
        );
    }
    for finding in &audit.findings {
        println!("  finding: {finding:?}");
    }
}
