//! Presentation: an explicit visual vocabulary supplied by the request.
//!
//! The program forms decide *which roles exist* in the world (actor,
//! adversary, collectible, wall). They do not decide how a role looks. A
//! presentation maps each role to a glyph and/or vector shape; when the request
//! names no presentation, the default is a neutral terminal skin. A vector
//! shape such as `ghost` appears only when the request supplies it.
//!
//! This keeps graphics a supplied input, not something the planner claims to
//! reason out.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresentationStyle {
    Terminal,
    VectorSvg,
}

impl PresentationStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Terminal => "terminal",
            Self::VectorSvg => "vector-svg",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Actor,
    Adversary,
    Collectible,
    Wall,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Self::Actor => "actor",
            Self::Adversary => "adversary",
            Self::Collectible => "collectible",
            Self::Wall => "wall",
        }
    }

    fn parse(token: &str) -> Option<Self> {
        match token.to_ascii_lowercase().as_str() {
            "actor" | "player" => Some(Self::Actor),
            "adversary" | "enemy" => Some(Self::Adversary),
            "collectible" | "collectible_pellet" | "pellet" => Some(Self::Collectible),
            "wall" => Some(Self::Wall),
            _ => None,
        }
    }
}

/// Declared vector shape vocabulary. Shapes are generic drawing primitives;
/// selecting `Ghost` is an explicit presentation choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VectorShape {
    Circle,
    Dot,
    Ring,
    Square,
    Block,
    Triangle,
    Diamond,
    Ghost,
    Wedge,
}

impl VectorShape {
    fn parse(token: &str) -> Option<Self> {
        match token.to_ascii_lowercase().as_str() {
            "circle" => Some(Self::Circle),
            "dot" => Some(Self::Dot),
            "ring" => Some(Self::Ring),
            "square" => Some(Self::Square),
            "block" => Some(Self::Block),
            "triangle" => Some(Self::Triangle),
            "diamond" => Some(Self::Diamond),
            "ghost" => Some(Self::Ghost),
            "wedge" => Some(Self::Wedge),
            _ => None,
        }
    }

    /// Stable numeric code passed to a declared renderer template.
    pub fn code(self) -> u8 {
        match self {
            Self::Circle => 0,
            Self::Dot => 1,
            Self::Ring => 2,
            Self::Square => 3,
            Self::Block => 4,
            Self::Triangle => 5,
            Self::Diamond => 6,
            Self::Ghost => 7,
            Self::Wedge => 8,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntitySkin {
    pub glyph: char,
    /// ANSI foreground colour, rendered by the terminal template.
    pub rgb: (u8, u8, u8),
    pub fill: String,
    pub shape: VectorShape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presentation {
    pub style: PresentationStyle,
    pub skins: BTreeMap<Role, EntitySkin>,
    /// State-selected terminal glyphs (`actor.right=>`), supplied explicitly.
    pub glyph_variants: BTreeMap<(Role, String), char>,
}

impl Presentation {
    pub fn terminal() -> Self {
        let mut skins = BTreeMap::new();
        for (role, glyph, rgb, fill, shape) in [
            (
                Role::Actor,
                '@',
                (255, 220, 0),
                "#ffdc50",
                VectorShape::Circle,
            ),
            (
                Role::Adversary,
                'E',
                (255, 79, 79),
                "#ff4f4f",
                VectorShape::Diamond,
            ),
            (
                Role::Collectible,
                '.',
                (255, 232, 163),
                "#ffe8a3",
                VectorShape::Dot,
            ),
            (
                Role::Wall,
                '#',
                (47, 85, 255),
                "#2f55ff",
                VectorShape::Block,
            ),
        ] {
            skins.insert(
                role,
                EntitySkin {
                    glyph,
                    rgb,
                    fill: fill.to_string(),
                    shape,
                },
            );
        }
        Self {
            style: PresentationStyle::Terminal,
            skins,
            glyph_variants: BTreeMap::new(),
        }
    }

    pub fn skin(&self, role: Role) -> &EntitySkin {
        self.skins
            .get(&role)
            .expect("every role has a default skin")
    }

    /// The explicit glyph for a role state, or the role's base glyph.
    pub fn glyph_for(&self, role: Role, state: &str) -> char {
        self.glyph_variants
            .get(&(role, state.to_ascii_lowercase()))
            .copied()
            .unwrap_or(self.skin(role).glyph)
    }

    /// Refuse a state glyph no composed kinetic form can render.
    pub fn check_states(&self, surface: &str) -> Result<(), String> {
        match crate::kinetic::plan_for_surface(surface) {
            Some(plan) => self.check_states_against(&plan),
            None if self.glyph_variants.is_empty() => Ok(()),
            None => Err(format!(
                "presentation states have no kinetic form in `{surface}`"
            )),
        }
    }

    /// Check state glyphs against a resolved or induced kinetic plan.
    pub fn check_states_against(
        &self,
        plan: &crate::kinetic::KineticPlan,
    ) -> Result<(), String> {
        for (role, state) in self.glyph_variants.keys() {
            if !plan.supports_state(role.label(), state) {
                return Err(format!(
                    "presentation state `{}.{state}` has no kinetic form",
                    role.label()
                ));
            }
        }
        Ok(())
    }

    pub fn vector() -> Self {
        let mut presentation = Self::terminal();
        presentation.style = PresentationStyle::VectorSvg;
        presentation.skins.insert(
            Role::Actor,
            EntitySkin {
                shape: VectorShape::Circle,
                ..presentation.skin(Role::Actor).clone()
            },
        );
        presentation.skins.insert(
            Role::Adversary,
            EntitySkin {
                shape: VectorShape::Diamond,
                ..presentation.skin(Role::Adversary).clone()
            },
        );
        presentation.skins.insert(
            Role::Collectible,
            EntitySkin {
                shape: VectorShape::Dot,
                ..presentation.skin(Role::Collectible).clone()
            },
        );
        presentation.skins.insert(
            Role::Wall,
            EntitySkin {
                shape: VectorShape::Block,
                ..presentation.skin(Role::Wall).clone()
            },
        );
        presentation
    }

    /// Parse a request and an optional explicit `graphics:` field.
    ///
    /// Inline syntax: `graphics: vector-svg adversary=ghost actor=wedge`.
    /// Bare vector cues (`vector sprites`, `svg sprites`) select the style
    /// only; role shapes still default to neutral primitives.
    pub fn parse(request: &str, explicit: Option<&str>) -> Result<Self, String> {
        let mut specs = crate::directives::clauses(request, "graphics:");
        if let Some(explicit) = explicit
            && !explicit.trim().is_empty()
        {
            specs.push(explicit.trim().to_string());
        }

        let mut style: Option<PresentationStyle> = None;
        let mut shapes = BTreeMap::new();
        let mut glyphs = BTreeMap::new();
        let mut variants = BTreeMap::new();
        for spec in &specs {
            for token in spec.split(|ch: char| ch.is_whitespace() || ch == ';' || ch == ',') {
                let token = token.trim();
                if token.is_empty() {
                    continue;
                }
                if let Some((role, value)) = token.split_once('=') {
                    let role = role.trim();
                    let (role, state) = match role.split_once('.') {
                        Some((role, state)) => (role, Some(state.trim().to_ascii_lowercase())),
                        None => (role, None),
                    };
                    let role = Role::parse(role)
                        .ok_or_else(|| format!("unsupported presentation role: `{role}`"))?;
                    let value = value.trim();
                    if let Some(state) = state {
                        let glyph = parse_glyph(value).ok_or_else(|| {
                            format!("unsupported presentation state glyph: `{value}`")
                        })?;
                        variants.insert((role, state), glyph);
                        continue;
                    }
                    if let Some(shape) = VectorShape::parse(value) {
                        shapes.insert(role, shape);
                    } else if let Some(glyph) = parse_glyph(value) {
                        glyphs.insert(role, glyph);
                    } else {
                        return Err(format!("unsupported presentation shape: `{value}`"));
                    }
                    continue;
                }
                match token.to_ascii_lowercase().as_str() {
                    "vector-svg" | "vector" | "svg" => {
                        set_style(&mut style, PresentationStyle::VectorSvg)?
                    }
                    "terminal" | "ascii" | "text" => {
                        set_style(&mut style, PresentationStyle::Terminal)?
                    }
                    other => {
                        return Err(format!("unsupported presentation token: `{other}`"));
                    }
                }
            }
        }
        if style.is_none() {
            let text_without_specs = planning_text(request);
            let vector_cue = [
                "vector-svg",
                "vector svg",
                "vector sprites",
                "vector sprite",
                "vector graphics",
                "vector graphic",
                "svg sprites",
                "svg sprite",
            ]
            .iter()
            .any(|cue| text_without_specs.contains(cue));
            if vector_cue {
                style = Some(PresentationStyle::VectorSvg);
            }
        }
        let style = style.unwrap_or(PresentationStyle::Terminal);
        if !shapes.is_empty() && style != PresentationStyle::VectorSvg {
            return Err("a presentation shape needs `vector-svg`".to_string());
        }
        if (!glyphs.is_empty() || !variants.is_empty()) && style != PresentationStyle::Terminal {
            return Err("a presentation glyph needs `terminal`".to_string());
        }
        let mut presentation = match style {
            PresentationStyle::Terminal => Presentation::terminal(),
            PresentationStyle::VectorSvg => Presentation::vector(),
        };
        for (role, shape) in shapes {
            if let Some(skin) = presentation.skins.get_mut(&role) {
                skin.shape = shape;
            }
        }
        for (role, glyph) in glyphs {
            if let Some(skin) = presentation.skins.get_mut(&role) {
                skin.glyph = glyph;
            }
        }
        presentation.glyph_variants = variants;
        Ok(presentation)
    }
}

fn set_style(style: &mut Option<PresentationStyle>, next: PresentationStyle) -> Result<(), String> {
    match style {
        Some(current) if *current != next => Err(format!(
            "conflicting presentation styles: {} and {}",
            current.label(),
            next.label()
        )),
        _ => {
            *style = Some(next);
            Ok(())
        }
    }
}

fn parse_glyph(value: &str) -> Option<char> {
    let mut chars = value.chars();
    let glyph = chars.next()?;
    if chars.next().is_some() || !glyph.is_ascii_graphic() {
        return None;
    }
    if matches!(glyph, '\'' | '"' | '\\' | '{' | '}' | ';') {
        return None;
    }
    Some(glyph)
}

/// The request's planning text: lowercased, with explicit directives
/// removed so presentation words never select program forms.
pub fn planning_text(request: &str) -> String {
    crate::directives::planning_text(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_a_neutral_terminal_skin() {
        let presentation =
            Presentation::parse("a 20x20 maze with ghosts, pellets", None).expect("presentation");
        assert_eq!(presentation.style, PresentationStyle::Terminal);
        assert_eq!(presentation.skin(Role::Actor).glyph, '@');
        assert_eq!(presentation.skin(Role::Adversary).glyph, 'E');
        assert_eq!(
            presentation.skin(Role::Adversary).shape,
            VectorShape::Diamond
        );
    }

    #[test]
    fn vector_style_alone_does_not_infer_a_ghost_shape() {
        let presentation =
            Presentation::parse("a 20x20 maze with ghost sprites, vector sprites", None)
                .expect("presentation");
        assert_eq!(presentation.style, PresentationStyle::VectorSvg);
        assert_eq!(
            presentation.skin(Role::Adversary).shape,
            VectorShape::Diamond
        );
    }

    #[test]
    fn shape_is_selected_only_by_an_explicit_graphics_directive() {
        let presentation = Presentation::parse(
            "a 20x20 maze with ghosts, pellets, score graphics: vector-svg actor=wedge adversary=ghost",
            None,
        )
        .expect("presentation");
        assert_eq!(presentation.style, PresentationStyle::VectorSvg);
        assert_eq!(presentation.skin(Role::Actor).shape, VectorShape::Wedge);
        assert_eq!(presentation.skin(Role::Adversary).shape, VectorShape::Ghost);
        assert_eq!(presentation.skin(Role::Collectible).shape, VectorShape::Dot);
    }

    #[test]
    fn unknown_presentation_tokens_and_shapes_refuse_by_name() {
        let error = Presentation::parse("a 20x20 maze graphics: vector-svg adversary=blob", None)
            .expect_err("shape");
        assert!(
            error.contains("unsupported presentation shape: `blob`"),
            "{error}"
        );
        let error = Presentation::parse("a 20x20 maze graphics: sparkle", None).expect_err("token");
        assert!(
            error.contains("unsupported presentation token: `sparkle`"),
            "{error}"
        );
        let error = Presentation::parse("a 20x20 maze graphics: terminal adversary=ghost", None)
            .expect_err("style");
        assert!(error.contains("needs `vector-svg`"), "{error}");
    }

    #[test]
    fn planning_text_drops_graphics_so_shapes_do_not_select_forms() {
        let text =
            planning_text("a 20x30 snake with food, score graphics: vector-svg adversary=ghost");
        assert!(!text.contains("ghost"), "{text}");
        assert!(text.contains("snake"), "{text}");
    }

    #[test]
    fn terminal_glyphs_are_supplied_explicitly() {
        let presentation = Presentation::parse(
            "a 20x20 maze with ghosts, pellets graphics: terminal actor=C adversary=M collectible=o wall=#",
            None,
        )
        .expect("presentation");
        assert_eq!(presentation.style, PresentationStyle::Terminal);
        assert_eq!(presentation.skin(Role::Actor).glyph, 'C');
        assert_eq!(presentation.skin(Role::Adversary).glyph, 'M');
        assert_eq!(presentation.skin(Role::Collectible).glyph, 'o');
        assert_eq!(presentation.skin(Role::Wall).glyph, '#');
        let error = Presentation::parse(
            "a 20x20 maze with ghosts graphics: vector-svg actor=C",
            None,
        )
        .expect_err("glyph on vector");
        assert!(error.contains("glyph needs `terminal`"), "{error}");
    }

    #[test]
    fn state_selected_glyphs_are_parsed_and_default_to_the_base_skin() {
        let presentation = Presentation::parse(
            "a 20x20 maze with ghosts graphics: terminal actor=C actor.right=> actor.left=< adversary=M",
            None,
        )
        .expect("presentation");
        assert_eq!(presentation.glyph_for(Role::Actor, "left"), '<');
        assert_eq!(presentation.glyph_for(Role::Actor, "right"), '>');
        assert_eq!(presentation.glyph_for(Role::Actor, "up"), 'C');
        assert_eq!(presentation.glyph_for(Role::Adversary, "chase"), 'M');
    }

    #[test]
    fn a_state_glyph_without_a_kinetic_form_refuses_by_name() {
        let ok = Presentation::parse(
            "a 20x20 maze with ghosts graphics: terminal actor.right=> adversary.evade=W collectible.special=o",
            None,
        )
        .expect("presentation");
        assert!(ok.check_states("maze_surface").is_ok());
        let unsupported = Presentation::parse(
            "a 20x20 maze with ghosts graphics: terminal adversary.frightened=W",
            None,
        )
        .expect("presentation");
        let error = unsupported.check_states("maze_surface").expect_err("no kinetic form");
        assert!(error.contains("adversary.frightened"), "{error}");
        assert!(error.contains("no kinetic form"), "{error}");
    }

    #[test]
    fn explicit_graphics_field_behaves_like_an_inline_clause() {
        let presentation = Presentation::parse(
            "a 20x20 maze with ghosts",
            Some("vector-svg; adversary=ghost"),
        )
        .expect("presentation");
        assert_eq!(presentation.style, PresentationStyle::VectorSvg);
        assert_eq!(presentation.skin(Role::Adversary).shape, VectorShape::Ghost);
    }
}
