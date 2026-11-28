//! Assemble a runnable program from a plan.
//!
//! The assembler is a **composition**, not a generator with a game branch. It
//! takes the plan's components, obtains the value parts from the existing laws
//! (`project_prose` + `synth_with`), obtains the effect parts from declared
//! templates, and joins them. A component it cannot discharge refuses by name,
//! and so does a family it does not build.
//!
//! The first family is *grid-body*: a board, a wrapping one-cell motion, a
//! spawn kept off the body, a body that grows, a key map, a score, a render,
//! and a tick loop. Snake is an instance; Tetris and Pac-Man need new
//! components, not a new path.

use crate::program_plan::{ComponentKind, ProgramPlan, Realization};
use std::collections::BTreeMap;

/// A generated program: its files, and the provenance of each part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedProgram {
    pub files: Vec<(String, String)>,
    /// Parts discharged by a named law.
    pub derived: Vec<String>,
    /// Parts discharged by a declared template.
    pub templated: Vec<String>,
}

impl GeneratedProgram {
    pub fn file(&self, path: &str) -> Option<&str> {
        self.files
            .iter()
            .find(|(name, _)| name == path)
            .map(|(_, source)| source.as_str())
    }
}

/// The components the grid-body assembler knows how to compose.
const GRID_BODY: &[ComponentKind] = &[
    ComponentKind::Board,
    ComponentKind::Motion,
    ComponentKind::Spawn,
    ComponentKind::Growth,
    ComponentKind::Input,
    ComponentKind::Score,
    ComponentKind::Render,
    ComponentKind::Loop,
];

/// Build the program the plan describes.
pub fn assemble(plan: &ProgramPlan, request: &str) -> Result<GeneratedProgram, String> {
    // 1. Every component must be realized.
    for component in &plan.components {
        if let Realization::Missing(reason) = &component.realization {
            return Err(format!(
                "the plan is not buildable: `{}` is missing ({reason})",
                component.kind.label()
            ));
        }
    }
    // The component set selects the family, never the game's name.
    if plan
        .components
        .iter()
        .any(|component| component.kind == ComponentKind::Adversary)
    {
        return assemble_maze(plan, request);
    }
    if plan
        .components
        .iter()
        .any(|component| component.kind == ComponentKind::Clear)
    {
        return assemble_falling(plan, request);
    }
    // 2. The grid-body family.
    for component in &plan.components {
        if !GRID_BODY.contains(&component.kind) {
            return Err(format!(
                "the grid-body assembler does not build `{}`",
                component.kind.label()
            ));
        }
    }
    let motion = plan
        .components
        .iter()
        .find(|component| component.kind == ComponentKind::Motion)
        .ok_or("the plan has no motion component")?;
    if motion.realization != Realization::Derived("conditional chain") {
        return Err(format!(
            "the motion `{}` is not the declared wrap law",
            motion.realization.label()
        ));
    }

    // 3. The roles every grid-body program binds.
    let mut bindings = BTreeMap::new();
    let width = plan.width.to_string();
    let height = plan.height.to_string();
    for (hole, value) in [
        ("state", "game"),
        ("state_ty", "Game"),
        ("point", "(i32, i32)"),
        ("body", "snake"),
        ("spawn", "food"),
        ("spawn_fn", "food_at"),
        ("step", "step"),
        ("delta", "delta"),
        ("advance", "advance"),
        ("score", "score_for"),
        ("render", "render"),
        ("wrap", "wrap"),
        ("width", width.as_str()),
        ("height", height.as_str()),
        ("cx", &format!("{}", plan.width / 2)),
        ("cy", &format!("{}", plan.height / 2)),
        ("multiplier", "6364136223846793005"),
        ("increment", "1442695040888963407"),
        ("demo_var", "RHEO_DEMO"),
        ("demo_frames", "3"),
        ("tick_ms", "120"),
        ("controls", "wasd/hjkl move, q quits"),
        ("spawn_glyph", "*"),
        ("head_glyph", "@"),
        ("body_glyph", "o"),
        ("empty_glyph", "."),
        ("score_step", &plan.score_step.to_string()),
        ("up", "b'w' | b'k'"),
        ("down", "b's' | b'j'"),
        ("left", "b'a' | b'h'"),
        ("right", "b'd' | b'l'"),
    ] {
        bindings.insert(hole, value.to_string());
    }

    // 3. The state shape, then the derived parts from the laws.
    let mut templated = vec!["grid_state".to_string()];
    let mut main_source = bind("grid_state", &bindings)?;
    main_source.push_str("\n\n");
    let mut derived = Vec::new();
    main_source.push_str(&derived_function(
        "returns `limit - 1` when `value < 0`; returns `0` when `value >= limit`; otherwise `value`.",
        "fn wrap(value: i32, limit: i32) -> i32",
        &mut derived,
    )?);
    main_source.push_str(&derived_function(
        "inserts `head` at the front of `snake`; drops the last `snake` element when `grow` is false.",
        "fn advance(snake: &mut Vec<(i32, i32)>, head: (i32, i32), grow: bool)",
        &mut derived,
    )?);
    main_source.push_str(&derived_function(
        &format!("returns `eaten * {}`", plan.score_step),
        "fn score_for(eaten: i64) -> i64",
        &mut derived,
    )?);

    // 4. The effect parts are declared templates.
    let mut template_source = String::new();
    for name in [
        "grid_step",
        "input_delta",
        "prng_not_on_entity",
        "terminal_render",
        "tick_loop",
        "grid_contract_tests",
    ] {
        let text = bind(name, &bindings)?;
        templated.push(name.to_string());
        template_source.push_str(&text);
        template_source.push_str("\n\n");
    }

    let mut source = format!(
        "//! Generated by rheo from: {request}\n//!\n\
         //! The value parts are the laws' output; the effects are declared\n\
         //! templates. Do not edit by hand: regenerate, or fix the law.\n\n\
         use std::io::{{Read, Write}};\n\n"
    );
    source.push_str(main_source.trim_end());
    source.push_str("\n\n");
    source.push_str(template_source.trim_end());
    source.push('\n');

    let cargo = format!(
        "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
         [[bin]]\nname = \"{}\"\npath = \"src/main.rs\"\n\n\
         [workspace]\n",
        binary_name(&plan.name),
        binary_name(&plan.name)
    );
    Ok(GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            ("src/main.rs".to_string(), source),
        ],
        derived,
        templated,
    })
}

/// The maze family: walls, pellets, a player, and a chasing adversary. The
/// level is a declared maze template, so the game is the components.
fn assemble_maze(plan: &ProgramPlan, request: &str) -> Result<GeneratedProgram, String> {
    fn realized(plan: &ProgramPlan, kind: ComponentKind, name: &str) -> bool {
        plan.components.iter().any(|component| {
            component.kind == kind
                && matches!(&component.realization, Realization::Template(template) if *template == name)
        })
    }
    for (kind, name) in [
        (ComponentKind::Motion, "maze_step"),
        (ComponentKind::Spawn, "scatter_pellets"),
        (ComponentKind::Collision, "pellet_collect"),
        (ComponentKind::Adversary, "chase_step"),
        (ComponentKind::Render, "maze_render"),
        (ComponentKind::Loop, "maze_loop"),
    ] {
        if !realized(plan, kind, name) {
            return Err(format!(
                "the maze family needs `{}` from `{name}`",
                kind.label()
            ));
        }
    }

    let mut bindings = BTreeMap::new();
    for (hole, value) in [
        ("state", "game"),
        ("state_ty", "Game"),
        ("width", plan.width.to_string().as_str()),
        ("height", plan.height.to_string().as_str()),
        ("spawn", "scatter"),
        ("ghosts_start", "ghosts_start"),
        ("ghost_count", "4"),
        ("step", "step"),
        ("chase", "chase"),
        ("collect", "collect"),
        ("contact", "contact"),
        ("render", "render"),
        ("score", "score_for"),
        ("demo_var", "RHEO_DEMO"),
        ("demo_frames", "3"),
        ("tick_ms", "250"),
        ("controls", "arrows or wasd move, q quits"),
        ("score_step", plan.score_step.to_string().as_str()),
    ] {
        bindings.insert(hole, value.to_string());
    }

    let mut derived = Vec::new();
    let mut source = format!(
        "//! Generated by rheo from: {request}\n//!\n\
         //! The value parts are the laws' output; the effects are declared\n\
         //! templates. Do not edit by hand: regenerate, or fix the law.\n\n\
         use std::io::{{Read, Write}};\n\n"
    );
    source.push_str(&bind("maze_state", &bindings)?);
    source.push_str("\n\n");
    source.push_str(&derived_function(
        &format!("returns `cleared * {}`", plan.score_step),
        "fn score_for(cleared: i64) -> i64",
        &mut derived,
    )?);

    let mut templated = vec!["maze_state".to_string()];
    for name in [
        "maze_walls",
        "maze_step",
        "scatter_pellets",
        "chase_step",
        "pellet_collect",
        "adversary_contact",
        "maze_render",
        "maze_loop",
        "maze_contract_tests",
    ] {
        source.push_str(&bind(name, &bindings)?);
        source.push_str("\n\n");
        templated.push(name.to_string());
    }

    let binary = binary_name(&plan.name);
    let cargo = format!(
        "[package]\nname = \"{binary}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
         [[bin]]\nname = \"{binary}\"\npath = \"src/main.rs\"\n\n\
         [workspace]\n"
    );
    Ok(GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            ("src/main.rs".to_string(), source),
        ],
        derived,
        templated,
    })
}

/// The falling-block family: a cell grid, a piece that falls, locks, and
/// clears full rows. Every part is a declared template or a law.
fn assemble_falling(plan: &ProgramPlan, request: &str) -> Result<GeneratedProgram, String> {
    fn realized(plan: &ProgramPlan, kind: ComponentKind, name: &str) -> bool {
        plan.components.iter().any(|component| {
            component.kind == kind
                && matches!(&component.realization, Realization::Template(template) if *template == name)
        })
    }
    for (kind, name) in [
        (ComponentKind::Motion, "gravity_step"),
        (ComponentKind::Spawn, "piece_spawn"),
        (ComponentKind::Clear, "line_clear"),
        (ComponentKind::Render, "falling_render"),
        (ComponentKind::Loop, "falling_loop"),
    ] {
        if !realized(plan, kind, name) {
            return Err(format!(
                "the falling family needs `{}` from `{name}`",
                kind.label()
            ));
        }
    }

    let mut bindings = BTreeMap::new();
    for (hole, value) in [
        ("state", "game"),
        ("state_ty", "Game"),
        ("width", plan.width.to_string().as_str()),
        ("height", plan.height.to_string().as_str()),
        ("kinds", "5"),
        ("multiplier", "6364136223846793005"),
        ("increment", "1442695040888963407"),
        ("spawn", "spawn"),
        ("step", "step"),
        ("lock", "lock"),
        ("clear", "clear_lines"),
        ("score", "score_for"),
        ("render", "render"),
        ("demo_var", "RHEO_DEMO"),
        ("demo_frames", "3"),
        ("tick_ms", "400"),
        ("controls", "arrows or h/l move, k rotate, j drop, q quits"),
        ("score_step", plan.score_step.to_string().as_str()),
    ] {
        bindings.insert(hole, value.to_string());
    }

    let mut derived = Vec::new();
    let mut source = format!(
        "//! Generated by rheo from: {request}\n//!\n\
         //! The value parts are the laws' output; the effects are declared\n\
         //! templates. Do not edit by hand: regenerate, or fix the law.\n\n\
         use std::io::{{Read, Write}};\n\n"
    );
    source.push_str(&bind("falling_state", &bindings)?);
    source.push_str("\n\n");
    source.push_str(&derived_function(
        &format!("returns `cleared * {}`", plan.score_step),
        "fn score_for(cleared: i64) -> i64",
        &mut derived,
    )?);

    let mut templated = vec!["falling_state".to_string()];
    for name in [
        "falling_shape",
        "piece_spawn",
        "gravity_step",
        "piece_lock",
        "line_clear",
        "falling_render",
        "falling_loop",
        "falling_contract_tests",
    ] {
        source.push_str(&bind(name, &bindings)?);
        source.push_str("\n\n");
        templated.push(name.to_string());
    }

    let binary = binary_name(&plan.name);
    let cargo = format!(
        "[package]\nname = \"{binary}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
         [[bin]]\nname = \"{binary}\"\npath = \"src/main.rs\"\n\n\
         [workspace]\n"
    );
    Ok(GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), cargo),
            ("src/main.rs".to_string(), source),
        ],
        derived,
        templated,
    })
}

/// Bind one template from the plan's role map: only its own holes.
fn bind(name: &str, bindings: &BTreeMap<&'static str, String>) -> Result<String, String> {
    let template =
        crate::template::get(name).ok_or_else(|| format!("no declared template `{name}`"))?;
    let subset: BTreeMap<&str, String> = template
        .params
        .iter()
        .filter_map(|param| bindings.get(param).map(|value| (*param, value.clone())))
        .collect();
    crate::template::instantiate(name, &subset)
}

/// One derived function: a prose mechanism and the declared signature.
fn derived_function(
    prose: &str,
    signature: &str,
    derived: &mut Vec<String>,
) -> Result<String, String> {
    let spec = crate::spec::project_prose("assembled", prose)?;
    let made = crate::spec::synth_with(&spec, Some(signature))?;
    derived.push(made.name.clone());
    let mut source = made.source;
    source.push('\n');
    Ok(source)
}

/// A crate and binary name from the plan's own noun.
fn binary_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ch.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "program".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program_plan::ProgramComponent;

    fn snake_plan() -> ProgramPlan {
        crate::program_plan::plan_program(
            "a 30x15 snake that wraps, eats food, grows, keeps score, wasd controls",
        )
        .expect("plan")
    }

    #[test]
    fn every_part_of_a_snake_comes_from_a_law_or_a_template() {
        let plan = snake_plan();
        let program = assemble(&plan, "a 30x15 snake").expect("assemble");
        assert_eq!(program.derived, vec!["wrap", "advance", "score_for"]);
        assert!(program.templated.iter().any(|name| name == "tick_loop"));
        let source = program.file("src/main.rs").expect("main");
        for part in [
            "fn wrap(value: i32, limit: i32) -> i32",
            "fn advance(snake: &mut Vec<(i32, i32)>",
            "fn score_for(eaten: i64) -> i64",
            "fn step(head: (i32, i32)",
            "fn delta(key: u8) -> Option<(i32, i32)>",
            "fn food_at(seed: &mut u64",
            "fn render(game: &Game)",
            "fn main()",
        ] {
            assert!(source.contains(part), "missing `{part}` in:\n{source}");
        }
        assert!(program.file("Cargo.toml").is_some());
    }

    #[test]
    fn a_plan_with_a_missing_part_refuses_and_names_it() {
        let mut plan = snake_plan();
        for component in &mut plan.components {
            if component.kind == ComponentKind::Render {
                component.realization = Realization::Missing("template `terminal_render`".into());
            }
        }
        let reason = assemble(&plan, "x").expect_err("missing");
        assert!(reason.contains("render"), "{reason}");
    }

    #[test]
    fn a_component_outside_the_family_refuses_by_name() {
        let mut plan = snake_plan();
        plan.components.push(ProgramComponent {
            kind: ComponentKind::Collision,
            obligation: "a contact".to_string(),
            realization: Realization::Derived("contact"),
            params: Vec::new(),
        });
        let reason = assemble(&plan, "x").expect_err("collision");
        assert!(reason.contains("collision"), "{reason}");
    }
}
