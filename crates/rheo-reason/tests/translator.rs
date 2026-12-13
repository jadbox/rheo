//! R6 translator and gold-set gates.
//!
//! Translator precision/recall/F1 are measured on the 297-record HTML5 gold
//! set. The engine is measured separately on the same clauses as oracle facts.
//! Every emitted clause must cite the record span; complex or undefined
//! surfaces must refuse.
#![cfg(feature = "derived-lexicons")]

use rheo_reason::translator::{
    Clause, Lexicon, RefusalReason, Schema, Translation, normalize, translate,
};
use rheo_reason::{Answer, Tier, evaluate, ground, parse_atom, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const GOLD: &str = include_str!("gold/html5-translator.gold");
const LEXICON: &str = include_str!("../../../corpora/lexicon/html5.lex");
const SOURCE: &str = "corpora/text/html5-pocket-reference.txt";

#[derive(Debug, Clone)]
struct Record {
    id: String,
    span: String,
    subject: Option<String>,
    surface: String,
    expected: Vec<Clause>,
    refuse: bool,
    basis: String,
}

fn load_gold() -> Vec<Record> {
    GOLD.lines()
        .filter(|line| !line.starts_with('#') && !line.starts_with("id\t"))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert_eq!(fields.len(), 7, "bad gold row: {line}");
            let subject = (fields[3] != "-").then(|| fields[3].to_string());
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
                span: fields[2].to_string(),
                subject,
                surface: fields[4].to_string(),
                expected,
                refuse,
                basis: fields[6].to_string(),
            }
        })
        .collect()
}

fn keys(clauses: &[Clause]) -> BTreeSet<String> {
    clauses.iter().map(Clause::key).collect()
}

fn actual_clauses(translation: &Translation) -> &[Clause] {
    translation.clauses().unwrap_or(&[])
}

#[test]
fn translator_gold_set_scores_and_cites_every_clause() {
    let records = load_gold();
    assert_eq!(records.len(), 300, "gold size");
    let positive = records.iter().filter(|record| !record.refuse).count();
    let expected_atoms: usize = records.iter().map(|record| record.expected.len()).sum();
    let expected_refusals = records.iter().filter(|record| record.refuse).count();
    assert_eq!(positive, 203);
    assert_eq!(expected_atoms, 308);
    assert_eq!(expected_refusals, 97);
    assert!((100..=300).contains(&records.len()));

    let schema = Schema::html5();
    let lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut misses = 0usize;
    let mut exact_positive = 0usize;
    let mut spurious_refusals = 0usize;
    let mut correct_refusals = 0usize;
    let mut ambiguous = 0usize;
    let mut clauses_total = 0usize;
    let mut span_ok = 0usize;

    for record in &records {
        let translation = translate(
            &schema,
            &lexicon,
            record.subject.as_deref(),
            &record.surface,
            &record.span,
        );
        let actual = actual_clauses(&translation);
        clauses_total += actual.len();
        span_ok += actual
            .iter()
            .filter(|clause| clause.span == record.span)
            .count();

        if record.refuse {
            if translation.is_refusal() {
                correct_refusals += 1;
            } else if translation.is_ambiguous() {
                ambiguous += 1;
            } else {
                fp += actual.len();
            }
            continue;
        }

        if translation.is_refusal() {
            spurious_refusals += 1;
        }
        if translation.is_ambiguous() {
            ambiguous += 1;
        }

        let expected = keys(&record.expected);
        let got = keys(actual);
        tp += expected.intersection(&got).count();
        fp += got.difference(&expected).count();
        misses += expected.difference(&got).count();
        if expected == got && actual.iter().all(|clause| clause.span == record.span) {
            exact_positive += 1;
        }
    }

    let precision = tp as f64 / (tp + fp).max(1) as f64;
    let recall = tp as f64 / (tp + misses).max(1) as f64;
    let f1 = if precision + recall > 0.0 {
        2.0 * precision * recall / (precision + recall)
    } else {
        0.0
    };
    let exact_rate = exact_positive as f64 / positive as f64;
    let refusal_rate = (spurious_refusals + correct_refusals) as f64 / records.len() as f64;
    let span_accuracy = span_ok as f64 / clauses_total.max(1) as f64;
    let (oracle_proven, oracle_total) = oracle_counts(&records);
    let engine_accuracy = oracle_proven as f64 / oracle_total.max(1) as f64;
    let end_to_end = exact_rate * engine_accuracy;

    println!(
        "R6 translator: records={} positive={} atoms={} \
         precision={precision:.4} recall={recall:.4} f1={f1:.4} exact_positive={exact_positive}/{positive} \
         refusals: expected={expected_refusals} correct={correct_refusals} spurious={spurious_refusals} \
         ambiguous={ambiguous} rate={refusal_rate:.4} span={span_ok}/{clauses_total} ({span_accuracy:.4}) \
         engine_oracle={oracle_proven}/{oracle_total} end_to_end={end_to_end:.4}",
        records.len(),
        positive,
        expected_atoms,
    );

    assert!(f1 >= 0.99, "translator F1 fell to {f1:.4}");
    assert!(
        precision >= 0.99,
        "translator precision fell to {precision:.4}"
    );
    assert!(recall >= 0.99, "translator recall fell to {recall:.4}");
    assert_eq!(spurious_refusals, 0, "positive records must not refuse");
    assert_eq!(ambiguous, 0, "the baseline lexicon is unambiguous");
    assert_eq!(
        correct_refusals, expected_refusals,
        "every undefined or qualified record must refuse"
    );
    assert_eq!(
        span_ok, clauses_total,
        "every clause must cite the record span"
    );
    assert_eq!(
        exact_positive, positive,
        "every positive record must match exactly"
    );
    assert_eq!(exact_rate, 1.0);
    assert_eq!(
        oracle_proven, oracle_total,
        "every oracle clause must prove"
    );
    assert_eq!(engine_accuracy, 1.0);
    assert_eq!(end_to_end, 1.0);
}

#[test]
fn paraphrases_are_invariant_under_the_same_definition() {
    let records = load_gold();
    let schema = Schema::html5();
    let lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    let mut surfaces: BTreeMap<String, Vec<(String, bool)>> = BTreeMap::new();
    for record in &records {
        if record.refuse {
            continue;
        }
        let translation = translate(
            &schema,
            &lexicon,
            record.subject.as_deref(),
            &record.surface,
            &record.span,
        );
        let got = keys(actual_clauses(&translation));
        for expected in &record.expected {
            surfaces
                .entry(expected.key())
                .or_default()
                .push((record.id.clone(), got.contains(&expected.key())));
        }
    }
    let changed = surfaces
        .into_iter()
        .filter(|(_, rows)| rows.iter().any(|(_, ok)| !ok))
        .collect::<Vec<_>>();
    assert!(changed.is_empty(), "paraphrase variance: {changed:?}");
}

#[test]
fn a_changed_definition_changes_the_predicate_and_the_answer() {
    let lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    let direct = lexicon
        .relation_for("direct", "contained in")
        .expect("direct mapping");
    let transitive = lexicon
        .relation_for("transitive", "contained in")
        .expect("transitive mapping");
    assert_eq!(direct, "contains");
    assert_eq!(transitive, "descendant_contains");
    assert_ne!(direct, transitive);

    let direct_program = format!(
        r#"
        sort element.
        sort category.
        pred contains(element, element).
        pred violates(element, element).
        pred interactive_element(element).
        pred category(element, category).
        fact @src("html5:p15") contains(a, b).
        fact @src("html5:p15") contains(b, a).
        fact @src("html5:p15") category(a, interactive_content).
        rule @src("html5:p15") interactive_element(?e) :- category(?e, interactive_content).
        rule @src("html5:p15") violates(?p, ?c) :- interactive_element(?c), {direct}(?p, ?c).
    "#
    );
    let transitive_program = format!(
        r#"
        sort element.
        sort category.
        pred contains(element, element).
        pred descendant_contains(element, element).
        pred violates(element, element).
        pred interactive_element(element).
        pred category(element, category).
        fact @src("html5:p15") contains(a, b).
        fact @src("html5:p15") contains(b, a).
        fact @src("html5:p15") category(a, interactive_content).
        rule @src("html5:p15") interactive_element(?e) :- category(?e, interactive_content).
        rule @src("html5:p15") descendant_contains(?x, ?z) :- contains(?x, ?y), contains(?y, ?z).
        rule @src("html5:p15") violates(?p, ?c) :- interactive_element(?c), {transitive}(?p, ?c).
    "#
    );
    let direct_knowledge = evaluate(&parse_program(&direct_program).unwrap()).unwrap();
    let transitive_knowledge = evaluate(&parse_program(&transitive_program).unwrap()).unwrap();
    let query = ground(&parse_atom("violates(a, a)").unwrap(), &BTreeMap::new()).unwrap();
    assert!(matches!(
        direct_knowledge.answer(&query),
        Answer::Unknown { .. }
    ));
    assert!(matches!(
        transitive_knowledge.answer(&query),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
}

#[test]
fn undefined_terms_and_ambiguity_refuse() {
    let schema = Schema::html5();
    let lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    let translation = translate(
        &schema,
        &lexicon,
        None,
        "The a element is luminous.",
        "html5:p15",
    );
    match translation {
        Translation::Refusal {
            reason: RefusalReason::UnknownConstant { .. },
            ..
        } => {}
        other => panic!("expected an unknown-constant refusal, got {other:?}"),
    }

    let mut ambiguous = lexicon.clone();
    ambiguous.constants.push(rheo_reason::translator::Constant {
        pred: "category".to_string(),
        surface: "flow content".to_string(),
        value: "other_flow".to_string(),
    });
    let translation = translate(
        &schema,
        &ambiguous,
        Some("a"),
        "Categories: Flow content",
        "html5:p15",
    );
    assert!(translation.is_ambiguous(), "{translation:?}");
}

#[test]
fn definitions_are_records_with_spans() {
    let lexicon = Lexicon::parse(LEXICON).expect("lexicon parses");
    let schema = Schema::html5();
    assert_eq!(lexicon.definitions.len(), 2);
    let source = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(SOURCE)).ok();
    let pages = source.as_deref().map(page_map);
    for definition in &lexicon.definitions {
        assert!(!definition.id.is_empty());
        assert!(!definition.pred.is_empty());
        assert!(!definition.statement.is_empty());
        assert!(
            schema.preds.contains_key(&definition.pred),
            "definition {} names an undeclared predicate",
            definition.id
        );
        let page = definition
            .span
            .strip_prefix("html5:p")
            .and_then(|page| page.parse::<u32>().ok())
            .expect("definition span is a page");
        if let Some(pages) = &pages {
            assert!(
                pages.contains_key(&page),
                "definition {} cites a missing page",
                definition.id
            );
        }
        for mapping in lexicon
            .mappings
            .iter()
            .filter(|mapping| mapping.definition == definition.id)
        {
            assert_eq!(mapping.pred, definition.pred);
            assert!(
                schema.preds.contains_key(&mapping.pred),
                "mapping {} names an undeclared predicate",
                mapping.definition
            );
        }
    }
    assert!(
        lexicon
            .mappings
            .iter()
            .any(|mapping| mapping.definition == "direct" && mapping.pred == "contains")
    );
    assert!(
        lexicon
            .mappings
            .iter()
            .any(|mapping| mapping.definition == "transitive"
                && mapping.pred == "descendant_contains")
    );
}

#[test]
fn every_gold_span_resolves_in_the_source_manifest() {
    let records = load_gold();
    let source = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(SOURCE));
    let pages = source.as_deref().ok().map(page_map);
    let mut checked = 0usize;
    let mut unresolved = Vec::new();
    for record in &records {
        assert!(
            record.span.starts_with("html5:p"),
            "bad span {}",
            record.span
        );
        let page = record.span["html5:p".len()..]
            .parse::<u32>()
            .expect("span page number");
        if let Some(pages) = &pages {
            let mut text = pages.get(&page).cloned().unwrap_or_default();
            if let Some(next) = pages.get(&(page + 1)) {
                text.push(' ');
                text.push_str(next);
            }
            let basis = normalize_source(&record.basis);
            if !text.contains(&basis) {
                unresolved.push((record.id.clone(), record.span.clone()));
            }
            checked += 1;
        }
    }
    if pages.is_some() {
        println!(
            "span resolution: {checked}/{} checked against the local source",
            records.len()
        );
        assert!(unresolved.is_empty(), "unresolved spans: {unresolved:?}");
    } else {
        eprintln!("local source absent; gold basis is the committed manifest");
    }
}

type FactKey = (String, Vec<String>, String);

fn oracle_facts(records: &[Record]) -> BTreeSet<FactKey> {
    records
        .iter()
        .flat_map(|record| {
            record.expected.iter().map(|clause| {
                (
                    clause.pred.clone(),
                    clause.args.clone(),
                    record.span.clone(),
                )
            })
        })
        .collect()
}

fn oracle_subjects(records: &[Record]) -> BTreeSet<(String, String)> {
    records
        .iter()
        .filter_map(|record| {
            record
                .subject
                .as_ref()
                .map(|subject| (subject.clone(), record.span.clone()))
        })
        .collect()
}

fn oracle_program(records: &[Record]) -> String {
    let subjects = oracle_subjects(records);
    let facts = oracle_facts(records);
    let mut program = String::from(
        "sort element.\n\
         sort value.\n\
         sort context.\n\
         pred element(element).\n\
         pred category(element, value).\n\
         pred context(element, context).\n\
         pred content(element, value).\n\
         pred interactive_element(element).\n",
    );
    for (subject, span) in &subjects {
        program.push_str(&format!("fact @src(\"{span}\") element({subject}).\n"));
    }
    for (pred, args, span) in &facts {
        program.push_str(&format!(
            "fact @src(\"{span}\") {pred}({}).\n",
            args.join(", ")
        ));
    }
    program.push_str(
        "rule @src(\"html5:p15\") interactive_element(?e) :- element(?e), category(?e, interactive_content).\n",
    );
    program
}

fn oracle_counts(records: &[Record]) -> (usize, usize) {
    let facts = oracle_facts(records);
    let knowledge =
        evaluate(&parse_program(&oracle_program(records)).expect("oracle program parses"))
            .expect("oracle program evaluates");
    let proven = facts
        .iter()
        .filter(|(pred, args, _span)| {
            matches!(
                knowledge.answer(&rheo_reason::GroundAtom::new(pred.clone(), args.clone())),
                Answer::Proven {
                    tier: Tier::Observed,
                    ..
                }
            )
        })
        .count();
    (proven, facts.len())
}

#[test]
fn the_engine_proves_every_oracle_clause_and_derives_the_rule() {
    let records = load_gold();
    let facts = oracle_facts(&records);
    let program = oracle_program(&records);
    let knowledge = evaluate(&parse_program(&program).expect("oracle program parses")).unwrap();
    let mut proven = 0usize;
    for (pred, args, _span) in &facts {
        let query = rheo_reason::GroundAtom::new(pred.clone(), args.clone());
        match knowledge.answer(&query) {
            Answer::Proven {
                tier: Tier::Observed,
                ..
            } => proven += 1,
            other => panic!("oracle clause {} did not prove: {other:?}", query.key()),
        }
    }
    let derived = ground(
        &parse_atom("interactive_element(a)").unwrap(),
        &BTreeMap::new(),
    )
    .unwrap();
    assert!(matches!(
        knowledge.answer(&derived),
        Answer::Proven {
            tier: Tier::Inferred,
            ..
        }
    ));
    let unknown = ground(
        &parse_atom("category(a, imaginary_category)").unwrap(),
        &BTreeMap::new(),
    )
    .unwrap();
    assert!(matches!(knowledge.answer(&unknown), Answer::Unknown { .. }));

    let accuracy = proven as f64 / facts.len().max(1) as f64;
    println!(
        "engine oracle: {proven}/{} clauses observed; interactive_element(a)=Inferred; \
         unknown holdout=Unknown; accuracy={accuracy:.4}",
        facts.len()
    );
    assert_eq!(proven, facts.len());
    assert_eq!(accuracy, 1.0);
}

fn page_map(source: &str) -> BTreeMap<u32, String> {
    let mut pages = BTreeMap::new();
    for chunk in source.split('\u{000c}') {
        let Some(page) = page_number(chunk) else {
            continue;
        };
        let text = normalize_source(chunk);
        pages
            .entry(page)
            .and_modify(|existing: &mut String| {
                existing.push(' ');
                existing.push_str(&text);
            })
            .or_insert(text);
    }
    pages
}

fn page_number(chunk: &str) -> Option<u32> {
    let lines = chunk
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    for line in lines.iter().take(4).chain(lines.iter().rev().take(6)) {
        if let Some(number) = line
            .strip_suffix(" | HTML5 Pocket Reference")
            .and_then(|prefix| prefix.trim().parse::<u32>().ok())
        {
            return Some(number);
        }
        if let Some(number) = line
            .strip_prefix("Alphabetical List of Elements |")
            .and_then(|suffix| suffix.trim().parse::<u32>().ok())
        {
            return Some(number);
        }
    }
    None
}

fn is_page_furniture(line: &str) -> bool {
    line.ends_with("| HTML5 Pocket Reference")
        || line.starts_with("Alphabetical List of Elements |")
}

fn normalize_source(text: &str) -> String {
    let joined = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !is_page_furniture(line))
        .collect::<Vec<_>>()
        .join(" ");
    let joined = joined.replace("- ", "");
    let mut out = String::new();
    for word in joined.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&normalize(word));
    }
    out
}
