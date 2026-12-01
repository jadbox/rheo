//! A judgment gold: the reader judges attested claims, or abstains.
//!
//! The questions and expected verdicts are authored from the text, not from the
//! reader: a positive/negative pair is `no`; a consistent pair is `yes`; a
//! document with no formalizable claim is `unknown`. A verdict that prints
//! rows when it is not `no` is a false answer.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query;
use rheo_read::wordnet::WordNet;
use std::path::{Path, PathBuf};

const CONTRADICTION: &str = "=== page 1 ===\nThe door is open.\nThe door is not open.\n";
const CONSISTENT: &str = "=== page 1 ===\nThe door is open.\nThe sky is blue.\n";
const NO_CLAIMS: &str = "=== page 1 ===\nContents\n1. Introduction\n2. Methods\n";
// Three claims, one complementary pair: the judgment must weigh every claim.
const MULTI_CLAIM: &str =
    "=== page 1 ===\nThe water is pure.\nThe water is impure.\nThe path is clear.\n";
const DEFINITIONS: &str =
    "=== page 1 ===\nA widget is a small device.\nA widget is made of brass.\n";
const MENTION_ONLY: &str = "=== page 1 ===\nThe gadget fell.\n";
// A markdown heading is scaffolding, not the start of a sentence.
const HEADED: &str = "# Field notes\n\nA valve is a device that stops a flow.\nA pump is a machine that moves water.\n";

fn wordnet_dir() -> Option<PathBuf> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    if path.is_dir() {
        return Some(path);
    }
    // A gate run is strict: a missing lexicon is a failure, not a skip.
    assert!(
        std::env::var_os("RHEO_REQUIRE_INPUTS").is_none(),
        "WordNet is required for the judgment gold: {}",
        path.display()
    );
    None
}

/// The declared state lexicon: whether two adjectives are complementary is a
/// lexical fact, not an inference from WordNet's conflated antonym pointer.
fn states_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../rheo-reason/tests/gold/consistency-states.tsv")
}

fn wordnet_with_states(dir: &Path) -> WordNet {
    let states = rheo_read::states::States::load(&states_path()).expect("states");
    WordNet::load_ask(dir, None)
        .expect("wordnet")
        .with_states(states)
}

fn answer(text: &str, question: &str, wordnet: &WordNet) -> String {
    let index = index::build(text, None);
    let graph = graph::build(text, &index, wordnet);
    query::reply_with_text(question, &index, &graph, wordnet, None, Some(text))
        .map(|reply| reply.to_string())
        .unwrap_or_else(|reason| format!("refused: {reason}"))
}

/// The verdict line, independent of the echoed question and the citations.
fn verdict(text: &str) -> Option<&str> {
    text.lines().map(str::trim_start).find_map(|line| {
        ["yes", "no", "unknown", "none"]
            .into_iter()
            .find(|word| line.starts_with(&format!("{word}:")))
    })
}

#[test]
fn a_judgment_is_not_a_lookup() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_ask(&dir, None).expect("wordnet");

    let contradictory = answer(CONTRADICTION, "is this document logical?", &wordnet);
    assert_eq!(
        verdict(&contradictory),
        Some("no"),
        "a positive/negative pair is `no`:\n{contradictory}"
    );
    assert!(
        contradictory.contains("not open"),
        "the contradiction cites the claim:\n{contradictory}"
    );

    let consistent = answer(CONSISTENT, "is this document logical?", &wordnet);
    assert_eq!(
        verdict(&consistent),
        Some("yes"),
        "distinct states are not a contradiction:\n{consistent}"
    );

    let silent = answer(NO_CLAIMS, "is this document logical?", &wordnet);
    assert_eq!(
        verdict(&silent),
        Some("unknown"),
        "no formalizable claim is `unknown`, not `logical`:\n{silent}"
    );
}

/// A yes/no polarity question is the same judgment as `is this logical?`,
/// answered with a verdict instead of a list.
#[test]
fn a_polarity_judgment_is_yes_or_no() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = wordnet_with_states(&dir);

    let contradictory = answer(
        CONTRADICTION,
        "does this document contradict itself?",
        &wordnet,
    );
    assert_eq!(
        verdict(&contradictory),
        Some("yes"),
        "a contradiction answers the polarity question yes:\n{contradictory}"
    );
    assert!(
        contradictory.contains("not open"),
        "the yes cites the claim:\n{contradictory}"
    );

    let consistent = answer(
        CONSISTENT,
        "does this document contradict itself?",
        &wordnet,
    );
    assert_eq!(
        verdict(&consistent),
        Some("no"),
        "no contradiction answers no:\n{consistent}"
    );
    assert!(
        consistent
            .lines()
            .all(|line| !line.trim_start().starts_with("- p")),
        "a no answer cites nothing:\n{consistent}"
    );

    let silent = answer(NO_CLAIMS, "does this document contradict itself?", &wordnet);
    assert_eq!(
        verdict(&silent),
        Some("unknown"),
        "no claims is unknown, not a `no`:\n{silent}"
    );
}

/// Every claim is weighed: one complementary pair among three claims is a
/// contradiction, while a state change (`open` then `closed`) is not.
#[test]
fn a_multi_claim_judgment_weighs_every_claim() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = wordnet_with_states(&dir);

    let logical = answer(MULTI_CLAIM, "is this document logical?", &wordnet);
    assert_eq!(
        verdict(&logical),
        Some("no"),
        "one complementary pair among three claims is `no`:\n{logical}"
    );
    assert!(
        logical.contains("pure") && logical.contains("impure"),
        "the pair is cited:\n{logical}"
    );

    let polarity = answer(
        MULTI_CLAIM,
        "does this document contradict itself?",
        &wordnet,
    );
    assert_eq!(
        verdict(&polarity),
        Some("yes"),
        "the polarity question agrees with the judgment:\n{polarity}"
    );

    let change = "=== page 1 ===\nThe gate is open.\nThe gate is closed.\n";
    let changed = answer(change, "is this document logical?", &wordnet);
    assert_eq!(
        verdict(&changed),
        Some("yes"),
        "a contrary state change is not a contradiction:\n{changed}"
    );
}

/// One definition, asked in four registers; the same claim is cited each time.
#[test]
fn a_definition_register_lookup_cites_the_same_claim() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = wordnet_with_states(&dir);
    let mut passed = 0usize;
    let questions = [
        "what is a widget?",
        "define widget",
        "what does widget mean?",
        "widget means",
    ];
    for question in questions {
        let text = answer(DEFINITIONS, question, &wordnet);
        assert!(
            text.contains("definition: widget = small device"),
            "the register `{question}` cites the definition:\n{text}"
        );
        assert!(
            text.contains("A widget is a small device."),
            "the register `{question}` cites the sentence:\n{text}"
        );
        passed += 1;
    }
    // A mention is not a definition: the lookup abstains and prints no
    // definition row.
    for question in ["what is a gadget?", "define gadget"] {
        let text = answer(MENTION_ONLY, question, &wordnet);
        assert_eq!(
            verdict(&text),
            Some("unknown"),
            "a mention is unknown, not a definition:\n{text}"
        );
        assert!(
            !text.contains("definition:"),
            "an unknown prints no definition row:\n{text}"
        );
        passed += 1;
    }
    println!("definition registers: {passed}/6 exact");
}

/// A question about the document itself abstains: the ledger indexes content,
/// not authorship.
#[test]
fn a_question_about_the_document_abstains() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = wordnet_with_states(&dir);
    let text = answer(CONSISTENT, "who wrote this document?", &wordnet);
    assert_eq!(
        verdict(&text),
        Some("unknown"),
        "authorship is not in the ledger:\n{text}"
    );
    assert!(
        text.lines()
            .all(|line| !line.trim_start().starts_with("- p")),
        "an abstention cites nothing:\n{text}"
    );
}

/// A markdown heading is its own unit: it must not glue the page into one
/// definition claim whose object is every sentence on it.
#[test]
fn a_markdown_heading_is_not_a_sentence() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = wordnet_with_states(&dir);
    let text = answer(HEADED, "define valve", &wordnet);
    assert_eq!(
        text.matches("definition:").count(),
        1,
        "one definition row, not the whole page:\n{text}"
    );
    assert!(
        text.contains("definition: valve = device that stops a flow"),
        "the row is the valve sentence:\n{text}"
    );
    assert!(
        !text.contains("machine that moves water"),
        "the pump sentence is not part of the valve claim:\n{text}"
    );
}

/// The gold as one table: each row is a verdict the text entails, authored from
/// the text. A false answer is a verdict that disagrees, or a `yes`/`unknown`
/// that cites rows it does not have.
#[test]
fn the_judgment_gold_has_no_false_answers() {
    let Some(dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = wordnet_with_states(&dir);
    let change = "=== page 1 ===\nThe gate is open.\nThe gate is closed.\n";
    // An identity predication (`X is brass`) is the same positive/negative
    // pair the state law reads; a different predicate is not.
    let identity = "=== page 1 ===\nThe widget is brass.\nThe widget is not brass.\n";
    let distinct = "=== page 1 ===\nThe widget is brass.\nThe widget is steel.\n";
    let rows: [(&str, &str, &str, &str, bool); 11] = [
        (
            "logical: contradiction",
            CONTRADICTION,
            "is this document logical?",
            "no",
            true,
        ),
        (
            "logical: consistent",
            CONSISTENT,
            "is this document logical?",
            "yes",
            false,
        ),
        (
            "logical: no claims",
            NO_CLAIMS,
            "is this document logical?",
            "unknown",
            false,
        ),
        (
            "polarity: contradiction",
            CONTRADICTION,
            "does this document contradict itself?",
            "yes",
            true,
        ),
        (
            "polarity: consistent",
            CONSISTENT,
            "does this document contradict itself?",
            "no",
            false,
        ),
        (
            "polarity: no claims",
            NO_CLAIMS,
            "does this document contradict itself?",
            "unknown",
            false,
        ),
        (
            "logical: state change",
            change,
            "is this document logical?",
            "yes",
            false,
        ),
        (
            "logical: one pair among three",
            MULTI_CLAIM,
            "is this document logical?",
            "no",
            true,
        ),
        (
            "document: authorship",
            CONSISTENT,
            "who wrote this document?",
            "unknown",
            false,
        ),
        (
            "logical: identity pair",
            identity,
            "is this document logical?",
            "no",
            true,
        ),
        (
            "logical: distinct predicates",
            distinct,
            "is this document logical?",
            "yes",
            false,
        ),
    ];
    let mut false_answers = 0usize;
    for (row, text, question, expected, cites) in rows {
        let reply = answer(text, question, &wordnet);
        let actual = verdict(&reply);
        let cited = reply
            .lines()
            .filter(|line| line.trim_start().starts_with("- p"))
            .count();
        // A contradiction cites *both* sides in one row; every other verdict
        // cites none.
        let cites_rows = if cites {
            reply.contains(" contradicts ")
        } else {
            cited == 0
        };
        if actual != Some(expected) || !cites_rows {
            false_answers += 1;
            eprintln!(
                "false answer [{row}]: expected {expected} (cites={cites}), got {actual:?} (cites={cites_rows})\n{reply}"
            );
        }
    }
    println!(
        "judgment gold: {}/{} verdicts exact · false_answers {false_answers}",
        rows.len() - false_answers,
        rows.len()
    );
    assert_eq!(false_answers, 0, "a verdict disagreed with the text");
}
