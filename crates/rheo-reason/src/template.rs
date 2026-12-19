//! Declared effect templates: the IO vocabulary as data.
//!
//! A raw terminal write, a tick sleep, or a key read is not derivable from the
//! value laws; it is a *declared* fragment of the engine's vocabulary. Each
//! template names the effect it discharges, the holes it leaves, and its
//! source. `instantiate` binds every hole and refuses a missing or extra one by
//! name, so a program assembled from templates cannot silently omit an effect.
//!
//! A template is claimed by the plan only when it is declared here; an absent
//! name is a named refusal, never a promise.

use std::collections::BTreeMap;

/// The effect a template discharges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    Read,
    Write,
    Sleep,
    Turn,
}

impl EffectKind {
    pub fn label(self) -> &'static str {
        match self {
            EffectKind::Read => "read",
            EffectKind::Write => "write",
            EffectKind::Sleep => "sleep",
            EffectKind::Turn => "turn",
        }
    }
}

/// Backend that consumes an atom's declared source template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateBackend {
    /// Rust source emitted into a generated program.
    Rust,
    /// Deterministic document/grammar atom rendered to prose.
    DocumentGrammar,
    /// Deterministic style atom (poetry/code layout) rendered by its backend.
    Style,
}

impl TemplateBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::DocumentGrammar => "document-grammar",
            Self::Style => "style",
        }
    }
}

/// One declared template (atom) in the shared code/document registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Template {
    pub name: &'static str,
    pub effect: EffectKind,
    pub backend: TemplateBackend,
    /// The holes in `source`, written `{name}`.
    pub params: &'static [&'static str],
    /// The state fields the template reads, so a component that does not
    /// provide one is caught here rather than by the compiler.
    pub fields: &'static [&'static str],
    pub source: &'static str,
}

/// The declared vocabulary. Adding a capability is adding a row here and a
/// test; nothing else may claim the name.
pub const TEMPLATES: &[Template] = &[
    Template {
        name: "grid_state",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state_ty", "body", "point", "spawn"],
        fields: &[],
        source: include_str!("../templates/grid_state.rs"),
    },
    Template {
        name: "grid_step",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["step", "point", "wrap"],
        fields: &[],
        source: include_str!("../templates/grid_step.rs"),
    },
    Template {
        name: "input_delta",
        effect: EffectKind::Read,
        backend: TemplateBackend::Rust,
        params: &["delta", "point", "up", "down", "left", "right"],
        fields: &[],
        source: include_str!("../templates/input_delta.rs"),
    },
    Template {
        name: "prng_not_on_entity",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["spawn_fn", "body", "point", "multiplier", "increment"],
        fields: &[],
        source: include_str!("../templates/prng_not_on_entity.rs"),
    },
    Template {
        name: "terminal_render",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[
            "render",
            "state",
            "state_ty",
            "spawn",
            "body",
            "spawn_glyph",
            "head_glyph",
            "body_glyph",
            "empty_glyph",
            "controls",
        ],
        fields: &["width", "height", "score"],
        source: include_str!("../templates/terminal_render.rs"),
    },
    Template {
        name: "tick_loop",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "demo_var",
            "state_ty",
            "width",
            "height",
            "body",
            "spawn",
            "spawn_fn",
            "cx",
            "cy",
            "delta",
            "step",
            "advance",
            "score",
            "render",
            "demo_frames",
            "tick_ms",
        ],
        fields: &["seed", "width", "height", "dir", "pending", "score"],
        source: include_str!("../templates/grid_loop.rs"),
    },
    Template {
        name: "grid_contract_tests",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "width",
            "height",
            "score_step",
            "spawn_fn",
            "wrap",
            "edge_left",
        ],
        fields: &[],
        source: include_str!("../templates/grid_contract_tests.rs"),
    },
    Template {
        name: "falling_state",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state_ty"],
        fields: &[],
        source: include_str!("../templates/falling_state.rs"),
    },
    Template {
        name: "falling_shape",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state", "state_ty", "kinds"],
        fields: &["width", "height", "cells"],
        source: include_str!("../templates/falling_shape.rs"),
    },
    Template {
        name: "gravity_step",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["step", "state", "state_ty", "lock", "spawn"],
        fields: &["kind", "rot", "px", "py"],
        source: include_str!("../templates/gravity_step.rs"),
    },
    Template {
        name: "piece_spawn",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "spawn",
            "state",
            "state_ty",
            "multiplier",
            "increment",
            "kinds",
        ],
        fields: &["seed", "kind", "rot", "px", "width", "py", "over"],
        source: include_str!("../templates/piece_spawn.rs"),
    },
    Template {
        name: "piece_lock",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["lock", "state", "state_ty", "clear", "score"],
        fields: &[
            "kind", "rot", "px", "py", "height", "width", "cells", "score",
        ],
        source: include_str!("../templates/piece_lock.rs"),
    },
    Template {
        name: "line_clear",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["clear", "state", "state_ty"],
        fields: &["width", "cells", "height"],
        source: include_str!("../templates/line_clear.rs"),
    },
    Template {
        name: "falling_render",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &["render", "state", "state_ty", "controls"],
        fields: &[
            "width", "height", "kind", "rot", "cells", "px", "py", "score",
        ],
        source: include_str!("../templates/falling_render.rs"),
    },
    Template {
        name: "falling_loop",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "demo_var",
            "state",
            "state_ty",
            "width",
            "height",
            "spawn",
            "step",
            "render",
            "demo_frames",
            "tick_ms",
        ],
        fields: &["rot", "kind", "px", "py", "over", "score"],
        source: include_str!("../templates/falling_loop.rs"),
    },
    Template {
        name: "falling_contract_tests",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "state_ty",
            "width",
            "height",
            "spawn",
            "step",
            "clear",
            "score",
            "score_step",
        ],
        fields: &[
            "kind", "rot", "px", "py", "over", "width", "height", "cells",
        ],
        source: include_str!("../templates/falling_contract_tests.rs"),
    },
    Template {
        name: "role_state",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state_ty"],
        fields: &[],
        source: include_str!("../templates/role_state.rs"),
    },
    Template {
        name: "role_walls",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state", "state_ty"],
        fields: &["walls", "width", "height"],
        source: include_str!("../templates/role_walls.rs"),
    },
    Template {
        name: "role_step",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["move_actor", "state", "state_ty"],
        fields: &["actor", "dir", "width"],
        source: include_str!("../templates/role_step.rs"),
    },
    Template {
        name: "spawn_collectibles",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["spawn", "state", "state_ty"],
        fields: &["collectibles", "sparse", "height", "width", "actor"],
        source: include_str!("../templates/spawn_collectibles.rs"),
    },
    Template {
        name: "role_placement",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["place_adversaries", "state", "state_ty"],
        fields: &["adversaries", "modes", "released"],
        source: include_str!("../templates/role_placement.rs"),
    },
    Template {
        name: "role_paths",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state", "state_ty"],
        fields: &["width", "height", "walls"],
        source: include_str!("../templates/role_paths.rs"),
    },
    Template {
        name: "advance_adversaries",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "advance_adversaries",
            "transition_mode",
            "state",
            "state_ty",
        ],
        fields: &[
            "adversaries",
            "modes",
            "released",
            "width",
            "actor",
            "height",
            "walls",
        ],
        source: include_str!("../templates/advance_adversaries.rs"),
    },
    Template {
        name: "collect_at_actor",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "collect_at_actor",
            "collect_common",
            "collect_special",
            "state",
            "state_ty",
        ],
        fields: &[],
        source: include_str!("../templates/collect_at_actor.rs"),
    },
    Template {
        name: "collect_common",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["collect_common", "state", "state_ty", "score"],
        fields: &["collectibles", "actor", "score"],
        source: include_str!("../templates/collect_common.rs"),
    },
    Template {
        name: "collect_special",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "collect_special",
            "open_window",
            "state",
            "state_ty",
            "score",
        ],
        fields: &["sparse", "actor", "score"],
        source: include_str!("../templates/collect_special.rs"),
    },
    Template {
        name: "resolve_contact",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "resolve_contact",
            "on_mode_contact",
            "on_harm_contact",
            "state",
            "state_ty",
        ],
        fields: &["adversaries", "actor"],
        source: include_str!("../templates/resolve_contact.rs"),
    },
    Template {
        name: "mode_contact",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "on_mode_contact",
            "transition_mode",
            "state",
            "state_ty",
            "score",
        ],
        fields: &["modes", "score"],
        source: include_str!("../templates/mode_contact.rs"),
    },
    Template {
        name: "harm_contact",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "on_harm_contact",
            "lose_life",
            "respawn_actor",
            "state",
            "state_ty",
        ],
        fields: &["over"],
        source: include_str!("../templates/harm_contact.rs"),
    },
    Template {
        name: "role_render",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[
            "render",
            "state",
            "state_ty",
            "controls",
            "actor_glyph",
            "actor_up_glyph",
            "actor_down_glyph",
            "actor_left_glyph",
            "actor_right_glyph",
            "adversary_pursue_glyph",
            "adversary_evade_glyph",
            "adversary_return_glyph",
            "collectible_glyph",
            "collectible_special_glyph",
            "wall_glyph",
            "actor_r",
            "actor_g",
            "actor_b",
            "adversary_r",
            "adversary_g",
            "adversary_b",
            "collectible_r",
            "collectible_g",
            "collectible_b",
            "wall_r",
            "wall_g",
            "wall_b",
        ],
        fields: &[
            "width",
            "height",
            "walls",
            "actor",
            "adversaries",
            "modes",
            "collectibles",
            "sparse",
            "lives",
            "score",
            "dir",
        ],
        source: include_str!("../templates/role_render.rs"),
    },
    Template {
        name: "role_render_vector",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[
            "render",
            "state",
            "state_ty",
            "controls",
            "actor_fill",
            "adversary_fill",
            "collectible_fill",
            "wall_fill",
            "bg_fill",
        ],
        fields: &[
            "width",
            "height",
            "walls",
            "actor",
            "adversaries",
            "modes",
            "collectibles",
            "sparse",
            "score",
            "dir",
        ],
        source: include_str!("../templates/role_render_vector.rs"),
    },
    Template {
        name: "role_loop",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "demo_var",
            "state",
            "state_ty",
            "width",
            "height",
            "start_x",
            "start_y",
            "spawn",
            "place_adversaries",
            "adversary_count",
            "advance_clock",
            "release_adversaries",
            "advance_wave_clock",
            "apply_wave_mode",
            "move_actor",
            "advance_adversaries",
            "advance_window",
            "resolve_contact",
            "collect_at_actor",
            "goal_met",
            "render",
            "demo_frames",
            "tick_ms",
        ],
        fields: &[
            "actor",
            "dir",
            "over",
            "score",
            "collectibles",
            "sparse",
            "adversaries",
            "lives",
            "tick",
            "released",
            "wave",
            "wave_clock",
            "modes",
            "mode_window",
        ],
        source: include_str!("../templates/role_loop.rs"),
    },
    Template {
        name: "role_fixture",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state", "state_ty"],
        fields: &[
            "actor",
            "sparse",
            "dir",
            "width",
            "collectibles",
            "adversaries",
            "modes",
            "mode_window",
            "lives",
            "released",
        ],
        source: include_str!("../templates/role_fixture.rs"),
    },
    Template {
        name: "role_contract_tests",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "state_ty",
            "width",
            "height",
            "spawn",
            "place_adversaries",
            "advance_adversaries",
            "advance_clock",
            "release_adversaries",
            "advance_wave_clock",
            "apply_wave_mode",
            "advance_window",
            "collect_at_actor",
            "goal_met",
            "move_actor",
            "resolve_contact",
            "score",
        ],
        fields: &[
            "actor",
            "dir",
            "width",
            "height",
            "collectibles",
            "sparse",
            "score",
            "adversaries",
            "modes",
            "mode_window",
            "over",
            "walls",
            "lives",
            "tick",
            "released",
            "wave",
            "wave_clock",
        ],
        source: include_str!("../templates/role_contract_tests.rs"),
    },
    Template {
        name: "collect_state",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state_ty"],
        fields: &[],
        source: include_str!("../templates/collect_state.rs"),
    },
    Template {
        name: "collect_spawn",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["spawn", "state", "state_ty"],
        fields: &["collectibles", "actor", "height", "width"],
        source: include_str!("../templates/collect_spawn.rs"),
    },
    Template {
        name: "collect_pickup",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["collect_at_actor", "state", "state_ty", "score"],
        fields: &["collectibles", "actor", "score"],
        source: include_str!("../templates/collect_pickup.rs"),
    },
    Template {
        name: "collect_goal",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["goal_met", "state", "state_ty"],
        fields: &["collectibles"],
        source: include_str!("../templates/collect_goal.rs"),
    },
    Template {
        name: "collect_render",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[
            "render",
            "state",
            "state_ty",
            "actor_glyph",
            "actor_up_glyph",
            "actor_down_glyph",
            "actor_left_glyph",
            "actor_right_glyph",
            "collectible_glyph",
            "wall_glyph",
            "actor_r",
            "actor_g",
            "actor_b",
            "collectible_r",
            "collectible_g",
            "collectible_b",
            "wall_r",
            "wall_g",
            "wall_b",
            "controls",
        ],
        fields: &[
            "width",
            "height",
            "walls",
            "actor",
            "collectibles",
            "score",
            "dir",
        ],
        source: include_str!("../templates/collect_render.rs"),
    },
    Template {
        name: "collect_fixture",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state", "state_ty"],
        fields: &["actor", "dir", "collectibles", "width"],
        source: include_str!("../templates/collect_fixture.rs"),
    },
    Template {
        name: "collect_loop",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "demo_var",
            "state",
            "state_ty",
            "width",
            "height",
            "start_x",
            "start_y",
            "spawn",
            "move_actor",
            "collect_at_actor",
            "goal_met",
            "render",
            "demo_frames",
            "tick_ms",
        ],
        fields: &["actor", "dir", "collectibles", "score", "over"],
        source: include_str!("../templates/collect_loop.rs"),
    },
    Template {
        name: "collect_contract_tests",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "state_ty",
            "width",
            "height",
            "walls",
            "spawn",
            "collect_at_actor",
            "goal_met",
            "score",
        ],
        fields: &["actor", "dir", "collectibles", "score", "over"],
        source: include_str!("../templates/collect_contract_tests.rs"),
    },
    Template {
        name: "chase_state",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state_ty"],
        fields: &[],
        source: include_str!("../templates/chase_state.rs"),
    },
    Template {
        name: "chase_placement",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["place_adversaries", "state", "state_ty"],
        fields: &["adversaries"],
        source: include_str!("../templates/chase_placement.rs"),
    },
    Template {
        name: "chase_advance",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["advance_adversaries", "state", "state_ty"],
        fields: &["width", "height", "actor", "adversaries", "walls"],
        source: include_str!("../templates/chase_advance.rs"),
    },
    Template {
        name: "chase_contact",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["resolve_contact", "state", "state_ty"],
        fields: &["adversaries", "actor", "over"],
        source: include_str!("../templates/chase_contact.rs"),
    },
    Template {
        name: "chase_render",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[
            "render",
            "state",
            "state_ty",
            "actor_glyph",
            "actor_up_glyph",
            "actor_down_glyph",
            "actor_left_glyph",
            "actor_right_glyph",
            "adversary_pursue_glyph",
            "collectible_glyph",
            "wall_glyph",
            "actor_r",
            "actor_g",
            "actor_b",
            "adversary_r",
            "adversary_g",
            "adversary_b",
            "collectible_r",
            "collectible_g",
            "collectible_b",
            "wall_r",
            "wall_g",
            "wall_b",
            "controls",
        ],
        fields: &[
            "width",
            "height",
            "walls",
            "actor",
            "dir",
            "adversaries",
            "collectibles",
            "score",
        ],
        source: include_str!("../templates/chase_render.rs"),
    },
    Template {
        name: "chase_render_vector",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[
            "render",
            "state",
            "state_ty",
            "actor_fill",
            "adversary_fill",
            "collectible_fill",
            "wall_fill",
            "bg_fill",
            "controls",
        ],
        fields: &[
            "width",
            "height",
            "walls",
            "actor",
            "dir",
            "adversaries",
            "collectibles",
            "score",
        ],
        source: include_str!("../templates/chase_render_vector.rs"),
    },
    Template {
        name: "chase_loop",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "demo_var",
            "state",
            "state_ty",
            "width",
            "height",
            "start_x",
            "start_y",
            "spawn",
            "place_adversaries",
            "adversary_count",
            "move_actor",
            "advance_adversaries",
            "resolve_contact",
            "collect_at_actor",
            "goal_met",
            "render",
            "demo_frames",
            "tick_ms",
        ],
        fields: &[
            "actor",
            "dir",
            "collectibles",
            "adversaries",
            "score",
            "over",
        ],
        source: include_str!("../templates/chase_loop.rs"),
    },
    Template {
        name: "chase_fixture",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state", "state_ty"],
        fields: &["actor", "dir", "collectibles", "adversaries", "width"],
        source: include_str!("../templates/chase_fixture.rs"),
    },
    Template {
        name: "chase_contract_tests",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "state_ty",
            "width",
            "height",
            "spawn",
            "place_adversaries",
            "advance_adversaries",
            "resolve_contact",
            "collect_at_actor",
            "move_actor",
            "goal_met",
            "score",
        ],
        fields: &[
            "actor",
            "dir",
            "width",
            "height",
            "walls",
            "collectibles",
            "adversaries",
            "score",
            "over",
        ],
        source: include_str!("../templates/chase_contract_tests.rs"),
    },
    Template {
        name: "move_state",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state_ty"],
        fields: &[],
        source: include_str!("../templates/move_state.rs"),
    },
    Template {
        name: "move_render",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[
            "render",
            "state",
            "state_ty",
            "actor_glyph",
            "actor_up_glyph",
            "actor_down_glyph",
            "actor_left_glyph",
            "actor_right_glyph",
            "wall_glyph",
            "actor_r",
            "actor_g",
            "actor_b",
            "wall_r",
            "wall_g",
            "wall_b",
            "controls",
        ],
        fields: &["width", "height", "walls", "actor", "dir", "score"],
        source: include_str!("../templates/move_render.rs"),
    },
    Template {
        name: "move_loop",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "demo_var",
            "state",
            "state_ty",
            "width",
            "height",
            "start_x",
            "start_y",
            "move_actor",
            "render",
            "demo_frames",
            "tick_ms",
        ],
        fields: &["actor", "dir", "score", "over"],
        source: include_str!("../templates/move_loop.rs"),
    },
    Template {
        name: "move_contract_tests",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state_ty", "width", "height", "move_actor"],
        fields: &["width", "height", "walls", "actor", "dir", "score", "over"],
        source: include_str!("../templates/move_contract_tests.rs"),
    },
    Template {
        name: "http_main",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &["method", "path", "body"],
        fields: &[],
        source: include_str!("../templates/http_main.rs"),
    },
    Template {
        name: "sqlite_kv_db",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: include_str!("../templates/sqlite_kv_db.rs"),
    },
    Template {
        name: "sqlite_kv_main",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: include_str!("../templates/sqlite_kv_main.rs"),
    },
    Template {
        name: "tick_clock",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["advance_clock", "state", "state_ty"],
        fields: &["tick"],
        source: include_str!("../templates/tick_clock.rs"),
    },
    Template {
        name: "release_schedule",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "release_adversaries",
            "state",
            "state_ty",
            "release_interval",
        ],
        fields: &["tick", "released", "adversaries"],
        source: include_str!("../templates/release_schedule.rs"),
    },
    Template {
        name: "wave_clock",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["advance_wave_clock", "state", "state_ty", "wave_interval"],
        fields: &["wave_clock", "wave"],
        source: include_str!("../templates/wave_clock.rs"),
    },
    Template {
        name: "wave_mode_rule",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "apply_wave_mode",
            "transition_mode",
            "state",
            "state_ty",
            "wave_evade_ticks",
        ],
        fields: &["wave_clock", "mode_window", "modes"],
        source: include_str!("../templates/wave_mode_rule.rs"),
    },
    Template {
        name: "timed_window",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "open_window",
            "advance_window",
            "on_window_open",
            "on_window_close",
            "state",
            "state_ty",
            "window_ticks",
        ],
        fields: &["mode_window"],
        source: include_str!("../templates/timed_window.rs"),
    },
    Template {
        name: "window_mode_rule",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "on_window_open",
            "on_window_close",
            "transition_mode",
            "state",
            "state_ty",
        ],
        fields: &["modes"],
        source: include_str!("../templates/window_mode_rule.rs"),
    },
    Template {
        name: "resource_pool",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["lose_life", "state", "state_ty", "start_lives"],
        fields: &["lives"],
        source: include_str!("../templates/resource_pool.rs"),
    },
    Template {
        name: "respawn",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["respawn_actor", "state", "state_ty"],
        fields: &["actor", "dir", "mode_window", "modes"],
        source: include_str!("../templates/respawn.rs"),
    },
    Template {
        name: "exhaustion_goal",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["goal_met", "state", "state_ty"],
        fields: &["collectibles", "sparse"],
        source: include_str!("../templates/exhaustion_goal.rs"),
    },
    Template {
        name: "ball_state",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state_ty"],
        fields: &[],
        source: include_str!("../templates/ball_state.rs"),
    },
    Template {
        name: "ball_motion",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state", "state_ty", "paddle_move", "step"],
        fields: &["paddle_x", "paddle_w", "width", "ball", "dir", "height"],
        source: include_str!("../templates/ball_motion.rs"),
    },
    Template {
        name: "center_spawn",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state", "state_ty", "spawn"],
        fields: &["paddle_x", "paddle_w", "width", "ball", "height", "dir"],
        source: include_str!("../templates/center_spawn.rs"),
    },
    Template {
        name: "brick_collision",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &["state", "state_ty", "bricks_fill", "collide", "score"],
        fields: &[
            "width", "height", "ball", "dir", "bricks", "score", "won", "paddle_x", "paddle_w",
            "over",
        ],
        source: include_str!("../templates/brick_collision.rs"),
    },
    Template {
        name: "paddle_render",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &["render", "state", "state_ty", "controls"],
        fields: &[
            "width", "height", "paddle_x", "paddle_w", "ball", "bricks", "score", "won", "over",
        ],
        source: include_str!("../templates/paddle_render.rs"),
    },
    Template {
        name: "paddle_loop",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "demo_var",
            "state",
            "state_ty",
            "width",
            "height",
            "spawn",
            "bricks_fill",
            "paddle_move",
            "step",
            "collide",
            "render",
            "demo_frames",
            "tick_ms",
        ],
        fields: &["won", "over", "score"],
        source: include_str!("../templates/paddle_loop.rs"),
    },
    Template {
        name: "brick_contract_tests",
        effect: EffectKind::Turn,
        backend: TemplateBackend::Rust,
        params: &[
            "state_ty",
            "width",
            "height",
            "spawn",
            "bricks_fill",
            "paddle_move",
            "step",
            "collide",
            "score",
        ],
        fields: &[
            "width", "height", "paddle_x", "paddle_w", "ball", "dir", "bricks", "score", "won",
            "over",
        ],
        source: include_str!("../templates/brick_contract_tests.rs"),
    },
    Template {
        name: "lines_main",
        effect: EffectKind::Read,
        backend: TemplateBackend::Rust,
        params: &["predicate"],
        fields: &[],
        source: include_str!("../templates/lines_main.rs"),
    },
    Template {
        name: "lines_test",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &["binary", "sample", "expected"],
        fields: &[],
        source: include_str!("../templates/lines_test.rs"),
    },
    Template {
        name: "words_main",
        effect: EffectKind::Read,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: include_str!("../templates/words_main.rs"),
    },
    Template {
        name: "words_test",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &["binary", "sample", "expected"],
        fields: &[],
        source: include_str!("../templates/lines_test.rs"),
    },
    Template {
        name: "task_lib",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: include_str!("../templates/task_lib.rs"),
    },
    Template {
        name: "task_store",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: include_str!("../templates/task_store.rs"),
    },
    Template {
        name: "task_main",
        effect: EffectKind::Read,
        backend: TemplateBackend::Rust,
        params: &["binary"],
        fields: &[],
        source: include_str!("../templates/task_main.rs"),
    },
    Template {
        name: "task_test",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &["binary"],
        fields: &[],
        source: include_str!("../templates/task_test.rs"),
    },
    Template {
        name: "marks_ts_test",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: include_str!("../templates/marks_ts_test.ts"),
    },
    Template {
        name: "connect_main",
        effect: EffectKind::Read,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: include_str!("../templates/connect_main.rs"),
    },
    Template {
        name: "connect_test",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: include_str!("../templates/connect_test.rs"),
    },
    Template {
        name: "marks_render",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: include_str!("../templates/marks_render.rs"),
    },
    Template {
        name: "marks_main",
        effect: EffectKind::Read,
        backend: TemplateBackend::Rust,
        params: &["cells"],
        fields: &[],
        source: include_str!("../templates/marks_main.rs"),
    },
    Template {
        name: "marks_test",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: include_str!("../templates/marks_test.rs"),
    },
    Template {
        name: "marks_rect_test",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &["cells", "run"],
        fields: &[],
        source: include_str!("../templates/marks_rect_test.rs"),
    },
    Template {
        name: "counts_main",
        effect: EffectKind::Read,
        backend: TemplateBackend::Rust,
        params: &["limit"],
        fields: &[],
        source: include_str!("../templates/counts_main.rs"),
    },
    Template {
        name: "counts_test",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &["binary", "sample", "expected"],
        fields: &[],
        source: include_str!("../templates/counts_test.rs"),
    },
    Template {
        name: "tick_sleep",
        effect: EffectKind::Sleep,
        backend: TemplateBackend::Rust,
        params: &["ms"],
        fields: &[],
        source: "std::thread::sleep(std::time::Duration::from_millis({ms}));",
    },
    Template {
        name: "frame_home",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: "print!(\"\\x1b[H\");",
    },
    Template {
        name: "screen_clear",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &[],
        fields: &[],
        source: "print!(\"\\x1b[2J\");",
    },
    Template {
        name: "hud_line",
        effect: EffectKind::Write,
        backend: TemplateBackend::Rust,
        params: &["left", "right"],
        fields: &[],
        source: "println!(\"{left} | {right}\");",
    },
    Template {
        name: "doc_title",
        effect: EffectKind::Write,
        backend: TemplateBackend::DocumentGrammar,
        params: &["text"],
        fields: &[],
        source: "# {text}\n",
    },
    Template {
        name: "doc_heading",
        effect: EffectKind::Write,
        backend: TemplateBackend::DocumentGrammar,
        params: &["text"],
        fields: &[],
        source: "## {text}\n",
    },
    Template {
        name: "doc_claim",
        effect: EffectKind::Write,
        backend: TemplateBackend::DocumentGrammar,
        params: &["text", "citation"],
        fields: &[],
        source: "{text} [{citation}]",
    },
    Template {
        name: "doc_evidence",
        effect: EffectKind::Write,
        backend: TemplateBackend::DocumentGrammar,
        params: &["text", "citation"],
        fields: &[],
        source: "{text} [{citation}]",
    },
    Template {
        name: "doc_explanation",
        effect: EffectKind::Write,
        backend: TemplateBackend::DocumentGrammar,
        params: &["text", "citation"],
        fields: &[],
        source: "{text} [{citation}]",
    },
    Template {
        name: "doc_paragraph",
        effect: EffectKind::Write,
        backend: TemplateBackend::DocumentGrammar,
        params: &["text", "citation"],
        fields: &[],
        source: "{text} [{citation}]",
    },
    Template {
        name: "doc_source_entry",
        effect: EffectKind::Write,
        backend: TemplateBackend::DocumentGrammar,
        params: &["number", "citation"],
        fields: &[],
        source: "{number}. {citation}",
    },
    Template {
        name: "doc_join",
        effect: EffectKind::Write,
        backend: TemplateBackend::DocumentGrammar,
        params: &["left", "right"],
        fields: &[],
        source: "{left} {right}",
    },
    Template {
        name: "doc_poem_line",
        effect: EffectKind::Write,
        backend: TemplateBackend::Style,
        params: &["text"],
        fields: &[],
        source: "{text}\n",
    },
];

/// The declared template with this name, if any.
pub fn get(name: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|template| template.name == name)
}

/// Every declared name, for a refusal message.
pub fn names() -> Vec<&'static str> {
    TEMPLATES.iter().map(|template| template.name).collect()
}

/// Validate one binding value against the atom's backend. Rust bindings keep
/// the strict expression check; document/style atoms allow prose punctuation
/// but forbid template structure (braces/newlines).
pub fn validate_binding(backend: TemplateBackend, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("nothing".to_string());
    }
    match backend {
        TemplateBackend::Rust => {
            if value.contains(['{', '}', '"', ';']) || value.len() > 200 || value.contains('\n') {
                Err("an expression with structure".to_string())
            } else {
                Ok(())
            }
        }
        TemplateBackend::DocumentGrammar | TemplateBackend::Style => {
            if value.contains(['{', '}']) || value.contains('\n') || value.len() > 4000 {
                Err("template structure".to_string())
            } else {
                Ok(())
            }
        }
    }
}

/// Bind every hole. A missing binding, an extra binding, or an unbindable
/// value refuses by name; the result is source text, not a guess.
pub fn instantiate(name: &str, bindings: &BTreeMap<&str, String>) -> Result<String, String> {
    let template = get(name).ok_or_else(|| {
        format!(
            "no declared template `{name}`; declared: {}",
            names().join(", ")
        )
    })?;
    for binding in bindings.keys() {
        if !template.params.contains(binding) {
            return Err(format!("template `{name}` has no hole `{binding}`"));
        }
    }
    let mut source = template.source.to_string();
    for param in template.params {
        let value = bindings
            .get(param)
            .ok_or_else(|| format!("template `{name}` needs a value for `{{{param}}}`"))?;
        if value.trim().is_empty() {
            return Err(format!("template `{name}` binds `{{{param}}}` to nothing"));
        }
        validate_binding(template.backend, value)
            .map_err(|reason| format!("template `{name}` binds `{{{param}}}` to {reason}"))?;
        source = source.replace(&format!("{{{param}}}"), value.trim());
    }
    Ok(source)
}

/// A value bound into an atom template when a learned template is composed.
/// `Port` forwards one outer hole; `Const` is a literal that must pass the same
/// no-structure binding check as `instantiate`. Raw source is never admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateBinding {
    Port(String),
    Const(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedTemplateAtom {
    pub template: String,
    pub bindings: BTreeMap<String, TemplateBinding>,
}

/// A learned template is a named composition of declared templates (atoms)
/// with hole forwarding and literal constants. It may replace one emitted
/// template; it cannot carry source text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedTemplate {
    pub name: String,
    pub replaces: Option<String>,
    pub params: Vec<String>,
    pub atoms: Vec<LearnedTemplateAtom>,
    pub sources: Vec<String>,
    pub provenance: Vec<String>,
}

impl LearnedTemplate {
    pub fn atom_names(&self) -> Vec<&str> {
        self.atoms
            .iter()
            .map(|atom| atom.template.as_str())
            .collect()
    }

    /// Literal binding an atom sets for one hole, if any.
    pub fn const_binding(&self, atom_template: &str, hole: &str) -> Option<&str> {
        self.atoms
            .iter()
            .find(|atom| atom.template == atom_template)
            .and_then(|atom| match atom.bindings.get(hole) {
                Some(TemplateBinding::Const(value)) => Some(value.as_str()),
                _ => None,
            })
    }
}

fn valid_binding_value(backend: TemplateBackend, value: &str) -> Result<(), String> {
    validate_binding(backend, value)
}

/// Validate a learned template composition without instantiating it.
pub fn validate_learned_template(template: &LearnedTemplate) -> Result<(), String> {
    if template.name.trim().is_empty() {
        return Err("learned template needs a name".to_string());
    }
    if template.atoms.is_empty() {
        return Err(format!("learned template `{}` has no atoms", template.name));
    }
    let mut seen_params: BTreeMap<&str, ()> = BTreeMap::new();
    for param in &template.params {
        if param.trim().is_empty() {
            return Err(format!(
                "learned template `{}` has an empty param",
                template.name
            ));
        }
        if seen_params.insert(param.as_str(), ()).is_some() {
            return Err(format!(
                "learned template `{}` repeats param `{param}`",
                template.name
            ));
        }
    }
    for atom in &template.atoms {
        let declared = get(&atom.template).ok_or_else(|| {
            format!(
                "learned template `{}` names unknown atom `{}`",
                template.name, atom.template
            )
        })?;
        for key in atom.bindings.keys() {
            if !declared.params.contains(&key.as_str()) {
                return Err(format!(
                    "learned template `{}`: atom `{}` has no hole `{key}`",
                    template.name, atom.template
                ));
            }
        }
        for param in declared.params {
            match atom.bindings.get(*param) {
                Some(TemplateBinding::Const(value)) => {
                    valid_binding_value(declared.backend, value).map_err(|reason| {
                        format!(
                            "learned template `{}`: atom `{}` hole `{param}` {reason}",
                            template.name, atom.template
                        )
                    })?;
                }
                Some(TemplateBinding::Port(port)) => {
                    if !seen_params.contains_key(port.as_str()) {
                        return Err(format!(
                            "learned template `{}`: atom `{}` forwards undeclared port `{port}`",
                            template.name, atom.template
                        ));
                    }
                }
                None => {
                    if !seen_params.contains_key(*param) {
                        return Err(format!(
                            "learned template `{}`: atom `{}` has no binding for `{param}`",
                            template.name, atom.template
                        ));
                    }
                }
            }
        }
    }
    if let Some(replaces) = &template.replaces
        && get(replaces).is_none()
    {
        return Err(format!(
            "learned template `{}` replaces unknown template `{replaces}`",
            template.name
        ));
    }
    Ok(())
}

/// Instantiate a learned template from outer hole values, concatenating its
/// declared atoms. Each atom binding is resolved and validated by
/// `instantiate`; no raw source can enter through a learned template.
pub fn instantiate_learned(
    template: &LearnedTemplate,
    outer: &BTreeMap<&'static str, String>,
) -> Result<String, String> {
    validate_learned_template(template)?;
    for param in &template.params {
        if !outer.contains_key(param.as_str()) {
            return Err(format!(
                "learned template `{}` needs `{param}`",
                template.name
            ));
        }
    }
    let mut parts = Vec::new();
    for atom in &template.atoms {
        let declared = get(&atom.template).ok_or_else(|| {
            format!(
                "learned template `{}` names unknown atom `{}`",
                template.name, atom.template
            )
        })?;
        let mut bindings = BTreeMap::new();
        for param in declared.params {
            let resolved = match atom.bindings.get(*param) {
                Some(TemplateBinding::Const(value)) => value.clone(),
                Some(TemplateBinding::Port(port)) => {
                    outer.get(port.as_str()).cloned().ok_or_else(|| {
                        format!("learned template `{}` needs `{port}`", template.name)
                    })?
                }
                None => outer.get(*param).cloned().ok_or_else(|| {
                    format!("learned template `{}` needs `{param}`", template.name)
                })?,
            };
            bindings.insert(*param, resolved);
        }
        parts.push(instantiate(&atom.template, &bindings)?);
    }
    Ok(parts.join("\n\n"))
}

/// Find the single learned template that replaces `target`, if any.
pub fn learned_replacement<'a>(
    target: &str,
    templates: &'a [LearnedTemplate],
) -> Result<Option<&'a LearnedTemplate>, String> {
    let matches: Vec<&LearnedTemplate> = templates
        .iter()
        .filter(|template| template.replaces.as_deref() == Some(target))
        .collect();
    match matches.len() {
        0 => Ok(None),
        1 => Ok(Some(matches[0])),
        _ => Err(format!(
            "learned template conflict: {} templates replace `{target}`",
            matches.len()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bindings(pairs: &[(&'static str, &str)]) -> BTreeMap<&'static str, String> {
        pairs
            .iter()
            .map(|(key, value)| (*key, value.to_string()))
            .collect()
    }

    #[test]
    fn every_declared_hole_occurs_in_its_source() {
        for template in TEMPLATES {
            for param in template.params {
                assert!(
                    template.source.contains(&format!("{{{param}}}")),
                    "{} declares `{param}` but never uses it",
                    template.name
                );
            }
            assert!(!template.name.is_empty());
            assert!(!template.source.trim().is_empty());
        }
    }

    #[test]
    fn every_state_field_a_template_reads_is_declared() {
        for template in TEMPLATES {
            let mut found = Vec::new();
            for pattern in ["{state}.", "game."] {
                let mut from = 0;
                while let Some(hit) = template.source[from..].find(pattern) {
                    // A path (`./game.ts`) is a module specifier, not a field.
                    let start = from + hit;
                    let before = template.source[..start].chars().next_back();
                    if matches!(before, Some('"') | Some('\'') | Some('/')) {
                        from = start + pattern.len();
                        continue;
                    }
                    let at = start + pattern.len();
                    let field: String = template.source[at..]
                        .chars()
                        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                        .collect();
                    if !field.is_empty() && !found.contains(&field) {
                        found.push(field);
                    }
                    from = at;
                }
            }
            for field in found {
                assert!(
                    template.fields.contains(&field.as_str())
                        || template.params.contains(&field.as_str()),
                    "{} reads `{field}` without declaring it",
                    template.name
                );
            }
        }
    }

    #[test]
    fn a_template_binds_every_hole() {
        let text = instantiate("tick_sleep", &bindings(&[("ms", "33")])).expect("sleep");
        assert_eq!(
            text,
            "std::thread::sleep(std::time::Duration::from_millis(33));"
        );
        let hud = instantiate(
            "hud_line",
            &bindings(&[("left", "score 3"), ("right", "wasd")]),
        )
        .expect("hud");
        assert_eq!(hud, "println!(\"score 3 | wasd\");");
    }

    #[test]
    fn a_missing_or_extra_binding_refuses_by_name() {
        let missing = instantiate("tick_sleep", &BTreeMap::new()).expect_err("missing");
        assert!(missing.contains("`{ms}`"), "{missing}");
        let extra = instantiate("frame_home", &bindings(&[("ms", "1")])).expect_err("extra");
        assert!(extra.contains("no hole `ms`"), "{extra}");
        let absent = instantiate("no_such_template", &BTreeMap::new()).expect_err("absent");
        assert!(absent.contains("no declared template"), "{absent}");
    }

    #[test]
    fn a_structured_binding_refuses() {
        let reason = instantiate("tick_sleep", &bindings(&[("ms", "1; 2")])).expect_err("bad");
        assert!(reason.contains("structure"), "{reason}");
        let quoted = instantiate("hud_line", &bindings(&[("left", "a\"b"), ("right", "c")]))
            .expect_err("quote");
        assert!(quoted.contains("structure"), "{quoted}");
    }

    #[test]
    fn document_atoms_share_the_registry_and_accept_prose_bindings() {
        let claim = instantiate(
            "doc_claim",
            &bindings(&[
                (
                    "text",
                    "Clifford algebras unify reflections. \"Quote\"; yes.",
                ),
                ("citation", "library:test#line:1"),
            ]),
        )
        .expect("document atom");
        assert!(claim.contains("library:test#line:1"), "{claim}");
        let rejected = instantiate(
            "doc_claim",
            &bindings(&[("text", "bad {brace}"), ("citation", "s")]),
        );
        assert!(rejected.is_err());
        let code_rejected = instantiate("tick_sleep", &bindings(&[("ms", "1; 2")]));
        assert!(code_rejected.is_err());
        let template = LearnedTemplate {
            name: "doc_claim_atom".to_string(),
            replaces: None,
            params: vec!["text".to_string(), "citation".to_string()],
            atoms: vec![LearnedTemplateAtom {
                template: "doc_claim".to_string(),
                bindings: BTreeMap::from([
                    (
                        "text".to_string(),
                        TemplateBinding::Port("text".to_string()),
                    ),
                    (
                        "citation".to_string(),
                        TemplateBinding::Port("citation".to_string()),
                    ),
                ]),
            }],
            sources: vec!["guide:test".to_string()],
            provenance: vec![],
        };
        let outer = BTreeMap::from([
            ("text", "A claim; with punctuation.".to_string()),
            ("citation", "span:1".to_string()),
        ]);
        let rendered = instantiate_learned(&template, &outer).expect("doc learned atom");
        assert!(rendered.contains("A claim; with punctuation."));
        assert_eq!(
            get("doc_claim").unwrap().backend,
            TemplateBackend::DocumentGrammar
        );
        assert_eq!(
            get("doc_poem_line").unwrap().backend,
            TemplateBackend::Style
        );
    }

    #[test]
    fn learned_template_composes_atoms_and_refuses_raw_source() {
        let template = LearnedTemplate {
            name: "compact_window".to_string(),
            replaces: Some("timed_window".to_string()),
            params: vec![
                "state".to_string(),
                "state_ty".to_string(),
                "open_window".to_string(),
                "advance_window".to_string(),
                "transition_mode".to_string(),
                "window_ticks".to_string(),
            ],
            atoms: vec![
                LearnedTemplateAtom {
                    template: "timed_window".to_string(),
                    bindings: BTreeMap::from([
                        (
                            "window_ticks".to_string(),
                            TemplateBinding::Const("12".to_string()),
                        ),
                        (
                            "on_window_open".to_string(),
                            TemplateBinding::Const("learned_open".to_string()),
                        ),
                        (
                            "on_window_close".to_string(),
                            TemplateBinding::Const("learned_close".to_string()),
                        ),
                        (
                            "open_window".to_string(),
                            TemplateBinding::Port("open_window".to_string()),
                        ),
                        (
                            "advance_window".to_string(),
                            TemplateBinding::Port("advance_window".to_string()),
                        ),
                        (
                            "state".to_string(),
                            TemplateBinding::Port("state".to_string()),
                        ),
                        (
                            "state_ty".to_string(),
                            TemplateBinding::Port("state_ty".to_string()),
                        ),
                    ]),
                },
                LearnedTemplateAtom {
                    template: "window_mode_rule".to_string(),
                    bindings: BTreeMap::from([
                        (
                            "on_window_open".to_string(),
                            TemplateBinding::Const("learned_open".to_string()),
                        ),
                        (
                            "on_window_close".to_string(),
                            TemplateBinding::Const("learned_close".to_string()),
                        ),
                        (
                            "transition_mode".to_string(),
                            TemplateBinding::Port("transition_mode".to_string()),
                        ),
                        (
                            "state".to_string(),
                            TemplateBinding::Port("state".to_string()),
                        ),
                        (
                            "state_ty".to_string(),
                            TemplateBinding::Port("state_ty".to_string()),
                        ),
                    ]),
                },
            ],
            sources: vec!["digest:test".to_string()],
            provenance: vec!["digest:test#1".to_string()],
        };
        let outer = BTreeMap::from([
            ("state", "game".to_string()),
            ("state_ty", "Game".to_string()),
            ("open_window", "open_window".to_string()),
            ("advance_window", "advance_window".to_string()),
            ("transition_mode", "transition_mode".to_string()),
            ("window_ticks", "24".to_string()),
        ]);
        let source = instantiate_learned(&template, &outer).expect("compose");
        assert!(source.contains("const WINDOW_TICKS: u32 = 12;"), "{source}");
        assert!(
            source.contains("fn learned_open(game: &mut Game)"),
            "{source}"
        );
        assert_eq!(source.matches("fn open_window").count(), 1);
        assert!(
            learned_replacement("timed_window", std::slice::from_ref(&template))
                .unwrap()
                .is_some()
        );
        let mut injected = template.clone();
        injected.atoms[0].bindings.insert(
            "window_ticks".to_string(),
            TemplateBinding::Const("12; panic!()".to_string()),
        );
        assert!(validate_learned_template(&injected).is_err());
        let mut unknown = template;
        unknown.atoms[0].template = "not_a_template".to_string();
        assert!(validate_learned_template(&unknown).is_err());
    }
}
