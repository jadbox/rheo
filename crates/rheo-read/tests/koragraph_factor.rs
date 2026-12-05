//! S2.3 natural closed spec: the Koragraph type-hierarchy page factors one
//! definition group losslessly (zero ledger diff).

use rheo_read::query::prose::{factor_document, read_document};
use std::path::Path;

#[test]
fn a_natural_closed_spec_factors_losslessly() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent/normative/koragraph-type-hierarchies.txt");
    let text = std::fs::read_to_string(path).expect("koragraph");
    let is = |word: &str| matches!(word, "is" | "are");
    let document = read_document("koragraph", &text, &is);
    let groups = factor_document(&document, &is);
    assert_eq!(groups.len(), 1, "{groups:?}");
    let group = &groups[0];
    assert_eq!(group.value, "a type");
    assert_eq!(group.subjects.len(), 2);
    assert!(group.factorization.is_lossless(), "{group:?}");
    assert_eq!(group.factorization.covered, 2);
    assert_eq!(group.factorization.derivations.len(), 2);
}
