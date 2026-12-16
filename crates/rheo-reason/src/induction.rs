//! Generic induction core: deterministic transition systems and phase orders.
//!
//! These two shapes cover kinetic state machines, behavioral phase ordering,
//! and discourse/structural move ordering without naming any domain. Every
//! inducer validates its model against all positive examples, records named
//! obligations, and refuses empty or conflicting evidence.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionExample {
    pub role: String,
    pub state: String,
    pub event: String,
    pub next: String,
}

impl TransitionExample {
    pub fn new(
        role: impl Into<String>,
        state: impl Into<String>,
        event: impl Into<String>,
        next: impl Into<String>,
    ) -> Self {
        Self {
            role: role.into(),
            state: state.into(),
            event: event.into(),
            next: next.into(),
        }
    }
}

/// Deterministic transition machine learned from positive observations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionForm {
    pub roles: BTreeMap<String, BTreeSet<String>>,
    pub transitions: BTreeMap<(String, String, String), String>,
    pub obligations: Vec<String>,
}

pub fn induce_transitions(examples: &[TransitionExample]) -> Result<TransitionForm, String> {
    if examples.is_empty() {
        return Err("transition induction needs at least one observation".to_string());
    }
    let mut roles: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut transitions: BTreeMap<(String, String, String), String> = BTreeMap::new();
    for (index, example) in examples.iter().enumerate() {
        for (label, value) in [
            ("role", &example.role),
            ("state", &example.state),
            ("event", &example.event),
            ("next", &example.next),
        ] {
            if value.trim().is_empty() {
                return Err(format!(
                    "transition induction: example {index} has an empty {label}"
                ));
            }
        }
        let key = (
            example.role.clone(),
            example.state.clone(),
            example.event.clone(),
        );
        if let Some(previous) = transitions.get(&key)
            && previous != &example.next
        {
            return Err(format!(
                "transition induction: inconsistent transition for `{}` state `{}` event `{}`: `{previous}` vs `{}`",
                example.role, example.state, example.event, example.next
            ));
        }
        transitions.insert(key, example.next.clone());
        roles
            .entry(example.role.clone())
            .or_default()
            .extend([example.state.clone(), example.next.clone()]);
    }
    let mut obligations = Vec::new();
    for (role, states) in &roles {
        let states = states.iter().cloned().collect::<Vec<_>>().join(", ");
        obligations.push(format!("role `{role}` states: {states}"));
    }
    for ((role, state, event), next) in &transitions {
        obligations.push(format!(
            "`{role}.{state}` on `{event}` -> `{next}`"
        ));
    }
    let form = TransitionForm {
        roles,
        transitions,
        obligations,
    };
    form.validate(examples)?;
    Ok(form)
}

impl TransitionForm {
    pub fn states(&self, role: &str) -> Vec<&str> {
        self.roles
            .get(role)
            .map(|states| states.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }

    pub fn step(&self, role: &str, state: &str, event: &str) -> Option<&str> {
        self.transitions
            .get(&(role.to_string(), state.to_string(), event.to_string()))
            .map(String::as_str)
    }

    pub fn validate(&self, examples: &[TransitionExample]) -> Result<(), String> {
        for (index, example) in examples.iter().enumerate() {
            match self.step(&example.role, &example.state, &example.event) {
                Some(next) if next == example.next => {}
                Some(next) => {
                    return Err(format!(
                        "transition induction: example {index} expects `{}` but the form gives `{next}`",
                        example.next
                    ));
                }
                None => {
                    return Err(format!(
                        "transition induction: example {index} has no matching transition"
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Partial order of phases or moves learned from example sequences.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderForm {
    pub phases: BTreeSet<String>,
    pub required: BTreeSet<String>,
    pub optional: BTreeSet<String>,
    pub orders: Vec<(String, String)>,
    pub obligations: Vec<String>,
}

pub fn induce_order(examples: &[Vec<String>]) -> Result<OrderForm, String> {
    if examples.is_empty() {
        return Err("order induction needs at least one example sequence".to_string());
    }
    let mut traces: Vec<Vec<String>> = Vec::new();
    for (index, trace) in examples.iter().enumerate() {
        if trace.is_empty() {
            return Err(format!(
                "order induction: example {index} has no phases"
            ));
        }
        for phase in trace {
            if phase.trim().is_empty() {
                return Err(format!(
                    "order induction: example {index} has an empty phase"
                ));
            }
        }
        traces.push(trace.clone());
    }
    let mut phases = BTreeSet::new();
    for trace in &traces {
        phases.extend(trace.iter().cloned());
    }
    let required: BTreeSet<String> = phases
        .iter()
        .filter(|phase| traces.iter().all(|trace| trace.contains(*phase)))
        .cloned()
        .collect();
    let optional: BTreeSet<String> = phases.difference(&required).cloned().collect();
    let mut orders = Vec::new();
    let list: Vec<&String> = phases.iter().collect();
    for (left_index, left) in list.iter().enumerate() {
        for right in list.iter().skip(left_index + 1) {
            let paired: Vec<&Vec<String>> = traces
                .iter()
                .filter(|trace| trace.contains(*left) && trace.contains(*right))
                .collect();
            if paired.is_empty() {
                continue;
            }
            let before = |a: &str, b: &str| {
                paired.iter().all(|trace| {
                    let last_a = trace.iter().rposition(|phase| phase == a).expect("present");
                    let first_b = trace.iter().position(|phase| phase == b).expect("present");
                    last_a < first_b
                })
            };
            if before(left, right) {
                orders.push(((*left).clone(), (*right).clone()));
            } else if before(right, left) {
                orders.push(((*right).clone(), (*left).clone()));
            }
        }
    }
    let mut obligations = Vec::new();
    if !required.is_empty() {
        obligations.push(format!(
            "required phases: {}",
            required.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    if !optional.is_empty() {
        obligations.push(format!(
            "optional phases: {}",
            optional.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    for (before, after) in &orders {
        obligations.push(format!("phase `{before}` precedes `{after}`"));
    }
    let form = OrderForm {
        phases,
        required,
        optional,
        orders,
        obligations,
    };
    for (index, trace) in traces.iter().enumerate() {
        form.validate(trace).map_err(|reason| {
            format!("order induction: learned form fails example {index}: {reason}")
        })?;
    }
    Ok(form)
}

impl OrderForm {
    pub fn validate(&self, trace: &[String]) -> Result<(), String> {
        if trace.is_empty() {
            return Err("order form: empty sequence".to_string());
        }
        for phase in trace {
            if !self.phases.contains(phase) {
                return Err(format!("order form: unknown phase `{phase}`"));
            }
        }
        for phase in &self.required {
            if !trace.contains(phase) {
                return Err(format!("order form: missing required phase `{phase}`"));
            }
        }
        for (before, after) in &self.orders {
            let (Some(last_before), Some(first_after)) = (
                trace.iter().rposition(|phase| phase == before),
                trace.iter().position(|phase| phase == after),
            ) else {
                continue;
            };
            if last_before >= first_after {
                return Err(format!(
                    "order form: phase `{after}` occurs before `{before}`"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transitions_are_deterministic_and_refuse_conflicts() {
        let examples = vec![
            TransitionExample::new("adversary", "pursue", "special", "evade"),
            TransitionExample::new("adversary", "evade", "window-expire", "pursue"),
            TransitionExample::new("adversary", "evade", "contact", "return"),
            TransitionExample::new("adversary", "return", "home", "pursue"),
        ];
        let form = induce_transitions(&examples).expect("machine");
        assert_eq!(form.step("adversary", "pursue", "special"), Some("evade"));
        assert_eq!(form.states("adversary").len(), 3);
        assert!(form.validate(&examples).is_ok());
        let conflict = vec![
            TransitionExample::new("gate", "open", "toggle", "closed"),
            TransitionExample::new("gate", "open", "toggle", "broken"),
        ];
        let error = induce_transitions(&conflict).expect_err("conflict");
        assert!(error.contains("inconsistent transition"), "{error}");
        assert!(induce_transitions(&[]).is_err());
    }

    #[test]
    fn order_form_learns_required_orders_and_tolerates_free_pairs() {
        let examples = vec![
            vec!["input".to_string(), "resolve".to_string(), "render".to_string()],
            vec!["input".to_string(), "resolve".to_string(), "render".to_string()],
        ];
        let form = induce_order(&examples).expect("order");
        assert_eq!(
            form.required.iter().cloned().collect::<Vec<_>>(),
            ["input", "render", "resolve"]
        );
        assert!(form.orders.contains(&("input".into(), "resolve".into())));
        assert!(form.orders.contains(&("resolve".into(), "render".into())));
        let mut reversed = examples[0].clone();
        reversed.reverse();
        assert!(form.validate(&reversed).is_err());

        let mixed = vec![
            vec!["a".to_string(), "b".to_string()],
            vec!["b".to_string(), "a".to_string()],
        ];
        let free = induce_order(&mixed).expect("mixed");
        assert!(free.orders.is_empty());
        assert!(free.validate(&mixed[0]).is_ok());
        assert!(free.validate(&mixed[1]).is_ok());
        assert!(induce_order(&[]).is_err());
    }
}
