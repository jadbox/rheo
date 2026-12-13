//! R6.2 deterministic proposer and definitional-evidence gate.
//!
//! The 12 held-out records that R6.1 refused use six category/context values
//! absent from the dev lexicon. A deterministic normalizer proposes a constant;
//! the gate accepts it only when the source's definitional vocabulary attests
//! the `(predicate, constant)` pair. The 5 undefined sentences must still
//! refuse.
#![cfg(feature = "derived-lexicons")]

use rheo_reason::translator::{
    Clause, DefinitionalGate, Lexicon, Schema, propose_constant, translate_open,
};
use rheo_reason::{ground, parse_atom};
use std::collections::{BTreeMap, BTreeSet};

const GOLD: &str = include_str!("gold/html5-heldout.gold");
const LEXICON: &str = include_str!("../../../corpora/lexicon/html5.lex");
const GATE: &str = include_str!("gold/html5-definitional-vocab.tsv");

#[derive(Debug, Clone)]
struct Record {
    id: String,
    kind: String,
    split: String,
    span: String,
    subject: Option<String>,
    surface: String,
    expected: Vec<Clause>,
    coverage: String,
}

fn load_gold() -> Vec<Record> {
    GOLD.lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("id\t"))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 9, "bad heldout row: {line}");
            let subject = (fields[4] != "-").then(|| fields[4].to_string());
            let expected = if fields[6] == "REFUSE" {
                Vec::new()
            } else {
                fields[6]
                    .split(';')
                    .map(|atom| {
                        let atom = parse_atom(atom).expect("heldout atom parses");
                        let ground =
                            ground(&atom, &BTreeMap::new()).expect("heldout atom is ground");
                        Clause::admitted(ground.pred, ground.args, fields[3])
                    })
                    .collect()
            };
            Record {
                id: fields[0].to_string(),
                kind: fields[1].to_string(),
                split: fields[2].to_string(),
                span: fields[3].to_string(),
                subject,
                surface: fields[5].to_string(),
                expected,
                coverage: fields[7].to_string(),
            }
        })
        .collect()
}

fn keys(clauses: &[Clause]) -> BTreeSet<String> {
    clauses.iter().map(Clause::key).collect()
}

fn dev_values(records: &[Record]) -> BTreeSet<(String, String)> {
    records
        .iter()
        .filter(|record| record.split == "dev")
        .flat_map(|record| record.expected.iter())
        .map(|clause| (clause.pred.clone(), clause.args[1].clone()))
        .collect()
}

fn dev_lexicon(values: &BTreeSet<(String, String)>) -> Lexicon {
    let mut lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    lexicon
        .constants
        .retain(|constant| values.contains(&(constant.pred.clone(), constant.value.clone())));
    lexicon
}

fn value_surfaces<'a>(record: &'a Record, pred: &str) -> Vec<&'a str> {
    let rest = record
        .surface
        .split_once(':')
        .map_or(record.surface.as_str(), |(_, rest)| rest)
        .trim();
    if pred == "context" || pred == "content" {
        vec![rest]
    } else {
        rest.split(',').map(str::trim).collect()
    }
}

#[test]
fn open_translator_covers_definitional_constants_and_refuses_undefined_terms() {
    let records = load_gold();
    let gate = DefinitionalGate::parse(GATE).expect("definitional gate parses");
    assert_eq!(gate.len(), 16, "definitional vocabulary size");
    for (pred, constant) in [
        ("category", "sectioning_content"),
        ("category", "heading_content"),
        ("category", "form_associated_element"),
        ("category", "labelable_element"),
        ("category", "metadata_content"),
        ("context", "metadata_or_phrasing_content_expected"),
    ] {
        assert!(
            gate.supports(pred, constant),
            "gate misses {pred}:{constant}"
        );
    }
    for (pred, constant) in [("category", "luminous"), ("context", "whimsy")] {
        assert!(
            !gate.supports(pred, constant),
            "gate leaked {pred}:{constant}"
        );
    }

    let values = dev_values(&records);
    let lexicon = dev_lexicon(&values);
    let schema = Schema::html5();

    let mut unknown_atoms = 0usize;
    let mut proposed = 0usize;
    let mut correct = 0usize;
    let mut gate_accepts = 0usize;
    let mut gate_false = 0usize;
    let mut uncovered = 0usize;
    let mut uncovered_exact = 0usize;
    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut misses = 0usize;

    for record in &records {
        if record.coverage != "uncovered" {
            continue;
        }
        uncovered += 1;
        for clause in &record.expected {
            if values.contains(&(clause.pred.clone(), clause.args[1].clone())) {
                continue;
            }
            unknown_atoms += 1;
            let proposals: BTreeSet<String> = value_surfaces(record, &clause.pred)
                .into_iter()
                .filter_map(propose_constant)
                .filter(|proposal| !values.contains(&(clause.pred.clone(), proposal.clone())))
                .collect();
            if !proposals.is_empty() {
                proposed += 1;
            }
            if proposals.contains(&clause.args[1]) {
                correct += 1;
                if gate.supports(&clause.pred, &clause.args[1]) {
                    gate_accepts += 1;
                }
            }
            for proposal in &proposals {
                if proposal != &clause.args[1] && gate.supports(&clause.pred, proposal) {
                    gate_false += 1;
                }
            }
        }

        let translation = translate_open(
            &schema,
            &lexicon,
            &gate,
            record.subject.as_deref(),
            &record.surface,
            &record.span,
        );
        let actual = translation.clauses().unwrap_or(&[]);
        let expected = keys(&record.expected);
        let got = keys(actual);
        tp += expected.intersection(&got).count();
        fp += got.difference(&expected).count();
        misses += expected.difference(&got).count();
        if expected == got && actual.iter().all(|clause| clause.span == record.span) {
            uncovered_exact += 1;
        }
    }

    let precision = tp as f64 / (tp + fp).max(1) as f64;
    let recall = tp as f64 / (tp + misses).max(1) as f64;
    let f1 = if precision + recall > 0.0 {
        2.0 * precision * recall / (precision + recall)
    } else {
        0.0
    };
    let gate_precision = gate_accepts as f64 / (gate_accepts + gate_false).max(1) as f64;
    let gate_recall = gate_accepts as f64 / unknown_atoms.max(1) as f64;

    println!(
        "R6.2 open: constants={} unknown_atoms={unknown_atoms} proposed={proposed} \
         correct={correct} gate_accepts={gate_accepts} gate_false={gate_false} \
         gate_precision={gate_precision:.4} gate_recall={gate_recall:.4}",
        gate.len()
    );
    println!(
        "R6.2 uncovered: records={uncovered} exact={uncovered_exact}/{uncovered} \
         precision={precision:.4} recall={recall:.4} f1={f1:.4}"
    );
    assert_eq!(unknown_atoms, 12, "unknown held-out atoms");
    assert_eq!(proposed, 12);
    assert_eq!(correct, 12);
    assert_eq!(gate_accepts, 12);
    assert_eq!(gate_false, 0);
    assert_eq!(gate_precision, 1.0);
    assert_eq!(gate_recall, 1.0);
    assert_eq!(uncovered, 12);
    assert_eq!(uncovered_exact, 12);
    assert_eq!(precision, 1.0);
    assert_eq!(recall, 1.0);
    assert_eq!(f1, 1.0);

    // The 5 undefined sentences must refuse under the open gate.
    let undefined: Vec<&Record> = records
        .iter()
        .filter(|record| record.kind == "undefined")
        .collect();
    assert_eq!(undefined.len(), 5);
    let mut refused = 0usize;
    let mut false_accepts = 0usize;
    for record in &undefined {
        let translation = translate_open(
            &schema,
            &lexicon,
            &gate,
            record.subject.as_deref(),
            &record.surface,
            &record.span,
        );
        if translation.is_refusal() {
            refused += 1;
        } else {
            false_accepts += 1;
            println!(
                "R6.2 false accept: {} -> {:?}",
                record.id,
                translation.clauses()
            );
        }
    }
    println!("R6.2 undefined: refused={refused}/5 false_accepts={false_accepts}");
    assert_eq!(refused, 5);
    assert_eq!(false_accepts, 0);

    // The whole held-out set: 68 positives, 45 refusals.
    let mut positives = 0usize;
    let mut exact = 0usize;
    let mut refused_expected = 0usize;
    let mut refused_ok = 0usize;
    let mut held_false_accepts = 0usize;
    let mut spans = 0usize;
    let mut clauses = 0usize;
    for record in records.iter().filter(|record| record.split == "heldout") {
        if record.expected.is_empty() {
            refused_expected += 1;
            let translation = translate_open(
                &schema,
                &lexicon,
                &gate,
                record.subject.as_deref(),
                &record.surface,
                &record.span,
            );
            if translation.is_refusal() {
                refused_ok += 1;
            } else {
                held_false_accepts += 1;
                println!(
                    "R6.2 false accept: {} ({}) -> {:?}",
                    record.id,
                    record.surface,
                    translation.clauses()
                );
            }
            continue;
        }
        positives += 1;
        let translation = translate_open(
            &schema,
            &lexicon,
            &gate,
            record.subject.as_deref(),
            &record.surface,
            &record.span,
        );
        let actual = translation.clauses().unwrap_or(&[]);
        clauses += actual.len();
        spans += actual
            .iter()
            .filter(|clause| clause.span == record.span)
            .count();
        if keys(&record.expected) == keys(actual) {
            exact += 1;
        }
    }
    println!(
        "R6.2 heldout: positives={positives} exact={exact}/{positives} \
         refusals={refused_ok}/{refused_expected} false_accepts={held_false_accepts} \
         spans={spans}/{clauses}"
    );
    assert_eq!(positives, 68);
    assert_eq!(exact, 68);
    assert_eq!(refused_expected, 45);
    assert_eq!(refused_ok, 45);
    assert_eq!(held_false_accepts, 0);
    assert_eq!(spans, clauses);
}

#[test]
fn the_gate_is_derived_from_the_book_and_the_lexicon() {
    let source = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../corpora/text/html5-pocket-reference.txt"),
    )
    .ok();
    let Some(source) = source else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing local HTML5 text; RHEO_REQUIRE_INPUTS is set");
        }
        eprintln!("skip: local HTML5 text not present");
        return;
    };
    let lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    let gate = DefinitionalGate::from_labeled_text(&source, &lexicon).expect("derived gate");
    for (pred, constant) in [
        ("category", "sectioning_content"),
        ("category", "heading_content"),
        ("category", "form_associated_element"),
        ("category", "labelable_element"),
        ("category", "metadata_content"),
        ("context", "metadata_or_phrasing_content_expected"),
    ] {
        assert!(
            gate.supports(pred, constant),
            "derived gate misses {pred}:{constant}"
        );
    }
    for (pred, constant) in [("category", "luminous"), ("context", "whimsy")] {
        assert!(
            !gate.supports(pred, constant),
            "derived gate leaked {pred}:{constant}"
        );
    }

    let committed = DefinitionalGate::parse(GATE).expect("committed gate");
    for (pred, constant) in gate.pairs() {
        if !committed.supports(pred, constant) {
            println!("derived extra: {pred}:{constant}");
        }
    }
    for (pred, constant) in committed.pairs() {
        assert!(
            gate.supports(pred, constant),
            "derived gate misses committed pair {pred}:{constant}"
        );
    }

    let records = load_gold();
    let values = dev_values(&records);
    let lexicon = dev_lexicon(&values);
    let schema = Schema::html5();
    let mut uncovered = 0usize;
    let mut exact = 0usize;
    for record in records
        .iter()
        .filter(|record| record.coverage == "uncovered")
    {
        uncovered += 1;
        let translation = translate_open(
            &schema,
            &lexicon,
            &gate,
            record.subject.as_deref(),
            &record.surface,
            &record.span,
        );
        let actual = translation.clauses().unwrap_or(&[]);
        if keys(actual) == keys(&record.expected) {
            exact += 1;
        }
    }
    let mut undefined = 0usize;
    let mut refused = 0usize;
    for record in records.iter().filter(|record| record.kind == "undefined") {
        undefined += 1;
        let translation = translate_open(
            &schema,
            &lexicon,
            &gate,
            record.subject.as_deref(),
            &record.surface,
            &record.span,
        );
        if translation.is_refusal() {
            refused += 1;
        }
    }
    println!(
        "derived gate: constants={} uncovered={exact}/{uncovered} undefined_refused={refused}/{undefined}",
        gate.len()
    );
    assert_eq!(uncovered, 12);
    assert_eq!(exact, uncovered);
    assert_eq!(undefined, 5);
    assert_eq!(refused, undefined);
}
