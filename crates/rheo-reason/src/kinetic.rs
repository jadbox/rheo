//! Kinetic forms: state machines and state-selected presentation roles.
//!
//! A kinetic form states what changes over a tick and which role states exist.
//! Forms are expressed as general role/state machines (heading, sparse pickup
//! window, role modes) rather than one product's vocabulary. Presentation maps
//! these declared states to glyphs or shapes; a state no kinetic form declares
//! refuses rather than silently drawing as the base glyph.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KineticFormSpec {
    pub name: &'static str,
    pub obligations: &'static [&'static str],
    /// `(role, state)` pairs this form makes renderable.
    pub states: &'static [(&'static str, &'static str)],
}

pub static DIRECTIONAL_ROLE: KineticFormSpec = KineticFormSpec {
    name: "directional_role",
    obligations: &["the actor glyph reflects its current heading"],
    states: &[
        ("actor", "up"),
        ("actor", "down"),
        ("actor", "left"),
        ("actor", "right"),
    ],
};

pub static SPARSE_PICKUP: KineticFormSpec = KineticFormSpec {
    name: "sparse_pickup",
    obligations: &[
        "a spatial landmark holds a sparse pickup separate from the common field",
        "collecting the sparse pickup opens a timed state window and scores",
    ],
    states: &[("collectible", "special")],
};

pub static ROLE_MODE_MACHINE: KineticFormSpec = KineticFormSpec {
    name: "role_mode_machine",
    obligations: &[
        "a role transitions between pursue, evade and return modes",
        "the timed state window expires and returns evade roles to pursue",
        "contact effect depends on the role's mode",
    ],
    states: &[
        ("adversary", "pursue"),
        ("adversary", "evade"),
        ("adversary", "return"),
    ],
};

pub static MAZE_KINETICS: &[&KineticFormSpec] =
    &[&DIRECTIONAL_ROLE, &SPARSE_PICKUP, &ROLE_MODE_MACHINE];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KineticPlan {
    pub forms: Vec<&'static str>,
    pub obligations: Vec<String>,
}

pub fn forms_for_surface(surface: &str) -> &'static [&'static KineticFormSpec] {
    if surface == "maze_surface" {
        MAZE_KINETICS
    } else {
        &[]
    }
}

pub fn plan_for_surface(surface: &str) -> Option<KineticPlan> {
    let forms = forms_for_surface(surface);
    if forms.is_empty() {
        return None;
    }
    Some(KineticPlan {
        forms: forms.iter().map(|form| form.name).collect(),
        obligations: forms
            .iter()
            .flat_map(|form| form.obligations.iter().map(|text| (*text).to_string()))
            .collect(),
    })
}

pub fn supports_state(surface: &str, role: &str, state: &str) -> bool {
    forms_for_surface(surface).iter().any(|form| {
        form.states
            .iter()
            .any(|(known_role, known_state)| *known_role == role && *known_state == state)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_states_are_general_presentation_targets() {
        assert!(supports_state("maze_surface", "actor", "right"));
        assert!(supports_state("maze_surface", "adversary", "evade"));
        assert!(supports_state("maze_surface", "collectible", "special"));
        assert!(!supports_state("maze_surface", "adversary", "dancing"));
        assert!(!supports_state("grid_surface", "actor", "right"));
        let plan = plan_for_surface("maze_surface").expect("plan");
        assert_eq!(
            plan.forms,
            ["directional_role", "sparse_pickup", "role_mode_machine"]
        );
        assert!(plan
            .obligations
            .iter()
            .any(|text| text.contains("contact effect depends")));
    }
}
