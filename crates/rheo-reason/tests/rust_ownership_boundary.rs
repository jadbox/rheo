//! Rust ownership boundary: combinations not used to author the first rules.
//!
//! One general rule was added (borrowed values cannot move); no per-snippet
//! rule. The batch is matched against rustc's accept/reject results.
#![cfg(feature = "derived-lexicons")]

mod common;

use common::gold::atom;
use rheo_reason::realize::realize;
use rheo_reason::translator::Lexicon;
use rheo_reason::{Answer, Tier, evaluate, parse_program};
use std::path::Path;

const SOURCE: &str = include_str!("gold/rust-ownership-boundary.rhl");
const LEXICON: &str = include_str!("../../../corpora/lexicon/rust-ownership.lex");

#[derive(Debug)]
struct Row {
    snippet: String,
    result: String,
    error: String,
}

fn rows() -> Vec<Row> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/rust-ownership-boundary.tsv");
    std::fs::read_to_string(path)
        .expect("rust boundary manifest reads")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 5, "bad boundary row: {line}");
            Row {
                snippet: fields[0].to_string(),
                result: fields[1].to_string(),
                error: fields[2].to_string(),
            }
        })
        .collect()
}

#[test]
fn rust_boundary_agrees_with_rustc() {
    let program = parse_program(SOURCE).expect("boundary fixture parses");
    let knowledge = evaluate(&program).expect("boundary fixture evaluates");
    assert_eq!(program.facts.len(), 20, "declared facts");
    assert_eq!(program.rules.len(), 9, "general rules");
    let spans: usize = program
        .facts
        .iter()
        .map(|fact| &fact.span)
        .chain(program.rules.iter().map(|rule| &rule.span))
        .inspect(|span| assert!(span.source.starts_with("rust:p"), "span {}", span.source))
        .count();
    assert_eq!(spans, 29, "every fact/rule cites the Rust Book");
    assert!(
        knowledge.complex.contradictions().is_empty(),
        "no contradiction"
    );

    let lexicon = Lexicon::parse(LEXICON).expect("rust lexicon parses");
    let rows = rows();
    assert_eq!(rows.len(), 7);
    let mut accepted = 0usize;
    let mut rejected = 0usize;
    for row in &rows {
        let accepted_atom = atom(&format!("accepted({})", row.snippet));
        let has_error = atom(&format!("has_error({})", row.snippet));
        match row.result.as_str() {
            "accept" => {
                assert!(matches!(
                    knowledge.answer(&accepted_atom),
                    Answer::Proven {
                        tier: Tier::Inferred,
                        ..
                    }
                ));
                assert!(matches!(
                    knowledge.answer(&has_error),
                    Answer::Unknown { .. }
                ));
                accepted += 1;
            }
            "reject" => {
                let rejected_atom = atom(&format!("rejected({}, {})", row.snippet, row.error));
                assert!(matches!(
                    knowledge.answer(&accepted_atom),
                    Answer::Unknown { .. }
                ));
                assert!(matches!(
                    knowledge.answer(&has_error),
                    Answer::Proven {
                        tier: Tier::Inferred,
                        ..
                    }
                ));
                let Answer::Proven { root, .. } = knowledge.answer(&rejected_atom) else {
                    panic!("{} was not rejected as {}", row.snippet, row.error);
                };
                let sentence = realize(&lexicon, &knowledge, &rejected_atom, root)
                    .expect("rejection realizes");
                assert!(sentence.text.contains("rejected for"));
                assert!(sentence.span.starts_with("rust:p"));
                rejected += 1;
            }
            other => panic!("bad result `{other}`"),
        }
    }
    assert_eq!(accepted, 4, "four accepted snippets");
    assert_eq!(rejected, 3, "three rejected snippets");
    println!(
        "rust boundary: snippets=7 agreement=7/7 accepted=4 rejected=3 \
         facts={} rules={} spans={spans} contradictions=0",
        program.facts.len(),
        program.rules.len()
    );
}
