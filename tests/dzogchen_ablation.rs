//! Lexicon ablation: removing a value from the exact lexicon must refuse the
//! affected records, not guess. Unaffected records and the restored baseline
//! stay exact.
//!
//! This is a safety gate, not a held-out-vocabulary recovery gate. A Dzogchen
//! definitional gate that could re-attest the removed values remains open.

use rheo_reason::translator::{Clause, Lexicon, Schema, translate};
use rheo_reason::{ground, parse_atom};
use std::collections::BTreeMap;

const GOLD: &str = include_str!("gold/dzogchen-outer-inner-translator.gold");
const LEXICON: &str = include_str!("../corpora/lexicon/dzogchen-outer-inner.lex");

/// Values removed from every predicate role in the lexicon.
const ABLATED: &[&str] = &[
    "c_outer_purity",
    "c_inner_equalness",
    "c_outer_vase_empowerment",
    "c_inner_secret_empowerment",
    "f_five_families",
];

#[derive(Debug, Clone)]
struct Record {
    id: String,
    span: String,
    subject: String,
    surface: String,
    expected: Vec<Clause>,
    refuse: bool,
}

fn load_gold() -> Vec<Record> {
    GOLD.lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("id\t"))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 7, "bad ablation gold row: {line}");
            let refuse = fields[5] == "REFUSE";
            let expected = if refuse {
                Vec::new()
            } else {
                fields[5]
                    .split(';')
                    .map(|atom| {
                        let atom = parse_atom(atom).expect("ablation gold atom parses");
                        let ground = ground(&atom, &BTreeMap::new()).expect("gold atom is ground");
                        Clause::admitted(ground.pred, ground.args, fields[2])
                    })
                    .collect()
            };
            Record {
                id: fields[0].to_string(),
                span: fields[2].to_string(),
                subject: fields[3].to_string(),
                surface: fields[4].to_string(),
                expected,
                refuse,
            }
        })
        .collect()
}

fn schema() -> Schema {
    Schema::new()
        .pred("asserts", &["argument", "claim"])
        .pred("supports", &["argument", "claim"])
        .pred("entails", &["claim", "claim"])
        .pred("refutes", &["argument", "thesis"])
        .pred("thesis_claim", &["thesis", "claim"])
        .pred("scopes", &["argument", "scope"])
        .pred("holds", &["scope", "claim"])
        .pred("obscures", &["argument", "claim"])
        .pred("manifests", &["argument", "fruit"])
        .pred("grounds", &["argument", "ground"])
        .pred("paths", &["argument", "path"])
}

fn affected(record: &Record) -> bool {
    record.expected.iter().any(|clause| {
        clause
            .args
            .iter()
            .any(|arg| ABLATED.contains(&arg.as_str()))
    })
}

fn lexicon_without_ablated() -> Lexicon {
    let mut lexicon = Lexicon::parse(LEXICON).expect("argument lexicon parses");
    lexicon
        .constants
        .retain(|constant| !ABLATED.iter().any(|value| constant.value == *value));
    lexicon
}

fn score(
    records: &[Record],
    schema: &Schema,
    lexicon: &Lexicon,
    ablate: bool,
) -> (usize, usize, usize, usize) {
    let (mut exact, mut refused, mut unaffected, mut spans) = (0usize, 0usize, 0usize, 0usize);
    for record in records {
        let translation = translate(
            schema,
            lexicon,
            Some(&record.subject),
            &record.surface,
            &record.span,
        );
        if record.refuse || (ablate && affected(record)) {
            if translation.is_refusal() {
                refused += 1;
            } else {
                panic!("{} should refuse under ablation", record.id);
            }
            continue;
        }
        let actual = translation
            .clauses()
            .unwrap_or_else(|| panic!("{} should translate", record.id));
        let expected: Vec<String> = record.expected.iter().map(Clause::key).collect();
        let got: Vec<String> = actual.iter().map(Clause::key).collect();
        assert_eq!(got, expected, "{} exact clause", record.id);
        assert!(
            actual.iter().all(|clause| clause.span == record.span),
            "{} span",
            record.id
        );
        exact += 1;
        unaffected += 1;
        spans += actual
            .iter()
            .filter(|clause| clause.span == record.span)
            .count();
    }
    (exact, refused, unaffected, spans)
}

#[test]
fn removing_a_value_refuses_affected_records_without_guessing() {
    let records = load_gold();
    let schema = schema();
    let lexicon = lexicon_without_ablated();
    let affected_count = records.iter().filter(|record| affected(record)).count();
    let original_refusals = records.iter().filter(|record| record.refuse).count();
    assert_eq!(records.len(), 45);
    assert_eq!(affected_count, 11);
    assert_eq!(original_refusals, 5);

    let (exact, refused, unaffected, spans) = score(&records, &schema, &lexicon, true);
    assert_eq!(exact, 29, "unaffected positives stay exact");
    assert_eq!(unaffected, 29);
    assert_eq!(refused, 16, "11 ablated positives + 5 original refusals");
    assert_eq!(spans, 29, "every unaffected clause keeps its span");

    // Restoring the lexicon restores every positive record exactly.
    let restored = Lexicon::parse(LEXICON).expect("argument lexicon parses");
    let (exact, refused, _, spans) = score(&records, &schema, &restored, false);
    assert_eq!(exact, 40, "restored baseline positives");
    assert_eq!(refused, 5, "restored baseline refusals");
    assert_eq!(spans, 40, "restored baseline spans");

    println!(
        "R6.7 dzogchen ablation: ablated=5 affected={affected_count} refused=16 \
         unaffected=29 exact=29 spans=29 restored=45/45"
    );
}
