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
//! the same components; the name is only a label. Components are composed from
//! the high-level form concepts in [`crate::form`].

use crate::kinetic::KineticPlan;
use crate::learned::{LearnedContext, LearnedContribution};
use crate::presentation::Presentation;
use crate::spatial::Layout;
use crate::template::LearnedTemplate;

/// Generic tick/state parameters supplied by the request. They change
/// constants, never the composed form set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanConfig {
    pub lives: u32,
    pub adversaries: u32,
    pub release_interval: u32,
    pub wave_interval: u32,
    pub wave_evade_ticks: u32,
    pub window_ticks: u32,
}

impl Default for PlanConfig {
    fn default() -> Self {
        Self {
            lives: 3,
            adversaries: 4,
            release_interval: 16,
            wave_interval: 60,
            wave_evade_ticks: 8,
            window_ticks: 24,
        }
    }
}

impl PlanConfig {
    pub fn parse(lower: &str) -> Self {
        let mut config = Self::default();
        if let Some(value) = config_value(lower, "lives") {
            config.lives = value;
        }
        if let Some(value) = adversary_count(lower) {
            config.adversaries = value.max(1);
        }
        if let Some(value) = config_value(lower, "release") {
            config.release_interval = value.max(1);
        }
        if let Some(value) = config_value(lower, "wave") {
            config.wave_interval = value.max(1);
        }
        if let Some(value) = config_value(lower, "wave_evade") {
            config.wave_evade_ticks = value;
        }
        if let Some(value) = config_value(lower, "window") {
            config.window_ticks = value;
        }
        config
    }
}

/// A number word or digit immediately before a role noun: `two chasing
/// ghosts`, `3 monsters`, `4 adversaries`. This is a plan parameter, not a
/// game-name branch.
fn adversary_count(lower: &str) -> Option<u32> {
    let tokens: Vec<&str> = lower
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    let cues = [
        "ghost",
        "ghosts",
        "monster",
        "monsters",
        "enemy",
        "enemies",
        "adversary",
        "adversaries",
        "pursuer",
        "pursuers",
    ];
    for (index, token) in tokens.iter().enumerate() {
        if !cues.contains(token) {
            continue;
        }
        for back in 1..=2 {
            let Some(candidate) = index.checked_sub(back).and_then(|at| tokens.get(at)) else {
                break;
            };
            let value = match *candidate {
                "one" | "a" | "an" => Some(1),
                "two" => Some(2),
                "three" => Some(3),
                "four" => Some(4),
                "five" => Some(5),
                "six" => Some(6),
                "seven" => Some(7),
                "eight" => Some(8),
                "nine" => Some(9),
                other => other.parse::<u32>().ok(),
            };
            if let Some(value) = value {
                return Some(value);
            }
        }
    }
    None
}

fn config_value(lower: &str, key: &str) -> Option<u32> {
    for token in lower.split_whitespace() {
        let token = token.trim_matches(|ch: char| matches!(ch, ',' | ';' | '.' | '(' | ')'));
        let Some(rest) = token.strip_prefix(key) else {
            continue;
        };
        let Some(rest) = rest.strip_prefix('=').or_else(|| rest.strip_prefix(':')) else {
            continue;
        };
        if let Ok(value) = rest.parse::<u32>() {
            return Some(value);
        }
    }
    None
}

/// Backend surface a plan projects to. Grid is the form-composed game loop;
/// the other surfaces route non-game applications through the same plan and
/// learned-form machinery.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CliSurface {
    Lines { predicate: String },
    Words,
    Counts { limit: usize },
    Tasks,
    Neighbour { width: u32, height: u32 },
    Retry { attempts: u32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanSurface {
    Grid,
    Board {
        columns: usize,
        rows: usize,
        run: usize,
        gravity: bool,
        binary: String,
        main_template: String,
        test_template: String,
    },
    Cli(CliSurface),
    Http {
        method: String,
        path: String,
        body: String,
    },
    Storage {
        engine: String,
    },
}

impl PlanSurface {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Board { .. } => "board",
            Self::Cli(_) => "cli",
            Self::Http { .. } => "http",
            Self::Storage { .. } => "storage",
        }
    }
}

/// A whole-program plan: the components and the obligation each discharges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramPlan {
    pub name: String,
    /// The application surface this plan emits (grid game, board, CLI, HTTP,
    /// storage). All surfaces share components, learned forms and receipts.
    pub surface: PlanSurface,
    /// Explicit visual vocabulary supplied by the request.
    pub presentation: Presentation,
    /// Generic timing/resource parameters supplied by the request.
    pub config: PlanConfig,
    /// Spatial form and its concrete layout for board/world programs.
    pub spatial: Option<Layout>,
    /// Kinetic state-machine forms that make role states renderable.
    pub kinetic: Option<KineticPlan>,
    /// Global-library model id, when learned forms are attached.
    pub learned_model: Option<String>,
    /// Participatory query receipt: active demand, selected forms and latent
    /// eligible forms with their activation conditions.
    pub participation: crate::form_spec::FormParticipation,
    /// Learned library forms that contributed to this plan.
    pub learned: Vec<LearnedContribution>,
    /// Validated learned template compositions that override emitted templates.
    pub learned_templates: Vec<LearnedTemplate>,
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
    /// Auxiliary templates this component requires.
    pub support: Vec<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComponentKind {
    State,
    Board,
    Motion,
    Spawn,
    Growth,
    Collision,
    /// Full rows removed and the rows above shifted down.
    Clear,
    /// An adversary that moves on its own.
    Adversary,
    /// A finite resource/life pool.
    Resource,
    /// A release or timed wave schedule.
    Schedule,
    /// A timed power/mode window.
    Power,
    /// Win/lose exhaustion goal.
    Goal,
    Input,
    Score,
    Render,
    Loop,
    /// Parse/read a stream or request into values.
    Parse,
    /// Check an invariant or gate a transition.
    Validate,
    /// Filter, count, aggregate, or otherwise transform values.
    Transform,
    /// Persist state to a file or database.
    Persist,
    /// Dispatch a request/command to a handler.
    Route,
    /// Emit a response or rendered value.
    Respond,
    /// Program entrypoint/template driver.
    Entry,
    /// Place a mark or piece on a board.
    Place,
    /// Detect a win/terminal condition.
    Win,
    /// Alternate turns/players.
    Turn,
    /// Retry/backoff policy for a network operation.
    Retry,
    /// Agent follows a declared path.
    Path,
    /// Projectile launched by a tower/unit.
    Projectile,
    /// Resource/tower placement on a board.
    Placement,
}

impl ComponentKind {
    pub fn label(self) -> &'static str {
        match self {
            ComponentKind::State => "state",
            ComponentKind::Board => "board",
            ComponentKind::Motion => "motion",
            ComponentKind::Spawn => "spawn",
            ComponentKind::Growth => "growth",
            ComponentKind::Collision => "collision",
            ComponentKind::Clear => "clear",
            ComponentKind::Adversary => "adversary",
            ComponentKind::Resource => "resource",
            ComponentKind::Schedule => "schedule",
            ComponentKind::Power => "power",
            ComponentKind::Goal => "goal",
            ComponentKind::Input => "input",
            ComponentKind::Score => "score",
            ComponentKind::Render => "render",
            ComponentKind::Loop => "loop",
            ComponentKind::Parse => "parse",
            ComponentKind::Validate => "validate",
            ComponentKind::Transform => "transform",
            ComponentKind::Persist => "persist",
            ComponentKind::Route => "route",
            ComponentKind::Respond => "respond",
            ComponentKind::Entry => "entry",
            ComponentKind::Place => "place",
            ComponentKind::Win => "win",
            ComponentKind::Turn => "turn",
            ComponentKind::Retry => "retry",
            ComponentKind::Path => "path",
            ComponentKind::Projectile => "projectile",
            ComponentKind::Placement => "placement",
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

/// Compile a feature sentence into a composed program plan.
pub fn plan_program(request: &str) -> Result<ProgramPlan, String> {
    let presentation = Presentation::parse(request, None)?;
    let lower = crate::presentation::planning_text(request);
    let (width, height) = grid(&lower).ok_or("a plan needs a grid: `<width>x<height>`")?;
    let name = name(&lower);
    let keys = controls(&lower);
    let families = input_families(&lower);
    let mut plan =
        crate::form::compose_plan(request, &name, width, height, keys, families, presentation)?;
    plan.config = PlanConfig::parse(&lower);
    refresh_participation(&mut plan, &LearnedContext::default());
    Ok(plan)
}

/// Compile a plan and attach compatible forms learned from the global library.
pub fn plan_program_with_learned(
    request: &str,
    learned: &LearnedContext,
) -> Result<ProgramPlan, String> {
    let mut plan = plan_program(request)?;
    attach_learned(&mut plan, learned)?;
    Ok(plan)
}

/// Attach learned forms to any application plan through the one pipeline:
/// structure, template replacement, then plan-level matching. Only roles that
/// change a plan/template/layout/test digest carry a causal witness; the rest
/// stay labelled commentary.
pub fn attach_learned(
    plan: &mut ProgramPlan,
    learned: &LearnedContext,
) -> Result<Vec<LearnedContribution>, String> {
    let before_plan = plan_fingerprint(plan);
    let mut contributions = Vec::new();
    let structure = crate::learned::apply_structure(plan, learned)?;
    let after_structure = plan_fingerprint(plan);
    for mut contribution in structure {
        let scope = match contribution.scheme.as_str() {
            "spatial" => "layout",
            "kinetic" => "kinetic",
            _ => "plan",
        };
        if before_plan != after_structure {
            contribution.witness = Some(crate::learned::LearnedWitness {
                scope,
                before: before_plan.clone(),
                after: after_structure.clone(),
            });
        }
        contributions.push(contribution);
    }
    let templates = crate::learned::resolve_templates(plan, learned)?;
    let after_templates = plan_fingerprint(plan);
    for mut contribution in templates {
        if after_structure != after_templates {
            contribution.witness = Some(crate::learned::LearnedWitness {
                scope: "template",
                before: after_structure.clone(),
                after: after_templates.clone(),
            });
        }
        contributions.push(contribution);
    }
    let matched = crate::learned::match_plan(plan, learned)?;
    let after_match = plan_fingerprint(plan);
    let replay_digest = |items: &[LearnedContribution]| -> String {
        let mut text = String::new();
        for item in items {
            if let Some(replay) = &item.replay {
                text.push_str(&replay.rule);
                text.push('>');
                text.push_str(&replay.derived);
                text.push(';');
            }
        }
        format!("{:016x}", crate::canonical::fnv1a64(text.as_bytes()))
    };
    let before_replay = replay_digest(&contributions);
    let mut with_match = contributions;
    with_match.extend(matched);
    let after_replay = replay_digest(&with_match);
    for contribution in &mut with_match {
        if contribution.scheme != "spatial"
            && contribution.scheme != "kinetic"
            && contribution.scheme != "template"
            && contribution.replay.is_some()
            && before_replay != after_replay
        {
            contribution.witness = Some(crate::learned::LearnedWitness {
                scope: "test",
                before: before_replay.clone(),
                after: after_replay.clone(),
            });
        } else if contribution.witness.is_none() && before_plan != after_match {
            // A match-only contribution does not change code/plan structure;
            // leave it as commentary unless it has a concrete scope above.
        }
    }
    plan.learned = with_match;
    plan.learned_model = learned.model_id.clone();
    refresh_participation(plan, learned);
    Ok(plan.learned.clone())
}

/// Construct an application plan surface (board/CLI/HTTP/storage) with the
/// same component/learned-form representation as a grid plan.
pub fn application_plan(
    name: &str,
    surface: PlanSurface,
    mut components: Vec<ProgramComponent>,
) -> ProgramPlan {
    components.sort_by_key(|component| component.kind);
    let mut plan = ProgramPlan {
        name: name.to_string(),
        surface,
        presentation: Presentation::terminal(),
        config: PlanConfig::default(),
        spatial: None,
        kinetic: None,
        learned_model: None,
        participation: crate::form_spec::FormParticipation::default(),
        learned: Vec::new(),
        learned_templates: Vec::new(),
        width: 0,
        height: 0,
        controls: None,
        input_families: Vec::new(),
        start: (0, 0),
        score_step: 0,
        components,
    };
    refresh_participation(&mut plan, &LearnedContext::default());
    plan
}

/// Attach learned forms to an already constructed application plan.
pub fn apply_learned(
    mut plan: ProgramPlan,
    learned: &LearnedContext,
) -> Result<ProgramPlan, String> {
    attach_learned(&mut plan, learned)?;
    Ok(plan)
}

impl ProgramPlan {
    /// Active-information movement graph for this plan: every emitted component
    /// and support artifact cites an active form or learned premise.
    pub fn active_information(
        &self,
    ) -> Result<crate::holomovement::ActiveInformationGraph, String> {
        crate::holomovement::ActiveInformationGraph::from_plan(self)
    }

    /// Recompute this plan's participation receipt against a supplied catalog
    /// (for example a catalog pruned by a form retraction).
    pub fn refresh_participation_with_catalog(&mut self, catalog: &crate::form_spec::FormCatalog) {
        let demand = crate::learned::plan_form_demand(self);
        self.participation = catalog.participation(&demand);
    }

    /// Limited-mirror report for this plan's surface: active forms, latent
    /// omitted forms and revision triggers.
    pub fn mirror_report(&self) -> crate::holomovement::MirrorReport {
        crate::holomovement::mirror_report_from_participation(
            &self.participation,
            self.surface.label(),
        )
    }
}

/// Recompute the plan's participatory query receipt from the active catalog.
fn refresh_participation(plan: &mut ProgramPlan, learned: &LearnedContext) {
    let demand = crate::learned::plan_form_demand(plan);
    let catalog = crate::form_spec::FormCatalog::from_context(learned);
    plan.participation = catalog.participation(&demand);
}

/// Deterministic digest of the plan's structural surface (used in causal
/// learned-form witnesses; excludes learned metadata itself).
pub fn plan_fingerprint(plan: &ProgramPlan) -> String {
    let mut text = format!(
        "surface={:?};name={};size={}x{};score={};start={:?};",
        plan.surface, plan.name, plan.width, plan.height, plan.score_step, plan.start
    );
    for component in &plan.components {
        text.push_str(&format!(
            "{:?}:{:?}:{}:{}:{};",
            component.kind,
            component.realization,
            component.obligation,
            component.params.join(","),
            component.support.join(",")
        ));
    }
    if let Some(spatial) = &plan.spatial {
        text.push_str(&format!(
            "layout={:?}:{:?}:{:?};",
            spatial.form, spatial.rows, spatial.atoms
        ));
    }
    if let Some(kinetic) = &plan.kinetic {
        text.push_str(&format!(
            "kinetic={:?}:{:?}:{:?};",
            kinetic.forms, kinetic.states, kinetic.transitions
        ));
    }
    if !plan.learned_templates.is_empty() {
        for template in &plan.learned_templates {
            text.push_str(&format!(
                "template={}:{:?};",
                template.name, template.replaces
            ));
        }
    }
    format!("{:016x}", crate::canonical::fnv1a64(text.as_bytes()))
}

/// The emitted-output digest of a plan: its shape/component fingerprint plus
/// the generated learned-law replay contract. A higher connector that emits a
/// contract test changes this digest; a receipt-only re-binding does not.
pub fn plan_output_digest(plan: &ProgramPlan) -> String {
    let replay = crate::learned::replay_source(plan).unwrap_or_default();
    let payload = format!("{}|{replay}", plan_fingerprint(plan));
    format!("{:016x}", crate::canonical::fnv1a64(payload.as_bytes()))
}

/// A template is claimed only when the registry declares it.
#[cfg(test)]
fn template_or_missing(name: &'static str) -> Realization {
    match crate::template::get(name) {
        Some(_) => Realization::Template(name),
        None => Realization::Missing(format!("template `{name}` not declared")),
    }
}

/// The holes a declared template must be bound with; empty when absent.
#[cfg(test)]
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
    fn a_role_count_before_an_adversary_noun_sets_the_plan_parameter() {
        let plan =
            plan_program("a 20x15 dungeon where a hero avoids two chasing ghosts and keeps score")
                .expect("plan");
        assert_eq!(plan.config.adversaries, 2);
        let default = plan_program("a 20x15 maze with ghosts, score, arrows").expect("plan");
        assert_eq!(default.config.adversaries, 4);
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
                ComponentKind::State,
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
            vec![
                "grid_state",
                "prng_not_on_entity",
                "terminal_render",
                "tick_loop"
            ]
        );
        assert_eq!(snake.summary(), (5, 4, 0), "{:?}", snake.components);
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
        let breakout = plan_program("a 20x20 breakout with a paddle, a ball, bricks, and score")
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
        assert!(
            breakout.components.iter().any(|component| {
                component.realization == Realization::Template("center_spawn")
            })
        );
        assert!(
            breakout.components.iter().any(|component| {
                component.realization == Realization::Template("paddle_render")
            })
        );
        assert!(
            breakout
                .components
                .iter()
                .any(|component| { component.realization == Realization::Template("paddle_loop") })
        );
        assert_eq!(breakout.summary(), (2, 6, 0));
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
            support: Vec::new(),
        };
        assert_eq!(component.realization, Realization::Template("tick_sleep"));
        assert_eq!(component.realization_label(), "template: tick_sleep {ms}");
    }

    #[test]
    fn config_changes_parameters_not_the_composed_forms() {
        let plan = plan_program(
            "a 20x20 maze with ghosts, pellets, score, arrows lives=7 release=3 wave=20 wave_evade=4 window=12",
        )
        .expect("plan");
        assert_eq!(plan.config.lives, 7);
        assert_eq!(plan.config.release_interval, 3);
        assert_eq!(plan.config.wave_interval, 20);
        assert_eq!(plan.config.wave_evade_ticks, 4);
        assert_eq!(plan.config.window_ticks, 12);
        let plain = plan_program(
            "a 20x20 maze with power pellets, ghosts, lives, release waves, score, arrows",
        )
        .expect("plain");
        assert_eq!(plan.components, plain.components);
    }

    #[test]
    fn a_plan_needs_a_grid() {
        assert!(plan_program("a snake that wraps").is_err());
    }
}
