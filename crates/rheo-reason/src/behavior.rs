//! Behavioral form induction: phase order from example action traces.
//!
//! A behavioral form is the partial order of phases shared by positive
//! examples. Phase names are arbitrary (input/render, parse/check, open/read/
//! close); the form carries required phases, optional phases, and strict
//! precedence pairs. Mixed orderings leave a pair unordered rather than
//! guessing or overfitting.

use crate::induction::{OrderForm, induce_order, induce_order_with_negatives};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BehaviorForm {
    pub order: OrderForm,
}

pub fn induce(examples: &[Vec<String>]) -> Result<BehaviorForm, String> {
    let order = induce_order(examples)?;
    let form = BehaviorForm { order };
    for (index, example) in examples.iter().enumerate() {
        form.validate(example).map_err(|reason| {
            format!("behavior induction: learned form fails example {index}: {reason}")
        })?;
    }
    Ok(form)
}

pub fn induce_with_negatives(
    positives: &[Vec<String>],
    negatives: &[Vec<String>],
) -> Result<BehaviorForm, String> {
    let order = induce_order_with_negatives(positives, negatives)?;
    let form = BehaviorForm { order };
    for (index, example) in positives.iter().enumerate() {
        form.validate(example).map_err(|reason| {
            format!("behavior induction: learned form fails example {index}: {reason}")
        })?;
    }
    Ok(form)
}

impl BehaviorForm {
    pub fn phases(&self) -> Vec<&str> {
        self.order.phases.iter().map(String::as_str).collect()
    }

    pub fn required(&self) -> Vec<&str> {
        self.order.required.iter().map(String::as_str).collect()
    }

    pub fn orders(&self) -> &[(String, String)] {
        &self.order.orders
    }

    pub fn obligations(&self) -> &[String] {
        &self.order.obligations
    }

    pub fn validate(&self, trace: &[String]) -> Result<(), String> {
        self.order.validate(trace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trace(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_string()).collect()
    }

    #[test]
    fn a_shared_phase_order_is_induced_and_checked() {
        let examples = vec![
            trace(&["input", "resolve", "render"]),
            trace(&["input", "resolve", "render"]),
        ];
        let form = induce(&examples).expect("behavior");
        assert_eq!(form.required(), ["input", "render", "resolve"]);
        assert!(form.orders().contains(&("input".into(), "resolve".into())));
        assert!(form.orders().contains(&("resolve".into(), "render".into())));
        assert!(
            form.validate(&trace(&["input", "render", "resolve"]))
                .is_err()
        );
        assert!(
            form.validate(&trace(&["render", "input", "resolve"]))
                .is_err()
        );
        assert!(form.validate(&trace(&["input", "resolve"])).is_err());
        assert!(
            form.validate(&trace(&["input", "resolve", "render"]))
                .is_ok()
        );
        assert!(
            form.validate(&trace(&["input", "mystery", "render"]))
                .is_err()
        );
        assert!(induce(&[]).is_err());
        assert!(induce(&[Vec::new()]).is_err());
    }

    #[test]
    fn negative_traces_are_rejected_and_contradictions_refuse() {
        let positives = vec![trace(&["parse", "resolve", "render"])];
        let negatives = vec![trace(&["resolve", "parse", "render"])];
        let form = induce_with_negatives(&positives, &negatives).expect("negatives");
        assert!(form.validate(&negatives[0]).is_err());
        assert!(form.validate(&negatives[0]).is_err());
        let error = induce_with_negatives(&positives, &positives).expect_err("contradiction");
        assert!(error.contains("negative example 0"), "{error}");
    }

    #[test]
    fn conflicting_orders_leave_the_pair_unordered() {
        let examples = vec![trace(&["a", "b"]), trace(&["b", "a"])];
        let form = induce(&examples).expect("behavior");
        assert!(form.orders().is_empty());
        assert!(form.validate(&trace(&["a", "b"])).is_ok());
        assert!(form.validate(&trace(&["b", "a"])).is_ok());
    }
}
