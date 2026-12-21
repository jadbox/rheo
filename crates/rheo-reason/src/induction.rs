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
    /// Forbidden transitions learned from negative evidence.
    pub excluded: BTreeSet<(String, String, String, String)>,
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
        obligations.push(format!("`{role}.{state}` on `{event}` -> `{next}`"));
    }
    let form = TransitionForm {
        roles,
        transitions,
        excluded: BTreeSet::new(),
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

pub fn induce_transitions_with_negatives(
    positives: &[TransitionExample],
    negatives: &[TransitionExample],
) -> Result<TransitionForm, String> {
    let mut form = induce_transitions(positives)?;
    for (index, negative) in negatives.iter().enumerate() {
        for (label, value) in [
            ("role", &negative.role),
            ("state", &negative.state),
            ("event", &negative.event),
            ("next", &negative.next),
        ] {
            if value.trim().is_empty() {
                return Err(format!(
                    "transition induction: negative example {index} has an empty {label}"
                ));
            }
        }
        let tuple = (
            negative.role.clone(),
            negative.state.clone(),
            negative.event.clone(),
            negative.next.clone(),
        );
        if form.transitions.get(&(
            negative.role.clone(),
            negative.state.clone(),
            negative.event.clone(),
        )) == Some(&negative.next)
        {
            return Err(format!(
                "transition induction: negative example {index} contradicts a positive transition `{}` state `{}` event `{}` -> `{}`",
                negative.role, negative.state, negative.event, negative.next
            ));
        }
        if form.excluded.insert(tuple) {
            form.obligations.push(format!(
                "forbidden transition: `{}.{}` on `{}` != `{}`",
                negative.role, negative.state, negative.event, negative.next
            ));
        }
    }
    form.validate_negatives(negatives)?;
    Ok(form)
}

impl TransitionForm {
    pub fn allows(&self, example: &TransitionExample) -> bool {
        !self.excluded.contains(&(
            example.role.clone(),
            example.state.clone(),
            example.event.clone(),
            example.next.clone(),
        )) && self.step(&example.role, &example.state, &example.event) == Some(&example.next)
    }

    pub fn validate_negatives(&self, negatives: &[TransitionExample]) -> Result<(), String> {
        for (index, negative) in negatives.iter().enumerate() {
            if self.step(&negative.role, &negative.state, &negative.event) == Some(&negative.next) {
                return Err(format!(
                    "transition induction: negative example {index} still matches the learned transition"
                ));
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
    /// Adjacent pairs forbidden by negative evidence, generalized beyond the
    /// example sequences that produced them.
    pub forbidden_adjacencies: Vec<(String, String)>,
    pub obligations: Vec<String>,
}

pub fn induce_order(examples: &[Vec<String>]) -> Result<OrderForm, String> {
    if examples.is_empty() {
        return Err("order induction needs at least one example sequence".to_string());
    }
    let mut traces: Vec<Vec<String>> = Vec::new();
    for (index, trace) in examples.iter().enumerate() {
        if trace.is_empty() {
            return Err(format!("order induction: example {index} has no phases"));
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
        forbidden_adjacencies: Vec::new(),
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
        for pair in trace.windows(2) {
            if self
                .forbidden_adjacencies
                .iter()
                .any(|(left, right)| left == &pair[0] && right == &pair[1])
            {
                return Err(format!(
                    "order form: forbidden adjacency `{}` -> `{}`",
                    pair[0], pair[1]
                ));
            }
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

pub fn induce_order_with_negatives(
    positives: &[Vec<String>],
    negatives: &[Vec<String>],
) -> Result<OrderForm, String> {
    let mut form = induce_order(positives)?;
    let positive_pairs: BTreeSet<(String, String)> = positives
        .iter()
        .flat_map(|trace| trace.windows(2))
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect();
    for (index, negative) in negatives.iter().enumerate() {
        if negative.is_empty() {
            return Err(format!(
                "order induction: negative example {index} has no phases"
            ));
        }
        if form.validate(negative).is_err() {
            continue;
        }
        let candidates: Vec<(String, String)> = negative
            .windows(2)
            .map(|pair| (pair[0].clone(), pair[1].clone()))
            .filter(|pair| {
                !positive_pairs.contains(pair) && !form.forbidden_adjacencies.contains(pair)
            })
            .collect();
        let mut separated = false;
        for pair in candidates {
            form.forbidden_adjacencies.push(pair.clone());
            if form.validate(negative).is_err()
                && positives
                    .iter()
                    .all(|positive| form.validate(positive).is_ok())
            {
                form.obligations
                    .push(format!("forbidden adjacency `{}` -> `{}`", pair.0, pair.1));
                separated = true;
                break;
            }
            form.forbidden_adjacencies.pop();
        }
        if !separated {
            return Err(format!(
                "order induction: negative example {index} still satisfies the learned order"
            ));
        }
    }
    form.validate_negatives(negatives)?;
    Ok(form)
}

impl OrderForm {
    pub fn validate_negatives(&self, negatives: &[Vec<String>]) -> Result<(), String> {
        for (index, negative) in negatives.iter().enumerate() {
            if self.validate(negative).is_ok() {
                return Err(format!(
                    "order induction: negative example {index} still satisfies the learned order"
                ));
            }
        }
        Ok(())
    }
}

/// A guarded/conditional transition observation: the same role, state, and
/// event can lead to different next states under different context features.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardedExample {
    pub role: String,
    pub state: String,
    pub event: String,
    pub features: BTreeMap<String, String>,
    pub next: String,
}

impl GuardedExample {
    pub fn new(
        role: impl Into<String>,
        state: impl Into<String>,
        event: impl Into<String>,
        features: &[(&str, &str)],
        next: impl Into<String>,
    ) -> Self {
        Self {
            role: role.into(),
            state: state.into(),
            event: event.into(),
            features: features
                .iter()
                .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
                .collect(),
            next: next.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardedClause {
    pub when: BTreeMap<String, String>,
    pub next: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardedGroup {
    pub features: Vec<String>,
    pub clauses: Vec<GuardedClause>,
}

/// Deterministic conditional transition form: each `(role, state, event)`
/// has guarded clauses over a small selected feature set. Unmatched contexts
/// abstain (`None`), never guess a default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuardedTransitionForm {
    pub groups: BTreeMap<(String, String, String), GuardedGroup>,
    pub exclusions: Vec<GuardedExample>,
    pub obligations: Vec<String>,
}

pub fn induce_guarded_transitions(
    positives: &[GuardedExample],
    negatives: &[GuardedExample],
) -> Result<GuardedTransitionForm, String> {
    if positives.is_empty() {
        return Err("guarded induction needs at least one positive transition".to_string());
    }
    validate_guarded_examples(positives, "positive")?;
    validate_guarded_examples(negatives, "negative")?;
    let mut grouped: BTreeMap<(String, String, String), Vec<&GuardedExample>> = BTreeMap::new();
    let mut negative_groups: BTreeMap<(String, String, String), Vec<&GuardedExample>> =
        BTreeMap::new();
    for example in positives {
        grouped
            .entry((
                example.role.clone(),
                example.state.clone(),
                example.event.clone(),
            ))
            .or_default()
            .push(example);
    }
    for example in negatives {
        negative_groups
            .entry((
                example.role.clone(),
                example.state.clone(),
                example.event.clone(),
            ))
            .or_default()
            .push(example);
    }
    let mut groups = BTreeMap::new();
    for (key, examples) in &grouped {
        let negatives_for_key = negative_groups
            .get(key)
            .map(|items| items.as_slice())
            .unwrap_or(&[]);
        // A feature must be present in every positive observation of the group
        // to be usable in a clause.
        let candidate_features: Vec<String> = examples[0]
            .features
            .keys()
            .filter(|feature| {
                examples
                    .iter()
                    .all(|example| example.features.contains_key(*feature))
            })
            .cloned()
            .collect();
        let chosen = find_guard_subset(examples, negatives_for_key, &candidate_features).and_then(
            |subset| {
                guarded_clauses(examples, negatives_for_key, &subset)
                    .map(|clauses| (subset, clauses))
            },
        );
        let Some((features, clauses)) = chosen else {
            return Err(format!(
                "guarded induction: no guard separates `{}` state `{}` event `{}`",
                key.0, key.1, key.2
            ));
        };
        groups.insert(key.clone(), GuardedGroup { features, clauses });
    }
    let mut obligations = Vec::new();
    for ((role, state, event), group) in &groups {
        let features = if group.features.is_empty() {
            "unconditional".to_string()
        } else {
            group.features.join(", ")
        };
        obligations.push(format!(
            "`{role}.{state}` on `{event}` guarded by [{features}]"
        ));
        for clause in &group.clauses {
            let when = if clause.when.is_empty() {
                "otherwise".to_string()
            } else {
                clause
                    .when
                    .iter()
                    .map(|(key, value)| format!("{key} == {value}"))
                    .collect::<Vec<_>>()
                    .join(" && ")
            };
            obligations.push(format!("  when {when} -> `{}`", clause.next));
        }
    }
    let mut exclusions = Vec::new();
    for negative in negatives {
        if form_step_from_groups(&groups, negative) == Some(negative.next.as_str()) {
            return Err(format!(
                "guarded induction: negative transition `{}.{}` on `{}` -> `{}` still matches",
                negative.role, negative.state, negative.event, negative.next
            ));
        }
        obligations.push(format!(
            "forbidden guarded transition: `{}.{}` on `{}` with {:?} -> `{}`",
            negative.role, negative.state, negative.event, negative.features, negative.next
        ));
        exclusions.push(negative.clone());
    }
    let form = GuardedTransitionForm {
        groups,
        exclusions,
        obligations,
    };
    for (index, positive) in positives.iter().enumerate() {
        if form.step(
            &positive.role,
            &positive.state,
            &positive.event,
            &positive.features,
        ) != Some(positive.next.as_str())
        {
            return Err(format!(
                "guarded induction: learned form fails positive example {index}"
            ));
        }
    }
    for (index, negative) in negatives.iter().enumerate() {
        if form.step(
            &negative.role,
            &negative.state,
            &negative.event,
            &negative.features,
        ) == Some(negative.next.as_str())
        {
            return Err(format!(
                "guarded induction: negative example {index} still matches"
            ));
        }
    }
    Ok(form)
}

fn validate_guarded_examples(examples: &[GuardedExample], label: &str) -> Result<(), String> {
    for (index, example) in examples.iter().enumerate() {
        for (name, value) in [
            ("role", &example.role),
            ("state", &example.state),
            ("event", &example.event),
            ("next", &example.next),
        ] {
            if value.trim().is_empty() {
                return Err(format!(
                    "guarded induction: {label} example {index} has an empty {name}"
                ));
            }
        }
        for (key, value) in &example.features {
            if key.trim().is_empty() || value.trim().is_empty() {
                return Err(format!(
                    "guarded induction: {label} example {index} has an empty feature"
                ));
            }
        }
    }
    Ok(())
}

fn find_guard_subset(
    positives: &[&GuardedExample],
    negatives: &[&GuardedExample],
    candidates: &[String],
) -> Option<Vec<String>> {
    fn search(
        start: usize,
        current: &mut Vec<String>,
        candidates: &[String],
        positives: &[&GuardedExample],
        negatives: &[&GuardedExample],
        best: &mut Option<Vec<String>>,
    ) {
        if best
            .as_ref()
            .is_some_and(|found| current.len() >= found.len())
        {
            return;
        }
        if guarded_clauses(positives, negatives, current).is_some() {
            *best = Some(current.clone());
            return;
        }
        for index in start..candidates.len() {
            current.push(candidates[index].clone());
            search(index + 1, current, candidates, positives, negatives, best);
            current.pop();
        }
    }
    let mut best = None;
    search(
        0,
        &mut Vec::new(),
        candidates,
        positives,
        negatives,
        &mut best,
    );
    best
}

fn guarded_clauses(
    positives: &[&GuardedExample],
    negatives: &[&GuardedExample],
    subset: &[String],
) -> Option<Vec<GuardedClause>> {
    let mut assignments: BTreeMap<Vec<(String, String)>, String> = BTreeMap::new();
    for example in positives {
        let mut key = Vec::new();
        for feature in subset {
            let value = example.features.get(feature)?;
            key.push((feature.clone(), value.clone()));
        }
        if let Some(previous) = assignments.get(&key)
            && previous != &example.next
        {
            return None;
        }
        assignments.insert(key, example.next.clone());
    }
    for negative in negatives {
        let mut values = Vec::new();
        let mut complete = true;
        for feature in subset {
            match negative.features.get(feature) {
                Some(value) => values.push(value.clone()),
                None => {
                    complete = false;
                    break;
                }
            }
        }
        if !complete {
            continue;
        }
        if let Some(next) = positives
            .iter()
            .find(|example| {
                subset.iter().all(|feature| {
                    example.features.get(feature).map(String::as_str)
                        == negative.features.get(feature).map(String::as_str)
                })
            })
            .map(|example| example.next.as_str())
            && next == negative.next
        {
            return None;
        }
        if !values.is_empty() && values.iter().any(|value| value.is_empty()) {
            return None;
        }
    }
    let clauses = assignments
        .into_iter()
        .map(|(key, next)| GuardedClause {
            when: key.into_iter().collect(),
            next,
        })
        .collect();
    Some(clauses)
}

fn form_step_from_groups<'a>(
    groups: &'a BTreeMap<(String, String, String), GuardedGroup>,
    example: &GuardedExample,
) -> Option<&'a str> {
    let group = groups.get(&(
        example.role.clone(),
        example.state.clone(),
        example.event.clone(),
    ))?;
    group.clauses.iter().find_map(|clause| {
        clause
            .when
            .iter()
            .all(|(key, value)| example.features.get(key) == Some(value))
            .then_some(clause.next.as_str())
    })
}

impl GuardedTransitionForm {
    pub fn step(
        &self,
        role: &str,
        state: &str,
        event: &str,
        features: &BTreeMap<String, String>,
    ) -> Option<&str> {
        let group = self
            .groups
            .get(&(role.to_string(), state.to_string(), event.to_string()))?;
        group.clauses.iter().find_map(|clause| {
            clause
                .when
                .iter()
                .all(|(key, value)| features.get(key) == Some(value))
                .then_some(clause.next.as_str())
        })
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
    fn negative_evidence_records_exclusions_and_refuses_contradictions() {
        let positives = vec![
            TransitionExample::new("role", "pursue", "special", "evade"),
            TransitionExample::new("role", "evade", "contact", "return"),
        ];
        let negatives = vec![
            TransitionExample::new("role", "pursue", "special", "over"),
            TransitionExample::new("role", "evade", "contact", "pursue"),
        ];
        let form = induce_transitions_with_negatives(&positives, &negatives).expect("negatives");
        assert!(!form.allows(&negatives[0]));
        assert!(form.allows(&positives[0]));
        assert!(form.excluded.contains(&(
            "role".into(),
            "pursue".into(),
            "special".into(),
            "over".into()
        )));
        let contradiction = induce_transitions_with_negatives(&positives, &[positives[0].clone()])
            .expect_err("contradiction");
        assert!(contradiction.contains("contradicts"), "{contradiction}");

        let order_pos = vec![vec!["a".into(), "b".into()]];
        let order_neg = vec![vec!["b".into(), "a".into()]];
        let order = induce_order_with_negatives(&order_pos, &order_neg).expect("order negatives");
        assert!(order.validate(&order_neg[0]).is_err());
        let generalized_pos = vec![
            vec!["a".to_string(), "b".to_string(), "c".to_string()],
            vec!["d".to_string()],
        ];
        let generalized_neg = vec![vec![
            "a".to_string(),
            "b".to_string(),
            "c".to_string(),
            "d".to_string(),
        ]];
        let generalized =
            induce_order_with_negatives(&generalized_pos, &generalized_neg).expect("generalized");
        assert!(
            generalized
                .forbidden_adjacencies
                .contains(&("c".to_string(), "d".to_string()))
        );
        assert!(generalized.validate(&generalized_neg[0]).is_err());
        assert!(
            generalized
                .validate(&["c".to_string(), "d".to_string()])
                .is_err()
        );
        assert!(generalized.validate(&generalized_pos[1]).is_ok());
        let bad_negative =
            induce_order_with_negatives(&order_pos, &order_pos).expect_err("positive as negative");
        assert!(
            bad_negative.contains("negative example 0"),
            "{bad_negative}"
        );
    }

    #[test]
    fn guarded_transitions_learn_guards_and_use_negative_evidence() {
        let positives = vec![
            GuardedExample::new(
                "gate",
                "closed",
                "request",
                &[("auth", "yes"), ("kind", "a")],
                "open",
            ),
            GuardedExample::new(
                "gate",
                "closed",
                "request",
                &[("auth", "yes"), ("kind", "b")],
                "open",
            ),
        ];
        let negatives = vec![GuardedExample::new(
            "gate",
            "closed",
            "request",
            &[("auth", "no"), ("kind", "a")],
            "open",
        )];
        let form = induce_guarded_transitions(&positives, &negatives).expect("guarded");
        let features = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
                .collect::<BTreeMap<_, _>>()
        };
        assert_eq!(
            form.step(
                "gate",
                "closed",
                "request",
                &features(&[("auth", "yes"), ("kind", "a")])
            ),
            Some("open")
        );
        assert_eq!(
            form.step(
                "gate",
                "closed",
                "request",
                &features(&[("auth", "no"), ("kind", "a")])
            ),
            None
        );
        let conditional = vec![
            GuardedExample::new("gate", "closed", "request", &[("auth", "yes")], "open"),
            GuardedExample::new("gate", "closed", "request", &[("auth", "no")], "closed"),
        ];
        let form = induce_guarded_transitions(&conditional, &[]).expect("branches");
        assert_eq!(
            form.step("gate", "closed", "request", &features(&[("auth", "no")])),
            Some("closed")
        );
        let three_positives = vec![
            GuardedExample::new(
                "gate",
                "closed",
                "request",
                &[("a", "1"), ("b", "1"), ("c", "1")],
                "open",
            ),
            GuardedExample::new(
                "gate",
                "closed",
                "request",
                &[("a", "1"), ("b", "0"), ("c", "0")],
                "open",
            ),
            GuardedExample::new(
                "gate",
                "closed",
                "request",
                &[("a", "0"), ("b", "1"), ("c", "0")],
                "open",
            ),
        ];
        let three_negatives = vec![GuardedExample::new(
            "gate",
            "closed",
            "request",
            &[("a", "1"), ("b", "1"), ("c", "0")],
            "open",
        )];
        let three = induce_guarded_transitions(&three_positives, &three_negatives)
            .expect("three-feature guard");
        assert_eq!(
            three.step(
                "gate",
                "closed",
                "request",
                &features(&[("a", "1"), ("b", "1"), ("c", "0")])
            ),
            None
        );
        let conflict = vec![
            GuardedExample::new("gate", "closed", "request", &[("auth", "yes")], "open"),
            GuardedExample::new("gate", "closed", "request", &[("auth", "yes")], "closed"),
        ];
        assert!(induce_guarded_transitions(&conflict, &[]).is_err());
    }

    #[test]
    fn order_form_learns_required_orders_and_tolerates_free_pairs() {
        let examples = vec![
            vec![
                "input".to_string(),
                "resolve".to_string(),
                "render".to_string(),
            ],
            vec![
                "input".to_string(),
                "resolve".to_string(),
                "render".to_string(),
            ],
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
