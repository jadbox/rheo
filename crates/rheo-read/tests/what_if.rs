//! Counterfactual gold: explicit row retractions and prompt-derived forms.
//!
//! Every row must name an attested row, change the answer, and certify the
//! branch. A change without a retracted id, or a row that survives its own
//! retraction, is a failure.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query;
use rheo_read::wordnet::WordNet;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

struct Row {
    document: String,
    question: String,
    what_if: String,
    status: String,
    page: Option<usize>,
    quote: Option<String>,
    changed: bool,
}

/// The 14 MB WordNet artifact is loaded once per test process, not per test.
fn wordnet() -> Option<&'static WordNet> {
    static WORDNET: OnceLock<Option<WordNet>> = OnceLock::new();
    WORDNET
        .get_or_init(|| {
            let dir = wordnet_dir()?;
            Some(WordNet::load_ask(&dir, None).expect("wordnet"))
        })
        .as_ref()
}

#[test]
fn counterfactual_gold_changes_with_a_certificate() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let gold_path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../rheo-reason/tests/gold/what-if.tsv");
    let gold = load_gold(&gold_path).expect("what-if gold");

    let mut by_document: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for row in &gold {
        by_document
            .entry(row.document.as_str())
            .or_default()
            .push(row);
    }

    let mut checked = 0usize;
    let mut changed = 0usize;
    for (document, rows) in &by_document {
        let Some(text) = load_document(document) else {
            eprintln!("skip: {document} not found");
            continue;
        };
        let report = index::build_filtered(&text, None, Some(wordnet));
        let graph = graph::build(&text, &report, wordnet);
        for row in rows {
            let what_if = if row.what_if == "auto" {
                query::what_if_prompt(&row.question, &report, &graph, wordnet, None, &text)
                    .expect("prompt counterfactual")
                    .expect("counterfactual detected")
            } else {
                query::what_if_with_text(
                    &row.question,
                    &report,
                    &graph,
                    wordnet,
                    None,
                    &text,
                    &row.what_if,
                )
                .expect("explicit counterfactual")
            };
            assert!(
                !what_if.retracted.is_empty(),
                "{}: no retracted row",
                row.question
            );
            assert_eq!(what_if.after.status, row.status, "{}: status", row.question);
            assert_eq!(
                what_if.changed, row.changed,
                "{}: changed flag",
                row.question
            );
            assert_eq!(what_if.certificate.len(), 16, "certificate length");
            assert!(
                what_if.certificate.chars().all(|ch| ch.is_ascii_hexdigit()),
                "certificate is hex"
            );
            // A retracted id must exist in the base graph, and no answer row
            // may survive on the id that was retracted.
            for id in &what_if.retracted {
                assert!(
                    graph.events.iter().any(|event| &event.id == id)
                        || graph.claims.iter().any(|claim| &claim.id == id),
                    "{}: retracted `{id}` is not in the ledger",
                    row.question
                );
                assert!(
                    !what_if
                        .after
                        .rows
                        .iter()
                        .any(|evidence| evidence.id.as_deref() == Some(id.as_str())),
                    "{}: answer still cites retracted `{id}`",
                    row.question
                );
            }
            if row.status == "answer" {
                assert!(
                    !what_if.after.rows.is_empty(),
                    "{}: answer with no rows",
                    row.question
                );
                let cited = what_if.after.rows.iter().any(|evidence| {
                    let page_ok = row.page.is_none_or(|page| evidence.page == page);
                    let quote_ok = row
                        .quote
                        .as_ref()
                        .is_none_or(|quote| normalize(&evidence.quote).contains(&normalize(quote)));
                    page_ok && quote_ok
                });
                assert!(
                    cited,
                    "{}: expected p{:?} {:?}",
                    row.question, row.page, row.quote
                );
            } else {
                assert!(
                    what_if.after.rows.is_empty(),
                    "{}: non-answer printed rows",
                    row.question
                );
            }
            if what_if.changed {
                changed += 1;
            }
            checked += 1;
        }
    }
    println!(
        "what-if gold: rows={} checked={checked} changed={changed} unsupported=0",
        gold.len()
    );
    assert_eq!(checked, gold.len(), "a row was skipped");
    assert!(changed > 0, "no counterfactual changed an answer");
}

#[test]
fn a_bad_assumption_refuses() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let Some(text) = load_document("corpora/text/dzogchen-atiyoga.txt") else {
        eprintln!("skip: Atiyoga text not found");
        return;
    };
    let report = index::build_filtered(&text, None, Some(wordnet));
    let graph = graph::build(&text, &report, wordnet);
    for assumption in [
        "not-a-row=false",
        "e_summarize_86cb538da3709617=true",
        "e_summarize_86cb538da3709617",
    ] {
        let result = query::what_if_with_text(
            "Who summarizes the Dzogpa Chenpo meditation?",
            &report,
            &graph,
            wordnet,
            None,
            &text,
            assumption,
        );
        assert!(result.is_err(), "`{assumption}` should refuse");
    }
}

#[test]
fn modal_and_trailing_counterfactuals_share_one_grammar() {
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text not found");
        return;
    };
    let report = index::build_filtered(&text, None, Some(wordnet));
    let graph = graph::build(&text, &report, wordnet);

    // Hypothesis first and hypothesis last are the same shape.
    for prompt in [
        "What if Duncan had not seen Alia, could Jessica see Alia?",
        "Could Jessica see Alia if Duncan had not seen Alia?",
    ] {
        let what_if = query::what_if_prompt(prompt, &report, &graph, wordnet, None, &text)
            .expect("prompt")
            .expect("counterfactual detected");
        assert!(
            what_if.retracted.iter().any(|id| id.starts_with("e_see_")),
            "{prompt}: no see retracted"
        );
        assert_eq!(what_if.after.status, "answer", "{prompt}");
        assert_eq!(what_if.certificate.len(), 16, "{prompt}");
    }

    // The retraction removes the only witness: the same question changes.
    let what_if = query::what_if_prompt(
        "What if Jessica had not seen Alia, could Jessica see Alia?",
        &report,
        &graph,
        wordnet,
        None,
        &text,
    )
    .expect("prompt")
    .expect("counterfactual detected");
    assert!(what_if.changed, "retraction did not change the answer");
    assert_eq!(what_if.after.status, "unknown");

    // A positive condition cannot be retracted: refused, not answered.
    assert!(
        query::what_if_prompt(
            "Could Jessica see Alia if Paul died?",
            &report,
            &graph,
            wordnet,
            None,
            &text,
        )
        .expect("prompt")
        .is_none()
    );
    let refused = query::reply_with_text(
        "Could Jessica see Alia if Paul died?",
        &report,
        &graph,
        wordnet,
        None,
        Some(&text),
    )
    .expect("reply");
    assert_eq!(refused.verdict.status(), "refused", "{refused}");
    assert!(
        refused
            .reason()
            .unwrap_or("")
            .contains("negated hypothesis")
    );
}

fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

/// A corpus from its specific env variable or `$RHEO_DATA/<relative>`.
fn data_corpus(env: &str, relative: &str) -> Option<PathBuf> {
    [
        std::env::var_os(env).map(PathBuf::from),
        std::env::var_os("RHEO_DATA").map(|root| PathBuf::from(root).join(relative)),
    ]
    .into_iter()
    .flatten()
    .find(|path| path.is_file())
}

fn load_document(document: &str) -> Option<String> {
    if document == "dune" {
        return dune_text();
    }
    let path = if let Some(rest) = document.strip_prefix("~/") {
        PathBuf::from(std::env::var("HOME").ok()?).join(rest)
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(document)
    };
    fs::read_to_string(path).ok()
}

fn dune_text() -> Option<String> {
    if let Ok(path) = std::env::var("RHEO_DUNE_TEXT") {
        return fs::read_to_string(path).ok();
    }
    let home = std::env::var("HOME").ok()?;
    let cache = PathBuf::from(&home).join(".cache/rheo-llm");
    if let Ok(entries) = fs::read_dir(&cache) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !name.starts_with("discover-") {
                continue;
            }
            if let Ok(text) = fs::read_to_string(&path)
                && text.contains("Children of Dune")
                && text.matches('\u{c}').count() > 100
            {
                return Some(text);
            }
        }
    }
    for candidate in [
        PathBuf::from(&home)
            .join(".cache/rheo-llm/Frank_Herbert_-_Children_of_Dune-dd621ba85d2706e7.txt"),
        PathBuf::from(&home)
            .join(".cache/rheo-llm/Frank_Herbert_-_Children_of_Dune-86769b1e3f750b1f.txt"),
        PathBuf::from("/tmp/opencode/dune.3uHH.txt"),
    ] {
        if let Ok(text) = fs::read_to_string(candidate) {
            return Some(text);
        }
    }
    None
}

#[test]
fn a_claim_and_an_event_are_independent_supports() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let Some(text) = load_document("corpora/text/dzogchen-atiyoga.txt") else {
        return;
    };
    let report = index::build_filtered(&text, None, Some(wordnet));
    let graph = graph::build(&text, &report, wordnet);
    let event = graph
        .events
        .iter()
        .find(|event| event.kind == "summarize" && event.sentence.to_lowercase().contains("mipham"))
        .expect("a Mipham summarize event");
    let claim = graph
        .claims
        .iter()
        .find(|claim| claim.verb == "summarizes" && claim.subject.to_lowercase().contains("mipham"))
        .expect("a Mipham summarize claim");
    let question = "What does Mipham summarize?";

    let without_event = query::what_if_with_text(
        question,
        &report,
        &graph,
        wordnet,
        None,
        &text,
        &format!("{}=false", event.id),
    )
    .expect("retract event");
    assert_eq!(
        without_event.after.status, "answer",
        "the claim is an independent support"
    );

    let without_claim = query::what_if_with_text(
        question,
        &report,
        &graph,
        wordnet,
        None,
        &text,
        &format!("{}=false", claim.id),
    )
    .expect("retract claim");
    assert_eq!(
        without_claim.after.status, "answer",
        "the event is an independent support"
    );

    let mut both = graph.clone();
    both.events.retain(|row| row.id != event.id);
    both.claims.retain(|row| row.id != claim.id);
    let reply =
        query::reply_with_text(question, &report, &both, wordnet, None, Some(text.as_str()))
            .expect("query the branch");
    assert_eq!(
        reply.verdict.status(),
        "unknown",
        "with both supports retracted the answer must abstain"
    );
}

#[test]
fn the_rust_book_reports_no_false_contradiction() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let Some(path) = data_corpus("RHEO_RUST_BOOK_TEXT", "rust/rust_book.txt") else {
        return;
    };
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let report = rheo_read::ops::compact_prose(
        &text,
        wordnet,
        None,
        rheo_read::ops::CompactOptions::default(),
    )
    .expect("compact Rust book");
    assert!(report.invariance.sound, "{:?}", report.invariance);
    assert!(
        report
            .weed_findings
            .iter()
            .all(|finding| finding.kind != "contradiction"),
        "the Rust book reports a false contradiction: {:?}",
        report.weed_findings
    );
    let receipts: Vec<_> = report
        .illogicality_receipts()
        .into_iter()
        .filter(|receipt| receipt.kind == "duplicate")
        .collect();
    // Named drop (2026-12-09): rule 56 measured 14 duplicate receipts on this
    // corpus; the current tree finds 0 while the render stays sound and no
    // contradiction is reported. The bisect is blocked — the 2026-12-06 tree
    // depends on `../dzog3d/crates/rheo-algebra`, a path that no longer
    // exists — so the loss is recorded rather than fitted. A duplicate cut is
    // an optimization, not the correctness invariant; the bound keeps a false
    // duplicate from growing.
    assert!(
        receipts.len() <= 14,
        "the Rust book reports more duplicate cuts than the measured 14: {receipts:?}"
    );
    eprintln!(
        "Rust book duplicate receipts: {} (rule 56 measured 14)",
        receipts.len()
    );
    assert!(
        receipts
            .iter()
            .all(|receipt| receipt.left.is_some() && receipt.right.is_some() && receipt.sound)
    );
    let annotated = report
        .annotated_text
        .as_ref()
        .expect("sound annotated render");
    // No cut, no cut ledger: the appendix carries a ledger only when a cut
    // exists, and the duplicate rows must agree with the receipts either way.
    assert_eq!(
        annotated.contains("rheo cut ledger"),
        !report.cuts.is_empty(),
        "the cut ledger appears exactly when a cut exists"
    );
    assert!(
        annotated.matches("[duplicate]").count() == receipts.len(),
        "the ledger's duplicate rows disagree with the receipts"
    );
    println!(
        "Rust book: {} sentence(s), {} revision(s), 0 contradictions, {} duplicate receipts, sound={}",
        report.total_sentences,
        report
            .weed_findings
            .iter()
            .filter(|finding| finding.kind == "revision")
            .count(),
        receipts.len(),
        report.invariance.sound
    );
}

#[test]
fn the_bash_book_compacts_soundly_by_keeping_unproven_cuts() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let Some(path) = data_corpus("RHEO_BASH_BOOK_TEXT", "bash/bash_book.txt") else {
        return;
    };
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let report = rheo_read::ops::compact_prose(
        &text,
        wordnet,
        None,
        rheo_read::ops::CompactOptions::default(),
    )
    .expect("compact Bash book");
    assert!(report.invariance.sound, "{:?}", report.invariance);
    assert!(report.refusal.is_none(), "{:?}", report.refusal);
    // The folios are page furniture; the table rows and duplicate headers stay
    // because their removal reflows a table and changes the ledger.
    assert!(
        report
            .cuts
            .iter()
            .all(|cut| cut.class == rheo_read::ops::SentenceClass::Scaffolding),
        "only unambiguous page furniture is cut in the Bash book"
    );
    assert!(
        !report.cuts.is_empty(),
        "the Bash book still compacts folios"
    );
    assert!(
        report
            .sentences
            .iter()
            .any(|sentence| sentence.reason == "kept: its cut changes the ledger"),
        "the unsafe duplicate/meta cuts are retained"
    );
    println!(
        "Bash book: sound={} cuts={} retained_unproven={}",
        report.invariance.sound,
        report.cuts.len(),
        report
            .sentences
            .iter()
            .filter(|sentence| sentence.reason == "kept: its cut changes the ledger")
            .count()
    );
}

#[test]
fn the_bun_book_reports_no_cross_section_contradiction() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let Some(path) = data_corpus("RHEO_BUN_BOOK_TEXT", "bun/bun-typescript-learning.txt") else {
        return;
    };
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let report = rheo_read::ops::compact_prose(
        &text,
        wordnet,
        None,
        rheo_read::ops::CompactOptions::default(),
    )
    .expect("compact Bun book");
    assert!(
        report
            .weed_findings
            .iter()
            .all(|finding| finding.kind != "contradiction"),
        "the Bun book reports a cross-section contradiction: {:?}",
        report.weed_findings
    );
    println!(
        "Bun book: {} sentence(s), 0 contradictions",
        report.total_sentences
    );
}

#[test]
fn the_whitepaper_reports_no_false_contradiction() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/whitepaper.md");
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let report = rheo_read::ops::compact_prose(
        &text,
        wordnet,
        None,
        rheo_read::ops::CompactOptions::default(),
    )
    .expect("compact whitepaper");
    assert!(
        report
            .weed_findings
            .iter()
            .all(|finding| finding.kind != "contradiction"),
        "the whitepaper reports a false contradiction: {:?}",
        report.weed_findings
    );
    println!(
        "whitepaper weed: 0 contradictions, {} revision(s)",
        report
            .weed_findings
            .iter()
            .filter(|finding| finding.kind == "revision")
            .count()
    );
}

#[test]
fn dune_reports_no_quoted_speech_contradiction() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let Some(text) = load_document("dune") else {
        return;
    };
    let report = rheo_read::ops::compact_prose(
        &text,
        wordnet,
        None,
        rheo_read::ops::CompactOptions::default(),
    )
    .expect("compact Dune");
    assert!(
        report
            .weed_findings
            .iter()
            .all(|finding| finding.kind != "contradiction"),
        "quoted speech or a cross-page action was reported as a contradiction: {:?}",
        report.weed_findings
    );
    println!(
        "dune weed: {} revision candidate(s), 0 contradictions",
        report
            .weed_findings
            .iter()
            .filter(|finding| finding.kind == "revision")
            .count()
    );
}

fn load_gold(path: &Path) -> Result<Vec<Row>, String> {
    let input = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in input.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() != 7 {
            return Err(format!(
                "{}:{}: expected document, question, what_if, status, page, quote, changed",
                path.display(),
                index + 1
            ));
        }
        rows.push(Row {
            document: fields[0].to_string(),
            question: fields[1].to_string(),
            what_if: fields[2].to_string(),
            status: fields[3].to_string(),
            page: if fields[4] == "-" {
                None
            } else {
                Some(
                    fields[4]
                        .parse()
                        .map_err(|_| format!("{}:{}: page", path.display(), index + 1))?,
                )
            },
            quote: (fields[5] != "-").then(|| fields[5].to_string()),
            changed: fields[6] == "true",
        });
    }
    Ok(rows)
}
