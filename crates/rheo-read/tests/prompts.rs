//! A hand-checked prompt gold over Dune: the classes a deterministic clause
//! parser must answer or refuse.
//!
//! The gold is authored from the novel and the ledger. `answer` rows must cite
//! exactly the expected facts; `unknown` and `refused` rows must cite nothing.
//! A non-answer that still prints rows is a false answer, never a near miss.
#![cfg(feature = "derived-gold")]

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query::{self, Reply};
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

struct Prompt {
    question: String,
    status: String,
    ids: Vec<String>,
}

#[test]
fn dune_prompt_gold_answers_or_refuses() {
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text not found; set RHEO_DUNE_TEXT");
        return;
    };
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let gold_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../rheo-reason/tests/gold/dune-role-prompts.tsv");
    let gold = load_gold(&gold_path).expect("prompt gold");
    let wordnet = WordNet::load_ask(&wordnet_dir, None).expect("wordnet");
    let report = index::build_filtered(&text, None, Some(&wordnet));
    let graph = graph::build(&text, &report, &wordnet);

    let mut exact = 0usize;
    let mut false_answers = 0usize;
    let mut misses = Vec::new();
    for row in &gold {
        let reply = match query::reply_with_text(
            &row.question,
            &report,
            &graph,
            &wordnet,
            None,
            Some(&text),
        ) {
            Ok(reply) => reply,
            Err(message) => Reply::refused(&row.question, message),
        };
        let status = reply.verdict.status();
        let mut ids = reply
            .rows()
            .into_iter()
            .filter_map(|row| row.id)
            .collect::<Vec<_>>();
        ids.sort();
        let mut wanted = row.ids.clone();
        wanted.sort();
        if row.status != "answer" && !ids.is_empty() {
            false_answers += 1;
            misses.push(format!(
                "{}: expected {}, got answer with {}",
                row.question,
                row.status,
                ids.join(",")
            ));
            continue;
        }
        if row.status == "answer" {
            if status != "answer" || ids != wanted {
                misses.push(format!(
                    "{}: expected answer {}, got {} {}",
                    row.question,
                    wanted.join(","),
                    status,
                    ids.join(",")
                ));
                continue;
            }
        } else if status != row.status {
            misses.push(format!(
                "{}: expected {}, got {}",
                row.question, row.status, status
            ));
            continue;
        }
        exact += 1;
    }
    let total = gold.len();
    let answers = gold.iter().filter(|row| row.status == "answer").count();
    let unknowns = gold.iter().filter(|row| row.status == "unknown").count();
    let refused = gold.iter().filter(|row| row.status == "refused").count();
    println!(
        "dune prompt gold: rows={total} exact={exact} ({:.2}) answer={answers} unknown={unknowns} \
         refused={refused} false_answers={false_answers}",
        exact as f64 / total as f64
    );
    for miss in &misses {
        println!("  {miss}");
    }
    assert_eq!(false_answers, 0, "a non-answer printed rows");
    assert!(
        exact as f64 / total as f64 >= 0.90,
        "prompt accuracy regressed below 0.90"
    );
}

fn load_gold(path: &Path) -> Result<Vec<Prompt>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in input.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 4 {
            return Err(format!(
                "{}:{}: expected question, status, ids, evidence",
                path.display(),
                index + 1
            ));
        }
        let ids = if fields[2] == "-" {
            Vec::new()
        } else {
            fields[2].split(',').map(str::to_string).collect()
        };
        rows.push(Prompt {
            question: fields[0].to_string(),
            status: fields[1].to_string(),
            ids,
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
