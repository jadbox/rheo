//! S3.3: a frozen prose holdout, never used for tuning. A change here is a
//! deliberate measurement, not a silent drift.

use rheo_read::ops::{CompactOptions, compact_prose};
use rheo_read::wordnet::WordNet;
use rheo_reason::canonical::fnv1a64;
use std::path::PathBuf;

const TEXT: &str = "A widget is a device.\nA gadget is a widget.\nThe rotor is a part of the gadget and is therefore a component.\nThe left valve is open.\nThe left valve is not open.\nThis may perhaps be true.\nA quiet plan\n";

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
fn the_frozen_prose_holdout_keeps_its_measurement() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    let report = compact_prose(
        TEXT,
        &wordnet,
        None,
        CompactOptions {
            core: true,
            condense: true,
            ..CompactOptions::default()
        },
    )
    .expect("the holdout report");
    let json = report.to_json(TEXT);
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
        "holdout: text={:016x} admitted={admitted} entailed={entailed} contradictions={contradictions} candidate={} digest={digest:016x}",
        fnv1a64(TEXT.as_bytes()),
        report.candidate_count,
    );
    // The freeze. Changing the text or the reader moves these; update them
    // only with a deliberate measurement, because this corpus is not a tuning
    // target.
    assert_eq!(fnv1a64(TEXT.as_bytes()), 0x295153ca1271d509);
    assert_eq!(admitted, 4, "the admitted ledger moved");
    assert_eq!(entailed, 0, "a derivation appeared in the holdout");
    assert_eq!(contradictions, 1, "the valve pair is the one contradiction");
    assert_eq!(report.candidate_count, 0, "a speculative sentence changed");
    assert_eq!(
        digest, 0x21be1a8c50c1fd43,
        "the claim ledger moved; record it deliberately"
    );
}
