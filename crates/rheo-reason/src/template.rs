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

/// One declared template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Template {
    pub name: &'static str,
    pub effect: EffectKind,
    /// The holes in `source`, written `{name}`.
    pub params: &'static [&'static str],
    pub source: &'static str,
}

/// The declared vocabulary. Adding a capability is adding a row here and a
/// test; nothing else may claim the name.
pub const TEMPLATES: &[Template] = &[
    Template {
        name: "grid_state",
        effect: EffectKind::Turn,
        params: &["state_ty", "body", "point", "spawn"],
        source: include_str!("../templates/grid_state.rs"),
    },
    Template {
        name: "grid_step",
        effect: EffectKind::Turn,
        params: &["step", "point", "wrap"],
        source: include_str!("../templates/grid_step.rs"),
    },
    Template {
        name: "input_delta",
        effect: EffectKind::Read,
        params: &["delta", "point", "up", "down", "left", "right"],
        source: include_str!("../templates/input_delta.rs"),
    },
    Template {
        name: "prng_not_on_entity",
        effect: EffectKind::Turn,
        params: &["spawn_fn", "body", "point", "multiplier", "increment"],
        source: include_str!("../templates/prng_not_on_entity.rs"),
    },
    Template {
        name: "terminal_render",
        effect: EffectKind::Write,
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
        source: include_str!("../templates/terminal_render.rs"),
    },
    Template {
        name: "tick_loop",
        effect: EffectKind::Turn,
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
        source: include_str!("../templates/grid_loop.rs"),
    },
    Template {
        name: "grid_contract_tests",
        effect: EffectKind::Turn,
        params: &["width", "height", "score_step", "spawn_fn"],
        source: include_str!("../templates/grid_contract_tests.rs"),
    },
    Template {
        name: "falling_state",
        effect: EffectKind::Turn,
        params: &["state_ty"],
        source: include_str!("../templates/falling_state.rs"),
    },
    Template {
        name: "falling_shape",
        effect: EffectKind::Turn,
        params: &["state", "state_ty", "kinds"],
        source: include_str!("../templates/falling_shape.rs"),
    },
    Template {
        name: "gravity_step",
        effect: EffectKind::Turn,
        params: &["step", "state", "state_ty", "lock", "spawn"],
        source: include_str!("../templates/gravity_step.rs"),
    },
    Template {
        name: "piece_spawn",
        effect: EffectKind::Turn,
        params: &[
            "spawn",
            "state",
            "state_ty",
            "multiplier",
            "increment",
            "kinds",
        ],
        source: include_str!("../templates/piece_spawn.rs"),
    },
    Template {
        name: "piece_lock",
        effect: EffectKind::Turn,
        params: &["lock", "state", "state_ty", "clear", "score"],
        source: include_str!("../templates/piece_lock.rs"),
    },
    Template {
        name: "line_clear",
        effect: EffectKind::Turn,
        params: &["clear", "state", "state_ty"],
        source: include_str!("../templates/line_clear.rs"),
    },
    Template {
        name: "falling_render",
        effect: EffectKind::Write,
        params: &["render", "state", "state_ty", "controls"],
        source: include_str!("../templates/falling_render.rs"),
    },
    Template {
        name: "falling_loop",
        effect: EffectKind::Turn,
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
        source: include_str!("../templates/falling_loop.rs"),
    },
    Template {
        name: "falling_contract_tests",
        effect: EffectKind::Turn,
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
        source: include_str!("../templates/falling_contract_tests.rs"),
    },
    Template {
        name: "maze_state",
        effect: EffectKind::Turn,
        params: &["state_ty"],
        source: include_str!("../templates/maze_state.rs"),
    },
    Template {
        name: "maze_walls",
        effect: EffectKind::Turn,
        params: &["state", "state_ty"],
        source: include_str!("../templates/maze_walls.rs"),
    },
    Template {
        name: "maze_step",
        effect: EffectKind::Turn,
        params: &["step", "state", "state_ty"],
        source: include_str!("../templates/maze_step.rs"),
    },
    Template {
        name: "scatter_pellets",
        effect: EffectKind::Turn,
        params: &["spawn", "state", "state_ty"],
        source: include_str!("../templates/scatter_pellets.rs"),
    },
    Template {
        name: "chase_step",
        effect: EffectKind::Turn,
        params: &["ghosts_start", "chase", "state", "state_ty"],
        source: include_str!("../templates/chase_step.rs"),
    },
    Template {
        name: "pellet_collect",
        effect: EffectKind::Turn,
        params: &["collect", "state", "state_ty", "score"],
        source: include_str!("../templates/pellet_collect.rs"),
    },
    Template {
        name: "maze_render",
        effect: EffectKind::Write,
        params: &["render", "state", "state_ty", "controls"],
        source: include_str!("../templates/maze_render.rs"),
    },
    Template {
        name: "maze_loop",
        effect: EffectKind::Turn,
        params: &[
            "demo_var",
            "state",
            "state_ty",
            "width",
            "height",
            "spawn",
            "ghosts_start",
            "ghost_count",
            "step",
            "chase",
            "collect",
            "render",
            "demo_frames",
            "tick_ms",
        ],
        source: include_str!("../templates/maze_loop.rs"),
    },
    Template {
        name: "maze_contract_tests",
        effect: EffectKind::Turn,
        params: &[
            "state_ty",
            "width",
            "height",
            "spawn",
            "ghosts_start",
            "chase",
            "collect",
            "score",
        ],
        source: include_str!("../templates/maze_contract_tests.rs"),
    },
    Template {
        name: "tick_sleep",
        effect: EffectKind::Sleep,
        params: &["ms"],
        source: "std::thread::sleep(std::time::Duration::from_millis({ms}));",
    },
    Template {
        name: "frame_home",
        effect: EffectKind::Write,
        params: &[],
        source: "print!(\"\\x1b[H\");",
    },
    Template {
        name: "screen_clear",
        effect: EffectKind::Write,
        params: &[],
        source: "print!(\"\\x1b[2J\");",
    },
    Template {
        name: "hud_line",
        effect: EffectKind::Write,
        params: &["left", "right"],
        source: "println!(\"{left} | {right}\");",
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
        if value.contains(['{', '}', '"', ';']) || value.len() > 200 || value.contains('\n') {
            return Err(format!(
                "template `{name}` binds `{{{param}}}` to an expression with structure"
            ));
        }
        source = source.replace(&format!("{{{param}}}"), value.trim());
    }
    Ok(source)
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
}
