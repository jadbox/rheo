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

pub static CHASE_KINETICS: &[&KineticFormSpec] = &[&DIRECTIONAL_ROLE];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KineticTransition {
    pub role: String,
    pub from: String,
    pub event: String,
    pub guards: Vec<(String, String)>,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KineticPlan {
    pub forms: Vec<String>,
    pub obligations: Vec<String>,
    /// Every explicit `(role, state)` pair the plan can render.
    pub states: Vec<(String, String)>,
    /// Guarded transitions emitted as the generated mode machine table.
    pub transitions: Vec<KineticTransition>,
    /// Learned guarded form backing the transition table, when supplied.
    pub learned_form: Option<String>,
    /// Provenance for the learned transition form.
    pub sources: Vec<String>,
}

impl KineticPlan {
    pub fn supports_state(&self, role: &str, state: &str) -> bool {
        self.states
            .iter()
            .any(|(known_role, known_state)| known_role == role && known_state == state)
    }
}

pub fn forms_for_surface(surface: &str) -> &'static [&'static KineticFormSpec] {
    match surface {
        "maze_surface" => MAZE_KINETICS,
        "chase_surface" | "move_surface" => CHASE_KINETICS,
        _ => &[],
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
        transitions: base_transitions(),
        learned_form: None,
        sources: Vec::new(),
    })
}

pub fn supports_state(surface: &str, role: &str, state: &str) -> bool {
    plan_for_surface(surface).is_some_and(|plan| plan.supports_state(role, state))
}

fn base_transitions() -> Vec<KineticTransition> {
    let row = |from: &str, event: &str, to: &str| KineticTransition {
        role: "adversary".to_string(),
        from: from.to_string(),
        event: event.to_string(),
        guards: Vec::new(),
        to: to.to_string(),
    };
    vec![
        row("pursue", "special", "evade"),
        row("evade", "contact", "return"),
        row("evade", "window_expire", "pursue"),
        row("return", "home", "pursue"),
    ]
}

pub fn transitions_from_guarded(
    form: &crate::induction::GuardedTransitionForm,
) -> Vec<KineticTransition> {
    let mut transitions = Vec::new();
    for ((role, from, event), group) in &form.groups {
        for clause in &group.clauses {
            transitions.push(KineticTransition {
                role: role.clone(),
                from: from.clone(),
                event: event.clone(),
                guards: clause
                    .when
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
                to: clause.next.clone(),
            });
        }
    }
    transitions
}

/// Render a kinetic plan's guarded mode machine as Rust source.
pub fn source(plan: &KineticPlan) -> String {
    let forms = plan.forms.join(" + ");
    let obligations = plan
        .obligations
        .iter()
        .map(|text| format!("// - {text}\n"))
        .collect::<Vec<_>>()
        .join("");
    if !plan.forms.iter().any(|name| name == ROLE_MODE_MACHINE.name) {
        return format!("// Kinetic form: {forms}\n{obligations}");
    }
    let mut rows = String::new();
    for transition in &plan.transitions {
        let guards = if transition.guards.is_empty() {
            "&[]".to_string()
        } else {
            let guards = transition
                .guards
                .iter()
                .map(|(key, value)| format!("({key:?}, {value:?})"))
                .collect::<Vec<_>>()
                .join(", ");
            format!("&[{guards}]")
        };
        rows.push_str(&format!(
            "    ModeTransition {{ role: {:?}, from: {:?}, event: {:?}, guards: {}, to: {:?} }},\n",
            transition.role, transition.from, transition.event, guards, transition.to
        ));
    }
    let learned = plan
        .learned_form
        .as_deref()
        .map(|name| format!("// Learned kinetic form: {name}\n"))
        .unwrap_or_default();
    format!(
        "// Kinetic form: {forms}\n{learned}{obligations}struct ModeTransition {{\n    role: &'static str,\n    from: &'static str,\n    event: &'static str,\n    guards: &'static [(&'static str, &'static str)],\n    to: &'static str,\n}}\n\nconst MODE_TRANSITIONS: &[ModeTransition] = &[\n{rows}];\n\nfn mode_state(mode: u8) -> &'static str {{\n    match mode {{\n        MODE_EVADE => \"evade\",\n        MODE_RETURN => \"return\",\n        _ => \"pursue\",\n    }}\n}}\n\nfn mode_from_state(state: &str) -> Option<u8> {{\n    match state {{\n        \"pursue\" => Some(MODE_PURSUE),\n        \"evade\" => Some(MODE_EVADE),\n        \"return\" => Some(MODE_RETURN),\n        _ => None,\n    }}\n}}\n\nfn mode_transition(\n    role: &str,\n    state: &str,\n    event: &str,\n    features: &[(&str, &str)],\n) -> Option<&'static str> {{\n    for transition in MODE_TRANSITIONS {{\n        if transition.role != role || transition.from != state || transition.event != event {{\n            continue;\n        }}\n        if transition.guards.iter().all(|(key, value)| {{\n            features\n                .iter()\n                .any(|(known_key, known_value)| known_key == key && known_value == value)\n        }}) {{\n            return Some(transition.to);\n        }}\n    }}\n    None\n}}\n\nfn transition_mode(game: &mut Game, index: usize, event: &str) {{\n    let Some(&mode) = game.modes.get(index) else {{\n        return;\n    }};\n    let state = mode_state(mode);\n    let window = if game.mode_window > 0 {{ \"open\" }} else {{ \"closed\" }};\n    let features = [(\"window\", window)];\n    if let Some(next) = mode_transition(\"adversary\", state, event, &features) {{\n        if let Some(code) = mode_from_state(next) {{\n            game.modes[index] = code;\n        }}\n    }}\n}}\n"
    )
}

/// A deterministic state machine learned from positive transition observations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InducedKinetic {
    pub machine: crate::induction::TransitionForm,
}

pub fn induce(examples: &[crate::induction::TransitionExample]) -> Result<InducedKinetic, String> {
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
            transitions: transitions_from_guarded(&self.form),
            learned_form: Some("guarded_machine".to_string()),
            sources: Vec::new(),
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
            transitions: self
                .machine
                .transitions
                .iter()
                .map(|((role, from, event), to)| KineticTransition {
                    role: role.clone(),
                    from: from.clone(),
                    event: event.clone(),
                    guards: Vec::new(),
                    to: to.clone(),
                })
                .collect(),
            learned_form: Some("induced_machine".to_string()),
            sources: Vec::new(),
        }
    }

    pub fn validate(&self, examples: &[crate::induction::TransitionExample]) -> Result<(), String> {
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
        assert!(
            plan.obligations
                .iter()
                .any(|text| text.contains("contact effect depends"))
        );
    }
}
