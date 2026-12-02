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
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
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
    // An object phrase that names no admitted entity does not answer every
    // event of the kind.
    let unresolved = query::ask("who killed the zorblax?", &index, &graph, &wordnet);
    assert!(
        unresolved
            .as_ref()
            .err()
            .is_some_and(|error| error.contains("no entity named")),
        "{unresolved:?}"
    );

    let confirm = query::ask(
        "Confirm that Stilgar killed Agarves.",
        &index,
        &graph,
        &wordnet,
    )
    .expect("confirm");
    assert!(confirm.starts_with("yes:"), "{confirm}");

    // `in the book` / `in this document` is whole-document scope, not authorship.
    let who_in_book = query::ask("Who killed Agarves in the book?", &index, &graph, &wordnet)
        .expect("who in book");
    assert!(who_in_book.contains("Stilgar — p1"), "{who_in_book}");
    let count_in_book = query::ask(
        "How many kill events in the book?",
        &index,
        &graph,
        &wordnet,
    )
    .expect("count in book");
    assert!(count_in_book.contains("count: 1"), "{count_in_book}");

    let yes = query::ask("Did Stilgar kill Agarves?", &index, &graph, &wordnet).expect("yes");
    assert!(yes.starts_with("yes:"), "{yes}");
    assert!(
        yes.contains("agent=Stilgar") && yes.contains("patient=Agarves"),
        "{yes}"
    );

    let no = query::ask("Did Stilgar kill Alia?", &index, &graph, &wordnet).expect("no");
    assert!(no.starts_with("unknown:"), "{no}");

    // The reverse of a true claim is not true: slots, not names.
    let reverse =
        query::ask("Did Agarves kill Stilgar?", &index, &graph, &wordnet).expect("reverse");
    assert!(reverse.starts_with("unknown:"), "{reverse}");
    let confirm = query::ask(
        "Confirm that Agarves killed Stilgar.",
        &index,
        &graph,
        &wordnet,
    )
    .expect("confirm reverse");
    assert!(confirm.starts_with("unknown:"), "{confirm}");

    let passive =
        query::ask("Was Agarves killed by Stilgar?", &index, &graph, &wordnet).expect("passive");
    assert!(passive.starts_with("yes:"), "{passive}");

    let first = query::ask("Who killed first?", &index, &graph, &wordnet).expect("first");
    assert!(first.contains("first: p1"), "{first}");
    assert!(first.contains("Stilgar"), "{first}");

    let what = query::ask("What is process?", &index, &graph, &wordnet).expect("what");
    assert!(what.contains("primitive notion"), "{what}");
    assert!(
        what.contains("the set is what the cue admits"),
        "a term answer carries the closure note: {what}"
    );

    let person = query::ask("Who is Alia?", &index, &graph, &wordnet).expect("person");
    assert!(person.contains("Alia"), "{person}");
    assert!(
        !person.contains("the set is what the cue admits"),
        "a named entity does not carry the term note: {person}"
    );

    // An article before the term is not part of it.
    let articled = query::ask("What is the process?", &index, &graph, &wordnet).expect("articled");
    assert!(articled.contains("primitive notion"), "{articled}");

    // A term on the right-hand side of a definition is not its definiendum.
    let definiens = query::ask("What is primitive?", &index, &graph, &wordnet).expect("definiens");
    assert!(definiens.contains("no definition"), "{definiens}");

    let _ = fs::remove_dir_all(dir);
}

const COUNT_TEXT: &str = "=== page 1 ===\nStilgar had killed Agarves.\n=== page 2 ===\nJavid was killed by Stilgar.\n=== page 3 ===\nNamri was killed by Stilgar.\n=== page 4 ===\nAlia was possessed by Baron Harkonnen.\n";
const COUNT_ROSTER: &str = "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\njavid\tJavid\tJavid\nnamri\tNamri\tNamri\nalia\tAlia\tAlia\nbaron_harkonnen\tBaron Harkonnen\tBaron Harkonnen|Baron\n";

fn count_corpus() -> Option<(index::IndexReport, graph::GraphReport, WordNet)> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let wordnet_dir = wordnet_dir()?;
    let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("rheo-count-{}-{unique}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("characters.tsv"), COUNT_ROSTER).expect("roster");
    let roster = Roster::load(&dir.join("characters.tsv")).expect("roster");
    let index = index::build(COUNT_TEXT, Some(&roster));
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let graph = graph::build(COUNT_TEXT, &index, &wordnet);
    let _ = fs::remove_dir_all(dir);
    Some((index, graph, wordnet))
}

#[test]
fn counts_compose_with_exact_arithmetic() {
    let Some((index, graph, wordnet)) = count_corpus() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let ask = |question: &str| query::ask(question, &index, &graph, &wordnet);

    let count = ask("how many kill events").expect("count");
    assert!(count.contains("count: 3"), "{count}");
    assert!(
        count.contains("the set is what the cue admits"),
        "a kind count carries the closure note: {count}"
    );

    let halved = ask("how many kill events divided by two").expect("divided");
    assert!(halved.contains("value: 3 / 2 = 3/2"), "{halved}");
    assert!(halved.contains("  - e_kill"), "{halved}");

    let doubled = ask("how many kill events times two").expect("times");
    assert!(doubled.contains("value: 3 × 2 = 6"), "{doubled}");

    assert!(ask("how many kill events divided by zero").is_err());

    let unknown = ask("how many fly events divided by two").expect("unknown");
    assert!(unknown.starts_with("unknown:"), "{unknown}");
    assert!(!unknown.contains("value:"), "{unknown}");
    assert!(unknown.contains("hint: attested kinds:"), "{unknown}");
    assert!(unknown.contains("no attested fly event"), "{unknown}");

    // `how` and `many` are question words, not an event kind.
    let how = ask("how many dragons flew").expect("how many");
    assert!(how.contains("no attested fly event"), "{how}");
}

#[test]
fn a_chapter_scope_limits_the_ledger() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-chapter-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let text = "=== page 1 ===\nCHAPTER 1\nStilgar had killed Agarves.\n\u{c}=== page 2 ===\nCHAPTER 2\nJavid was killed by Stilgar.\n\u{c}=== page 3 ===\nCHAPTER 3\nNamri was killed by Stilgar.\n";
    fs::write(dir.join("book.txt"), text).expect("text");
    fs::write(dir.join("characters.tsv"), COUNT_ROSTER).expect("roster");
    let run = |extra: &[&str]| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_rheo-read"));
        command
            .arg("--ask")
            .arg("--text")
            .arg(dir.join("book.txt"))
            .arg("--question")
            .arg("how many kill events")
            .arg("--roster")
            .arg(dir.join("characters.tsv"))
            .arg("--wordnet")
            .arg(&wordnet_dir)
            .arg("--cache")
            .arg(dir.join("cache"))
            .arg("--json")
            .args(extra);
        let output = command.output().expect("ask");
        let json: serde_json::Value = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|_| panic!("not json: {}", String::from_utf8_lossy(&output.stdout)));
        (json, output.status.code())
    };

    let (all, code) = run(&[]);
    assert_eq!(code, Some(0), "{all}");
    assert_eq!(all["status"], "ok", "{all}");
    assert_eq!(all["rows"][0]["label"], "answer", "{all}");
    assert_eq!(all["rows"][0]["count"], 3, "{all}");
    assert_eq!(all["rows"][0]["scope"]["label"], "whole document", "{all}");

    let (second, code) = run(&["--chapter", "2"]);
    assert_eq!(code, Some(0), "{second}");
    assert_eq!(second["rows"][0]["count"], 1, "{second}");
    assert_eq!(second["rows"][0]["scope"]["start"], 2, "{second}");
    assert_eq!(second["rows"][1]["label"], "witness", "{second}");
    assert_eq!(second["rows"][1]["page"], 2, "{second}");

    let (range, code) = run(&["--pages", "2-3"]);
    assert_eq!(code, Some(0), "{range}");
    assert_eq!(range["rows"][0]["count"], 2, "{range}");

    let (missing, code) = run(&["--chapter", "9"]);
    assert_eq!(code, Some(1), "{missing}");
    assert_eq!(missing["status"], "refused", "{missing}");
    assert_eq!(
        missing["rows"].as_array().map(Vec::len),
        Some(0),
        "{missing}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn scope_cues_in_the_question_and_a_comparison() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-scope-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let text = "=== page 1 ===\nCHAPTER 1\nStilgar had killed Agarves.\n\u{c}=== page 2 ===\nCHAPTER 2\nJavid was killed by Stilgar.\n\u{c}=== page 3 ===\nCHAPTER 3\nNamri was killed by Stilgar.\n";
    fs::write(dir.join("book.txt"), text).expect("text");
    fs::write(dir.join("characters.tsv"), COUNT_ROSTER).expect("roster");
    let run = |question: &str| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_rheo-read"))
            .arg("--ask")
            .arg("--text")
            .arg(dir.join("book.txt"))
            .arg("--question")
            .arg(question)
            .arg("--roster")
            .arg(dir.join("characters.tsv"))
            .arg("--wordnet")
            .arg(&wordnet_dir)
            .arg("--cache")
            .arg(dir.join("cache"))
            .arg("--json")
            .output()
            .expect("ask");
        let json: serde_json::Value = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|_| panic!("not json: {}", String::from_utf8_lossy(&output.stdout)));
        (json, output.status.code())
    };

    let (scoped, code) = run("how many kill events in chapter 2");
    assert_eq!(code, Some(0), "{scoped}");
    assert_eq!(scoped["rows"][0]["count"], 1, "{scoped}");
    assert_eq!(scoped["rows"][0]["scope"]["label"], "chapter 2", "{scoped}");

    let (diff, code) = run("do the kill events in chapter 1 remain the same in chapter 3");
    assert_eq!(code, Some(0), "{diff}");
    assert_eq!(diff["rows"][0]["comparison"]["same"], false, "{diff}");
    assert_eq!(diff["rows"][0]["comparison"]["shared"], 0, "{diff}");

    let (same, code) = run("do the kill events in chapter 1 remain the same in chapter 1");
    assert_eq!(code, Some(0), "{same}");
    assert_eq!(same["rows"][0]["comparison"]["same"], true, "{same}");
    assert_eq!(same["rows"][0]["comparison"]["shared"], 1, "{same}");

    let (missing, code) = run("how many kill events in chapter 9");
    assert_eq!(code, Some(1), "{missing}");
    assert_eq!(missing["status"], "refused", "{missing}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn later_activity_is_listed_not_called_recovery() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-later-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    let text = "=== page 1 ===\nAlia was possessed by Baron Harkonnen.\n\u{c}=== page 2 ===\nStilgar killed Alia.\n";
    fs::write(dir.join("book.txt"), text).expect("text");
    fs::write(
        dir.join("characters.tsv"),
        "alia\tAlia\tAlia\nstilgar\tStilgar\tStilgar\nbaron_harkonnen\tBaron Harkonnen\tBaron Harkonnen|Baron\n",
    )
    .expect("roster");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_rheo-read"))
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
        .arg(dir.join("cache"))
        .output()
        .expect("ask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("later activity: Alia — p2 (kill)"),
        "{stdout}"
    );
    assert!(!stdout.to_lowercase().contains("recovered"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn json_rows_are_structural() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-json-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("book.txt"), COUNT_TEXT).expect("text");
    fs::write(dir.join("characters.tsv"), COUNT_ROSTER).expect("roster");
    let run = |question: &str| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_rheo-read"))
            .arg("--ask")
            .arg("--text")
            .arg(dir.join("book.txt"))
            .arg("--question")
            .arg(question)
            .arg("--roster")
            .arg(dir.join("characters.tsv"))
            .arg("--wordnet")
            .arg(&wordnet_dir)
            .arg("--cache")
            .arg(dir.join("cache"))
            .arg("--json")
            .output()
            .expect("ask");
        serde_json::from_slice::<serde_json::Value>(&output.stdout).expect("json")
    };

    let answer = run("how many kill events");
    assert_eq!(answer["status"], "ok", "{answer}");
    assert_eq!(answer["rows"][0]["label"], "answer", "{answer}");
    assert!(
        !answer["rows"][0]["detail"]
            .as_str()
            .unwrap_or_default()
            .is_empty(),
        "{answer}"
    );
    let rows = answer["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 4, "{answer}");
    let witnesses = &rows[1..];
    assert_eq!(witnesses.len(), 3, "{answer}");
    for witness in witnesses {
        assert_eq!(witness["label"], "witness", "{witness}");
        assert!(
            !witness["detail"].as_str().unwrap_or_default().is_empty(),
            "{witness}"
        );
        assert!(witness["page"].as_u64().is_some_and(|page| page >= 1));
        assert!(
            witness["id"]
                .as_str()
                .is_some_and(|id| id.starts_with("e_")),
            "{witness}"
        );
        assert!(
            witness["support"]["status"].is_string(),
            "row has no support status: {witness}"
        );
    }

    // A refusal is a field, not a sentence to parse.
    let refused = run("how many kill events divided by zero");
    assert_eq!(refused["status"], "refused", "{refused}");
    assert_eq!(refused["reason_code"], "unsupported_request", "{refused}");
    assert!(
        refused["rows"].as_array().is_some_and(Vec::is_empty),
        "{refused}"
    );
    assert!(
        refused["reason"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty()),
        "{refused}"
    );
    assert!(refused.get("answer").is_none(), "{refused}");
    assert!(refused.get("question").is_none(), "{refused}");

    let unknown = run("how many fly events");
    assert_eq!(unknown["status"], "unknown", "{unknown}");
    assert_eq!(unknown["rows"][0]["label"], "answer", "{unknown}");
    assert_eq!(unknown["rows"][0]["outcome"], "unknown", "{unknown}");
    assert!(unknown.get("answer").is_none(), "{unknown}");
    assert!(unknown.get("question").is_none(), "{unknown}");
    assert!(
        unknown["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("fly")),
        "{unknown}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn library_answer_json_is_one_envelope() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-envelope-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("book.txt"), COUNT_TEXT).expect("text");
    fs::write(dir.join("characters.tsv"), COUNT_ROSTER).expect("roster");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_rheo-read"))
        .arg("--ask")
        .arg("--text")
        .arg(dir.join("book.txt"))
        .arg("--question")
        .arg("how many kill events")
        .arg("--roster")
        .arg(dir.join("characters.tsv"))
        .arg("--wordnet")
        .arg(&wordnet_dir)
        .arg("--cache")
        .arg(dir.join("cache"))
        .arg("--json")
        .output()
        .expect("ask");
    let json: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("one envelope of JSON");
    let mut keys = json
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect::<Vec<_>>();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "next",
            "reason",
            "reason_code",
            "rows",
            "source",
            "status",
            "target"
        ],
        "{json}"
    );
    assert_eq!(json["status"], "ok", "{json}");
    assert!(
        json["target"]
            .as_str()
            .is_some_and(|target| target.ends_with("book.txt")),
        "{json}"
    );
    assert_eq!(json["source"]["kind"], "explicit", "{json}");
    let rows = json["rows"].as_array().expect("rows");
    assert_eq!(rows[0]["label"], "answer", "{json}");
    assert!(
        !rows[0]["detail"].as_str().unwrap_or_default().is_empty(),
        "{json}"
    );
    assert_eq!(rows[0]["count"], 3, "{json}");
    let witnesses = &rows[1..];
    assert_eq!(witnesses.len(), 3, "{json}");
    assert!(
        witnesses.iter().all(|row| row["label"] == "witness"),
        "{json}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn overview_projects_the_ledger_without_prose() {
    let Some((index, graph, _wordnet)) = count_corpus() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let overview = query::overview(&index, &graph);
    assert!(overview.contains("pages="), "{overview}");
    assert!(overview.contains("kinds:"), "{overview}");
    assert!(overview.contains("shapes:"), "{overview}");
    assert!(!overview.contains("question:"), "{overview}");
}

#[test]
fn thresholds_compare_against_attested_counts() {
    let Some((index, graph, wordnet)) = count_corpus() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let ask = |question: &str| query::ask(question, &index, &graph, &wordnet);

    let over = ask("did more than 2 kill events happen").expect("over");
    assert!(
        over.contains("attested: 3") && over.contains("verdict: yes"),
        "{over}"
    );

    let under = ask("did more than 100 kill events happen").expect("under");
    assert!(
        under.contains("compare: 3 > 100") && under.contains("verdict: no"),
        "{under}"
    );

    let least = ask("did at least 3 kill events happen").expect("least");
    assert!(least.contains("verdict: yes"), "{least}");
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
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let roster = Roster::load(&root.join("corpora/profiles/dune/characters.tsv")).expect("roster");
    let index = index::build(&text, Some(&roster));
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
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

#[test]
fn a_discovery_answer_writes_a_checkable_certificate() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rheo-cert-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("book.txt"), COUNT_TEXT).expect("text");
    fs::write(dir.join("characters.tsv"), COUNT_ROSTER).expect("roster");
    let cert = dir.join("answer.cert");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_rheo-read"))
        .arg("--ask")
        .arg("--text")
        .arg(dir.join("book.txt"))
        .arg("--question")
        .arg("how many kill events")
        .arg("--roster")
        .arg(dir.join("characters.tsv"))
        .arg("--wordnet")
        .arg(&wordnet_dir)
        .arg("--cache")
        .arg(dir.join("cache"))
        .arg("--cert")
        .arg(&cert)
        .arg("--json")
        .output()
        .expect("ask");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("\"proof\":\"e_"), "{stdout}");
    let input = fs::read_to_string(&cert).expect("cert");
    let certificate = rheo_reason::reader_cert::Certificate::parse(&input).expect("parse");
    let text = fs::read_to_string(dir.join("book.txt")).expect("text");
    certificate
        .verify(&text, &[(1, text.clone())])
        .expect("verify");
    let tampered = input.replace("Agarves", "Paul");
    let tampered = rheo_reason::reader_cert::Certificate::parse(&tampered).expect("parse tamper");
    assert!(
        tampered.verify(&text, &[(1, text.clone())]).is_err(),
        "tampered certificate passed"
    );

    let check = std::process::Command::new(env!("CARGO_BIN_EXE_rheo-read"))
        .arg("--check-cert")
        .arg(&cert)
        .arg("--text")
        .arg(dir.join("book.txt"))
        .arg("--roster")
        .arg(dir.join("characters.tsv"))
        .arg("--wordnet")
        .arg(&wordnet_dir)
        .output()
        .expect("check-cert");
    assert_eq!(
        check.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&check.stderr)
    );
    let mut resealed = rheo_reason::reader_cert::Certificate::parse(&input).expect("reseal parse");
    resealed.facts[0]
        .roles
        .insert("agent".to_string(), "javid".to_string());
    resealed.hash = rheo_reason::canonical::fnv1a64(resealed.body().as_bytes());
    fs::write(dir.join("resealed.cert"), resealed.render()).expect("reseal");
    let check = std::process::Command::new(env!("CARGO_BIN_EXE_rheo-read"))
        .arg("--check-cert")
        .arg(dir.join("resealed.cert"))
        .arg("--text")
        .arg(dir.join("book.txt"))
        .arg("--roster")
        .arg(dir.join("characters.tsv"))
        .arg("--wordnet")
        .arg(&wordnet_dir)
        .output()
        .expect("check-cert resealed");
    assert_ne!(
        check.status.code(),
        Some(0),
        "a resealed role swap passed the rebuild"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_contents_page_is_not_a_passage() {
    let text = "=== page 1 ===\nContents ix\n1.1 Canvas 12\n1.2 Order 15\n\u{c}=== page 2 ===\nThe canvas appears in this chapter as a drawing surface.\n";
    let wordnet = WordNet::load_cached(
        &wordnet_dir().expect("wordnet"),
        Some(&rheo_read::wordnet::shared_cache_dir()),
    )
    .expect("wordnet");
    let index = index::build(text, None);
    let graph = graph::build(text, &index, &wordnet);
    let answer = query::reply_with_text(
        "What is canvas?",
        &index,
        &graph,
        &wordnet,
        None,
        Some(text),
    )
    .expect("canvas")
    .to_string();
    assert!(answer.contains("passages: canvas"), "{answer}");
    assert!(answer.contains("p2"), "{answer}");
    assert!(!answer.contains("Contents"), "{answer}");
}

#[test]
fn definition_phrases_and_document_self_reference() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let text = "=== page 1 ===\nOwnership is a set of rules that govern memory.\n\
                The implicate order is discussed here.\n\
                === page 2 ===\n\
                The implicate order enfolds the explicate.\n\
                === page 3 ===\n\
                Stilgar wrote a letter.\n\
                The canvas appears in this chapter.\n\
                How do I use canvas?\n";
    let index = index::build(text, None);
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let graph = graph::build(text, &index, &wordnet);

    // A copula definition is a definition.
    let answer = query::ask("What is ownership?", &index, &graph, &wordnet).expect("ownership");
    assert!(answer.contains("set of rules"), "{answer}");

    // A phrase with no definition claim is shown as passages, labelled. The
    // text is what the reader has and the ledger does not.
    let answer = query::reply_with_text(
        "What is the implicate order?",
        &index,
        &graph,
        &wordnet,
        None,
        Some(text),
    )
    .expect("implicate order")
    .to_string();
    assert!(answer.contains("passages: implicate order"), "{answer}");
    assert!(answer.contains("passages, not a definition"), "{answer}");

    // A single word with no definition claim is shown as passages too.
    let answer = query::reply_with_text(
        "What is canvas?",
        &index,
        &graph,
        &wordnet,
        None,
        Some(text),
    )
    .expect("canvas")
    .to_string();
    assert!(answer.contains("passages: canvas"), "{answer}");

    // A pronoun is not a foreign entity.
    let answer = query::ask("How do I use canvas?", &index, &graph, &wordnet);
    assert!(
        answer
            .as_ref()
            .err()
            .is_none_or(|error| !error.contains("`I` is not an entity")),
        "{answer:?}"
    );

    // `this` is the ledger, not an entity in it.
    let answer = query::ask("Who wrote this?", &index, &graph, &wordnet).expect("this");
    assert!(answer.starts_with("unknown:"), "{answer}");
    assert!(answer.contains("document itself"), "{answer}");

    let answer = query::ask("Who wrote this book?", &index, &graph, &wordnet).expect("this book");
    assert!(answer.starts_with("unknown:"), "{answer}");
    assert!(answer.contains("document itself"), "{answer}");

    // `in the book` / `in this book` is a whole-document scope, not authorship.
    let answer =
        query::ask("What is ownership in the book?", &index, &graph, &wordnet).expect("in book");
    assert!(answer.contains("set of rules"), "{answer}");

    // `What <noun> are in the book?` returns whole-word/lemma passages, not kind refusals.
    let men_doc = "=== page 1 ===\nFremen live in the desert of Arrakis.\n\
                   \u{c}=== page 2 ===\nEvil men never prosper in the long run.\n";
    let men_index = index::build(men_doc, None);
    let men_graph = graph::build(men_doc, &men_index, &wordnet);
    let men_reply = query::reply_with_text(
        "What men are in the book?",
        &men_index,
        &men_graph,
        &wordnet,
        None,
        Some(men_doc),
    )
    .expect("what men");
    assert_eq!(men_reply.verdict.status(), "answer", "{men_reply}");
    assert!(men_reply.to_string().contains("p2"), "{men_reply}");
    assert!(!men_reply.to_string().contains("Fremen"), "{men_reply}");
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
            .arg("--explain")
            .output()
            .expect("ask")
    };
    let first = run();
    let second = run();
    assert_eq!(first.status.code(), Some(0));
    assert_eq!(second.status.code(), Some(0));
    assert_eq!(first.stdout, second.stdout);
    // No answer cache: only the ledger is stored, so a query always re-runs.
    assert_eq!(
        fs::read_dir(&cache)
            .expect("cache")
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("txt"))
            .count(),
        0
    );
    assert!(
        String::from_utf8_lossy(&second.stderr).contains("ledger: cached"),
        "{}",
        String::from_utf8_lossy(&second.stderr)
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
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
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

#[test]
fn how_to_questions_return_cited_passages_or_abstain() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let text = "=== page 1 ===\n\
                Bash is a shell. Contents 1 2 3 4.\n\
                \u{c}=== page 2 ===\n\
                Normally, when you create a file with a text editor, permissions follow umask.\n\
                \u{c}=== page 3 ===\n\
                The code to create the file is very simple:\n\
                cat > $msgfile\n\
                Since cat reads from standard input, end with CTRL-D.\n\
                \u{c}=== page 4 ===\n\
                You can redirect standard output to a named file with the > operator.\n";
    let index = index::build(text, None);
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let graph = graph::build(text, &index, &wordnet);

    // Article-flexible phrase + unattested quoted literal note.
    let reply = query::reply_with_text(
        "How do I create a file with \"hello cat\" in bash?",
        &index,
        &graph,
        &wordnet,
        None,
        Some(text),
    )
    .expect("how-to create file");
    assert_eq!(reply.verdict.status(), "answer", "{reply}");
    let rendered = reply.to_string();
    assert!(rendered.contains("passages: create a file"), "{rendered}");
    assert!(rendered.contains("p2"), "{rendered}");
    assert!(rendered.contains("p3"), "{rendered}");
    assert!(rendered.contains("cat > $msgfile"), "{rendered}");
    assert!(rendered.contains("passages, not a procedure"), "{rendered}");
    assert!(
        rendered.contains("quoted `hello cat` is not attested in the document"),
        "{rendered}"
    );
    assert!(
        reply
            .rows()
            .iter()
            .all(|ev| ev.proof.as_deref().is_some_and(|p| p.starts_with("src:p"))),
        "missing src proof: {rendered}"
    );

    // Attested quoted command matches directly.
    let quoted = query::reply_with_text(
        "How do I use \"cat >\" in bash?",
        &index,
        &graph,
        &wordnet,
        None,
        Some(text),
    )
    .expect("how-to quoted");
    assert_eq!(quoted.verdict.status(), "answer", "{quoted}");
    assert!(quoted.to_string().contains("p3"), "{quoted}");

    // Content-word sentence fallback when the exact phrase wording varies.
    let redirect = query::reply_with_text(
        "How do I redirect output to a file in bash?",
        &index,
        &graph,
        &wordnet,
        None,
        Some(text),
    )
    .expect("how-to redirect");
    assert_eq!(redirect.verdict.status(), "answer", "{redirect}");
    assert!(redirect.to_string().contains("p4"), "{redirect}");

    // Unknown topic abstains cleanly rather than guessing.
    let missing = query::reply_with_text(
        "How do I fly to Mars?",
        &index,
        &graph,
        &wordnet,
        None,
        Some(text),
    )
    .expect("how-to missing");
    assert_eq!(missing.verdict.status(), "unknown", "{missing}");

    // Scope flag constrains the pages searched.
    let scoped = query::reply_with_text(
        "How do I create a file?",
        &index,
        &graph,
        &wordnet,
        Some(query::Scope {
            start: 4,
            end: 4,
            label: "page 4".to_string(),
        }),
        Some(text),
    )
    .expect("how-to scoped");
    assert_eq!(scoped.verdict.status(), "unknown", "{scoped}");

    // S1: ledger-grounded query suggestions all answer with citations.
    let s1 = query::suggest::queries(&index, &graph, &wordnet, text, 5);
    assert!(!s1.is_empty(), "expected S1 suggestions");
    for item in &s1 {
        assert_eq!(item.kind, "query");
        assert!(!item.basis.is_empty(), "S1 missing basis: {item:?}");
        assert!(item.substitutions.is_empty());
        let verified =
            query::reply_with_text(&item.text, &index, &graph, &wordnet, None, Some(text))
                .expect("verified S1 query");
        assert_eq!(
            verified.verdict.status(),
            "answer",
            "S1 suggested unanswerable query `{}`",
            item.text
        );
    }

    // S2: instantiated template from cited HowTo passage with explicit substitution.
    let s2 = query::suggest::for_reply(
        "How do I create a file with \"hello cat\" in bash?",
        &reply,
        &index,
        &graph,
        &wordnet,
        text,
        5,
    );
    assert!(!s2.is_empty(), "expected S2 template suggestion");
    assert_eq!(s2[0].kind, "template");
    assert!(s2[0].text.contains("cat >"), "{:?}", s2[0]);
    assert!(s2[0].text.contains("hello cat"), "{:?}", s2[0]);
    assert_eq!(s2[0].substitutions, vec!["hello cat".to_string()]);
    assert!(!s2[0].basis.is_empty());
    assert!(
        s2[0].basis[0]
            .proof
            .as_deref()
            .unwrap_or("")
            .starts_with("src:p3:")
    );

    // S1 on unknown: suggests verified queries, never fabricates a template.
    let s1_unknown = query::suggest::for_reply(
        "How do I fly to Mars?",
        &missing,
        &index,
        &graph,
        &wordnet,
        text,
        3,
    );
    assert!(
        s1_unknown
            .iter()
            .all(|s| s.kind == "query" && !s.basis.is_empty())
    );

    // Unattested capitalized target (`to Downloads`) strips cleanly and binds in S2.
    let cd_doc = "=== page 1 ===\n\
                  $ help cd\n\
                  cd: cd [-L | -P] [dir]\n\
                  Change the current directory to DIR.\n";
    let cd_index = index::build(cd_doc, None);
    let cd_graph = graph::build(cd_doc, &cd_index, &wordnet);
    let cd_reply = query::reply_with_text(
        "how do I change current directory to Downloads in bash?",
        &cd_index,
        &cd_graph,
        &wordnet,
        None,
        Some(cd_doc),
    )
    .expect("how-to cd");
    assert_eq!(cd_reply.verdict.status(), "answer", "{cd_reply}");
    assert!(
        cd_reply
            .to_string()
            .contains("target `Downloads` is not attested in the document")
    );
    let cd_s2 = query::suggest::for_reply(
        "how do I change current directory to Downloads in bash?",
        &cd_reply,
        &cd_index,
        &cd_graph,
        &wordnet,
        cd_doc,
        3,
    );
    assert_eq!(cd_s2[0].text, "cd Downloads");
    assert_eq!(cd_s2[0].substitutions, vec!["Downloads".to_string()]);
}

#[test]
fn how_to_rejects_scattered_attribute_noise() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let text = "=== page 1 ===\n\
                HTML5 Global Attributes\n\
                autocomplete=\"on|off\"\n\
                autofocus (autofocus=\"autofocus\" in XHTML)\n\
                disabled (disabled=\"disabled\" in XHTML)\n\
                form=\"id of form owner\"\n\
                list=\"id of datalist\"\n\
                max=\"number\"\n\
                min=\"number\"\n\
                name=\"name\"\n\
                placeholder=\"text string\"\n\
                readonly (readonly=\"readonly\" in XHTML)\n\
                required (required=\"required\" in XHTML)\n\
                step=\"any|number\"\n\
                value=\"text or number string\"\n\
                input type=\"password\"\n\
                Creates a text input element, but the input text is rendered\n\
                in a way that hides the characters, such as by displaying a\n\
                string of asterisks or bullets.\n\
                \u{c}=== page 2 ===\n\
                Defines an unordered list, in which the order of the list items\n\
                is not important. By default, visual browsers display items in\n\
                an unordered list with bullets.\n\
                \u{c}=== page 3 ===\n\
                Attributes\n\
                HTML5 Global Attributes\n\
                \n\
                Example\n\
                      <ul>\n\
                        <li>About</li>\n\
                        <li>Portfolio</li>\n\
                      </ul>\n";
    let index = index::build(text, None);
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let graph = graph::build(text, &index, &wordnet);
    let rendered = query::reply_with_text(
        "How do I make a bullet list in html with a list of cat, dog, fish?",
        &index,
        &graph,
        &wordnet,
        None,
        Some(text),
    )
    .expect("bullet list")
    .to_string();
    assert!(rendered.contains("p2"), "{rendered}");
    assert!(rendered.contains("p3"), "{rendered}");
    assert!(rendered.contains("<li>"), "{rendered}");
    assert!(!rendered.contains("p1"), "{rendered}");
    assert!(
        rendered.contains("using attested core `make a bullet list`"),
        "{rendered}"
    );
}

#[test]
fn a_bare_given_name_resolves_to_its_full_name() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");

    // Unambiguous: `Gurney` is the given name of exactly one full name.
    let text = "=== page 1 ===\nGurney Halleck arrived at dawn.\nGurney Halleck spoke.\nGurney Halleck left.\n";
    let index = index::build(text, None);
    let graph = graph::build(text, &index, &wordnet);
    let answer = query::ask("who is Gurney?", &index, &graph, &wordnet).expect("gurney");
    assert!(answer.contains("Gurney Halleck"), "{answer}");

    // Ambiguous: `Paul` prefixes two full names; the answer names both instead
    // of refusing the bare name.
    let text = "=== page 1 ===\nPaul Atreides arrived.\nPaul Atreides spoke.\nPaul Atreides left.\nPaul Muad'Dib ruled.\nPaul Muad'Dib dreamed.\nPaul Muad'Dib watched.\n";
    let index = index::build(text, None);
    let graph = graph::build(text, &index, &wordnet);
    let answer = query::ask("who is Paul?", &index, &graph, &wordnet).expect("paul");
    assert!(answer.contains("given name of Paul Atreides"), "{answer}");
    assert!(answer.contains("Paul Muad'Dib"), "{answer}");
    assert!(!answer.contains("no entity named"), "{answer}");
}
