//! C7.4 — a compacted document renders only when it re-extracts to the same
//! claim, event, and numeric-constraint ledger. The 40-doc gold is the gate.
//!
//! The rendered text is `CompactReport::compacted_text`; the witness is
//! `verify_compaction_invariance_with`, run inside `compact_prose` before the
//! render is exposed. A number lost to a wrapped line is a hard failure.

use rheo_read::ops::{CompactOptions, compact_prose};
use rheo_read::wordnet::WordNet;
use std::fs;
use std::path::{Path, PathBuf};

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

#[test]
fn every_gold_document_renders_a_sound_compaction() {
    let Some(wordnet) = load_wordnet() else {
        eprintln!("skip: WordNet dict not found");
        return;
    };
    let manifest = fs::read_to_string(gold_dir().join("manifest.tsv")).expect("manifest");
    let ids: Vec<String> = manifest
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split('\t').next().expect("id").to_string())
        .collect();
    assert_eq!(ids.len(), 40, "the gold is 40 documents");
    let mut docs = 0usize;
    let mut rendered_docs = 0usize;
    for id in &ids {
        let path = gold_dir().join(format!("{id}.md"));
        let text = fs::read_to_string(&path).expect("document");
        let report = compact_prose(&text, &wordnet, None, CompactOptions::default())
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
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
        let rendered = report
            .compacted_text
            .as_ref()
            .unwrap_or_else(|| panic!("{}: a sound compaction has no render", path.display()));
        assert!(
            !rendered.trim().is_empty(),
            "{}: empty render",
            path.display()
        );
        rendered_docs += 1;
    }
    assert_eq!(docs, 40, "the gold is 40 documents");
    assert_eq!(rendered_docs, 40);
}
