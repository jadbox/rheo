//! P1.3 identity: a unique short name resolves to one admitted entity; a tie,
//! a title, or a modifier of a longer concept does not; a one-mention candidate
//! is a labelled mention, not a refusal.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query::{self, clause};
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn unique_short_names_resolve_and_ties_do_not() {
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text not found");
        return;
    };
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_ask(&wordnet_dir, None).expect("wordnet");
    let index = index::build_filtered(&text, None, Some(&wordnet));
    let aliases = clause::aliases(&index);
    let match_id = |word: &str| {
        clause::entity_match(&[word.to_string()], &aliases)
            .expect("unambiguous")
            .map(|(id, _)| id)
    };

    // A unique two-token first name resolves.
    assert_eq!(match_id("gurney").as_deref(), Some("gurney_halleck"));
    assert_eq!(match_id("duncan").as_deref(), Some("duncan_idaho"));
    // A direct one-token alias wins without a short-name bridge.
    assert_eq!(match_id("idaho").as_deref(), Some("idaho"));
    // Two admitted Pauls: a tie does not resolve.
    assert_eq!(match_id("paul"), None);
    // A title is not a name; a modifier of a longer concept is not a short name.
    assert_eq!(match_id("baron"), None);
}

#[test]
fn a_one_mention_candidate_is_a_labelled_mention() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = root.join("corpora/text/dzogchen-atiyoga.txt");
    let Ok(text) = fs::read_to_string(&path) else {
        eprintln!("skip: Atiyoga text not found");
        return;
    };
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_ask(&wordnet_dir, None).expect("wordnet");
    let index = index::build_filtered(&text, None, Some(&wordnet));
    assert!(
        clause::candidate_entity(&index, "Milarepa").is_some(),
        "Milarepa is a candidate"
    );
    let graph = graph::build(&text, &index, &wordnet);
    let reply = query::reply_with_text(
        "Who is Milarepa?",
        &index,
        &graph,
        &wordnet,
        None,
        Some(&text),
    )
    .expect("candidate reply");
    assert_eq!(reply.verdict.status(), "answer", "{reply}");
    assert!(!reply.rows().is_empty());
    assert!(
        reply
            .notes
            .iter()
            .any(|note| note.contains("candidate mention")),
        "{reply}"
    );
}

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

fn dune_text() -> Option<String> {
    if let Ok(path) = std::env::var("RHEO_DUNE_TEXT") {
        return fs::read_to_string(path).ok();
    }
    let home = std::env::var("HOME").ok()?;
    let cache = PathBuf::from(&home).join(".cache/rheo-llm");
    if let Ok(entries) = fs::read_dir(&cache) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !name.starts_with("discover-") {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&path)
                && text.contains("Children of Dune")
                && text.matches('\u{c}').count() > 100
            {
                return Some(text);
            }
        }
    }
    None
}
