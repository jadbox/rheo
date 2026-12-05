//! One definition of the canonical-rule accessor: rules and canonical_rules
//! returned the same field.

use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(path).expect(name)
}

#[test]
fn the_canonical_rule_accessor_has_one_definition() {
    assert!(
        !source("reason.rs").contains("fn rules("),
        "reason.rs still defines rules"
    );
    assert!(
        source("reason.rs").contains("fn canonical_rules("),
        "reason.rs is missing canonical_rules"
    );
}
