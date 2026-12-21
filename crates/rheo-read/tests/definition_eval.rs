//! Frozen prose-definition eval over authored Rust, Go, philosophy, and
//! dictionary snippets. It checks source-attested definition lines,
//! context-scoped terms, homonym abstention, and mention-vs-definition.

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

fn ask(question: &str, text: &str, wordnet: &WordNet) -> String {
    let index = index::build(text, None);
    let graph = graph::build(text, &index, wordnet);
    query::reply_with_text(question, &index, &graph, wordnet, None, Some(text))
        .expect("reply")
        .to_string()
}

#[test]
fn context_scoped_and_quantified_definitions_render_clean_lines() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let rust = "=== page 1 ===\nRust’s closures are anonymous functions you can save in a variable or pass as arguments to other functions.\n";
    let rendered = ask("what is a closure in Rust?", rust, &wordnet);
    assert!(
        rendered.contains("definition: closure = anonymous functions"),
        "{rendered}"
    );
    assert!(!rendered.contains("= s are"), "{rendered}");

    let go = "=== page 1 ===\nGo channels\n\nEach channel is a conduit for values of a particular type.\n";
    let rendered = ask("what is a channel in Go?", go, &wordnet);
    assert!(
        rendered.contains("definition: channel = conduit for values"),
        "{rendered}"
    );
    assert!(!rendered.contains("channel in go ="), "{rendered}");
}

#[test]
fn dictionary_and_philosophy_definitions_keep_their_citation_line() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let dictionary = "=== page 590 ===\nliv'er [A.S. lifer.\"] Hepar, jecur; the largest gland of the body.\n";
    let rendered = ask("what is the liver?", dictionary, &wordnet);
    assert!(rendered.contains("definition: liver = hepar"), "{rendered}");
    assert!(rendered.contains("largest gland of the body"), "{rendered}");

    let philosophy = "=== page 1 ===\nThe implicate order is an enfolded order that unfolds into the explicate order.\n";
    let rendered = ask("what is the implicate order?", philosophy, &wordnet);
    assert!(rendered.contains("definition:"), "{rendered}");
    assert!(rendered.contains("enfolded order"), "{rendered}");
}

#[test]
fn homonyms_and_mentions_do_not_become_definitions() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let mushroom = "=== page 73 ===\nApplied to the mushroom itself, the prime example of such drug-inspired vision is to be found at the beginning of Revelation.\n";
    let rendered = ask("what is a prime number?", mushroom, &wordnet);
    assert!(!rendered.contains("definition:"), "{rendered}");

    let mentions = "=== page 1 ===\nGeometric Algebra\n\nThis slide mentions Geometric Algebra.\n";
    let rendered = ask("what is geometric algebra?", mentions, &wordnet);
    assert!(!rendered.contains("definition:"), "{rendered}");
}
