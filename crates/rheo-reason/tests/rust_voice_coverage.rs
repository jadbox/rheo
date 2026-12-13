//! Rust voice coverage: every public accepted/rejected answer has a cited
//! sentence, in both the base and boundary probes.
#![cfg(feature = "derived-lexicons")]

mod common;

use common::gold::atom;
use rheo_reason::realize::realize;
use rheo_reason::translator::Lexicon;
use rheo_reason::{Answer, evaluate, parse_program};

const LEXICON: &str = include_str!("../../../corpora/lexicon/rust-ownership.lex");

struct Fixture {
    name: &'static str,
    source: &'static str,
    manifest: &'static str,
}

const FIXTURES: &[Fixture] = &[
    Fixture {
        name: "rust-ownership",
        source: include_str!("gold/rust-ownership.rhl"),
        manifest: include_str!("gold/rust-ownership.tsv"),
    },
    Fixture {
        name: "rust-ownership-boundary",
        source: include_str!("gold/rust-ownership-boundary.rhl"),
        manifest: include_str!("gold/rust-ownership-boundary.tsv"),
    },
];

#[test]
fn every_rust_verdict_speaks() {
    let lexicon = Lexicon::parse(LEXICON).expect("rust lexicon parses");
    let mut accepted = 0usize;
    let mut rejected = 0usize;
    for fixture in FIXTURES {
        let program = parse_program(fixture.source).expect("rust fixture parses");
        let knowledge = evaluate(&program).expect("rust fixture evaluates");
        for line in fixture.manifest.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 5, "bad manifest row: {line}");
            let snippet = fields[0];
            let query = if fields[1] == "accept" {
                accepted += 1;
                atom(&format!("accepted({snippet})"))
            } else {
                rejected += 1;
                atom(&format!("rejected({snippet}, {})", fields[2]))
            };
            let Answer::Proven { root, .. } = knowledge.answer(&query) else {
                panic!("{}: {} is not proven", fixture.name, query.key());
            };
            let sentence = realize(&lexicon, &knowledge, &query, root)
                .unwrap_or_else(|error| panic!("{}: {error}", query.key()));
            assert!(!sentence.text.is_empty());
            assert!(
                sentence.span.starts_with("rust:p"),
                "{} span {}",
                query.key(),
                sentence.span
            );
            assert_eq!(
                knowledge.proofs.nodes[root].atom.key(),
                query.key(),
                "{} root",
                query.key()
            );
        }
    }
    assert_eq!(accepted, 10, "ten accepted snippets");
    assert_eq!(rejected, 10, "ten rejected snippets");
    println!(
        "rust voice: fixtures={} accepted={accepted} rejected={rejected} spoken=20/20",
        FIXTURES.len()
    );
}
