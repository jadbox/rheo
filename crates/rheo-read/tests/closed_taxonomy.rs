//! S2.3 closed-taxonomy gate: a closed set of definitions factors losslessly.

use rheo_read::query::prose::{factor_document, read_document};
use std::path::Path;

#[test]
fn a_closed_taxonomy_factors_losslessly() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tmpagent/closed-taxonomy/definitions.md");
    // A gitignored corpus is a skip, not a panic; under the strict gate its
    // absence is a failure.
    let Ok(text) = std::fs::read_to_string(&path) else {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("closed taxonomy: missing {}", path.display());
        }
        return;
    };
    let is = |word: &str| matches!(word, "is" | "are");
    let document = read_document("taxonomy", &text, &is);
    let groups = factor_document(&document, &is);
    assert_eq!(groups.len(), 3, "{groups:?}");
    for group in &groups {
        assert!(group.factorization.is_lossless(), "{group:?}");
        assert_eq!(group.factorization.covered, group.factorization.table.len());
        assert_eq!(
            group.factorization.derivations.len(),
            group.factorization.table.len()
        );
    }
    let values: Vec<&str> = groups.iter().map(|group| group.value.as_str()).collect();
    assert!(values.contains(&"a mammal"), "{values:?}");
    assert!(values.contains(&"a reptile"), "{values:?}");
    assert!(values.contains(&"an animal"), "{values:?}");
}
