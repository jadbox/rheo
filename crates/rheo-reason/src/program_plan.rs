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
    /// The request's grid, once parsed.
    pub width: u32,
    pub height: u32,
    /// The first declared key family (`wasd`, `arrows`, `hjkl`), if any.
    pub controls: Option<&'static str>,
    /// Every distinct declared key family, in deterministic order.
    pub input_families: Vec<&'static str>,
    /// The planned starting cell for the actor, when the family has one.
    pub start: (i32, i32),
    /// The score a declared event awards; a plan parameter, not a guess.
    pub score_step: i64,
    pub components: Vec<ProgramComponent>,
}

/// One component of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramComponent {
    pub kind: ComponentKind,
    pub obligation: String,
    pub realization: Realization,
    /// The holes a declared template must be bound with.
    pub params: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComponentKind {
    Board,
    Motion,
    Spawn,
    Growth,
    Collision,
    /// Full rows removed and the rows above shifted down.
    Clear,
    /// An adversary that moves on its own.
    Adversary,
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
            ComponentKind::Clear => "clear",
            ComponentKind::Adversary => "adversary",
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

impl ProgramComponent {
    /// The realization, with a declared template's holes.
    pub fn realization_label(&self) -> String {
        let mut label = self.realization.label();
        if !self.params.is_empty() {
            label.push_str(&format!(" {{{}}}", self.params.join(", ")));
        }
        label
    }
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
    let keys = controls(&lower);
    let families = input_families(&lower);
    // The motion decides the family, not the game's name: a falling piece
    // needs a gravity step and a piece-aware render and loop.
    let falling = lower.contains("falling")
        || lower.contains("gravity")
        || lower.contains("falls")
        || lower.contains("drops");
    // An adversary means a maze: walls block, and the render and loop carry
    // the adversary. Still structural cues, not a game's name.
    let adversary = lower.contains("ghost") || lower.contains("enem") || lower.contains("adversar");
    let paddle = paddle_game(&lower);
    let mut components = vec![ProgramComponent {
        kind: ComponentKind::Board,
        obligation: format!("`0 <= x < {width}` and `0 <= y < {height}`"),
        realization: Realization::Derived("literal board size"),
        params: Vec::new(),
    }];
    components.push(motion(&lower, falling, adversary));
    if lower.contains("food") {
        components.push(ProgramComponent {
            kind: ComponentKind::Spawn,
            obligation: "the spawn is on the board and not on an occupied cell".to_string(),
            realization: template_or_missing("prng_not_on_entity"),
            params: template_params("prng_not_on_entity"),
        });
    } else if lower.contains("piece") || lower.contains("block") || lower.contains("tetromino") {
        components.push(ProgramComponent {
            kind: ComponentKind::Spawn,
            obligation: "a new piece starts at the top in a free column".to_string(),
            realization: template_or_missing("piece_spawn"),
            params: template_params("piece_spawn"),
        });
    } else if lower.contains("pellet") || lower.contains("dot") || lower.contains("coin") {
        components.push(ProgramComponent {
            kind: ComponentKind::Spawn,
            obligation: "collectibles fill the free cells of the board".to_string(),
            realization: template_or_missing("scatter_pellets"),
            params: template_params("scatter_pellets"),
        });
    } else if lower.contains("ball") {
        components.push(ProgramComponent {
            kind: ComponentKind::Spawn,
            obligation: "the ball starts at the center with a velocity".to_string(),
            realization: template_or_missing("center_spawn"),
            params: template_params("center_spawn"),
        });
    }
    if lower.contains("grow") || lower.contains("tail") || lower.contains("length") {
        components.push(ProgramComponent {
            kind: ComponentKind::Growth,
            obligation: "the body gains one cell and the tail is kept".to_string(),
            realization: Realization::Derived("state mutation"),
            params: Vec::new(),
        });
    }
    if lower.contains("pellet") || lower.contains("collect") {
        components.push(ProgramComponent {
            kind: ComponentKind::Collision,
            obligation: "a contact removes the collectible and scores it".to_string(),
            realization: template_or_missing("pellet_collect"),
            params: template_params("pellet_collect"),
        });
    } else if lower.contains("brick") && (lower.contains("paddle") || lower.contains("ball")) {
        components.push(ProgramComponent {
            kind: ComponentKind::Collision,
            obligation: "a paddle returns the ball and a brick hit removes the brick and scores"
                .to_string(),
            realization: template_or_missing("brick_collision"),
            params: template_params("brick_collision"),
        });
    } else if lower.contains("paddle") || lower.contains("collide") {
        components.push(ProgramComponent {
            kind: ComponentKind::Collision,
            obligation: "a contact changes the velocity or the score".to_string(),
            realization: Realization::Missing("a contact rule over state".to_string()),
            params: Vec::new(),
        });
    }
    if lower.contains("line clear")
        || lower.contains("clears lines")
        || lower.contains("clear lines")
        || lower.contains("clear full")
    {
        components.push(ProgramComponent {
            kind: ComponentKind::Clear,
            obligation: "a full row is removed and the rows above shift down".to_string(),
            realization: template_or_missing("line_clear"),
            params: template_params("line_clear"),
        });
    }
    if adversary {
        components.push(ProgramComponent {
            kind: ComponentKind::Adversary,
            obligation: "an adversary moves one cell per turn".to_string(),
            realization: template_or_missing("chase_step"),
            params: template_params("chase_step"),
        });
    }
    if let Some(controls) = keys {
        components.push(ProgramComponent {
            kind: ComponentKind::Input,
            obligation: format!(
                "each `{controls}` key maps to one direction, and no immediate reversal"
            ),
            realization: Realization::Derived("literal dispatch"),
            params: Vec::new(),
        });
    }
    if lower.contains("score") {
        components.push(ProgramComponent {
            kind: ComponentKind::Score,
            obligation: "the score increases by a fixed step on an event".to_string(),
            realization: Realization::Derived("literal arithmetic"),
            params: Vec::new(),
        });
    }
    let render_template = if paddle {
        "paddle_render"
    } else if adversary {
        "maze_render"
    } else if falling {
        "falling_render"
    } else {
        "terminal_render"
    };
    let loop_template = if paddle {
        "paddle_loop"
    } else if adversary {
        "maze_loop"
    } else if falling {
        "falling_loop"
    } else {
        "tick_loop"
    };
    components.push(ProgramComponent {
        kind: ComponentKind::Render,
        obligation: "every board cell and the hud are written once per turn".to_string(),
        realization: template_or_missing(render_template),
        params: template_params(render_template),
    });
    components.push(ProgramComponent {
        kind: ComponentKind::Loop,
        obligation: "one turn per tick, with input drained before the step".to_string(),
        realization: template_or_missing(loop_template),
        params: template_params(loop_template),
    });
    let start = if adversary {
        ((width / 2) as i32, height as i32 - 2)
    } else if falling {
        ((width / 2) as i32, 0)
    } else {
        ((width / 2) as i32, (height / 2) as i32)
    };
    Ok(ProgramPlan {
        name,
        width,
        height,
        controls: keys,
        input_families: families,
        start,
        score_step: if lower.contains("line clear")
            || lower.contains("clears lines")
            || lower.contains("clear lines")
            || lower.contains("clear full")
        {
            100
        } else {
            10
        },
        components,
    })
}

/// A template is claimed only when the registry declares it.
fn template_or_missing(name: &'static str) -> Realization {
    match crate::template::get(name) {
        Some(_) => Realization::Template(name),
        None => Realization::Missing(format!("template `{name}` not declared")),
    }
}

/// The holes a declared template must be bound with; empty when absent.
fn template_params(name: &str) -> Vec<&'static str> {
    crate::template::get(name)
        .map(|template| template.params.to_vec())
        .unwrap_or_default()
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

/// Whether the request names something that moves of its own accord. A grid
/// with marks and no mover has no motion component at all.
fn names_a_mover(lower: &str) -> bool {
    ["snake", "head", "player", "moves", "wasd"]
        .iter()
        .any(|mover| lower.contains(mover))
}

/// Whether the request names an obstacle. A wall is not an edge: clamping a
/// move to the board still walks through it, so the plain motion is not the
/// whole law.
fn names_an_obstacle(lower: &str) -> bool {
    ["wall", "maze", "obstacle", "block"]
        .iter()
        .any(|obstacle| lower.contains(obstacle))
}

/// A paddle, a ball, and bricks are the behavioral signature of a
/// paddle-ball-brick board; the game's name selects nothing.
fn paddle_game(lower: &str) -> bool {
    lower.contains("paddle") && lower.contains("ball") && lower.contains("brick")
}

fn motion(lower: &str, falling: bool, adversary: bool) -> ProgramComponent {
    let (obligation, realization, params): (&str, Realization, Vec<&'static str>) = if adversary {
        (
            "the player moves one cell unless a wall blocks",
            template_or_missing("maze_step"),
            template_params("maze_step"),
        )
    } else if falling {
        (
            "the piece falls one row per tick until it is blocked",
            template_or_missing("gravity_step"),
            template_params("gravity_step"),
        )
    } else if paddle_game(lower) {
        (
            "the paddle moves horizontally and the ball reflects at edges and bricks",
            template_or_missing("ball_motion"),
            template_params("ball_motion"),
        )
    } else if lower.contains("wrap") {
        (
            "the head stays on the board after a move",
            Realization::Derived("conditional chain"),
            Vec::new(),
        )
    } else if lower.contains("bounc") || lower.contains("reflect") {
        (
            "the velocity reflects at an edge",
            Realization::Missing("reflect a velocity at an edge".to_string()),
            Vec::new(),
        )
    } else if names_an_obstacle(lower) {
        (
            "the player moves one cell unless a wall blocks",
            Realization::Missing("an obstacle law: a wall blocks the move".to_string()),
            Vec::new(),
        )
    } else if names_a_mover(lower) {
        // A plain one-cell motion needs one edge law: the head is clamped to
        // the board, so a move into a wall is refused rather than wrapped. It
        // is declared only when the request names a mover — a grid game that
        // places marks has no motion at all.
        (
            "the head moves by one cell per turn and stays on the board",
            Realization::Derived("clamp law"),
            Vec::new(),
        )
    } else {
        (
            "the head moves by one cell per turn",
            Realization::Missing("a declared motion law".to_string()),
            Vec::new(),
        )
    };
    ProgramComponent {
        kind: ComponentKind::Motion,
        obligation: obligation.to_string(),
        realization,
        params,
    }
}

fn controls(lower: &str) -> Option<&'static str> {
    ["wasd", "arrows", "arrow", "hjkl", "ijkl"]
        .into_iter()
        .find(|keys| lower.contains(keys))
}

fn input_families(lower: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    if lower.contains("wasd") {
        out.push("wasd");
    }
    if lower.contains("arrow") {
        out.push("arrows");
    }
    if lower.contains("hjkl") {
        out.push("hjkl");
    }
    if lower.contains("ijkl") {
        out.push("ijkl");
    }
    out
}

/// Does the text carry a `<width>x<height>` grid?
/// Returns `true` when `grid(&text.to_lowercase())` is present.
pub fn has_grid(text: &str) -> bool {
    grid(&text.to_lowercase()).is_some()
}

/// The first `<width>x<height>` with plain digits on both sides.
pub fn grid(lower: &str) -> Option<(u32, u32)> {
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
        // A template is claimed only when it is declared.
        let claimed: Vec<_> = snake
            .components
            .iter()
            .filter_map(|component| match component.realization {
                Realization::Template(name) => Some(name),
                _ => None,
            })
            .collect();
        assert_eq!(
            claimed,
            vec!["prng_not_on_entity", "terminal_render", "tick_loop"]
        );
        assert_eq!(snake.summary(), (5, 3, 0), "{:?}", snake.components);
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
    fn a_paddle_ball_brick_plan_is_selected_by_behavior_not_name() {
        let breakout =
            plan_program("a 20x20 breakout with a paddle, a ball, bricks, and score")
                .expect("breakout plan");
        let frobnicator =
            plan_program("a 20x20 frobnicator with a paddle, a ball, bricks, and score")
                .expect("frobnicator plan");
        let shape = |plan: &ProgramPlan| -> Vec<(ComponentKind, Realization)> {
            plan.components
                .iter()
                .map(|component| (component.kind, component.realization.clone()))
                .collect()
        };
        assert_eq!(shape(&breakout), shape(&frobnicator));
        assert!(breakout.components.iter().any(|component| {
            component.kind == ComponentKind::Motion
                && component.realization == Realization::Template("ball_motion")
        }));
        assert!(breakout.components.iter().any(|component| {
            component.kind == ComponentKind::Collision
                && component.realization == Realization::Template("brick_collision")
        }));
        assert!(breakout.components.iter().any(|component| {
            component.realization == Realization::Template("center_spawn")
        }));
        assert!(breakout.components.iter().any(|component| {
            component.realization == Realization::Template("paddle_render")
        }));
        assert!(breakout.components.iter().any(|component| {
            component.realization == Realization::Template("paddle_loop")
        }));
        assert_eq!(breakout.summary(), (2, 5, 0));
        // The name alone claims no component.
        let name_only = plan_program("a 20x20 breakout with score").expect("plan");
        assert!(name_only.components.iter().any(|component| {
            component.kind == ComponentKind::Motion
                && matches!(component.realization, Realization::Missing(_))
        }));
    }

    #[test]
    fn a_declared_template_is_claimed_with_its_holes() {
        let component = ProgramComponent {
            kind: ComponentKind::Loop,
            obligation: "one turn per tick".to_string(),
            realization: template_or_missing("tick_sleep"),
            params: template_params("tick_sleep"),
        };
        assert_eq!(component.realization, Realization::Template("tick_sleep"));
        assert_eq!(component.realization_label(), "template: tick_sleep {ms}");
    }

    #[test]
    fn a_plan_needs_a_grid() {
        assert!(plan_program("a snake that wraps").is_err());
    }
}
