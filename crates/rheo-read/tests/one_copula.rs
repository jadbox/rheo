//! One definition of the copula token set: patterns and consistency carried
//! identical `is_copula_token`/`is_copula`.

use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(path).expect(name)
}

#[test]
fn the_copula_token_set_has_one_definition() {
    assert!(
        !source("query/consistency.rs").contains("fn is_copula("),
        "consistency.rs still defines is_copula"
    );
    assert!(
        source("patterns.rs").contains("fn is_copula_token("),
        "patterns.rs is missing is_copula_token"
    );
}
