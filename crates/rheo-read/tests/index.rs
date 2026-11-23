//! Document ledger: entities, aliases, terms, pronouns, and stable output.

use rheo_read::index::{self, Roster};
use rheo_reason::{evaluate, parse_program};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const TEXT: &str = "=== page 1 ===\nAlia was possessed by Baron Harkonnen.\nThe Baron watched Alia.\nShe smiled.\nNamri's body hit him.\n\u{c}=== page 2 ===\nBaron Harkonnen left Arrakis.\nLady Jessica arrived with wisdom.\n";
const ROSTER: &str = "alia\tAlia\tAlia\nbaron_harkonnen\tBaron Harkonnen\tBaron Harkonnen|Baron|the Baron|Vladimir Harkonnen\nnamri\tNamri\tNamri|Namri's\njessica\tLady Jessica\tLady Jessica|Jessica\narrakis\tArrakis\tArrakis\n";

#[test]
fn index_builds_roster_ledger_and_terms() {
    let dir = std::env::temp_dir().join(format!("rheo-index-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let roster_path = dir.join("characters.tsv");
    fs::write(&roster_path, ROSTER).expect("roster");
    let roster = Roster::load(&roster_path).expect("roster");
    let report = index::build(TEXT, Some(&roster));
    assert_eq!(report.pages, 2);
    assert_eq!(report.entities.len(), 5);
    assert_eq!(report.admitted().count(), 5);
    assert!(report.terms.iter().any(|term| term.term == "wisdom"));
    for id in ["alia", "baron_harkonnen", "namri", "jessica", "arrakis"] {
        assert!(
            report.entities.iter().any(|entity| entity.id == id),
            "missing {id}: {:?}",
            report
                .entities
                .iter()
                .map(|entity| &entity.id)
                .collect::<Vec<_>>()
        );
    }
    let baron = report
        .entities
        .iter()
        .find(|entity| entity.id == "baron_harkonnen")
        .expect("baron");
    assert!(baron.aliases.contains("Baron"));
    assert!(baron.aliases.contains("Baron Harkonnen"));
    assert!(
        report
            .pronouns
            .iter()
            .any(|row| row.pronoun == "she" && row.entity.is_none())
    );
    assert!(
        report
            .pronouns
            .iter()
            .any(|row| row.pronoun == "him" && row.entity.is_none())
    );

    report.write(&dir).expect("write");
    for file in [
        "entities.tsv",
        "mentions.tsv",
        "aliases.tsv",
        "terms.tsv",
        "pronouns.tsv",
        "ledger.rhl",
    ] {
        assert!(dir.join(file).is_file(), "missing {file}");
    }
    let input = fs::read_to_string(dir.join("ledger.rhl")).expect("ledger");
    let program = parse_program(&input).expect("ledger parses");
    let knowledge = evaluate(&program).expect("ledger evaluates");
    let loaded = index::IndexReport::load(&dir).expect("load index");
    assert_eq!(report, loaded);
    let entities: BTreeSet<String> = knowledge
        .complex
        .iter()
        .filter(|(atom, _)| atom.pred == "entity" && atom.args.len() == 1)
        .map(|(atom, _)| atom.args[0].clone())
        .collect();
    assert_eq!(entities.len(), 5);

    let again = index::build(TEXT, Some(&roster));
    assert_eq!(report, again);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn title_variants_are_candidates_not_merged() {
    let text = "=== page 1 ===\nBaron Harkonnen left. Baron Harkonnen returned. Baron Vladimir Harkonnen arrived. Baron Vladimir Harkonnen spoke. Lady left.\n";
    let report = index::build(text, None);
    let baron = report
        .entities
        .iter()
        .find(|entity| entity.aliases.contains("Baron Harkonnen"))
        .expect("baron");
    let vladimir = report
        .entities
        .iter()
        .find(|entity| entity.aliases.contains("Baron Vladimir Harkonnen"))
        .expect("vladimir");
    assert_ne!(
        baron.id, vladimir.id,
        "title variants merged without evidence"
    );
    assert!(
        report
            .identity_candidates
            .iter()
            .any(|candidate| candidate.left == baron.id && candidate.right == vladimir.id),
        "{:?}",
        report.identity_candidates
    );
    assert!(
        !report
            .entities
            .iter()
            .any(|entity| entity.display == "Lady"),
        "{:?}",
        report
            .entities
            .iter()
            .map(|entity| &entity.display)
            .collect::<Vec<_>>()
    );
}

#[test]
fn dune_roster_is_fully_discovered() {
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text cache not found; set RHEO_DUNE_TEXT");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let roster = Roster::load(&root.join("corpora/profiles/dune/characters.tsv")).expect("roster");
    let report = index::build(&text, Some(&roster));
    let expected: BTreeSet<&str> = [
        "leto_ii",
        "ghanima",
        "alia",
        "jessica",
        "paul",
        "stilgar",
        "duncan_idaho",
        "faradn",
        "irulan",
        "halleck",
        "javid",
        "namri",
        "sabiha",
        "agarves",
        "wensicia",
        "tyekanik",
        "harah",
        "baron_harkonnen",
    ]
    .into_iter()
    .collect();
    let found: BTreeSet<&str> = report.admitted().map(|entity| entity.id.as_str()).collect();
    assert_eq!(found, expected);
    assert_eq!(report.admitted().count(), 18);
    println!(
        "dune index: pages={} sentences={} admitted={} mentions={} unresolved_pronouns={}",
        report.pages,
        report.sentences,
        report.admitted().count(),
        report
            .entities
            .iter()
            .map(|entity| entity.mentions.len())
            .sum::<usize>(),
        report
            .pronouns
            .iter()
            .filter(|row| row.entity.is_none())
            .count()
    );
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
