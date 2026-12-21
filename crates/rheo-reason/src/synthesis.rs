//! S4.2: a finite boolean branch cascade is a decision table.
//!
//! The table optimizer already finds the minimum-check decision and proves it
//! over every class. This bridge reads the cascade out of `CoreIR`, builds the
//! cascade's own truth table, and emits the optimized decision back as
//! `CoreIR`. The certificate is exhaustive over the cascade's conditions, not
//! sampled: the table *is* the cascade.

use crate::core_ir::{Atom, CoreIR, Node};
use crate::table::{self, Class, Decision, Options, Table, Tree};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// 2^8 classes is the largest table this bridge builds; the optimizer's own
/// candidate bound is the second guard, and a wider cascade is a named refusal.
pub const MAX_CONDITIONS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CascadeError {
    /// A literal with no arm is a constant, not a cascade.
    Empty,
    /// The guard is not a boolean variable.
    NotACondition(String),
    /// A term is not a literal output.
    NotAnOutput(String),
    /// A term is itself a branch: a decision tree, not an ordered cascade.
    Nested,
    /// The same condition is tested twice.
    Repeated(String),
    /// More than `MAX_CONDITIONS`.
    TooWide(usize),
    /// The table optimizer found no decision.
    Optimizer(String),
    /// The emitted `CoreIR` disagrees with the truth table.
    NotEquivalent(String),
}

impl fmt::Display for CascadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "a cascade needs at least one condition and arm"),
            Self::NotACondition(guard) => {
                write!(f, "a cascade guard is not a boolean variable: {guard}")
            }
            Self::NotAnOutput(term) => write!(f, "a cascade term is not a literal output: {term}"),
            Self::Nested => write!(f, "a cascade term is a nested branch, not an ordered arm"),
            Self::Repeated(condition) => write!(f, "condition `{condition}` is tested twice"),
            Self::TooWide(n) => write!(
                f,
                "cascade has {n} conditions; the table bridge stops at {MAX_CONDITIONS}"
            ),
            Self::Optimizer(reason) => write!(f, "table optimizer: {reason}"),
            Self::NotEquivalent(class) => {
                write!(f, "the emitted branch disagrees with class `{class}`")
            }
        }
    }
}

/// The proof: the cascade's truth table, the optimized decision, and the
/// emitted `CoreIR`. `verify` re-checks a core against the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Certificate {
    pub conditions: Vec<String>,
    pub classes: Vec<Class>,
    pub original_checks: usize,
    pub optimized_checks: usize,
    pub max_checks: usize,
    pub decision: Decision,
    pub core: CoreIR,
}

impl Certificate {
    /// Re-check `core` on every class. A tampered core fails even when the
    /// decision text is unchanged.
    pub fn verify(&self, core: &CoreIR) -> Result<(), CascadeError> {
        for class in &self.classes {
            let actual = evaluate(core, &class.values)?;
            if actual != class.output {
                return Err(CascadeError::NotEquivalent(class.name.clone()));
            }
        }
        Ok(())
    }

    /// The optimized decision costs no more checks than the source order.
    /// Returns `true` when `self.optimized_checks` is less than self.original_checks.
    pub fn saves_checks(&self) -> bool {
        self.optimized_checks < self.original_checks
    }

    pub fn receipt(&self) -> String {
        format!(
            "conditions {}; classes {}; checks {} -> {} (max {}); {}",
            self.conditions.len(),
            self.classes.len(),
            self.original_checks,
            self.optimized_checks,
            self.max_checks,
            self.decision.render()
        )
    }
}

/// Read the ordered cascade, build its truth table, optimize, emit `CoreIR`.
pub fn synthesize_cascade(root: &CoreIR, options: Options) -> Result<Certificate, CascadeError> {
    let cascade = read_cascade(root)?;
    if cascade.conditions.len() > MAX_CONDITIONS {
        return Err(CascadeError::TooWide(cascade.conditions.len()));
    }
    let (classes, original_checks) = truth_table(&cascade);
    let table = Table {
        conditions: cascade.conditions.clone(),
        classes,
    };
    let candidate = table::optimize(&table, options)
        .map_err(|error| CascadeError::Optimizer(error.to_string()))?;
    let core = decision_core(&candidate.decision);
    let certificate = Certificate {
        conditions: cascade.conditions,
        classes: table.classes.clone(),
        original_checks,
        optimized_checks: candidate.proof.total_checks,
        max_checks: candidate.proof.max_checks,
        decision: candidate.decision,
        core,
    };
    certificate.verify(&certificate.core)?;
    Ok(certificate)
}

/// The ordered cascade an input `Branch` chain names.
struct Cascade {
    conditions: Vec<String>,
    arms: Vec<(String, String)>,
    default: String,
}

fn read_cascade(root: &CoreIR) -> Result<Cascade, CascadeError> {
    let mut conditions = Vec::new();
    let mut seen = BTreeSet::new();
    let mut arms = Vec::new();
    let mut node = root;
    loop {
        match &node.node {
            Node::Branch { guard, then, other } => {
                let condition = condition_name(guard)?;
                if !seen.insert(condition.clone()) {
                    return Err(CascadeError::Repeated(condition));
                }
                if matches!(then.node, Node::Branch { .. }) {
                    return Err(CascadeError::Nested);
                }
                let output = literal(then)?;
                conditions.push(condition.clone());
                arms.push((condition, output));
                node = other;
            }
            Node::Atom(Atom::Lit(value)) => {
                if arms.is_empty() {
                    return Err(CascadeError::Empty);
                }
                return Ok(Cascade {
                    conditions,
                    arms,
                    default: value.clone(),
                });
            }
            _ => return Err(CascadeError::NotAnOutput(node.key())),
        }
    }
}

fn condition_name(guard: &CoreIR) -> Result<String, CascadeError> {
    match &guard.node {
        Node::Atom(Atom::Var(name)) => Ok(name.clone()),
        _ => Err(CascadeError::NotACondition(guard.key())),
    }
}

fn literal(term: &CoreIR) -> Result<String, CascadeError> {
    match &term.node {
        Node::Atom(Atom::Lit(value)) => Ok(value.clone()),
        _ => Err(CascadeError::NotAnOutput(term.key())),
    }
}

/// Every assignment of the cascade's conditions, in bit order, with the
/// cascade's own output and the source's unit-check count.
fn truth_table(cascade: &Cascade) -> (Vec<Class>, usize) {
    let conditions = &cascade.conditions;
    let arms = &cascade.arms;
    let count = 1usize << conditions.len();
    let width = conditions.len();
    let mut classes = Vec::with_capacity(count);
    let mut checks = 0usize;
    for mask in 0..count {
        let mut values = BTreeMap::new();
        for (index, condition) in conditions.iter().enumerate() {
            values.insert(condition.clone(), mask & (1 << index) != 0);
        }
        let mut output = cascade.default.clone();
        let mut spent = arms.len();
        for (index, (condition, arm)) in arms.iter().enumerate() {
            if values[condition] {
                output = arm.clone();
                spent = index + 1;
                break;
            }
        }
        checks += spent;
        classes.push(Class {
            name: format!("{mask:0width$b}"),
            output,
            values,
        });
    }
    (classes, checks)
}

fn decision_core(decision: &Decision) -> CoreIR {
    match decision {
        Decision::Ordered {
            order,
            branches,
            default,
        } => {
            let mut node = CoreIR::lit(default.clone());
            for condition in order.iter().rev() {
                node = CoreIR::branch(
                    CoreIR::var(condition.clone()),
                    CoreIR::lit(branches[condition].clone()),
                    node,
                );
            }
            node
        }
        Decision::Tree(tree) => tree_core(tree),
    }
}

fn tree_core(tree: &Tree) -> CoreIR {
    match tree {
        Tree::Leaf(output) => CoreIR::lit(output.clone()),
        Tree::Test(node) => CoreIR::branch(
            CoreIR::var(node.condition.clone()),
            tree_core(&node.when_true),
            tree_core(&node.when_false),
        ),
    }
}

/// Evaluate a branch cascade over a fixed assignment.
fn evaluate(core: &CoreIR, values: &BTreeMap<String, bool>) -> Result<String, CascadeError> {
    let mut node = core;
    loop {
        match &node.node {
            Node::Branch { guard, then, other } => {
                let condition = condition_name(guard)?;
                let value = values
                    .get(&condition)
                    .ok_or_else(|| CascadeError::NotACondition(condition.clone()))?;
                node = if *value { then } else { other };
            }
            Node::Atom(Atom::Lit(value)) => return Ok(value.clone()),
            _ => return Err(CascadeError::NotAnOutput(node.key())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cascade(arms: &[(&str, &str)], default: &str) -> CoreIR {
        let mut node = CoreIR::lit(default);
        for (condition, output) in arms.iter().rev() {
            node = CoreIR::branch(CoreIR::var(*condition), CoreIR::lit(*output), node);
        }
        node
    }

    #[test]
    fn a_redundant_cascade_keeps_only_the_distinction_that_matters() {
        // `c` decides the output; `a` and `b` are never a distinction.
        let core = cascade(&[("c", "Y"), ("a", "X"), ("b", "X")], "X");
        let certificate = synthesize_cascade(&core, Options::default()).expect("synthesized");
        assert_eq!(certificate.classes.len(), 8);
        assert_eq!(certificate.conditions, vec!["c", "a", "b"]);
        assert_eq!(certificate.original_checks, 14);
        assert_eq!(certificate.optimized_checks, 8);
        assert!(certificate.saves_checks());
        certificate.verify(&certificate.core).expect("exact");
        assert_eq!(
            certificate.core.key(),
            CoreIR::branch(CoreIR::var("c"), CoreIR::lit("Y"), CoreIR::lit("X")).key()
        );
        assert!(
            certificate.receipt().contains("checks 14 -> 8"),
            "{}",
            certificate.receipt()
        );
    }

    #[test]
    fn an_already_minimal_cascade_is_proved_not_worse() {
        let core = cascade(&[("a", "A"), ("b", "B")], "C");
        let certificate = synthesize_cascade(&core, Options::default()).expect("synthesized");
        assert_eq!(certificate.classes.len(), 4);
        assert!(certificate.optimized_checks <= certificate.original_checks);
        certificate.verify(&certificate.core).expect("exact");
    }

    #[test]
    fn a_tampered_core_fails_the_exhaustive_proof() {
        let core = cascade(&[("a", "A"), ("b", "B")], "C");
        let certificate = synthesize_cascade(&core, Options::default()).expect("synthesized");
        let tampered = CoreIR::branch(CoreIR::var("a"), CoreIR::lit("B"), CoreIR::lit("C"));
        assert!(certificate.verify(&tampered).is_err());
    }

    #[test]
    fn a_nested_branch_is_not_an_ordered_cascade() {
        let inner = CoreIR::branch(CoreIR::var("b"), CoreIR::lit("A"), CoreIR::lit("B"));
        let core = CoreIR::branch(CoreIR::var("a"), inner, CoreIR::lit("C"));
        assert_eq!(
            synthesize_cascade(&core, Options::default()),
            Err(CascadeError::Nested)
        );
    }

    #[test]
    fn a_non_variable_guard_is_refused() {
        let guard = CoreIR::app("eq", vec![CoreIR::var("a"), CoreIR::lit("1")]);
        let core = CoreIR::branch(guard, CoreIR::lit("A"), CoreIR::lit("B"));
        assert!(matches!(
            synthesize_cascade(&core, Options::default()),
            Err(CascadeError::NotACondition(_))
        ));
    }

    #[test]
    fn a_repeated_condition_is_refused() {
        let core = CoreIR::branch(
            CoreIR::var("a"),
            CoreIR::lit("A"),
            CoreIR::branch(CoreIR::var("a"), CoreIR::lit("B"), CoreIR::lit("C")),
        );
        assert_eq!(
            synthesize_cascade(&core, Options::default()),
            Err(CascadeError::Repeated("a".to_string()))
        );
    }
}
