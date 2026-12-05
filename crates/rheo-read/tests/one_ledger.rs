//! One definition of the ledger helpers: graph and index carried
//! byte-identical `tsv`, `manifest`, `parse_hash`, and `slug`.

use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(path).expect(name)
}

#[test]
fn the_ledger_helpers_have_one_definition() {
    for name in ["tsv", "manifest", "parse_hash", "slug"] {
        let marker = format!("fn {name}(");
        for file in ["graph.rs", "index.rs"] {
            assert!(
                !source(file).contains(&marker),
                "{file} still defines {name}; the one definition is ledger.rs"
            );
        }
        assert!(
            source("ledger.rs").contains(&marker),
            "ledger.rs is missing {name}"
        );
    }
}
