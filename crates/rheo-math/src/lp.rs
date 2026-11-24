//! Mixed-integer linear programming over `good_lp` + `microlp`.
//!
//! The model is explicit; the solver is a pure-Rust backend (no C toolchain).
//! A solution is checked against every bound and constraint before it is
//! returned. Continuous values carry an explicit tolerance; an integer model
//! returns exact integers.

use good_lp::{Expression, ProblemVariables, Solution as _, SolverModel, Variable, variable};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sense {
    Maximize,
    Minimize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    Le,
    Ge,
    Eq,
}

#[derive(Debug, Clone)]
pub struct VariableSpec {
    pub name: String,
    pub min: f64,
    pub max: f64,
    pub integer: bool,
}

impl VariableSpec {
    pub fn continuous(name: impl Into<String>, min: f64, max: f64) -> Self {
        Self {
            name: name.into(),
            min,
            max,
            integer: false,
        }
    }

    pub fn integer(name: impl Into<String>, min: f64, max: f64) -> Self {
        Self {
            name: name.into(),
            min,
            max,
            integer: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Term {
    pub variable: usize,
    pub coefficient: f64,
}

impl Term {
    pub fn new(variable: usize, coefficient: f64) -> Self {
        Self {
            variable,
            coefficient,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Constraint {
    pub terms: Vec<Term>,
    pub relation: Relation,
    pub rhs: f64,
}

#[derive(Debug, Clone)]
pub struct Model {
    pub sense: Sense,
    pub variables: Vec<VariableSpec>,
    pub objective: Vec<Term>,
    pub constraints: Vec<Constraint>,
}

#[derive(Debug, Clone)]
pub struct Solution {
    pub values: Vec<f64>,
    pub objective: f64,
    pub solver_objective: f64,
    pub tolerance: f64,
    pub integer: bool,
    pub certificate: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LpError {
    Empty,
    Invalid(String),
    Infeasible,
    Unbounded,
    Solve(String),
    InvalidSolution(String),
}

impl fmt::Display for LpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(formatter, "empty model"),
            Self::Invalid(text) => write!(formatter, "invalid model: {text}"),
            Self::Infeasible => write!(formatter, "infeasible"),
            Self::Unbounded => write!(formatter, "unbounded"),
            Self::Solve(text) => write!(formatter, "solver refused: {text}"),
            Self::InvalidSolution(text) => write!(formatter, "solution failed the check: {text}"),
        }
    }
}

impl std::error::Error for LpError {}

const TOLERANCE: f64 = 1e-6;

/// Build and solve a model. The returned values have passed every bound and
/// constraint check within `TOLERANCE`; integer variables are exact.
pub fn solve(model: &Model) -> Result<Solution, LpError> {
    validate(model)?;
    let mut problem_variables = ProblemVariables::new();
    let variables: Vec<Variable> = model
        .variables
        .iter()
        .map(|spec| {
            let mut definition = variable().min(spec.min).max(spec.max);
            if spec.integer {
                definition = definition.integer();
            }
            problem_variables.add(definition)
        })
        .collect();
    let objective = expression(&model.objective, &variables);
    let mut problem = match model.sense {
        Sense::Maximize => problem_variables.maximise(&objective),
        Sense::Minimize => problem_variables.minimise(&objective),
    }
    .using(good_lp::microlp);
    for constraint in &model.constraints {
        let lhs = expression(&constraint.terms, &variables);
        let constraint = match constraint.relation {
            Relation::Le => lhs.leq(constraint.rhs),
            Relation::Ge => lhs.geq(constraint.rhs),
            Relation::Eq => lhs.eq(constraint.rhs),
        };
        problem = problem.with(constraint);
    }
    let solved = problem.solve().map_err(|error| {
        let text = error.to_string();
        let lower = text.to_lowercase();
        if lower.contains("infeasible") {
            LpError::Infeasible
        } else if lower.contains("unbounded") {
            LpError::Unbounded
        } else {
            LpError::Solve(text)
        }
    })?;
    let mut values: Vec<f64> = variables
        .iter()
        .map(|variable| solved.value(*variable))
        .collect();
    let mut integer = true;
    for (value, spec) in values.iter_mut().zip(&model.variables) {
        if !value.is_finite() {
            return Err(LpError::InvalidSolution(format!(
                "{} is not finite",
                spec.name
            )));
        }
        if spec.integer {
            let rounded = value.round();
            if (*value - rounded).abs() > TOLERANCE {
                return Err(LpError::InvalidSolution(format!(
                    "{} is not integral: {value}",
                    spec.name
                )));
            }
            *value = rounded;
        } else {
            integer = false;
        }
        if *value < spec.min - TOLERANCE || *value > spec.max + TOLERANCE {
            return Err(LpError::InvalidSolution(format!(
                "{} = {value} is outside [{}, {}]",
                spec.name, spec.min, spec.max
            )));
        }
    }
    check_constraints(model, &values)?;
    let objective_value = evaluate(&model.objective, &values);
    let solver_objective = solved.eval(&objective);
    if (objective_value - solver_objective).abs() > TOLERANCE * (1.0 + objective_value.abs()) {
        return Err(LpError::InvalidSolution(format!(
            "objective {objective_value} differs from the solver {solver_objective}"
        )));
    }
    let certificate = certificate(model, &values, objective_value);
    Ok(Solution {
        values,
        objective: objective_value,
        solver_objective,
        tolerance: TOLERANCE,
        integer,
        certificate,
    })
}

fn validate(model: &Model) -> Result<(), LpError> {
    if model.variables.is_empty() {
        return Err(LpError::Empty);
    }
    for spec in &model.variables {
        if !spec.min.is_finite() || !spec.max.is_finite() || spec.min > spec.max {
            return Err(LpError::Invalid(format!(
                "variable `{}` has an invalid bound",
                spec.name
            )));
        }
    }
    for term in &model.objective {
        if term.variable >= model.variables.len() || !term.coefficient.is_finite() {
            return Err(LpError::Invalid("objective term".to_string()));
        }
    }
    for constraint in &model.constraints {
        if constraint.terms.is_empty() || !constraint.rhs.is_finite() {
            return Err(LpError::Invalid(
                "empty or non-finite constraint".to_string(),
            ));
        }
        for term in &constraint.terms {
            if term.variable >= model.variables.len() || !term.coefficient.is_finite() {
                return Err(LpError::Invalid("constraint term".to_string()));
            }
        }
    }
    Ok(())
}

fn expression(terms: &[Term], variables: &[Variable]) -> Expression {
    terms
        .iter()
        .fold(Expression::from_other_affine(0.0), |expression, term| {
            expression + variables[term.variable] * term.coefficient
        })
}

fn evaluate(terms: &[Term], values: &[f64]) -> f64 {
    terms
        .iter()
        .map(|term| term.coefficient * values[term.variable])
        .sum()
}

fn check_constraints(model: &Model, values: &[f64]) -> Result<(), LpError> {
    for (at, constraint) in model.constraints.iter().enumerate() {
        let lhs = evaluate(&constraint.terms, values);
        let scale = 1.0 + constraint.rhs.abs() + lhs.abs();
        let holds = match constraint.relation {
            Relation::Le => lhs <= constraint.rhs + TOLERANCE * scale,
            Relation::Ge => lhs >= constraint.rhs - TOLERANCE * scale,
            Relation::Eq => (lhs - constraint.rhs).abs() <= TOLERANCE * scale,
        };
        if !holds {
            return Err(LpError::InvalidSolution(format!(
                "constraint {at} is {lhs} {:?} {}",
                constraint.relation, constraint.rhs
            )));
        }
    }
    Ok(())
}

fn certificate(model: &Model, values: &[f64], objective: f64) -> String {
    let mut body = String::from("reader-lp-v1\n");
    body.push_str(match model.sense {
        Sense::Maximize => "max\n",
        Sense::Minimize => "min\n",
    });
    for (index, spec) in model.variables.iter().enumerate() {
        body.push_str(&format!(
            "v {} {} {} {} {}\n",
            spec.name,
            bits(spec.min),
            bits(spec.max),
            spec.integer,
            bits(values[index])
        ));
    }
    for term in &model.objective {
        body.push_str(&format!("o {} {}\n", term.variable, bits(term.coefficient)));
    }
    for constraint in &model.constraints {
        body.push_str(&format!(
            "c {:?} {}\n",
            constraint.relation,
            bits(constraint.rhs)
        ));
        for term in &constraint.terms {
            body.push_str(&format!("t {} {}\n", term.variable, bits(term.coefficient)));
        }
    }
    body.push_str(&format!("obj {}\n", bits(objective)));
    format!("{:016x}", fnv1a64(body.as_bytes()))
}

fn bits(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuous_maximum() {
        let model = Model {
            sense: Sense::Maximize,
            variables: vec![
                VariableSpec::continuous("x", 0.0, 10.0),
                VariableSpec::continuous("y", 0.0, 10.0),
            ],
            objective: vec![Term::new(0, 3.0), Term::new(1, 2.0)],
            constraints: vec![
                Constraint {
                    terms: vec![Term::new(0, 1.0), Term::new(1, 1.0)],
                    relation: Relation::Le,
                    rhs: 4.0,
                },
                Constraint {
                    terms: vec![Term::new(0, 1.0)],
                    relation: Relation::Le,
                    rhs: 2.0,
                },
                Constraint {
                    terms: vec![Term::new(1, 1.0)],
                    relation: Relation::Le,
                    rhs: 3.0,
                },
            ],
        };
        let solution = solve(&model).expect("optimal");
        assert!((solution.objective - 10.0).abs() < 1e-6);
        assert!((solution.values[0] - 2.0).abs() < 1e-6);
        assert!((solution.values[1] - 2.0).abs() < 1e-6);
        assert!(!solution.integer);
    }

    #[test]
    fn integer_knapsack() {
        let model = Model {
            sense: Sense::Maximize,
            variables: vec![
                VariableSpec::integer("x", 0.0, 10.0),
                VariableSpec::integer("y", 0.0, 10.0),
            ],
            objective: vec![Term::new(0, 5.0), Term::new(1, 4.0)],
            constraints: vec![Constraint {
                terms: vec![Term::new(0, 2.0), Term::new(1, 3.0)],
                relation: Relation::Le,
                rhs: 12.0,
            }],
        };
        let solution = solve(&model).expect("optimal");
        assert_eq!(solution.objective, 30.0);
        assert_eq!(solution.values, vec![6.0, 0.0]);
        assert!(solution.integer);
    }

    #[test]
    fn minimum_and_certificate_are_deterministic() {
        let model = Model {
            sense: Sense::Minimize,
            variables: vec![
                VariableSpec::continuous("x", 0.0, 10.0),
                VariableSpec::continuous("y", 0.0, 10.0),
            ],
            objective: vec![Term::new(0, 1.0), Term::new(1, 1.0)],
            constraints: vec![Constraint {
                terms: vec![Term::new(0, 1.0), Term::new(1, 1.0)],
                relation: Relation::Ge,
                rhs: 5.0,
            }],
        };
        let first = solve(&model).expect("optimal");
        let second = solve(&model).expect("optimal");
        assert!((first.objective - 5.0).abs() < 1e-6);
        assert_eq!(first.certificate, second.certificate);
    }

    #[test]
    fn infeasible_refuses() {
        let model = Model {
            sense: Sense::Maximize,
            variables: vec![VariableSpec::continuous("x", 0.0, 10.0)],
            objective: vec![Term::new(0, 1.0)],
            constraints: vec![
                Constraint {
                    terms: vec![Term::new(0, 1.0)],
                    relation: Relation::Ge,
                    rhs: 2.0,
                },
                Constraint {
                    terms: vec![Term::new(0, 1.0)],
                    relation: Relation::Le,
                    rhs: 1.0,
                },
            ],
        };
        assert!(matches!(solve(&model), Err(LpError::Infeasible)));
    }

    #[test]
    fn a_bad_index_is_invalid() {
        let model = Model {
            sense: Sense::Maximize,
            variables: vec![VariableSpec::continuous("x", 0.0, 1.0)],
            objective: vec![Term::new(3, 1.0)],
            constraints: vec![],
        };
        assert!(matches!(solve(&model), Err(LpError::Invalid(_))));
    }
}
