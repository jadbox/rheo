//! General effect/function axioms.
//!
//! A purpose clause says what a device is for. An effect says what it does to
//! the world. The device gloss supplies the effect; a small causal axiom maps
//! the effect to a goal state. This is not a tool table: the same axiom covers
//! every device that states the effect.

/// The VerbNet frame that warrants a caused state change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameWarrant {
    pub class: &'static str,
    pub primary: &'static str,
}

/// A physical effect a device states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    MovesAir,
    Heats,
    EmitsLight,
    RemovesClosure,
}

impl Effect {
    pub fn name(self) -> &'static str {
        match self {
            Self::MovesAir => "moves_air",
            Self::Heats => "heats",
            Self::EmitsLight => "emits_light",
            Self::RemovesClosure => "removes_closure",
        }
    }

    /// The caused-state frame, where VerbNet states one. `EmitsLight` has no
    /// caused-state frame; its warrant is the gloss plus the causal axiom.
    pub fn frame(self) -> Option<FrameWarrant> {
        match self {
            Self::MovesAir | Self::Heats | Self::RemovesClosure => Some(FrameWarrant {
                class: "other_cos-45.4",
                primary: "NP V NP.patient",
            }),
            Self::EmitsLight => None,
        }
    }

    /// The causal warrant for using this effect to reach a goal.
    pub fn axiom(self) -> &'static str {
        match self {
            Self::MovesAir => "moving air lowers temperature",
            Self::Heats => "heat raises temperature",
            Self::EmitsLight => "light makes a thing visible",
            Self::RemovesClosure => "removing a closure opens the thing",
        }
    }

    /// Effects stated by a device gloss. The phrases are the material's own
    /// words; an unstated effect is not invented.
    pub fn from_gloss(gloss: &str) -> Vec<Self> {
        let text = gloss.to_lowercase();
        let mut effects = Vec::new();
        if text.contains("current of air") || text.contains("moves air") || text.contains("airflow")
        {
            effects.push(Self::MovesAir);
        }
        if text.contains("heat results")
            || text.contains("heats ")
            || text.contains("cooks food")
            || text.contains("for baking")
            || text.contains("roasting")
        {
            effects.push(Self::Heats);
        }
        if text.contains("electric lamp")
            || text.contains("visible illumination")
            || text.contains("source of light")
            || text.contains("emits light")
        {
            effects.push(Self::EmitsLight);
        }
        if text.contains("removing caps")
            || text.contains("removes caps")
            || text.contains("opener")
            || text.contains("pulls corks")
        {
            effects.push(Self::RemovesClosure);
        }
        effects
    }

    /// The effect a goal state requires, where a general axiom exists.
    pub fn for_goal(goal: &str) -> Option<Self> {
        match goal {
            "cool" => Some(Self::MovesAir),
            "warm" | "heat" => Some(Self::Heats),
            "see" | "illuminate" => Some(Self::EmitsLight),
            "open" => Some(Self::RemovesClosure),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Effect;

    #[test]
    fn a_fan_moves_air_and_cools() {
        assert_eq!(
            Effect::from_gloss("a device for creating a current of air"),
            vec![Effect::MovesAir]
        );
        assert_eq!(Effect::for_goal("cool"), Some(Effect::MovesAir));
        assert_eq!(
            Effect::MovesAir.frame().map(|frame| frame.class),
            Some("other_cos-45.4")
        );
    }

    #[test]
    fn a_microwave_heats() {
        assert!(Effect::from_gloss("heat results from the wave").contains(&Effect::Heats));
        assert_eq!(Effect::for_goal("warm"), Some(Effect::Heats));
    }

    #[test]
    fn an_opener_removes_a_closure() {
        assert!(Effect::from_gloss("an opener for removing caps").contains(&Effect::RemovesClosure));
        assert_eq!(Effect::for_goal("open"), Some(Effect::RemovesClosure));
    }

    #[test]
    fn every_effect_has_a_stable_name() {
        assert_eq!(Effect::MovesAir.name(), "moves_air");
        assert_eq!(Effect::Heats.name(), "heats");
        assert_eq!(Effect::EmitsLight.name(), "emits_light");
        assert_eq!(Effect::RemovesClosure.name(), "removes_closure");
    }
}
