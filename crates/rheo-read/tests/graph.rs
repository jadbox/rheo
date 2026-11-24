//! Event graph: roster-bound roles, speculation/negation, ledger parsing.

use rheo_read::graph;
use rheo_read::index::{self, Roster};
use rheo_read::wordnet::WordNet;
use rheo_reason::{evaluate, parse_program};
use std::fs;
use std::path::{Path, PathBuf};

const TEXT: &str = "=== page 1 ===\nStilgar had killed Agarves.\nAlia was possessed by Baron Harkonnen.\nIf Ghanima killed Leto, she would regret it.\nAlia was not possessed by Stilgar.\n\u{c}=== page 2 ===\nThe proof depends on the source.\n";
const ROSTER: &str = "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\nalia\tAlia\tAlia\nbaron_harkonnen\tBaron Harkonnen\tBaron Harkonnen|Baron\nghanima\tGhanima\tGhanima\nleto_ii\tLeto II\tLeto II|Leto\n";

#[test]
fn graph_binds_roles_and_keeps_speculation_out() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-graph-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("characters.tsv"), ROSTER).expect("roster");
    let roster = Roster::load(&dir.join("characters.tsv")).expect("roster");
    let index = index::build(TEXT, Some(&roster));
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let report = graph::build(TEXT, &index, &wordnet);
    let kill = report
        .events
        .iter()
        .find(|event| event.kind == "kill" && event.status == "admitted")
        .expect("admitted kill");
    assert_eq!(kill.roles.get("agent").map(String::as_str), Some("stilgar"));
    assert_eq!(
        kill.roles.get("patient").map(String::as_str),
        Some("agarves")
    );
    let possess = report
        .events
        .iter()
        .find(|event| event.kind == "possess" && event.status == "admitted")
        .expect("admitted possess");
    assert_eq!(
        possess.roles.get("agent").map(String::as_str),
        Some("baron_harkonnen")
    );
    assert_eq!(
        possess.roles.get("patient").map(String::as_str),
        Some("alia")
    );
    assert!(
        !report.events.iter().any(|event| {
            event.kind == "kill"
                && event.status == "admitted"
                && event.sentence.to_lowercase().contains("if ")
        }),
        "speculative kill admitted"
    );
    assert!(
        !report.events.iter().any(|event| {
            event.kind == "possess"
                && event.status == "admitted"
                && event.sentence.to_lowercase().contains("not ")
        }),
        "negated possess admitted"
    );
    assert!(
        report
            .claims
            .iter()
            .any(|claim| claim.pattern == "depends_on")
    );
    report.write(&dir).expect("write graph");
    let loaded = graph::GraphReport::load(&dir).expect("load graph");
    assert_eq!(report, loaded);
    let input = fs::read_to_string(dir.join("graph.rhl")).expect("graph");
    let program = parse_program(&input).expect("graph parses");
    evaluate(&program).expect("graph evaluates");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn dune_graph_finds_possession_and_kill() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text cache not found");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let roster = Roster::load(&root.join("corpora/profiles/dune/characters.tsv")).expect("roster");
    let index = index::build(&text, Some(&roster));
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let report = graph::build(&text, &index, &wordnet);
    let possess = report
        .events
        .iter()
        .find(|event| {
            event.kind == "possess"
                && event.roles.get("patient").map(String::as_str) == Some("alia")
                && event.roles.get("agent").map(String::as_str) == Some("baron_harkonnen")
        })
        .expect("possession event");
    assert_eq!(possess.page, 79);
    let kill = report
        .events
        .iter()
        .find(|event| {
            event.kind == "kill"
                && event.roles.get("patient").map(String::as_str) == Some("agarves")
                && event.roles.get("agent").map(String::as_str) == Some("stilgar")
        })
        .expect("kill event");
    assert_eq!(kill.page, 180);
    assert!(report.admitted().count() > 100);
    println!(
        "dune graph: events={} admitted={} claims={} possess={} kill={}",
        report.events.len(),
        report.admitted().count(),
        report.claims.len(),
        possess.id,
        kill.id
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
    let candidates = [
        PathBuf::from(&home)
            .join(".cache/rheo-llm/Frank_Herbert_-_Children_of_Dune-dd621ba85d2706e7.txt"),
        PathBuf::from(
            "/tmp/opencode/rheo-ask-cache/Frank_Herbert_-_Children_of_Dune-dd621ba85d2706e7.txt",
        ),
    ];
    for path in candidates {
        if let Ok(text) = fs::read_to_string(&path) {
            return Some(text);
        }
    }
    None
}
