//! S3.2 normative core: the pinned Rust Reference sections are projected
//! through the one prose→graph→entailment path, and the measured core, the
//! contradiction count, and the unparsed partition are recorded. A normative
//! section states each definition once, so the core is the admitted ledger
//! unless the text states a conclusion.

use rheo_read::ops::{CompactOptions, compact_prose};
use rheo_read::wordnet::WordNet;
use std::path::PathBuf;

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn section(name: &str) -> Option<String> {
    std::fs::read_to_string(manifest().join("../../tmpagent/normative").join(name)).ok()
}

fn wordnet() -> Option<WordNet> {
    let dir = manifest().join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.is_dir() {
        return None;
    }
    Some(WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).expect("wordnet"))
}

#[test]
fn a_normative_section_reports_its_core_and_partition() {
    let Some(wordnet) = wordnet() else {
        return;
    };
    for name in ["expressions.md", "boolean.md"] {
        let Some(text) = section(name) else {
            continue;
        };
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
        .expect("compact the normative section");
        let json = report.to_json(&text);
        let core = &json["core"];
        let admitted = core["admitted"].as_u64().unwrap_or(0);
        let entailed = core["entailed"].as_u64().unwrap_or(0);
        let roots = core["roots"].as_u64().unwrap_or(0);
        let contradictions = report
            .weed_findings
            .iter()
            .filter(|finding| finding.kind == "contradiction")
            .count();
        let coverage = if admitted == 0 {
            0.0
        } else {
            entailed as f64 * 10_000.0 / admitted as f64
        };
        let causes: Vec<String> = report
            .coverage
            .iter()
            .filter(|count| count.sentences > 0)
            .map(|count| format!("{}={}/{}", count.cause.label(), count.sentences, count.chars))
            .collect();
        println!(
            "S3.2 {name}: total={} essential={} admitted={admitted} entailed={entailed} roots={roots} coverage={coverage:.2}bps contradictions={contradictions} causes=[{}]",
            report.total_sentences,
            report.essential_count,
            causes.join(", ")
        );
        assert_eq!(contradictions, 0, "{name} reports a false contradiction");
        assert_eq!(core["udr"].as_f64(), Some(0.0), "{name} dropped a non-entailed claim");
        // A normative section states each definition once and no conclusion, so
        // the admitted ledger is the core. If a reader law finds a derivation,
        // update this measurement rather than widening it silently.
        assert_eq!(
            entailed, 0,
            "{name} now states a derivation; record the new core"
        );
        assert_eq!(
            roots + entailed,
            admitted,
            "{name}: the core is the admitted ledger minus the entailed claims"
        );
    }
}
