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
    pub forms: Vec<String>,
    pub obligations: Vec<String>,
    /// Every explicit `(role, state)` pair the plan can render.
    pub states: Vec<(String, String)>,
}

impl KineticPlan {
    pub fn supports_state(&self, role: &str, state: &str) -> bool {
        self.states
            .iter()
            .any(|(known_role, known_state)| known_role == role && known_state == state)
    }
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
        forms: forms.iter().map(|form| form.name.to_string()).collect(),
        obligations: forms
            .iter()
            .flat_map(|form| form.obligations.iter().map(|text| (*text).to_string()))
            .collect(),
        states: forms
            .iter()
            .flat_map(|form| {
                form.states
                    .iter()
                    .map(|(role, state)| ((*role).to_string(), (*state).to_string()))
            })
            .collect(),
    })
}

pub fn supports_state(surface: &str, role: &str, state: &str) -> bool {
    plan_for_surface(surface)
        .is_some_and(|plan| plan.supports_state(role, state))
}

/// A deterministic state machine learned from positive transition observations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InducedKinetic {
    pub machine: crate::induction::TransitionForm,
}

pub fn induce(
    examples: &[crate::induction::TransitionExample],
) -> Result<InducedKinetic, String> {
    let machine = crate::induction::induce_transitions(examples)?;
    Ok(InducedKinetic { machine })
}

pub fn induce_with_negatives(
    positives: &[crate::induction::TransitionExample],
    negatives: &[crate::induction::TransitionExample],
) -> Result<InducedKinetic, String> {
    let machine = crate::induction::induce_transitions_with_negatives(positives, negatives)?;
    Ok(InducedKinetic { machine })
}

pub use crate::induction::GuardedExample;

/// A guarded/conditional kinetic form learned from positive and negative
/// transition observations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardedKinetic {
    pub form: crate::induction::GuardedTransitionForm,
}

pub fn induce_guarded(
    positives: &[GuardedExample],
    negatives: &[GuardedExample],
) -> Result<GuardedKinetic, String> {
    Ok(GuardedKinetic {
        form: crate::induction::induce_guarded_transitions(positives, negatives)?,
    })
}

impl GuardedKinetic {
    pub fn step(
        &self,
        role: &str,
        state: &str,
        event: &str,
        features: &std::collections::BTreeMap<String, String>,
    ) -> Option<&str> {
        self.form.step(role, state, event, features)
    }

    pub fn plan(&self) -> KineticPlan {
        let mut states = Vec::new();
        for ((role, state, _), group) in &self.form.groups {
            let mut add = |value: &str| {
                let pair = (role.clone(), value.to_string());
                if !states.contains(&pair) {
                    states.push(pair);
                }
            };
            add(state);
            for clause in &group.clauses {
                add(&clause.next);
            }
        }
        KineticPlan {
            forms: vec!["guarded_machine".to_string()],
            obligations: self.form.obligations.clone(),
            states,
        }
    }
}

impl InducedKinetic {
    pub fn states(&self, role: &str) -> Vec<&str> {
        self.machine.states(role)
    }

    pub fn step(&self, role: &str, state: &str, event: &str) -> Option<&str> {
        self.machine.step(role, state, event)
    }

    pub fn plan(&self) -> KineticPlan {
        KineticPlan {
            forms: vec!["induced_machine".to_string()],
            obligations: self.machine.obligations.clone(),
            states: self
                .machine
                .roles
                .iter()
                .flat_map(|(role, states)| {
                    states
                        .iter()
                        .map(move |state| (role.clone(), state.clone()))
                })
                .collect(),
        }
    }

    pub fn validate(
        &self,
        examples: &[crate::induction::TransitionExample],
    ) -> Result<(), String> {
        self.machine.validate(examples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinetic_forms_induce_from_transition_observations() {
        use crate::induction::TransitionExample;
        let examples = vec![
            TransitionExample::new("adversary", "pursue", "special", "evade"),
            TransitionExample::new("adversary", "evade", "window-expire", "pursue"),
            TransitionExample::new("adversary", "evade", "contact", "return"),
            TransitionExample::new("adversary", "return", "home", "pursue"),
        ];
        let learned = induce(&examples).expect("induced kinetics");
        assert_eq!(
            learned.step("adversary", "pursue", "special"),
            Some("evade")
        );
        assert_eq!(learned.states("adversary").len(), 3);
        assert!(learned.validate(&examples).is_ok());
        let plan = learned.plan();
        assert!(plan.supports_state("adversary", "evade"));
        assert!(!plan.supports_state("adversary", "dancing"));
        let presentation = crate::presentation::Presentation::parse(
            "a maze graphics: terminal adversary.evade=W",
            None,
        )
        .expect("presentation");
        assert!(presentation.check_states_against(&plan).is_ok());
        let unknown = crate::presentation::Presentation::parse(
            "a maze graphics: terminal adversary.dancing=X",
            None,
        )
        .expect("presentation");
        assert!(unknown.check_states_against(&plan).is_err());
    }

    #[test]
    fn kinetic_negative_and_guarded_forms_are_exposed() {
        use crate::induction::TransitionExample;
        let positives = vec![TransitionExample::new(
            "adversary",
            "evade",
            "contact",
            "return",
        )];
        let negatives = vec![TransitionExample::new(
            "adversary",
            "evade",
            "contact",
            "pursue",
        )];
        let learned = induce_with_negatives(&positives, &negatives).expect("negative");
        assert!(learned.validate(&positives).is_ok());
        assert!(!learned.machine.allows(&negatives[0]));
        let guarded = induce_guarded(
            &[
                GuardedExample::new(
                    "adversary",
                    "evade",
                    "contact",
                    &[("window", "open")],
                    "return",
                ),
                GuardedExample::new(
                    "adversary",
                    "evade",
                    "contact",
                    &[("window", "closed")],
                    "pursue",
                ),
            ],
            &[GuardedExample::new(
                "adversary",
                "evade",
                "contact",
                &[("window", "unknown")],
                "return",
            )],
        )
        .expect("guarded");
        let open = std::collections::BTreeMap::from([("window".to_string(), "open".to_string())]);
        let unknown =
            std::collections::BTreeMap::from([("window".to_string(), "unknown".to_string())]);
        assert_eq!(
            guarded.step("adversary", "evade", "contact", &open),
            Some("return")
        );
        assert_eq!(
            guarded.step("adversary", "evade", "contact", &unknown),
            None
        );
        assert!(guarded.plan().supports_state("adversary", "return"));
    }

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
