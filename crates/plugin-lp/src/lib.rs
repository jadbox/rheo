//! Prompt-level exact arithmetic, unit conversion, and linear programming.
//!
//! This is the neutral engine behind `rheo-read`'s and the CLI's `math-lp`
//! plugins. It has no document or `Reply` dependency: a caller supplies an
//! optional [`Measurer`] to ground a missing coefficient in a document.

pub mod notebook;
pub mod optimize;
pub use rheo_prose_audit as prose;

pub use notebook::NotebookAnswer;
pub use optimize::{
    CitedMeasurement, Outcome as OptimizeOutcome, looks_like_optimization,
    try_solve as try_optimize,
};
pub use rheo_math::notebook::Status as NotebookStatus;

pub use rheo_math::lp::Sense;
use rheo_math::spec::SpecSolution;

/// Dimensions used when grounding a coefficient in document prose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dimension {
    Long,
    Wide,
    High,
    Large,
    Heavy,
    Deep,
}

/// A document measurement found for a subject.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub value: String,
    pub unit: String,
    pub page: usize,
    pub sentence: String,
}

/// Optional document-measurement lookup for prompts that omit a per-unit
/// requirement (`How many shelves can I make from 12 feet?`).
pub trait Measurer {
    fn find(&self, subject: &str, dimension: Dimension) -> Option<Found>;
}

/// One prompt-level math answer.
#[derive(Debug)]
pub enum Answer {
    /// Not a math prompt; fall through to the caller.
    NotMath,
    /// A feasibility/trade-off notebook answer.
    Notebook(NotebookAnswer),
    Solved {
        solution: SpecSolution,
        citations: Vec<CitedMeasurement>,
    },
    Unknown(String),
    Refused(String),
}

/// Try optimization first, then exact calculation, matching the reader's
/// historical order.
pub fn answer(question: &str, measurer: Option<&dyn Measurer>) -> Answer {
    if let Some(answer) = notebook::try_answer(question) {
        return Answer::Notebook(answer);
    }
    match optimize::try_solve(question, measurer) {
        optimize::Outcome::NotOptimization => Answer::NotMath,
        optimize::Outcome::Unknown(reason) => Answer::Unknown(reason),
        optimize::Outcome::Refused(reason) => Answer::Refused(reason),
        optimize::Outcome::Solved {
            solution,
            citations,
        } => Answer::Solved {
            solution,
            citations,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_non_math_question_falls_through() {
        assert!(matches!(
            answer("Who wrote this chapter?", None),
            Answer::NotMath
        ));
    }
}
