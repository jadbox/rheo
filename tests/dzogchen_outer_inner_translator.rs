//! Dzogchen outer/inner translator gold and end-to-end engine oracle.
//!
//! The engine fixture is `tests/gold/dzogchen-outer-inner.rhl`; this test maps
//! one labeled surface per fact through the exact lexicon, admits the clauses,
//! then rebuilds the engine program from the translated facts and checks the
//! same answers.

use rheo_reason::translator::{Clause, ClauseBasis, Lexicon, Schema, translate};
use rheo_reason::{Answer, GroundAtom, Tier, evaluate, ground, parse_atom, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const GOLD: &str = include_str!("gold/dzogchen-outer-inner-translator.gold");
const LEXICON: &str = include_str!("../corpora/lexicon/dzogchen-outer-inner.lex");

#[derive(Debug, Clone)]
struct Record {
    id: String,
    kind: String,
    span: String,
    subject: String,
    surface: String,
    expected: Vec<Clause>,
    basis: String,
    refuse: bool,
}

fn load_gold() -> Vec<Record> {
    GOLD.lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("id\t"))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 7, "bad dzogchen gold row: {line}");
            let refuse = fields[5] == "REFUSE";
            let expected = if refuse {
                Vec::new()
            } else {
                fields[5]
                    .split(';')
                    .map(|atom| {
                        let atom = parse_atom(atom).expect("dzogchen gold atom parses");
                        let ground = ground(&atom, &BTreeMap::new()).expect("gold atom is ground");
                        Clause::admitted(ground.pred, ground.args, fields[2])
                    })
                    .collect()
            };
            Record {
                id: fields[0].to_string(),
                kind: fields[1].to_string(),
                span: fields[2].to_string(),
                subject: fields[3].to_string(),
                surface: fields[4].to_string(),
                expected,
                basis: fields[6].to_string(),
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

fn keys(clauses: &[Clause]) -> BTreeSet<String> {
    clauses.iter().map(Clause::key).collect()
}

#[derive(Default)]
struct Score {
    tp: usize,
    fp: usize,
    misses: usize,
    positives: usize,
    exact: usize,
    refusals: usize,
    refusals_ok: usize,
    false_accepts: usize,
    spans: usize,
    clauses: usize,
}

impl Score {
    fn precision(&self) -> f64 {
        self.tp as f64 / (self.tp + self.fp).max(1) as f64
    }

    fn recall(&self) -> f64 {
        self.tp as f64 / (self.tp + self.misses).max(1) as f64
    }

    fn f1(&self) -> f64 {
        let (p, r) = (self.precision(), self.recall());
        if p + r > 0.0 {
            2.0 * p * r / (p + r)
        } else {
            0.0
        }
    }
}

fn score_records(
    records: &[Record],
    schema: &Schema,
    lexicon: &Lexicon,
    keep: impl Fn(&Record) -> bool,
) -> Score {
    let mut score = Score::default();
    for record in records.iter().filter(|record| keep(record)) {
        let translation = translate(
            schema,
            lexicon,
            Some(&record.subject),
            &record.surface,
            &record.span,
        );
        if record.refuse {
            score.refusals += 1;
            if translation.is_refusal() {
                score.refusals_ok += 1;
            } else {
                score.false_accepts += 1;
            }
            continue;
        }
        score.positives += 1;
        let actual = translation.clauses().unwrap_or(&[]);
        score.clauses += actual.len();
        score.spans += actual
            .iter()
            .filter(|clause| clause.span == record.span)
            .count();
        let expected = keys(&record.expected);
        let got = keys(actual);
        score.tp += expected.intersection(&got).count();
        score.fp += got.difference(&expected).count();
        score.misses += expected.difference(&got).count();
        if expected == got {
            score.exact += 1;
        }
    }
    score
}

fn atom(text: &str) -> GroundAtom {
    ground(&parse_atom(text).expect("atom parses"), &BTreeMap::new()).expect("atom is ground")
}

/// Lowercase, join hyphenated line breaks, and collapse whitespace.
fn normalize_source(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '-' {
            while chars.peek().is_some_and(|next| next.is_whitespace()) {
                chars.next();
            }
            continue;
        }
        out.push(ch);
    }
    out.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn page_map(source: &str) -> BTreeMap<u32, String> {
    let mut pages = BTreeMap::new();
    for chunk in source.split("=== page ").skip(1) {
        let Some((number, rest)) = chunk.split_once(" ===") else {
            continue;
        };
        let Ok(page) = number.trim().parse::<u32>() else {
            continue;
        };
        pages.insert(page, normalize_source(rest));
    }
    pages
}

fn page_of(span: &str) -> u32 {
    span.strip_prefix("dz:p")
        .and_then(|page| page.parse().ok())
        .expect("dzogchen span is a page")
}

#[derive(Debug)]
enum Expect {
    Proven(Tier),
    Unknown(String),
    Contradiction,
}

fn load_expected(path: &Path) -> Vec<(GroundAtom, Expect)> {
    let text = std::fs::read_to_string(path).expect("dzogchen expected file reads");
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert!(fields.len() >= 2, "{}: {line}", path.display());
            let query = atom(fields[0]);
            let expectation = match fields[1] {
                "proven" => {
                    assert_eq!(fields.len(), 3, "{}: {line}", path.display());
                    Expect::Proven(
                        Tier::from_label(fields[2])
                            .unwrap_or_else(|| panic!("{}: bad tier `{line}`", path.display())),
                    )
                }
                "unknown" => {
                    assert_eq!(fields.len(), 3, "{}: {line}", path.display());
                    Expect::Unknown(fields[2].to_string())
                }
                "contradiction" => Expect::Contradiction,
                other => panic!("{}: bad status `{other}`", path.display()),
            };
            (query, expectation)
        })
        .collect()
}

#[test]
fn dzogchen_outer_inner_translator_gold_and_engine_oracle() {
    let records = load_gold();
    assert_eq!(
        records.len(),
        45,
        "dzogchen outer/inner translator gold size"
    );
    let positives = records.iter().filter(|record| !record.refuse).count();
    let refusals = records.len() - positives;
    assert_eq!(positives, 40);
    assert_eq!(refusals, 5);
    for (kind, expected) in [
        ("claim", 12),
        ("reason", 12),
        ("scope", 10),
        ("refutation", 4),
        ("omission", 7),
    ] {
        assert_eq!(
            records.iter().filter(|record| record.kind == kind).count(),
            expected,
            "{kind} records"
        );
    }

    let schema = schema();
    let lexicon = Lexicon::parse(LEXICON).expect("dzogchen lexicon parses");
    let mut translated = BTreeSet::new();
    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut misses = 0usize;
    let mut exact = 0usize;
    let mut correct_refusals = 0usize;
    let mut false_accepts = 0usize;
    let mut spans = 0usize;
    let mut clauses_total = 0usize;

    for record in &records {
        let translation = translate(
            &schema,
            &lexicon,
            Some(&record.subject),
            &record.surface,
            &record.span,
        );
        if record.refuse {
            if translation.is_refusal() {
                correct_refusals += 1;
            } else {
                false_accepts += 1;
                println!(
                    "dzogchen false accept: {} -> {:?}",
                    record.id,
                    translation.clauses()
                );
            }
            continue;
        }

        let actual = translation.clauses().unwrap_or(&[]);
        clauses_total += actual.len();
        for clause in actual {
            assert_eq!(clause.span, record.span, "{} span", record.id);
            assert_eq!(clause.tier(), Tier::Observed, "{} tier", record.id);
            assert_eq!(clause.basis(), &ClauseBasis::Lexicon, "{} basis", record.id);
            spans += 1;
            translated.insert(clause.clone());
        }
        let expected = keys(&record.expected);
        let got = keys(actual);
        tp += expected.intersection(&got).count();
        fp += got.difference(&expected).count();
        misses += expected.difference(&got).count();
        if expected == got {
            exact += 1;
        }
    }

    let precision = tp as f64 / (tp + fp).max(1) as f64;
    let recall = tp as f64 / (tp + misses).max(1) as f64;
    let f1 = if precision + recall > 0.0 {
        2.0 * precision * recall / (precision + recall)
    } else {
        0.0
    };
    println!(
        "R6.6 dzogchen outer/inner translator: records={} positive={positives} refusals={refusals} \
         precision={precision:.4} recall={recall:.4} f1={f1:.4} exact={exact}/{positives} \
         refusals_ok={correct_refusals}/{refusals} false_accepts={false_accepts} \
         spans={spans}/{clauses_total}",
        records.len()
    );
    assert_eq!(tp, 40);
    assert_eq!(fp, 0);
    assert_eq!(misses, 0);
    assert_eq!(exact, positives);
    assert_eq!(correct_refusals, refusals);
    assert_eq!(false_accepts, 0);
    assert_eq!(spans, clauses_total);
    assert_eq!(precision, 1.0);
    assert_eq!(recall, 1.0);
    assert_eq!(f1, 1.0);

    // When the local OCR is present, every positive basis phrase must resolve
    // on its cited page. A fresh checkout skips this check; the page span is
    // still asserted on every clause.
    let ocr = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("corpora/text/dzogchen-introduction.txt"),
    )
    .ok();
    if let Some(source) = ocr.as_deref() {
        let pages = page_map(source);
        let mut checked = 0usize;
        for record in records.iter().filter(|record| !record.refuse) {
            let page = page_of(&record.span);
            let text = pages
                .get(&page)
                .unwrap_or_else(|| panic!("{}: missing OCR page {page}", record.id));
            let basis = normalize_source(&record.basis);
            assert!(
                text.contains(&basis),
                "{}: basis `{}` not on dz:p{page}",
                record.id,
                record.basis
            );
            checked += 1;
        }
        println!("R6.6 dzogchen outer/inner basis: {checked}/40 resolve on their cited page");
    } else {
        eprintln!("local Dzogchen OCR absent; page spans are the committed manifest");
    }

    // Page split: p14-p15 dev, p16-p17 held-out. The lexicon is a schema, so
    // this is a page holdout, not a withheld-vocabulary holdout.
    let dev = score_records(&records, &schema, &lexicon, |record| {
        matches!(record.span.as_str(), "dz:p19" | "dz:p20" | "dz:p21")
    });
    let heldout = score_records(&records, &schema, &lexicon, |record| {
        matches!(record.span.as_str(), "dz:p22")
    });
    println!(
        "R6.6 dzogchen outer/inner split: dev records={} exact={}/{} f1={:.4} refusals={}/{}; \
         heldout records={} exact={}/{} f1={:.4} refusals={}/{} false_accepts={} spans={}/{}",
        dev.positives + dev.refusals,
        dev.exact,
        dev.positives,
        dev.f1(),
        dev.refusals_ok,
        dev.refusals,
        heldout.positives + heldout.refusals,
        heldout.exact,
        heldout.positives,
        heldout.f1(),
        heldout.refusals_ok,
        heldout.refusals,
        heldout.false_accepts,
        heldout.spans,
        heldout.clauses
    );
    assert_eq!(dev.exact, dev.positives, "dev exact");
    assert_eq!(dev.f1(), 1.0, "dev F1");
    assert_eq!(dev.false_accepts, 0, "dev false accepts");
    assert_eq!(dev.spans, dev.clauses, "dev spans");
    assert!(heldout.f1() >= 0.90, "held-out F1");
    assert_eq!(heldout.false_accepts, 0, "held-out false accepts");
    assert_eq!(heldout.spans, heldout.clauses, "held-out spans");
    assert!(heldout.positives > 0 && heldout.refusals > 0);

    // Rebuild the engine program from the admitted clauses.
    let fixture = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/dzogchen-outer-inner.rhl"),
    )
    .expect("dzogchen continuum fixture reads");
    let mut program = String::new();
    for line in fixture.lines() {
        let line = line.trim();
        if line.starts_with("sort ")
            || line.starts_with("pred ")
            || line.starts_with("rule ")
            || line.starts_with("query ")
        {
            program.push_str(line);
            program.push('\n');
        }
    }
    for clause in &translated {
        program.push_str(&format!(
            "fact @src(\"{}\") {}({}).\n",
            clause.span,
            clause.pred,
            clause.args.join(", ")
        ));
    }
    let program = parse_program(&program).expect("translated dzogchen outer/inner program parses");
    assert_eq!(program.facts.len(), 40, "translated fact count");
    assert_eq!(program.rules.len(), 3, "fixture rule count");
    let knowledge = evaluate(&program).expect("translated dzogchen outer/inner program evaluates");
    assert!(
        knowledge.complex.contradictions().is_empty(),
        "no translated contradiction"
    );

    let expected = load_expected(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/dzogchen-outer-inner.expected"),
    );
    let queries: Vec<GroundAtom> = program
        .queries
        .iter()
        .map(|query| ground(query, &BTreeMap::new()).expect("query is ground"))
        .collect();
    assert_eq!(queries.len(), expected.len(), "query count");
    let mut proven = 0usize;
    let mut unknown = 0usize;
    for (query, (_, expectation)) in queries.iter().zip(expected) {
        match (expectation, knowledge.answer(query)) {
            (Expect::Proven(tier), Answer::Proven { tier: actual, .. }) => {
                assert_eq!(actual, tier, "{}", query.key());
                proven += 1;
            }
            (Expect::Unknown(missing), Answer::Unknown { missing: actual }) => {
                assert_eq!(actual.key(), missing, "{} missing atom", query.key());
                unknown += 1;
            }
            (Expect::Contradiction, Answer::Contradiction { .. }) => {
                panic!(
                    "translated dzogchen outer/inner argument must not contradict: {}",
                    query.key()
                )
            }
            (expectation, answer) => {
                panic!("{} expected {expectation:?}, got {answer:?}", query.key())
            }
        }
    }
    println!(
        "R6.6 dzogchen outer/inner engine: clauses={} answers={}/{} unknown={unknown}",
        translated.len(),
        proven + unknown,
        queries.len()
    );
    assert_eq!(proven + unknown, queries.len());
    assert_eq!(queries.len(), 22);
}
