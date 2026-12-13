//! Data voice coverage: every public proven answer in the Dzogchen corpus
//! becomes a cited sentence; every unknown stays silent.
//!
//! This is not a translation score. It checks that the proof-to-text surface
//! covers the accepted answer predicates, with a proof root and a page span.
#![cfg(feature = "derived-lexicons")]

mod common;

use common::gold::{Expect, load_expected};
use rheo_reason::realize::{realize, realize_answer};
use rheo_reason::translator::Lexicon;
use rheo_reason::{Answer, evaluate, parse_program};
use std::path::Path;

const SLICES: &[(&str, &str)] = &[
    ("dzogchen-introduction", "corpora/lexicon/dzogchen.lex"),
    (
        "dzogchen-continuum",
        "corpora/lexicon/dzogchen-continuum.lex",
    ),
    (
        "dzogchen-outer-inner",
        "corpora/lexicon/dzogchen-outer-inner.lex",
    ),
    ("dzogchen-inner", "corpora/lexicon/dzogchen-inner.lex"),
    ("dzogchen-mengagde", "corpora/lexicon/dzogchen-mengagde.lex"),
    ("dzogchen-paths", "corpora/lexicon/dzogchen-paths.lex"),
];

#[test]
fn every_proven_answer_speaks_and_every_unknown_is_silent() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut proven = 0usize;
    let mut spoken = 0usize;
    let mut unknown = 0usize;
    let mut silent = 0usize;
    for (name, lexicon_path) in SLICES {
        let source = std::fs::read_to_string(root.join(format!("tests/gold/{name}.rhl")))
            .expect("slice reads");
        let program = parse_program(&source).expect("slice parses");
        let knowledge = evaluate(&program).expect("slice evaluates");
        let lexicon = Lexicon::parse(
            &std::fs::read_to_string(root.join("../..").join(lexicon_path)).expect("lexicon reads"),
        )
        .expect("lexicon parses");
        let expected = load_expected(&root.join(format!("tests/gold/{name}.expected")));

        for (query, expectation) in expected {
            match expectation {
                Expect::Proven(tier) => {
                    proven += 1;
                    let Answer::Proven { tier: actual, root } = knowledge.answer(&query) else {
                        panic!("{} is not proven", query.key());
                    };
                    assert_eq!(actual, tier, "{} tier", query.key());
                    let sentence = realize(&lexicon, &knowledge, &query, root)
                        .unwrap_or_else(|error| panic!("{}: {error}", query.key()));
                    assert!(!sentence.text.is_empty(), "{} empty sentence", query.key());
                    assert!(
                        sentence.span.starts_with("dz:p"),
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
                    spoken += 1;
                }
                Expect::Unknown(_) => {
                    unknown += 1;
                    assert_eq!(
                        realize_answer(&lexicon, &knowledge, &query, usize::MAX)
                            .unwrap_or_else(|error| panic!("{}: {error}", query.key())),
                        None,
                        "{} must stay silent",
                        query.key()
                    );
                    silent += 1;
                }
                Expect::Contradiction => panic!("{}: unexpected contradiction", query.key()),
            }
        }
    }
    assert_eq!(proven, spoken, "every proven answer speaks");
    assert_eq!(unknown, silent, "every unknown is silent");
    println!(
        "voice coverage: slices={} proven={spoken}/{proven} unknown_silent={silent}/{unknown}",
        SLICES.len()
    );
}
