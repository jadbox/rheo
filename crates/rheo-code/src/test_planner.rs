//! Component-driven test planning from Rheo's `ProgramPlan` reasoning.
//!
//! The planner does not re-parse the request or hardcode a product name. It
//! reads the same components, obligations, realizations, controls, start cell,
//! and score step that the assembler consumes, and turns each covered
//! obligation into a typed case.

use crate::proposal::Citation;
use crate::test_plan::{Action, Assertion, Step, TestCase, TestPlan};
use rheo_reason::program_plan::{ComponentKind, ProgramPlan, Realization};
use std::collections::BTreeMap;

pub fn plan_for_program(
    plan: &ProgramPlan,
    binary: &str,
    request: &str,
) -> Result<TestPlan, String> {
    let render = component(plan, ComponentKind::Render)
        .ok_or("test planner gap: program plan has no render component")?;
    let loop_component = component(plan, ComponentKind::Loop)
        .ok_or("test planner gap: program plan has no loop component")?;
    let render_template = template_name(&render.realization);
    let loop_template = template_name(&loop_component.realization);
    match (render_template, loop_template) {
        (Some("maze_render"), Some("maze_loop")) => maze_plan(plan, binary, request),
        (render, loop_name) => Err(format!(
            "test planner gap: no scenario rule for render `{render:?}` / loop `{loop_name:?}`"
        )),
    }
}

fn component(plan: &ProgramPlan, kind: ComponentKind) -> Option<&rheo_reason::program_plan::ProgramComponent> {
    plan.components.iter().find(|component| component.kind == kind)
}

fn template_name(realization: &Realization) -> Option<&'static str> {
    match realization {
        Realization::Template(name) => Some(*name),
        _ => None,
    }
}

fn maze_plan(plan: &ProgramPlan, binary: &str, request: &str) -> Result<TestPlan, String> {
    let board = component(plan, ComponentKind::Board)
        .ok_or("test planner gap: maze plan has no board component")?;
    let render = component(plan, ComponentKind::Render)
        .ok_or("test planner gap: maze plan has no render component")?;
    let loop_component = component(plan, ComponentKind::Loop)
        .ok_or("test planner gap: maze plan has no loop component")?;
    let motion = component(plan, ComponentKind::Motion);
    let input = component(plan, ComponentKind::Input);
    let spawn = component(plan, ComponentKind::Spawn);
    let collision = component(plan, ComponentKind::Collision);
    let score = component(plan, ComponentKind::Score);

    if board.obligation.contains("0 <= x <") && board.obligation.contains("0 <= y <") {
        // The board obligation is cited by the render/start case below.
    } else {
        return Err(format!(
            "test planner gap: board obligation is not a bounded grid: {}",
            board.obligation
        ));
    }

    let process = |stdin: Option<&str>| {
        let mut env = BTreeMap::new();
        env.insert("RHEO_FRAMES".to_string(), "1".to_string());
        env.insert("RHEO_TRACE".to_string(), "1".to_string());
        Action::Process {
            argv: vec!["{binary}".to_string()],
            stdin: stdin.map(str::to_string),
            env,
            cwd: None,
            timeout_ms: None,
        }
    };

    let (start_x, start_y) = plan.start;
    let mut citations = Vec::new();
    let render_citation = Citation::new(
        "<program-plan>",
        1,
        format!(
            "{}; {}; {}",
            board.obligation, render.obligation, loop_component.obligation
        ),
    );
    let render_index = citations.len();
    citations.push(render_citation);

    let render_case = TestCase::new(
        "render-pacman-hud",
        "renders a colored Pac-Man maze, ghosts, player and HUD",
        render_index,
        vec![Step::new(
            process(None),
            vec![
                Assertion::ExitCode(0),
                Assertion::StdoutContains("\x1b[38;2;33;33;246m#".to_string()),
                Assertion::StdoutContains("\x1b[1;38;2;255;220;0mC".to_string()),
                Assertion::StdoutContains("\x1b[38;2;255;0;0mM".to_string()),
                Assertion::StdoutContains("\x1b[38;2;255;255;180m.".to_string()),
                Assertion::StdoutContains("SCORE 0000".to_string()),
                Assertion::StdoutContains(format!(
                    "\"player\":[{start_x},{start_y}]"
                )),
            ],
        )],
    );

    let mut cases = vec![render_case];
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
    if input.is_some() {
        let motion = motion.ok_or("test planner gap: input component without motion")?;
        if !motion.obligation.contains("moves one cell") {
            return Err(format!(
                "test planner gap: motion obligation has no one-cell law: {}",
                motion.obligation
            ));
        }
        if families.is_empty() {
            return Err("test planner gap: input component declares no key family".to_string());
        }
        let move_citation = Citation::new(
            "<program-plan>",
            1,
            [
                input.map(|c| c.obligation.as_str()),
                Some(motion.obligation.as_str()),
                Some(render.obligation.as_str()),
                spawn.map(|c| c.obligation.as_str()),
                collision.map(|c| c.obligation.as_str()),
                score.map(|c| c.obligation.as_str()),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("; "),
        );
        let move_index = citations.len();
        citations.push(move_citation);
        let moved_x = start_x + 1;
        let scores = collision.is_some() && score.is_some();
        let expected_score = if scores { plan.score_step } else { 0 };
        for family in families {
            let (id, name, stdin) = match family {
                "arrows" => (
                    "arrow-right-moves-player",
                    "right arrow moves Pac-Man and collects a pellet",
                    "\x1b[C",
                ),
                "wasd" => (
                    "wasd-right-moves-player",
                    "wasd right moves Pac-Man and collects a pellet",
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
                Assertion::StdoutContains(format!("\"player\":[{moved_x},{start_y}]")),
                Assertion::StdoutContains(format!("\"score\":{expected_score}")),
                Assertion::StdoutContains(format!("SCORE {expected_score:04}")),
                Assertion::StdoutContains("\x1b[1;38;2;255;220;0mC".to_string()),
            ];
            if spawn.is_some() && collision.is_some() && score.is_some() {
                assertions.push(Assertion::StdoutContains("\"pellets\":".to_string()));
            }
            cases.push(TestCase::new(
                id,
                name,
                move_index,
                vec![Step::new(process(Some(stdin)), assertions)],
            ));
        }
    }
    let _ = request;
    let required_capabilities = crate::test_plan::capabilities_for_cases(&cases);
    Ok(TestPlan::new(
        plan.name.clone(),
        citations,
        required_capabilities,
        format!("target/debug/{binary}"),
        cases,
    ))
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
    use rheo_reason::program_plan::plan_program;

    #[test]
    fn plan_uses_program_plan_components_controls_and_start() {
        let program = plan_program(
            "a 28x31 pacman maze with pellets, ghosts, score, arrow keys",
        )
        .expect("program plan");
        assert_eq!(program.start, (14, 29));
        let plan = plan_for_program(&program, "pacman", "request").expect("test plan");
        assert_eq!(plan.cases.len(), 2, "{plan:?}");
        assert_eq!(plan.cases[0].id, "render-pacman-hud");
        assert_eq!(plan.cases[1].id, "arrow-right-moves-player");
        assert!(plan.acceptance[0].sentence.contains("every board cell"));
        assert!(plan.acceptance[1].sentence.contains("maps to one direction"));
        assert!(plan.cases[1].steps[0]
            .expect
            .iter()
            .any(|assertion| matches!(assertion, Assertion::StdoutContains(text) if text == "\"score\":10")));
    }

    #[test]
    fn both_declared_input_families_are_planned_and_unknown_family_refuses() {
        let program = plan_program(
            "a 28x31 pacman maze with pellets, ghosts, score, arrow keys and wasd",
        )
        .expect("program plan");
        let plan = plan_for_program(&program, "pacman", "request").expect("test plan");
        assert_eq!(plan.cases.len(), 3, "{plan:?}");
        assert!(plan.cases.iter().any(|case| case.id == "arrow-right-moves-player"));
        assert!(plan.cases.iter().any(|case| case.id == "wasd-right-moves-player"));

        let program = plan_program("a 20x20 maze with ghosts, pellets, score, hjkl") .expect("plan");
        let error = plan_for_program(&program, "maze", "request").expect_err("no input rule");
        assert!(error.contains("no input generator"), "{error}");
    }

    #[test]
    fn an_uncovered_render_template_is_a_named_gap() {
        let program = plan_program("a 20x20 snake with food, score, wasd").expect("plan");
        let error = plan_for_program(&program, "snake", "request").expect_err("no scenario");
        assert!(error.contains("no scenario rule"), "{error}");
    }
}
