//! One definition of the FNV-1a hash: spec and lp carried identical copies.

use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(path).expect(name)
}

#[test]
fn the_fnv_hash_has_one_definition() {
    for file in ["spec.rs", "lp.rs"] {
        assert!(
            !source(file).contains("fn fnv1a64("),
            "{file} still defines fnv1a64"
        );
    }
    assert!(
        source("hash.rs").contains("fn fnv1a64("),
        "hash.rs is missing fnv1a64"
    );
}
