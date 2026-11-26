//! Abstract, domain-free optimization specification with units, intervals, and
//! source provenance.
//!
//! One law covers every allocation, diet, workshop, farm, cutting, staffing,
//! transport, and blending problem: activities with objective rates and
//! dimensioned resource flows, subject to dimensioned linear constraints.
//!
//! - Every unit pair in a constraint is reconciled with exact `BigRational`
//!   conversion; incompatible dimensions refuse.
//! - Interval coefficients or bounds (`[lo, hi]`) compile via the Soyster
//!   worst-case robust LP law (guaranteed feasible for every realization in
//!   the interval) and label the solution `robust = true`. An equality with a
//!   non-degenerate interval refuses.
//! - Every parameter may carry a source citation; the certificate hashes the
//!   sources, conversions, model, and checked solution.

use crate::exact::{Exact, format_exact, to_f64};
use crate::lp::{self, Constraint, LpError, Model, Relation, Sense, Term, VariableSpec};
use crate::units::{Conversion, Unit, UnitError, convert, resolve};
use std::collections::BTreeMap;
use std::fmt;

/// A numeric coefficient or bound: exact or an explicit closed interval.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueSpec {
    Exact(Exact),
    Interval { lo: Exact, hi: Exact },
}

impl ValueSpec {
    pub fn exact(value: Exact) -> Self {
        Self::Exact(value)
    }

    pub fn interval(lo: Exact, hi: Exact) -> Result<Self, SpecError> {
        if lo > hi {
            return Err(SpecError::InvalidInterval {
                lo: format_exact(&lo),
                hi: format_exact(&hi),
            });
        }
        if lo == hi {
            Ok(Self::Exact(lo))
        } else {
            Ok(Self::Interval { lo, hi })
        }
    }

    pub fn lo(&self) -> &Exact {
        match self {
            Self::Exact(v) => v,
            Self::Interval { lo, .. } => lo,
        }
    }

    pub fn hi(&self) -> &Exact {
        match self {
            Self::Exact(v) => v,
            Self::Interval { hi, .. } => hi,
        }
    }

    pub fn is_interval(&self) -> bool {
        matches!(self, Self::Interval { .. })
    }

    pub fn convert_unit(
        &self,
        from: &Unit,
        to: &Unit,
    ) -> Result<(Self, Vec<Conversion>), UnitError> {
        match self {
            Self::Exact(v) => {
                let (v, conv) = convert(v, from, to)?;
                Ok((Self::Exact(v), conv.into_iter().collect()))
            }
            Self::Interval { lo, hi } => {
                let (lo, c1) = convert(lo, from, to)?;
                let (hi, c2) = convert(hi, from, to)?;
                let mut convs = Vec::new();
                if let Some(c) = c1 {
                    convs.push(c);
                }
                if let Some(c) = c2 {
                    convs.push(c);
                }
                Ok((Self::Interval { lo, hi }, convs))
            }
        }
    }
}

/// One activity (decision variable) in the abstract optimization problem.
#[derive(Debug, Clone)]
pub struct ActivitySpec {
    pub name: String,
    pub min: f64,
    pub max: f64,
    pub integer: bool,
    pub objective: ValueSpec,
    pub objective_unit: Option<String>,
    pub source: Option<String>,
}

/// One term in a linear constraint: `coefficient * activity`.
#[derive(Debug, Clone)]
pub struct SpecTerm {
    pub activity: String,
    pub coefficient: ValueSpec,
    pub unit: Option<String>,
    pub source: Option<String>,
}

/// One linear constraint over activities, with an optional resource name and
/// unit that every term must dimensionally match.
#[derive(Debug, Clone)]
pub struct SpecConstraint {
    pub label: String,
    pub terms: Vec<SpecTerm>,
    pub relation: Relation,
    pub rhs: ValueSpec,
    pub unit: Option<String>,
    pub source: Option<String>,
}

/// A complete, domain-free optimization specification.
#[derive(Debug, Clone)]
pub struct Spec {
    pub sense: Sense,
    pub objective_label: String,
    pub objective_unit: Option<String>,
    pub activities: Vec<ActivitySpec>,
    pub constraints: Vec<SpecConstraint>,
}

#[derive(Debug, Clone)]
pub struct SpecSolution {
    pub sense: Sense,
    pub objective_label: String,
    pub objective_unit: Option<String>,
    pub objective: f64,
    pub values: Vec<(String, f64, bool)>,
    pub integer: bool,
    pub robust: bool,
    pub tolerance: f64,
    pub conversions: Vec<Conversion>,
    pub sources: Vec<String>,
    pub certificate: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    Empty,
    UnknownActivity(String),
    DuplicateActivity(String),
    InvalidInterval { lo: String, hi: String },
    IntervalEquality(String),
    Unit(UnitError),
    Lp(LpError),
}

impl fmt::Display for SpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(formatter, "optimization problem has no activities"),
            Self::UnknownActivity(name) => write!(formatter, "unknown activity `{name}`"),
            Self::DuplicateActivity(name) => write!(formatter, "duplicate activity `{name}`"),
            Self::InvalidInterval { lo, hi } => {
                write!(formatter, "invalid interval [{lo}, {hi}]")
            }
            Self::IntervalEquality(label) => write!(
                formatter,
                "constraint `{label}` cannot satisfy an equality over an interval"
            ),
            Self::Unit(error) => write!(formatter, "{error}"),
            Self::Lp(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for SpecError {}

impl From<UnitError> for SpecError {
    fn from(error: UnitError) -> Self {
        Self::Unit(error)
    }
}

impl From<LpError> for SpecError {
    fn from(error: LpError) -> Self {
        Self::Lp(error)
    }
}

impl Spec {
    /// Validate dimensions, convert units exactly, apply robust interval
    /// worst-casing, solve with `microlp`, verify every constraint, and certify.
    pub fn solve(&self) -> Result<SpecSolution, SpecError> {
        if self.activities.is_empty() {
            return Err(SpecError::Empty);
        }

        let mut index_by_name: BTreeMap<&str, usize> = BTreeMap::new();
        let mut variables = Vec::with_capacity(self.activities.len());
        let mut objective = Vec::with_capacity(self.activities.len());
        let mut conversions: Vec<Conversion> = Vec::new();
        let mut sources: Vec<String> = Vec::new();
        let mut robust = false;

        let target_obj_unit = self.objective_unit.as_deref().map(resolve);

        for (at, activity) in self.activities.iter().enumerate() {
            if index_by_name.insert(activity.name.as_str(), at).is_some() {
                return Err(SpecError::DuplicateActivity(activity.name.clone()));
            }
            if let Some(source) = &activity.source {
                push_unique(&mut sources, source);
            }
            variables.push(VariableSpec {
                name: activity.name.clone(),
                min: activity.min,
                max: activity.max,
                integer: activity.integer,
            });

            let obj_val = match (&activity.objective_unit, &target_obj_unit) {
                (Some(from_name), Some(to_unit)) => {
                    let from_unit = resolve(from_name);
                    let (converted, convs) =
                        activity.objective.convert_unit(&from_unit, to_unit)?;
                    push_conversions(&mut conversions, convs);
                    converted
                }
                _ => activity.objective.clone(),
            };
            if obj_val.is_interval() {
                robust = true;
            }
            // Worst-case robust objective: lo for Maximize, hi for Minimize.
            let coeff = match self.sense {
                Sense::Maximize => to_f64(obj_val.lo()),
                Sense::Minimize => to_f64(obj_val.hi()),
            };
            if coeff != 0.0 {
                objective.push(Term::new(at, coeff));
            }
        }

        let mut constraints = Vec::with_capacity(self.constraints.len());
        for constraint in &self.constraints {
            if let Some(source) = &constraint.source {
                push_unique(&mut sources, source);
            }
            // Pick the target unit for this constraint: prefer the finest unit
            // among the RHS and its terms so integers stay clean (`feet` -> `inches`).
            let target_unit = finest_unit(constraint)?;
            let rhs_val = match (&constraint.unit, &target_unit) {
                (Some(from_name), Some(to_unit)) => {
                    let from_unit = resolve(from_name);
                    let (converted, convs) = constraint.rhs.convert_unit(&from_unit, to_unit)?;
                    push_conversions(&mut conversions, convs);
                    converted
                }
                _ => constraint.rhs.clone(),
            };
            if rhs_val.is_interval() {
                robust = true;
                if constraint.relation == Relation::Eq {
                    return Err(SpecError::IntervalEquality(constraint.label.clone()));
                }
            }
            let rhs = match constraint.relation {
                Relation::Le => to_f64(rhs_val.lo()),
                Relation::Ge => to_f64(rhs_val.hi()),
                Relation::Eq => to_f64(rhs_val.lo()),
            };

            let mut terms = Vec::with_capacity(constraint.terms.len());
            for term in &constraint.terms {
                let &var_index = index_by_name
                    .get(term.activity.as_str())
                    .ok_or_else(|| SpecError::UnknownActivity(term.activity.clone()))?;
                if let Some(source) = &term.source {
                    push_unique(&mut sources, source);
                }
                let coeff_val = match (&term.unit, &target_unit) {
                    (Some(from_name), Some(to_unit)) => {
                        let from_unit = resolve(from_name);
                        let (converted, convs) =
                            term.coefficient.convert_unit(&from_unit, to_unit)?;
                        push_conversions(&mut conversions, convs);
                        converted
                    }
                    _ => term.coefficient.clone(),
                };
                if coeff_val.is_interval() {
                    robust = true;
                    if constraint.relation == Relation::Eq {
                        return Err(SpecError::IntervalEquality(constraint.label.clone()));
                    }
                }
                // Soyster worst-case robust LHS for non-negative x_i >= 0:
                // - For `<=`: worst case uses hi (maximum consumption).
                // - For `>=`: worst case uses lo (minimum contribution).
                let coeff = match constraint.relation {
                    Relation::Le => to_f64(coeff_val.hi()),
                    Relation::Ge => to_f64(coeff_val.lo()),
                    Relation::Eq => to_f64(coeff_val.lo()),
                };
                terms.push(Term::new(var_index, coeff));
            }
            constraints.push(Constraint {
                terms,
                relation: constraint.relation,
                rhs,
            });
        }

        let model = Model {
            sense: self.sense,
            variables,
            objective,
            constraints,
        };
        let solved = lp::solve(&model)?;
        let values: Vec<(String, f64, bool)> = self
            .activities
            .iter()
            .zip(&solved.values)
            .map(|(activity, &value)| (activity.name.clone(), value, activity.integer))
            .collect();

        // Bind the LP certificate together with conversions, robustness, and sources.
        let mut seal = format!("rheo-spec-v1\nlp={}\nrobust={robust}\n", solved.certificate);
        for conv in &conversions {
            seal.push_str(&format!("conv={conv}\n"));
        }
        for source in &sources {
            seal.push_str(&format!("src={source}\n"));
        }
        let certificate = format!("{:016x}", fnv1a64(seal.as_bytes()));

        Ok(SpecSolution {
            sense: self.sense,
            objective_label: self.objective_label.clone(),
            objective_unit: self.objective_unit.clone(),
            objective: solved.objective,
            values,
            integer: solved.integer,
            robust,
            tolerance: solved.tolerance,
            conversions,
            sources,
            certificate,
        })
    }
}

/// Find the finest compatible unit across a constraint's RHS and its terms.
/// Refuses immediately if any two units in the same constraint have different
/// dimensions.
fn finest_unit(constraint: &SpecConstraint) -> Result<Option<Unit>, UnitError> {
    let mut best: Option<Unit> = None;
    let surfaces = constraint.unit.iter().chain(
        constraint
            .terms
            .iter()
            .filter_map(|term| term.unit.as_ref()),
    );
    for surface in surfaces {
        let unit = resolve(surface);
        match &best {
            None => best = Some(unit),
            Some(current) => {
                if current.dimension != unit.dimension {
                    return Err(UnitError::IncompatibleDimensions {
                        left_unit: current.name.clone(),
                        left_dim: current.dimension.clone(),
                        right_unit: unit.name.clone(),
                        right_dim: unit.dimension.clone(),
                    });
                }
                if unit.scale < current.scale {
                    best = Some(unit);
                }
            }
        }
    }
    Ok(best)
}

fn push_unique(list: &mut Vec<String>, item: &str) {
    if !list.iter().any(|existing| existing == item) {
        list.push(item.to_string());
    }
}

fn push_conversions(list: &mut Vec<Conversion>, incoming: Vec<Conversion>) {
    for conv in incoming {
        if !list.contains(&conv) {
            list.push(conv);
        }
    }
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
    use crate::exact::parse;

    fn ex(s: &str) -> ValueSpec {
        ValueSpec::Exact(parse(s).unwrap())
    }

    #[test]
    fn converts_feet_and_inches_exactly_for_integer_cutting() {
        // 12 feet of lumber, each shelf needs 30 inches -> 144 / 30 -> 4 whole shelves.
        let spec = Spec {
            sense: Sense::Maximize,
            objective_label: "shelves".to_string(),
            objective_unit: None,
            activities: vec![ActivitySpec {
                name: "shelf".to_string(),
                min: 0.0,
                max: 1e6,
                integer: true,
                objective: ex("1"),
                objective_unit: None,
                source: None,
            }],
            constraints: vec![SpecConstraint {
                label: "lumber".to_string(),
                terms: vec![SpecTerm {
                    activity: "shelf".to_string(),
                    coefficient: ex("30"),
                    unit: Some("inches".to_string()),
                    source: Some("prompt".to_string()),
                }],
                relation: Relation::Le,
                rhs: ex("12"),
                unit: Some("feet".to_string()),
                source: Some("prompt".to_string()),
            }],
        };
        let sol = spec.solve().expect("solved");
        assert_eq!(sol.objective, 4.0);
        assert_eq!(sol.values, vec![("shelf".to_string(), 4.0, true)]);
        assert!(!sol.robust);
        assert!(
            sol.conversions
                .iter()
                .any(|c| c.to_string() == "12 feet = 144 inches")
        );
    }

    #[test]
    fn incompatible_units_in_constraint_refuse() {
        let spec = Spec {
            sense: Sense::Maximize,
            objective_label: "items".to_string(),
            objective_unit: None,
            activities: vec![ActivitySpec {
                name: "item".to_string(),
                min: 0.0,
                max: 100.0,
                integer: true,
                objective: ex("1"),
                objective_unit: None,
                source: None,
            }],
            constraints: vec![SpecConstraint {
                label: "bad".to_string(),
                terms: vec![SpecTerm {
                    activity: "item".to_string(),
                    coefficient: ex("5"),
                    unit: Some("pounds".to_string()),
                    source: None,
                }],
                relation: Relation::Le,
                rhs: ex("12"),
                unit: Some("feet".to_string()),
                source: None,
            }],
        };
        assert!(matches!(
            spec.solve(),
            Err(SpecError::Unit(UnitError::IncompatibleDimensions { .. }))
        ));
    }

    #[test]
    fn robust_interval_uses_worst_case_bounds() {
        // Budget is [10, 12] hours; each task uses [2, 3] hours.
        // Worst case: 3 * x <= 10 -> x <= 3 whole tasks (guaranteed for all realizations!).
        let spec = Spec {
            sense: Sense::Maximize,
            objective_label: "tasks".to_string(),
            objective_unit: None,
            activities: vec![ActivitySpec {
                name: "task".to_string(),
                min: 0.0,
                max: 100.0,
                integer: true,
                objective: ex("1"),
                objective_unit: None,
                source: None,
            }],
            constraints: vec![SpecConstraint {
                label: "time".to_string(),
                terms: vec![SpecTerm {
                    activity: "task".to_string(),
                    coefficient: ValueSpec::interval(parse("2").unwrap(), parse("3").unwrap())
                        .unwrap(),
                    unit: Some("hours".to_string()),
                    source: None,
                }],
                relation: Relation::Le,
                rhs: ValueSpec::interval(parse("10").unwrap(), parse("12").unwrap()).unwrap(),
                unit: Some("hours".to_string()),
                source: None,
            }],
        };
        let sol = spec.solve().expect("robust");
        assert!(sol.robust);
        assert_eq!(sol.objective, 3.0);
        assert_eq!(sol.values, vec![("task".to_string(), 3.0, true)]);
    }

    #[test]
    fn interval_equality_refuses() {
        let spec = Spec {
            sense: Sense::Minimize,
            objective_label: "cost".to_string(),
            objective_unit: None,
            activities: vec![ActivitySpec {
                name: "x".to_string(),
                min: 0.0,
                max: 10.0,
                integer: false,
                objective: ex("1"),
                objective_unit: None,
                source: None,
            }],
            constraints: vec![SpecConstraint {
                label: "exact".to_string(),
                terms: vec![SpecTerm {
                    activity: "x".to_string(),
                    coefficient: ex("1"),
                    unit: None,
                    source: None,
                }],
                relation: Relation::Eq,
                rhs: ValueSpec::interval(parse("4").unwrap(), parse("6").unwrap()).unwrap(),
                unit: None,
                source: None,
            }],
        };
        assert!(matches!(spec.solve(), Err(SpecError::IntervalEquality(_))));
    }

    #[test]
    fn exact_keeps_the_value_exact() {
        let spec = ValueSpec::exact(parse("7/3").unwrap());
        assert_eq!(format_exact(spec.lo()), "7/3");
        assert!(!spec.is_interval());
    }
}
