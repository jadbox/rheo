use rheo_read::ops::{CompactOptions, class_closure, compact_prose};
use rheo_read::wordnet::WordNet;

fn wordnet() -> Option<WordNet> {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.exists() {
        return None;
    }
    WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).ok()
}

#[test]
fn a_type_of_definition_chains() {
    let Some(wordnet) = wordnet() else {
        eprintln!("wordnet absent; skipping");
        return;
    };
    // `is a type of` states the class relation, not the object `type of bird`.
    // The two premises derive the unstated `robin -> animal`.
    let text = "A robin is a type of bird.\n\nA bird is a type of animal.\n";
    let report = compact_prose(
        text,
        &wordnet,
        None,
        CompactOptions {
            chapter: None,
            pages: None,
            condense: false,
            core: false,
            span_cut: false,
        },
    )
    .expect("compact");

    let definition = |subject: &str, object: &str| {
        report.claims.iter().any(|claim| {
            claim.pattern == "definition" && claim.subject == subject && claim.object == object
        })
    };
    assert!(definition("robin", "bird"), "{:?}", report.claims);
    assert!(definition("bird", "animal"), "{:?}", report.claims);
    assert!(
        report
            .claims
            .iter()
            .all(|claim| !claim.object.starts_with("type of")),
        "the cue must consume the object: {:?}",
        report.claims
    );

    let closure = class_closure(&report.claims, &wordnet);
    assert!(closure.derived >= 1, "{closure:?}");
}
