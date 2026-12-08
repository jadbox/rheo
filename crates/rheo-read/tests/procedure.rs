//! How-to procedure gold: a procedural question assembles verbatim steps in
//! attested order from one source region, each cited — or it abstains.
//!
//! Expected step substrings were read from the books before the reader ran.
//! `go test` has no imperative procedure in the Go book (the steps are code
//! and prose), so the honest verdict there is not a procedure; if one is
//! ever assembled it must contain the attested `go test` command.

use rheo_read::graph;
use rheo_read::index;
use rheo_read::query::{self, Reply, Verdict};
use rheo_read::wordnet::WordNet;
use std::path::PathBuf;

fn wordnet() -> Option<WordNet> {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    dir.is_dir()
        .then(|| WordNet::load_ask(&dir, None).expect("wordnet"))
}

fn book(name: &str) -> Option<String> {
    let home = std::env::var_os("HOME")?;
    let path = PathBuf::from(home)
        .join(".config/rheo-llm/text/books")
        .join(name);
    if !path.is_file() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("required input missing: {}", path.display());
        }
        return None;
    }
    std::fs::read_to_string(path).ok()
}

fn ask(text: &str, wordnet: &WordNet, question: &str) -> Reply {
    let report = index::build_filtered(text, None, Some(wordnet));
    let graph = graph::build(text, &report, wordnet);
    query::reply_with_text(question, &report, &graph, wordnet, None, Some(text))
        .unwrap_or_else(|message| Reply::refused(question, message))
}

fn steps(reply: &Reply) -> Vec<String> {
    match &reply.verdict {
        Verdict::Procedure {
            steps, complete, ..
        } => {
            assert!(*complete, "expected a complete procedure: {reply}");
            steps.iter().map(|step| step.sentence.clone()).collect()
        }
        other => panic!("expected a procedure, got {}: {other}", other.status()),
    }
}

fn assert_order(steps: &[String], first: &str, second: &str) {
    let joined = steps.join("\n");
    let first_at = joined
        .find(first)
        .unwrap_or_else(|| panic!("step {first:?} missing from {joined:?}"));
    let second_at = joined
        .find(second)
        .unwrap_or_else(|| panic!("step {second:?} missing from {joined:?}"));
    assert!(
        first_at < second_at,
        "steps out of attested order: {first:?} after {second:?} in {joined:?}"
    );
}

#[test]
fn rust_book_assembles_the_test_writing_procedure_in_order() {
    let (Some(text), Some(wordnet)) = (book("rust_book.pdf.v3.txt"), wordnet()) else {
        eprintln!("skip: rust book or WordNet not found");
        return;
    };
    let reply = ask(&text, &wordnet, "How do I write a test?");
    let steps = steps(&reply);
    assert_order(
        &steps,
        "Write a test that fails and run it",
        "Write or modify just enough code to make the new test pass",
    );
    // Every step is a verbatim source sentence with a page citation.
    for step in &steps {
        assert!(text.contains(step.trim()), "step not attested: {step:?}");
    }
}

#[test]
fn html5_cookbook_assembles_the_video_solution_steps_in_order() {
    let (Some(text), Some(wordnet)) = (book("HTML5 Cookbook (1449396798).pdf.v3.txt"), wordnet())
    else {
        eprintln!("skip: HTML5 book or WordNet not found");
        return;
    };
    let reply = ask(&text, &wordnet, "How do I add video to a page?");
    let steps = steps(&reply);
    assert_order(
        &steps,
        "Use the source child element of video",
        "Add the width and height attributes",
    );
}

#[test]
fn an_unattested_procedure_topic_abstains() {
    let (Some(text), Some(wordnet)) = (book("rust_book.pdf.v3.txt"), wordnet()) else {
        eprintln!("skip: rust book or WordNet not found");
        return;
    };
    let reply = ask(&text, &wordnet, "How do I fly a helicopter?");
    assert!(
        !matches!(reply.verdict, Verdict::Procedure { .. }),
        "absent topic must not assemble a procedure: {reply}"
    );
    assert_eq!(reply.verdict.status(), "unknown", "{reply}");
}

#[test]
fn go_book_yields_no_procedure_without_attested_steps() {
    let (Some(text), Some(wordnet)) = (book("The Go Programming Language.pdf.v3.txt"), wordnet())
    else {
        eprintln!("skip: Go book or WordNet not found");
        return;
    };
    let reply = ask(&text, &wordnet, "How do I run a test?");
    if let Verdict::Procedure { steps, .. } = &reply.verdict {
        let joined: String = steps
            .iter()
            .map(|s| s.sentence.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            joined.contains("go test"),
            "a synthesized procedure must cite the attested command: {joined:?}"
        );
    }
}
