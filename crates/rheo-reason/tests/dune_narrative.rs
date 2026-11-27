//! Dune narrative corpus: full profile roster, scenes, role-aware events, coverage.

use rheo_reason::{evaluate, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[test]
fn dune_narrative_corpus_is_complete() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpora/profiles/dune/narrative.rhl");
    let source = std::fs::read_to_string(path).expect("dune narrative");
    let program = parse_program(&source).expect("dune narrative parses");
    let knowledge = evaluate(&program).expect("dune narrative evaluates");

    let mut entities = BTreeSet::new();
    let mut mentions = BTreeSet::new();
    let mut scenes = BTreeSet::new();
    let mut scene_order = BTreeSet::new();
    let mut scene_pages = BTreeSet::new();
    let mut events: BTreeMap<String, u8> = BTreeMap::new();
    let mut roles: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut coverage = BTreeMap::new();
    for (atom, _) in knowledge.complex.iter() {
        match atom.pred.as_str() {
            "entity" => {
                entities.insert(atom.args[0].clone());
            }
            "mention" => {
                mentions.insert(atom.args[0].clone());
            }
            "scene" => {
                scenes.insert(atom.args[0].clone());
            }
            "scene_order" => {
                scene_order.insert(atom.args[0].clone());
            }
            "scene_pages" => {
                scene_pages.insert(atom.args[0].clone());
            }
            "event" => {
                events.entry(atom.args[0].clone()).or_insert(0);
            }
            "event_kind" => {
                *events.entry(atom.args[0].clone()).or_insert(0) |= 1;
            }
            "event_page" => {
                *events.entry(atom.args[0].clone()).or_insert(0) |= 2;
            }
            "event_scene" => {
                *events.entry(atom.args[0].clone()).or_insert(0) |= 4;
            }
            "event_order" => {
                *events.entry(atom.args[0].clone()).or_insert(0) |= 8;
            }
            "event_quote" => {
                *events.entry(atom.args[0].clone()).or_insert(0) |= 16;
            }
            "event_role" => {
                roles
                    .entry(atom.args[0].clone())
                    .or_default()
                    .insert(atom.args[1].clone(), atom.args[2].clone());
            }
            "coverage" => {
                coverage.insert(atom.args[0].clone(), atom.args[1].clone());
            }
            _ => {}
        }
    }

    assert_eq!(entities.len(), 18, "full entity roster");
    assert_eq!(mentions.len(), 18, "mention row per entity");
    assert_eq!(scenes.len(), 63, "scene roster");
    assert_eq!(scene_order.len(), 63, "scene order per scene");
    assert_eq!(scene_pages.len(), 63, "scene pages per scene");
    assert_eq!(events.len(), 7, "explicit event roster");
    assert!(
        events.values().all(|mask| *mask == 31),
        "every event has kind, page, scene, order, quote"
    );
    assert!(
        roles.values().all(|roles| !roles.is_empty()),
        "every event has at least one role"
    );
    assert_eq!(
        roles
            .get("e_alia_possession")
            .and_then(|roles| roles.get("patient"))
            .map(String::as_str),
        Some("alia")
    );
    assert_eq!(
        roles
            .get("e_alia_possession")
            .and_then(|roles| roles.get("agent"))
            .map(String::as_str),
        Some("baron_harkonnen")
    );
    assert_eq!(coverage.get("entity").map(String::as_str), Some("18"));
    assert_eq!(coverage.get("scene").map(String::as_str), Some("63"));
    assert_eq!(coverage.get("event").map(String::as_str), Some("7"));
    println!(
        "dune narrative: entities={} scenes={} events={} roles={} facts={}",
        entities.len(),
        scenes.len(),
        events.len(),
        roles.len(),
        knowledge.stats.facts
    );
}
