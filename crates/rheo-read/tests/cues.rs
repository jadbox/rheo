//! Sample cue lexicon: every admitted cue is a K1 expansion of a declared seed.

use rheo_read::cues;
use rheo_read::verbnet::VerbNet;
use rheo_read::wordnet::WordNet;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[test]
fn sample_admitted_cues_are_a_subset_of_k1_expansion() {
    let Some((wordnet_dir, verbnet_dir)) = resources() else {
        eprintln!("skip: local WordNet/VerbNet not found");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let seeds =
        cues::load_seeds(&root.join("corpora/profiles/sample/cues.seeds.tsv")).expect("seeds");
    let wordnet = WordNet::load_cached(&wordnet_dir, Some(&rheo_read::wordnet::shared_cache_dir()))
        .expect("wordnet");
    let verbnet = VerbNet::load(&verbnet_dir).expect("verbnet");
    let broad: BTreeSet<(String, String)> = cues::expand(&seeds, &wordnet, &verbnet)
        .into_iter()
        .map(|cue| (cue.relation, cue.cue))
        .collect();
    let input =
        std::fs::read_to_string(root.join("corpora/profiles/sample/cues.tsv")).expect("cues.tsv");
    let mut admitted = BTreeSet::new();
    let mut by_cue: BTreeMap<String, String> = BTreeMap::new();
    for (index, line) in input.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        assert_eq!(fields.len(), 3, "line {}", index + 1);
        let relation = fields[0];
        let cue = fields[1];
        assert!(
            broad.contains(&(relation.to_string(), cue.to_string())),
            "admitted cue `{cue}` is not a K1 expansion of `{relation}`"
        );
        if let Some(other) = by_cue.insert(cue.to_string(), relation.to_string()) {
            assert_eq!(other, relation, "cue `{cue}` is shared across relations");
        }
        admitted.insert((relation.to_string(), cue.to_string()));
    }
    assert_eq!(seeds.len(), 13);
    assert_eq!(admitted.len(), 43);
    println!(
        "sample cues: seeds={} admitted={}",
        seeds.len(),
        admitted.len()
    );
}

fn resources() -> Option<(PathBuf, PathBuf)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let wordnet = root.join("training/lexicons/wordnet-3.1/dict");
    let verbnet = root.join("training/lexicons/verbnet-3.3/verbnet3.3");
    (wordnet.is_dir() && verbnet.is_dir()).then_some((wordnet, verbnet))
}
