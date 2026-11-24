//! Multi-document scope: one question, one quantifier, one fold.

use rheo_read::graph::{self, GraphReport};
use rheo_read::index::{self, IndexReport, Roster};
use rheo_read::query::multidoc::{Quantifier, ScopedDocument, ask_scope, ask_scope_branch};
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

const ROSTER: &str = "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\nalia\tAlia\tAlia\nbaron_harkonnen\tBaron Harkonnen\tBaron Harkonnen|Baron\n";

const KILL: &str = "=== page 1 ===\nStilgar had killed Agarves.\n";
const POSSESS: &str = "=== page 1 ===\nAlia was possessed by Baron Harkonnen.\n";

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

fn roster() -> Roster {
    let dir = std::env::temp_dir().join(format!("rheo-scope-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("characters.tsv"), ROSTER).expect("roster");
    Roster::load(&dir.join("characters.tsv")).expect("roster")
}

fn build<'a>(
    id: &str,
    text: &'a str,
    roster: &Roster,
    wordnet: &WordNet,
) -> (String, &'a str, IndexReport, GraphReport) {
    let index = index::build(text, Some(roster));
    let graph = graph::build(text, &index, wordnet);
    (id.to_string(), text, index, graph)
}

#[test]
fn any_and_all_fold_per_document() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
    let roster = roster();
    let built = vec![
        build("kill.txt", KILL, &roster, &wordnet),
        build("possess.txt", POSSESS, &roster, &wordnet),
        build("other.txt", POSSESS, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text: *text,
            index,
            graph,
            indexed: true,
        })
        .collect();

    let any = ask_scope(
        "who killed Agarves?",
        &docs,
        Quantifier::Any,
        "two books",
        &wordnet,
    );
    assert_eq!(any.status(), "answer", "{any}");
    let text = any.to_string();
    assert!(text.starts_with("yes:"), "{text}");
    assert!(text.contains("kill.txt p1"), "{text}");
    assert!(!text.contains("possess.txt p1"), "{text}");

    let all = ask_scope(
        "who killed Agarves?",
        &docs,
        Quantifier::All,
        "two books",
        &wordnet,
    );
    let text = all.to_string();
    assert!(text.starts_with("no: 2 counterexample"), "{text}");
    assert!(text.contains("possess.txt p1–p1"), "{text}");
    assert!(text.contains("Coverage"), "{text}");
}

#[test]
fn empty_and_unindexed_scopes_are_unknown() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
    let roster = roster();

    let empty = ask_scope(
        "who killed Agarves?",
        &[],
        Quantifier::Any,
        "none",
        &wordnet,
    );
    assert_eq!(empty.status(), "unknown");
    assert!(empty.to_string().contains("empty"), "{empty}");

    let built = vec![build("kill.txt", KILL, &roster, &wordnet)];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text: *text,
            index,
            graph,
            indexed: false,
        })
        .collect();
    let unindexed = ask_scope(
        "who killed Agarves?",
        &docs,
        Quantifier::All,
        "one book",
        &wordnet,
    );
    assert_eq!(unindexed.status(), "unknown", "{unindexed}");
    assert!(unindexed.to_string().contains("not indexed"), "{unindexed}");
}

#[test]
fn a_clean_negative_over_every_member_is_not_unknown() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
    let roster = roster();
    let built = vec![
        build("a.txt", POSSESS, &roster, &wordnet),
        build("b.txt", POSSESS, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text: *text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let any = ask_scope(
        "who killed Agarves?",
        &docs,
        Quantifier::Any,
        "two books",
        &wordnet,
    );
    assert_eq!(any.status(), "answer", "{any}");
    let text = any.to_string();
    assert!(text.starts_with("no:"), "{text}");
    assert!(text.contains("coverage 2/2"), "{text}");
}

#[test]
fn a_branch_folds_hypothetically_and_names_the_assumption() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
    let roster = roster();
    let built = vec![
        build("kill.txt", KILL, &roster, &wordnet),
        build("possess.txt", POSSESS, &roster, &wordnet),
    ];
    let event = built[0]
        .3
        .events
        .iter()
        .find(|event| event.status == "admitted")
        .expect("an admitted event")
        .id
        .clone();
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text: *text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let query = format!("event_role({event}, patient, agarves)");
    let unrelated = format!("event({event})");

    let any = ask_scope_branch(&query, &docs, Quantifier::Any, &unrelated, "two books");
    let text = any.to_string();
    assert!(text.contains("hypothetical:"), "{text}");
    assert!(text.starts_with("hypothetical: "), "{text}");
    assert!(text.contains("kill.txt p1"), "{text}");
    assert!(text.contains("[Hypothetical]"), "{text}");
    assert_eq!(any.assumption.as_deref(), Some(unrelated.as_str()));

    let retracted = ask_scope_branch(&query, &docs, Quantifier::Any, &query, "two books");
    let text = retracted.to_string();
    assert!(text.contains("no: no witness"), "{text}");
    assert!(text.contains("hypothetical:"), "{text}");
}
