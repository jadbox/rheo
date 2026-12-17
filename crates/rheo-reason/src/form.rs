//! Core learned form concepts over `ProgramPlan`.
//!
//! A form is the highest abstraction shared by a family of programs. It is
//! matched from component kinds and obligations — never from template names,
//! product names, or one game's vocabulary. `maze` and `collect` refine
//! `game_loop`; any loop without their obligations still matches the parent.

use crate::presentation::{Presentation, PresentationStyle};
use crate::program_plan::{ComponentKind, ProgramComponent, ProgramPlan, Realization};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormRequirement {
    pub slot: &'static str,
    pub kind: ComponentKind,
    pub obligation_contains: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreFormSpec {
    pub name: &'static str,
    pub parent: Option<&'static str>,
    pub requirements: &'static [FormRequirement],
    pub optional: &'static [FormRequirement],
    /// Canonical trace keys a conforming implementation exposes for tests.
    pub observation: &'static [&'static str],
}

#[derive(Clone, Debug, PartialEq)]
pub struct FormMatch<'a> {
    pub form: &'static CoreFormSpec,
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
        self.slot(name)
            .map(|component| component.obligation.as_str())
    }
}

pub static GAME_LOOP_FORM: CoreFormSpec = CoreFormSpec {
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
        FormRequirement {
            slot: "board",
            kind: ComponentKind::Board,
            obligation_contains: "",
        },
        FormRequirement {
            slot: "motion",
            kind: ComponentKind::Motion,
            obligation_contains: "",
        },
        FormRequirement {
            slot: "spawn",
            kind: ComponentKind::Spawn,
            obligation_contains: "",
        },
        FormRequirement {
            slot: "collision",
            kind: ComponentKind::Collision,
            obligation_contains: "",
        },
        FormRequirement {
            slot: "adversary",
            kind: ComponentKind::Adversary,
            obligation_contains: "",
        },
        FormRequirement {
            slot: "input",
            kind: ComponentKind::Input,
            obligation_contains: "",
        },
        FormRequirement {
            slot: "score",
            kind: ComponentKind::Score,
            obligation_contains: "",
        },
    ],
    observation: &["score", "over"],
};

pub static MAZE_FORM: CoreFormSpec = CoreFormSpec {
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

pub static COLLECT_FORM: CoreFormSpec = CoreFormSpec {
    name: "collect",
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
            slot: "score",
            kind: ComponentKind::Score,
            obligation_contains: "score increases by a fixed step",
        },
    ],
    optional: &[],
    observation: &["score", "over", "actor", "collectibles"],
};

pub static CORE_FORMS: [&CoreFormSpec; 3] = [&MAZE_FORM, &COLLECT_FORM, &GAME_LOOP_FORM];

pub fn form(name: &str) -> Option<&'static CoreFormSpec> {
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
    spec: &'static CoreFormSpec,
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

/// A component a concept contributes to the composed plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConceptComponent {
    pub kind: ComponentKind,
    pub obligation: &'static str,
    pub realization: ConceptRealization,
    /// Auxiliary templates this contribution needs (helpers, contract tests).
    pub support: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConceptRealization {
    Derived(&'static str),
    Template(&'static str),
}

/// A composable high-level concept. Selection reads the request's structure;
/// the concept declares its dependencies, conflicts, and contributions.
#[derive(Clone, Copy, Debug)]
pub struct ConceptForm {
    pub name: &'static str,
    pub requires: &'static [&'static str],
    pub conflicts: &'static [&'static str],
    pub provides: &'static [ConceptComponent],
}

const fn derived(
    kind: ComponentKind,
    obligation: &'static str,
    law: &'static str,
) -> ConceptComponent {
    ConceptComponent {
        kind,
        obligation,
        realization: ConceptRealization::Derived(law),
        support: &[],
    }
}

const fn template(
    kind: ComponentKind,
    obligation: &'static str,
    template: &'static str,
) -> ConceptComponent {
    ConceptComponent {
        kind,
        obligation,
        realization: ConceptRealization::Template(template),
        support: &[],
    }
}

const fn with_support(
    mut component: ConceptComponent,
    support: &'static [&'static str],
) -> ConceptComponent {
    component.support = support;
    component
}

const MOTION_CONFLICTS: &[&str] = &[
    "walled_motion",
    "falling_motion",
    "paddle_motion",
    "wrap_motion",
    "reflect_gap",
    "obstacle_gap",
    "clamp_motion",
    "motion_gap",
];
const SPAWN_CONFLICTS: &[&str] = &[
    "food_spawn",
    "piece_spawn",
    "collectible_field",
    "ball_spawn",
];
const COLLISION_CONFLICTS: &[&str] = &["pickup_score", "brick_break", "collision_gap"];
const SURFACE_CONFLICTS: &[&str] = &[
    "maze_surface",
    "chase_surface",
    "collect_surface",
    "move_surface",
    "paddle_surface",
    "falling_surface",
    "grid_surface",
];

/// The composable high-level forms. Each provides program components; the
/// planner composes them instead of choosing a monolithic family.
pub const CONCEPTS: &[ConceptForm] = &[
    ConceptForm {
        name: "grid_board",
        requires: &[],
        conflicts: &[],
        provides: &[derived(
            ComponentKind::Board,
            "`0 <= x < {width}` and `0 <= y < {height}`",
            "literal board size",
        )],
    },
    ConceptForm {
        name: "chase_adversary",
        requires: &[],
        conflicts: &[],
        provides: &[with_support(
            template(
                ComponentKind::Adversary,
                "an adversary moves one cell per turn",
                "advance_adversaries",
            ),
            &[
                "role_placement",
                "role_paths",
                "resolve_contact",
                "mode_contact",
            ],
        )],
    },
    ConceptForm {
        name: "walled_motion",
        requires: &[],
        conflicts: MOTION_CONFLICTS,
        provides: &[template(
            ComponentKind::Motion,
            "the actor moves one cell unless a wall blocks",
            "role_step",
        )],
    },
    ConceptForm {
        name: "falling_motion",
        requires: &[],
        conflicts: MOTION_CONFLICTS,
        provides: &[with_support(
            template(
                ComponentKind::Motion,
                "the piece falls one row per tick until it is blocked",
                "gravity_step",
            ),
            &["piece_lock"],
        )],
    },
    ConceptForm {
        name: "paddle_motion",
        requires: &[],
        conflicts: MOTION_CONFLICTS,
        provides: &[template(
            ComponentKind::Motion,
            "the paddle moves horizontally and the ball reflects at edges and bricks",
            "ball_motion",
        )],
    },
    ConceptForm {
        name: "wrap_motion",
        requires: &[],
        conflicts: MOTION_CONFLICTS,
        provides: &[with_support(
            derived(
                ComponentKind::Motion,
                "the head stays on the board after a move",
                "conditional chain",
            ),
            &["grid_step"],
        )],
    },
    ConceptForm {
        name: "reflect_gap",
        requires: &[],
        conflicts: MOTION_CONFLICTS,
        provides: &[derived(
            ComponentKind::Motion,
            "the velocity reflects at an edge",
            "missing: reflect a velocity at an edge",
        )],
    },
    ConceptForm {
        name: "obstacle_gap",
        requires: &[],
        conflicts: MOTION_CONFLICTS,
        provides: &[derived(
            ComponentKind::Motion,
            "the actor moves one cell unless a wall blocks",
            "missing: an obstacle law: a wall blocks the move",
        )],
    },
    ConceptForm {
        name: "clamp_motion",
        requires: &[],
        conflicts: MOTION_CONFLICTS,
        provides: &[with_support(
            derived(
                ComponentKind::Motion,
                "the head moves by one cell per turn and stays on the board",
                "clamp law",
            ),
            &["grid_step"],
        )],
    },
    ConceptForm {
        name: "motion_gap",
        requires: &[],
        conflicts: MOTION_CONFLICTS,
        provides: &[derived(
            ComponentKind::Motion,
            "the head moves by one cell per turn",
            "missing: a declared motion law",
        )],
    },
    ConceptForm {
        name: "food_spawn",
        requires: &[],
        conflicts: SPAWN_CONFLICTS,
        provides: &[template(
            ComponentKind::Spawn,
            "the spawn is on the board and not on an occupied cell",
            "prng_not_on_entity",
        )],
    },
    ConceptForm {
        name: "piece_spawn",
        requires: &[],
        conflicts: SPAWN_CONFLICTS,
        provides: &[with_support(
            template(
                ComponentKind::Spawn,
                "a new piece starts at the top in a free column",
                "piece_spawn",
            ),
            &["falling_shape"],
        )],
    },
    ConceptForm {
        name: "collectible_field",
        requires: &[],
        conflicts: SPAWN_CONFLICTS,
        provides: &[template(
            ComponentKind::Spawn,
            "collectibles fill the free cells of the board",
            "spawn_collectibles",
        )],
    },
    ConceptForm {
        name: "ball_spawn",
        requires: &[],
        conflicts: SPAWN_CONFLICTS,
        provides: &[template(
            ComponentKind::Spawn,
            "the ball starts at the center with a velocity",
            "center_spawn",
        )],
    },
    ConceptForm {
        name: "growth",
        requires: &[],
        conflicts: &[],
        provides: &[derived(
            ComponentKind::Growth,
            "the body gains one cell and the tail is kept",
            "state mutation",
        )],
    },
    ConceptForm {
        name: "pickup_score",
        requires: &["collectible_field"],
        conflicts: COLLISION_CONFLICTS,
        provides: &[with_support(
            template(
                ComponentKind::Collision,
                "a contact removes the collectible and scores it",
                "collect_at_actor",
            ),
            &[
                "collect_common",
                "collect_special",
                "timed_window",
                "window_mode_rule",
                "exhaustion_goal",
            ],
        )],
    },
    ConceptForm {
        name: "resource_pool",
        requires: &["chase_adversary"],
        conflicts: &[],
        provides: &[with_support(
            template(
                ComponentKind::Resource,
                "a harmful contact costs one life and the last life ends the game",
                "resource_pool",
            ),
            &["respawn", "harm_contact"],
        )],
    },
    ConceptForm {
        name: "release_schedule",
        requires: &["chase_adversary"],
        conflicts: &[],
        provides: &[with_support(
            template(
                ComponentKind::Schedule,
                "an enclosure releases one adversary per schedule interval",
                "release_schedule",
            ),
            &["tick_clock"],
        )],
    },
    ConceptForm {
        name: "wave_schedule",
        requires: &["chase_adversary"],
        conflicts: &[],
        provides: &[with_support(
            template(
                ComponentKind::Schedule,
                "a timed wave schedule alternates pursue and evade phases",
                "wave_clock",
            ),
            &["wave_mode_rule"],
        )],
    },
    ConceptForm {
        name: "power_window",
        requires: &["collectible_field"],
        conflicts: &[],
        provides: &[with_support(
            template(
                ComponentKind::Power,
                "collecting a sparse pickup opens a timed mode window",
                "timed_window",
            ),
            &["window_mode_rule"],
        )],
    },
    ConceptForm {
        name: "exhaustion_goal",
        requires: &["pickup_score"],
        conflicts: &[],
        provides: &[template(
            ComponentKind::Goal,
            "clearing all collectibles wins the game",
            "exhaustion_goal",
        )],
    },
    ConceptForm {
        name: "brick_break",
        requires: &[],
        conflicts: COLLISION_CONFLICTS,
        provides: &[template(
            ComponentKind::Collision,
            "a paddle returns the ball and a brick hit removes the brick and scores",
            "brick_collision",
        )],
    },
    ConceptForm {
        name: "collision_gap",
        requires: &[],
        conflicts: COLLISION_CONFLICTS,
        provides: &[derived(
            ComponentKind::Collision,
            "a contact changes the velocity or the score",
            "missing: a contact rule over state",
        )],
    },
    ConceptForm {
        name: "line_clear",
        requires: &[],
        conflicts: &[],
        provides: &[template(
            ComponentKind::Clear,
            "a full row is removed and the rows above shift down",
            "line_clear",
        )],
    },
    ConceptForm {
        name: "directional_input",
        requires: &[],
        conflicts: &[],
        provides: &[derived(
            ComponentKind::Input,
            "each `{controls}` key maps to one direction, and no immediate reversal",
            "literal dispatch",
        )],
    },
    ConceptForm {
        name: "fixed_score",
        requires: &[],
        conflicts: &[],
        provides: &[derived(
            ComponentKind::Score,
            "the score increases by a fixed step on an event",
            "literal arithmetic",
        )],
    },
    ConceptForm {
        name: "chase_surface",
        requires: &[
            "walled_motion",
            "chase_adversary",
            "pickup_score",
            "exhaustion_goal",
            "fixed_score",
        ],
        conflicts: SURFACE_CONFLICTS,
        provides: &[
            with_support(
                template(
                    ComponentKind::State,
                    "the chase state holds the board, actor, collectibles, adversaries and score",
                    "chase_state",
                ),
                &["role_walls"],
            ),
            template(
                ComponentKind::Render,
                "every board cell and the hud are written once per turn",
                "chase_render",
            ),
            with_support(
                template(
                    ComponentKind::Loop,
                    "one turn per tick, with input drained before the step",
                    "chase_loop",
                ),
                &["chase_contract_tests", "chase_fixture"],
            ),
        ],
    },
    ConceptForm {
        name: "path_follower",
        requires: &[],
        conflicts: &[],
        provides: &[derived(
            ComponentKind::Path,
            "an agent follows a declared path of cells",
            "missing: a path-following agent law over a declared path",
        )],
    },
    ConceptForm {
        name: "projectile_attack",
        requires: &[],
        conflicts: &[],
        provides: &[derived(
            ComponentKind::Projectile,
            "a placed unit launches a projectile at a target",
            "missing: a projectile law from a placed unit to a moving target",
        )],
    },
    ConceptForm {
        name: "resource_placement",
        requires: &[],
        conflicts: &[],
        provides: &[derived(
            ComponentKind::Placement,
            "resources or units are placed on board cells",
            "missing: a resource-placement law on the board",
        )],
    },
    ConceptForm {
        name: "move_surface",
        requires: &["walled_motion"],
        conflicts: SURFACE_CONFLICTS,
        provides: &[
            with_support(
                template(
                    ComponentKind::State,
                    "the move state holds the board and actor",
                    "move_state",
                ),
                &["role_walls"],
            ),
            template(
                ComponentKind::Render,
                "every board cell and the hud are written once per turn",
                "move_render",
            ),
            with_support(
                template(
                    ComponentKind::Loop,
                    "one turn per tick, with input drained before the step",
                    "move_loop",
                ),
                &["move_contract_tests"],
            ),
        ],
    },
    ConceptForm {
        name: "maze_surface",
        requires: &["walled_motion", "fixed_score"],
        conflicts: SURFACE_CONFLICTS,
        provides: &[
            with_support(
                template(
                    ComponentKind::State,
                    "the maze state holds the board, actor, collectibles, adversaries and score",
                    "role_state",
                ),
                &[
                    "role_walls",
                    "role_placement",
                    "role_paths",
                    "resolve_contact",
                    "mode_contact",
                    "advance_adversaries",
                    "release_schedule",
                    "tick_clock",
                    "wave_clock",
                    "wave_mode_rule",
                    "resource_pool",
                    "respawn",
                    "harm_contact",
                ],
            ),
            template(
                ComponentKind::Render,
                "every board cell and the hud are written once per turn",
                "role_render",
            ),
            with_support(
                template(
                    ComponentKind::Loop,
                    "one turn per tick, with input drained before the step",
                    "role_loop",
                ),
                &["role_contract_tests", "role_fixture"],
            ),
        ],
    },
    ConceptForm {
        name: "paddle_surface",
        requires: &["paddle_motion", "fixed_score"],
        conflicts: SURFACE_CONFLICTS,
        provides: &[
            template(
                ComponentKind::State,
                "the paddle state holds the board, paddle, ball, bricks and score",
                "ball_state",
            ),
            template(
                ComponentKind::Render,
                "every board cell and the hud are written once per turn",
                "paddle_render",
            ),
            with_support(
                template(
                    ComponentKind::Loop,
                    "one turn per tick, with input drained before the step",
                    "paddle_loop",
                ),
                &["brick_contract_tests"],
            ),
        ],
    },
    ConceptForm {
        name: "falling_surface",
        requires: &["falling_motion", "fixed_score"],
        conflicts: SURFACE_CONFLICTS,
        provides: &[
            template(
                ComponentKind::State,
                "the falling state holds the board, active piece and score",
                "falling_state",
            ),
            template(
                ComponentKind::Render,
                "every board cell and the hud are written once per turn",
                "falling_render",
            ),
            with_support(
                template(
                    ComponentKind::Loop,
                    "one turn per tick, with input drained before the step",
                    "falling_loop",
                ),
                &["falling_contract_tests"],
            ),
        ],
    },
    ConceptForm {
        name: "collect_surface",
        requires: &["walled_motion", "pickup_score", "fixed_score"],
        conflicts: SURFACE_CONFLICTS,
        provides: &[
            with_support(
                template(
                    ComponentKind::State,
                    "the collect state holds the board, actor, collectibles and score",
                    "collect_state",
                ),
                &["role_walls"],
            ),
            template(
                ComponentKind::Render,
                "every board cell and the hud are written once per turn",
                "collect_render",
            ),
            with_support(
                template(
                    ComponentKind::Loop,
                    "one turn per tick, with input drained before the step",
                    "collect_loop",
                ),
                &["collect_contract_tests", "collect_fixture"],
            ),
        ],
    },
    ConceptForm {
        name: "grid_surface",
        requires: &["fixed_score"],
        conflicts: SURFACE_CONFLICTS,
        provides: &[
            template(
                ComponentKind::State,
                "the grid state holds the board, body, spawn and score",
                "grid_state",
            ),
            template(
                ComponentKind::Render,
                "every board cell and the hud are written once per turn",
                "terminal_render",
            ),
            with_support(
                template(
                    ComponentKind::Loop,
                    "one turn per tick, with input drained before the step",
                    "tick_loop",
                ),
                &["grid_contract_tests", "input_delta"],
            ),
        ],
    },
];

pub fn concept(name: &str) -> Option<&'static ConceptForm> {
    CONCEPTS.iter().find(|concept| concept.name == name)
}

/// Close a concept set under `requires` and refuse conflicts by name.
pub fn compose_named(selected: &[&str]) -> Result<Vec<&'static ConceptForm>, String> {
    let mut names: Vec<&'static str> = Vec::new();
    let mut stack: Vec<&str> = selected.to_vec();
    while let Some(name) = stack.pop() {
        if names.contains(&name) {
            continue;
        }
        let form = concept(name).ok_or_else(|| format!("unknown concept form: `{name}`"))?;
        names.push(form.name);
        stack.extend(form.requires.iter().copied());
    }
    for form in CONCEPTS {
        if !names.contains(&form.name) {
            continue;
        }
        for conflict in form.conflicts {
            if *conflict != form.name && names.contains(conflict) {
                return Err(format!(
                    "conflicting form concepts: `{}` and `{}`",
                    form.name, conflict
                ));
            }
        }
    }
    Ok(CONCEPTS
        .iter()
        .filter(|form| names.contains(&form.name))
        .collect())
}

/// Select the high-level concepts from the request's structure. The game's
/// noun selects nothing; the behavioral cues and the composition do.
pub fn select_concepts(request: &str, has_controls: bool) -> Vec<&'static str> {
    let lower = crate::presentation::planning_text(request);
    let req = crate::requirements::Requirements::parse(request);
    let mut selected = vec!["grid_board"];
    if req.path_following {
        selected.push("path_follower");
    }
    if req.projectile {
        selected.push("projectile_attack");
    }
    if req.resource_placement {
        selected.push("resource_placement");
    }
    let pickup = req.pickup;
    let adversary = req.adversary;
    let falling = req.falling;
    let paddle = req.paddle;
    let wrap = req.wrap;
    let bounce = req.bounce;
    let obstacle = req.obstacle;
    let mover = req.mover;
    let motion = if adversary {
        selected.push("chase_adversary");
        let cues = |words: &[&str]| words.iter().any(|cue| lower.contains(cue));
        if cues(&["life", "lives", "respawn", "health", "heart", "lives="]) {
            selected.push("resource_pool");
        }
        if cues(&["release", "enclosure"]) {
            selected.push("release_schedule");
        }
        if cues(&["wave", "phase", "alternat", "wave_evade="]) {
            selected.push("wave_schedule");
        }
        "walled_motion"
    } else if falling {
        "falling_motion"
    } else if paddle {
        "paddle_motion"
    } else if wrap {
        "wrap_motion"
    } else if bounce {
        "reflect_gap"
    } else if pickup || req.walled_motion {
        "walled_motion"
    } else if obstacle {
        "obstacle_gap"
    } else if mover {
        "clamp_motion"
    } else {
        "motion_gap"
    };
    selected.push(motion);

    let spawn = if lower.contains("food") {
        Some("food_spawn")
    } else if lower.contains("piece") || lower.contains("block") || lower.contains("tetromino") {
        Some("piece_spawn")
    } else if ["pellet", "dot", "coin", "gem"]
        .iter()
        .any(|cue| lower.contains(cue))
    {
        Some("collectible_field")
    } else if lower.contains("ball") {
        Some("ball_spawn")
    } else {
        None
    };
    if let Some(spawn) = spawn {
        selected.push(spawn);
    }
    if ["grow", "tail", "length"]
        .iter()
        .any(|cue| lower.contains(cue))
    {
        selected.push("growth");
    }
    if pickup {
        selected.push("pickup_score");
        selected.push("exhaustion_goal");
        if spawn == Some("collectible_field")
            && adversary
            && ["power", "super", "energizer", "frighten", "boost", "window"]
                .iter()
                .any(|cue| lower.contains(cue))
        {
            selected.push("power_window");
        }
    } else if lower.contains("brick") && (lower.contains("paddle") || lower.contains("ball")) {
        selected.push("brick_break");
    } else if lower.contains("paddle") || lower.contains("collide") {
        selected.push("collision_gap");
    }
    if ["line clear", "clears lines", "clear lines", "clear full"]
        .iter()
        .any(|cue| lower.contains(cue))
    {
        selected.push("line_clear");
    }
    if has_controls {
        selected.push("directional_input");
    }
    if lower.contains("score") {
        selected.push("fixed_score");
    }
    let surface = if selected.contains(&"paddle_motion") {
        "paddle_surface"
    } else if selected.contains(&"chase_adversary") {
        let advanced = [
            "resource_pool",
            "release_schedule",
            "wave_schedule",
            "power_window",
        ]
        .iter()
        .any(|name| selected.contains(name));
        if advanced
            || !(selected.contains(&"pickup_score") && selected.contains(&"exhaustion_goal"))
        {
            "maze_surface"
        } else {
            "chase_surface"
        }
    } else if selected.contains(&"pickup_score") {
        "collect_surface"
    } else if selected.contains(&"falling_motion") {
        "falling_surface"
    } else if selected.contains(&"walled_motion")
        && !selected.contains(&"chase_adversary")
        && !selected.contains(&"pickup_score")
    {
        "move_surface"
    } else {
        "grid_surface"
    };
    selected.push(surface);
    selected
}

fn kind_order(kind: ComponentKind) -> u8 {
    match kind {
        ComponentKind::State => 0,
        ComponentKind::Board => 1,
        ComponentKind::Motion => 2,
        ComponentKind::Spawn => 3,
        ComponentKind::Growth => 4,
        ComponentKind::Collision => 5,
        ComponentKind::Clear => 6,
        ComponentKind::Adversary => 7,
        ComponentKind::Resource => 8,
        ComponentKind::Schedule => 9,
        ComponentKind::Power => 10,
        ComponentKind::Goal => 11,
        ComponentKind::Input => 12,
        ComponentKind::Score => 13,
        ComponentKind::Render => 14,
        ComponentKind::Loop => 15,
        ComponentKind::Parse => 16,
        ComponentKind::Validate => 17,
        ComponentKind::Transform => 18,
        ComponentKind::Persist => 19,
        ComponentKind::Route => 20,
        ComponentKind::Respond => 21,
        ComponentKind::Entry => 22,
        ComponentKind::Place => 23,
        ComponentKind::Win => 24,
        ComponentKind::Turn => 25,
        ComponentKind::Retry => 26,
        ComponentKind::Path => 27,
        ComponentKind::Projectile => 28,
        ComponentKind::Placement => 29,
    }
}

/// Compose the selected concepts into one plan. This is the planner's
/// intelligence step: concepts provide components, closure adds missing
/// requirements, conflicts refuse, and presentation picks the renderer.
pub fn compose_plan(
    request: &str,
    name: &str,
    width: u32,
    height: u32,
    controls: Option<&'static str>,
    input_families: Vec<&'static str>,
    presentation: Presentation,
) -> Result<ProgramPlan, String> {
    let requirements = crate::requirements::Requirements::parse(request);
    if let Some(reason) = requirements.refusal() {
        return Err(reason);
    }
    let names = select_concepts(request, controls.is_some());
    let selected = compose_named(&names)?;
    let surface = selected
        .iter()
        .find(|form| form.name.ends_with("_surface"))
        .map(|form| form.name)
        .unwrap_or("grid_surface");
    if presentation.style == PresentationStyle::VectorSvg
        && !matches!(surface, "maze_surface" | "chase_surface")
    {
        return Err(format!(
            "unsupported presentation: `vector-svg` is not declared for the `{surface}` surface"
        ));
    }
    let kinetic = crate::kinetic::plan_for_surface(surface);
    presentation.check_states(surface)?;
    let has_spatial_directive = !crate::directives::clauses(request, "spatial:").is_empty()
        || !crate::directives::clauses(request, "level:").is_empty();
    let spatial = if matches!(
        surface,
        "maze_surface" | "chase_surface" | "collect_surface" | "move_surface"
    ) {
        Some(crate::spatial::plan_for(request, width, height)?)
    } else if has_spatial_directive {
        return Err(format!(
            "a spatial form needs a maze surface; the request composed `{surface}`"
        ));
    } else {
        None
    };
    let has_line_clear = selected.iter().any(|form| form.name == "line_clear");
    let score_step = if has_line_clear { 100 } else { 10 };
    let mut components = Vec::new();
    for form in &selected {
        for provided in form.provides {
            let obligation = provided
                .obligation
                .replace("{width}", &width.to_string())
                .replace("{height}", &height.to_string())
                .replace("{controls}", controls.unwrap_or("none"));
            let realization = match provided.realization {
                ConceptRealization::Derived(law) if law.starts_with("missing: ") => {
                    Realization::Missing(law.trim_start_matches("missing: ").to_string())
                }
                ConceptRealization::Derived(law) => Realization::Derived(law),
                ConceptRealization::Template(template) => {
                    let template = if surface == "chase_surface" {
                        match template {
                            "role_state" => "chase_state",
                            "role_render" | "chase_render"
                                if presentation.style == PresentationStyle::VectorSvg =>
                            {
                                "chase_render_vector"
                            }
                            "role_render" | "chase_render" => "chase_render",
                            "role_loop" => "chase_loop",
                            "spawn_collectibles" => "collect_spawn",
                            "collect_at_actor" => "collect_pickup",
                            "exhaustion_goal" => "collect_goal",
                            "advance_adversaries" => "chase_advance",
                            "role_placement" => "chase_placement",
                            "resolve_contact" => "chase_contact",
                            other => other,
                        }
                    } else if surface == "collect_surface" {
                        match template {
                            "role_state" => "collect_state",
                            "role_render" => "collect_render",
                            "role_loop" => "collect_loop",
                            "spawn_collectibles" => "collect_spawn",
                            "collect_at_actor" => "collect_pickup",
                            "exhaustion_goal" => "collect_goal",
                            other => other,
                        }
                    } else if template == "role_render"
                        && presentation.style == PresentationStyle::VectorSvg
                    {
                        "role_render_vector"
                    } else {
                        template
                    };
                    match crate::template::get(template) {
                        Some(declared) => Realization::Template(declared.name),
                        None => Realization::Missing(format!("template `{template}` not declared")),
                    }
                }
            };
            let params = match &realization {
                Realization::Template(template) => crate::template::get(template)
                    .map(|declared| declared.params.to_vec())
                    .unwrap_or_default(),
                _ => Vec::new(),
            };
            let support: Vec<&'static str> = if surface == "collect_surface" {
                provided
                    .support
                    .iter()
                    .filter_map(|support| match *support {
                        "collect_common" | "collect_special" | "timed_window"
                        | "window_mode_rule" => None,
                        "exhaustion_goal" => Some("collect_goal"),
                        other => Some(other),
                    })
                    .collect()
            } else if surface == "chase_surface" {
                provided
                    .support
                    .iter()
                    .filter_map(|support| match *support {
                        "collect_common" | "collect_special" | "timed_window"
                        | "window_mode_rule" | "mode_contact" => None,
                        "exhaustion_goal" => Some("collect_goal"),
                        "role_placement" => Some("chase_placement"),
                        "resolve_contact" => Some("chase_contact"),
                        other => Some(other),
                    })
                    .collect()
            } else {
                provided.support.to_vec()
            };
            components.push(ProgramComponent {
                kind: provided.kind,
                obligation,
                realization,
                params,
                support,
            });
        }
    }
    components.sort_by_key(|component| kind_order(component.kind));
    let start = if let Some(layout) = &spatial {
        layout.actor_start
    } else if selected.iter().any(|form| form.name == "chase_adversary") {
        ((width / 2) as i32, height as i32 - 2)
    } else if selected.iter().any(|form| form.name == "falling_motion") {
        ((width / 2) as i32, 0)
    } else {
        ((width / 2) as i32, (height / 2) as i32)
    };
    Ok(ProgramPlan {
        name: name.to_string(),
        surface: crate::program_plan::PlanSurface::Grid,
        presentation,
        config: crate::program_plan::PlanConfig::default(),
        spatial,
        kinetic,
        learned_model: None,
        participation: crate::form_spec::FormParticipation::default(),
        learned: Vec::new(),
        learned_templates: Vec::new(),
        width,
        height,
        controls,
        input_families,
        start,
        score_step,
        components,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program_plan::plan_program;

    #[test]
    fn a_maze_matches_the_maze_form_and_its_game_loop_parent() {
        let mut plan =
            plan_program("a 28x31 pacman maze with pellets, ghosts, score, arrow keys and wasd")
                .expect("plan");
        plan.name = "frobnicator".to_string();
        let forms = match_forms(&plan);
        assert_eq!(
            forms.iter().map(|m| m.form.name).collect::<Vec<_>>(),
            ["maze", "collect", "game_loop"]
        );
        let maze = &forms[0];
        assert_eq!(
            maze.obligation("motion"),
            Some("the actor moves one cell unless a wall blocks")
        );
        assert!(
            maze.obligation("collectibles")
                .is_some_and(|text| text.contains("collectibles"))
        );
        assert!(maze.form.observation.contains(&"actor"));
        assert!(forms[2].slots.contains_key("render"));
    }

    #[test]
    fn a_non_maze_game_matches_only_the_loop_form() {
        let plan =
            plan_program("a 30x15 snake that wraps, eats food, grows, keeps score, wasd controls")
                .expect("plan");
        let forms = match_forms(&plan);
        assert_eq!(forms.len(), 1);
        assert_eq!(forms[0].form.name, "game_loop");
        assert!(forms[0].slot("render").is_some());
        assert!(forms[0].slot("loop").is_some());
    }

    #[test]
    fn concepts_compose_from_behavior_and_close_over_requirements() {
        let names = select_concepts(
            "a 28x31 pacman maze with pellets, ghosts, score, arrow keys and wasd",
            true,
        );
        let composed = compose_named(&names).expect("compose");
        let names: Vec<_> = composed.iter().map(|form| form.name).collect();
        for expected in [
            "grid_board",
            "chase_adversary",
            "walled_motion",
            "collectible_field",
            "pickup_score",
            "fixed_score",
            "directional_input",
            "chase_surface",
            "exhaustion_goal",
        ] {
            assert!(names.contains(&expected), "missing {expected}: {names:?}");
        }
        for optional in [
            "resource_pool",
            "release_schedule",
            "wave_schedule",
            "power_window",
        ] {
            assert!(
                !names.contains(&optional),
                "unrequested {optional}: {names:?}"
            );
        }
        let advanced = select_concepts(
            "a 28x31 pacman maze with pellets, ghosts, power pellets, lives, release waves, score, arrow keys and wasd",
            true,
        );
        let advanced = compose_named(&advanced).expect("advanced compose");
        let advanced: Vec<_> = advanced.iter().map(|form| form.name).collect();
        for expected in [
            "maze_surface",
            "resource_pool",
            "release_schedule",
            "wave_schedule",
            "power_window",
        ] {
            assert!(
                advanced.contains(&expected),
                "missing {expected}: {advanced:?}"
            );
        }
        let closure = compose_named(&["pickup_score"]).expect("closure");
        assert!(closure.iter().any(|form| form.name == "collectible_field"));
        let conflict = compose_named(&["wrap_motion", "paddle_motion"]).expect_err("conflict");
        assert!(conflict.contains("conflicting form concepts"), "{conflict}");
    }

    #[test]
    fn descriptive_collect_and_monster_prose_selects_only_the_declared_surface() {
        let monster = "a 12x12 grid game where a player collects gems, avoids monsters, and keeps score with arrow keys";
        let monster_plan = plan_program(monster).expect("collectible monster plan");
        let monster_names = select_concepts(monster, true);
        assert!(
            monster_names.contains(&"chase_surface"),
            "{monster_names:?}"
        );
        assert!(
            monster_plan.components.iter().any(|component| {
                component.kind == ComponentKind::State
                    && component.realization == Realization::Template("chase_state")
            }),
            "{:?}",
            monster_plan.components
        );
        for optional in [
            "resource_pool",
            "release_schedule",
            "wave_schedule",
            "power_window",
        ] {
            assert!(
                !monster_names.contains(&optional),
                "{optional}: {monster_names:?}"
            );
        }

        let collect_only =
            "a 12x12 grid game where a player collects coins and keeps score with arrow keys";
        let collect_plan = plan_program(collect_only).expect("collectible-only plan");
        let collect_names = select_concepts(collect_only, true);
        assert!(
            collect_names.contains(&"collect_surface"),
            "{collect_names:?}"
        );
        assert!(
            collect_plan.components.iter().any(|component| {
                component.kind == ComponentKind::State
                    && component.realization == Realization::Template("collect_state")
            }),
            "{:?}",
            collect_plan.components
        );
        assert!(
            !collect_plan
                .components
                .iter()
                .any(|component| component.kind == ComponentKind::Adversary),
            "collectible-only prose must not invent an adversary: {:?}",
            collect_plan.components
        );
        let support: Vec<&str> = collect_plan
            .components
            .iter()
            .flat_map(|component| component.support.iter().copied())
            .collect();
        assert!(
            !support.iter().any(|name| matches!(
                *name,
                "role_loop" | "collect_special" | "timed_window" | "window_mode_rule"
            )),
            "collectible-only support leaked role/window templates: {support:?}"
        );
        assert!(
            !collect_names.contains(&"power_window"),
            "{collect_names:?}"
        );
        let conflict =
            compose_named(&["maze_surface", "collect_surface"]).expect_err("surfaces conflict");
        assert!(conflict.contains("conflicting form concepts"), "{conflict}");
    }

    #[test]
    fn renaming_the_product_keeps_the_same_composed_plan() {
        let pacman =
            plan_program("a 28x31 pacman maze with pellets, ghosts, score, arrow keys and wasd")
                .expect("pacman");
        let renamed = plan_program(
            "a 28x31 frobnicator maze with pellets, ghosts, score, arrow keys and wasd",
        )
        .expect("renamed");
        assert_eq!(pacman.components, renamed.components);
        assert_eq!(pacman.presentation, renamed.presentation);
    }

    #[test]
    fn vector_presentation_changes_only_the_declared_renderer() {
        let terminal =
            plan_program("a 20x20 maze with ghosts, pellets, score, arrows").expect("terminal");
        let manifest = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/vector/manifest.json"
        );
        let vector = plan_program(&format!(
            "a 20x20 maze with ghosts, pellets, score, arrows graphics: vector-svg assets: {manifest}"
        ))
        .expect("vector");
        let realization = |plan: &ProgramPlan, kind: ComponentKind| {
            plan.components
                .iter()
                .find(|component| component.kind == kind)
                .map(|component| component.realization.clone())
        };
        assert_eq!(
            realization(&terminal, ComponentKind::Render),
            Some(Realization::Template("chase_render"))
        );
        assert_eq!(
            realization(&vector, ComponentKind::Render),
            Some(Realization::Template("chase_render_vector"))
        );
        assert_eq!(
            realization(&terminal, ComponentKind::Motion),
            realization(&vector, ComponentKind::Motion)
        );
        assert!(vector.presentation.asset("adversary.evade").is_some());
        let error = plan_program(&format!(
            "a 20x20 snake with food, score, wasd graphics: vector-svg assets: {manifest}"
        ))
        .expect_err("unsupported surface");
        assert!(
            error.contains("not declared for the `grid_surface`"),
            "{error}"
        );
    }

    #[test]
    fn spatial_forms_are_selected_and_unknown_kinetic_states_refuse() {
        let portal = plan_program("a 28x31 maze with ghosts, pellets, score, arrows tunnels")
            .expect("portal plan");
        assert_eq!(
            portal.spatial.as_ref().map(|layout| layout.form),
            Some("portal_maze")
        );
        let declared = plan_program(
            "a 6x4 maze with ghosts, pellets, score arrows level: ######|#@...#|#.#.E#|######",
        )
        .expect("declared");
        assert_eq!(
            declared.spatial.as_ref().map(|layout| layout.form),
            Some("declared_level")
        );
        assert_eq!(declared.start, (1, 1));
        let error =
            plan_program("a 20x20 maze with ghosts graphics: terminal adversary.frightened=W")
                .expect_err("kinetic gap");
        assert!(error.contains("no kinetic form"), "{error}");
        let error =
            plan_program("a 20x30 snake with food, score, wasd level: ######|#@...#|#.#.E#|######")
                .expect_err("wrong surface");
        assert!(error.contains("needs a maze surface"), "{error}");
    }

    #[test]
    fn form_matching_uses_obligations_not_realization_names() {
        let mut plan = plan_program("a 20x20 maze with ghosts, pellets, walls, score, and arrows")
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
        assert_eq!(forms.len(), 2);
        assert_eq!(forms[0].form.name, "collect");
        assert_eq!(forms[1].form.name, "game_loop");
    }
}
