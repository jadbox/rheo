//! One definition of the whole-word check: optimize and synth_body carried
//! identical mentions_word/word_mentions.

use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join(name);
    std::fs::read_to_string(path).expect(name)
}

#[test]
fn the_whole_word_check_has_one_definition() {
    assert!(
        !source("optimize.rs").contains("fn mentions_word("),
        "optimize.rs still defines mentions_word"
    );
    assert!(
        !source("synth_body.rs").contains("fn word_mentions("),
        "synth_body.rs still defines word_mentions"
    );
    assert!(
        source("block.rs").contains("fn mentions_word("),
        "block.rs is missing mentions_word"
    );
}
