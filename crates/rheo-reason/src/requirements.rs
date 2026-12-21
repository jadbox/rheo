//! Typed requirement extraction from prose before concept selection.
//!
//! The extractor reads obligations (movement, blocking, collection, pursuit,
//! path following, projectiles, placement), never product names. Unknown domain
//! nouns are named refusals instead of being silently mapped to a nearby game.

use crate::presentation::planning_text;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Requirements {
    pub pickup: bool,
    pub adversary: bool,
    pub falling: bool,
    pub paddle: bool,
    pub wrap: bool,
    pub bounce: bool,
    pub obstacle: bool,
    pub mover: bool,
    pub walled_motion: bool,
    pub path_following: bool,
    pub projectile: bool,
    pub resource_placement: bool,
    pub unsupported_domain: Option<&'static str>,
}

impl Requirements {
    pub fn parse(request: &str) -> Self {
        let lower = planning_text(request);
        let contains = |words: &[&str]| words.iter().any(|cue| lower.contains(cue));
        let pickup = contains(&["pellet", "dot", "coin", "gem", "collect"]);
        let adversary = contains(&["ghost", "enem", "adversar", "monster"]);
        let falling = contains(&["falling", "gravity", "falls", "drops"]);
        let paddle = paddle_game(&lower);
        let wrap = lower.contains("wrap");
        let bounce = lower.contains("bounc") || lower.contains("reflect");
        let obstacle = contains(&["wall", "maze", "obstacle", "block"]);
        let mover = contains(&["snake", "head", "player", "moves", "wasd", "hero"]);
        let path_following = contains(&[
            "follows a path",
            "following a path",
            "follow a path",
            "path-following",
            "path following",
            "along a path",
            "on a path",
            "waypoints",
            "patrol route",
        ]);
        let projectile = contains(&[
            "projectile",
            "projectiles",
            "shoots",
            "shoot ",
            "bullets",
            "bullet",
            "laser",
            "fires at",
            "fire at",
        ]);
        let resource_placement = contains(&[
            "resource placement",
            "place towers",
            "places towers",
            "tower placement",
            "builds towers",
            "builds on the board",
            "places units",
        ]);
        let unsupported_domain = [
            "tower defense",
            "platformer",
            "first-person shooter",
            "roguelike",
            "multiplayer",
            "mmo",
            "sudoku",
            "chess",
        ]
        .iter()
        .copied()
        .find(|domain| {
            if domain.contains(' ') {
                lower.contains(domain)
            } else {
                lower
                    .split(|ch: char| !ch.is_ascii_alphanumeric())
                    .any(|token| token == *domain)
            }
        });
        let walled_motion = (obstacle && mover) || pickup || adversary || path_following;
        Self {
            pickup,
            adversary,
            falling,
            paddle,
            wrap,
            bounce,
            obstacle,
            mover,
            walled_motion,
            path_following,
            projectile,
            resource_placement,
            unsupported_domain,
        }
    }

    /// A typed name for the first unsupported domain, if any.
    pub fn refusal(&self) -> Option<String> {
        self.unsupported_domain.map(|domain| {
            format!("unsupported domain noun: `{domain}`; no declared concept composes this domain")
        })
    }
}

fn paddle_game(lower: &str) -> bool {
    lower.contains("paddle") && lower.contains("ball") && lower.contains("brick")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obligations_are_extracted_without_product_names() {
        let req = Requirements::parse(
            "a 12x12 frobnicator where a hero collects coins and avoids three monsters",
        );
        assert!(req.walled_motion);
        assert!(req.pickup);
        assert!(req.adversary);
        assert_eq!(req.unsupported_domain, None);

        let walls = Requirements::parse("a 12x12 maze where a player moves with arrow keys");
        assert!(walls.obstacle && walls.mover && walls.walled_motion);
        assert!(!walls.pickup && !walls.adversary);
    }

    #[test]
    fn missing_concepts_and_unsupported_domains_are_typed() {
        let path = Requirements::parse("enemies follow a path and collect coins");
        assert!(path.path_following);
        let tower = Requirements::parse("a tower defense game with coins and waves");
        assert_eq!(tower.unsupported_domain, Some("tower defense"));
        assert!(
            tower
                .refusal()
                .is_some_and(|text| text.contains("tower defense"))
        );
    }
}
