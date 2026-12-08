//! S3.1: a pack's aliases are premises in the one graph.

use rheo_read::ops::{CompactOptions, compact_prose, compact_prose_with_pack};
use rheo_read::wordnet::WordNet;
use rheo_reason::domain_pack::{Alias, DomainPack};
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
    DomainPack::compile(
        "devices",
        &[Alias {
            from: "gadget".to_string(),
            to: "device".to_string(),
            span: "pack:devices".to_string(),
        }],
        &[],
    )
    .expect("the device pack")
}

#[test]
fn a_pack_alias_is_a_premise_for_a_document_claim() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = "A widget is a gadget.\nA widget is a device.";
    let bare =
        compact_prose(text, &wordnet, None, CompactOptions::default()).expect("the bare report");
    assert_eq!(
        bare.entailments
            .iter()
            .filter(|edge| edge.rule_id == "definitional-chain")
            .count(),
        0,
        "without the pack the bridge is absent"
    );
    let fed = compact_prose_with_pack(
        text,
        &wordnet,
        None,
        CompactOptions::default(),
        Some(&pack()),
    )
    .expect("the fed report");
    let chains: Vec<_> = fed
        .entailments
        .iter()
        .filter(|edge| edge.rule_id == "definitional-chain")
        .collect();
    assert_eq!(chains.len(), 1, "{:?}", fed.entailments);
    assert!(
        chains[0].witness.contains("gadget is device") && chains[0].witness.contains("p0"),
        "the pack is the bridge: {chains:?}"
    );
    let conclusion = fed
        .claims
        .iter()
        .find(|claim| claim.id == chains[0].conclusion)
        .expect("the conclusion claim");
    assert_eq!(conclusion.subject, "widget", "{conclusion:?}");
    assert_eq!(conclusion.object, "device", "{conclusion:?}");
    assert_eq!(report_contradictions(&fed), 0);
}

fn report_contradictions(report: &rheo_read::ops::CompactReport) -> usize {
    report
        .weed_findings
        .iter()
        .filter(|finding| finding.kind == "contradiction")
        .count()
}
