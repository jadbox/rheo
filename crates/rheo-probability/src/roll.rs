//! Seeded dice rolls.
//!
//! A roll is a *sample*, not an observation: it carries the seed that produced
//! it so the same roll can be reproduced. The generator is SplitMix64 with
//! rejection sampling for an unbiased face.

use crate::space::{Kind, Space};
use std::hash::{BuildHasher, Hasher};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roll {
    pub space: Space,
    pub faces: Vec<u32>,
    pub seed: u64,
    pub explicit_seed: bool,
    /// The parsed event and whether this roll satisfies it.
    pub event: Option<(String, bool)>,
}

impl Roll {
    pub fn notation(&self) -> String {
        self.space.notation()
    }

    /// The sum of the faces.
    /// Returns the sum of `self.faces`.
    pub fn total(&self) -> u32 {
        self.faces.iter().sum()
    }

    pub fn render(&self) -> String {
        let faces = self
            .faces
            .iter()
            .map(|face| self.space.face_label(*face))
            .collect::<Vec<_>>()
            .join(" + ");
        let verb = if self.space.all(Kind::Coin) {
            "flipped"
        } else {
            "rolled"
        };
        let mut out = format!("{verb} {}: {faces}", self.space.notation());
        if self.space.all(Kind::Die) {
            out.push_str(&format!(" = {}", self.total()));
        }
        out.push('\n');
        out.push_str(&format!(
            "space: {} ({} equally likely outcomes)\n",
            self.space.describe(),
            self.space.total().unwrap_or(0)
        ));
        if let Some((label, hit)) = &self.event {
            out.push_str(&format!("event: {label}\n"));
            out.push_str(&format!("matched: {}\n", if *hit { "yes" } else { "no" }));
        }
        out.push_str(&format!(
            "seed: {}{}\n",
            self.seed,
            if self.explicit_seed {
                " (explicit)"
            } else {
                " (rerun with `seed <n>` to reproduce)"
            }
        ));
        out.push_str(&format!(
            "replay: rheo ask --seed {} \"roll {}\"\n",
            self.seed,
            self.notation()
        ));
        out.push_str("note: a roll is a sample, not an observation");
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rolls {
    pub space: Space,
    pub faces: Vec<Vec<u32>>,
    pub seed: u64,
    pub explicit_seed: bool,
    /// The parsed event and whether each row satisfies it.
    pub event: Option<(String, Vec<bool>)>,
}

impl Rolls {
    pub fn notation(&self) -> String {
        self.space.notation()
    }

    pub fn totals(&self) -> Vec<u32> {
        self.faces.iter().map(|faces| faces.iter().sum()).collect()
    }

    pub fn render(&self) -> String {
        let verb = if self.space.all(Kind::Coin) {
            "flipped"
        } else {
            "rolled"
        };
        let mut out = format!(
            "{verb} {} ×{} (seed {}):\n",
            self.space.notation(),
            self.faces.len(),
            self.seed
        );
        for (index, faces) in self.faces.iter().enumerate() {
            let labels = self.space.outcome_label(faces);
            let suffix = if self.space.all(Kind::Die) {
                format!(" = {}", faces.iter().sum::<u32>())
            } else {
                String::new()
            };
            out.push_str(&format!("  {}: {labels}{suffix}\n", index + 1));
        }
        out.push_str(&format!(
            "space: {} ({} equally likely outcomes)\n",
            self.space.describe(),
            self.space.total().unwrap_or(0)
        ));
        if let Some((label, hits)) = &self.event {
            out.push_str(&format!("event: {label}\n"));
            let matched = hits.iter().filter(|hit| **hit).count();
            out.push_str(&format!("matched: {matched} of {}\n", hits.len()));
        }
        out.push_str(&format!(
            "seed: {}{}\n",
            self.seed,
            if self.explicit_seed {
                " (explicit)"
            } else {
                " (rerun with `seed <n>` to reproduce)"
            }
        ));
        out.push_str(&format!(
            "replay: rheo ask --seed {} \"roll {} {} times\"\n",
            self.seed,
            self.notation(),
            self.faces.len()
        ));
        out.push_str("note: a roll is a sample, not an observation");
        out
    }
}

pub fn roll(space: &Space, seed: u64, explicit_seed: bool) -> Roll {
    let mut rng = Rng(seed);
    Roll {
        faces: draw(space, &mut rng),
        space: space.clone(),
        seed,
        explicit_seed,
        event: None,
    }
}

pub fn roll_many(space: &Space, seed: u64, explicit_seed: bool, count: usize) -> Rolls {
    let mut rng = Rng(seed);
    let faces = (0..count).map(|_| draw(space, &mut rng)).collect();
    Rolls {
        space: space.clone(),
        faces,
        seed,
        explicit_seed,
        event: None,
    }
}

fn draw(space: &Space, rng: &mut Rng) -> Vec<u32> {
    space
        .trials
        .iter()
        .map(|trial| (rng.below(u64::from(trial.sides)) + 1) as u32)
        .collect()
}

/// Seed from the OS-seeded `RandomState`, so no extra dependency is needed.
pub fn entropy_seed() -> u64 {
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    hasher.write_u128(nanos);
    hasher.write_u32(std::process::id());
    hasher.finish()
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    /// Uniform in `0..bound`, by rejection.
    fn below(&mut self, bound: u64) -> u64 {
        if bound <= 1 {
            return 0;
        }
        let limit = u64::MAX - (u64::MAX % bound);
        loop {
            let value = self.next();
            if value < limit {
                return value % bound;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::{self, Kind, Trial};

    fn space() -> Space {
        Space {
            trials: vec![
                Trial {
                    kind: Kind::Die,
                    sides: 6,
                };
                2
            ],
        }
    }

    /// The seeded sample is degenerate (sum equals product), so it cannot kill
    /// a wrong aggregate. A concrete non-degenerate sample names the sum.
    #[test]
    fn a_total_is_the_sum_not_the_product() {
        let mut sample = roll(&space(), 42, true);
        sample.faces = vec![2, 3, 4];
        assert_eq!(sample.total(), 9);
    }

    #[test]
    fn a_seed_reproduces_the_same_faces() {
        let first = roll(&space(), 42, true);
        let second = roll(&space(), 42, true);
        assert_eq!(first.faces, second.faces);
        assert!(first.faces.iter().all(|face| (1..=6).contains(face)));
        assert_eq!(first.total(), first.faces.iter().sum());
    }

    #[test]
    fn a_batch_matches_the_first_roll() {
        let batch = roll_many(&space(), 42, true, 5);
        let first = roll(&space(), 42, true);
        assert_eq!(batch.faces.len(), 5);
        assert_eq!(batch.faces[0], first.faces);
        assert!(batch.render().contains("×5"));
        assert!(batch.render().contains("5 times"));
    }

    #[test]
    fn a_roll_is_read_from_its_own_space() {
        let tokens = space::tokenize("roll 2d6");
        let parsed = space::parse(&tokens).unwrap();
        let rolled = roll(&parsed.space, 7, true);
        assert!(rolled.render().contains("rolled 2d6:"));
        assert!(rolled.render().contains("seed: 7 (explicit)"));
        assert!(rolled.render().contains("--seed 7"));
    }
}
