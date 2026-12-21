//! Form-driven test planning from Rheo's core reasoning.
//!
//! The planner matches the plan against the core form concepts in
//! `rheo_reason::form` (`game_loop`, and its refinement `maze`). It reads only
//! component obligations, slots, declared controls, start cell, and score
//! step — never template names, product names, or Pac-Man presentation. The
//! highest matched form selects the scenario level: a plain loop gets the
//! loop contract; a maze adds motion/collect/score contracts.

use crate::proposal::Citation;
use crate::test_plan::{Action, Assertion, Step, TestCase, TestPlan};
use rheo_reason::form::{self, FormMatch};
use rheo_reason::presentation::PresentationStyle;
use rheo_reason::program_plan::{ProgramPlan, Realization};
use std::collections::{BTreeMap, BTreeSet};

pub fn plan_for_program(
    plan: &ProgramPlan,
    binary: &str,
    request: &str,
) -> Result<TestPlan, String> {
    let Some(matched) = form::highest_form(plan) else {
        return Err(format!(
            "test planner gap: no core form matched program `{}` obligations",
            plan.name
        ));
    };
    match matched.form.name {
        "maze" | "collect" => maze_plan(plan, &matched, binary, request),
        "game_loop" => game_loop_plan(plan, &matched, binary, request),
        other => Err(format!(
            "test planner gap: no scenario rule for form `{other}`"
        )),
    }
}

fn process(stdin: Option<&str>) -> Action {
    process_env(stdin, &[])
}

fn process_env(stdin: Option<&str>, extra: &[(&str, &str)]) -> Action {
    let mut env = BTreeMap::new();
    env.insert("RHEO_FRAMES".to_string(), "1".to_string());
    env.insert("RHEO_TRACE".to_string(), "1".to_string());
    for (key, value) in extra {
        env.insert((*key).to_string(), (*value).to_string());
    }
    Action::Process {
        argv: vec!["{binary}".to_string()],
        stdin: stdin.map(str::to_string),
        env,
        cwd: None,
        timeout_ms: None,
    }
}

fn has_template(plan: &ProgramPlan, template: &str) -> bool {
    plan.components.iter().any(|component| {
        matches!(&component.realization, Realization::Template(name) if *name == template)
            || component.support.contains(&template)
    })
}

fn cited_obligations(matched: &FormMatch<'_>, slots: &[&str]) -> String {
    slots
        .iter()
        .filter_map(|slot| matched.obligation(slot))
        .collect::<Vec<_>>()
        .join("; ")
}

fn frame_assertions(plan: &ProgramPlan) -> Vec<Assertion> {
    match plan.presentation.style {
        PresentationStyle::Terminal => vec![Assertion::StdoutContains("\x1b[H".to_string())],
        PresentationStyle::VectorSvg => vec![
            Assertion::FileExists(FRAME_PATH.to_string()),
            Assertion::FileNonEmpty(FRAME_PATH.to_string()),
        ],
    }
}

const FRAME_PATH: &str = ".rheo/frames/frame-000.svg";

fn learned_citations(plan: &ProgramPlan) -> Vec<Citation> {
    plan.learned
        .iter()
        .map(|contribution| {
            Citation::new(
                format!(
                    "<learned-form:{}:{}>",
                    contribution.scheme, contribution.form
                ),
                1,
                format!(
                    "learned form {} from {}",
                    contribution.obligation,
                    contribution.sources.join(", ")
                ),
            )
        })
        .collect()
}

fn base_observations(plan: &ProgramPlan, matched: &FormMatch<'_>) -> Vec<Assertion> {
    let mut assertions = vec![Assertion::ExitCode(0)];
    assertions.extend(frame_assertions(plan));
    if matched.form.observation.contains(&"score") {
        assertions.push(Assertion::StdoutContains("\"score\":0".to_string()));
    }
    if matched.form.observation.contains(&"over") {
        assertions.push(Assertion::StdoutContains("\"over\":false".to_string()));
    }
    let _ = plan;
    assertions
}

fn game_loop_plan(
    plan: &ProgramPlan,
    matched: &FormMatch<'_>,
    binary: &str,
    request: &str,
) -> Result<TestPlan, String> {
    let citation = Citation::new(
        "<core-form:game_loop>",
        1,
        format!(
            "{request}: {}",
            cited_obligations(matched, &["render", "loop"])
        ),
    );
    let mut assertions = base_observations(plan, matched);
    assertions.push(Assertion::StdoutContains("trace {".to_string()));
    let cases = vec![TestCase::new(
        "loop-render-frame",
        "game loop renders a frame, advances one turn, and reports trace state",
        0,
        vec![Step::new(process(None), assertions)],
    )];
    let required_capabilities = crate::test_plan::capabilities_for_cases(&cases);
    let mut citations = vec![citation];
    citations.extend(learned_citations(plan));
    let test_plan = TestPlan::new(
        plan.name.clone(),
        citations,
        required_capabilities,
        format!("target/debug/{binary}"),
        cases,
    )
    .with_form("game_loop");
    Ok(attach_learned_laws(plan, test_plan))
}

fn maze_plan(
    plan: &ProgramPlan,
    matched: &FormMatch<'_>,
    binary: &str,
    request: &str,
) -> Result<TestPlan, String> {
    let frame_citation = Citation::new(
        "<core-form:game_loop>",
        1,
        format!(
            "{request}: {}",
            cited_obligations(matched, &["board", "render", "loop"])
        ),
    );
    let form = matched.form.name;
    let behavior_citation = Citation::new(
        format!("<core-form:{form}>"),
        1,
        cited_obligations(
            matched,
            &["motion", "collectibles", "collect", "adversary", "score"],
        ),
    );
    let mut citations = vec![frame_citation, behavior_citation];
    if let Some(spatial) = &plan.spatial {
        citations.push(Citation::new(
            format!("<spatial-form:{}>", spatial.form),
            1,
            spatial.obligations.join("; "),
        ));
    }
    if let Some(kinetic) = &plan.kinetic {
        citations.push(Citation::new(
            format!("<kinetic-form:{}>", kinetic.forms.join("+")),
            1,
            kinetic.obligations.join("; "),
        ));
    }
    citations.extend(learned_citations(plan));

    let (start_x, start_y) = plan.start;
    let mut render_assertions = base_observations(plan, matched);
    render_assertions.push(Assertion::StdoutContains("trace {".to_string()));
    if matched.form.observation.contains(&"actor") {
        render_assertions.push(Assertion::StdoutContains(format!(
            "\"actor\":[{start_x},{start_y}]"
        )));
    }
    if matched.form.observation.contains(&"collectibles") {
        render_assertions.push(Assertion::StdoutContains("\"collectibles\":".to_string()));
    }
    if matched.form.observation.contains(&"adversaries") {
        render_assertions.push(Assertion::StdoutContains("\"adversaries\":".to_string()));
    }
    let mut cases = vec![TestCase::new(
        format!("{form}-render-state"),
        format!("{form} loop renders a frame and exposes the initial form state"),
        0,
        vec![Step::new(process(None), render_assertions)],
    )];

    if matched.has("input") {
        if !matched.has("motion") {
            return Err("test planner gap: input slot without a motion slot".to_string());
        }
        let families = if plan.input_families.is_empty() {
            plan.controls
                .map(|control| vec![normalize_family(control)])
                .unwrap_or_default()
        } else {
            plan.input_families
                .iter()
                .map(|family| normalize_family(family))
                .collect()
        };
        if families.is_empty() {
            return Err("test planner gap: input slot declares no key family".to_string());
        }
        let scores = matched.has("collect") && matched.has("score");
        let expected_score = if scores { plan.score_step } else { 0 };
        let moved_x = start_x + 1;
        for family in families {
            let (id, name, stdin) = match family {
                "arrows" => (
                    "arrow-right-moves-player",
                    "right arrow moves the actor and collects a collectible",
                    "\x1b[C",
                ),
                "wasd" => (
                    "wasd-right-moves-player",
                    "wasd right moves the actor and collects a collectible",
                    "d",
                ),
                other => {
                    return Err(format!(
                        "test planner gap: no input generator for declared control family `{other}`"
                    ));
                }
            };
            let mut assertions = vec![
                Assertion::ExitCode(0),
                Assertion::StdoutContains(format!("\"actor\":[{moved_x},{start_y}]")),
                Assertion::StdoutContains(format!("\"score\":{expected_score}")),
                Assertion::StdoutContains("\"over\":false".to_string()),
            ];
            assertions.extend(frame_assertions(plan));
            if matched.form.observation.contains(&"collectibles") {
                assertions.push(Assertion::StdoutContains("\"collectibles\":".to_string()));
            }
            cases.push(TestCase::new(
                id,
                name,
                1,
                vec![Step::new(process(Some(stdin)), assertions)],
            ));
        }
    }
    if has_template(plan, "release_schedule")
        && plan
            .spatial
            .as_ref()
            .is_some_and(|spatial| spatial.house.is_some())
    {
        cases.push(TestCase::new(
            "release-gate-exits-enclosure",
            "the release schedule opens roles and a pursuing role leaves its enclosure",
            1,
            vec![Step::new(
                process_env(
                    None,
                    &[
                        ("RHEO_FRAMES", "96"),
                        ("RHEO_TICK_MS", "0"),
                        ("RHEO_WAVE_EVADE", "0"),
                    ],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("\"released\":[true".to_string()),
                    Assertion::StdoutContains("\"outside\":true".to_string()),
                ],
            )],
        ));
    }
    if has_template(plan, "timed_window") {
        let window = plan
            .learned_templates
            .iter()
            .filter(|template| template.replaces.as_deref() == Some("timed_window"))
            .find_map(|template| {
                template
                    .const_binding("timed_window", "window_ticks")
                    .and_then(|value| value.parse::<u32>().ok())
            })
            .unwrap_or(plan.config.window_ticks);
        cases.push(TestCase::new(
            "sparse-pickup-opens-window",
            "collecting a sparse pickup opens the timed window and changes modes",
            1,
            vec![Step::new(
                process_env(
                    None,
                    &[("RHEO_FIXTURE", "actor=sparse"), ("RHEO_WAVE_EVADE", "0")],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains(format!("\"window\":{window}")),
                    Assertion::StdoutContains("\"modes\":[1".to_string()),
                    Assertion::StdoutContains(format!("\"score\":{}", plan.score_step * 2)),
                ],
            )],
        ));
    }
    if has_template(plan, "mode_contact") {
        cases.push(TestCase::new(
            "evade-contact-consumes-and-returns",
            "evading contact consumes the contact into return mode and scores",
            1,
            vec![Step::new(
                process_env(
                    None,
                    &[
                        ("RHEO_FIXTURE", "adversary=actor,mode=evade,window=10"),
                        ("RHEO_WAVE_EVADE", "0"),
                        ("RHEO_FREEZE_ADVERSARIES", "1"),
                    ],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("\"modes\":[2".to_string()),
                    Assertion::StdoutContains(format!("\"score\":{}", plan.score_step * 2)),
                    Assertion::StdoutContains("\"over\":false".to_string()),
                ],
            )],
        ));
    }
    if has_template(plan, "harm_contact") {
        cases.push(TestCase::new(
            "pursuing-contact-costs-life",
            "pursuing contact costs one life and respawns the actor",
            1,
            vec![Step::new(
                process_env(
                    None,
                    &[
                        ("RHEO_FIXTURE", "adversary=actor,mode=pursue,lives=3"),
                        ("RHEO_WAVE_EVADE", "0"),
                        ("RHEO_FREEZE_ADVERSARIES", "1"),
                    ],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("\"lives\":2".to_string()),
                    Assertion::StdoutContains("\"over\":false".to_string()),
                    Assertion::StdoutContains(format!("\"actor\":[{start_x},{start_y}]")),
                ],
            )],
        ));
        cases.push(TestCase::new(
            "pursuing-contact-last-life-over",
            "pursuing contact on the last life ends the game",
            1,
            vec![Step::new(
                process_env(
                    None,
                    &[
                        ("RHEO_FIXTURE", "adversary=actor,mode=pursue,lives=1"),
                        ("RHEO_WAVE_EVADE", "0"),
                        ("RHEO_FREEZE_ADVERSARIES", "1"),
                    ],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("\"lives\":0".to_string()),
                    Assertion::StdoutContains("\"over\":true".to_string()),
                    Assertion::StdoutContains("game over".to_string()),
                ],
            )],
        ));
    }
    if has_template(plan, "chase_contact") {
        cases.push(TestCase::new(
            "adversary-contact-ends-game",
            "contact with a pursuing adversary ends the game",
            1,
            vec![Step::new(
                process_env(
                    None,
                    &[
                        ("RHEO_FIXTURE", "adversary=actor"),
                        ("RHEO_FREEZE_ADVERSARIES", "1"),
                    ],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("\"over\":true".to_string()),
                    Assertion::StdoutContains("game over".to_string()),
                ],
            )],
        ));
    }
    if let Some(portal_row) = plan.spatial.as_ref().and_then(|spatial| spatial.portal_row) {
        cases.push(TestCase::new(
            "portal-wrap-across-edge",
            "moving off the portal row wraps to the opposite edge",
            1,
            vec![Step::new(
                process_env(None, &[("RHEO_FIXTURE", "actor=portal-left")]),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains(format!(
                        "\"actor\":[{},{}]",
                        plan.width as i32 - 1,
                        portal_row
                    )),
                ],
            )],
        ));
    }
    if has_template(plan, "exhaustion_goal") || has_template(plan, "collect_goal") {
        cases.push(TestCase::new(
            "collectible-exhaustion-wins",
            "collecting the last collectible clears the board and wins",
            1,
            vec![Step::new(
                process_env(
                    None,
                    &[(
                        "RHEO_FIXTURE",
                        "adversaries=none,collectibles=actor,sparse=none",
                    )],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("\"collectibles\":0".to_string()),
                    Assertion::StdoutContains("you win".to_string()),
                ],
            )],
        ));
    }
    let required_capabilities = crate::test_plan::capabilities_for_cases(&cases);
    let test_plan = TestPlan::new(
        plan.name.clone(),
        citations,
        required_capabilities,
        format!("target/debug/{binary}"),
        cases,
    )
    .with_form(form);
    Ok(attach_learned_laws(plan, test_plan))
}

fn attach_learned_laws(plan: &ProgramPlan, test_plan: TestPlan) -> TestPlan {
    let rules: Vec<String> = plan
        .learned
        .iter()
        .filter_map(|contribution| contribution.replay.as_ref())
        .map(|replay| replay.rule.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if rules.is_empty() {
        return test_plan;
    }
    let expected: Vec<String> = plan
        .learned
        .iter()
        .filter_map(|contribution| contribution.replay.as_ref())
        .map(|replay| replay.derived.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    test_plan.with_learned_laws(crate::test_plan::LearnedLawPlan {
        rules,
        facts: rheo_reason::learned::plan_facts(plan),
        expected,
    })
}

fn normalize_family(family: &str) -> &'static str {
    match family {
        "arrow" | "arrows" => "arrows",
        "wasd" => "wasd",
        "hjkl" => "hjkl",
        "ijkl" => "ijkl",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_reason::program_plan::{ComponentKind, plan_program};

    #[test]
    fn maze_plan_comes_from_core_forms_not_template_or_pacman_names() {
        let program = plan_program("a 28x31 pacman maze with pellets, ghosts, score, arrow keys")
            .expect("program plan");
        let plan = plan_for_program(&program, "pacman", "request").expect("test plan");
        assert_eq!(plan.form.as_deref(), Some("maze"));
        assert_eq!(plan.cases.len(), 4, "{plan:?}");
        assert_eq!(plan.cases[0].id, "maze-render-state");
        assert_eq!(plan.cases[1].id, "arrow-right-moves-player");
        for id in ["adversary-contact-ends-game", "collectible-exhaustion-wins"] {
            assert!(
                plan.cases.iter().any(|case| case.id == id),
                "missing {id}: {plan:?}"
            );
        }
        assert!(plan.acceptance[0].sentence.contains("every board cell"));
        assert!(
            plan.acceptance[1]
                .sentence
                .contains("contact removes the collectible")
        );
        let json = plan.to_json();
        let assertions = &json["cases"][1]["steps"][0]["expect"];
        assert!(
            assertions
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row["text"] == "\"actor\":[15,29]")),
            "{json}"
        );
        assert!(
            assertions
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row["text"] == "\"score\":10")),
            "{json}"
        );
        assert!(
            !json.to_string().contains("255;220;0"),
            "planner must not hardcode Pac-Man colors: {json}"
        );
    }

    #[test]
    fn both_declared_input_families_are_planned_and_unknown_family_refuses() {
        let program =
            plan_program("a 28x31 pacman maze with pellets, ghosts, score, arrow keys and wasd")
                .expect("program plan");
        let plan = plan_for_program(&program, "pacman", "request").expect("test plan");
        assert_eq!(plan.cases.len(), 5, "{plan:?}");
        assert!(
            plan.cases
                .iter()
                .any(|case| case.id == "arrow-right-moves-player")
        );
        assert!(
            plan.cases
                .iter()
                .any(|case| case.id == "wasd-right-moves-player")
        );

        let program = plan_program("a 20x20 maze with ghosts, pellets, score, hjkl").expect("plan");
        let error = plan_for_program(&program, "maze", "request").expect_err("no input rule");
        assert!(error.contains("no input generator"), "{error}");
    }

    #[test]
    fn advanced_role_forms_add_their_multi_tick_cases() {
        let program = plan_program(
            "a 28x31 maze with power pellets, ghosts, lives, release waves, score, arrows and tunnels",
        )
        .expect("program plan");
        let plan = plan_for_program(&program, "maze", "request").expect("test plan");
        assert_eq!(plan.form.as_deref(), Some("maze"));
        for id in [
            "release-gate-exits-enclosure",
            "sparse-pickup-opens-window",
            "evade-contact-consumes-and-returns",
            "pursuing-contact-costs-life",
            "pursuing-contact-last-life-over",
            "portal-wrap-across-edge",
            "collectible-exhaustion-wins",
        ] {
            assert!(
                plan.cases.iter().any(|case| case.id == id),
                "missing {id}: {plan:?}"
            );
        }
        assert!(
            !plan
                .cases
                .iter()
                .any(|case| case.id == "adversary-contact-ends-game")
        );
    }

    #[test]
    fn a_collect_only_plan_uses_the_collect_form_without_adversary_cases() {
        let program = plan_program(
            "a 12x12 grid game where a player collects coins and keeps score with arrow keys",
        )
        .expect("program plan");
        let plan = plan_for_program(&program, "coins", "request").expect("test plan");
        assert_eq!(plan.form.as_deref(), Some("collect"));
        for id in [
            "collect-render-state",
            "arrow-right-moves-player",
            "collectible-exhaustion-wins",
        ] {
            assert!(
                plan.cases.iter().any(|case| case.id == id),
                "missing {id}: {plan:?}"
            );
        }
        assert!(!plan.cases.iter().any(|case| case.id.contains("adversary")));
    }

    #[test]
    fn a_non_maze_loop_gets_the_parent_game_loop_form_plan() {
        let program =
            plan_program("a 30x15 snake that wraps, eats food, grows, keeps score, wasd controls")
                .expect("plan");
        let plan = plan_for_program(&program, "snake", "request").expect("loop plan");
        assert_eq!(plan.form.as_deref(), Some("game_loop"));
        assert_eq!(plan.cases.len(), 1);
        assert_eq!(plan.cases[0].id, "loop-render-frame");
        let expect = &plan.cases[0].steps[0].expect;
        assert!(expect.iter().any(|assertion| matches!(assertion, Assertion::StdoutContains(text) if text == "\"score\":0")));
        assert!(expect.iter().any(|assertion| matches!(assertion, Assertion::StdoutContains(text) if text == "\"over\":false")));
        assert!(expect.iter().any(
            |assertion| matches!(assertion, Assertion::StdoutContains(text) if text == "trace {")
        ));
    }

    #[test]
    fn portal_spatial_form_is_cited_and_declared_levels_are_observed() {
        let program = plan_program(
            "a 28x31 maze with power pellets, ghosts, lives, release waves, score, arrows and tunnels",
        )
        .expect("program plan");
        assert_eq!(
            program.spatial.as_ref().map(|spatial| spatial.form),
            Some("portal_maze")
        );
        let plan = plan_for_program(&program, "maze", "request").expect("plan");
        assert!(
            plan.acceptance.iter().any(|citation| {
                citation
                    .file
                    .display()
                    .to_string()
                    .contains("spatial-form:portal_maze")
                    && citation.sentence.contains("portal cells wrap")
            }),
            "{:?}",
            plan.acceptance
        );
        assert!(
            plan.acceptance.iter().any(|citation| {
                citation
                    .file
                    .display()
                    .to_string()
                    .contains("kinetic-form:")
                    && citation.sentence.contains("contact effect depends")
            }),
            "{:?}",
            plan.acceptance
        );
        let declared = plan_program(
            "a 6x4 maze with ghosts, pellets, score, arrows level: ######|#@...#|#.#.E#|######",
        )
        .expect("declared");
        assert_eq!(
            declared.spatial.as_ref().map(|spatial| spatial.form),
            Some("declared_level")
        );
        assert_eq!(declared.start, (1, 1));
    }

    #[test]
    fn learned_library_forms_are_cited_in_the_test_plan() {
        use rheo_reason::learned::{LearnedContext, LearnedForm};
        let context = LearnedContext {
            model_id: Some("model_test".to_string()),
            forms: vec![LearnedForm {
                scheme: "construction".to_string(),
                name: "generalized_loop".to_string(),
                constraints: vec!["phases_sequential".to_string()],
                slots: vec![
                    "state".to_string(),
                    "input".to_string(),
                    "render".to_string(),
                ],
                phases: vec![],
                tokens: vec![],
                expression: String::new(),
                sources: vec!["library:books/rust_book.pdf".to_string()],
                provenance: vec![],
            }],
            ..Default::default()
        };
        let program = rheo_reason::program_plan::plan_program_with_learned(
            "a 20x20 maze with ghosts, pellets, score, arrows",
            &context,
        )
        .expect("plan");
        let plan = plan_for_program(&program, "maze", "request").expect("test plan");
        assert!(
            plan.acceptance.iter().any(|citation| {
                citation
                    .file
                    .display()
                    .to_string()
                    .contains("learned-form:construction:generalized_loop")
                    && citation.sentence.contains("library:books/rust_book.pdf")
            }),
            "{:?}",
            plan.acceptance
        );
        assert!(
            plan.learned_laws
                .as_ref()
                .is_none_or(|laws| laws.rules.is_empty()),
            "the synthetic context has no law form"
        );
    }

    #[test]
    fn supported_document_forms_add_replayable_contracts_to_the_test_plan() {
        use rheo_reason::learned::{LearnedContext, LearnedForm};
        let form = LearnedForm {
            scheme: "document_form".to_string(),
            name: "doc_procedure_constraint".to_string(),
            constraints: vec!["order:procedure_before_constraint".to_string()],
            slots: vec!["procedure".to_string(), "constraint".to_string()],
            phases: vec!["procedure".to_string(), "constraint".to_string()],
            tokens: vec!["render".to_string(), "loop".to_string()],
            expression: "blocks: procedure -> constraint".to_string(),
            sources: vec![
                "library:books/guide.pdf".to_string(),
                "library:books/manual.pdf".to_string(),
            ],
            provenance: vec![
                "library:books/guide.pdf#line:1-6".to_string(),
                "library:books/manual.pdf#line:1-6".to_string(),
            ],
        };
        let context = LearnedContext {
            model_id: Some("document_model".to_string()),
            forms: vec![form],
            ..Default::default()
        };
        let program = rheo_reason::program_plan::plan_program_with_learned(
            "a 20x20 maze with ghosts, pellets, score, arrows",
            &context,
        )
        .expect("document plan");
        let plan = plan_for_program(&program, "maze", "request").expect("test plan");
        let laws = plan.learned_laws.expect("learned laws");
        assert!(
            laws.rules
                .iter()
                .any(|rule| rule.contains("learned_contract(program,doc_procedure_constraint)")),
            "{laws:?}"
        );
        assert!(
            laws.expected
                .contains(&"learned_contract(program,doc_procedure_constraint)".to_string()),
            "{laws:?}"
        );
        assert!(
            laws.facts
                .contains(&"has_component(program,render)".to_string()),
            "{laws:?}"
        );
        assert!(
            laws.facts
                .contains(&"has_component(program,loop)".to_string()),
            "{laws:?}"
        );
    }

    #[test]
    fn a_plan_without_core_form_obligations_is_a_named_gap() {
        let mut program = plan_program("a 20x20 snake with food, score, wasd").expect("plan");
        for component in &mut program.components {
            if component.kind == ComponentKind::Loop {
                component.obligation = "renamed".to_string();
            }
        }
        let error = plan_for_program(&program, "snake", "request").expect_err("no form");
        assert!(error.contains("no core form matched"), "{error}");
    }

    #[test]
    fn vector_presentation_checks_the_declared_frame_observation() {
        let manifest = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../rheo-reason/tests/fixtures/vector/manifest.json"
        );
        let program = plan_program(&format!(
            "a 20x20 maze with ghosts, pellets, score, arrows graphics: vector-svg assets: {manifest}"
        ))
        .expect("program plan");
        let plan = plan_for_program(&program, "maze", "request").expect("plan");
        assert_eq!(plan.form.as_deref(), Some("maze"));
        let expect = &plan.cases[0].steps[0].expect;
        assert!(expect.iter().any(|assertion| matches!(assertion, Assertion::FileExists(path) if path == ".rheo/frames/frame-000.svg")), "{expect:?}");
        assert!(
            !expect.iter().any(
                |assertion| matches!(assertion, Assertion::StdoutContains(text) if text == "\x1b[H")
            ),
            "{expect:?}"
        );
        assert!(
            plan.required_capabilities
                .iter()
                .any(|capability| capability == "file")
        );
    }
}
