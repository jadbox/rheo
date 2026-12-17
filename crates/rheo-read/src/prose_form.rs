//! Prose form induction: discourse move order from example texts.
//!
//! The discourse reader already attests relations; this layer maps those
//! relations to generic move names and learns the partial order shared by
//! example documents. Move labels are ordinary prose move kinds, not
//! document- or domain-specific vocabulary.

use rheo_reason::induction::{OrderForm, induce_order, induce_order_with_negatives};

use crate::discourse::{Relation, read};

pub fn move_of(relation: &Relation) -> &'static str {
    match relation {
        Relation::Definition { .. } => "definition",
        Relation::Argument { .. } => "argument",
        Relation::Contrast { .. } => "contrast",
        Relation::Example { .. } => "example",
        Relation::Question { .. } => "question",
        Relation::Claim { .. } => "claim",
    }
}

/// The discourse moves of a text, in source order.
pub fn moves(text: &str) -> Vec<String> {
    read("example", text)
        .passages
        .iter()
        .map(|passage| move_of(&passage.relation).to_string())
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProseForm {
    pub order: OrderForm,
}

pub fn induce(examples: &[&str]) -> Result<ProseForm, String> {
    if examples.is_empty() {
        return Err("prose induction needs at least one example text".to_string());
    }
    let mut traces = Vec::new();
    for (index, text) in examples.iter().enumerate() {
        let trace = moves(text);
        if trace.is_empty() {
            return Err(format!(
                "prose induction: example {index} has no discourse moves"
            ));
        }
        traces.push(trace);
    }
    let order = induce_order(&traces)?;
    let form = ProseForm { order };
    for (index, trace) in traces.iter().enumerate() {
        form.validate_moves(trace).map_err(|reason| {
            format!("prose induction: learned form fails example {index}: {reason}")
        })?;
    }
    Ok(form)
}

pub fn induce_with_negatives(
    positives: &[&str],
    negatives: &[&str],
) -> Result<ProseForm, String> {
    if positives.is_empty() {
        return Err("prose induction needs at least one example text".to_string());
    }
    let positive_traces = positives
        .iter()
        .map(|text| moves(text))
        .collect::<Vec<_>>();
    let negative_traces = negatives
        .iter()
        .map(|text| moves(text))
        .collect::<Vec<_>>();
    let order = induce_order_with_negatives(&positive_traces, &negative_traces)?;
    let form = ProseForm { order };
    for (index, trace) in positive_traces.iter().enumerate() {
        form.validate_moves(trace).map_err(|reason| {
            format!("prose induction: learned form fails example {index}: {reason}")
        })?;
    }
    Ok(form)
}

impl ProseForm {
    pub fn moves(&self) -> Vec<&str> {
        self.order.phases.iter().map(String::as_str).collect()
    }

    pub fn obligations(&self) -> &[String] {
        &self.order.obligations
    }

    pub fn validate_moves(&self, moves: &[String]) -> Result<(), String> {
        self.order.validate(moves)
    }

    pub fn validate_text(&self, text: &str) -> Result<(), String> {
        let trace = moves(text);
        if trace.is_empty() {
            return Err("prose form: text has no discourse moves".to_string());
        }
        self.validate_moves(&trace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discourse_moves_are_read_and_induced() {
        let first =
            "An orbit is the path of a body around a center. For example, the Moon follows an orbit around Earth.";
        let second =
            "A group is a set with an associative operation. For example, the integers form a group under addition.";
        let mixed = "A matrix is an array of numbers. A matrix has rows and columns.";
        assert_eq!(moves(first), ["definition", "example"]);
        assert_eq!(moves(second), ["definition", "example"]);
        assert_eq!(moves(mixed), ["definition", "claim"]);
        let form = induce(&[first, second, mixed]).expect("prose form");
        assert!(form.obligations().iter().any(|line| line.contains("required phases")));
        assert!(form
            .obligations()
            .iter()
            .any(|line| line.contains("`definition` precedes `example`")));
        assert!(form
            .obligations()
            .iter()
            .any(|line| line.contains("`definition` precedes `claim`")));
        let good = "A vector is an arrow with length and direction. A vector has components. For example, force is a vector quantity.";
        assert!(form.validate_text(good).is_ok());
        let reversed =
            "For example, force is a vector quantity. A vector is an arrow with length and direction.";
        assert!(form.validate_text(reversed).is_err());
        let unknown = vec!["theorem".to_string()];
        assert!(form.validate_moves(&unknown).is_err());
        assert!(induce(&[]).is_err());
        assert!(induce(&[""]).is_err());
    }

    #[test]
    fn negative_prose_examples_are_refused() {
        let positive =
            "An orbit is the path of a body around a center. For example, the Moon follows an orbit around Earth.";
        let negative =
            "For example, force is a vector quantity. A vector is an arrow with length and direction.";
        let form = induce_with_negatives(&[positive], &[negative]).expect("prose negatives");
        assert!(form.validate_text(negative).is_err());
        assert!(form.order.excluded.contains(&moves(negative)));
        let contradiction = induce_with_negatives(&[positive], &[positive]).expect_err("same");
        assert!(contradiction.contains("negative example 0"), "{contradiction}");
    }

    #[test]
    fn question_and_contrast_moves_are_labeled() {
        assert_eq!(move_of(&Relation::Question { text: "why?".into() }), "question");
        assert_eq!(
            move_of(&Relation::Contrast {
                left: "a".into(),
                right: "b".into(),
                cue: "however".into(),
            }),
            "contrast"
        );
        assert_eq!(
            move_of(&Relation::Argument {
                premise: "p".into(),
                conclusion: "c".into(),
                cue: "because".into(),
                premise_cite: None,
            }),
            "argument"
        );
    }
}
