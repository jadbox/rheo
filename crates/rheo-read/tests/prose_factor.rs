//! S2.3(i) on prose: a clean document's repeated definitions factor into one
//! law per value plus the observed subject table, with zero ledger diff.

use std::path::Path;

use rheo_read::query::prose::{factor_document, read_document};

fn is_verb(verb: &str) -> bool {
    matches!(
        verb,
        "is" | "are" | "was" | "were" | "has" | "have" | "means"
    )
}

#[test]
fn a_clean_prose_document_factors_its_repeated_definitions() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmpagent/prose-set/definitions.md");
    let text = std::fs::read_to_string(path).expect("prose fixture");
    let document = read_document("definitions", &text, &is_verb);
    let groups = factor_document(&document, &is_verb);
    assert_eq!(groups.len(), 1, "{groups:?}");
    let group = &groups[0];
    assert!(group.value.ends_with("mammal"), "{:?}", group.value);
    assert_eq!(group.subjects.len(), 4);
    assert!(
        group.factorization.is_lossless(),
        "refusals: {:?}",
        group.factorization.refusals
    );
    assert_eq!(group.factorization.derivations.len(), 4);
    assert_eq!(group.factorization.covered, 4);
}
