//! The ask ledger is one load-or-build path: a second load of the same
//! document (and roster content) hits the cached TSVs, and a roster edit
//! at the same path invalidates by content digest, not by path string.

use rheo_read::ask_ledger::load_or_build;
use rheo_read::index::Roster;
use std::fs;
use std::path::{Path, PathBuf};

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

const TEXT: &str = "=== page 1 ===\nA zorblax is a small hand tool. The zorblax is used for winding rope. Every zorblax has a wooden handle.\n";

fn roster_file(cache: &Path, name: &str, body: &str) -> Roster {
    let path = cache.join(name);
    fs::write(&path, body).expect("roster file");
    Roster::load(&path).expect("roster load")
}

#[test]
fn a_second_load_hits_the_ledger_and_a_roster_edit_misses() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let cache = std::env::temp_dir().join(format!("rheo-ask-ledger-{}", std::process::id()));
    let _ = fs::remove_dir_all(&cache);
    fs::create_dir_all(&cache).expect("cache dir");

    let first = load_or_build(
        TEXT.to_string(),
        None,
        None,
        &wordnet_dir,
        &cache,
    )
    .expect("first build");
    assert!(!first.hit, "a fresh cache must build");
    assert!(first.ledger_dir.join("index.manifest.tsv").is_file());
    assert!(first.ledger_dir.join("graph.manifest.tsv").is_file());

    let second = load_or_build(
        TEXT.to_string(),
        None,
        None,
        &wordnet_dir,
        &cache,
    )
    .expect("second load");
    assert!(second.hit, "the same document must hit the ledger");
    assert_eq!(second.ledger_dir, first.ledger_dir);
    assert_eq!(second.index.document_hash, first.index.document_hash);
    assert_eq!(second.graph.document_hash, first.graph.document_hash);

    // Reordered roster lines are the same roster (content digest).
    let forward = roster_file(&cache, "roster.tsv", "zorblax\tZorblax\nflumby\tFlumby\n");
    let reversed = roster_file(&cache, "roster-reversed.tsv", "flumby\tFlumby\nzorblax\tZorblax\n");
    let with_roster = load_or_build(
        TEXT.to_string(),
        Some(forward),
        None,
        &wordnet_dir,
        &cache,
    )
    .expect("roster build");
    assert!(!with_roster.hit, "a roster changes the ledger key");
    let reordered = load_or_build(
        TEXT.to_string(),
        Some(reversed),
        None,
        &wordnet_dir,
        &cache,
    )
    .expect("reordered roster load");
    assert!(reordered.hit, "a reordered roster file is the same roster");
    assert_eq!(reordered.ledger_dir, with_roster.ledger_dir);

    // An edited roster at the same identity is a different roster.
    let edited = roster_file(
        &cache,
        "roster-edited.tsv",
        "zorblax\tZorblax\nflumby\tFlumby\nquux\tQuux\n",
    );
    let after_edit = load_or_build(
        TEXT.to_string(),
        Some(edited),
        None,
        &wordnet_dir,
        &cache,
    )
    .expect("edited roster load");
    assert!(!after_edit.hit, "an edited roster must miss the ledger");
    assert_ne!(after_edit.ledger_dir, with_roster.ledger_dir);

    let _ = fs::remove_dir_all(&cache);
}
