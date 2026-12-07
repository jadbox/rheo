//! S11 corpus gate: the frozen logic-inquiry gold set
//! (corpora/gold/logic-inquiry.jsonl). Every item carries its expected
//! outcome; similarity items carry their kind facts in-file so the gate is
//! hermetic, choice items decide against the versioned motion pack.

use rheo_reason::domain_pack::DomainPack;
use rheo_reason::inquiry::{
    KindFact, Similarity, admissible_choice, common_kinds, parse_choice_question,
    parse_similarity_question,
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
            other => panic!("{id}: unknown family {other}"),
        }
    }
    assert!(total >= 6, "gold denominator too small: {total}");
    assert!(
        counts.get("similarity").is_some_and(|n| *n >= 4),
        "{counts:?}"
    );
    assert!(counts.get("choice").is_some_and(|n| *n >= 3), "{counts:?}");
}
