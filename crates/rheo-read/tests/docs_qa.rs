//! A pinned docs Q&A surface: this repository's technical prose.
//!
//! Ignored by default (it is a measurement, not a regression gate). Each row
//! names the sentence that answers the question in the document, or `None`
//! when the document does not answer it. A row is `exact` when the cited rows
//! contain the expected sentence, `false` when the answer cites a different
//! sentence, and `refused` when the reader abstains.
//!
//! Run: `cargo test -p rheo-read --test docs_qa -- --ignored --nocapture`

use rheo_read::{graph, index, query, wordnet::WordNet};
use std::path::PathBuf;

fn wordnet() -> Option<WordNet> {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.is_dir() {
        return None;
    }
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).expect("wordnet"),
    )
}

const ROWS: [(&str, &str, Option<&str>); 15] = [
    (
        "README.md",
        "what does rheo read?",
        Some("reads a PDF or text"),
    ),
    (
        "README.md",
        "what is the strict gate?",
        Some("turns absence into a failure"),
    ),
    ("docs/testing.md", "what does the strict gate do?", None),
    (
        "skills.md",
        "who is Hydrogen?",
        Some("ask the Hydrogen AI model"),
    ),
    (
        "docs/whitepaper.md",
        "what is the query path?",
        Some("The table is the query path"),
    ),
    // A compound term whose full phrase is absent: cite its head, labelled.
    (
        "docs/whitepaper.md",
        "what is rheo philosophy?",
        Some("The partitions are the whole philosophy"),
    ),
    // A comparison cites the clauses that carry both terms.
    (
        "docs/whitepaper.md",
        "how is distinction different to flux?",
        Some("A fact is a distinction; a rule is its flux"),
    ),
    // The heading copula defines the term; `An abstraction needs a consumer
    // or a falsifier` elaborates it and is support, not the definition.
    (
        "AGENTS.md",
        "what is the consumer rule?",
        Some("The consumer rule is relaxed for this goal"),
    ),
    ("README.md", "what is the capital of France?", None),
    // A second family, not used to author the reader frames: decision notes.
    (
        "docs/decisions/0003-materialized-table.md",
        "what is the materialized closure?",
        Some("materialized closure is the table"),
    ),
    (
        "docs/decisions/0003-materialized-table.md",
        "what are ground queries?",
        Some("Ground queries are closure lookups"),
    ),
    (
        "docs/decisions/0085-prompt-clause-rules.md",
        "what is the matrix verb?",
        Some("A verb preceded by an infinitive"),
    ),
    (
        "docs/decisions/0121-local-service.md",
        "what does serve stop send?",
        Some("SIGTERM"),
    ),
    // The document says the library directory **stays** pure content; the
    // `plain files` sentence has the path as its subject. The refusal is
    // correct: the document does not assert `hold(library directory, …)`.
    (
        "docs/decisions/0104-global-library.md",
        "what does the library directory hold?",
        None,
    ),
    (
        "docs/decisions/0003-materialized-table.md",
        "what is the capital of France?",
        None,
    ),
];

#[test]
#[ignore = "measurement harness for the docs prose surface"]
fn docs_qa_reports_exact_false_and_refused() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut exact, mut false_answers, mut refused) = (0usize, 0usize, 0usize);
    for (file, question, expected) in ROWS {
        let text = std::fs::read_to_string(root.join(file)).expect("doc");
        let index = index::build(&text, None);
        let graph = graph::build(&text, &index, &wordnet);
        let rendered =
            match query::reply_with_text(question, &index, &graph, &wordnet, None, Some(&text)) {
                Ok(reply) => reply.to_string(),
                Err(reason) => format!("unknown: {reason}"),
            };
        // Compare on collapsed whitespace: the docs wrap sentences across
        // physical lines.
        let flat = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
        let rendered_flat = flat(&rendered);
        let answered = !rendered.starts_with("unknown:") && !rendered.starts_with("refused:");
        let outcome = match expected {
            None if !answered => {
                exact += 1;
                "exact (refused)"
            }
            None => {
                false_answers += 1;
                "false (answered an absent fact)"
            }
            Some(sentence) if rendered_flat.contains(&flat(sentence)) => {
                exact += 1;
                "exact"
            }
            Some(_) if answered => {
                false_answers += 1;
                "false (cited another sentence)"
            }
            Some(_) => {
                refused += 1;
                "refused"
            }
        };
        println!("{outcome}\t{file}\t{question}");
    }
    println!(
        "docs-qa: rows={} exact={exact} false={false_answers} refused={refused}",
        ROWS.len()
    );
}
