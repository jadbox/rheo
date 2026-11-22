//! `anno` heuristic NER/coref vs the deterministic fallback on Dune.
//!
//! No ONNX, no model downloads. The exact gate is unchanged. This test records
//! the measured loser: deterministic remains the default if `anno` is worse.

use rheo_read::wordnet::WordNet;
use rheo_read::{graph, index, query};
use std::fs;
use std::path::{Path, PathBuf};

#[test]
fn anno_is_compared_against_the_deterministic_fallback() {
    let Some(wordnet_dir) = wordnet_dir() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let Some(text) = dune_text() else {
        eprintln!("skip: Dune text cache not found");
        return;
    };
    let wordnet = WordNet::load(&wordnet_dir).expect("wordnet");
    let deterministic = index::build_filtered(&text, None, Some(&wordnet));
    let annotated = index::build_nlp(&text, None, Some(&wordnet));
    let deterministic_graph = graph::build(&text, &deterministic, &wordnet);
    let annotated_graph = graph::build(&text, &annotated, &wordnet);

    let target = |index: &index::IndexReport, graph: &graph::GraphReport| {
        let mut score = 0;
        let possessed = query::ask("who was possessed in the story?", index, graph, &wordnet)
            .unwrap_or_default();
        if possessed.contains("Alia — p79") {
            score += 1;
        }
        let possessor =
            query::ask("who possessed Alia?", index, graph, &wordnet).unwrap_or_default();
        if possessor.contains("Harkonnen") && possessor.contains("p79") {
            score += 1;
        }
        let killed = query::ask("who killed Agarves?", index, graph, &wordnet).unwrap_or_default();
        if killed.contains("Stilgar") && killed.contains("p180") {
            score += 1;
        }
        score
    };
    let coref = |index: &index::IndexReport| {
        let gold = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/gold/dune-coref.tsv");
        let input = fs::read_to_string(gold).expect("coref gold");
        let mut score = 0;
        for line in input.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut fields = line.split('\t');
            let _canonical = fields.next().unwrap_or_default();
            let surfaces: Vec<&str> = fields
                .next()
                .unwrap_or_default()
                .split('|')
                .filter(|surface| !surface.is_empty())
                .collect();
            let ids: Vec<Option<&str>> = surfaces
                .iter()
                .map(|surface| {
                    index
                        .admitted()
                        .find(|entity| {
                            entity.aliases.iter().any(|alias| alias == surface)
                                || entity.display == *surface
                        })
                        .map(|entity| entity.id.as_str())
                })
                .collect();
            let first = ids.first().copied().flatten();
            if first.is_some() && ids.iter().all(|id| *id == first) {
                score += 1;
            }
        }
        score
    };
    let deterministic_target = target(&deterministic, &deterministic_graph);
    let annotated_target = target(&annotated, &annotated_graph);
    let deterministic_coref = coref(&deterministic);
    let annotated_coref = coref(&annotated);

    println!(
        "nlp compare: deterministic entities={} target={}/3 coref={}/5; anno entities={} target={}/3 coref={}/5",
        deterministic.admitted().count(),
        deterministic_target,
        deterministic_coref,
        annotated.admitted().count(),
        annotated_target,
        annotated_coref
    );
    assert_eq!(deterministic_target, 3, "deterministic target regressed");
    assert!(
        deterministic_target >= annotated_target,
        "anno now beats deterministic on target; remeasure"
    );
    assert!(
        deterministic_coref >= annotated_coref,
        "anno now beats deterministic on coref; remeasure"
    );
}

fn wordnet_dir() -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../training/lexicons/wordnet-3.1/dict");
    path.is_dir().then_some(path)
}

fn dune_text() -> Option<String> {
    if let Ok(path) = std::env::var("RHEO_DUNE_TEXT") {
        return fs::read_to_string(path).ok();
    }
    let home = std::env::var("HOME").ok()?;
    let candidates = [
        PathBuf::from(&home)
            .join(".cache/rheo-llm/Frank_Herbert_-_Children_of_Dune-dd621ba85d2706e7.txt"),
        PathBuf::from(
            "/tmp/opencode/rheo-ask-cache/Frank_Herbert_-_Children_of_Dune-dd621ba85d2706e7.txt",
        ),
    ];
    for path in candidates {
        if let Ok(text) = fs::read_to_string(&path) {
            return Some(text);
        }
    }
    None
}
