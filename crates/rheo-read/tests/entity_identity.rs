//! L4.6 entity-precision gold: cross-document identity candidates over four
//! real books, labelled same/different referent with first-mention pages
//! (`crates/rheo-reason/tests/gold/entity-identity.tsv`).
//!
//! The measured precision of the exact-name generator is 37/65 — below the
//! joining bar — so candidates ship as a labelled projection only. This test
//! pins the pair set exactly: any generator change must re-measure against
//! the gold before it may claim joining. Skips when the book texts are
//! absent (strict under `RHEO_REQUIRE_INPUTS=1`).

use rheo_read::graph;
use rheo_read::index::{self, IndexReport};
use rheo_read::query::multidoc::{
    Quantifier, ScopeVerdict, ScopedDocument, ask_scope, cross_document_candidates,
};
use rheo_read::wordnet::WordNet;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const DOC_FILES: [(&str, &str); 4] = [
    ("bohm", "The_Undivided_universe.pdf.v3.txt"),
    ("hiley", "procress clifford algebra-hiley-paper.pdf.v3.txt"),
    ("golang", "The Go Programming Language.pdf.v3.txt"),
    ("html5", "HTML5 Cookbook (1449396798).pdf.v3.txt"),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn book_text(file: &str) -> Option<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::var_os("RHEO_BOOKS_DIR") {
        dirs.push(PathBuf::from(dir));
    }
    dirs.push(root().join("corpora/text"));
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".config/rheo-llm/text/books"));
    }
    dirs.iter()
        .map(|dir| dir.join(file))
        .find(|path| path.is_file())
}

fn require_or_skip(what: &str) -> bool {
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but {what} is missing");
    }
    eprintln!("skip: {what} not found");
    false
}

#[test]
fn cross_document_candidates_match_the_labelled_gold() {
    let mut texts: Vec<(String, String, IndexReport)> = Vec::new();
    let wordnet_dir = root().join("training/lexicons/wordnet-3.1/dict");
    if !wordnet_dir.is_dir() && !require_or_skip("WordNet") {
        return;
    }
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    for (key, file) in DOC_FILES {
        let Some(path) = book_text(file) else {
            if !require_or_skip(file) {
                return;
            }
            unreachable!()
        };
        let text = fs::read_to_string(&path).expect("book text");
        let index = index::build_filtered(&text, None, Some(&wordnet));
        texts.push((key.to_string(), text, index));
    }

    // The gold: every generated pair over these four books, labelled.
    let gold_path = root().join("crates/rheo-reason/tests/gold/entity-identity.tsv");
    let gold_text = fs::read_to_string(&gold_path).expect("entity gold");
    let mut gold: BTreeSet<(String, String, String)> = BTreeSet::new();
    let mut gold_same: BTreeSet<(String, String, String)> = BTreeSet::new();
    let mut same_count = 0usize;
    for line in gold_text.lines().skip(1) {
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 6, "gold row: {line}");
        if fields[3] == "1" {
            same_count += 1;
            gold_same.insert((
                fields[0].to_string(),
                fields[1].to_string(),
                fields[2].to_string(),
            ));
        }
        gold.insert((
            fields[0].to_string(),
            fields[1].to_string(),
            fields[2].to_string(),
        ));
    }

    let docs: Vec<(String, &IndexReport)> = texts
        .iter()
        .map(|(key, _, index)| (key.clone(), index))
        .collect();
    let candidates = cross_document_candidates(&docs);
    let generated: BTreeSet<(String, String, String)> = candidates
        .iter()
        .map(|c| (c.left_doc.clone(), c.right_doc.clone(), c.name.clone()))
        .collect();
    assert_eq!(
        generated,
        gold,
        "generator drift: generated-only {:?}, gold-only {:?}",
        generated.difference(&gold).collect::<Vec<_>>(),
        gold.difference(&generated).collect::<Vec<_>>()
    );
    // The measured precision (37/65 at authoring) is below the joining bar:
    // candidates ship labelled, never joined — pin both facts.
    assert_eq!(candidates.len(), gold.len());
    assert!(
        same_count * 10 < 9 * candidates.len(),
        "precision {same_count}/{} unexpectedly clears the joining bar; re-measure before joining",
        candidates.len()
    );
    eprintln!(
        "entity-identity precision: {same_count}/{} candidate pairs same-referent",
        candidates.len()
    );
    // The acronym tier (both-sides all-caps majority) is the one sub-population
    // that clears the joining bar on this gold: 9/9 same-referent. It is the
    // only tier the overlap projection may present as joined identity.
    let acronym: Vec<_> = candidates.iter().filter(|c| c.tier == "acronym").collect();
    assert_eq!(acronym.len(), 9, "{acronym:?}");
    for candidate in &acronym {
        assert!(
            gold_same.contains(&(
                candidate.left_doc.clone(),
                candidate.right_doc.clone(),
                candidate.name.clone()
            )),
            "acronym tier joined a false pair: {candidate:?}"
        );
    }

    // The overlap question projects candidates (two witnesses each), kind
    // `candidate` — never a joined answer.
    let graphs: Vec<graph::GraphReport> = texts
        .iter()
        .map(|(_, text, index)| graph::build(text, index, &wordnet))
        .collect();
    let scoped: Vec<ScopedDocument<'_>> = texts
        .iter()
        .zip(&graphs)
        .map(|((key, text, index), graph)| ScopedDocument {
            id: key.clone(),
            text,
            index,
            graph,
            indexed: true,
        })
        .collect();
    let reply = ask_scope(
        "which entities appear in multiple documents?",
        &scoped,
        Quantifier::Any,
        "entity-test",
        &wordnet,
    );
    assert_eq!(reply.answer_kind, Some("candidate"));
    match &reply.verdict {
        ScopeVerdict::Exists { witnesses } => {
            assert_eq!(witnesses.len(), candidates.len() * 2);
            assert_eq!(
                witnesses.iter().filter(|w| w.kind == "identity").count(),
                acronym.len() * 2,
                "only the acronym tier joins"
            );
            assert!(
                witnesses
                    .iter()
                    .all(|w| w.kind == "candidate" || w.kind == "identity")
            );
            assert!(
                witnesses
                    .iter()
                    .any(|w| w.sentence.starts_with("quantum mechanics —"))
            );
        }
        other => panic!("expected Exists, got {other:?}"),
    }
}
