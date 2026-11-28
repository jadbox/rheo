//! One sentence → a **program plan**: components selected by effect signature.
//!
//! This is separate from the bounded action planner in [`crate::plan`], which
//! searches a `.rhl` catalog for a goal. A program plan decomposes a feature
//! sentence into the parts of a stateful program and names how each part is
//! discharged.
//!
//! No game name selects a component. A request supplies a grid, a motion mode,
//! a spawn, a growth or collision rule, controls, a score, and the render and
//! tick effects. Snake, pong, and a frobnicator with the same behaviors produce
//! the same component kinds; the name is only a label.

/// A whole-program plan: the components and the obligation each discharges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramPlan {
    pub name: String,
    pub components: Vec<ProgramComponent>,
}

/// One component of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramComponent {
    pub kind: ComponentKind,
    pub obligation: String,
    pub realization: Realization,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComponentKind {
    Board,
    Motion,
    Spawn,
    Growth,
    Collision,
    Input,
    Score,
    Render,
    Loop,
}

impl ComponentKind {
    pub fn label(self) -> &'static str {
        match self {
            ComponentKind::Board => "board",
            ComponentKind::Motion => "motion",
            ComponentKind::Spawn => "spawn",
            ComponentKind::Growth => "growth",
            ComponentKind::Collision => "collision",
            ComponentKind::Input => "input",
            ComponentKind::Score => "score",
            ComponentKind::Render => "render",
            ComponentKind::Loop => "loop",
        }
    }
}

/// How a component's obligation is discharged today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Realization {
    /// An existing law (named) can synthesize or explain it.
    Derived(&'static str),
    /// A declared engine template (named) instantiates it.
    Template(&'static str),
    /// Nothing in the vocabulary yet; the reason is the next vocabulary item.
    Missing(String),
}

impl Realization {
    pub fn label(&self) -> String {
        match self {
            Realization::Derived(law) => format!("derived: {law}"),
            Realization::Template(name) => format!("template: {name}"),
            Realization::Missing(reason) => format!("missing: {reason}"),
        }
    }
}

/// Compile a feature sentence into a program plan.
pub fn plan_program(request: &str) -> Result<ProgramPlan, String> {
    let lower = request.to_lowercase();
    let (width, height) = grid(&lower).ok_or("a plan needs a grid: `<width>x<height>`")?;
    let name = name(&lower);
    let mut components = vec![ProgramComponent {
        kind: ComponentKind::Board,
        obligation: format!("`0 <= x < {width}` and `0 <= y < {height}`"),
        realization: Realization::Derived("literal board size"),
    }];
    components.push(motion(&lower));
    if lower.contains("food") {
        components.push(ProgramComponent {
            kind: ComponentKind::Spawn,
            obligation: "the spawn is on the board and not on an occupied cell".to_string(),
            realization: undeclared("prng_not_on_entity"),
        });
    } else if lower.contains("ball") {
        components.push(ProgramComponent {
            kind: ComponentKind::Spawn,
            obligation: "the ball starts at the center with a velocity".to_string(),
            realization: undeclared("center_spawn"),
        });
    }
    if lower.contains("grow") || lower.contains("eats") {
        components.push(ProgramComponent {
            kind: ComponentKind::Growth,
            obligation: "the body gains one cell and the tail is kept".to_string(),
            realization: Realization::Missing(
                "state mutation: insert a head, keep the tail".to_string(),
            ),
        });
    }
    if lower.contains("paddle") || lower.contains("collide") {
        components.push(ProgramComponent {
            kind: ComponentKind::Collision,
            obligation: "a contact changes the velocity or the score".to_string(),
            realization: Realization::Missing("a contact rule over state".to_string()),
        });
    }
    if let Some(controls) = controls(&lower) {
        components.push(ProgramComponent {
            kind: ComponentKind::Input,
            obligation: format!(
                "each `{controls}` key maps to one direction, and no immediate reversal"
            ),
            realization: Realization::Derived("literal dispatch"),
        });
    }
    if lower.contains("score") {
        components.push(ProgramComponent {
            kind: ComponentKind::Score,
            obligation: "the score increases by a fixed step on an event".to_string(),
            realization: Realization::Derived("literal arithmetic"),
        });
    }
    components.push(ProgramComponent {
        kind: ComponentKind::Render,
        obligation: "every board cell and the hud are written once per turn".to_string(),
        realization: undeclared("terminal_render"),
    });
    components.push(ProgramComponent {
        kind: ComponentKind::Loop,
        obligation: "one turn per tick, with input drained before the step".to_string(),
        realization: undeclared("tick_loop"),
    });
    Ok(ProgramPlan { name, components })
}

/// A template the vocabulary names but does not yet declare.
fn undeclared(name: &str) -> Realization {
    Realization::Missing(format!("template `{name}` not declared"))
}

impl ProgramPlan {
    /// `(derived, declared template, missing)` component counts.
    pub fn summary(&self) -> (usize, usize, usize) {
        let mut counts = (0usize, 0usize, 0usize);
        for component in &self.components {
            match component.realization {
                Realization::Derived(_) => counts.0 += 1,
                Realization::Template(_) => counts.1 += 1,
                Realization::Missing(_) => counts.2 += 1,
            }
        }
        counts
    }
}

fn motion(lower: &str) -> ProgramComponent {
    if lower.contains("wrap") {
        ProgramComponent {
            kind: ComponentKind::Motion,
            obligation: "the head stays on the board after a move".to_string(),
            realization: Realization::Derived("conditional chain"),
        }
    } else if lower.contains("bounc") || lower.contains("reflect") {
        ProgramComponent {
            kind: ComponentKind::Motion,
            obligation: "the velocity reflects at an edge".to_string(),
            realization: Realization::Missing("reflect a velocity at an edge".to_string()),
        }
    } else {
        ProgramComponent {
            kind: ComponentKind::Motion,
            obligation: "the head moves by one cell per turn".to_string(),
            realization: Realization::Missing("a declared motion law".to_string()),
        }
    }
}

fn controls(lower: &str) -> Option<&'static str> {
    ["wasd", "arrows", "hjkl", "ijkl"]
        .into_iter()
        .find(|keys| lower.contains(keys))
}

/// Does the text carry a `<width>x<height>` grid?
pub fn has_grid(text: &str) -> bool {
    grid(&text.to_lowercase()).is_some()
}

/// The first `<width>x<height>` with plain digits on both sides.
fn grid(lower: &str) -> Option<(u32, u32)> {
    for token in lower.split(|ch: char| !(ch.is_ascii_digit() || ch == 'x')) {
        let Some((width, height)) = token.split_once('x') else {
            continue;
        };
        let (Ok(width), Ok(height)) = (width.parse(), height.parse()) else {
            continue;
        };
        if width > 0 && height > 0 {
            return Some((width, height));
        }
    }
    None
}

/// The request's own noun: the first word that is neither an article nor the
/// grid token. `a 30x15 snake that wraps` is `snake`.
fn name(lower: &str) -> String {
    lower
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .filter(|word| !word.is_empty())
        .find(|word| {
            !matches!(*word, "a" | "an" | "the")
                && !word.split_once('x').is_some_and(|(left, right)| {
                    !left.is_empty()
                        && !right.is_empty()
                        && left.chars().all(|ch| ch.is_ascii_digit())
                        && right.chars().all(|ch| ch.is_ascii_digit())
                })
        })
        .unwrap_or("grid-world")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(plan: &ProgramPlan) -> Vec<ComponentKind> {
        plan.components
            .iter()
            .map(|component| component.kind)
            .collect()
    }

    #[test]
    fn a_grid_world_plan_is_selected_by_effects_not_by_name() {
        let snake =
            plan_program("a 30x15 snake that wraps, eats food, grows, keeps score, wasd controls")
                .expect("snake plan");
        assert_eq!(snake.name, "snake");
        assert_eq!(
            kinds(&snake),
            vec![
                ComponentKind::Board,
                ComponentKind::Motion,
                ComponentKind::Spawn,
                ComponentKind::Growth,
                ComponentKind::Input,
                ComponentKind::Score,
                ComponentKind::Render,
                ComponentKind::Loop,
            ]
        );
        let frobnicator = plan_program(
            "a 30x15 frobnicator that wraps, eats food, grows, keeps score, wasd controls",
        )
        .expect("frobnicator plan");
        assert_eq!(
            kinds(&snake),
            kinds(&frobnicator),
            "the game name must not select components"
        );
        // A template is claimed only when it is declared. Today none is.
        assert!(
            snake
                .components
                .iter()
                .all(|component| !matches!(component.realization, Realization::Template(_)))
        );
        assert_eq!(snake.summary(), (4, 0, 4), "{:?}", snake.components);
    }

    #[test]
    fn pong_uses_the_same_vocabulary() {
        let pong =
            plan_program("a 40x20 pong with two paddles, a bouncing ball, keeps score, arrows")
                .expect("pong plan");
        let kinds = kinds(&pong);
        assert!(kinds.contains(&ComponentKind::Board));
        assert!(kinds.contains(&ComponentKind::Motion));
        assert!(kinds.contains(&ComponentKind::Spawn));
        assert!(kinds.contains(&ComponentKind::Collision));
        assert!(kinds.contains(&ComponentKind::Input));
        assert!(kinds.contains(&ComponentKind::Score));
        assert!(kinds.contains(&ComponentKind::Render));
        assert!(kinds.contains(&ComponentKind::Loop));
        assert_eq!(pong.name, "pong");
        assert!(!kinds.contains(&ComponentKind::Growth));
    }

    #[test]
    fn a_plan_needs_a_grid() {
        assert!(plan_program("a snake that wraps").is_err());
    }
}
