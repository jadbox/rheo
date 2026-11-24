//! Document-level consistency: explicit positive/negative claims, cited.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query;
use rheo_read::wordnet::WordNet;
use std::path::{Path, PathBuf};

const CONTRADICTION: &str = "=== page 1 ===\nThe door is open.\nThe door is not open.\n";
const CONSISTENT: &str = "=== page 1 ===\nThe door is open.\nThe sky is blue.\n";
const STATE_CHANGE: &str = "=== page 1 ===\nThe door is open.\nThe door is closed.\n";
const NO_CLAIMS: &str = "=== page 1 ===\nContents\n1. Introduction\n2. Methods\n";

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

fn reply(text: &str, question: &str) -> Result<String, String> {
    let wordnet = WordNet::load(&wordnet_dir().expect("wordnet")).expect("wordnet");
    let index = index::build(text, None);
    let graph = graph::build(text, &index, &wordnet);
    let reply = query::reply_with_text(question, &index, &graph, &wordnet, None, Some(text))?;
    Ok(reply.to_string())
}

#[test]
fn an_explicit_contradiction_is_cited_both_ways() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let logical = reply(CONTRADICTION, "is this document logical?").expect("logical");
    assert!(logical.contains("no: 1 inconsistency"), "{logical}");
    assert!(logical.contains("The door is open."), "{logical}");
    assert!(logical.contains("The door is not open."), "{logical}");

    let illogical = reply(CONTRADICTION, "is this doc illogical?").expect("illogical");
    assert!(illogical.contains("yes: 1 inconsistency"), "{illogical}");

    let list =
        reply(CONTRADICTION, "what logical inconsistencies are in this?").expect("inconsistencies");
    assert!(list.contains("1 inconsistency"), "{list}");
    assert!(list.contains("p1"), "{list}");
}

#[test]
fn a_consistent_document_names_the_checked_count() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(CONSISTENT, "is this document logical?").expect("logical");
    assert!(
        text.contains("yes: no explicit contradiction in 2"),
        "{text}"
    );
    assert!(text.contains("not a proof of global consistency"), "{text}");
}

#[test]
fn a_state_change_is_not_a_contradiction() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(STATE_CHANGE, "is this document logical?").expect("state");
    assert!(
        text.contains("yes: no explicit contradiction in 2"),
        "{text}"
    );
    assert!(!text.contains("inconsistency(ies)"), "{text}");
}

#[test]
fn a_document_with_no_claims_is_unknown_not_logical() {
    if wordnet_dir().is_none() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let text = reply(NO_CLAIMS, "is this document logical?").expect("no claims");
    assert!(text.contains("unknown: no formalizable claims"), "{text}");
}
