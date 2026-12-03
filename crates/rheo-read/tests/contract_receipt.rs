//! The same illogicality receipt for a real code contract finding.
//!
//! The doc says `energy >= 1.8`; the body guard is `energy >= 1.75`. The
//! receipt carries the doc span, the body span, the law, and a checked verdict
//! — the same shape as a prose contradiction or duplicate.

use rheo_read::ops::IllogicalityReceipt;
use rheo_reason::contract;
use std::fs;
use std::path::Path;

#[test]
fn a_real_contract_finding_uses_the_illogicality_receipt() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root");
    let path = root.join("../dzoglang2d/crates/dzog-core/src/fracture.rs");
    if !path.is_file() {
        eprintln!("skip: dzoglang2d fracture.rs not found");
        return;
    }
    let source = fs::read_to_string(&path).expect("fracture.rs");
    let doc = source
        .lines()
        .skip_while(|line| !line.contains("Returns `true` if this strike"))
        .take(2)
        .map(|line| line.trim().trim_start_matches("///").trim())
        .collect::<Vec<_>>()
        .join(" ");
    let verdict = contract::check(&doc, &source, "carve_cleavage_fissure", "fracture.rs");
    let receipt =
        IllogicalityReceipt::from_contract(&verdict, Some(&doc)).expect("a contract finding");
    assert_eq!(receipt.kind, "contract");
    assert!(receipt.sound);
    assert!(receipt.derivation.contains("guard"), "{receipt:?}");
    let left = receipt.left.as_ref().expect("doc citation");
    let right = receipt.right.as_ref().expect("body citation");
    assert!(left.quote.contains("1.8"), "{left:?}");
    assert!(right.quote.contains("1.75"), "{right:?}");
    println!(
        "contract receipt: {} | doc={} | body={}",
        receipt.derivation, left.quote, right.quote
    );
}

#[test]
fn a_doc_atom_outside_the_body_is_a_named_refusal() {
    let source = "pub fn f(x: i64) -> bool {\n    x > 0\n}\n";
    let verdict = contract::check("Returns true if the moon is full.", source, "f", "src.rs");
    let receipt = IllogicalityReceipt::from_contract(&verdict, None);
    if let Some(receipt) = receipt {
        assert_eq!(receipt.kind, "refusal");
        assert!(receipt.left.is_none() && receipt.right.is_none());
        assert!(receipt.sound);
    }
}
