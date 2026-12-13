//! R6.2 local-model proposals under the definitional gate.
//!
//! The model is a proposer, not a truth source. `tests/gold/html5-model-proposals.tsv`
//! freezes one Qwen3VL-8B run (temperature 0, seed 42); `cargo test` does not
//! load the model. The gate decides every candidate, and the deterministic
//! proposer remains the control.
#![cfg(feature = "derived-lexicons")]

use rheo_reason::translator::{
    Clause, DefinitionalGate, Lexicon, Schema, normalize, translate_with_proposer,
};
use rheo_reason::{ground, parse_atom};
use std::collections::{BTreeMap, BTreeSet};

const GOLD: &str = include_str!("gold/html5-heldout.gold");
const LEXICON: &str = include_str!("../../../corpora/lexicon/html5.lex");
const GATE: &str = include_str!("gold/html5-definitional-vocab.tsv");
const PROPOSALS: &str = include_str!("gold/html5-model-proposals.tsv");

#[derive(Debug, Clone)]
struct Record {
    id: String,
    split: String,
    span: String,
    subject: Option<String>,
    surface: String,
    expected: Vec<Clause>,
    coverage: String,
}

#[derive(Debug, Clone)]
struct Proposal {
    id: String,
    pred: String,
    phrase: String,
    candidate: String,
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

fn load_proposals() -> Vec<Proposal> {
    PROPOSALS
        .lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("id\t"))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 6, "bad proposal row: {line}");
            Proposal {
                id: fields[0].to_string(),
                pred: fields[1].to_string(),
                phrase: fields[4].to_string(),
                candidate: fields[5].to_string(),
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

#[test]
fn model_proposals_pass_the_definitional_gate_on_the_heldout_split() {
    let records = load_gold();
    let proposals = load_proposals();
    assert_eq!(proposals.len(), 12, "frozen model proposals");
    let meta = PROPOSALS
        .lines()
        .find_map(|line| line.strip_prefix("# model="))
        .expect("model metadata");
    let model = meta.split_whitespace().next().unwrap_or("unknown");
    let prompt = meta
        .split("prompt=")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or("unknown");
    let gate = DefinitionalGate::parse(GATE).expect("definitional gate parses");
    let values = dev_values(&records);
    let lexicon = dev_lexicon(&values);
    let schema = Schema::html5();

    let mut map = BTreeMap::new();
    for proposal in &proposals {
        map.insert(
            (proposal.pred.clone(), normalize(&proposal.phrase)),
            proposal.candidate.clone(),
        );
    }
    let propose =
        |pred: &str, surface: &str| map.get(&(pred.to_string(), normalize(surface))).cloned();

    let mut unknown_atoms = 0usize;
    let mut correct = 0usize;
    let mut gate_accepts = 0usize;
    let mut gate_correct = 0usize;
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
        let unknown: Vec<&Clause> = record
            .expected
            .iter()
            .filter(|clause| !values.contains(&(clause.pred.clone(), clause.args[1].clone())))
            .collect();
        assert_eq!(unknown.len(), 1, "{}: one unknown atom", record.id);
        let clause = unknown[0];
        let proposal = proposals
            .iter()
            .find(|proposal| proposal.id == record.id)
            .expect("model proposal for uncovered record");
        assert_eq!(proposal.pred, clause.pred);
        unknown_atoms += 1;
        if proposal.candidate == clause.args[1] {
            correct += 1;
        }
        if gate.supports(&clause.pred, &proposal.candidate) {
            gate_accepts += 1;
            if proposal.candidate == clause.args[1] {
                gate_correct += 1;
            } else {
                gate_false += 1;
            }
        }

        let translation = translate_with_proposer(
            &schema,
            &lexicon,
            &gate,
            &propose,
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
    let gate_precision = gate_correct as f64 / gate_accepts.max(1) as f64;
    let gate_recall = gate_correct as f64 / unknown_atoms.max(1) as f64;
    println!(
        "R6.2 model: {model} ({prompt}) proposals={} unknown_atoms={unknown_atoms} \
         correct={correct} recall={:.4}",
        proposals.len(),
        correct as f64 / unknown_atoms.max(1) as f64
    );
    println!(
        "R6.2 model gate: accepts={gate_accepts} correct={gate_correct} \
         false={gate_false} precision={gate_precision:.4} recall={gate_recall:.4}"
    );
    println!(
        "R6.2 model uncovered: records={uncovered} exact={uncovered_exact}/{uncovered} \
         precision={precision:.4} recall={recall:.4} f1={f1:.4}"
    );
    assert_eq!(unknown_atoms, 12);
    assert_eq!(proposals.len(), 12);
    assert_eq!(correct, 12);
    assert_eq!(gate_accepts, 12);
    assert_eq!(gate_correct, 12);
    assert_eq!(gate_false, 0);
    assert_eq!(gate_precision, 1.0);
    assert_eq!(gate_recall, 1.0);
    assert_eq!(uncovered, 12);
    assert_eq!(uncovered_exact, 12);
    assert_eq!(precision, 1.0);
    assert_eq!(recall, 1.0);
    assert_eq!(f1, 1.0);

    // The whole held-out split with the model proposer.
    let mut positives = 0usize;
    let mut exact = 0usize;
    let mut refusals = 0usize;
    let mut refused_ok = 0usize;
    let mut false_accepts = 0usize;
    let mut spans = 0usize;
    let mut clauses = 0usize;
    for record in records.iter().filter(|record| record.split == "heldout") {
        let translation = translate_with_proposer(
            &schema,
            &lexicon,
            &gate,
            &propose,
            record.subject.as_deref(),
            &record.surface,
            &record.span,
        );
        if record.expected.is_empty() {
            refusals += 1;
            if translation.is_refusal() {
                refused_ok += 1;
            } else {
                false_accepts += 1;
                println!(
                    "R6.2 model false accept: {} ({}) -> {:?}",
                    record.id,
                    record.surface,
                    translation.clauses()
                );
            }
            continue;
        }
        positives += 1;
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
        "R6.2 model heldout: positives={positives} exact={exact}/{positives} \
         refusals={refused_ok}/{refusals} false_accepts={false_accepts} \
         spans={spans}/{clauses}"
    );
    assert_eq!(positives, 68);
    assert_eq!(exact, 68);
    assert_eq!(refusals, 45);
    assert_eq!(refused_ok, 45);
    assert_eq!(false_accepts, 0);
    assert_eq!(spans, clauses);
}
