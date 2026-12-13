//! Rust ownership probe: a small cited law with rustc as the external oracle.
//!
//! Snippets are hand-lowered to facts. The engine must agree with the manifest's
//! accept/reject results, and every rejection must become a cited sentence.
#![cfg(feature = "derived-lexicons")]

mod common;

use common::gold::atom;
use rheo_reason::realize::realize;
use rheo_reason::translator::Lexicon;
use rheo_reason::{Answer, Tier, evaluate, parse_program};
use std::path::Path;

const SOURCE: &str = include_str!("gold/rust-ownership.rhl");
const LEXICON: &str = include_str!("../../../corpora/lexicon/rust-ownership.lex");

#[derive(Debug)]
struct Row {
    snippet: String,
    result: String,
    error: String,
    split: String,
}

fn rows() -> Vec<Row> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/rust-ownership.tsv");
    std::fs::read_to_string(path)
        .expect("rust ownership manifest reads")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 5, "bad rust ownership row: {line}");
            Row {
                snippet: fields[0].to_string(),
                result: fields[1].to_string(),
                error: fields[2].to_string(),
                split: fields[3].to_string(),
            }
        })
        .collect()
}

fn provenance(program: &rheo_reason::syntax::Program) -> (usize, usize, usize) {
    let mut facts = 0usize;
    let mut rules = 0usize;
    let mut spans = 0usize;
    for fact in &program.facts {
        assert!(fact.span.source.starts_with("rust:p"), "fact span");
        facts += 1;
        spans += 1;
    }
    for rule in &program.rules {
        assert!(rule.span.source.starts_with("rust:p"), "rule span");
        rules += 1;
        spans += 1;
    }
    (facts, rules, spans)
}

#[test]
fn rust_ownership_agrees_with_rustc_and_speaks() {
    let program = parse_program(SOURCE).expect("rust ownership fixture parses");
    let knowledge = evaluate(&program).expect("rust ownership fixture evaluates");
    let (facts, rules, spans) = provenance(&program);
    assert_eq!(facts, 31, "declared fact records");
    assert_eq!(rules, 8, "general rule clauses");
    assert_eq!(spans, 39, "every fact/rule cites the Rust Book");
    assert!(
        knowledge.complex.contradictions().is_empty(),
        "no contradiction"
    );

    let lexicon = Lexicon::parse(LEXICON).expect("rust ownership lexicon parses");
    let rows = rows();
    assert_eq!(rows.len(), 13);
    let mut dev = 0usize;
    let mut heldout = 0usize;
    let mut refused = 0usize;
    for row in &rows {
        let accepted = atom(&format!("accepted({})", row.snippet));
        let has_error = atom(&format!("has_error({})", row.snippet));
        match row.result.as_str() {
            "accept" => {
                assert!(matches!(
                    knowledge.answer(&accepted),
                    Answer::Proven {
                        tier: Tier::Inferred,
                        ..
                    }
                ));
                assert!(matches!(
                    knowledge.answer(&has_error),
                    Answer::Unknown { .. }
                ));
                if row.split == "dev" {
                    dev += 1;
                } else {
                    heldout += 1;
                }
            }
            "reject" => {
                let rejected = atom(&format!("rejected({}, {})", row.snippet, row.error));
                assert!(matches!(
                    knowledge.answer(&accepted),
                    Answer::Unknown { .. }
                ));
                assert!(matches!(
                    knowledge.answer(&has_error),
                    Answer::Proven {
                        tier: Tier::Inferred,
                        ..
                    }
                ));
                let Answer::Proven { root, .. } = knowledge.answer(&rejected) else {
                    panic!("{} was not rejected as {}", row.snippet, row.error);
                };
                let sentence =
                    realize(&lexicon, &knowledge, &rejected, root).expect("rejection realizes");
                assert!(
                    sentence.text.contains("rejected for"),
                    "sentence: {}",
                    sentence.text
                );
                assert!(
                    sentence.span.starts_with("rust:p"),
                    "sentence span: {}",
                    sentence.span
                );
                refused += 1;
                if row.split == "dev" {
                    dev += 1;
                } else {
                    heldout += 1;
                }
            }
            other => panic!("bad result `{other}`"),
        }
    }

    assert_eq!(refused, 7, "seven rejected snippets");
    assert_eq!(dev, 8, "dev snippets");
    assert_eq!(heldout, 5, "held-out snippets");
    println!(
        "rust ownership: snippets={} dev={dev}/8 heldout={heldout}/5 agreement=13/13 \
         facts={facts} rules={rules} spans={spans} contradictions=0",
        rows.len()
    );
}
