//! Core learned form concepts over `ProgramPlan`.
//!
//! A form is the highest abstraction shared by a family of programs. It is
//! matched from component kinds and obligations — never from template names,
//! product names, or one game's vocabulary. `maze` refines `game_loop`; any
//! game loop without maze obligations still matches the parent concept.

use crate::program_plan::{ComponentKind, ProgramComponent, ProgramPlan, Realization};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormRequirement {
    pub slot: &'static str,
    pub kind: ComponentKind,
    pub obligation_contains: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormSpec {
    pub name: &'static str,
    pub parent: Option<&'static str>,
    pub requirements: &'static [FormRequirement],
    pub optional: &'static [FormRequirement],
    /// Canonical trace keys a conforming implementation exposes for tests.
    pub observation: &'static [&'static str],
}

#[derive(Clone, Debug, PartialEq)]
pub struct FormMatch<'a> {
    pub form: &'static FormSpec,
    pub slots: BTreeMap<&'static str, &'a ProgramComponent>,
}

impl<'a> FormMatch<'a> {
    pub fn slot(&self, name: &str) -> Option<&'a ProgramComponent> {
        self.slots.get(name).copied()
    }

    pub fn has(&self, name: &str) -> bool {
        self.slots.contains_key(name)
    }

    pub fn obligation(&self, name: &str) -> Option<&str> {
        self.slot(name).map(|component| component.obligation.as_str())
    }
}

pub static GAME_LOOP_FORM: FormSpec = FormSpec {
    name: "game_loop",
    parent: None,
    requirements: &[
        FormRequirement {
            slot: "render",
            kind: ComponentKind::Render,
            obligation_contains: "every board cell and the hud are written once per turn",
        },
        FormRequirement {
            slot: "loop",
            kind: ComponentKind::Loop,
            obligation_contains: "one turn per tick",
        },
    ],
    optional: &[
        FormRequirement { slot: "board", kind: ComponentKind::Board, obligation_contains: "" },
        FormRequirement { slot: "motion", kind: ComponentKind::Motion, obligation_contains: "" },
        FormRequirement { slot: "spawn", kind: ComponentKind::Spawn, obligation_contains: "" },
        FormRequirement { slot: "collision", kind: ComponentKind::Collision, obligation_contains: "" },
        FormRequirement { slot: "adversary", kind: ComponentKind::Adversary, obligation_contains: "" },
        FormRequirement { slot: "input", kind: ComponentKind::Input, obligation_contains: "" },
        FormRequirement { slot: "score", kind: ComponentKind::Score, obligation_contains: "" },
    ],
    observation: &["score", "over"],
};

pub static MAZE_FORM: FormSpec = FormSpec {
    name: "maze",
    parent: Some("game_loop"),
    requirements: &[
        FormRequirement {
            slot: "board",
            kind: ComponentKind::Board,
            obligation_contains: "0 <= x <",
        },
        FormRequirement {
            slot: "motion",
            kind: ComponentKind::Motion,
            obligation_contains: "moves one cell unless a wall blocks",
        },
        FormRequirement {
            slot: "collectibles",
            kind: ComponentKind::Spawn,
            obligation_contains: "collectibles fill the free cells",
        },
        FormRequirement {
            slot: "collect",
            kind: ComponentKind::Collision,
            obligation_contains: "contact removes the collectible and scores it",
        },
        FormRequirement {
            slot: "adversary",
            kind: ComponentKind::Adversary,
            obligation_contains: "adversary moves one cell per turn",
        },
        FormRequirement {
            slot: "score",
            kind: ComponentKind::Score,
            obligation_contains: "score increases by a fixed step",
        },
    ],
    optional: &[],
    observation: &["score", "over", "actor", "collectibles", "adversaries"],
};

pub static CORE_FORMS: [&FormSpec; 2] = [&MAZE_FORM, &GAME_LOOP_FORM];

pub fn form(name: &str) -> Option<&'static FormSpec> {
    CORE_FORMS.iter().copied().find(|form| form.name == name)
}

/// Match all forms whose component obligations hold, most specific first.
pub fn match_forms(plan: &ProgramPlan) -> Vec<FormMatch<'_>> {
    let mut matches = Vec::new();
    for spec in CORE_FORMS {
        let mut slots = BTreeMap::new();
        if match_one(plan, spec, &mut slots) {
            matches.push(FormMatch { form: spec, slots });
        }
    }
    matches
}

/// The highest (most specific) form matched by the plan.
pub fn highest_form(plan: &ProgramPlan) -> Option<FormMatch<'_>> {
    match_forms(plan).into_iter().next()
}

fn match_one<'a>(
    plan: &'a ProgramPlan,
    spec: &'static FormSpec,
    slots: &mut BTreeMap<&'static str, &'a ProgramComponent>,
) -> bool {
    if let Some(parent) = spec.parent
        && !form(parent).is_some_and(|parent| match_one(plan, parent, slots))
    {
        return false;
    }
    for requirement in spec.requirements {
        if !find_component(plan, requirement).is_some_and(|component| {
            slots.insert(requirement.slot, component);
            true
        }) {
            return false;
        }
    }
    for optional in spec.optional {
        if !slots.contains_key(optional.slot)
            && let Some(component) = find_component(plan, optional)
        {
            slots.insert(optional.slot, component);
        }
    }
    true
}

fn find_component<'a>(
    plan: &'a ProgramPlan,
    requirement: &FormRequirement,
) -> Option<&'a ProgramComponent> {
    plan.components.iter().find(|component| {
        component.kind == requirement.kind
            && !matches!(component.realization, Realization::Missing(_))
            && (requirement.obligation_contains.is_empty()
                || component
                    .obligation
                    .contains(requirement.obligation_contains))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program_plan::plan_program;

    #[test]
    fn a_maze_matches_the_maze_form_and_its_game_loop_parent() {
        let mut plan = plan_program(
            "a 28x31 pacman maze with pellets, ghosts, score, arrow keys and wasd",
        )
        .expect("plan");
        plan.name = "frobnicator".to_string();
        let forms = match_forms(&plan);
        assert_eq!(
            forms.iter().map(|m| m.form.name).collect::<Vec<_>>(),
            ["maze", "game_loop"]
        );
        let maze = &forms[0];
        assert_eq!(
            maze.obligation("motion"),
            Some("the player moves one cell unless a wall blocks")
        );
        assert!(maze.obligation("collectibles").is_some_and(|text| text.contains("collectibles")));
        assert!(maze.form.observation.contains(&"actor"));
        assert!(forms[1].slots.contains_key("render"));
    }

    #[test]
    fn a_non_maze_game_matches_only_the_loop_form() {
        let plan = plan_program(
            "a 30x15 snake that wraps, eats food, grows, keeps score, wasd controls",
        )
        .expect("plan");
        let forms = match_forms(&plan);
        assert_eq!(forms.len(), 1);
        assert_eq!(forms[0].form.name, "game_loop");
        assert!(forms[0].slot("render").is_some());
        assert!(forms[0].slot("loop").is_some());
    }

    #[test]
    fn form_matching_uses_obligations_not_realization_names() {
        let mut plan = plan_program(
            "a 20x20 maze with ghosts, pellets, walls, score, and arrows",
        )
        .expect("plan");
        for component in &mut plan.components {
            if !matches!(component.realization, Realization::Missing(_)) {
                component.realization = Realization::Derived("renamed-template");
            }
        }
        let forms = match_forms(&plan);
        assert_eq!(forms[0].form.name, "maze");
        plan.components
            .iter_mut()
            .find(|component| component.kind == ComponentKind::Adversary)
            .expect("adversary")
            .obligation = "renamed obligation".to_string();
        let forms = match_forms(&plan);
        assert_eq!(forms.len(), 1);
        assert_eq!(forms[0].form.name, "game_loop");
    }
}
