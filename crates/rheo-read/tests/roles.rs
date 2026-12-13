//! A hand-checked relation/role gold over Dune.
//!
//! The gold asks whether the reader binds the agent and the patient of the
//! surface verb. Most objects in the book are not entities (`sent a stare at
//! Harah`, `contained every bit of knowledge`); a reader must not bind the
//! later entity in a prepositional phrase.
#![cfg(feature = "derived-gold")]

use rheo_read::graph::{self, EventRow};
use rheo_read::index;
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

struct Gold {
    page: usize,
    predicate: String,
    agent: String,
    patient: String,
    sentence: String,
}

#[test]
fn dune_role_gold_measures_binding() {
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text not found; set RHEO_DUNE_TEXT");
        return;
    };
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let gold_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../rheo-reason/tests/gold/dune-role-gold.tsv");
    let gold = load_gold(&gold_path).expect("role gold");
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let index = index::build_filtered(&text, None, Some(&wordnet));
    let graph = graph::build(&text, &index, &wordnet);
    let events: Vec<&EventRow> = graph.admitted().collect();

    let mut found = 0usize;
    let mut agent_ok = 0usize;
    let mut patient_ok = 0usize;
    let mut exact = 0usize;
    let mut misses = Vec::new();
    for row in &gold {
        let wanted = normalize(&row.sentence);
        let head: String = wanted.chars().take(60).collect();
        let Some(event) = events.iter().find(|event| {
            if event.page != row.page || event.kind != row.predicate {
                return false;
            }
            let sentence = normalize(&event.sentence);
            sentence == wanted || sentence.starts_with(&head)
        }) else {
            if row.agent == "-" && row.patient == "-" {
                // No role can be bound: dropping the event is the correct
                // answer, not a missing gold row.
                found += 1;
                agent_ok += 1;
                patient_ok += 1;
                exact += 1;
            } else {
                misses.push(format!(
                    "p{} {} missing: {}",
                    row.page, row.predicate, row.sentence
                ));
            }
            continue;
        };
        found += 1;
        let agent = event.roles.get("agent").map(String::as_str).unwrap_or("-");
        let patient = event
            .roles
            .get("patient")
            .map(String::as_str)
            .unwrap_or("-");
        let a = agent == row.agent;
        let p = patient == row.patient;
        agent_ok += usize::from(a);
        patient_ok += usize::from(p);
        exact += usize::from(a && p);
        if !(a && p) {
            misses.push(format!(
                "p{} {} gold=({}, {}) reader=({agent}, {patient})",
                row.page, row.predicate, row.agent, row.patient
            ));
        }
    }
    let total = gold.len();
    println!(
        "dune role gold: rows={total} found={found} agent={agent_ok} patient={patient_ok} exact={exact} \
         agent={:.2} patient={:.2} exact={:.2}",
        agent_ok as f64 / total as f64,
        patient_ok as f64 / total as f64,
        exact as f64 / total as f64
    );
    for miss in misses.iter().take(12) {
        println!("  {miss}");
    }
    // The 5 remaining misses are heading-contaminated and fronted-PP rows
    // (p13 send/sit, p27 feel, p38 give, p75 see); they are recorded, not hidden.
    assert!(found >= 45, "gold rows not matched: {misses:?}");
    // The 2 residual rows are the embedded gerund (`p58 ask`) and the merged
    // quote (`p75 see`); they are printed, not hidden.
    assert!(
        patient_ok as f64 / total as f64 >= 0.90,
        "patient binding regressed below 0.90"
    );
    assert!(
        exact as f64 / total as f64 >= 0.90,
        "exact binding regressed below 0.90"
    );
}

fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn load_gold(path: &Path) -> Result<Vec<Gold>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in input.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 5 {
            return Err(format!(
                "{}:{}: expected page, predicate, agent, patient, sentence",
                path.display(),
                index + 1
            ));
        }
        rows.push(Gold {
            page: fields[0]
                .parse()
                .map_err(|_| format!("{}:{}: page", path.display(), index + 1))?,
            predicate: fields[1].to_string(),
            agent: fields[2].to_string(),
            patient: fields[3].to_string(),
            sentence: fields[4].to_string(),
        });
    }
    Ok(rows)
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
    // Prefer the discovery text the ledger was built from: it has the same
    // line wrapping and page breaks as the gold's sentences.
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
    let candidates = [
        PathBuf::from(&home)
            .join(".cache/rheo-llm/Frank_Herbert_-_Children_of_Dune-dd621ba85d2706e7.txt"),
        PathBuf::from(&home)
            .join(".cache/rheo-llm/Frank_Herbert_-_Children_of_Dune-86769b1e3f750b1f.txt"),
    ];
    for path in candidates {
        if let Ok(text) = fs::read_to_string(&path) {
            return Some(text);
        }
    }
    None
}
