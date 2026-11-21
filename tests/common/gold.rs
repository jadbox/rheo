//! Shared gold/test helpers.
//!
//! The argument and Dzogchen translator golds use the same seven-column TSV,
//! the same schema, and the same page/basis checks. Keeping those here prevents
//! four copies from drifting.

use rheo_reason::translator::{Clause, ClauseBasis, Lexicon, Schema, translate};
use rheo_reason::{Answer, GroundAtom, Tier, ground, parse_atom};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One translator gold row.
#[derive(Debug, Clone)]
pub struct Record {
    pub id: String,
    pub kind: String,
    pub span: String,
    pub subject: String,
    pub surface: String,
    pub expected: Vec<Clause>,
    pub basis: String,
    pub refuse: bool,
}

/// Load a seven-column `id kind span subject surface expected basis` TSV.
pub fn load_gold(input: &str) -> Vec<Record> {
    input
        .lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("id\t"))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 7, "bad gold row: {line}");
            let refuse = fields[5] == "REFUSE";
            let expected = if refuse {
                Vec::new()
            } else {
                fields[5]
                    .split(';')
                    .map(|atom| {
                        let atom = parse_atom(atom).expect("gold atom parses");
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

/// The argument/Dzogchen schema.
pub fn schema() -> Schema {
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

pub fn keys(clauses: &[Clause]) -> BTreeSet<String> {
    clauses.iter().map(Clause::key).collect()
}

#[derive(Default)]
pub struct Score {
    pub tp: usize,
    pub fp: usize,
    pub misses: usize,
    pub positives: usize,
    pub exact: usize,
    pub refusals: usize,
    pub refusals_ok: usize,
    pub false_accepts: usize,
    pub spans: usize,
    pub clauses: usize,
}

impl Score {
    pub fn precision(&self) -> f64 {
        self.tp as f64 / (self.tp + self.fp).max(1) as f64
    }

    pub fn recall(&self) -> f64 {
        self.tp as f64 / (self.tp + self.misses).max(1) as f64
    }

    pub fn f1(&self) -> f64 {
        let (p, r) = (self.precision(), self.recall());
        if p + r > 0.0 {
            2.0 * p * r / (p + r)
        } else {
            0.0
        }
    }
}

/// Score a subset of records through direct translation. Every emitted clause
/// must be admitted `Observed` with `Lexicon` basis and keep its record span.
pub fn score_records(
    records: &[Record],
    schema: &Schema,
    lexicon: &Lexicon,
    keep: impl Fn(&Record) -> bool,
) -> (Score, BTreeSet<Clause>) {
    let mut score = Score::default();
    let mut translated = BTreeSet::new();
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
                println!("false accept: {} -> {:?}", record.id, translation.clauses());
            }
            continue;
        }
        score.positives += 1;
        let actual = translation
            .clauses()
            .unwrap_or_else(|| panic!("{} did not translate", record.id));
        score.clauses += actual.len();
        for clause in actual {
            assert_eq!(clause.span, record.span, "{} span", record.id);
            assert_eq!(clause.tier(), Tier::Observed, "{} tier", record.id);
            assert_eq!(clause.basis(), &ClauseBasis::Lexicon, "{} basis", record.id);
            score.spans += 1;
            translated.insert(clause.clone());
        }
        let expected = keys(&record.expected);
        let got = keys(actual);
        score.tp += expected.intersection(&got).count();
        score.fp += got.difference(&expected).count();
        score.misses += expected.difference(&got).count();
        if expected == got {
            score.exact += 1;
        }
    }
    (score, translated)
}

pub fn atom(text: &str) -> GroundAtom {
    ground(&parse_atom(text).expect("atom parses"), &BTreeMap::new()).expect("atom is ground")
}

#[derive(Debug)]
pub enum Expect {
    Proven(Tier),
    Unknown(String),
    Contradiction,
}

pub fn load_expected(path: &Path) -> Vec<(GroundAtom, Expect)> {
    let text = std::fs::read_to_string(path).expect("expected file reads");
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

/// Verify query order and every answer/tier against an `.expected` file.
pub fn check_queries(
    program: &rheo_reason::Program,
    knowledge: &rheo_reason::Knowledge,
    path: &Path,
) -> (usize, usize) {
    let expected = load_expected(path);
    let queries: Vec<GroundAtom> = program
        .queries
        .iter()
        .map(|query| ground(query, &BTreeMap::new()).expect("query is ground"))
        .collect();
    assert_eq!(queries.len(), expected.len(), "query count");
    for (query, (expected_query, _)) in queries.iter().zip(&expected) {
        assert_eq!(query.key(), expected_query.key(), "query order");
    }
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
                panic!("unexpected contradiction: {}", query.key())
            }
            (expectation, answer) => {
                panic!("{} expected {expectation:?}, got {answer:?}", query.key())
            }
        }
    }
    (proven, unknown)
}

/// Lowercase, join hyphenated line breaks, and collapse whitespace.
pub fn normalize_source(text: &str) -> String {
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

pub fn page_map(source: &str) -> BTreeMap<u32, String> {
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

pub fn page_of(span: &str) -> u32 {
    span.rsplit_once(":p")
        .and_then(|(_, page)| page.parse().ok())
        .unwrap_or_else(|| panic!("span `{span}` is not a page"))
}

/// Every positive basis phrase must resolve on its cited page.
pub fn check_basis(records: &[Record], source: &str) -> usize {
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
            "{}: basis `{}` not on page {page}",
            record.id,
            record.basis
        );
        checked += 1;
    }
    checked
}
