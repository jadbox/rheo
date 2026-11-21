//! Typed engine errors.
//!
//! The parser has `ParseError`; evaluation, retraction, queries, and branch
//! construction return `EngineError`. String conversion is kept for the CLI and
//! for the `.rheom` verifier's line diagnostics.

use std::fmt;

/// A failure in evaluation, retraction, query, or branch construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// The atom has no observed seed to retract.
    NoObservedSupport(String),
    /// No observed fact cites the requested span.
    NoObservedSpan(String),
    /// A negative dependency cycle among the named predicates.
    NegativeCycle(Vec<String>),
    /// The closure hit the iteration guard.
    ClosureDidNotConverge { local: bool },
    /// A rule head or guard did not ground under its binding.
    NotGround(String),
    /// A proof root is missing for an atom/interval.
    NoProofRoot(String),
    /// A shared-branch precondition failed.
    Branch(String),
    /// An open query could not resolve a table row.
    Query(String),
    /// An internal ledger or proof invariant failed.
    Internal(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoObservedSupport(atom) => {
                write!(f, "`{atom}` has no observed support")
            }
            Self::NoObservedSpan(source) => {
                write!(f, "no observed fact at `@src(\"{source}\")`")
            }
            Self::NegativeCycle(predicates) => {
                write!(
                    f,
                    "negative dependency cycle among: {}",
                    predicates.join(", ")
                )
            }
            Self::ClosureDidNotConverge { local: true } => {
                write!(f, "local closure did not converge after 10000 iterations")
            }
            Self::ClosureDidNotConverge { local: false } => {
                write!(f, "closure did not converge after 10000 iterations")
            }
            Self::NotGround(message)
            | Self::NoProofRoot(message)
            | Self::Branch(message)
            | Self::Query(message)
            | Self::Internal(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<EngineError> for String {
    fn from(error: EngineError) -> Self {
        error.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_errors_display_and_stringify() {
        assert_eq!(
            EngineError::NoObservedSupport("p(a)".to_string()).to_string(),
            "`p(a)` has no observed support"
        );
        assert_eq!(
            EngineError::NoObservedSpan("a".to_string()).to_string(),
            "no observed fact at `@src(\"a\")`"
        );
        assert_eq!(
            EngineError::NegativeCycle(vec!["p".to_string(), "q".to_string()]).to_string(),
            "negative dependency cycle among: p, q"
        );
        assert_eq!(
            EngineError::ClosureDidNotConverge { local: false }.to_string(),
            "closure did not converge after 10000 iterations"
        );
        assert_eq!(
            EngineError::ClosureDidNotConverge { local: true }.to_string(),
            "local closure did not converge after 10000 iterations"
        );
        assert_eq!(
            String::from(EngineError::NotGround("head is not ground".to_string())),
            "head is not ground"
        );
    }
}
