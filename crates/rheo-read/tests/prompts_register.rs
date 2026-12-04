//! A held-out register gold: the same definitions asked conversationally and
//! with a technical modal. The questions are authored from the text; a row
//! passes only when it cites the same page and quote as the plain lookup.
//!
//! The indirect form (`Can you tell me what X is?`) is a *register*, not a new
//! claim: the reader must reduce it to the lookup it names.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query::{self, Reply};
use rheo_read::wordnet::WordNet;
use std::path::{Path, PathBuf};

const DOC: &str = "corpora/text/dzogchen-atiyoga.txt";

/// (question, page, quote) — the quote is the plain lookup's citation.
const ROWS: [(&str, usize, &str); 12] = [
    (
        "Can you tell me what the Primordial Basis is?",
        42,
        "primordially pure like an immaculate crystal",
    ),
    (
        "I'd like to know what the Primordial Basis is.",
        42,
        "primordially pure like an immaculate crystal",
    ),
    (
        "According to the text, what is the Primordial Basis?",
        42,
        "primordially pure like an immaculate crystal",
    ),
    (
        "Can you tell me what Atiyoga is?",
        42,
        "Three Divisions of Atiyoga",
    ),
    (
        "I'd like to know what Atiyoga is.",
        42,
        "Three Divisions of Atiyoga",
    ),
    (
        "According to the text, what is Atiyoga?",
        42,
        "Three Divisions of Atiyoga",
    ),
    (
        "Can you tell me what Dzogchen is?",
        57,
        "Dzogchen, Mahamudra, Madhyamaka",
    ),
    (
        "I'd like to know what Dzogchen is.",
        57,
        "Dzogchen, Mahamudra, Madhyamaka",
    ),
    (
        "According to the text, what is Dzogchen?",
        57,
        "Dzogchen, Mahamudra, Madhyamaka",
    ),
    (
        "Can you tell me what rigpa is?",
        46,
        "In Rigpa Khuchug it is said",
    ),
    (
        "I'd like to know what rigpa is.",
        46,
        "In Rigpa Khuchug it is said",
    ),
    (
        "According to the text, what is rigpa?",
        46,
        "In Rigpa Khuchug it is said",
    ),
];

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    if path.is_dir() {
        return Some(path);
    }
    assert!(
        std::env::var_os("RHEO_REQUIRE_INPUTS").is_none(),
        "WordNet is required for the register gold: {}",
        path.display()
    );
    None
}

fn document() -> Option<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(DOC);
    let text = std::fs::read_to_string(&path).ok();
    assert!(
        text.is_some() || std::env::var_os("RHEO_REQUIRE_INPUTS").is_none(),
        "the document is required for the register gold: {}",
        path.display()
    );
    text
}

fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[test]
fn a_paraphrased_lookup_cites_the_same_claim() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let Some(text) = document() else {
        eprintln!("skip: {DOC} not found");
        return;
    };
    let wordnet = WordNet::load_ask(&dir, None).expect("wordnet");
    let report = index::build_filtered(&text, None, Some(&wordnet));
    let graph = graph::build(&text, &report, &wordnet);

    let mut exact = 0usize;
    let mut misses = Vec::new();
    for (question, page, quote) in ROWS {
        let reply =
            match query::reply_with_text(question, &report, &graph, &wordnet, None, Some(&text)) {
                Ok(reply) => reply,
                Err(reason) => Reply::refused(question, reason),
            };
        let cited = reply
            .rows()
            .iter()
            .any(|row| row.page == page && normalize(&row.quote).contains(&normalize(quote)));
        if cited {
            exact += 1;
        } else {
            let seen = reply
                .rows()
                .iter()
                .map(|row| format!("p{}:{}", row.page, row.quote))
                .collect::<Vec<_>>()
                .join(" | ");
            misses.push(format!("{question} ({}): {seen}", reply.verdict.status()));
        }
    }
    println!("register gold: {exact}/{} exact registers", ROWS.len());
    assert!(
        misses.is_empty(),
        "{} register(s) missed:\n{}",
        misses.len(),
        misses.join("\n")
    );
}
