//! S3.3: a frozen cross-domain prose holdout, never used for tuning. A change
//! here is a deliberate measurement, not a silent drift.

use rheo_read::ops::{CompactOptions, compact_prose};
use rheo_read::wordnet::WordNet;
use rheo_reason::canonical::fnv1a64;
use std::path::PathBuf;

fn text() -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/holdout/cross-domain.md"),
    )
    .expect("the cross-domain holdout text")
}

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

#[test]
fn the_frozen_cross_domain_holdout_keeps_its_measurement() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let text = text();
    let report = compact_prose(
        &text,
        &wordnet,
        None,
        CompactOptions {
            core: true,
            condense: true,
            ..CompactOptions::default()
        },
    )
    .expect("the holdout report");
    let json = report.to_json(&text);
    let core = &json["core"];
    let admitted = core["admitted"].as_u64().unwrap_or(0);
    let entailed = core["entailed"].as_u64().unwrap_or(0);
    let contradictions = report
        .weed_findings
        .iter()
        .filter(|finding| finding.kind == "contradiction")
        .count();
    let keys: Vec<String> = report.claims.iter().map(|claim| claim.id.clone()).collect();
    let digest = fnv1a64(keys.join("|").as_bytes());
    println!(
        "cross-domain: text={:016x} admitted={admitted} entailed={entailed} contradictions={contradictions} candidate={} digest={digest:016x}",
        fnv1a64(text.as_bytes()),
        report.candidate_count,
    );
    // The freeze. Changing the text or the reader moves these; update them
    // only with a deliberate measurement, because this corpus is not a tuning
    // target.
    //
    // Measured citations: the chain edge c_1 -> c_3 (definitional-chain), the
    // local edge c_4 -> c_5 (sentence-conclusion), and the sample pair as the
    // one contradiction. The transitive-reduction of the stated shortcut is
    // the second unique entailed claim, hence entailed = 2.
    assert_eq!(fnv1a64(text.as_bytes()), 0x8ddc97f993a22b02);
    assert_eq!(admitted, 8, "the admitted ledger moved");
    assert_eq!(
        entailed, 2,
        "a derivation appeared or vanished in the holdout"
    );
    assert_eq!(
        contradictions, 1,
        "the sample pair is the one contradiction"
    );
    assert_eq!(report.candidate_count, 0, "a speculative sentence changed");
    assert_eq!(
        digest, 0xaf91c32310ba28d3,
        "the claim ledger moved; record it deliberately"
    );
}
