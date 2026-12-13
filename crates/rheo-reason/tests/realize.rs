//! Proof-to-text projection: every sentence names a proven atom, a lexicon
//! phrase, and a source span. A missing phrase refuses; `Unknown` is silent.
#![cfg(feature = "derived-lexicons")]

mod common;

use common::gold::atom;
use rheo_reason::realize::{RealizeError, realize, realize_answer};
use rheo_reason::translator::Lexicon;
use rheo_reason::{Answer, evaluate, parse_program};
use std::path::Path;

const LEXICON: &str = include_str!("../../../corpora/lexicon/dzogchen-paths.lex");

fn knowledge() -> rheo_reason::Knowledge {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/dzogchen-paths.rhl");
    let source = std::fs::read_to_string(path).expect("paths fixture reads");
    evaluate(&parse_program(&source).expect("paths fixture parses"))
        .expect("paths fixture evaluates")
}

#[test]
fn sentences_are_grounded_in_proofs_and_spans() {
    let lexicon = Lexicon::parse(LEXICON).expect("paths lexicon parses");
    let knowledge = knowledge();

    for (query, expected) in [
        (
            "asserts(a, c_path_accumulation)",
            "The text asserts that the path of accumulation.",
        ),
        (
            "holds(s_dzogchen, c_five_paths)",
            "In dzogpa chenpo, the five paths are completed in the instant realization of intrinsic awareness.",
        ),
        (
            "scoped_claim(a, c_five_paths, s_dzogchen)",
            "In dzogpa chenpo, the text asserts that the five paths are completed in the instant realization of intrinsic awareness.",
        ),
        (
            "supported_claim(a, c_no_renunciation)",
            "The text supports the claim that dzogpa chenpo does not despise virtuous activities.",
        ),
        (
            "refuted_claim(a, c_not_pure)",
            "The text refutes the claim that dzogpa chenpo is not pure doctrine.",
        ),
        (
            "grounds(a, g_paltul)",
            "The argument is grounded in paltul jigmed chokyi wangpo writes.",
        ),
        (
            "paths(a, p_five_paths)",
            "The argument concerns the five paths.",
        ),
        (
            "manifests(a, f_buddhahood)",
            "The argument manifests buddhahood.",
        ),
    ] {
        let query = atom(query);
        let Answer::Proven { root, .. } = knowledge.answer(&query) else {
            panic!("{} is not proven", query.key());
        };
        let sentence = realize(&lexicon, &knowledge, &query, root).expect("sentence realizes");
        assert_eq!(sentence.text, expected);
        assert_eq!(sentence.root, root);
        assert_eq!(
            knowledge.proofs.nodes[root].atom.key(),
            query.key(),
            "sentence root is the query proof"
        );
        assert!(
            matches!(sentence.span.as_str(), "dz:p50" | "dz:p51"),
            "cited span is a page: {}",
            sentence.span
        );
    }
}

#[test]
fn missing_phrase_refuses_and_unknown_is_silent() {
    let mut lexicon = Lexicon::parse(LEXICON).expect("paths lexicon parses");
    let knowledge = knowledge();

    // The query is proven, but the claim has no phrase.
    lexicon
        .constants
        .retain(|constant| constant.value != "c_five_paths");
    let query = atom("holds(s_dzogchen, c_five_paths)");
    let Answer::Proven { root, .. } = knowledge.answer(&query) else {
        panic!("five paths is proven");
    };
    assert_eq!(
        realize(&lexicon, &knowledge, &query, root),
        Err(RealizeError::MissingPhrase("c_five_paths".to_string()))
    );

    // Unknown produces no sentence.
    let unknown = atom("asserts(a, c_despises_virtue)");
    assert!(matches!(knowledge.answer(&unknown), Answer::Unknown { .. }));
    assert_eq!(
        realize_answer(&lexicon, &knowledge, &unknown, usize::MAX),
        Ok(None)
    );
}
