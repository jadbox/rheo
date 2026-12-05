//! One definition of the plain-identifier predicate: scalar and plain_ident
//! were identical.

use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(path).expect(name)
}

#[test]
fn the_plain_identifier_predicate_has_one_definition() {
    assert!(
        !source("spec.rs").contains("fn scalar("),
        "spec.rs still defines scalar"
    );
    assert!(
        source("spec.rs").contains("fn plain_ident("),
        "spec.rs is missing plain_ident"
    );
}
