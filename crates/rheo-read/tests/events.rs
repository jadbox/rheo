//! 100-event precision gold: active/passive, speculation, negation, and
//! prepositional objects. Synthetic names; controlled roles.

use rheo_read::index::Roster;
use rheo_read::wordnet::WordNet;
use rheo_read::{graph, index};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

struct Row {
    sentence: String,
    kind: String,
    voice: String,
    agent: String,
    patient: String,
    status: String,
}

#[test]
fn event_gold_is_exact() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rows = load(&root.join("crates/rheo-reason/tests/gold/event-gold.tsv"));
    let dir = std::env::temp_dir().join(format!("rheo-events-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(
        dir.join("characters.tsv"),
        rows.iter()
            .flat_map(|row| [&row.agent, &row.patient])
            .filter(|name| !name.is_empty())
            .map(|name| format!("{}\t{}\t{}\n", name.to_lowercase(), name, name))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<String>(),
    )
    .expect("roster");
    let roster = Roster::load(&dir.join("characters.tsv")).expect("roster");
    let text = format!(
        "=== page 1 ===\n{}\n",
        rows.iter()
            .map(|row| row.sentence.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
    let index = index::build_filtered(&text, Some(&roster), None);
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let report = graph::build(&text, &index, &wordnet);
    let mut by_sentence: BTreeMap<&str, Vec<&graph::EventRow>> = BTreeMap::new();
    for event in &report.events {
        by_sentence
            .entry(event.sentence.as_str())
            .or_default()
            .push(event);
    }

    let mut failures = Vec::new();
    let mut admitted = 0;
    let mut candidates = 0;
    for row in &rows {
        let events = by_sentence
            .get(row.sentence.as_str())
            .cloned()
            .unwrap_or_default();
        match row.status.as_str() {
            "none" => {
                if !events.is_empty() {
                    failures.push(format!(
                        "{}: expected no event, got {events:?}",
                        row.sentence
                    ));
                }
            }
            "candidate" => {
                candidates += 1;
                let found = events.iter().any(|event| {
                    event.status == "candidate"
                        && event.kind == row.kind
                        && event.voice == row.voice
                        && roles(event, row)
                });
                if !found {
                    failures.push(format!(
                        "{}: expected candidate, got {events:?}",
                        row.sentence
                    ));
                }
            }
            "admitted" => {
                admitted += 1;
                let found = events.iter().any(|event| {
                    event.status == "admitted"
                        && event.kind == row.kind
                        && event.voice == row.voice
                        && roles(event, row)
                });
                if !found {
                    failures.push(format!(
                        "{}: expected admitted, got {events:?}",
                        row.sentence
                    ));
                }
            }
            status => failures.push(format!("unknown status {status}")),
        }
    }
    let again = graph::build(&text, &index, &wordnet);
    let ids: std::collections::BTreeSet<&str> = report
        .events
        .iter()
        .map(|event| event.id.as_str())
        .collect();
    let ids_again: std::collections::BTreeSet<&str> =
        again.events.iter().map(|event| event.id.as_str()).collect();
    assert_eq!(ids, ids_again, "event IDs are not stable");
    println!(
        "event gold: rows={} admitted={} candidates={} failures={} stable_ids={}",
        rows.len(),
        admitted,
        candidates,
        failures.len(),
        ids.len()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let _ = fs::remove_dir_all(dir);
}

fn roles(event: &graph::EventRow, row: &Row) -> bool {
    event.roles.get("agent").map(String::as_str) == Some(row.agent.to_lowercase().as_str())
        && event.roles.get("patient").map(String::as_str)
            == Some(row.patient.to_lowercase().as_str())
}

fn load(path: &Path) -> Vec<Row> {
    fs::read_to_string(path)
        .expect("event gold")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            Row {
                sentence: fields[0].to_string(),
                kind: fields[1].to_string(),
                voice: fields[2].to_string(),
                agent: fields[3].to_string(),
                patient: fields[4].to_string(),
                status: fields[5].to_string(),
            }
        })
        .collect()
}

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}
