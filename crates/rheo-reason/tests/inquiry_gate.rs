//! S11 corpus gate: the frozen logic-inquiry gold set
//! (corpora/gold/logic-inquiry.jsonl). Every item carries its expected
//! outcome; similarity items carry their kind facts in-file so the gate is
//! hermetic, choice items decide against the versioned motion pack.

use rheo_reason::domain_pack::DomainPack;
use rheo_reason::inquiry::{
    AssignmentProblem, Assumption, Indexed, KindFact, Similarity, admissible_choice, common_kinds,
    parse_choice_question, parse_similarity_question, projected_answers, similarity_indexed,
};
use serde_json::Value;
use std::collections::BTreeMap;

#[test]
fn frozen_logic_inquiry_gold_has_no_wrong_answers() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let text =
        std::fs::read_to_string(root.join("corpora/gold/logic-inquiry.jsonl")).expect("gold set");
    let pack_text =
        std::fs::read_to_string(root.join("corpora/packs/motion.rhl")).expect("motion pack");
    let pack = DomainPack::parse(&pack_text).expect("pack parses and hash verifies");
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0usize;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        total += 1;
        let item: Value = serde_json::from_str(line).expect("gold line parses");
        let id = item["id"].as_str().expect("id");
        let family = item["family"].as_str().expect("family");
        *counts.entry(family.to_string()).or_default() += 1;
        let text_q = item["text"].as_str().expect("text");
        match family {
            "similarity" => {
                let (left, right) = parse_similarity_question(text_q)
                    .unwrap_or_else(|| panic!("{id}: similarity form"));
                let facts: Vec<KindFact> = item["facts"]
                    .as_array()
                    .expect("facts")
                    .iter()
                    .map(|row| {
                        let row = row.as_array().expect("fact row");
                        KindFact::new(
                            row[0].as_str().expect("term"),
                            row[1].as_str().expect("kind"),
                            row[2].as_str().expect("span"),
                        )
                    })
                    .collect();
                let max_distance = item["max_distance"].as_u64().expect("max_distance") as usize;
                let outcome = common_kinds(&left, &right, &facts, max_distance);
                let expected = &item["expected"];
                match expected["kind"].as_str().expect("expected kind") {
                    "shared" => {
                        let common = expected["common"].as_str().expect("common");
                        assert!(
                            matches!(&outcome, Similarity::Shared{ common: found, .. } if found.iter().any(|c| c == common)),
                            "{id}: expected shared {common}, got {outcome:?}"
                        );
                    }
                    kind => {
                        assert_eq!(
                            outcome.disconnect().map(|d| d.kind()),
                            Some(kind),
                            "{id}: {outcome:?}"
                        );
                    }
                }
            }
            "choice" => {
                let question =
                    parse_choice_question(text_q).unwrap_or_else(|| panic!("{id}: choice form"));
                let outcome = admissible_choice(&question, &pack);
                let expected = &item["expected"];
                if let Some(action) = expected["action"].as_str() {
                    assert_eq!(
                        outcome.explain(),
                        rheo_reason::inquiry::ChoiceOutcome::Admissible {
                            goal: "wash_car".into(),
                            action: action.into(),
                            eliminated: vec![(
                                "walk".into(),
                                "no admitted effect satisfies a precondition of wash_car".into(),
                            )],
                        }
                        .explain(),
                        "{id}: {outcome:?}"
                    );
                } else {
                    assert_eq!(
                        outcome.disconnect().map(|d| d.kind()),
                        Some(expected["kind"].as_str().expect("kind")),
                        "{id}: {outcome:?}"
                    );
                }
            }
            "indexed" => {
                let (left, right) = parse_similarity_question(text_q)
                    .unwrap_or_else(|| panic!("{id}: similarity form"));
                let frames: Vec<(Assumption, Vec<KindFact>)> = item["frames"]
                    .as_array()
                    .expect("frames")
                    .iter()
                    .map(|frame| {
                        (
                            Assumption {
                                label: frame["label"].as_str().expect("label").into(),
                                span: frame["span"].as_str().expect("span").into(),
                            },
                            frame["facts"]
                                .as_array()
                                .expect("frame facts")
                                .iter()
                                .map(|row| {
                                    let row = row.as_array().expect("fact row");
                                    KindFact::new(
                                        row[0].as_str().expect("term"),
                                        row[1].as_str().expect("kind"),
                                        row[2].as_str().expect("span"),
                                    )
                                })
                                .collect(),
                        )
                    })
                    .collect();
                let max_distance = item["max_distance"].as_u64().expect("max_distance") as usize;
                let outcome = similarity_indexed(&left, &right, frames, max_distance)
                    .unwrap_or_else(|| panic!("{id}: no frames"));
                let expected = &item["expected"];
                match expected["kind"].as_str().expect("expected kind") {
                    "unconditional" => {
                        let common = expected["common"].as_str().expect("common");
                        assert!(
                            matches!(&outcome, Indexed::Unconditional(Similarity::Shared{ common: found, .. }) if found.iter().any(|c| c == common)),
                            "{id}: expected unconditional {common}, got {outcome:?}"
                        );
                    }
                    "conditional" => {
                        let Indexed::Conditional(rows) = outcome else {
                            panic!("{id}: expected conditional, got {outcome:?}");
                        };
                        for (label, want) in expected["per_frame"].as_object().expect("per_frame") {
                            let row = rows
                                .iter()
                                .find(|(a, _)| &a.label == label)
                                .unwrap_or_else(|| panic!("{id}: no row for {label}"));
                            let want = want.as_str().expect("per-frame expectation");
                            if let Some(common) = want.strip_prefix("shared:") {
                                assert!(
                                    matches!(&row.1, Similarity::Shared{ common: found, .. } if found.iter().any(|c| c == common)),
                                    "{id}/{label}: expected shared {common}, got {:?}",
                                    row.1
                                );
                            } else {
                                assert_eq!(
                                    row.1.disconnect().map(|d| d.kind()),
                                    Some(want),
                                    "{id}/{label}: {:?}",
                                    row.1
                                );
                            }
                        }
                    }
                    other => panic!("{id}: unknown indexed expectation {other}"),
                }
            }
            "assign" => {
                let pack_file = item["pack"].as_str().expect("pack");
                let pack_text = std::fs::read_to_string(root.join("corpora/packs").join(pack_file))
                    .unwrap_or_else(|_| panic!("{id}: pack {pack_file}"));
                let pack = DomainPack::parse(&pack_text).expect("assign pack parses");
                let strings = |value: &Value| -> Vec<String> {
                    value
                        .as_array()
                        .expect("string array")
                        .iter()
                        .map(|v| v.as_str().expect("string").to_string())
                        .collect()
                };
                let atoms = |value: &Value| -> Vec<(String, Vec<String>)> {
                    value
                        .as_array()
                        .expect("atoms")
                        .iter()
                        .map(|row| {
                            let row = row.as_array().expect("atom row");
                            (row[0].as_str().expect("pred").to_string(), strings(&row[1]))
                        })
                        .collect()
                };
                let problem = AssignmentProblem {
                    entities: strings(&item["entities"]),
                    slots: strings(&item["slots"]),
                    premises: atoms(&item["premises"]),
                    constraints: atoms(&item["constraints"]),
                };
                let query = item["query"].as_str().expect("query");
                let answers = projected_answers(&problem, &pack, query)
                    .unwrap_or_else(|d| panic!("{id}: projection failed: {d:?}"));
                let expected: std::collections::BTreeSet<String> =
                    strings(&item["expected"]["answers"]).into_iter().collect();
                assert_eq!(answers, expected, "{id}");
            }
            other => panic!("{id}: unknown family {other}"),
        }
    }
    assert!(total >= 6, "gold denominator too small: {total}");
    assert!(
        counts.get("similarity").is_some_and(|n| *n >= 4),
        "{counts:?}"
    );
    assert!(counts.get("choice").is_some_and(|n| *n >= 3), "{counts:?}");
    assert!(counts.get("indexed").is_some_and(|n| *n >= 2), "{counts:?}");
    assert!(counts.get("assign").is_some_and(|n| *n >= 3), "{counts:?}");
}
