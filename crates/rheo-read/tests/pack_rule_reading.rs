//! S3.1: a pack rule is a cited law in the document graph.

use rheo_read::ops::{CompactOptions, compact_prose, compact_prose_with_pack};
use rheo_read::wordnet::WordNet;
use rheo_reason::domain_pack::{DomainPack, PackParts, Relation, RuleDecl};
use std::path::PathBuf;

fn wordnet() -> Option<WordNet> {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.is_dir() {
        return None;
    }
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).expect("wordnet"),
    )
}

fn pack() -> DomainPack {
    DomainPack::compile_parts(
        "devices",
        &PackParts {
            relations: &[
                Relation {
                    name: "gadget".to_string(),
                    arity: 1,
                    span: "pack:devices:1".to_string(),
                },
                Relation {
                    name: "device".to_string(),
                    arity: 1,
                    span: "pack:devices:2".to_string(),
                },
            ],
            rules: &[RuleDecl {
                text: "device(?x) :- gadget(?x).".to_string(),
                span: "pack:devices:3".to_string(),
                premise: "gadget".to_string(),
                conclusion: "device".to_string(),
            }],
            ..PackParts::default()
        },
    )
    .expect("the device rule pack")
}

fn edges(report: &rheo_read::ops::CompactReport, rule: &str) -> usize {
    report
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == rule)
        .count()
}

#[test]
fn a_pack_rule_cites_the_stated_conclusion() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "The widget is a gadget.\nThe widget is a device.";
    let opts = CompactOptions::default();
    let bare = compact_prose(text, &wordnet, None, opts.clone()).expect("bare");
    assert_eq!(edges(&bare, "pack-inheritance"), 0);
    let fed = compact_prose_with_pack(text, &wordnet, None, opts, Some(&pack())).expect("fed");
    let edge = fed
        .entailments
        .iter()
        .find(|edge| edge.rule_id == "pack-inheritance")
        .expect("the pack law fires");
    assert!(edge.witness.contains("pack:devices"), "{edge:?}");
    assert!(edge.witness.contains("gadget") && edge.witness.contains("device"));
}

#[test]
fn a_class_or_subject_mismatch_is_refused() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let opts = CompactOptions::default();
    for text in [
        "The widget is a gadget.\nThe widget is a field.",
        "The widget is a gadget.\nThe sprocket is a device.",
    ] {
        let fed = compact_prose_with_pack(text, &wordnet, None, opts.clone(), Some(&pack()))
            .expect("fed");
        assert_eq!(
            edges(&fed, "pack-inheritance"),
            0,
            "the pack law fired across a mismatch: {text}"
        );
    }
}
