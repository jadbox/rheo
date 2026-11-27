//! A compound `Name category` question (`Rust language`) is defined by the
//! name: prose says `Rust is a … language`, not `Rust language is …`.

use rheo_read::{graph, index, query, wordnet::WordNet};
use std::path::PathBuf;

fn wordnet() -> Option<WordNet> {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.is_dir() {
        return None;
    }
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).expect("wordnet"),
    )
}

#[test]
fn a_name_plus_category_finds_the_category_definition() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "=== page 1 ===\nRust is a general-purpose programming language designed for performance and safety .\n";
    let index = index::build(text, None);
    let graph = graph::build(text, &index, &wordnet);
    let reply = query::reply_with_text(
        "what is Rust language?",
        &index,
        &graph,
        &wordnet,
        None,
        Some(text),
    )
    .expect("reply");
    let rendered = reply.to_string();
    assert!(rendered.contains("definition:"), "{rendered}");
    assert!(
        rendered.contains("general-purpose programming language"),
        "{rendered}"
    );
    assert!(!rendered.contains("= is "), "{rendered}");
}
