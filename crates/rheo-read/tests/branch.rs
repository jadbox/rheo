//! Reader ledger → reasoner branch: one ground retraction, one certificate.

use rheo_read::branch::branch_graph;
use rheo_read::graph;
use rheo_read::index::{self, Roster};
use rheo_read::wordnet::WordNet;
use rheo_reason::Knowledge;
use std::fs;
use std::path::{Path, PathBuf};

const TEXT: &str = "=== page 1 ===\nStilgar had killed Agarves.\n";
const ROSTER: &str = "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\n";

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

#[test]
fn a_ground_retraction_changes_the_answer_and_certifies_the_branch() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let dir = std::env::temp_dir().join(format!("rheo-branch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("characters.tsv"), ROSTER).expect("roster");
    let roster = Roster::load(&dir.join("characters.tsv")).expect("roster");
    let index = index::build(TEXT, Some(&roster));
    let graph = graph::build(TEXT, &index, &wordnet);
    let event = graph
        .events
        .iter()
        .find(|event| event.status == "admitted")
        .expect("an admitted event");
    let query = format!("event_role({}, patient, agarves)", event.id);

    let report = branch_graph(&graph, &query, &query).expect("branch");
    assert_eq!(report.before, "proven:Observed", "{report}");
    assert_eq!(report.after, "unknown", "{report}");
    assert!(report.changed, "{report}");
    assert!(report.certificate.starts_with("rheom "), "{report}");

    let parsed = Knowledge::from_rheom(&report.certificate).expect("branch parses");
    rheo_reason::rheom::verify_certificate(&parsed).expect("branch verifies");
    assert_eq!(format!("{:016x}", parsed.state_hash()), report.state_hash);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_unrelated_retraction_leaves_the_answer_unchanged() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let dir = std::env::temp_dir().join(format!("rheo-branch-nop-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("characters.tsv"), ROSTER).expect("roster");
    let roster = Roster::load(&dir.join("characters.tsv")).expect("roster");
    let index = index::build(TEXT, Some(&roster));
    let graph = graph::build(TEXT, &index, &wordnet);
    let event = graph
        .events
        .iter()
        .find(|event| event.status == "admitted")
        .expect("an admitted event");
    let query = format!("event_role({}, patient, agarves)", event.id);
    let unrelated = format!("event_role({}, agent, stilgar)", event.id);
    let report = branch_graph(&graph, &unrelated, &query).expect("branch");
    assert!(!report.changed, "{report}");
    assert_eq!(report.after, report.before, "{report}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_variable_atom_refuses() {
    let graph = graph::GraphReport {
        document_hash: 0,
        events: Vec::new(),
        claims: Vec::new(),
    };
    let error = branch_graph(&graph, "event_role(?e, patient, agarves)", "event(?x)")
        .expect_err("variables refuse");
    assert!(error.contains("not ground"), "{error}");
}

#[test]
fn an_empty_branch_matches_the_base_state() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let dir = std::env::temp_dir().join(format!("rheo-branch-empty-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("characters.tsv"), ROSTER).expect("roster");
    let roster = Roster::load(&dir.join("characters.tsv")).expect("roster");
    let index = index::build(TEXT, Some(&roster));
    let graph = graph::build(TEXT, &index, &wordnet);
    let program = rheo_reason::parse_program(&graph.to_program()).expect("program");
    let base = rheo_reason::evaluate(&program).expect("base");
    let empty = base
        .branch(&rheo_reason::BranchDelta::new())
        .expect("empty branch");
    assert_eq!(base.state_hash(), empty.state_hash());
    assert_eq!(base.pointwise_hash(), empty.pointwise_hash());
    assert_eq!(base.proof_hash(), empty.proof_hash());
    let _ = fs::remove_dir_all(&dir);
}
