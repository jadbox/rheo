//! Dzogchen withheld-vocabulary recovery through the source-attested gate.
//!
//! The exact lexicon removes five values. A deterministic role-prefix proposer
//! supplies a candidate; the gate attests only the source-backed
//! `(predicate, constant)` pairs. Recovery and refusal are measured separately.
#![cfg(feature = "derived-lexicons")]

mod common;

use common::gold::{load_gold, schema};
use rheo_reason::Tier;
use rheo_reason::translator::{
    ClauseBasis, DefinitionalGate, Lexicon, RefusalReason, Translation, admit, propose_constant,
    translate_with_proposer_candidates,
};

const GOLD: &str = include_str!("gold/dzogchen-withheld.gold");
const LEXICON: &str = include_str!("../../../corpora/lexicon/dzogchen-outer-inner.lex");
const GATE: &str = include_str!("gold/dzogchen-withheld-gate.tsv");

/// Values removed from every predicate role in the exact lexicon.
const WITHHELD: &[&str] = &[
    "c_outer_purity",
    "c_inner_equalness",
    "c_outer_vase_empowerment",
    "c_inner_secret_empowerment",
    "f_five_families",
];

/// A deterministic role-prefix proposer. It does not know the source; the gate
/// decides whether the candidate is attested.
fn propose(pred: &str, surface: &str) -> Option<String> {
    let stem = propose_constant(surface)?;
    let prefix = match pred {
        "asserts" | "supports" | "holds" | "obscures" => "c_",
        "refutes" | "thesis_claim" => "t_",
        "scopes" => "s_",
        "grounds" => "g_",
        "paths" => "p_",
        "manifests" => "f_",
        _ => return None,
    };
    Some(format!("{prefix}{stem}"))
}

#[test]
fn withheld_values_recover_only_through_the_gate() {
    let records = load_gold(GOLD);
    assert_eq!(records.len(), 9, "withheld gold size");
    let positives = records.iter().filter(|record| !record.refuse).count();
    let refusals = records.len() - positives;
    assert_eq!(positives, 5);
    assert_eq!(refusals, 4);

    let schema = schema();
    let mut lexicon = Lexicon::parse(LEXICON).expect("outer/inner lexicon parses");
    let before = lexicon.constants.len();
    lexicon
        .constants
        .retain(|constant| !WITHHELD.iter().any(|value| constant.value == *value));
    let ablated = before - lexicon.constants.len();
    assert_eq!(ablated, 11, "all roles of the five values are removed");

    let gate = DefinitionalGate::parse(GATE).expect("withheld gate parses");
    assert_eq!(gate.len(), 5, "five attested values");

    let (mut recovered, mut gate_accepts, false_accepts, mut refusals_ok, mut spans) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    for record in &records {
        let candidates = translate_with_proposer_candidates(
            &schema,
            &lexicon,
            &gate,
            &propose,
            Some(&record.subject),
            &record.surface,
            &record.span,
        );
        let admitted = admit(&schema, &lexicon, Some(&gate), candidates);
        if record.refuse {
            match admitted {
                Translation::Refusal {
                    span,
                    reason: RefusalReason::GateRefused { .. },
                } => {
                    assert_eq!(span, record.span, "{} span", record.id);
                    refusals_ok += 1;
                }
                other => panic!("{} was not gate-refused: {other:?}", record.id),
            }
            continue;
        }

        let clauses = admitted
            .clauses()
            .unwrap_or_else(|| panic!("{} did not admit", record.id));
        assert_eq!(clauses.len(), 1, "{} clause count", record.id);
        let clause = &clauses[0];
        assert_eq!(clause.key(), record.expected[0].key(), "{} key", record.id);
        assert_eq!(clause.span, record.span, "{} span", record.id);
        assert_eq!(clause.tier(), Tier::Observed, "{} tier", record.id);
        match clause.basis() {
            ClauseBasis::Definitional {
                pred,
                constant,
                evidence,
            } => {
                assert!(!pred.is_empty());
                assert!(WITHHELD.contains(&constant.as_str()));
                assert!(evidence.contains("dz:p22"), "{} evidence", record.id);
                gate_accepts += 1;
            }
            other => panic!("{} expected definitional basis, got {other:?}", record.id),
        }
        recovered += 1;
        spans += 1;
    }

    // Control: without the gate, the same candidates must refuse.
    let mut no_gate_refused = 0usize;
    for record in records.iter().filter(|record| !record.refuse) {
        let candidates = translate_with_proposer_candidates(
            &schema,
            &lexicon,
            &gate,
            &propose,
            Some(&record.subject),
            &record.surface,
            &record.span,
        );
        if admit(&schema, &lexicon, None, candidates).is_refusal() {
            no_gate_refused += 1;
        }
    }

    println!(
        "R6.8 dzogchen withheld: withheld=5 ablated={ablated} gate=5 \
         recovered={recovered}/{positives} gate_accepts={gate_accepts}/{positives} \
         false_accepts={false_accepts} refusals={refusals_ok}/{refusals} \
         no_gate_refused={no_gate_refused}/{positives} spans={spans}/{positives}"
    );
    assert_eq!(recovered, positives);
    assert_eq!(gate_accepts, positives);
    assert_eq!(false_accepts, 0);
    assert_eq!(refusals_ok, refusals);
    assert_eq!(no_gate_refused, positives);
    assert_eq!(spans, positives);
}
