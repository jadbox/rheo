//! A constraint notebook: a thin, explainable layer over `Spec`.
//!
//! The notebook does not solve anything new. It asks the same exact LP for a
//! plan and then explains it:
//! - which constraints are tight (slack);
//! - what relaxing a constraint by one unit would buy (a re-solve, not a
//!   floating-point dual);
//! - when infeasible, a minimal conflicting set found by deletion (an IIS),
//!   so the user sees which requirements cannot coexist.
//!
//! The re-solve is deliberately honest: it reports the *tested* one-unit move,
//! never a derivative inferred from a tolerance.

use crate::exact::{Exact, to_f64};
use crate::lp::{LpError, Relation, Sense};
use crate::spec::{Spec, SpecError, ValueSpec};

#[derive(Debug, Clone, PartialEq)]
pub enum Status {
    Feasible,
    Optimal,
    Infeasible,
    Unbounded,
    Unknown(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tight {
    pub label: String,
    pub slack: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Relaxation {
    pub label: String,
    pub delta: f64,
    pub objective: f64,
}

#[derive(Debug, Clone)]
pub struct NotebookReport {
    pub status: Status,
    pub objective_label: String,
    pub objective: Option<f64>,
    pub plan: Vec<(String, f64)>,
    pub tight: Vec<Tight>,
    pub relaxations: Vec<Relaxation>,
    /// The minimal infeasible subset of constraint labels; empty otherwise.
    pub conflict: Vec<String>,
    pub certificate: Option<String>,
}

const EPSILON: f64 = 1e-6;
const MAX_IIS: usize = 24;

pub fn solve(spec: &Spec) -> NotebookReport {
    let objective_label = spec.objective_label.clone();
    match spec.solve() {
        Ok(solution) => {
            let optimal = spec
                .activities
                .iter()
                .any(|activity| to_f64(activity.objective.lo()) != 0.0);
            let plan = solution
                .values
                .iter()
                .map(|(name, value, _)| (name.clone(), *value))
                .collect::<Vec<_>>();
            let tight = tight_constraints(spec, &solution.values);
            let relaxations = if optimal {
                relaxations(spec, solution.objective)
            } else {
                Vec::new()
            };
            NotebookReport {
                status: if optimal {
                    Status::Optimal
                } else {
                    Status::Feasible
                },
                objective_label,
                objective: optimal.then_some(solution.objective),
                plan,
                tight,
                relaxations,
                conflict: Vec::new(),
                certificate: Some(solution.certificate),
            }
        }
        Err(error) => classify(error, spec, objective_label),
    }
}

fn classify(error: SpecError, spec: &Spec, objective_label: String) -> NotebookReport {
    let status = match &error {
        SpecError::Lp(LpError::Infeasible) => Status::Infeasible,
        SpecError::Lp(LpError::Unbounded) => Status::Unbounded,
        other => Status::Unknown(other.to_string()),
    };
    let conflict = if matches!(status, Status::Infeasible) {
        iis(spec)
    } else {
        Vec::new()
    };
    NotebookReport {
        status,
        objective_label,
        objective: None,
        plan: Vec::new(),
        tight: Vec::new(),
        relaxations: Vec::new(),
        conflict,
        certificate: None,
    }
}

fn tight_constraints(spec: &Spec, values: &[(String, f64, bool)]) -> Vec<Tight> {
    // Units are converted by `Spec::solve`; the notebook's own compiler
    // normalizes them, so a slack is only computed when the spec is unit-free.
    if spec.constraints.iter().any(|constraint| {
        constraint.unit.is_some() || constraint.terms.iter().any(|term| term.unit.is_some())
    }) || spec
        .constraints
        .iter()
        .any(|constraint| matches!(constraint.rhs, ValueSpec::Interval { .. }))
    {
        return Vec::new();
    }
    let by_name: std::collections::BTreeMap<&str, f64> = values
        .iter()
        .map(|(name, value, _)| (name.as_str(), *value))
        .collect();
    let mut tight = Vec::new();
    for constraint in &spec.constraints {
        let lhs: f64 = constraint
            .terms
            .iter()
            .map(|term| {
                let value = by_name.get(term.activity.as_str()).copied().unwrap_or(0.0);
                to_f64(term.coefficient.lo()) * value
            })
            .sum();
        let rhs = to_f64(constraint.rhs.lo());
        let slack = match constraint.relation {
            Relation::Le => rhs - lhs,
            Relation::Ge => lhs - rhs,
            Relation::Eq => (lhs - rhs).abs(),
        };
        if slack.abs() <= EPSILON * rhs.abs().max(1.0) {
            tight.push(Tight {
                label: constraint.label.clone(),
                slack,
            });
        }
    }
    tight
}

fn relaxations(spec: &Spec, baseline: f64) -> Vec<Relaxation> {
    let mut out = Vec::new();
    for (index, constraint) in spec.constraints.iter().enumerate() {
        if constraint.relation == Relation::Eq {
            continue;
        }
        let ValueSpec::Exact(rhs) = &constraint.rhs else {
            continue;
        };
        let one = Exact::from_integer(1.into());
        let relaxed = match constraint.relation {
            Relation::Le => rhs + &one,
            Relation::Ge => rhs - &one,
            Relation::Eq => continue,
        };
        let mut candidate = spec.clone();
        candidate.constraints[index].rhs = ValueSpec::Exact(relaxed);
        let Ok(solution) = candidate.solve() else {
            continue;
        };
        let delta = match spec.sense {
            Sense::Maximize => solution.objective - baseline,
            Sense::Minimize => baseline - solution.objective,
        };
        if delta.abs() > EPSILON {
            out.push(Relaxation {
                label: constraint.label.clone(),
                delta,
                objective: solution.objective,
            });
        }
    }
    out
}

/// A deletion-filter IIS: remove each constraint while the remainder is still
/// infeasible. The survivors are a minimal conflicting set. Bounded to small
/// notebooks; a larger model returns no explanation rather than guessing.
fn iis(spec: &Spec) -> Vec<String> {
    if spec.constraints.len() > MAX_IIS {
        return Vec::new();
    }
    let mut active: Vec<usize> = (0..spec.constraints.len()).collect();
    let mut index = 0;
    while index < active.len() {
        let mut candidate = active.clone();
        candidate.remove(index);
        let mut trial = spec.clone();
        trial.constraints = candidate
            .iter()
            .map(|at| spec.constraints[*at].clone())
            .collect();
        match trial.solve() {
            Err(SpecError::Lp(LpError::Infeasible)) => {
                active = candidate;
            }
            Ok(_) => index += 1,
            Err(_) => return Vec::new(),
        }
    }
    if active.is_empty() {
        vec!["bounds".to_string()]
    } else {
        active
            .into_iter()
            .map(|at| spec.constraints[at].label.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lp::{Relation, Sense};
    use crate::spec::{ActivitySpec, SpecConstraint, SpecTerm};

    fn activity(name: &str, objective: i64) -> ActivitySpec {
        ActivitySpec {
            name: name.to_string(),
            min: 0.0,
            max: 1e9,
            integer: false,
            objective: ValueSpec::Exact(Exact::from_integer(objective.into())),
            objective_unit: None,
            source: Some("test".to_string()),
        }
    }

    fn term(name: &str, coefficient: i64) -> SpecTerm {
        SpecTerm {
            activity: name.to_string(),
            coefficient: ValueSpec::Exact(Exact::from_integer(coefficient.into())),
            unit: None,
            source: Some("test".to_string()),
        }
    }

    #[test]
    fn a_feasible_notebook_reports_slack_and_tight() {
        let spec = Spec {
            sense: Sense::Minimize,
            objective_label: "feasibility".to_string(),
            objective_unit: None,
            activities: vec![activity("report", 0), activity("bike", 0)],
            constraints: vec![
                SpecConstraint {
                    label: "report".to_string(),
                    terms: vec![term("report", 1)],
                    relation: Relation::Eq,
                    rhs: ValueSpec::Exact(Exact::from_integer(6.into())),
                    unit: None,
                    source: None,
                },
                SpecConstraint {
                    label: "bike".to_string(),
                    terms: vec![term("bike", 1)],
                    relation: Relation::Eq,
                    rhs: ValueSpec::Exact(Exact::from_integer(3.into())),
                    unit: None,
                    source: None,
                },
                SpecConstraint {
                    label: "time".to_string(),
                    terms: vec![term("report", 1), term("bike", 1)],
                    relation: Relation::Le,
                    rhs: ValueSpec::Exact(Exact::from_integer(20.into())),
                    unit: None,
                    source: None,
                },
            ],
        };
        let report = solve(&spec);
        assert_eq!(report.status, Status::Feasible);
        assert!(
            report
                .plan
                .iter()
                .any(|(name, value)| name == "report" && *value == 6.0)
        );
        assert!(report.tight.iter().any(|tight| tight.label == "report"));
        assert!(!report.tight.iter().any(|tight| tight.label == "time"));
    }

    #[test]
    fn an_infeasible_notebook_names_a_conflict() {
        let spec = Spec {
            sense: Sense::Minimize,
            objective_label: "feasibility".to_string(),
            objective_unit: None,
            activities: vec![activity("report", 0), activity("bike", 0)],
            constraints: vec![
                SpecConstraint {
                    label: "report".to_string(),
                    terms: vec![term("report", 1)],
                    relation: Relation::Eq,
                    rhs: ValueSpec::Exact(Exact::from_integer(12.into())),
                    unit: None,
                    source: None,
                },
                SpecConstraint {
                    label: "bike".to_string(),
                    terms: vec![term("bike", 1)],
                    relation: Relation::Eq,
                    rhs: ValueSpec::Exact(Exact::from_integer(9.into())),
                    unit: None,
                    source: None,
                },
                SpecConstraint {
                    label: "time".to_string(),
                    terms: vec![term("report", 1), term("bike", 1)],
                    relation: Relation::Le,
                    rhs: ValueSpec::Exact(Exact::from_integer(20.into())),
                    unit: None,
                    source: None,
                },
            ],
        };
        let report = solve(&spec);
        assert_eq!(report.status, Status::Infeasible);
        assert!(
            report.conflict.contains(&"time".to_string()),
            "{:?}",
            report.conflict
        );
        assert!(report.conflict.len() >= 2, "{:?}", report.conflict);
    }

    #[test]
    fn relaxing_a_tight_constraint_reports_its_value() {
        let spec = Spec {
            sense: Sense::Maximize,
            objective_label: "utility".to_string(),
            objective_unit: None,
            activities: vec![activity("a", 3), activity("b", 5)],
            constraints: vec![SpecConstraint {
                label: "time".to_string(),
                terms: vec![term("a", 1), term("b", 1)],
                relation: Relation::Le,
                rhs: ValueSpec::Exact(Exact::from_integer(10.into())),
                unit: None,
                source: None,
            }],
        };
        let report = solve(&spec);
        assert_eq!(report.status, Status::Optimal);
        let relaxation = report
            .relaxations
            .iter()
            .find(|relaxation| relaxation.label == "time")
            .expect("time is binding");
        assert!((relaxation.delta - 5.0).abs() < 1e-6, "{relaxation:?}");
    }
}
