//! Translator admission: candidates are Hypothesized, the definitional gate is
//! their proof obligation, and only admitted clauses become Observed.
#![cfg(feature = "derived-lexicons")]

use rheo_reason::Tier;
use rheo_reason::translator::{
    ClauseBasis, DefinitionalGate, Lexicon, RefusalReason, Schema, Translation, admit, translate,
    translate_candidates, translate_open_candidates,
};

const LEXICON: &str = include_str!("../../../corpora/lexicon/html5.lex");
const GATE: &str = include_str!("gold/html5-definitional-vocab.tsv");

fn lexicon_without(pred: &str, value: &str) -> Lexicon {
    let mut lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    lexicon
        .constants
        .retain(|constant| !(constant.pred == pred && constant.value == value));
    lexicon
}

#[test]
fn exact_lexicon_candidate_is_hypothesized_until_admitted() {
    let schema = Schema::html5();
    let lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    let candidates = translate_candidates(
        &schema,
        &lexicon,
        Some("a"),
        "Categories: Flow content",
        "html5:p15",
    );
    let clauses = candidates.candidates().expect("candidates");
    assert_eq!(clauses.len(), 1);
    assert_eq!(clauses[0].tier(), Tier::Hypothesized);
    assert_eq!(clauses[0].basis(), &ClauseBasis::Lexicon);
    assert!(candidates.clauses().is_none());

    let admitted = admit(&schema, &lexicon, None, candidates);
    let clauses = admitted.clauses().expect("admitted");
    assert_eq!(clauses.len(), 1);
    assert_eq!(clauses[0].tier(), Tier::Observed);
    assert_eq!(clauses[0].basis(), &ClauseBasis::Lexicon);
}

#[test]
fn proposal_is_a_candidate_and_the_gate_admits_it() {
    let schema = Schema::html5();
    let lexicon = lexicon_without("category", "embedded_content");
    let gate = DefinitionalGate::parse(GATE).expect("gate parses");
    let candidates = translate_open_candidates(
        &schema,
        &lexicon,
        &gate,
        Some("canvas"),
        "Categories: embedded content",
        "html5:p34",
    );
    let clauses = candidates.candidates().expect("candidate");
    assert_eq!(clauses.len(), 1);
    assert_eq!(clauses[0].tier(), Tier::Hypothesized);
    match clauses[0].basis() {
        ClauseBasis::Definitional {
            pred,
            constant,
            evidence,
        } => {
            assert_eq!(pred, "category");
            assert_eq!(constant, "embedded_content");
            assert!(
                evidence.contains("html5:p34:canvas:Categories"),
                "{evidence}"
            );
        }
        other => panic!("expected definitional basis, got {other:?}"),
    }

    let admitted = admit(&schema, &lexicon, Some(&gate), candidates);
    let clauses = admitted.clauses().expect("admitted");
    assert_eq!(clauses.len(), 1);
    assert_eq!(clauses[0].tier(), Tier::Observed);
    assert_eq!(clauses[0].key(), "category(canvas,embedded_content)");
}

#[test]
fn an_unsupported_proposal_is_refused_at_admission() {
    let schema = Schema::html5();
    let lexicon = lexicon_without("category", "embedded_content");
    let weak_gate = DefinitionalGate::parse("category\tflow_content\tflow content\thtml5:p15")
        .expect("weak gate parses");
    let candidates = translate_open_candidates(
        &schema,
        &lexicon,
        &weak_gate,
        Some("canvas"),
        "Categories: embedded content",
        "html5:p34",
    );
    let admitted = admit(&schema, &lexicon, Some(&weak_gate), candidates);
    match admitted {
        Translation::Refusal { span, reason } => {
            assert_eq!(span, "html5:p34");
            assert_eq!(
                reason,
                RefusalReason::GateRefused {
                    pred: "category".to_string(),
                    constant: "embedded_content".to_string()
                }
            );
        }
        other => panic!("expected gate refusal, got {other:?}"),
    }
}

#[test]
fn direct_translation_still_returns_admitted_observed_clauses() {
    let schema = Schema::html5();
    let lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    let translation = translate(
        &schema,
        &lexicon,
        Some("a"),
        "Categories: Flow content",
        "html5:p15",
    );
    let clauses = translation.clauses().expect("admitted");
    assert_eq!(clauses.len(), 1);
    assert_eq!(clauses[0].tier(), Tier::Observed);
    assert_eq!(clauses[0].basis(), &ClauseBasis::Lexicon);
}
