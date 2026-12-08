//! S11 corpus gate: the frozen logic-inquiry gold set
//! (corpora/gold/logic-inquiry.jsonl). Every item carries its expected
//! outcome; similarity items carry their kind facts in-file so the gate is
//! hermetic, choice items decide against the versioned motion pack.

use rheo_reason::domain_pack::DomainPack;
use rheo_reason::inquiry::{
    AssignmentProblem, Assumption, Attribution, Indexed, KindFact, Similarity, SpeechFact,
    admissible_choice, attribution_answer, common_kinds, parse_attribution_question,
    parse_choice_question, parse_similarity_question, projected_answers, proposition_key,
    similarity_indexed,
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
    let oewn_dir = root.join("training/lexicons/oewn-2025");
    let lexicon = oewn_dir
        .is_dir()
        .then(|| rheo_read::oewn::Oewn::load(&oewn_dir).expect("OEWN loads"));
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut total = 0usize;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        total += 1;
        let item: Value = serde_json::from_str(line).expect("gold line parses");
        let id = item["id"].as_str().expect("id");
        let family = item["family"].as_str().expect("family");
        *counts.entry(family.to_string()).or_default() += 1;
        let text_q = item["text"].as_str().unwrap_or("");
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
            "attribution" => {
                let question = parse_attribution_question(text_q)
                    .unwrap_or_else(|| panic!("{id}: attribution form"));
                let mut attributed: Vec<SpeechFact> = Vec::new();
                let mut asserted: Vec<(String, String)> = Vec::new();
                for (i, row) in item["premises"]
                    .as_array()
                    .expect("premises")
                    .iter()
                    .enumerate()
                {
                    let row = row.as_array().expect("premise row");
                    let pred = row[0].as_str().expect("pred");
                    let args: Vec<String> = row[1]
                        .as_array()
                        .expect("args")
                        .iter()
                        .map(|v| v.as_str().expect("arg").to_string())
                        .collect();
                    if pred == "says" {
                        attributed.push(SpeechFact {
                            speaker: args[0].clone(),
                            proposition: args[1].clone(),
                            key: proposition_key(&args[1]),
                            span: format!("gold:{i}"),
                        });
                    } else if pred == "asserts" {
                        asserted.push((proposition_key(&args[0]), format!("gold:{i}")));
                    } else {
                        panic!("{id}: unknown attribution premise {pred}");
                    }
                }
                let outcome = attribution_answer(&question, &attributed, &asserted);
                let expected = &item["expected"];
                match expected["kind"].as_str().expect("expected kind") {
                    "said" => {
                        let speaker = expected["speaker"].as_str().expect("speaker");
                        assert!(
                            matches!(&outcome, Attribution::Said { speaker: s, .. } if s == speaker),
                            "{id}: expected said by {speaker}, got {outcome:?}"
                        );
                    }
                    "asserted" => assert!(
                        matches!(outcome, Attribution::Asserted { .. }),
                        "{id}: {outcome:?}"
                    ),
                    kind => assert_eq!(
                        outcome.disconnect().map(|d| d.kind()),
                        Some(kind),
                        "{id}: {outcome:?}"
                    ),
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
            "measure" => {
                let pack_file = item["pack"].as_str().expect("pack");
                let pack_text = std::fs::read_to_string(root.join("corpora/packs").join(pack_file))
                    .unwrap_or_else(|_| panic!("{id}: pack {pack_file}"));
                let pack = DomainPack::parse(&pack_text).expect("measure pack parses");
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
                let measured = rheo_reason::inquiry::measure_assignments(&problem, &pack, query)
                    .unwrap_or_else(|d| panic!("{id}: measure failed: {d:?}"));
                let expected = (
                    item["expected"]["favourable"].as_u64().expect("favourable") as usize,
                    item["expected"]["total"].as_u64().expect("total") as usize,
                );
                assert_eq!(measured, expected, "{id}");
            }
            "plan" => {
                let pack_file = item["pack"].as_str().expect("pack");
                let program_text =
                    std::fs::read_to_string(root.join("corpora/packs").join(pack_file))
                        .unwrap_or_else(|_| panic!("{id}: pack {pack_file}"));
                let program = rheo_reason::parse_program(&program_text).expect("plan pack parses");
                let knowledge = rheo_reason::evaluate(&program).expect("plan pack evaluates");
                let catalog =
                    rheo_reason::plan::Catalog::from_knowledge(&knowledge).expect("catalog reads");
                let goal = item["goal"].as_str().expect("goal");
                let max_depth = item["max_depth"].as_u64().expect("max_depth") as usize;
                let objective = match item["objective"].as_str().expect("objective") {
                    "steps" => rheo_reason::plan::PlanObjective::Steps,
                    "cost" => rheo_reason::plan::PlanObjective::Cost,
                    other => panic!("{id}: unknown objective {other}"),
                };
                let plans = catalog
                    .optimal_plans(goal, max_depth, objective)
                    .unwrap_or_else(|e| panic!("{id}: no optimal plan: {e}"));
                let expected = &item["expected"];
                let steps = expected["steps"].as_u64().expect("steps") as usize;
                assert!(!plans.is_empty(), "{id}: no plans");
                assert!(
                    plans.iter().all(|plan| plan.steps.len() == steps),
                    "{id}: expected {steps} steps, got {:?}",
                    plans.iter().map(|p| p.steps.len()).collect::<Vec<_>>()
                );
                let firsts: Vec<&str> = expected["first_actions"]
                    .as_array()
                    .expect("first_actions")
                    .iter()
                    .map(|v| v.as_str().expect("first action"))
                    .collect();
                assert!(
                    plans
                        .iter()
                        .all(|plan| firsts.contains(&plan.steps[0].action.as_str())),
                    "{id}: first actions {:?} not in {firsts:?}",
                    plans
                        .iter()
                        .map(|p| p.steps[0].action.clone())
                        .collect::<Vec<_>>()
                );
                if let Some(cost) = expected["cost"].as_u64() {
                    let total: i64 = plans[0]
                        .steps
                        .iter()
                        .map(|step| {
                            catalog
                                .actions
                                .iter()
                                .find(|a| a.name == step.action)
                                .expect("action")
                                .cost as i64
                        })
                        .sum();
                    assert_eq!(total as u64, cost, "{id}");
                }
            }
            "deduction" => {
                let pack_file = item["pack"].as_str().expect("pack");
                let pack_text = std::fs::read_to_string(root.join("corpora/packs").join(pack_file))
                    .unwrap_or_else(|_| panic!("{id}: pack {pack_file}"));
                let pack = DomainPack::parse(&pack_text).expect("deduction pack parses");
                let premises: Vec<(String, Vec<String>)> = item["premises"]
                    .as_array()
                    .expect("premises")
                    .iter()
                    .map(|row| {
                        let row = row.as_array().expect("premise row");
                        (
                            row[0].as_str().expect("pred").to_string(),
                            row[1]
                                .as_array()
                                .expect("premise args")
                                .iter()
                                .map(|arg| arg.as_str().expect("arg").to_string())
                                .collect(),
                        )
                    })
                    .collect();
                let problem = AssignmentProblem {
                    entities: Vec::new(),
                    slots: Vec::new(),
                    premises,
                    constraints: Vec::new(),
                };
                let query = item["query"].as_str().expect("query");
                let proven = rheo_reason::inquiry::entails(&problem, &pack, query)
                    .unwrap_or_else(|d| panic!("{id}: entailment failed: {d:?}"));
                assert_eq!(
                    proven,
                    item["expected"]["proven"].as_bool().expect("proven"),
                    "{id}"
                );
            }
            "epistemic" => {
                let pack_file = item["pack"].as_str().expect("pack");
                let pack_text = std::fs::read_to_string(root.join("corpora/packs").join(pack_file))
                    .unwrap_or_else(|_| panic!("{id}: pack {pack_file}"));
                let pack = DomainPack::parse(&pack_text).expect("epistemic pack parses");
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
                if let Some(evidence) = item.get("evidence") {
                    let problem = AssignmentProblem {
                        entities: strings(&item["entities"]),
                        slots: strings(&item["slots"]),
                        premises: atoms(&item["premises"]),
                        constraints: atoms(&item["constraints"]),
                    };
                    let evidence: Vec<String> = strings(evidence);
                    let evidence_refs: Vec<&str> = evidence.iter().map(|s| s.as_str()).collect();
                    let query = item["query"].as_str().expect("query");
                    let measured = rheo_reason::inquiry::measure_filtered(
                        &problem,
                        &pack,
                        &evidence_refs,
                        query,
                    )
                    .unwrap_or_else(|d| panic!("{id}: filtered measure failed: {d:?}"));
                    let expected = (
                        item["expected"]["favourable"].as_u64().expect("favourable") as usize,
                        item["expected"]["total"].as_u64().expect("total") as usize,
                    );
                    assert_eq!(measured, expected, "{id}");
                } else {
                    let problem = AssignmentProblem {
                        entities: Vec::new(),
                        slots: Vec::new(),
                        premises: atoms(&item["premises"]),
                        constraints: Vec::new(),
                    };
                    let actor = item["actor"].as_str().expect("actor");
                    let options = strings(&item["options"]);
                    let option_refs: Vec<&str> = options.iter().map(|s| s.as_str()).collect();
                    let outcome = rheo_reason::inquiry::normative_choice(
                        &problem,
                        &pack,
                        actor,
                        &option_refs,
                    );
                    let expected = &item["expected"];
                    if let Some(choice) = expected["choice"].as_str() {
                        assert_eq!(outcome.expect("stated choice"), choice, "{id}");
                    } else {
                        let disconnect = outcome.expect_err("no value premise");
                        assert_eq!(
                            disconnect.kind(),
                            expected["kind"].as_str().expect("kind"),
                            "{id}: {disconnect:?}"
                        );
                        assert!(
                            matches!(
                                rheo_reason::inquiry::next_for(&disconnect),
                                rheo_reason::inquiry::NextStep::Question(_)
                            ),
                            "{id}: {disconnect:?}"
                        );
                    }
                }
            }
            "linguistic" => {
                let constraints = &item["constraints"];
                let char_of = |value: &Value| {
                    value
                        .as_str()
                        .map(|text| text.chars().next().expect("one letter"))
                };
                let taken = rheo_reason::inquiry::WitnessConstraints {
                    forbidden: constraints["forbidden"]
                        .as_array()
                        .expect("forbidden")
                        .iter()
                        .map(|w| w.as_str().expect("word").to_string())
                        .collect(),
                    required: constraints["required"]
                        .as_array()
                        .expect("required")
                        .iter()
                        .map(|w| w.as_str().expect("word").to_string())
                        .collect(),
                    no_letter: char_of(&constraints["no_letter"]),
                    starts_with: char_of(&constraints["starts_with"]),
                    max_words: constraints["max_words"].as_u64().map(|n| n as usize),
                };
                let outcome =
                    rheo_reason::inquiry::check_witness(item["sentence"].as_str(), &taken);
                let expected = &item["expected"];
                if let Some(proven) = expected["proven"].as_bool() {
                    assert_eq!(
                        matches!(outcome, rheo_reason::inquiry::WitnessOutcome::Proven { .. }),
                        proven,
                        "{id}: {outcome:?}"
                    );
                } else {
                    let disconnect = outcome
                        .disconnect()
                        .unwrap_or_else(|| panic!("{id}: expected a disconnect, got {outcome:?}"));
                    assert_eq!(
                        disconnect.kind(),
                        expected["kind"].as_str().expect("kind"),
                        "{id}: {disconnect:?}"
                    );
                    if disconnect.kind() == "generation_gap" {
                        assert!(
                            matches!(
                                rheo_reason::inquiry::next_for(disconnect),
                                rheo_reason::inquiry::NextStep::Question(_)
                            ),
                            "{id}: {disconnect:?}"
                        );
                    }
                }
            }
            "science" => {
                if let Some(legs) = item.get("legs") {
                    let legs: Vec<String> = legs
                        .as_array()
                        .expect("legs")
                        .iter()
                        .flat_map(|leg| {
                            leg.as_array()
                                .expect("leg")
                                .iter()
                                .map(|value| value.as_str().expect("leg number").to_string())
                                .collect::<Vec<_>>()
                        })
                        .collect();
                    let pairs: Vec<(&str, &str)> = legs
                        .chunks(2)
                        .map(|pair| (pair[0].as_str(), pair[1].as_str()))
                        .collect();
                    let average = rheo_reason::inquiry::average_speed(&pairs)
                        .unwrap_or_else(|d| panic!("{id}: average failed: {d:?}"));
                    assert_eq!(
                        average,
                        item["expected"]["average"].as_str().expect("average"),
                        "{id}"
                    );
                } else if let Some(required) = item.get("required_return") {
                    let speed = rheo_reason::inquiry::required_return_speed(
                        required["distance"].as_str().expect("distance"),
                        required["speed_out"].as_str().expect("speed_out"),
                        required["target"].as_str().expect("target"),
                    )
                    .unwrap_or_else(|d| panic!("{id}: return speed failed: {d:?}"));
                    assert_eq!(
                        speed.as_deref(),
                        item["expected"]["return_speed"].as_str(),
                        "{id}"
                    );
                } else {
                    let pack_file = item["pack"].as_str().expect("pack");
                    let pack_text =
                        std::fs::read_to_string(root.join("corpora/packs").join(pack_file))
                            .unwrap_or_else(|_| panic!("{id}: pack {pack_file}"));
                    let pack = DomainPack::parse(&pack_text).expect("science pack parses");
                    let premises: Vec<(String, Vec<String>)> = item["premises"]
                        .as_array()
                        .expect("premises")
                        .iter()
                        .map(|row| {
                            let row = row.as_array().expect("premise row");
                            (
                                row[0].as_str().expect("pred").to_string(),
                                row[1]
                                    .as_array()
                                    .expect("premise args")
                                    .iter()
                                    .map(|arg| arg.as_str().expect("arg").to_string())
                                    .collect(),
                            )
                        })
                        .collect();
                    let problem = AssignmentProblem {
                        entities: Vec::new(),
                        slots: Vec::new(),
                        premises,
                        constraints: Vec::new(),
                    };
                    let query = item["query"].as_str().expect("query");
                    let proven = rheo_reason::inquiry::entails(&problem, &pack, query)
                        .unwrap_or_else(|d| panic!("{id}: entailment failed: {d:?}"));
                    assert_eq!(
                        proven,
                        item["expected"]["proven"].as_bool().expect("proven"),
                        "{id}"
                    );
                }
            }
            "relational" => {
                let pack_file = item["pack"].as_str().expect("pack");
                let pack_text = std::fs::read_to_string(root.join("corpora/packs").join(pack_file))
                    .unwrap_or_else(|_| panic!("{id}: pack {pack_file}"));
                let pack = DomainPack::parse(&pack_text).expect("relational pack parses");
                let atoms = |value: &Value| -> Vec<(String, Vec<String>)> {
                    value
                        .as_array()
                        .expect("atoms")
                        .iter()
                        .map(|row| {
                            let row = row.as_array().expect("atom row");
                            (
                                row[0].as_str().expect("pred").to_string(),
                                row[1]
                                    .as_array()
                                    .expect("atom args")
                                    .iter()
                                    .map(|arg| arg.as_str().expect("arg").to_string())
                                    .collect(),
                            )
                        })
                        .collect()
                };
                let problem = |premises: Vec<(String, Vec<String>)>| AssignmentProblem {
                    entities: Vec::new(),
                    slots: Vec::new(),
                    premises,
                    constraints: Vec::new(),
                };
                let query = item["query"].as_str().expect("query");
                let expected = &item["expected"];
                if let Some(frames) = item.get("frames") {
                    let rows: Vec<(
                        rheo_reason::inquiry::Assumption,
                        std::collections::BTreeSet<String>,
                    )> = frames
                        .as_array()
                        .expect("frames")
                        .iter()
                        .map(|frame| {
                            let answers = rheo_reason::inquiry::deduction_answers(
                                &problem(atoms(&frame["premises"])),
                                &pack,
                                query,
                            )
                            .unwrap_or_else(|d| panic!("{id}: frame answers failed: {d:?}"));
                            (
                                rheo_reason::inquiry::Assumption {
                                    label: frame["label"].as_str().expect("label").into(),
                                    span: frame["span"].as_str().expect("span").into(),
                                },
                                answers,
                            )
                        })
                        .collect();
                    let indexed = rheo_reason::inquiry::index_by_assumption(rows)
                        .unwrap_or_else(|| panic!("{id}: no frames"));
                    let rheo_reason::inquiry::Indexed::Conditional(rows) = indexed else {
                        panic!("{id}: expected conditional frames, got {indexed:?}");
                    };
                    for (label, want) in expected["per_frame"].as_object().expect("per_frame") {
                        let row = rows
                            .iter()
                            .find(|(a, _)| &a.label == label)
                            .unwrap_or_else(|| panic!("{id}: no row for {label}"));
                        let want: std::collections::BTreeSet<String> = want
                            .as_array()
                            .expect("answers")
                            .iter()
                            .map(|a| a.as_str().expect("answer").to_string())
                            .collect();
                        assert_eq!(row.1, want, "{id}/{label}");
                    }
                } else if let Some(answers) = expected.get("answers") {
                    let found = rheo_reason::inquiry::deduction_answers(
                        &problem(atoms(&item["premises"])),
                        &pack,
                        query,
                    )
                    .unwrap_or_else(|d| panic!("{id}: answers failed: {d:?}"));
                    let want: std::collections::BTreeSet<String> = answers
                        .as_array()
                        .expect("answers")
                        .iter()
                        .map(|a| a.as_str().expect("answer").to_string())
                        .collect();
                    assert_eq!(found, want, "{id}");
                } else {
                    let proven = rheo_reason::inquiry::entails(
                        &problem(atoms(&item["premises"])),
                        &pack,
                        query,
                    )
                    .unwrap_or_else(|d| panic!("{id}: entailment failed: {d:?}"));
                    assert_eq!(
                        proven,
                        expected["proven"].as_bool().expect("proven"),
                        "{id}"
                    );
                }
            }
            "affordance" => {
                let Some(lexicon) = lexicon.as_ref() else {
                    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
                        panic!("{id}: OEWN lexicon absent under RHEO_REQUIRE_INPUTS");
                    }
                    eprintln!("skip {id}: OEWN absent");
                    continue;
                };
                let question =
                    parse_choice_question(text_q).unwrap_or_else(|| panic!("{id}: choice form"));
                let mut words = question.goal_phrase.split_whitespace();
                let goal_verb = words.next().expect("goal verb").to_string();
                let context: Vec<&str> = words
                    .filter(|w| {
                        !matches!(
                            *w,
                            "a" | "an"
                                | "the"
                                | "into"
                                | "to"
                                | "for"
                                | "in"
                                | "on"
                                | "at"
                                | "of"
                                | "with"
                                | "and"
                                | "or"
                        )
                    })
                    .collect();
                let affordances: Vec<rheo_reason::inquiry::Affordance> = question
                    .options
                    .iter()
                    .filter_map(|option| {
                        lexicon
                            .best_with_context(option, &goal_verb, &context)
                            .map(|capability| rheo_reason::inquiry::Affordance {
                                option: option.clone(),
                                verb: capability.verb,
                                distance: capability.distance,
                                context: capability.context,
                                span: capability.sense,
                            })
                    })
                    .collect();
                let outcome = rheo_reason::inquiry::choose_by_affordance(
                    &goal_verb,
                    &question.options,
                    &affordances,
                );
                let expected = &item["expected"];
                if let Some(action) = expected["action"].as_str() {
                    assert!(
                        matches!(&outcome, rheo_reason::inquiry::ChoiceOutcome::Admissible{ action: found, .. } if found == &action.replace('_', " ")),
                        "{id}: expected {action}, got {outcome:?}"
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
    assert!(counts.get("indexed").is_some_and(|n| *n >= 2), "{counts:?}");
    assert!(counts.get("assign").is_some_and(|n| *n >= 3), "{counts:?}");
    assert!(counts.get("plan").is_some_and(|n| *n >= 2), "{counts:?}");
    assert!(
        counts.get("affordance").is_some_and(|n| *n >= 40),
        "{counts:?}"
    );
    assert!(counts.get("measure").is_some_and(|n| *n >= 5), "{counts:?}");
    assert!(
        counts.get("deduction").is_some_and(|n| *n >= 7),
        "{counts:?}"
    );
    assert!(
        counts.get("epistemic").is_some_and(|n| *n >= 6),
        "{counts:?}"
    );
    assert!(
        counts.get("linguistic").is_some_and(|n| *n >= 10),
        "{counts:?}"
    );
    assert!(counts.get("science").is_some_and(|n| *n >= 9), "{counts:?}");
    assert!(
        counts.get("relational").is_some_and(|n| *n >= 6),
        "{counts:?}"
    );
    assert!(
        counts.get("attribution").is_some_and(|n| *n >= 6),
        "{counts:?}"
    );
}
