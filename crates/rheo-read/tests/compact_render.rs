//! C7.4 — a compacted document renders only when it re-extracts to the same
//! claim, event, and numeric-constraint ledger. The 40-doc gold is the gate.
//!
//! The rendered text is `CompactReport::compacted_text`; the witness is
//! `verify_compaction_invariance_with`, run inside `compact_prose` before the
//! render is exposed. A number lost to a wrapped line is a hard failure.

use rheo_read::ops::{CompactOptions, closure_answer, compact_prose};
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn gold_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/prose-docs")
}

fn load_wordnet() -> Option<WordNet> {
    let dir = std::env::var("RHEO_LEXICONS")
        .ok()
        .map(|lex| PathBuf::from(lex).join("wordnet-3.1/dict"))
        .filter(|dir| dir.is_dir())
        .or_else(|| {
            let local = root().join("training/lexicons/wordnet-3.1/dict");
            local.is_dir().then_some(local)
        });
    if dir.is_none() && std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS=1 set, but WordNet dict not found");
    }
    let dir = dir?;
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir()))
            .expect("load wordnet"),
    )
}

/// The 14 MB WordNet artifact is loaded once per test process, not per test.
fn wordnet() -> Option<&'static WordNet> {
    static WORDNET: OnceLock<Option<WordNet>> = OnceLock::new();
    WORDNET.get_or_init(load_wordnet).as_ref()
}

/// The Undivided book lives one directory above the workspace in the main
/// tree; a clean gate checkout gets it through corpora/text. Under
/// RHEO_REQUIRE_INPUTS=1 a missing book is a failure, never a silent skip.
fn undivided_path() -> Option<PathBuf> {
    let candidates = [
        std::env::var_os("RHEO_UNDIVIDED").map(PathBuf::from),
        Some(root().join("../The_Undivided_universe.md")),
        Some(root().join("corpora/text/The_Undivided_universe.md")),
    ];
    for candidate in candidates.into_iter().flatten() {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS=1 set, but The_Undivided_universe.md was not found");
    }
    None
}

/// The Undivided book is parsed once per option set, not five times.
fn undivided_default() -> Option<&'static rheo_read::ops::CompactReport> {
    static REPORT: OnceLock<Option<rheo_read::ops::CompactReport>> = OnceLock::new();
    REPORT
        .get_or_init(|| {
            let wordnet = wordnet()?;
            let text = fs::read_to_string(undivided_path()?).ok()?;
            compact_prose(&text, wordnet, None, CompactOptions::default()).ok()
        })
        .as_ref()
}

fn undivided_condensed() -> Option<&'static rheo_read::ops::CompactReport> {
    static REPORT: OnceLock<Option<rheo_read::ops::CompactReport>> = OnceLock::new();
    REPORT
        .get_or_init(|| {
            let wordnet = wordnet()?;
            let text = fs::read_to_string(undivided_path()?).ok()?;
            compact_prose(
                &text,
                wordnet,
                None,
                CompactOptions {
                    chapter: None,
                    pages: None,
                    condense: true,
                    core: false,
                    span_cut: false,
                },
            )
            .ok()
        })
        .as_ref()
}

fn undivided_core() -> Option<&'static rheo_read::ops::CompactReport> {
    static REPORT: OnceLock<Option<rheo_read::ops::CompactReport>> = OnceLock::new();
    REPORT
        .get_or_init(|| {
            let wordnet = wordnet()?;
            let text = fs::read_to_string(undivided_path()?).ok()?;
            compact_prose(
                &text,
                wordnet,
                None,
                CompactOptions {
                    chapter: None,
                    pages: None,
                    condense: true,
                    core: true,
                    span_cut: false,
                },
            )
            .ok()
        })
        .as_ref()
}

/// The 40 gold documents are parsed once for the two corpus-wide tests.
fn gold_reports() -> Option<&'static Vec<(String, rheo_read::ops::CompactReport)>> {
    static GOLD: OnceLock<Option<Vec<(String, rheo_read::ops::CompactReport)>>> = OnceLock::new();
    GOLD.get_or_init(|| {
        let wordnet = wordnet()?;
        let manifest = fs::read_to_string(gold_dir().join("manifest.tsv")).ok()?;
        let ids: Vec<String> = manifest
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.split('\t').next().expect("id").to_string())
            .collect();
        let mut reports = Vec::new();
        for id in ids {
            let text = fs::read_to_string(gold_dir().join(format!("{id}.md"))).ok()?;
            let report = compact_prose(&text, wordnet, None, CompactOptions::default()).ok()?;
            reports.push((id, report));
        }
        Some(reports)
    })
    .as_ref()
}

#[test]
fn the_undivided_universe_reports_no_false_contradiction_and_a_duplicate_receipt() {
    let Some(report) = undivided_default() else {
        return;
    };
    assert!(report.invariance.sound, "{:?}", report.invariance);
    assert!(
        report
            .weed_findings
            .iter()
            .all(|finding| finding.kind != "contradiction"),
        "a false contradiction was reported: {:?}",
        report.weed_findings
    );
    let receipt = report.illogicality_receipt();
    assert!(receipt.sound);
    match receipt.kind.as_str() {
        "duplicate" => {
            let left = receipt.left.as_ref().expect("duplicate left citation");
            let right = receipt.right.as_ref().expect("duplicate right citation");
            assert_ne!(left.page, right.page);
            assert!(receipt.cut.is_some());
            assert!(receipt.derivation.contains("duplicate"));
            println!(
                "receipt: duplicate p{} `{}` <- p{} `{}`; {}; sound={}",
                left.page, left.quote, right.page, right.quote, receipt.derivation, receipt.sound
            );
        }
        "none" => println!("receipt: none; sound={}", receipt.sound),
        other => panic!("unexpected receipt kind: {other}"),
    }
}

#[test]
fn the_html5_holdout_book_is_sound() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = root().join("corpora/text/html5-pocket-reference.txt");
    if !path.is_file() {
        eprintln!("skip: HTML5 holdout not found");
        return;
    }
    let text = fs::read_to_string(&path).expect("HTML5 holdout");
    let report = compact_prose(
        &text,
        wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact HTML5 holdout");
    assert!(report.invariance.sound, "{:?}", report.invariance);
    assert_eq!(report.invariance.number_diff.len(), 0);
    assert_eq!(report.invariance.claim_diff.len(), 0);
    assert!(report.essential_count > 0);
    println!(
        "html5 holdout: sentences={} essential={} claims={} numbers={}->{}",
        report.total_sentences,
        report.essential_count,
        report.claims.len(),
        report.invariance.numbers_before,
        report.invariance.numbers_after
    );
}

#[test]
fn a_fenced_cut_ledger_is_inert() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet dict not found");
        return;
    };
    let path = gold_dir().join("doc-001.md");
    let text = fs::read_to_string(&path).expect("document");
    let report = compact_prose(&text, wordnet, None, CompactOptions::default()).expect("compact");
    let annotated = report.annotated_text.expect("annotated render");
    let inv = rheo_read::ops::verify_compaction_invariance(&text, &annotated, wordnet, None);
    assert!(
        inv.sound,
        "claim {:?} number {:?}",
        inv.claim_diff, inv.number_diff
    );
}

#[test]
fn every_gold_document_renders_a_sound_compaction() {
    let Some(reports) = gold_reports() else {
        eprintln!("skip: WordNet dict not found");
        return;
    };
    assert_eq!(reports.len(), 40, "the gold is 40 documents");
    let mut docs = 0usize;
    let mut rendered_docs = 0usize;
    let mut candidate_chars = 0usize;
    let mut candidate_sentences = 0usize;
    let mut coverage: std::collections::BTreeMap<&'static str, (usize, usize)> =
        std::collections::BTreeMap::new();
    let mut law: std::collections::BTreeMap<String, usize> = rheo_read::ops::PROSE_LAW_CLASSES
        .iter()
        .map(|class| ((*class).to_string(), 0))
        .collect();
    for (id, report) in reports {
        let path = gold_dir().join(format!("{id}.md"));
        docs += 1;
        assert!(
            report.invariance.sound,
            "{}: claim {:?}, event {:?}, number {:?}",
            path.display(),
            report.invariance.claim_diff,
            report.invariance.event_diff,
            report.invariance.number_diff
        );
        assert_eq!(
            report.invariance.numbers_before,
            report.invariance.numbers_after,
            "{}: numeric ledger changed",
            path.display()
        );
        let clean = report
            .compacted_text
            .as_ref()
            .unwrap_or_else(|| panic!("{}: a sound compaction has no render", path.display()));
        assert!(!clean.trim().is_empty(), "{}: empty render", path.display());
        let rendered = report
            .annotated_text
            .as_ref()
            .unwrap_or_else(|| panic!("{}: no annotated render", path.display()));
        assert!(
            clean.len() <= rendered.len(),
            "{}: the appendix cannot shrink the render",
            path.display()
        );
        assert_eq!(
            report.cuts.len(),
            report.duplicate_count + report.entailed_sentence_count + report.scaffolding_count,
            "{}: a cut has no ledger row",
            path.display()
        );
        let unparsed_sentences = report
            .sentences
            .iter()
            .filter(|sentence| sentence.class == rheo_read::ops::SentenceClass::Unparsed)
            .count();
        let unparsed_chars: usize = report
            .sentences
            .iter()
            .filter(|sentence| sentence.class == rheo_read::ops::SentenceClass::Unparsed)
            .map(|sentence| sentence.sentence.chars().count())
            .sum();
        assert_eq!(
            report
                .coverage
                .iter()
                .map(|count| count.sentences)
                .sum::<usize>(),
            unparsed_sentences,
            "{}: coverage does not partition unparsed sentences",
            path.display()
        );
        assert_eq!(
            report
                .coverage
                .iter()
                .map(|count| count.chars)
                .sum::<usize>(),
            unparsed_chars,
            "{}: coverage does not partition unparsed characters",
            path.display()
        );
        assert_eq!(unparsed_sentences, report.unparsed_count);
        for count in &report.coverage {
            let entry = coverage.entry(count.cause.label()).or_default();
            entry.0 += count.sentences;
            entry.1 += count.chars;
        }
        if !report.cuts.is_empty() {
            assert!(
                rendered.contains("rheo cut ledger"),
                "{}: cuts rendered without derivations",
                path.display()
            );
        }
        for class in rheo_read::ops::PROSE_LAW_CLASSES {
            assert!(
                report.law_coverage.contains_key(*class),
                "{}: missing law class {class}",
                path.display()
            );
        }
        for (class, count) in &report.law_coverage {
            assert!(
                rheo_read::ops::PROSE_LAW_CLASSES.contains(&class.as_str()),
                "{}: unknown law class {class}",
                path.display()
            );
            *law.entry(class.clone()).or_default() += *count;
        }
        for sentence in &report.sentences {
            if sentence.class == rheo_read::ops::SentenceClass::Candidate {
                candidate_chars += sentence.sentence.chars().count();
                candidate_sentences += 1;
            }
        }
        rendered_docs += 1;
    }
    assert_eq!(docs, 40, "the gold is 40 documents");
    assert_eq!(rendered_docs, 40);
    assert!(candidate_sentences > 0, "no candidate class in the 40 docs");
    println!("candidate: {candidate_sentences} sentence(s), {candidate_chars} chars");
    println!("| coverage cause | sentences | chars |");
    println!("| --- | ---: | ---: |");
    for (cause, (sentences, chars)) in &coverage {
        println!("| {cause} | {sentences} | {chars} |");
    }
    println!("| connective | pairs | status |");
    println!("| --- | ---: | --- |");
    for class in rheo_read::ops::PROSE_LAW_CLASSES {
        let count = law.get(*class).copied().unwrap_or(0);
        println!(
            "| {class} | {count} | {} |",
            if count == 0 { "gap" } else { "fired" }
        );
    }
}

#[test]
fn a_definitional_subsumption_fires_on_a_real_pair() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet dict not found");
        return;
    };
    let path = gold_dir().join("doc-036.md");
    let text = fs::read_to_string(&path).expect("document");
    let report = compact_prose(&text, wordnet, None, CompactOptions::default()).expect("compact");
    let edge = report
        .entailments
        .iter()
        .find(|edge| edge.rule_id == "definitional-subsumption")
        .expect("doc-036 has the observer idempotent pair");
    let premise = report
        .claims
        .iter()
        .find(|claim| claim.id == edge.premise)
        .expect("premise");
    let conclusion = report
        .claims
        .iter()
        .find(|claim| claim.id == edge.conclusion)
        .expect("conclusion");
    assert!(
        premise.sentence.contains("observer") && premise.sentence.contains("idempotent"),
        "{}",
        premise.sentence
    );
    assert!(
        conclusion.sentence.contains("The query is an observer"),
        "{}",
        conclusion.sentence
    );
    assert!(edge.witness.contains("idempotent"), "{}", edge.witness);
    assert!(report.law_coverage.get("implication").copied().unwrap_or(0) >= 1);
    assert!(
        report.invariance.sound,
        "{:?}",
        report.invariance.number_diff
    );
}

#[test]
fn a_document_set_subsumption_cuts_the_weaker_sentence() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet dict not found");
        return;
    };
    let doc36 = fs::read_to_string(gold_dir().join("doc-036.md")).expect("doc-036");
    let doc10 = fs::read_to_string(gold_dir().join("doc-010.md")).expect("doc-010");
    let r36 = compact_prose(&doc36, wordnet, None, CompactOptions::default()).expect("doc-036");
    let r10 = compact_prose(&doc10, wordnet, None, CompactOptions::default()).expect("doc-010");
    let cuts = rheo_read::ops::document_set_cuts(&[("doc-036", &r36), ("doc-010", &r10)], wordnet);
    let cut = cuts
        .iter()
        .find(|cut| {
            cut.premise_doc == "doc-036"
                && cut.conclusion_doc == "doc-010"
                && cut.sentence.contains("The query is an observer")
        })
        .unwrap_or_else(|| panic!("no cross-doc cut: {cuts:?}"));
    assert!(cut.witness.contains("idempotent"), "{}", cut.witness);
    assert!(
        !cut.sentence.chars().any(|ch| ch.is_ascii_digit()),
        "the cut sentence must carry no number: {}",
        cut.sentence
    );

    // The set ledger: base minus exactly the allowed conclusion, nothing else.
    let mut base: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    for (doc, report) in [("doc-036", &r36), ("doc-010", &r10)] {
        for claim in &report.claims {
            if claim.status == "admitted" {
                base.insert((doc.to_string(), claim.id.clone()));
            }
        }
    }
    let mut after = base.clone();
    after.remove(&(cut.conclusion_doc.clone(), cut.conclusion.clone()));
    assert_eq!(
        base.difference(&after).count(),
        1,
        "the set ledger may lose only the cut conclusion"
    );
    assert!(after.difference(&base).next().is_none());

    // The render actually removes the sentence; the set cut ledger carries the
    // derivation.
    let rendered = r10.annotated_text.expect("doc-010 render");
    let set = rheo_read::ops::render_set_cut(&rendered, cut);
    let body = set
        .split("rheo set cut ledger")
        .next()
        .expect("body before the set ledger");
    assert!(
        !body.contains("The query is an observer."),
        "the sentence is still in the body"
    );
    assert!(set.contains("rheo set cut ledger"));
    assert!(set.contains("set-definitional-subsumption"));
    assert!(set.contains("doc-036"));
}

#[test]
fn a_document_set_cut_over_the_40_docs_is_exactly_carried() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet dict not found");
        return;
    };
    let Some(reports) = gold_reports() else {
        return;
    };
    let refs: Vec<(&str, &rheo_read::ops::CompactReport)> = reports
        .iter()
        .map(|(id, report)| (id.as_str(), report))
        .collect();
    let cuts = rheo_read::ops::document_set_cuts(&refs, wordnet);
    assert!(!cuts.is_empty(), "the 40-doc set has no semantic cut");
    let receipt_cut = cuts
        .iter()
        .find(|cut| cut.premise_doc == "doc-036" && cut.conclusion_doc == "doc-010")
        .expect("the doc-036 -> doc-010 definitional cut");
    let receipt = receipt_cut.receipt();
    assert_eq!(receipt.kind, "set-cut");
    assert!(receipt.sound);
    let left = receipt.left.as_ref().expect("premise citation");
    let right = receipt.right.as_ref().expect("conclusion citation");
    assert!(left.quote.to_lowercase().contains("idempotent"));
    assert!(right.quote.to_lowercase().contains("observer"));
    assert!(receipt.derivation.contains("doc-010"));
    assert!(receipt.derivation.contains("doc-036"));
    let conclusion_text = fs::read_to_string(gold_dir().join("doc-010.md")).expect("doc-010 text");
    let conclusion_render = reports
        .iter()
        .find(|(id, _)| *id == "doc-010")
        .and_then(|(_, report)| report.compacted_text.as_deref())
        .unwrap_or(&conclusion_text);
    let rendered = rheo_read::ops::render_set_cut(conclusion_render, receipt_cut);
    let body = rendered.split("```text").next().unwrap_or(&rendered);
    assert!(!body.contains(&receipt_cut.sentence));
    assert!(rendered.contains("set cut ledger"));
    assert!(rendered.contains("doc-010") && rendered.contains("doc-036"));
    println!(
        "set-cut receipt: {} p{} `{}` -> p{} `{}`; sound={}",
        receipt.derivation, left.page, left.quote, right.page, right.quote, receipt.sound
    );
    for cut in &cuts {
        assert!(
            !cut.sentence.chars().any(|ch| ch.is_ascii_digit()),
            "a set cut must not drop a number: {}",
            cut.sentence
        );
        assert!(
            !cut.sentence.contains([';', ':']),
            "a set cut must not drop a second clause: {}",
            cut.sentence
        );
        println!(
            "set cut: {} {} -> {} {} | {}",
            cut.premise_doc, cut.premise, cut.conclusion_doc, cut.conclusion, cut.sentence
        );
    }

    let mut base: std::collections::BTreeSet<(String, String)> = std::collections::BTreeSet::new();
    for (id, report) in reports {
        for claim in &report.claims {
            if claim.status == "admitted" {
                base.insert((id.clone(), claim.id.clone()));
            }
        }
    }
    let mut expected: std::collections::BTreeSet<(String, String)> =
        std::collections::BTreeSet::new();
    for cut in &cuts {
        expected.insert((cut.conclusion_doc.clone(), cut.conclusion.clone()));
    }
    let mut after = base.clone();
    for key in &expected {
        assert!(
            after.remove(key),
            "cut conclusion missing from the set: {key:?}"
        );
    }
    assert_eq!(
        base.difference(&after).count(),
        expected.len(),
        "a set cut removed more than its conclusion"
    );
    assert!(after.difference(&base).next().is_none());
    println!(
        "set cuts: {} pair(s), {} unique sentence(s), 0 other claim diff",
        cuts.len(),
        expected.len()
    );
}

#[test]
fn a_duplicate_cut_carries_its_derivation() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet dict not found");
        return;
    };
    let path = gold_dir().join("doc-028.md");
    let text = fs::read_to_string(&path).expect("document");
    let report = compact_prose(&text, wordnet, None, CompactOptions::default()).expect("compact");
    let duplicate = report
        .cuts
        .iter()
        .find(|cut| cut.class == rheo_read::ops::SentenceClass::Duplicate)
        .expect("doc-028 has a duplicate cut");
    assert!(
        duplicate.reason.contains("duplicate of p"),
        "{:?}",
        duplicate.reason
    );
    let rendered = report.annotated_text.expect("annotated render");
    assert!(rendered.contains("rheo cut ledger"), "no ledger");
    assert!(rendered.contains("[duplicate]"), "no duplicate row");
    assert!(
        rendered.contains("duplicate of p"),
        "no duplicate derivation"
    );
}

#[test]
fn the_undivided_universe_has_a_labelled_condensation() {
    let Some(report) = undivided_condensed() else {
        return;
    };
    assert!(report.invariance.sound, "{:?}", report.invariance);
    let condensation = report.condensation.as_ref().expect("a condensation");
    assert!(condensation.lossy, "a condensation is labelled lossy");
    assert!(condensation.kept_chars < condensation.before_chars);
    let reduction = 1.0 - condensation.after_chars as f64 / condensation.before_chars as f64;
    assert!(
        reduction > 0.5,
        "the essential ledger should reduce the book by more than half: {reduction:.2}"
    );
    assert!(!condensation.dropped.is_empty());
    assert!(
        condensation
            .dropped
            .iter()
            .any(|drop| drop.class == "candidate" && drop.sentences > 0)
    );
    assert!(
        condensation.text.contains("quantum potential"),
        "the condensed render keeps an essential claim"
    );
    assert!(
        condensation.antecedents > 0,
        "a deictic opener carries an antecedent"
    );
    assert!(
        condensation.text.matches("\n## ").count() >= 10,
        "numbered headings are preserved"
    );
    assert!(
        condensation.text.matches("\n\n").count() > 100,
        "the page is not one blob"
    );
    for page in 4..=8 {
        assert!(
            !condensation.text.contains(&format!("=== page {page} ===")),
            "a table-of-contents page survives the condensation"
        );
    }
    println!(
        "Undivided condensation: lossy={} kept={} chars {} -> {} ({:.1}%), dropped={:?}",
        condensation.lossy,
        condensation.kept_sentences,
        condensation.before_chars,
        condensation.after_chars,
        reduction * 100.0,
        condensation
            .dropped
            .iter()
            .map(|drop| (drop.class.clone(), drop.sentences))
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_undivided_universe_has_a_law_core() {
    let Some(report) = undivided_core() else {
        return;
    };
    assert!(report.invariance.sound, "{:?}", report.invariance);
    let core = report.condensation.as_ref().expect("a core condensation");
    assert!(core.lossy && core.core);
    assert!(
        core.kept_sentences < report.essential_count,
        "the core is a proper subset of the essential ledger"
    );
    assert!(
        core.kept_chars < core.before_chars / 2,
        "the core keeps less than half the source"
    );
    let reduction = 1.0 - core.after_chars as f64 / core.before_chars as f64;
    assert!(
        reduction > 0.6,
        "the law core should reduce the book by well over half: {reduction:.2}"
    );
    // The broad copula artifacts are gone: a parse fragment is not a law.
    assert!(
        !core.text.contains("Nor is this sort of theory"),
        "{core:?}"
    );
    assert!(
        !core.text.contains("conclusions inevitable"),
        "the section heading is not a law: {core:?}"
    );
    // A real invariant survives.
    assert!(core.text.contains("gauge invariant"), "{core:?}");
    println!(
        "Undivided core: kept={} chars={} of {} ({:.1}% reduction)",
        core.kept_sentences,
        core.kept_chars,
        core.before_chars,
        reduction * 100.0
    );
}

#[test]
fn the_undivided_book_natural_derivations_are_measured() {
    let Some(report) = undivided_default() else {
        return;
    };
    let ponens = report
        .derivations
        .iter()
        .filter(|d| d.rule == "modus ponens")
        .count();
    let tollens = report
        .derivations
        .iter()
        .filter(|d| d.rule == "modus tollens")
        .count();
    println!(
        "Undivided derivations: {} ({} modus ponens, {} modus tollens), {} essential",
        report.derivations.len(),
        ponens,
        tollens,
        report.essential_count
    );
    for d in report.derivations.iter().take(10) {
        println!(
            "  [{}] L{} {} | L{} {} => {}",
            d.rule, d.rule_span.line, d.condition, d.premise_span.line, d.premise, d.consequent
        );
    }
    assert!(
        report.derivations.len() <= report.essential_count,
        "a derivation is not a claim"
    );
    // The book's B29 argument (p244) is the first natural-prose derivation:
    // a purpose-conditional plus a factive negation, by modus tollens.
    assert!(
        tollens >= 1,
        "the B29 argument derives by modus tollens: {:#?}",
        report.derivations
    );
    assert!(
        report
            .derivations
            .iter()
            .any(|d| d.rule == "modus tollens" && d.condition.contains("consistent")),
        "the B29 condition is `consistent`: {:#?}",
        report.derivations
    );
    // The book's expository `This implies that S` chains fire at scale: the
    // nearest complete claim is the antecedent.
    let demonstrative = report
        .derivations
        .iter()
        .filter(|d| d.rule == "demonstrative implication")
        .count();
    assert!(
        demonstrative >= 10,
        "the book's demonstrative implications fire: {demonstrative}"
    );
}

#[cfg(feature = "derived-gold")]
fn compact_key(text: &str) -> String {
    text.chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(feature = "derived-gold")]
fn equation_ref(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    for start in 0..chars.len() {
        if chars[start] != '(' {
            continue;
        }
        let mut seen_dot = false;
        let mut end = start + 1;
        while end < chars.len() && end < start + 8 {
            if chars[end] == ')' {
                if seen_dot {
                    return Some(chars[start..=end].iter().collect());
                }
                break;
            }
            if chars[end] == '.' {
                seen_dot = true;
            }
            if !chars[end].is_ascii_digit() && chars[end] != '.' {
                break;
            }
            end += 1;
        }
    }
    None
}

#[cfg(feature = "derived-gold")]
#[test]
fn the_undivided_core_receipt_refuses_and_the_gold_artifacts_stay_out() {
    let Some(report) = undivided_core() else {
        return;
    };
    let value = report.to_json("undivided");
    let core = &value["core"];
    let status = core["status"].as_str().unwrap_or("");
    assert!(matches!(status, "checked" | "unknown"), "{core}");
    let admitted = core["admitted"].as_u64().unwrap_or(0);
    let entailed = core["entailed"].as_u64().unwrap_or(0);
    let roots = core["roots"].as_u64().unwrap_or(0);
    assert_eq!(roots + entailed, admitted, "{core}");
    if status == "checked" {
        assert!(entailed > 0, "{core}");
    } else {
        assert_eq!(entailed, 0, "{core}");
    }
    assert_eq!(core["udr"], 0.0, "{core}");
    assert!(
        core["unparsed_frontier"].as_u64().unwrap_or(0) > 0,
        "the OCR/unparsed frontier is surfaced: {core}"
    );
    let support = &core["support"];
    let defined = support["defined_terms"].as_u64().unwrap_or(0);
    let supported = support["supported_claims"].as_u64().unwrap_or(0);
    let frontier = support["undefined_frontier"]
        .as_array()
        .map(Vec::len)
        .unwrap_or(0);
    assert!(
        defined >= 50,
        "the term basis reads adjective+noun and cue definitions (>=50 terms): {core}"
    );
    assert!(
        supported > 0,
        "at least one claim uses a defined term: {core}"
    );
    assert!(
        frontier > 0,
        "the undefined-term frontier is surfaced: {core}"
    );
    let frontier_rows = support["undefined_frontier"]
        .as_array()
        .expect("frontier rows");
    assert!(
        frontier_rows.iter().any(|row| row["kind"] == "common"),
        "the frontier splits common terms: {core}"
    );
    assert!(
        frontier_rows.iter().any(|row| row["kind"] == "technical"),
        "the frontier names technical terms: {core}"
    );
    assert!(
        frontier_rows
            .iter()
            .any(|row| row["term"] == "theory" && row["kind"] == "common"),
        "a high-frequency noun is common: {core}"
    );
    assert!(
        !frontier_rows
            .iter()
            .any(|row| row["term"].as_str().unwrap_or("").contains('.')),
        "a dotted fragment is not a frontier term: {core}"
    );
    let basis = report
        .condensation
        .as_ref()
        .map(|c| compact_key(&c.text))
        .unwrap_or_default();
    let basis_raw = report
        .condensation
        .as_ref()
        .map(|c| c.text.clone())
        .unwrap_or_default();
    assert!(
        value["condensation"]["law_spans"].as_u64().unwrap_or(0) >= 3,
        "the core keeps the OCR equation law spans: {value}"
    );
    let gold_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/undivided-core.tsv");
    let gold = fs::read_to_string(gold_path).expect("undivided core gold");
    let mut laws = 0usize;
    let mut kept = 0usize;
    let mut artifacts = 0usize;
    for line in gold.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let columns: Vec<&str> = line.splitn(4, '\t').collect();
        assert_eq!(columns.len(), 4, "gold row: {line}");
        let label = columns[1];
        let key = compact_key(columns[2]);
        let present = basis.contains(&key);
        match label {
            "def" | "law" => {
                laws += 1;
                kept += usize::from(present);
            }
            "artifact" => {
                artifacts += 1;
                assert!(
                    !present,
                    "artifact survived into the term basis: {}",
                    columns[2]
                );
            }
            "unparsed_law" => {
                if let Some(reference) = equation_ref(columns[2]) {
                    assert!(
                        basis_raw.contains(&reference),
                        "equation law {reference} is missing from the core"
                    );
                }
            }
            _ => {}
        }
    }
    assert!(laws > 0 && artifacts > 0);
    println!(
        "Undivided gold: term-basis recall {kept}/{laws}, artifacts excluded {artifacts}, core status={status}, roots={roots}, entailed={entailed}, udr=0, defined_terms={defined}, supported_claims={supported}, undefined_frontier={frontier}"
    );
}

#[test]
fn the_definitional_chain_entails_the_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "A robin is a bird.\n\nA bird is an animal.\n\nA robin is an animal.\n";
    let report = compact_prose(
        text,
        wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("chain fixture");
    assert_eq!(report.entailed_count, 1, "{:?}", report.entailments);
    assert_eq!(report.entailed_sentence_count, 1);
    assert!(report.invariance.sound, "{:?}", report.invariance);
    let conclusion = report
        .sentences
        .iter()
        .find(|sentence| sentence.sentence.contains("A robin is an animal"))
        .expect("conclusion sentence");
    assert_eq!(conclusion.class.label(), "entailed");
    let premise = report.entailments.first().expect("chain edge");
    assert_eq!(premise.rule_id, "definitional-chain");
    println!("chain: {} via `{}`", premise.conclusion, premise.witness);
}

#[test]
fn one_unsafe_entailment_cut_does_not_restore_the_safe_one() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    // Page 2 opens with an entailed conclusion. Cutting it makes the short
    // line below it the page's running head, which changes the `sky is blue`
    // claim. Page 3's conclusion is standalone and safe. The aggregate cut is
    // unsound; the per-cut salvage must keep page 3 and retain page 2.
    let text = concat!(
        "All cats are mammals.\n",
        "All mammals are animals.\n",
        "\u{c}",
        "So: All cats are animals.\n",
        "A short line\n",
        "The sky is blue.\n",
        "\u{c}",
        "All dogs are mammals.\n",
        "All mammals are vertebrates.\n",
        "So: All dogs are vertebrates.\n",
    );
    let report = compact_prose(
        text,
        wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("two-conclusion fixture");
    assert_eq!(report.entailed_count, 2, "{:?}", report.entailments);
    assert_eq!(
        report.entailed_sentence_count, 1,
        "only the standalone conclusion is safe to cut"
    );
    assert!(report.invariance.sound, "{:?}", report.invariance);
    let unsafe_cut = report
        .sentences
        .iter()
        .find(|sentence| sentence.sentence.contains("All cats are animals"))
        .expect("page-initial conclusion");
    assert_ne!(
        unsafe_cut.class.label(),
        "entailed",
        "a cut that changes the running-head claim is retained"
    );
    let safe_cut = report
        .sentences
        .iter()
        .find(|sentence| sentence.sentence.contains("All dogs are vertebrates"))
        .expect("standalone conclusion");
    assert_eq!(safe_cut.class.label(), "entailed");
}

#[test]
fn the_claim_chain_corpus_entails_each_admitted_chain() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/claim-chain.md");
    let text = fs::read_to_string(path).expect("claim-chain corpus");
    let report = compact_prose(
        &text,
        wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact claim-chain corpus");
    let chains: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "definitional-chain")
        .collect();
    assert_eq!(chains.len(), 5, "{:?}", report.entailments);
    // The unique entailed claims are the five chains; the old sixth count was
    // an identity duplicate, not a semantic entailment.
    assert_eq!(
        report.entailed_count,
        chains.len(),
        "{:?}",
        report.entailments
    );
    assert!(report.entailed_sentence_count >= 5);
    assert!(report.invariance.sound, "{:?}", report.invariance);
    for subject in ["robin", "salmon", "sparrow", "dog"] {
        let needle = format!("{subject} is an animal");
        let conclusion = report
            .sentences
            .iter()
            .find(|sentence| sentence.sentence.to_lowercase().contains(&needle))
            .unwrap_or_else(|| panic!("missing conclusion for {subject}"));
        assert_eq!(conclusion.class.label(), "entailed", "{subject}");
    }
    // `plant` is not `plan`; the substring speculative check used to refuse the
    // tree bridge, and the fix admits it.
    let tree = report
        .sentences
        .iter()
        .find(|sentence| sentence.sentence.contains("tree is an organism"))
        .expect("tree conclusion");
    assert_eq!(tree.class.label(), "entailed");
    println!(
        "chain corpus: {} chains, {} entailed, {} removed, sound",
        chains.len(),
        report.entailed_count,
        report.entailed_sentence_count
    );
}

fn assert_chain_core(name: &str, min_chains: usize) {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/gold/{name}"));
    let text = fs::read_to_string(path).expect("chain corpus");
    let report = compact_prose(&text, wordnet, None, CompactOptions::default())
        .expect("compact chain corpus");
    let chains = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "definitional-chain")
        .count();
    let admitted = report
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted")
        .count();
    assert!(
        chains >= min_chains,
        "{name}: at least {min_chains} chains: {chains}"
    );
    assert!(
        chains * 4 >= admitted,
        "{name}: the core covers at least a quarter: {chains}/{admitted}"
    );
    assert!(report.entailed_sentence_count >= min_chains);
    assert!(report.invariance.sound, "{name}: {:?}", report.invariance);
    println!(
        "{name}: {chains} chains / {admitted} admitted = {:.1}% core, {} removed",
        100.0 * chains as f64 / admitted as f64,
        report.entailed_sentence_count
    );
}

#[test]
fn the_large_chain_taxonomy_has_a_quarter_core() {
    assert_chain_core("claim-chain-large.md", 20);
}

#[test]
fn the_plural_chain_taxonomy_has_a_quarter_core() {
    assert_chain_core("claim-chain-plural.md", 20);
}

#[test]
fn a_plural_bridge_chains_with_a_singular_premise() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "A dog is a mammal.\n\nMammals are animals.\n\nA dog is an animal.\n\n\
                The variables are local.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("compact plural chain");
    let bridge = report
        .claims
        .iter()
        .find(|claim| claim.subject == "mammals")
        .expect("plural bridge admitted");
    // A bare plural noun is a definition; a bare adjective stays a property.
    assert_eq!(bridge.pattern, "definition");
    let local = report
        .claims
        .iter()
        .find(|claim| claim.subject == "variables")
        .expect("adjective predicate admitted");
    assert_eq!(local.pattern, "property");
    let chains = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "definitional-chain")
        .count();
    assert_eq!(chains, 1, "{:?}", report.entailments);
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "plural chain: {chains} chain, bridge `{}` -> `{}`",
        bridge.subject, bridge.object
    );
}

#[test]
fn property_inheritance_entails_the_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "Birds are animals.\n\nAll animals have cells.\n\nThus, birds have cells.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("property corpus");
    let props: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "property-inheritance")
        .collect();
    assert_eq!(props.len(), 1, "{:?}", report.entailments);
    assert!(
        props[0].witness.contains("Birds are animals"),
        "{:?}",
        props[0]
    );
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "property: {} via `{}`",
        props[0].conclusion, props[0].witness
    );
}

#[test]
fn the_property_chain_taxonomy_has_a_quarter_core() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/claim-property.md");
    let text = fs::read_to_string(path).expect("property corpus");
    let report = compact_prose(&text, wordnet, None, CompactOptions::default())
        .expect("compact property corpus");
    let props = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "property-inheritance")
        .count();
    let admitted = report
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted")
        .count();
    assert!(props >= 20, "at least 20 property chains: {props}");
    assert!(
        props * 4 >= admitted,
        "the property core covers a quarter: {props}/{admitted}"
    );
    assert_eq!(report.entailed_sentence_count, props);
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "property corpus: {props} chains / {admitted} admitted = {:.1}% core, {} removed",
        100.0 * props as f64 / admitted as f64,
        report.entailed_sentence_count
    );
}

#[test]
fn a_multi_word_noun_head_chains() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "Snakes are reptiles.\n\nReptiles are cold-blooded animals.\n\n\
                Snakes are cold-blooded animals.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("multi-word head corpus");
    let kind = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "definitional-chain")
        .count();
    assert_eq!(kind, 1, "{:?}", report.entailments);
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!("head chain: {kind}");
}

#[test]
fn negative_inheritance_entails_the_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "No philosophers are evil.\n\nAll Greeks are philosophers.\n\nNo Greeks are evil.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("celarent corpus");
    let neg: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "negative-inheritance")
        .collect();
    assert_eq!(neg.len(), 1, "{:?}", report.entailments);
    assert!(
        neg[0].witness.contains("No philosophers are evil"),
        "{:?}",
        neg[0]
    );
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!("negative: {} via `{}`", neg[0].conclusion, neg[0].witness);
}

#[test]
fn cesare_entails_the_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "All students are eligible for student government.\n\n\
                No teachers are eligible for student government.\n\n\
                No teachers are students.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("cesare corpus");
    let cesare: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "cesare")
        .collect();
    assert_eq!(cesare.len(), 1, "{:?}", report.entailments);
    assert!(
        cesare[0].witness.contains("All students are eligible"),
        "{:?}",
        cesare[0]
    );
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "cesare: {} via `{}`",
        cesare[0].conclusion, cesare[0].witness
    );
}

#[test]
fn darii_entails_the_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "All Greeks are philosophers.\n\nSome Athenians are Greeks.\n\n\
                Some Athenians are philosophers.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("darii corpus");
    let darii: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "darii")
        .collect();
    assert_eq!(darii.len(), 1, "{:?}", report.entailments);
    assert!(darii[0].witness.contains("Some Athenians are Greeks"));
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!("darii: {} via `{}`", darii[0].conclusion, darii[0].witness);
}

#[test]
fn ferio_entails_the_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "No philosophers are evil.\n\nSome Athenians are philosophers.\n\n\
                Some Athenians are not evil.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("ferio corpus");
    let ferio: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "ferio")
        .collect();
    assert_eq!(ferio.len(), 1, "{:?}", report.entailments);
    assert!(ferio[0].witness.contains("Some Athenians are philosophers"));
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!("ferio: {} via `{}`", ferio[0].conclusion, ferio[0].witness);
}

#[test]
fn festino_entails_the_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "No Greeks are Romans.\n\nSome Athenians are Romans.\n\n\
                Some Athenians are not Greeks.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("festino corpus");
    let festino: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "festino")
        .collect();
    assert_eq!(festino.len(), 1, "{:?}", report.entailments);
    assert!(festino[0].witness.contains("No Greeks are Romans"));
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "festino: {} via `{}`",
        festino[0].conclusion, festino[0].witness
    );
}

#[test]
fn baroco_entails_the_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "All Greeks are philosophers.\n\nSome Athenians are not philosophers.\n\n\
                Some Athenians are not Greeks.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("baroco corpus");
    let baroco: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "baroco")
        .collect();
    assert_eq!(baroco.len(), 1, "{:?}", report.entailments);
    assert!(baroco[0].witness.contains("All Greeks are philosophers"));
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "baroco: {} via `{}`",
        baroco[0].conclusion, baroco[0].witness
    );
}

#[test]
fn dimatis_entails_the_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "Some Greeks are philosophers.\n\nAll philosophers are mortal.\n\n\
                Some mortals are Greeks.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("dimatis corpus");
    let dimatis: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "dimatis")
        .collect();
    assert_eq!(dimatis.len(), 1, "{:?}", report.entailments);
    assert!(dimatis[0].witness.contains("Some Greeks are philosophers"));
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "dimatis: {} via `{}`",
        dimatis[0].conclusion, dimatis[0].witness
    );
}

#[test]
fn bramantip_existential_is_refused() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    // Two universals do not entail an existence claim; Bramantip's particular
    // conclusion needs an explicit existence premise.
    let text = "All Greeks are philosophers.\n\nAll philosophers are mortal.\n\n\
                Some mortals are Greeks.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("bramantip corpus");
    assert!(report.invariance.sound, "{:?}", report.invariance);
    let conclusion = report
        .sentences
        .iter()
        .find(|sentence| sentence.sentence.contains("Some mortals are Greeks"))
        .expect("existential conclusion");
    assert_ne!(conclusion.class.label(), "entailed");
    assert!(
        report
            .entailments
            .iter()
            .all(|edge| edge.rule_id != "bramantip"),
        "{:?}",
        report.entailments
    );
    println!("bramantip: existential refused");
}

#[test]
fn cue_definition_entails_the_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "We call the implicate order the holomovement.\n\n\
                The holomovement is a process.\n\n\
                The implicate order is a process.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("cue definition corpus");
    let chains: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "definitional-chain")
        .collect();
    assert_eq!(chains.len(), 1, "{:?}", report.entailments);
    assert!(chains[0].witness.contains("We call the implicate order"));
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!("cue: {} via `{}`", chains[0].conclusion, chains[0].witness);
}

#[test]
fn the_cue_definition_corpus_has_a_quarter_core() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/claim-cue.md");
    let text = fs::read_to_string(path).expect("cue corpus");
    let report =
        compact_prose(&text, wordnet, None, CompactOptions::default()).expect("compact cue corpus");
    let chains = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "definitional-chain")
        .count();
    let admitted = report
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted")
        .count();
    assert!(chains >= 20, "at least 20 cue chains: {chains}");
    assert!(
        chains * 4 >= admitted,
        "the cue core covers a quarter: {chains}/{admitted}"
    );
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "cue corpus: {chains} chains / {admitted} admitted = {:.1}% core, {} removed",
        100.0 * chains as f64 / admitted as f64,
        report.entailed_sentence_count
    );
}

#[test]
fn the_combined_closed_corpus_has_a_quarter_core() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/claim-combined.md");
    let text = fs::read_to_string(path).expect("combined corpus");
    let report = compact_prose(&text, wordnet, None, CompactOptions::default())
        .expect("compact combined corpus");
    let chains = report
        .entailments
        .iter()
        .filter(|edge| {
            matches!(
                edge.rule_id.as_str(),
                "definitional-chain" | "property-inheritance"
            )
        })
        .count();
    let admitted = report
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted")
        .count();
    assert!(chains >= 100, "at least 100 chains: {chains}");
    assert!(
        chains * 4 >= admitted,
        "the combined core covers a quarter: {chains}/{admitted}"
    );
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "combined corpus: {chains} chains / {admitted} admitted = {:.1}% core, {} removed",
        100.0 * chains as f64 / admitted as f64,
        report.entailed_sentence_count
    );
}

#[test]
fn the_syllogism_corpus_has_a_core() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/claim-syllogism.md");
    let text = fs::read_to_string(path).expect("syllogism corpus");
    let report = compact_prose(&text, wordnet, None, CompactOptions::default())
        .expect("compact syllogism corpus");
    let forms = [
        "negative-inheritance",
        "cesare",
        "darii",
        "ferio",
        "festino",
        "baroco",
        "dimatis",
    ];
    let chains = report
        .entailments
        .iter()
        .filter(|edge| forms.contains(&edge.rule_id.as_str()))
        .count();
    let admitted = report
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted")
        .count();
    assert!(
        chains >= 28,
        "at least 28 syllogism chains: {chains}, {:?}",
        report.entailments
    );
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "syllogism corpus: {chains} chains / {admitted} admitted = {:.1}% core, {} removed",
        100.0 * chains as f64 / admitted as f64,
        report.entailed_sentence_count
    );
}

#[test]
fn the_closure_derives_unstated_class_links() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "Alpha is a beta.\n\nBeta is a gamma.\n\nGamma is a delta.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("closure corpus");
    assert_eq!(report.closure.direct, 3, "{:?}", report.closure);
    assert_eq!(report.closure.derived, 3, "{:?}", report.closure);
    assert_eq!(report.closure.covered, 6, "{:?}", report.closure);
    assert_eq!(report.closure.top, 1, "{:?}", report.closure);
    assert_eq!(report.closure.pairs.len(), 3, "{:?}", report.closure);
    assert!(
        report
            .closure
            .pairs
            .iter()
            .any(|pair| pair == "alpha -> gamma via beta"),
        "{:?}",
        report.closure.pairs
    );
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!("closure: {} pairs", report.closure.pairs.len());
}

#[test]
fn closure_answers_a_class_question_with_a_two_premise_proof() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "Alpha is a beta.\n\nBeta is a gamma.\n\nGamma is a delta.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("closure corpus");
    let proof = closure_answer(&report, wordnet, "alpha", "delta").expect("derived answer");
    assert!(proof.contains("alpha -> gamma"), "{proof}");
    assert!(proof.contains("gamma -> delta"), "{proof}");
    let stated = closure_answer(&report, wordnet, "alpha", "beta").expect("stated answer");
    assert!(stated.contains("(stated)"), "{stated}");
    println!("closure answer: {proof}");
}

#[test]
fn closure_answers_the_combined_corpus_and_refuses_absence() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/claim-combined.md");
    let text = fs::read_to_string(path).expect("combined corpus");
    let report = compact_prose(&text, wordnet, None, CompactOptions::default())
        .expect("compact combined corpus");
    let proof = closure_answer(&report, wordnet, "rose", "organism").expect("rose/organism");
    assert!(proof.contains("plant"), "{proof}");
    assert!(closure_answer(&report, wordnet, "rose", "quantum").is_none());
    println!("combined closure answer: {proof}");
}

#[test]
fn the_undivided_closure_derives_nothing() {
    let Some(report) = undivided_default() else {
        return;
    };
    let Some(wordnet) = wordnet() else {
        return;
    };
    assert_eq!(report.closure.derived, 0, "{:?}", report.closure);
    assert!(closure_answer(report, wordnet, "implicate order", "phenomenon").is_none());
    // The book is not a taxonomy: no class chain. It does state arguments;
    // the 18 demonstrative conclusions are stated, the rest are forms.
    assert_eq!(report.entailed_count, 0, "no cuttable chain");
    assert_eq!(report.derivations.len(), 542, "the book's argument forms");
    let stated = report.derivations.iter().filter(|d| d.stated).count();
    assert_eq!(stated, 18, "the demonstrative conclusions are stated");
    // The book's proposed "general order" is the implicate order, labelled
    // hypothetical because the modifier premise is a candidate.
    assert!(
        report.closure.aliases.iter().any(|alias| {
            alias.contains("general order = implicate order") && alias.contains("hypothetical")
        }),
        "{:?}",
        report.closure.aliases
    );
    assert!(
        report.closure.properties.iter().any(|property| {
            property.contains("explicate order is universal via general order")
                && property.contains("hypothetical")
        }),
        "{:?}",
        report.closure.properties
    );
    println!(
        "undivided closure: 0 derived, 542 arguments, 18 stated, hypothetical general-order property"
    );
}

#[test]
fn a_class_property_is_inherited_and_a_subjective_one_is_not() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "The implicate order is universal.\n\nThe explicate order is a particular case of the implicate order.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("class property corpus");
    assert!(
        report
            .closure
            .properties
            .iter()
            .any(|row| row == "explicate order is universal via implicate order"),
        "{:?}",
        report.closure.properties
    );
    // A subjective adjective is a comment, not a class property.
    let subjective = "The implicate order is interesting.\n\nThe explicate order is a particular case of the implicate order.\n";
    let report = compact_prose(subjective, wordnet, None, CompactOptions::default())
        .expect("subjective corpus");
    assert!(
        !report
            .closure
            .properties
            .iter()
            .any(|row| row.contains("interesting")),
        "{:?}",
        report.closure.properties
    );
}

#[test]
fn a_case_reduction_is_a_class_relation_and_inherits_a_property() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "The implicate order is universal.\n\nThe explicate order is important as a particular case of the implicate order.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("case reduction corpus");
    assert!(
        report
            .closure
            .properties
            .iter()
            .any(|row| row == "explicate order is universal via implicate order"),
        "{:?}",
        report.closure.properties
    );
}

#[test]
fn a_modal_case_reduction_is_admitted_and_the_description_is_the_gap() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "The implicate order is universal.\n\nThe explicate order will be important within this approach only as a particular case of the general order.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("modal reduction corpus");
    // The class relation is asserted despite the modal comment.
    assert_eq!(report.closure.direct, 1, "{:?}", report.closure);
    // "the general order" is a description, not the named implicate order:
    // the property chain waits on the description resolution.
    assert!(report.closure.properties.is_empty(), "{:?}", report.closure);
}

#[test]
fn a_description_with_a_candidate_modifier_is_a_hypothetical_alias() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "The implicate order will have the kind of general necessity that is suitable for expressing the basic laws of physics.\n\nThe implicate order is universal.\n\nThe explicate order will be important within this approach only as a particular case of the general order.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("hypothetical alias corpus");
    assert!(
        report
            .closure
            .aliases
            .iter()
            .any(|alias| alias.contains("general order = implicate order")
                && alias.contains("hypothetical")),
        "{:?}",
        report.closure.aliases
    );
    assert!(
        report.closure.properties.iter().any(|property| property
            .contains("explicate order is universal via general order")
            && property.contains("hypothetical")),
        "{:?}",
        report.closure.properties
    );
}

#[test]
fn a_frame_complement_is_the_claim_with_its_tier() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "We say that the implicate order is universal.\n\nWe propose that the implicate order has general necessity.\n\nBohr says that the implicate order is local.\n\nIt is clear that the explicate order is universal.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("frame corpus");
    let status = |subject: &str, object: &str| {
        report
            .claims
            .iter()
            .find(|claim| claim.subject == subject && claim.object == object)
            .map(|claim| claim.status.as_str())
    };
    assert_eq!(status("implicate order", "universal"), Some("admitted"));
    assert_eq!(status("explicate order", "universal"), Some("admitted"));
    assert_eq!(
        status("implicate order", "general necessity"),
        Some("candidate")
    );
    assert_eq!(status("implicate order", "local"), Some("candidate"));
}

#[test]
fn a_proposed_reduction_is_a_hypothetical_property_chain() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "We propose that the implicate order has general necessity.\n\nWe propose that the explicate order is a particular case of the general order.\n\nThe implicate order is universal.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("proposed reduction corpus");
    assert!(
        report.closure.aliases.iter().any(|alias| {
            alias.contains("general order = implicate order") && alias.contains("hypothetical")
        }),
        "{:?}",
        report.closure.aliases
    );
    assert!(
        report.closure.properties.iter().any(|property| {
            property.contains("explicate order is universal via general order")
                && property.contains("hypothetical")
        }),
        "{:?}",
        report.closure.properties
    );
}

#[test]
fn an_ambiguous_description_is_refused() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "The implicate order has general necessity.\n\nThe explicate order has general necessity.\n\nThe explicate order is a particular case of the general order.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("ambiguous description corpus");
    assert!(
        report
            .closure
            .refused_aliases
            .iter()
            .any(|refusal| refusal.contains("general order")),
        "{:?}",
        report.closure.refused_aliases
    );
    assert!(
        report.closure.aliases.is_empty(),
        "{:?}",
        report.closure.aliases
    );
}

#[test]
fn the_reduction_measures_the_smallest_distinctions() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "Alpha is a beta.\n\nBeta is a gamma.\n\nGamma is a delta.\n\n\
                Alpha is a gamma.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("reduction corpus");
    assert_eq!(report.closure.direct, 4, "{:?}", report.closure);
    assert_eq!(report.closure.derived, 2, "{:?}", report.closure);
    assert_eq!(report.closure.reduction, 3, "{:?}", report.closure);
    assert_eq!(report.closure.redundant, 1, "{:?}", report.closure);
    assert!(
        report
            .closure
            .redundant_pairs
            .iter()
            .any(|pair| pair == "alpha -> gamma via beta"),
        "{:?}",
        report.closure.redundant_pairs
    );
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "reduction: {} of {}",
        report.closure.reduction, report.closure.direct
    );
}

#[test]
fn the_reduction_cuts_a_deeper_redundant_premise() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "Alpha is a beta.\n\nBeta is a gamma.\n\nGamma is a delta.\n\n\
                Delta is an epsilon.\n\nAlpha is an epsilon.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("deep reduction corpus");
    let reduction: Vec<_> = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "transitive-reduction")
        .collect();
    assert_eq!(reduction.len(), 1, "{:?}", report.entailments);
    assert!(
        reduction[0].witness.contains("via delta"),
        "{:?}",
        reduction
    );
    assert_eq!(report.entailed_count, 1);
    assert_eq!(report.entailed_sentence_count, 1);
    let conclusion = report
        .sentences
        .iter()
        .find(|sentence| sentence.sentence.contains("Alpha is an epsilon"))
        .expect("deep conclusion");
    assert_eq!(conclusion.class.label(), "entailed");
    assert_eq!(report.closure.reduction, 4, "{:?}", report.closure);
    assert_eq!(report.closure.redundant, 1, "{:?}", report.closure);
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!("deep reduction: {}", reduction[0].witness);
}

#[test]
fn a_dense_hierarchy_reduces_by_two_thirds() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/claim-dense.md");
    let text = fs::read_to_string(path).expect("dense hierarchy");
    let report = compact_prose(&text, wordnet, None, CompactOptions::default())
        .expect("compact dense hierarchy");
    assert_eq!(report.closure.direct, 15, "{:?}", report.closure);
    assert_eq!(report.closure.reduction, 5, "{:?}", report.closure);
    assert_eq!(report.closure.redundant, 10, "{:?}", report.closure);
    assert!(
        report.closure.redundant * 3 >= report.closure.direct * 2,
        "the reduction is at least two thirds: {:?}",
        report.closure
    );
    assert_eq!(report.entailed_count, 10, "{:?}", report.entailments);
    assert_eq!(report.entailed_sentence_count, 10);
    let reduction = report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "transitive-reduction")
        .count();
    assert_eq!(reduction, 10);
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!(
        "dense: {} redundant / {} direct = {:.1}%",
        report.closure.redundant,
        report.closure.direct,
        100.0 * report.closure.redundant as f64 / report.closure.direct as f64
    );
}

#[test]
fn an_example_paragraph_is_not_a_factual_premise() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "# A logic worksheet\n\nInvalid example:\nAll poodles are dogs.\n\
                All beagles are dogs.\nAll poodles are beagles.\n\n\
                All cats are mammals.\nAll mammals are animals.\nAll cats are animals.\n";
    let report =
        compact_prose(text, wordnet, None, CompactOptions::default()).expect("example corpus");
    assert!(
        report
            .claims
            .iter()
            .filter(|claim| claim.sentence.to_lowercase().contains("poodle"))
            .all(|claim| claim.status == "candidate"),
        "{:?}",
        report.claims
    );
    assert!(
        !report
            .entailments
            .iter()
            .any(|edge| edge.witness.contains("poodle")),
        "{:?}",
        report.entailments
    );
    assert!(
        report
            .entailments
            .iter()
            .any(|edge| edge.rule_id == "definitional-chain" && edge.witness.contains("cats")),
        "{:?}",
        report.entailments
    );
    let cats = report
        .sentences
        .iter()
        .find(|sentence| sentence.sentence.contains("All cats are animals"))
        .expect("cats conclusion");
    assert_eq!(cats.class.label(), "entailed");
    assert!(report.invariance.sound, "{:?}", report.invariance);
    println!("example: candidate, factual chain fires");
}

#[test]
fn the_go_book_is_sound() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let configured = std::env::var_os("RHEO_GO_TEXT").map(PathBuf::from);
    let data = std::env::var_os("RHEO_DATA")
        .map(|root| PathBuf::from(root).join("go/the-go-programming-language.txt"));
    let local = root().join("corpora/text/the-go-programming-language.txt");
    let Some(path) = [configured, data, Some(local)]
        .into_iter()
        .flatten()
        .find(|path| path.is_file())
    else {
        eprintln!("skip: Go book not found; set RHEO_GO_TEXT or RHEO_DATA");
        return;
    };
    let text = fs::read_to_string(&path).expect("Go book");
    let report =
        compact_prose(&text, wordnet, None, CompactOptions::default()).expect("compact Go book");
    assert!(report.invariance.sound, "{:?}", report.invariance);
    assert_eq!(report.invariance.claim_diff.len(), 0);
    assert_eq!(report.invariance.event_diff.len(), 0);
    assert_eq!(report.invariance.number_diff.len(), 0);
    let receipts: Vec<_> = report
        .illogicality_receipts()
        .into_iter()
        .filter(|receipt| receipt.kind == "duplicate")
        .collect();
    // Duplicate cuts in the Go book are heading-glued code-output rows; the
    // title-line boundary keeps those rows, so the multi-cut evidence is the
    // Rust book. Any duplicate receipt that remains must still be proven.
    for receipt in &receipts {
        assert!(receipt.left.is_some(), "{receipt:?}");
        assert!(receipt.right.is_some(), "{receipt:?}");
        assert!(receipt.sound);
    }
    println!(
        "Go book: sentences={} essential={} claims={} events_sound={} numbers={} duplicate_receipts={}",
        report.total_sentences,
        report.essential_count,
        report.claims.len(),
        report.invariance.sound,
        report.invariance.numbers_before,
        receipts.len()
    );
}

/// The span cut removes exact source spans: it keeps every kept byte, cuts a
/// layout-only sentence, and is sound by the same claim/event/number witness.
#[test]
fn a_span_cut_redacts_a_layout_sentence_and_stays_sound() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "# Ledger\n\nThe door is open.\n\nA quiet room.\n\nThe window is shut.\n";
    let report = compact_prose(
        text,
        wordnet,
        None,
        CompactOptions {
            span_cut: true,
            ..CompactOptions::default()
        },
    )
    .expect("compact the fixture");
    let cut = report.span_cut.expect("span cut requested");
    assert!(cut.sound, "{:?}", cut.refusal);
    assert!(cut.reduction_bps > 0, "a layout sentence is cut");
    let rendered = cut.text.expect("a sound cut exposes its text");
    assert!(
        !rendered.contains("A quiet room."),
        "the noun phrase is cut"
    );
    assert!(rendered.contains("# Ledger"), "the heading is not a cut");
    assert!(rendered.contains("The door is open."));
    assert!(rendered.contains("The window is shut."));
    assert_eq!(cut.retained.len(), 0);
    // Every dropped sentence names its law, and the licences partition the
    // dropped set: a class with no licence would be a silent removal.
    assert!(cut.dropped > 0, "the fixture cuts something");
    assert_eq!(
        cut.licences
            .iter()
            .map(|licence| licence.dropped)
            .sum::<usize>(),
        cut.dropped,
        "licences partition the dropped sentences"
    );
    for licence in &cut.licences {
        assert!(
            rheo_reason::license::CutLaw::ALL
                .iter()
                .any(|law| law.name() == licence.law),
            "{} is a declared cut law",
            licence.law
        );
        assert!(!licence.obligations.is_empty());
        for obligation in licence.obligations {
            assert!(rheo_reason::license::is_declared(obligation));
        }
    }
    assert!(
        cut.licences
            .iter()
            .any(|licence| licence.law.starts_with("layout-")),
        "the noun phrase is cut under a layout law"
    );
    // The licensed ceiling is reported before any cut is taken, and the noun
    // phrase is inside it.
    assert!(
        report.licensed_chars >= "A quiet room.".len(),
        "licensed {} chars",
        report.licensed_chars
    );
}

/// A document with no layout to cut reports a zero licensed ceiling: the
/// estimate is a measurement, not a promise.
#[test]
fn a_clean_document_licenses_nothing() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let report = compact_prose(
        "The door is open.\n\nThe window is shut.\n",
        wordnet,
        None,
        CompactOptions::default(),
    )
    .expect("compact the fixture");
    assert_eq!(report.licensed_chars, 0);
    assert_eq!(report.licensed_bps, 0);
}

/// A stated syllogism in one sentence (`A is B, B is C, therefore A is C`)
/// splits into two premises and a conclusion, and the conclusion is entailed.
#[test]
fn a_stated_syllogism_is_three_claims_and_one_entailment() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "A dog is a mammal, a mammal is an animal, therefore a dog is an animal.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("compact the syllogism");
    assert_eq!(
        report.claims.len(),
        3,
        "{:?}",
        report
            .claims
            .iter()
            .map(|claim| (&claim.subject, &claim.verb, &claim.object))
            .collect::<Vec<_>>()
    );
    assert_eq!(report.entailments.len(), 1, "{:?}", report.entailments);
    assert_eq!(report.entailments[0].rule_id, "sentence-conclusion");
    assert!(report.invariance.sound);
}

/// A parenthetical closure (`(... therefore ...)`) and an NBSP label colon
/// are both read as clauses, and the closure is entailed.
#[test]
fn a_parenthetical_closure_and_an_nbsp_label_are_read() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "In practice, chains state the closure (as in: a dog is a mammal, a mammal is \
                an animal, therefore a dog is an animal).\n\nPremise 1:\u{a0}All cats are mammals.\n";
    let report = compact_prose(text, wordnet, None, CompactOptions::default())
        .expect("compact the parenthetical");
    let subjects: Vec<(&str, &str)> = report
        .claims
        .iter()
        .map(|claim| (claim.subject.as_str(), claim.object.as_str()))
        .collect();
    assert!(subjects.contains(&("dog", "animal")), "{subjects:?}");
    assert!(subjects.contains(&("cats", "mammals")), "{subjects:?}");
    assert!(
        report
            .entailments
            .iter()
            .any(|entail| entail.rule_id == "sentence-conclusion"),
        "{:?}",
        report.entailments
    );
    assert!(report.invariance.sound);
}

/// The 40-doc gold corpus: every span cut is sound (0 claim/event/number
/// diffs) and the mean is at the measured 8.79% ceiling, not a class whitelist.
#[test]
fn the_gold_corpus_span_cut_is_sound_and_near_the_ceiling() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let mut docs = 0usize;
    let mut sum = 0u64;
    let mut min = u32::MAX;
    let mut max = 0u32;
    let mut licences: std::collections::BTreeMap<(&'static str, &'static str), (usize, usize)> =
        Default::default();
    for entry in fs::read_dir(gold_dir()).expect("gold dir") {
        let path = entry.expect("entry").path();
        if !path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("doc-") && name.ends_with(".md"))
        {
            continue;
        }
        let text = fs::read_to_string(&path).expect("gold doc");
        let report = compact_prose(
            &text,
            wordnet,
            None,
            CompactOptions {
                span_cut: true,
                ..CompactOptions::default()
            },
        )
        .expect("compact a gold doc");
        let cut = report.span_cut.expect("span cut requested");
        assert!(cut.sound, "{}: {:?}", path.display(), cut.refusal);
        assert!(cut.diffs.is_empty(), "{}: {:?}", path.display(), cut.diffs);
        assert_eq!(
            cut.licences
                .iter()
                .map(|licence| licence.dropped)
                .sum::<usize>(),
            cut.dropped,
            "{}: licences partition the dropped sentences",
            path.display()
        );
        for licence in &cut.licences {
            let entry = licences.entry((licence.law, licence.cause)).or_default();
            entry.0 += licence.dropped;
            entry.1 += licence.chars;
        }
        docs += 1;
        sum += u64::from(cut.reduction_bps);
        min = min.min(cut.reduction_bps);
        max = max.max(cut.reduction_bps);
    }
    assert_eq!(docs, 40, "the gold corpus has 40 documents");
    let mean = sum / docs as u64;
    eprintln!("span-cut: {docs} sound, mean {mean} bps, min {min}, max {max}");
    let quoted: usize = licences.values().map(|(dropped, _)| dropped).sum();
    let chars: usize = licences.values().map(|(_, chars)| chars).sum();
    eprintln!("span-cut licences: {quoted} dropped / {chars} chars by law");
    for ((law, cause), (dropped, chars)) in &licences {
        eprintln!("  {law} / {cause}: {dropped} sentence(s), {chars} chars");
    }
    // The floor moved 850 → 830 bps when the coordinated-subject law admitted
    // two real claims in the gold corpus: a claim is no longer cuttable
    // layout, so the mean falls by the claims' share (measured: 833 bps). The
    // cut still removes ~8.3% of the corpus soundly; this is a recorded trade,
    // not a threshold fitted to a failure.
    assert!(
        mean >= 830,
        "the span cut mean is {mean} bps, below the 8.3% floor"
    );
}

/// A real gold document's span cut is sound and removes close to a tenth of
/// its bytes. This is the clean-corpus ceiling, not a lossy class whitelist.
/// The floor is 8.4%: admitting the three `must` requirements and the
/// intransitive modal claims (`X can fly`) makes the ledger fuller and retains
/// more layout, which is the correct trade (measured 9.18% -> 8.53%).
#[test]
fn a_gold_document_span_cut_is_sound_and_visible() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = gold_dir().join("doc-036.md");
    let text = fs::read_to_string(&path).expect("gold doc");
    let report = compact_prose(
        &text,
        wordnet,
        None,
        CompactOptions {
            span_cut: true,
            ..CompactOptions::default()
        },
    )
    .expect("compact doc-036");
    let cut = report.span_cut.expect("span cut requested");
    assert!(cut.sound, "{:?}", cut.refusal);
    assert!(
        cut.reduction_bps >= 840,
        "doc-036 span cut is {:.2}%",
        cut.reduction_bps as f64 / 100.0
    );
    assert!(cut.text.is_some());
}
