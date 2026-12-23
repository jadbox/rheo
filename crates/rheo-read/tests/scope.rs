//! Multi-document scope: one question, one quantifier, one fold.

use rheo_read::graph::{self, GraphReport};
use rheo_read::index::{self, IndexReport, Roster};
use rheo_read::query::multidoc::{
    MAX_SCOPE_BYTES, MAX_SCOPE_MEMBERS, MemberStatus, Quantifier, ScopedDocument, Tier, ask_scope,
    ask_scope_branch, check_scope_bounds, compare_documents, verify_certificate,
};
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

const ROSTER: &str = "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\nalia\tAlia\tAlia\nbaron_harkonnen\tBaron Harkonnen\tBaron Harkonnen|Baron\n";

const KILL: &str = "=== page 1 ===\nStilgar had killed Agarves.\n";
const POSSESS: &str = "=== page 1 ===\nAlia was possessed by Baron Harkonnen.\n";

fn wordnet_dir() -> Option<PathBuf> {
    let mut starts: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("RHEO_LEXICONS") {
        starts.push(PathBuf::from(dir));
    }
    starts.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    for start in starts {
        let mut current = Some(start.as_path());
        while let Some(dir) = current {
            for root in [dir.to_path_buf(), dir.join("training/lexicons")] {
                let candidate = root.join("wordnet-3.1/dict");
                if candidate.is_dir() {
                    return Some(candidate);
                }
            }
            current = dir.parent();
        }
    }
    None
}

fn roster() -> Roster {
    let dir = std::env::temp_dir().join(format!("rheo-scope-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    fs::write(dir.join("characters.tsv"), ROSTER).expect("roster");
    Roster::load(&dir.join("characters.tsv")).expect("roster")
}

fn build<'a>(
    id: &str,
    text: &'a str,
    roster: &Roster,
    wordnet: &WordNet,
) -> (String, &'a str, IndexReport, GraphReport) {
    let index = index::build(text, Some(roster));
    let graph = graph::build(text, &index, wordnet);
    (id.to_string(), text, index, graph)
}

#[test]
fn any_and_all_fold_per_document() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let built = [
        build("kill.txt", KILL, &roster, &wordnet),
        build("possess.txt", POSSESS, &roster, &wordnet),
        build("other.txt", POSSESS, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();

    let any = ask_scope(
        "who killed Agarves?",
        &docs,
        Quantifier::Any,
        "two books",
        &wordnet,
    );
    assert_eq!(any.status(), "answer", "{any}");
    let text = any.to_string();
    assert!(text.starts_with("yes:"), "{text}");
    assert!(text.contains("kill.txt p1"), "{text}");
    assert!(!text.contains("possess.txt p1"), "{text}");

    let all = ask_scope(
        "who killed Agarves?",
        &docs,
        Quantifier::All,
        "two books",
        &wordnet,
    );
    let text = all.to_string();
    assert!(text.starts_with("no: 2 counterexample"), "{text}");
    assert!(text.contains("possess.txt p1–p1"), "{text}");
    assert!(text.contains("Coverage"), "{text}");
}

#[test]
fn scope_ranks_headword_definition_ahead_of_alphabetical_fiction_mention() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let fiction = "=== page 1 ===\n\"Right here.\" He touched a place over his left kidney.\n";
    let dict = "=== page 1 ===\nkid'ney [A. S. cwith, neere, kidney.] One of the two organs (L. ren, G. nephros) which excrete the urine.\n";
    let built = [
        build("a_fiction.txt", fiction, &roster, &wordnet),
        build("z_dictionary.txt", dict, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "What does a kidney do?",
        &docs,
        Quantifier::Any,
        "two books",
        &wordnet,
    );
    let first = reply.witnesses().first().expect("first witness");
    assert_eq!(first.document, "z_dictionary.txt", "{reply}");
}

#[test]
fn cross_document_contradiction_cites_both_sources() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let brown = "=== page 1 ===\nThe liver is brown.\n";
    let not_brown = "=== page 1 ===\nThe liver is not brown.\n";
    let built = [
        build("brown.md", brown, &roster, &wordnet),
        build("not_brown.md", not_brown, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "Do these documents contradict each other?",
        &docs,
        Quantifier::Any,
        "two notes",
        &wordnet,
    );
    assert_eq!(reply.status(), "answer", "{reply}");
    assert_eq!(reply.answer_kind, Some("contradiction"));
    let text = reply.to_string();
    assert!(
        text.starts_with("yes: cross-document contradiction"),
        "{text}"
    );
    assert!(text.contains("brown.md p1"), "{text}");
    assert!(text.contains("not_brown.md p1"), "{text}");
    assert!(text.contains("The liver is brown."), "{text}");
    assert!(text.contains("The liver is not brown."), "{text}");
    let witnesses = reply.witnesses();
    assert_eq!(witnesses.len(), 2, "{witnesses:?}");
    assert!(
        witnesses
            .iter()
            .all(|witness| witness.tier == Tier::Observed)
    );
}

#[test]
fn cross_document_contradiction_uses_declared_aliases() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let liver = "=== page 1 ===\nThe liver is brown.\n";
    let hepatic = "=== page 1 ===\nThe hepatic is not brown.\n";
    let built = [
        build("liver.md", liver, &roster, &wordnet),
        build("hepatic.md", hepatic, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "Do the documents contradict?",
        &docs,
        Quantifier::Any,
        "two notes",
        &wordnet,
    );
    assert_eq!(reply.status(), "answer", "{reply}");
    let text = reply.to_string();
    assert!(text.contains("yes: cross-document contradiction"), "{text}");
    assert!(text.contains("liver.md p1"), "{text}");
    assert!(text.contains("hepatic.md p1"), "{text}");
}

#[test]
fn cross_document_state_change_is_not_a_contradiction() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let early = "=== page 1 ===\nThe liver is healthy in 2020.\n";
    let late = "=== page 1 ===\nThe liver is damaged in 2024.\n";
    let built = [
        build("early.md", early, &roster, &wordnet),
        build("late.md", late, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "Do the documents contradict?",
        &docs,
        Quantifier::Any,
        "two notes",
        &wordnet,
    );
    assert_eq!(reply.status(), "answer", "{reply}");
    let text = reply.to_string();
    assert!(
        text.contains("no: no cross-document contradiction"),
        "{text}"
    );
    assert!(reply.witnesses().is_empty(), "{text}");
}

#[test]
fn cross_document_contradiction_refuses_incomplete_support() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let brown = "=== page 1 ===\nThe liver is brown.\n";
    let built = [build("brown.md", brown, &roster, &wordnet)];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: false,
        })
        .collect();
    let reply = ask_scope(
        "Do the documents contradict?",
        &docs,
        Quantifier::Any,
        "two notes",
        &wordnet,
    );
    assert_eq!(reply.status(), "unknown", "{reply}");
    assert!(reply.to_string().contains("not indexed"), "{reply}");
}

#[test]
fn cross_document_contradiction_needs_a_shared_proposition() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let brown = "=== page 1 ===\nThe liver is brown.\n";
    let kidney = "=== page 1 ===\nThe kidney filters urine.\n";
    let built = [
        build("brown.md", brown, &roster, &wordnet),
        build("kidney.md", kidney, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "Do the documents contradict?",
        &docs,
        Quantifier::Any,
        "two notes",
        &wordnet,
    );
    assert_eq!(reply.status(), "answer", "{reply}");
    assert!(
        reply
            .to_string()
            .contains("no: no cross-document contradiction"),
        "{reply}"
    );
}

#[test]
fn a_non_yes_no_scope_answer_puts_the_subject_first() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let built = [build("kill.txt", KILL, &roster, &wordnet)];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "Tell me about Stilgar",
        &docs,
        Quantifier::Any,
        "one book",
        &wordnet,
    );
    let text = reply.to_string();
    assert!(!text.starts_with("yes:"), "{text}");
    assert!(text.to_ascii_lowercase().starts_with("stilgar —"), "{text}");
    assert!(
        text.contains("mention") || text.contains("passage"),
        "{text}"
    );
}

#[test]
fn empty_and_unindexed_scopes_are_unknown() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();

    let empty = ask_scope(
        "who killed Agarves?",
        &[],
        Quantifier::Any,
        "none",
        &wordnet,
    );
    assert_eq!(empty.status(), "unknown");
    assert!(empty.to_string().contains("empty"), "{empty}");

    let built = [build("kill.txt", KILL, &roster, &wordnet)];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: false,
        })
        .collect();
    let unindexed = ask_scope(
        "who killed Agarves?",
        &docs,
        Quantifier::All,
        "one book",
        &wordnet,
    );
    assert_eq!(unindexed.status(), "unknown", "{unindexed}");
    assert!(unindexed.to_string().contains("not indexed"), "{unindexed}");
}

#[test]
fn a_clean_negative_over_every_member_is_not_unknown() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let built = [
        build("a.txt", POSSESS, &roster, &wordnet),
        build("b.txt", POSSESS, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let any = ask_scope(
        "who killed Agarves?",
        &docs,
        Quantifier::Any,
        "two books",
        &wordnet,
    );
    assert_eq!(any.status(), "unknown", "{any}");
    let text = any.to_string();
    assert!(text.starts_with("unknown:"), "{text}");
    assert!(text.contains("coverage 2/2"), "{text}");

    let polar = ask_scope(
        "did anyone kill Agarves?",
        &docs,
        Quantifier::Any,
        "two books",
        &wordnet,
    );
    assert_eq!(polar.status(), "answer", "{polar}");
    let text = polar.to_string();
    assert!(text.starts_with("no:"), "{text}");
    assert!(text.contains("coverage 2/2"), "{text}");
}

#[test]
fn a_branch_folds_hypothetically_and_names_the_assumption() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let built = [
        build("kill.txt", KILL, &roster, &wordnet),
        build("possess.txt", POSSESS, &roster, &wordnet),
    ];
    let event = built[0]
        .3
        .events
        .iter()
        .find(|event| event.status == "admitted")
        .expect("an admitted event")
        .id
        .clone();
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let query = format!("event_role({event}, patient, agarves)");
    let unrelated = format!("event({event})");

    let any = ask_scope_branch(&query, &docs, Quantifier::Any, &unrelated, "two books");
    let text = any.to_string();
    assert!(text.contains("hypothetical:"), "{text}");
    assert!(text.starts_with("hypothetical: "), "{text}");
    assert!(text.contains("kill.txt p1"), "{text}");
    assert!(text.contains("[Hypothetical]"), "{text}");
    assert_eq!(any.assumption.as_deref(), Some(unrelated.as_str()));

    let retracted = ask_scope_branch(&query, &docs, Quantifier::Any, &query, "two books");
    let text = retracted.to_string();
    assert!(text.contains("no: no witness"), "{text}");
    assert!(text.contains("hypothetical:"), "{text}");
}

fn rehash(certificate: &mut serde_json::Value) {
    let mut clone = certificate.clone();
    clone.as_object_mut().expect("object").remove("state_hash");
    let hash = format!(
        "{:016x}",
        rheo_reason::fnv1a64(serde_json::to_string(&clone).expect("json").as_bytes())
    );
    certificate["state_hash"] = serde_json::json!(hash);
}

#[test]
fn a_scope_certificate_checks_structure_and_sources() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let built = [
        build("kill.txt", KILL, &roster, &wordnet),
        build("possess.txt", POSSESS, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "who killed Agarves?",
        &docs,
        Quantifier::Any,
        "two books",
        &wordnet,
    );
    let sources = vec![
        ("kill.txt".to_string(), KILL.to_string()),
        ("possess.txt".to_string(), POSSESS.to_string()),
    ];
    let mut certificate = reply.certificate("two books");
    verify_certificate(&certificate, None).expect("structural check");
    verify_certificate(&certificate, Some(&sources)).expect("source check");

    // A tampered witness with the old hash fails.
    certificate["witnesses"][0]["sentence"] = serde_json::json!("not in the source");
    assert!(
        verify_certificate(&certificate, None)
            .expect_err("tampered witness")
            .contains("state hash")
    );
    // A tampered witness with a recomputed hash fails against the source.
    rehash(&mut certificate);
    assert!(
        verify_certificate(&certificate, Some(&sources))
            .expect_err("tampered source check")
            .contains("not in the source")
    );

    // A missing member fails the coverage count.
    let mut missing = reply.certificate("two books");
    missing["members"].as_array_mut().expect("members").pop();
    rehash(&mut missing);
    assert!(
        verify_certificate(&missing, None)
            .expect_err("missing member")
            .contains("coverage total")
    );

    // A `no` with an unindexed member fails.
    let mut unindexed = reply.certificate("two books");
    unindexed["members"][1]["status"] = serde_json::json!("unindexed");
    unindexed["coverage"]["indexed"] = serde_json::json!(1);
    unindexed["verdict"] = serde_json::json!({"kind": "exists", "witnesses": 0});
    rehash(&mut unindexed);
    assert!(
        verify_certificate(&unindexed, None)
            .expect_err("unindexed no")
            .contains("unindexed")
    );
}

#[test]
fn scope_bounds_refuse_rather_than_truncate() {
    assert!(check_scope_bounds(0, 0).is_ok());
    assert!(check_scope_bounds(MAX_SCOPE_MEMBERS, 0).is_ok());
    assert!(check_scope_bounds(MAX_SCOPE_MEMBERS + 1, 0).is_err());
    assert!(check_scope_bounds(0, MAX_SCOPE_BYTES).is_ok());
    assert!(check_scope_bounds(0, MAX_SCOPE_BYTES + 1).is_err());
}

#[test]
fn a_comparison_cites_each_document_and_refuses_an_unindexed_member() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let left = "=== page 1 ===\nThe pump is off.\nThe tank is full.\n";
    let right = "=== page 1 ===\nThe pump is off.\nThe valve is open.\n";
    let built = [
        build("a.md", left, &roster, &wordnet),
        build("b.md", right, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = compare_documents("How do the documents differ?", &docs, "explicit list");
    assert_eq!(reply.status(), "answer", "{reply}");
    let text = reply.to_string();
    assert!(text.contains("shared: 1"), "{text}");
    assert!(
        text.contains("a.md p1"),
        "the left span is not cited: {text}"
    );
    assert!(
        text.contains("b.md p1"),
        "the right span is not cited: {text}"
    );
    assert!(text.contains("verdict: differs"), "{text}");

    let unindexed: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: id == "a.md",
        })
        .collect();
    let refused = compare_documents("How do the documents differ?", &unindexed, "explicit list");
    assert_eq!(refused.status(), "unknown", "{refused}");
    assert!(
        refused.to_string().contains("`b.md` is not indexed"),
        "{refused}"
    );
}

#[test]
fn a_term_difference_is_not_a_document_comparison() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let liver = "=== page 1 ===\nThe liver is a large gland in the abdomen. Unlike the kidney, the liver stores glycogen.\n";
    let kidney = "=== page 1 ===\nThe kidney is a bean shaped organ that filters blood.\n";
    let built = [
        build("organs.txt", liver, &roster, &wordnet),
        build("other.txt", kidney, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    // The bare phrasing: `difference` must not route a term question into a
    // comparison of the scope's documents (which rendered every member id
    // as one wall of paths).
    let reply = ask_scope(
        "difference between the liver and the kidney",
        &docs,
        Quantifier::Any,
        "books",
        &wordnet,
    );
    let text = reply.to_string();
    assert!(
        !text.starts_with("comparison:"),
        "term question hijacked as document comparison: {text}"
    );
    assert!(text.contains("stores glycogen"), "{text}");
    // The kidney-only document contributes no joint contrast sentence, so
    // its per-side passage is not aggregated as evidence.
    assert!(!text.contains("filters blood"), "{text}");

    // No joint contrast sentence anywhere in the scope: each side's own
    // definition, first attested per side, is the answer — not a refusal
    // and not every book's per-side passages.
    let liver_only = "=== page 1 ===\nThe liver is a large gland in the abdomen.\n";
    let kidney_only = "=== page 1 ===\nThe kidney is a bean shaped organ that filters blood.\n";
    let sided_built = [
        build("liver.txt", liver_only, &roster, &wordnet),
        build("kidney.txt", kidney_only, &roster, &wordnet),
    ];
    let sided_docs: Vec<ScopedDocument<'_>> = sided_built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let sided = ask_scope(
        "difference between the liver and the kidney",
        &sided_docs,
        Quantifier::Any,
        "books",
        &wordnet,
    );
    let text = sided.to_string();
    assert!(text.contains("passages: the liver / the kidney"), "{text}");
    assert!(text.contains("large gland"), "{text}");
    assert!(text.contains("filters blood"), "{text}");
    assert!(text.contains("no attested sentence compares"), "{text}");
    assert!(!text.starts_with("comparison:"), "{text}");

    // A genuine document comparison over a wide scope names two documents
    // and counts the rest; it never joins every id into one line.
    let wide_texts: Vec<&'static str> = (0..5)
        .map(|n| -> &'static str {
            Box::leak(
                format!("=== page 1 ===\nDocument {n} states the pump is off.\n").into_boxed_str(),
            )
        })
        .collect();
    let wide_built: Vec<_> = wide_texts
        .iter()
        .enumerate()
        .map(|(n, text)| build(&format!("doc{n}.txt"), text, &roster, &wordnet))
        .collect();
    let wide: Vec<ScopedDocument<'_>> = wide_built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let compared = compare_documents("How do the documents differ?", &wide, "wide scope");
    let text = compared.to_string();
    assert!(text.contains("and 3 more documents"), "{text}");
    assert!(!text.contains("doc0.txt vs doc1.txt vs doc2.txt"), "{text}");
}

#[test]
fn a_title_matching_source_outranks_a_homonym_definition() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let medical = "=== page 1 ===\nRust is a reddish coating that forms on iron.\n";
    let programming =
        "=== page 1 ===\nRust is a systems programming language with memory safety.\n";
    let built = [
        build("medical.md", medical, &roster, &wordnet),
        build("rust_programming.md", programming, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "what is Rust?",
        &docs,
        Quantifier::Any,
        "two books",
        &wordnet,
    );
    assert_eq!(reply.status(), "answer", "{reply}");
    let first = reply.witnesses().first().expect("witness");
    assert!(
        first.document.ends_with("rust_programming.md"),
        "the Rust title must outrank the medical homonym: {:?}",
        reply.witnesses()
    );
    assert!(first.sentence.contains("programming language"), "{first:?}");
}

#[test]
fn a_definition_context_scopes_title_matches_and_keeps_other_members_as_coverage() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let rust =
        "=== page 1 ===\nRust's closures are anonymous functions you can save in a variable.\n";
    let law = "=== page 1 ===\nClosure is the act of ending a meeting or debate.\n";
    let built = [
        build("rust_book.md", rust, &roster, &wordnet),
        build("business_law.md", law, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "what is a closure in Rust?",
        &docs,
        Quantifier::Any,
        "two books",
        &wordnet,
    );
    assert_eq!(reply.status(), "answer", "{reply}");
    assert_eq!(reply.answer_kind, Some("definition"), "{reply}");
    let witnesses = reply.witnesses();
    assert!(
        witnesses
            .iter()
            .all(|w| w.document.ends_with("rust_book.md")),
        "the law homonym must not answer a Rust question: {witnesses:?}"
    );
    let rendered = reply.to_string();
    assert!(
        rendered.contains("anonymous functions"),
        "the possessive definition must be cited: {rendered}"
    );
    assert!(
        reply.members.iter().any(|member| {
            member.id.ends_with("business_law.md")
                && member.status == MemberStatus::NoWitness
                && member
                    .reason
                    .as_deref()
                    .is_some_and(|reason| reason.contains("outside the requested context `rust`"))
        }),
        "the other member stays in coverage with a named reason: {:?}",
        reply.members
    );
    assert_eq!(reply.coverage(), (2, 2), "{reply}");
}

#[test]
fn a_partial_title_overlap_does_not_rename_the_subject() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let roster = roster();
    let systems = "=== page 1 ===\nAn operating system is a philosophical system.\n";
    let os = "=== page 1 ===\nAn operating system is software that manages hardware.\n";
    let built = [
        build("philosophical_systems.md", systems, &roster, &wordnet),
        build("operating_system.md", os, &roster, &wordnet),
    ];
    let docs: Vec<ScopedDocument<'_>> = built
        .iter()
        .map(|(id, text, index, graph)| ScopedDocument {
            id: id.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "what is an operating system?",
        &docs,
        Quantifier::Any,
        "two books",
        &wordnet,
    );
    assert_eq!(reply.status(), "answer", "{reply}");
    let first = reply.witnesses().first().expect("witness");
    assert!(
        first.document.ends_with("operating_system.md"),
        "a partial title overlap must not outrank the full term: {:?}",
        reply.witnesses()
    );
}
