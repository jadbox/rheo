//! One definition of the whitespace collapse: contract and reader_cert
//! carried identical canonical/normalize helpers.

use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(path).expect(name)
}

#[test]
fn the_whitespace_collapse_has_one_definition() {
    assert!(
        !source("contract.rs").contains("fn canonical(text: &str) -> String"),
        "contract.rs still defines the free canonical"
    );
    assert!(
        !source("reader_cert.rs").contains("fn normalize(text: &str) -> String"),
        "reader_cert.rs still defines normalize"
    );
    assert!(
        source("block.rs").contains("fn collapse_whitespace("),
        "block.rs is missing collapse_whitespace"
    );
}
