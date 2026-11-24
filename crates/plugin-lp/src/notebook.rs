//! The constraint notebook: a feasibility/trade-off surface for personal
//! planning prompts.
//!
//! The grammar is deliberately narrow: a feasibility cue, two or more
//! parenthesized task quantities, and one named limit. It compiles to the same
//! `Spec` the optimizer uses; `rheo_math::notebook` explains the result
//! (slack, conflict, tested one-unit relaxation). An unrecognized sentence
//! falls through untouched.

use rheo_math::exact::to_f64;
use rheo_math::lp::{Relation, Sense};
use rheo_math::notebook::{self, NotebookReport, Status};
use rheo_math::spec::{ActivitySpec, Spec, SpecConstraint, SpecTerm, ValueSpec};
use rheo_math::units::{self, Quantity};

#[derive(Debug, Clone)]
pub struct NotebookAnswer {
    pub report: NotebookReport,
    pub unit: String,
    pub capacity: f64,
    pub total: f64,
    pub shortfall: Option<f64>,
}

impl NotebookAnswer {
    pub fn render_text(&self) -> String {
        let unit = &self.unit;
        let amount = |value: f64| {
            let unit = if (value - 1.0).abs() < 1e-9 && unit.ends_with('s') {
                &unit[..unit.len() - 1]
            } else {
                unit.as_str()
            };
            format!("{} {unit}", number(value))
        };
        let mut text = String::new();
        match &self.report.status {
            Status::Feasible => {
                text.push_str("status: feasible\nplan:\n");
                for (name, value) in &self.report.plan {
                    text.push_str(&format!("  {name} = {}\n", amount(*value)));
                }
                let slack = self.capacity - self.total;
                text.push_str(&format!(
                    "capacity: {}; used: {}; slack: {}\n",
                    amount(self.capacity),
                    amount(self.total),
                    amount(slack)
                ));
                if let Some(tight) = self.report.tight.iter().find(|tight| tight.label == *unit) {
                    text.push_str(&format!(
                        "tight: {} (slack {})\n",
                        tight.label,
                        number(tight.slack)
                    ));
                }
            }
            Status::Infeasible => {
                text.push_str("status: infeasible\n");
                text.push_str(&format!("conflict: {}\n", self.report.conflict.join(" + ")));
                if let Some(shortfall) = self.shortfall {
                    text.push_str(&format!(
                        "short by {}: these tasks need {}, the limit is {}\n",
                        amount(shortfall),
                        amount(self.total),
                        amount(self.capacity)
                    ));
                }
            }
            Status::Optimal => {
                text.push_str("status: optimal\n");
                text.push_str(&format!(
                    "objective ({}): {}\n",
                    self.report.objective_label,
                    self.report.objective.map(number).unwrap_or_default()
                ));
                for (name, value) in &self.report.plan {
                    text.push_str(&format!("  {name} = {}\n", number(*value)));
                }
                for relaxation in &self.report.relaxations {
                    text.push_str(&format!(
                        "relax `{}` by one unit: objective {} (delta {})\n",
                        relaxation.label,
                        number(relaxation.objective),
                        number(relaxation.delta)
                    ));
                }
            }
            Status::Unbounded => text.push_str("status: unbounded\n"),
            Status::Unknown(reason) => text.push_str(&format!("status: unknown: {reason}\n")),
        }
        text
    }
}

/// Parse a feasibility prompt. `None` means the sentence is not this shape;
/// the caller must fall through, not guess.
pub fn try_answer(prompt: &str) -> Option<NotebookAnswer> {
    let lower = prompt.to_lowercase();
    let cue = [
        "can i ",
        "can we ",
        "is it possible",
        "do i have enough",
        "do we have enough",
        "will it fit",
        "fit all",
    ]
    .iter()
    .any(|cue| lower.contains(cue));
    if !cue {
        return None;
    }
    let resource = resource_quantity(prompt)?;
    let tasks = task_quantities(prompt)?;
    if tasks.is_empty() {
        return None;
    }

    let unit = resource.unit.name.clone();
    let capacity = to_f64(&resource.value);
    let mut activities = Vec::new();
    let mut constraints = Vec::new();
    let mut total = 0.0;
    for (index, (name, quantity)) in tasks.iter().enumerate() {
        let (converted, _) =
            units::convert(&quantity.value, &quantity.unit, &resource.unit).ok()?;
        let value = to_f64(&converted);
        if value < 0.0 {
            return None;
        }
        let name = if activities
            .iter()
            .any(|activity: &ActivitySpec| activity.name == *name)
        {
            format!("{name}#{}", index + 1)
        } else {
            name.clone()
        };
        total += value;
        activities.push(ActivitySpec {
            name: name.clone(),
            min: 0.0,
            max: 1e9,
            integer: false,
            objective: ValueSpec::Exact(rheo_math::exact::Exact::from_integer(0.into())),
            objective_unit: None,
            source: Some("prompt".to_string()),
        });
        constraints.push(SpecConstraint {
            label: name.clone(),
            terms: vec![SpecTerm {
                activity: name,
                coefficient: ValueSpec::Exact(rheo_math::exact::Exact::from_integer(1.into())),
                unit: None,
                source: Some("prompt".to_string()),
            }],
            relation: Relation::Eq,
            rhs: ValueSpec::Exact(converted.clone()),
            unit: None,
            source: Some("prompt".to_string()),
        });
    }
    // The activity values are normalized to the resource unit, so the limit and
    // task equations are unit-free and a slack is exact in that unit.
    constraints.push(SpecConstraint {
        label: unit.clone(),
        terms: activities
            .iter()
            .map(|activity| SpecTerm {
                activity: activity.name.clone(),
                coefficient: ValueSpec::Exact(rheo_math::exact::Exact::from_integer(1.into())),
                unit: None,
                source: Some("prompt".to_string()),
            })
            .collect(),
        relation: Relation::Le,
        rhs: ValueSpec::Exact(resource.value.clone()),
        unit: None,
        source: Some("prompt".to_string()),
    });
    let spec = Spec {
        sense: Sense::Minimize,
        objective_label: "feasibility".to_string(),
        objective_unit: None,
        activities,
        constraints,
    };
    let report = notebook::solve(&spec);
    let shortfall = (report.status == Status::Infeasible).then(|| (total - capacity).max(0.0));
    Some(NotebookAnswer {
        report,
        unit,
        capacity,
        total,
        shortfall,
    })
}

fn resource_quantity(prompt: &str) -> Option<Quantity> {
    let lower = prompt.to_lowercase();
    for cue in [
        " within ",
        " in ",
        " have ",
        " with ",
        " at most ",
        " budget ",
    ] {
        if let Some(position) = lower.find(cue) {
            let tail = &prompt[position + cue.len()..];
            if let Some(quantity) = first_quantity(tail) {
                return Some(quantity);
            }
        }
    }
    None
}

fn task_quantities(prompt: &str) -> Option<Vec<(String, Quantity)>> {
    let mut tasks = Vec::new();
    let mut rest = prompt;
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else {
            break;
        };
        let inside = after[..close].trim();
        if let Ok(quantity) = units::parse_quantity(inside) {
            let name = last_word(&rest[..open]);
            if !name.is_empty() {
                tasks.push((name, quantity));
            }
        }
        rest = &after[close + 1..];
    }
    if tasks.is_empty() {
        // Clause form: `report needs 6 hours, bike takes 3 hours`.
        for clause in prompt.split([',', ';']) {
            let lower_clause = clause.to_lowercase();
            if [
                " within ",
                " in ",
                " have ",
                " with ",
                " at most ",
                " budget ",
            ]
            .iter()
            .any(|cue| lower_clause.contains(cue))
            {
                continue;
            }
            let Some(quantity) = first_quantity(clause) else {
                continue;
            };
            let name = last_word(clause);
            if !name.is_empty() && !tasks.iter().any(|(seen, _)| seen == &name) {
                tasks.push((name, quantity));
            }
        }
    }
    Some(tasks)
}

fn first_quantity(text: &str) -> Option<Quantity> {
    let tokens: Vec<&str> = text
        .split_whitespace()
        .map(|token| {
            token.trim_matches(|ch: char| {
                matches!(ch, ',' | ';' | ':' | '?' | '!' | '(' | ')' | '[' | ']')
            })
        })
        .filter(|token| !token.is_empty())
        .collect();
    for index in 0..tokens.len() {
        if let Some(next) = tokens.get(index + 1)
            && let Ok(quantity) = units::parse_quantity(&format!("{} {}", tokens[index], next))
        {
            return Some(quantity);
        }
        if let Ok(quantity) = units::parse_quantity(tokens[index]) {
            return Some(quantity);
        }
    }
    None
}

fn last_word(text: &str) -> String {
    const STOP: &[&str] = &[
        "the", "a", "an", "and", "to", "of", "for", "my", "our", "finish", "fix", "host", "do",
        "buy", "make", "write", "call", "need", "needs", "take", "takes", "require", "requires",
    ];
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .rfind(|word| !STOP.contains(&word.as_str()))
        .unwrap_or_default()
}

fn number(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{}", value.round() as i64)
    } else {
        format!("{value:.3}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feasible_weekend_is_explained() {
        let answer = try_answer(
            "Can I finish the report (6 hours), fix the bike (3 hours), and host dinner (4 hours) within 20 hours?",
        )
        .expect("notebook");
        assert_eq!(answer.report.status, Status::Feasible);
        assert_eq!(answer.unit, "hours");
        assert!(answer.total == 13.0);
        assert!(answer.render_text().contains("slack: 7 hours"));
    }

    #[test]
    fn an_infeasible_plan_names_the_shortfall() {
        let answer =
            try_answer("Can I do the report (12 hours) and the bike (9 hours) within 20 hours?")
                .expect("notebook");
        assert_eq!(answer.report.status, Status::Infeasible);
        assert!(
            answer.render_text().contains("short by 1 hour"),
            "{}",
            answer.render_text()
        );
        assert!(!answer.report.conflict.is_empty());
    }

    #[test]
    fn fractional_task_hours_are_kept() {
        let answer = try_answer("Can I do alpha (1.5 hours) and beta (2.25 hours) within 4 hours?")
            .expect("notebook");
        assert_eq!(answer.report.status, Status::Feasible);
        assert!((answer.total - 3.75).abs() < 1e-9);
        assert!(
            answer.render_text().contains("slack: 0.25 hours"),
            "{}",
            answer.render_text()
        );
    }

    #[test]
    fn a_non_feasibility_prompt_falls_through() {
        assert!(try_answer("Who was possessed?").is_none());
        assert!(try_answer("maximize 3x + 2y subject to x + y <= 10").is_none());
    }
}
