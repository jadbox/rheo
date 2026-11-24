//! The constraint notebook: feasibility and preference prompts over the same
//! exact `Spec`.
//!
//! The grammar is deliberately narrow. A feasibility prompt asks whether a set
//! of fixed tasks fits named limits; a preference prompt asks which tasks to
//! choose under those limits and a linear value. Both compile to the same
//! `Spec`; `rheo_math::notebook` explains the result (slack, conflict,
//! relaxation). Unrecognized sentences fall through untouched.
//!
//! No second solver and no hard-coded domains: units, limits, tasks, and values
//! come from the user's words.

use rheo_math::exact::{Exact, parse as parse_exact, to_f64};
use rheo_math::lp::{Relation, Sense};
use rheo_math::notebook::{self, NotebookReport, Status};
use rheo_math::spec::{ActivitySpec, Spec, SpecConstraint, SpecTerm, ValueSpec};
use rheo_math::units::{self, Quantity};

#[derive(Debug, Clone)]
pub struct ResourceUse {
    pub label: String,
    pub unit: String,
    pub capacity: f64,
    pub used: f64,
}

#[derive(Debug, Clone)]
pub struct TaskPlan {
    pub name: String,
    pub amounts: Vec<f64>,
    pub value: Option<f64>,
    pub selected: bool,
}

#[derive(Debug, Clone)]
pub struct Fairness {
    pub minimum: f64,
    pub allocations: Vec<(String, f64)>,
}

#[derive(Debug, Clone)]
pub struct NotebookAnswer {
    pub report: NotebookReport,
    pub resources: Vec<ResourceUse>,
    pub tasks: Vec<TaskPlan>,
    pub fairness: Option<Fairness>,
}

impl NotebookAnswer {
    pub fn render_text(&self) -> String {
        let mut text = String::new();
        if let Some(fairness) = &self.fairness {
            return self.render_fairness(fairness);
        }
        match &self.report.status {
            Status::Feasible => {
                text.push_str("status: feasible\nplan:\n");
                for task in &self.tasks {
                    text.push_str(&format!("  {} = {}\n", task.name, self.amounts_text(task)));
                }
                for resource in &self.resources {
                    let slack = (resource.capacity - resource.used).max(0.0);
                    text.push_str(&format!(
                        "{}: {}/{} (slack: {})\n",
                        resource.label,
                        number(resource.used),
                        number(resource.capacity),
                        amount(slack, &resource.unit)
                    ));
                }
            }
            Status::Infeasible => {
                text.push_str("status: infeasible\n");
                text.push_str(&format!("conflict: {}\n", self.report.conflict.join(" + ")));
                for resource in &self.resources {
                    let short = resource.used - resource.capacity;
                    if short > 1e-9 {
                        text.push_str(&format!(
                            "short by {}: used {}, limit {}\n",
                            amount(short, &resource.unit),
                            number(resource.used),
                            number(resource.capacity)
                        ));
                        if short <= 1.0 + 1e-9 {
                            text.push_str(&format!(
                                "one more {} would be enough\n",
                                singular(&resource.unit)
                            ));
                        } else {
                            text.push_str(&format!(
                                "one more {} is not enough; short by {}\n",
                                singular(&resource.unit),
                                amount(short, &resource.unit)
                            ));
                        }
                    }
                }
            }
            Status::Optimal => {
                text.push_str("status: optimal\n");
                text.push_str(&format!(
                    "objective ({}): {}\n",
                    self.report.objective_label,
                    self.report.objective.map(number).unwrap_or_default()
                ));
                let selected: Vec<&str> = self
                    .tasks
                    .iter()
                    .filter(|task| task.selected)
                    .map(|task| task.name.as_str())
                    .collect();
                text.push_str(&format!(
                    "selected: {}\n",
                    if selected.is_empty() {
                        "none".to_string()
                    } else {
                        selected.join(", ")
                    }
                ));
                for resource in &self.resources {
                    let slack = (resource.capacity - resource.used).max(0.0);
                    text.push_str(&format!(
                        "{}: {}/{} (slack: {})\n",
                        resource.label,
                        number(resource.used),
                        number(resource.capacity),
                        amount(slack, &resource.unit)
                    ));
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

    fn render_fairness(&self, fairness: &Fairness) -> String {
        let mut text = String::new();
        match &self.report.status {
            Status::Optimal | Status::Feasible => {
                text.push_str(
                    "status: optimal
",
                );
                text.push_str(&format!(
                    "minimum: {}\n",
                    amount(fairness.minimum, &self.resources[0].unit)
                ));
                text.push_str("allocations:\n");
                for (name, value) in &fairness.allocations {
                    text.push_str(&format!(
                        "  {name} = {}\n",
                        amount(*value, &self.resources[0].unit)
                    ));
                }
                for resource in &self.resources {
                    let slack = (resource.capacity - resource.used).max(0.0);
                    text.push_str(&format!(
                        "{}: {}/{} (slack: {})\n",
                        resource.label,
                        number(resource.used),
                        number(resource.capacity),
                        amount(slack, &resource.unit)
                    ));
                }
                for relaxation in &self.report.relaxations {
                    if relaxation.label.starts_with("fair:")
                        || relaxation.label.starts_with("floor:")
                    {
                        continue;
                    }
                    text.push_str(&format!(
                        "relax `{}` by one unit: objective {} (delta {})\n",
                        relaxation.label,
                        number(relaxation.objective),
                        number(relaxation.delta)
                    ));
                }
            }
            Status::Infeasible => {
                text.push_str("status: infeasible\n");
                text.push_str(&format!("conflict: {}\n", self.report.conflict.join(" + ")));
                for resource in &self.resources {
                    let short = resource.used - resource.capacity;
                    if short > 1e-9 {
                        text.push_str(&format!(
                            "short by {}: used {}, limit {}\n",
                            amount(short, &resource.unit),
                            number(resource.used),
                            number(resource.capacity)
                        ));
                        if short <= 1.0 + 1e-9 {
                            text.push_str(&format!(
                                "one more {} would be enough\n",
                                singular(&resource.unit)
                            ));
                        } else {
                            text.push_str(&format!(
                                "one more {} is not enough; short by {}\n",
                                singular(&resource.unit),
                                amount(short, &resource.unit)
                            ));
                        }
                    }
                }
            }
            Status::Unbounded => text.push_str("status: unbounded\n"),
            Status::Unknown(reason) => text.push_str(&format!("status: unknown: {reason}\n")),
        }
        text
    }

    fn amounts_text(&self, task: &TaskPlan) -> String {
        task.amounts
            .iter()
            .zip(&self.resources)
            .filter(|(value, _)| value.abs() > 1e-9)
            .map(|(value, resource)| amount(*value, &resource.unit))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Parse a feasibility or preference prompt. `None` means the sentence is not
/// this shape; the caller must fall through, not guess.
pub fn try_answer(prompt: &str) -> Option<NotebookAnswer> {
    let lower = prompt.to_lowercase();
    if is_fairness(&lower)
        && let Some(answer) = fairness_answer(prompt)
    {
        return Some(answer);
    }
    let optimal = is_optimal(&lower);
    let feasibility = [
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
    if !optimal && !feasibility {
        return None;
    }
    let resources = resource_quantities(prompt)?;
    let tasks = task_quantities(prompt, &resources, optimal)?;
    if tasks.is_empty() {
        return None;
    }

    let mut activities = Vec::new();
    let mut constraints = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    for (index, resource) in resources.iter().enumerate() {
        let mut label = resource.unit.name.clone();
        if labels.contains(&label) {
            label = format!("{label}#{}", index + 1);
        }
        labels.push(label.clone());
        let terms: Vec<SpecTerm> = tasks
            .iter()
            .filter(|task| task.amounts[index] != Exact::from_integer(0.into()))
            .map(|task| SpecTerm {
                activity: task.name.clone(),
                coefficient: ValueSpec::Exact(task.amounts[index].clone()),
                unit: None,
                source: Some("prompt".to_string()),
            })
            .collect();
        if terms.is_empty() {
            continue;
        }
        constraints.push(SpecConstraint {
            label,
            terms,
            relation: Relation::Le,
            rhs: ValueSpec::Exact(resource.value.clone()),
            unit: None,
            source: Some("prompt".to_string()),
        });
    }
    for task in &tasks {
        let objective = task
            .value
            .clone()
            .unwrap_or_else(|| Exact::from_integer(0.into()));
        activities.push(ActivitySpec {
            name: task.name.clone(),
            min: 0.0,
            max: 1.0,
            integer: true,
            objective: ValueSpec::Exact(objective),
            objective_unit: None,
            source: Some("prompt".to_string()),
        });
        if !optimal {
            constraints.push(SpecConstraint {
                label: task.name.clone(),
                terms: vec![SpecTerm {
                    activity: task.name.clone(),
                    coefficient: ValueSpec::Exact(Exact::from_integer(1.into())),
                    unit: None,
                    source: Some("prompt".to_string()),
                }],
                relation: Relation::Eq,
                rhs: ValueSpec::Exact(Exact::from_integer(1.into())),
                unit: None,
                source: Some("prompt".to_string()),
            });
        }
    }
    if activities.is_empty() {
        return None;
    }
    let activity_names: Vec<String> = activities
        .iter()
        .map(|activity| activity.name.clone())
        .collect();
    let activity_count = activity_names.len();
    let spec = Spec {
        sense: if optimal {
            Sense::Maximize
        } else {
            Sense::Minimize
        },
        objective_label: if optimal {
            "value".to_string()
        } else {
            "feasibility".to_string()
        },
        objective_unit: None,
        activities,
        constraints,
    };
    let report = notebook::solve(&spec);
    let selected: Vec<bool> = if report.status == Status::Optimal {
        activity_names
            .iter()
            .map(|name| {
                report
                    .plan
                    .iter()
                    .any(|(seen, value)| seen == name && *value > 0.5)
            })
            .collect()
    } else if matches!(report.status, Status::Feasible | Status::Infeasible) {
        // The request asks to do all tasks; the infeasible report still needs
        // their usage to name the shortfall.
        vec![true; activity_count]
    } else {
        vec![false; activity_count]
    };
    let resources = resources
        .iter()
        .enumerate()
        .map(|(index, resource)| ResourceUse {
            label: labels[index].clone(),
            unit: resource.unit.name.clone(),
            capacity: to_f64(&resource.value),
            used: tasks
                .iter()
                .zip(&selected)
                .map(|(task, selected)| {
                    if *selected {
                        to_f64(&task.amounts[index])
                    } else {
                        0.0
                    }
                })
                .sum(),
        })
        .collect::<Vec<_>>();
    let tasks = tasks
        .iter()
        .zip(selected)
        .map(|(task, selected)| TaskPlan {
            name: task.name.clone(),
            amounts: task.amounts.iter().map(to_f64).collect(),
            value: task.value.as_ref().map(to_f64),
            selected,
        })
        .collect();
    Some(NotebookAnswer {
        report,
        resources,
        tasks,
        fairness: None,
    })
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

fn is_fairness(lower: &str) -> bool {
    (lower.contains("fairly") || lower.contains("fair ") || lower.contains("maximize the minimum"))
        && (lower.contains("split ") || lower.contains("allocate "))
}

/// Max-min fairness: maximize the smallest allocation subject to a shared
/// resource and optional floors. The LP is the same `Spec`; only the objective
/// and the constraints are new.
fn fairness_answer(prompt: &str) -> Option<NotebookAnswer> {
    let lower = prompt.to_lowercase();
    let verb = lower.find("split ").or_else(|| lower.find("allocate "))?;
    let tail = &prompt[verb..];
    let tail_lower = tail.to_lowercase();
    let separator = tail_lower
        .find(" between ")
        .or_else(|| tail_lower.find(" among "))?;
    let cue_len = if tail_lower[separator..].starts_with(" between ") {
        " between ".len()
    } else {
        " among ".len()
    };
    let head = &tail[..separator];
    let resource = first_quantity(
        head.trim_start_matches("split ")
            .trim_start_matches("allocate "),
    )?;
    let after = &tail[separator + cue_len..];
    let names_end = [" with ", " at least "]
        .iter()
        .filter_map(|cue| after.to_lowercase().find(cue))
        .min()
        .unwrap_or(after.len());
    let names: Vec<String> = after[..names_end]
        .split([',', ';'])
        .flat_map(|part| part.split(" and "))
        .map(|name| {
            name.trim()
                .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != ' ')
                .trim_end_matches(" fairly")
                .trim()
                .to_string()
        })
        .filter(|name| !name.is_empty() && name != "fairly")
        .collect();
    if names.len() < 2 {
        return None;
    }
    let floor = lower.find("at least ").and_then(|at| {
        first_quantity(&prompt[at + "at least ".len()..]).and_then(|quantity| {
            units::convert(&quantity.value, &quantity.unit, &resource.unit)
                .ok()
                .map(|(value, _)| value)
        })
    });
    let capacity = to_f64(&resource.value);
    let mut activities = names
        .iter()
        .map(|name| ActivitySpec {
            name: name.clone(),
            min: 0.0,
            max: capacity,
            integer: false,
            objective: ValueSpec::Exact(Exact::from_integer(0.into())),
            objective_unit: None,
            source: Some("prompt".to_string()),
        })
        .collect::<Vec<_>>();
    activities.push(ActivitySpec {
        name: "minimum".to_string(),
        min: 0.0,
        max: capacity,
        integer: false,
        objective: ValueSpec::Exact(Exact::from_integer(1.into())),
        objective_unit: None,
        source: Some("prompt".to_string()),
    });
    let mut constraints = Vec::new();
    let unit = resource.unit.name.clone();
    constraints.push(SpecConstraint {
        label: unit.clone(),
        terms: names
            .iter()
            .map(|name| SpecTerm {
                activity: name.clone(),
                coefficient: ValueSpec::Exact(Exact::from_integer(1.into())),
                unit: None,
                source: Some("prompt".to_string()),
            })
            .collect(),
        relation: Relation::Le,
        rhs: ValueSpec::Exact(resource.value.clone()),
        unit: None,
        source: Some("prompt".to_string()),
    });
    for name in &names {
        constraints.push(SpecConstraint {
            label: format!("fair:{name}"),
            terms: vec![
                SpecTerm {
                    activity: "minimum".to_string(),
                    coefficient: ValueSpec::Exact(Exact::from_integer(1.into())),
                    unit: None,
                    source: Some("prompt".to_string()),
                },
                SpecTerm {
                    activity: name.clone(),
                    coefficient: ValueSpec::Exact(Exact::from_integer((-1).into())),
                    unit: None,
                    source: Some("prompt".to_string()),
                },
            ],
            relation: Relation::Le,
            rhs: ValueSpec::Exact(Exact::from_integer(0.into())),
            unit: None,
            source: Some("prompt".to_string()),
        });
    }
    if let Some(floor) = &floor {
        for name in &names {
            constraints.push(SpecConstraint {
                label: format!("floor:{name}"),
                terms: vec![SpecTerm {
                    activity: name.clone(),
                    coefficient: ValueSpec::Exact(Exact::from_integer(1.into())),
                    unit: None,
                    source: Some("prompt".to_string()),
                }],
                relation: Relation::Ge,
                rhs: ValueSpec::Exact(floor.clone()),
                unit: None,
                source: Some("prompt".to_string()),
            });
        }
    }
    let spec = Spec {
        sense: Sense::Maximize,
        objective_label: "minimum".to_string(),
        objective_unit: None,
        activities,
        constraints,
    };
    let report = notebook::solve(&spec);
    let allocations: Vec<(String, f64)> = names
        .iter()
        .map(|name| {
            let value = report
                .plan
                .iter()
                .find(|(seen, _)| seen == name)
                .map(|(_, value)| *value)
                .unwrap_or(0.0);
            (name.clone(), value)
        })
        .collect();
    let used = if report.status == Status::Infeasible {
        floor
            .as_ref()
            .map(|floor| to_f64(floor) * names.len() as f64)
            .unwrap_or(capacity)
    } else {
        allocations.iter().map(|(_, value)| *value).sum()
    };
    let minimum = report
        .plan
        .iter()
        .find(|(name, _)| name == "minimum")
        .map(|(_, value)| *value)
        .unwrap_or(0.0);
    Some(NotebookAnswer {
        report,
        resources: vec![ResourceUse {
            label: unit.clone(),
            unit,
            capacity,
            used,
        }],
        tasks: Vec::new(),
        fairness: Some(Fairness {
            minimum,
            allocations,
        }),
    })
}

fn is_optimal(lower: &str) -> bool {
    (lower.contains("which")
        && (lower.contains("should i")
            || lower.contains("should we")
            || lower.contains("choose")
            || lower.contains("best")))
        || lower.contains("maximize value")
        || lower.contains("maximise value")
        || lower.contains("best value")
}

#[derive(Debug)]
struct TaskSpec {
    name: String,
    amounts: Vec<Exact>,
    value: Option<Exact>,
}

fn resource_quantities(prompt: &str) -> Option<Vec<Quantity>> {
    let lower = prompt.to_lowercase();
    for cue in [
        " within ",
        " with ",
        " have ",
        " at most ",
        " budget ",
        " in ",
    ] {
        if let Some(position) = lower.find(cue) {
            let tail = &prompt[position + cue.len()..];
            let head = tail.split([':', ';', '.']).next().unwrap_or(tail);
            let mut out = Vec::new();
            for part in head.split(" and ").flat_map(|part| part.split(',')) {
                let part = part
                    .trim()
                    .trim_matches(|ch: char| matches!(ch, '?' | '!' | ':' | ';' | '(' | ')'));
                if let Ok(quantity) = units::parse_quantity(part) {
                    out.push(quantity);
                }
            }
            if !out.is_empty() {
                return Some(out);
            }
        }
    }
    None
}

fn task_quantities(prompt: &str, resources: &[Quantity], optimal: bool) -> Option<Vec<TaskSpec>> {
    let mut tasks: Vec<TaskSpec> = Vec::new();
    let mut rest = prompt;
    while let Some(open) = rest.find('(') {
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else {
            break;
        };
        let inside = &after[..close];
        let mut amounts = vec![Exact::from_integer(0.into()); resources.len()];
        let mut value = None;
        for part in inside.split(',') {
            let part = part.trim();
            if let Some(rest) = part.to_ascii_lowercase().strip_prefix("value ") {
                value = parse_exact(rest.trim()).ok();
                continue;
            }
            let Ok(quantity) = units::parse_quantity(part) else {
                continue;
            };
            let Some(index) = resources
                .iter()
                .position(|resource| resource.unit.dimension == quantity.unit.dimension)
            else {
                continue;
            };
            let Ok((converted, _)) =
                units::convert(&quantity.value, &quantity.unit, &resources[index].unit)
            else {
                continue;
            };
            amounts[index] = converted;
        }
        let name = last_word(&rest[..open]);
        if !name.is_empty() {
            tasks.push(TaskSpec {
                name,
                amounts,
                value,
            });
        }
        rest = &after[close + 1..];
    }
    if optimal && tasks.iter().any(|task| task.value.is_none()) {
        return None;
    }
    Some(tasks)
}

fn last_word(text: &str) -> String {
    const STOP: &[&str] = &[
        "the", "a", "an", "and", "to", "of", "for", "my", "our", "with", "within",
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

fn amount(value: f64, unit: &str) -> String {
    let unit = if (value - 1.0).abs() < 1e-9 {
        singular(unit)
    } else {
        unit.to_string()
    };
    format!("{} {unit}", number(value))
}

fn singular(unit: &str) -> String {
    unit.strip_suffix('s').unwrap_or(unit).to_string()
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
        assert!(
            answer.render_text().contains("slack: 7 hours"),
            "{}",
            answer.render_text()
        );
    }

    #[test]
    fn an_infeasible_plan_names_the_shortfall_and_one_more_unit() {
        let answer =
            try_answer("Can I do the report (12 hours) and the bike (9 hours) within 20 hours?")
                .expect("notebook");
        assert_eq!(answer.report.status, Status::Infeasible);
        let text = answer.render_text();
        assert!(text.contains("short by 1 hour"), "{text}");
        assert!(text.contains("one more hour would be enough"), "{text}");
    }

    #[test]
    fn multiple_resources_are_checked_together() {
        let answer = try_answer(
            "Can I finish the report (6 hours, 0 dollars), fix the bike (3 hours, 10 dollars), and host dinner (4 hours, 40 dollars) within 20 hours and 100 dollars?",
        )
        .expect("notebook");
        assert_eq!(answer.report.status, Status::Feasible);
        let text = answer.render_text();
        assert!(text.contains("hours: 13/20"), "{text}");
        assert!(text.contains("USD: 50/100"), "{text}");
    }

    #[test]
    fn a_preference_picks_the_best_tasks() {
        let answer = try_answer(
            "Which of these should I do with 10 hours and 20 dollars: report (6 hours, 0 dollars, value 3), bike (3 hours, 10 dollars, value 2), call (2 hours, 0 dollars, value 4), dinner (4 hours, 40 dollars, value 5)?",
        )
        .expect("notebook");
        assert_eq!(answer.report.status, Status::Optimal);
        let text = answer.render_text();
        assert!(text.contains("objective (value): 7"), "{text}");
        assert!(text.contains("report, call"), "{text}");
    }

    #[test]
    fn a_fair_split_maximizes_the_minimum() {
        let answer =
            try_answer("Split 10 hours fairly between Alice, Bob, and Carol.").expect("notebook");
        assert_eq!(answer.report.status, Status::Optimal);
        let fairness = answer.fairness.as_ref().expect("fairness");
        assert!((fairness.minimum - 10.0 / 3.0).abs() < 1e-6);
        assert!(answer.render_text().contains("minimum: 3.333 hours"));
    }

    #[test]
    fn conflicting_fairness_floors_are_infeasible() {
        let answer = try_answer(
            "Split 10 hours fairly between Alice, Bob, and Carol with at least 4 hours each.",
        )
        .expect("notebook");
        assert_eq!(answer.report.status, Status::Infeasible);
        let text = answer.render_text();
        assert!(text.contains("short by 2 hours"), "{text}");
        assert!(text.contains("one more hour is not enough"), "{text}");
    }

    #[test]
    fn fractional_task_hours_are_kept() {
        let answer = try_answer("Can I do alpha (1.5 hours) and beta (2.25 hours) within 4 hours?")
            .expect("notebook");
        assert_eq!(answer.report.status, Status::Feasible);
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
