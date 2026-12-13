//! Dzogchen Introduction translator gold and end-to-end engine oracle.
//!
//! The engine fixture is `tests/gold/dzogchen-introduction.rhl`; this test maps
//! one labeled surface per fact through the exact lexicon, admits the clauses,
//! then rebuilds the engine program from the translated facts and checks the
//! same answers.
#![cfg(feature = "derived-lexicons")]

mod common;

use common::gold::{check_basis, check_queries, load_gold, schema, score_records};
use rheo_reason::translator::Lexicon;
use rheo_reason::{evaluate, parse_program};
use std::path::Path;

const GOLD: &str = include_str!("gold/dzogchen-introduction-translator.gold");
const LEXICON: &str = include_str!("../../../corpora/lexicon/dzogchen.lex");

#[test]
fn dzogchen_introduction_translator_gold_and_engine_oracle() {
    let records = load_gold(GOLD);
    assert_eq!(records.len(), 51, "dzogchen translator gold size");
    let positives = records.iter().filter(|record| !record.refuse).count();
    let refusals = records.len() - positives;
    assert_eq!(positives, 46);
    assert_eq!(refusals, 5);
    for (kind, expected) in [
        ("claim", 12),
        ("reason", 12),
        ("scope", 16),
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
    let (score, translated) = score_records(&records, &schema, &lexicon, |_| true);
    println!(
        "R6.4 dzogchen translator: records={} positive={positives} refusals={refusals} \
         precision={:.4} recall={:.4} f1={:.4} exact={}/{} refusals_ok={}/{} \
         false_accepts={} spans={}/{}",
        records.len(),
        score.precision(),
        score.recall(),
        score.f1(),
        score.exact,
        score.positives,
        score.refusals_ok,
        score.refusals,
        score.false_accepts,
        score.spans,
        score.clauses
    );
    assert_eq!(score.tp, 46);
    assert_eq!(score.fp, 0);
    assert_eq!(score.misses, 0);
    assert_eq!(score.exact, positives);
    assert_eq!(score.refusals_ok, refusals);
    assert_eq!(score.false_accepts, 0);
    assert_eq!(score.spans, score.clauses);
    assert_eq!(score.precision(), 1.0);
    assert_eq!(score.recall(), 1.0);
    assert_eq!(score.f1(), 1.0);

    // When the local OCR is present, every positive basis phrase must resolve
    // on its cited page. A fresh checkout skips this check; the page span is
    // still asserted on every clause.
    let ocr = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpora/text/dzogchen-introduction.txt"),
    )
    .ok();
    if let Some(source) = ocr.as_deref() {
        let checked = check_basis(&records, source);
        println!("R6.4 dzogchen basis: {checked}/46 resolve on their cited page");
    } else {
        eprintln!("local Dzogchen OCR absent; page spans are the committed manifest");
    }

    // Page split: p14-p15 dev, p16-p17 held-out. The lexicon is a schema, so
    // this is a page holdout, not a withheld-vocabulary holdout.
    let (dev, _) = score_records(&records, &schema, &lexicon, |record| {
        matches!(record.span.as_str(), "dz:p14" | "dz:p15")
    });
    let (heldout, _) = score_records(&records, &schema, &lexicon, |record| {
        matches!(record.span.as_str(), "dz:p16" | "dz:p17")
    });
    println!(
        "R6.4 dzogchen split: dev records={} exact={}/{} f1={:.4} refusals={}/{}; \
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
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/dzogchen-introduction.rhl"),
    )
    .expect("dzogchen fixture reads");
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
    let program = parse_program(&program).expect("translated dzogchen program parses");
    assert_eq!(program.facts.len(), 46, "translated fact count");
    assert_eq!(program.rules.len(), 3, "fixture rule count");
    let knowledge = evaluate(&program).expect("translated dzogchen program evaluates");
    assert!(
        knowledge.complex.contradictions().is_empty(),
        "no translated contradiction"
    );
    let expected_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/dzogchen-introduction.expected");
    let (proven, unknown) = check_queries(&program, &knowledge, &expected_path);
    println!(
        "R6.4 dzogchen engine: clauses={} answers={}/{} unknown={unknown}",
        translated.len(),
        proven + unknown,
        program.queries.len()
    );
    assert_eq!(proven + unknown, program.queries.len());
    assert_eq!(program.queries.len(), 21);
}
