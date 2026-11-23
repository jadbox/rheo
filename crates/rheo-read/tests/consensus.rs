//! The consensus gate: a committed single parse can answer an ambiguous
//! question; the gate must abstain when the plausible readings disagree, and
//! keep the unambiguous answers.
//!
//! The baseline is the old single-shot `compile` + `select`; the consensus is
//! `reply_with_text`.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query::{self, Reply, clause};
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn dune_consensus_abstains_on_competing_readings() {
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text not found; set RHEO_DUNE_TEXT");
        return;
    };
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_ask(&wordnet_dir, None).expect("wordnet");
    let report = index::build_filtered(&text, None, Some(&wordnet));
    let graph = graph::build(&text, &report, &wordnet);

    // Each of these has two plausible slot readings; the old parser committed
    // to one. The gate must refuse, not choose.
    let ambiguous = [
        "Who did Stilgar kill Agarves?",
        "Who did Jessica see Alia with?",
        "Who did Jessica tell Javid about?",
    ];
    // The same surface without the second reading must still answer.
    let controls = [
        ("Who did Stilgar kill?", "Stilgar had killed Agarves"),
        ("Who killed Agarves?", "Stilgar had killed Agarves"),
        (
            "Who did Jessica see?",
            "Jessica glanced around her, saw Alia",
        ),
        ("Who did Stilgar send?", "Stilgar has sent Duncan Idaho"),
    ];

    let mut baseline_answered = 0usize;
    for question in ambiguous {
        let selection = clause::compile(question, &report, &graph, &wordnet)
            .unwrap_or_else(|unparsed| panic!("{question}: baseline parse: {unparsed}"));
        let events = clause::select(&report, &graph, &selection);
        assert!(
            !events.is_empty(),
            "{question}: the baseline did not commit to an answer"
        );
        baseline_answered += 1;
        let reply = ask(question, &report, &graph, &wordnet, &text);
        assert_eq!(
            reply.verdict.status(),
            "unknown",
            "{question}: expected a competing-reading refusal\n{}",
            reply
        );
        let reason = reply.reason().unwrap_or_default();
        assert!(
            reason.contains("competing readings"),
            "{question}: reason `{reason}`"
        );
    }

    let mut controls_ok = 0usize;
    for (question, quote) in controls {
        let reply = ask(question, &report, &graph, &wordnet, &text);
        let cited = reply.rows().iter().any(|row| row.quote.contains(quote));
        assert!(
            reply.verdict.status() == "answer" && cited,
            "{question}: expected a cited answer with `{quote}`\n{}",
            reply
        );
        controls_ok += 1;
    }

    println!(
        "consensus: ambiguous={} baseline_answered={baseline_answered} \
         controls={} correct={controls_ok}",
        ambiguous.len(),
        controls.len()
    );
}

fn ask(
    question: &str,
    report: &index::IndexReport,
    graph: &graph::GraphReport,
    wordnet: &WordNet,
    text: &str,
) -> Reply {
    match query::reply_with_text(question, report, graph, wordnet, None, Some(text)) {
        Ok(reply) => reply,
        Err(message) => Reply::refused(question, message),
    }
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
    None
}
