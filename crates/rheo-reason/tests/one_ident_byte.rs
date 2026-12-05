//! One definition of the identifier-byte predicate: `contract.rs` and
//! `signature.rs` carried byte-identical `is_word`/`is_ident_continue`.

use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(path).expect(name)
}

#[test]
fn the_identifier_byte_predicate_has_one_definition() {
    for file in ["contract.rs", "signature.rs"] {
        let text = source(file);
        assert!(
            !text.contains("fn is_word("),
            "{file} still defines is_word"
        );
        assert!(
            !text.contains("fn is_ident_continue("),
            "{file} still defines is_ident_continue"
        );
    }
    assert!(
        source("block.rs").contains("fn is_ident_byte("),
        "block.rs is missing is_ident_byte"
    );
    assert!(
        !source("optimize.rs").contains("fn is_word_char("),
        "optimize.rs still defines is_word_char"
    );
    assert!(
        source("optimize.rs").contains("fn is_word("),
        "optimize.rs is missing is_word"
    );
}
