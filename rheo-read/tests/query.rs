//! Query compiler over a discovered graph: no profile, no hardcoded relation.

use rheo_read::graph;
use rheo_read::index::{self, Roster};
use rheo_read::query;
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

const TEXT: &str = "=== page 1 ===\nStilgar had killed Agarves.\nAlia was possessed by Baron Harkonnen.\nProcess is defined as the primitive notion.\n";
const ROSTER: &str = "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\nalia\tAlia\tAlia\nbaron_harkonnen\tBaron Harkonnen\tBaron Harkonnen|Baron\n";

#[test]
fn query_answers_without_a_profile() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-query-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("characters.tsv"), ROSTER).expect("roster");
    let roster = Roster::load(&dir.join("characters.tsv")).expect("roster");
    let index = index::build(TEXT, Some(&roster));
    let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
    let graph = graph::build(TEXT, &index, &wordnet);

    let answer = query::ask("who was possessed?", &index, &graph, &wordnet).expect("possessed");
    assert!(answer.contains("Alia — p1"), "{answer}");
    assert!(answer.contains("agent=Baron Harkonnen"), "{answer}");

    let answer = query::ask("who possessed Alia?", &index, &graph, &wordnet).expect("possessor");
    assert!(answer.contains("Baron Harkonnen — p1"), "{answer}");
    assert!(answer.contains("patient=Alia"), "{answer}");

    let answer = query::ask(
        "who was possessed by Baron Harkonnen?",
        &index,
        &graph,
        &wordnet,
    )
    .expect("filtered");
    assert!(answer.contains("Alia — p1"), "{answer}");

    let answer = query::ask("who killed Agarves?", &index, &graph, &wordnet).expect("killed");
    assert!(answer.contains("Stilgar — p1"), "{answer}");
    assert!(answer.contains("patient=Agarves"), "{answer}");

    assert!(query::ask("who was not possessed?", &index, &graph, &wordnet).is_err());
    assert!(query::ask("who ruled Arrakis?", &index, &graph, &wordnet).is_err());

    let yes = query::ask("Did Stilgar kill Agarves?", &index, &graph, &wordnet).expect("yes");
    assert!(yes.starts_with("yes:"), "{yes}");
    assert!(
        yes.contains("agent=Stilgar") && yes.contains("patient=Agarves"),
        "{yes}"
    );

    let no = query::ask("Did Stilgar kill Alia?", &index, &graph, &wordnet).expect("no");
    assert!(no.starts_with("unknown:"), "{no}");

    let first = query::ask("Who killed first?", &index, &graph, &wordnet).expect("first");
    assert!(first.contains("first: p1"), "{first}");
    assert!(first.contains("Stilgar"), "{first}");

    let what = query::ask("What is process?", &index, &graph, &wordnet).expect("what");
    assert!(what.contains("primitive notion"), "{what}");

    let _ = fs::remove_dir_all(dir);
}

#[test]
fn dune_questions_get_cited_answers_without_a_profile() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text cache not found");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let roster = Roster::load(&root.join("corpora/profiles/dune/characters.tsv")).expect("roster");
    let index = index::build(&text, Some(&roster));
    let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
    let graph = graph::build(&text, &index, &wordnet);

    let possessed =
        query::ask("who was possessed in the story?", &index, &graph, &wordnet).expect("possessed");
    assert!(possessed.contains("Alia — p79"), "{possessed}");
    assert!(possessed.contains("agent=Baron Harkonnen"), "{possessed}");

    let possessor = query::ask("who possessed Alia?", &index, &graph, &wordnet).expect("possessor");
    assert!(
        possessor.contains("Baron") && possessor.contains("Harkonnen") && possessor.contains("p79"),
        "{possessor}"
    );
    assert!(possessor.contains("patient=Alia"), "{possessor}");

    let killed = query::ask("who killed Agarves?", &index, &graph, &wordnet).expect("killed");
    assert!(killed.contains("Stilgar — p180"), "{killed}");
    assert!(killed.contains("patient=Agarves"), "{killed}");

    println!(
        "dune query: possessed={} possessor={} killed={}",
        possessed.lines().count(),
        possessor.lines().count(),
        killed.lines().count()
    );
}

fn wordnet_dir() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../training/lexicons/wordnet-3.1/dict");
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

#[test]
fn ask_cache_is_idempotent() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-query-cache-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("book.txt"), TEXT).expect("text");
    fs::write(dir.join("characters.tsv"), ROSTER).expect("roster");
    let cache = dir.join("cache");
    let run = || {
        std::process::Command::new(env!("CARGO_BIN_EXE_rheo-read"))
            .arg("--ask")
            .arg("--text")
            .arg(dir.join("book.txt"))
            .arg("--question")
            .arg("who was possessed?")
            .arg("--roster")
            .arg(dir.join("characters.tsv"))
            .arg("--wordnet")
            .arg(&wordnet_dir)
            .arg("--cache")
            .arg(&cache)
            .output()
            .expect("ask")
    };
    let first = run();
    let second = run();
    assert_eq!(first.status.code(), Some(0));
    assert_eq!(second.status.code(), Some(0));
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(
        fs::read_dir(&cache)
            .expect("cache")
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("txt"))
            .count(),
        1
    );
    let ledgers: Vec<_> = fs::read_dir(&cache)
        .expect("cache")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .collect();
    assert_eq!(ledgers.len(), 1);
    assert!(ledgers[0].path().join("index.manifest.tsv").is_file());
    assert!(ledgers[0].path().join("graph.manifest.tsv").is_file());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn dune_no_roster_discovery_answers_target_questions() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text cache not found");
        return;
    };
    let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
    let index = index::build_filtered(&text, None, Some(&wordnet));
    let graph = graph::build(&text, &index, &wordnet);
    println!(
        "no-roster: admitted={} events={}",
        index.admitted().count(),
        graph.admitted().count()
    );
    let possessed =
        query::ask("who was possessed in the story?", &index, &graph, &wordnet).expect("possessed");
    assert!(possessed.contains("Alia — p79"), "{possessed}");
    let possessor = query::ask("who possessed Alia?", &index, &graph, &wordnet).expect("possessor");
    assert!(
        possessor.contains("Baron") && possessor.contains("Harkonnen") && possessor.contains("p79"),
        "{possessor}"
    );
    let killed = query::ask("who killed Agarves?", &index, &graph, &wordnet).expect("killed");
    assert!(killed.contains("Stilgar — p180"), "{killed}");
    let wisdom =
        query::ask("what wisdom is most given?", &index, &graph, &wordnet).expect("wisdom");
    assert!(wisdom.starts_with("unknown:"), "{wisdom}");
}
