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
use std::collections::BTreeMap;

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
pub struct Effort {
    pub allocations: Vec<(String, f64)>,
    pub unit: String,
}

#[derive(Debug, Clone)]
pub struct WhatIf {
    pub measure: String,
    pub unit: String,
    pub baseline: f64,
    pub after: f64,
    pub delta: f64,
}

#[derive(Debug, Clone)]
pub struct NotebookAnswer {
    pub report: NotebookReport,
    pub resources: Vec<ResourceUse>,
    pub tasks: Vec<TaskPlan>,
    pub fairness: Option<Fairness>,
    pub effort: Option<Effort>,
    pub whatif: Option<WhatIf>,
}

impl NotebookAnswer {
    pub fn render_text(&self) -> String {
        let mut text = String::new();
        if let Some(whatif) = &self.whatif {
            return self.render_whatif(whatif);
        }
        if let Some(fairness) = &self.fairness {
            return self.render_fairness(fairness);
        }
        if let Some(effort) = &self.effort {
            return self.render_effort(effort);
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

    fn render_whatif(&self, whatif: &WhatIf) -> String {
        let unit = if whatif.unit.is_empty() {
            String::new()
        } else {
            format!(" {}", whatif.unit)
        };
        let amount = |value: f64| {
            if whatif.unit.is_empty() {
                number(value)
            } else {
                format!("{}{unit}", number(value))
            }
        };
        format!(
            "status: what-if\nbaseline {}: {}\nwith one more {}: {} (delta {})\n",
            whatif.measure,
            amount(whatif.baseline),
            singular(&whatif.unit),
            amount(whatif.after),
            number(whatif.delta)
        )
    }

    fn render_effort(&self, effort: &Effort) -> String {
        let mut text = String::new();
        match &self.report.status {
            Status::Optimal | Status::Feasible => {
                text.push_str("status: optimal\n");
                text.push_str(&format!(
                    "objective ({}): {}\n",
                    self.report.objective_label,
                    self.report.objective.map(number).unwrap_or_default()
                ));
                text.push_str("allocations:\n");
                for (name, value) in &effort.allocations {
                    text.push_str(&format!("  {name} = {}\n", amount(*value, &effort.unit)));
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
                    }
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
/// Returns the value when `resource_quantities(prompt).is_some() && task_quantities(prompt, &resources, optimal).is_some() && !(!optimal && !feasibility) && !(tasks.is_empty()) && !(!optimal)`, or `None` otherwise.
pub fn try_answer(prompt: &str) -> Option<NotebookAnswer> {
    let lower = prompt.to_lowercase();
    if lower.contains("what if")
        && let Some(answer) = whatif_answer(prompt)
    {
        return Some(answer);
    }
    if is_continuous(&lower)
        && let Some(answer) = continuous_answer(prompt)
    {
        return Some(answer);
    }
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
        effort: None,
        whatif: None,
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

/// A dedicated what-if request: "What if I have one more hour? <notebook>".
/// The base notebook is parsed twice, once as written and once with the first
/// quantity incremented by one; the difference is the tested value of the unit.
fn whatif_answer(prompt: &str) -> Option<NotebookAnswer> {
    let lower = prompt.to_lowercase();
    if !(lower.contains("one more")
        || lower.contains("another")
        || lower.contains("an extra")
        || lower.contains("+1"))
    {
        return None;
    }
    let base = prompt
        .split_once('?')
        .map(|(_, rest)| rest)
        .unwrap_or(prompt);
    let base = base.trim();
    let baseline = try_answer(base)?;
    let incremented = increment_first_quantity(base)?;
    let after = try_answer(&incremented)?;
    let (measure, unit, before_value, after_value) = match (&baseline.effort, &after.effort) {
        (Some(_before), Some(_after_effort)) => (
            "objective",
            String::new(),
            baseline.report.objective?,
            after.report.objective?,
        ),
        _ => {
            let before = baseline.fairness.as_ref()?;
            let after = after.fairness.as_ref()?;
            (
                "minimum",
                baseline.resources.first()?.unit.clone(),
                before.minimum,
                after.minimum,
            )
        }
    };
    Some(NotebookAnswer {
        report: after.report,
        resources: after.resources,
        tasks: after.tasks,
        fairness: after.fairness,
        effort: after.effort,
        whatif: Some(WhatIf {
            measure: measure.to_string(),
            unit,
            baseline: before_value,
            after: after_value,
            delta: after_value - before_value,
        }),
    })
}

fn increment_first_quantity(prompt: &str) -> Option<String> {
    let quantity = first_quantity(prompt)?;
    let old = number(to_f64(&quantity.value));
    let new = number(to_f64(&quantity.value) + 1.0);
    let at = prompt.find(&old)?;
    Some(format!(
        "{}{}{}",
        &prompt[..at],
        new,
        &prompt[at + old.len()..]
    ))
}

fn is_continuous(lower: &str) -> bool {
    (lower.contains("allocate ") || lower.contains("split "))
        && lower.contains(" between ")
        && (lower.contains("maximize ") || lower.contains("maximise "))
        && lower.contains(" per hour")
}

/// Continuous effort: allocate a time budget across tasks, each with a linear
/// value per hour and optional resource cost per hour, with optional floors.
fn continuous_answer(prompt: &str) -> Option<NotebookAnswer> {
    let lower = prompt.to_lowercase();
    let verb = lower.find("allocate ").or_else(|| lower.find("split "))?;
    let tail = &prompt[verb..];
    let tail_lower = tail.to_lowercase();
    let separator = tail_lower.find(" between ")? + " between ".len();
    let head = &tail[..separator - " between ".len()];
    let head = head
        .split_once(' ')
        .map(|(word, rest)| {
            if word.eq_ignore_ascii_case("allocate") || word.eq_ignore_ascii_case("split") {
                rest
            } else {
                head
            }
        })
        .unwrap_or(head);
    let quantities = quantities_in(head);
    let time = quantities.first()?;
    let time_cap = to_f64(&time.value);
    let extras = &quantities[1..];
    let after = &tail[separator..];
    let names_end = [
        " to maximize ",
        " to maximise ",
        " maximize ",
        " maximise ",
        ";",
        ":",
    ]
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
                .to_string()
        })
        .filter(|name| !name.is_empty())
        .collect();
    if names.len() < 2 {
        return None;
    }
    let objective_at = lower
        .find("maximize ")
        .or_else(|| lower.find("maximise "))?;
    let label_tail = &prompt[objective_at + "maximize ".len()..];
    let label_tail = label_tail.strip_prefix("maximise ").unwrap_or(label_tail);
    let label_end = label_tail.find([';', ',', '.']).unwrap_or(label_tail.len());
    let objective_label = label_tail[..label_end]
        .trim()
        .trim_start_matches("the ")
        .to_string();
    if objective_label.is_empty() {
        return None;
    }
    let floor = lower.find("at least ").and_then(|at| {
        first_quantity(&prompt[at + "at least ".len()..]).and_then(|quantity| {
            units::convert(&quantity.value, &quantity.unit, &time.unit)
                .ok()
                .map(|(value, _)| value)
        })
    });
    let clauses: Vec<&str> = prompt.split([';', ',']).collect();
    let mut values = BTreeMap::new();
    let mut costs: Vec<BTreeMap<String, Exact>> = vec![BTreeMap::new(); extras.len()];
    for name in &names {
        let clause = clauses.iter().find(|clause| {
            let lower = clause.to_lowercase();
            contains_word_simple(&lower, name)
                && (lower.contains("gives") || lower.contains("earns") || lower.contains("worth"))
        })?;
        let rate = number_after(clause, &["gives ", "earns ", "is worth ", "worth "])?;
        values.insert(name.clone(), rate);
        for (index, extra) in extras.iter().enumerate() {
            let Some(cost_text) = section_after(clause, &["costs ", "uses ", "spends "]) else {
                continue;
            };
            let Some(cost) = first_quantity(cost_text) else {
                continue;
            };
            if cost.unit.dimension != extra.unit.dimension {
                continue;
            }
            let (converted, _) = units::convert(&cost.value, &cost.unit, &extra.unit).ok()?;
            costs[index].insert(name.clone(), converted);
        }
    }
    let mut activities = names
        .iter()
        .map(|name| ActivitySpec {
            name: name.clone(),
            min: 0.0,
            max: time_cap,
            integer: false,
            objective: ValueSpec::Exact(
                values
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| Exact::from_integer(0.into())),
            ),
            objective_unit: None,
            source: Some("prompt".to_string()),
        })
        .collect::<Vec<_>>();
    let mut constraints = Vec::new();
    let time_label = time.unit.name.clone();
    constraints.push(SpecConstraint {
        label: time_label.clone(),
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
        rhs: ValueSpec::Exact(time.value.clone()),
        unit: None,
        source: Some("prompt".to_string()),
    });
    for (index, extra) in extras.iter().enumerate() {
        let terms = names
            .iter()
            .filter_map(|name| {
                costs[index].get(name).map(|cost| SpecTerm {
                    activity: name.clone(),
                    coefficient: ValueSpec::Exact(cost.clone()),
                    unit: None,
                    source: Some("prompt".to_string()),
                })
            })
            .collect::<Vec<_>>();
        if terms.is_empty() {
            continue;
        }
        constraints.push(SpecConstraint {
            label: extra.unit.name.clone(),
            terms,
            relation: Relation::Le,
            rhs: ValueSpec::Exact(extra.value.clone()),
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
    // Drop the placeholder activities' unused warning path: each name has a
    // value rate by construction.
    activities.shrink_to_fit();
    let spec = Spec {
        sense: Sense::Maximize,
        objective_label: objective_label.clone(),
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
            .unwrap_or(time_cap)
    } else {
        allocations.iter().map(|(_, value)| *value).sum()
    };
    let mut resources = vec![ResourceUse {
        label: time_label,
        unit: time.unit.name.clone(),
        capacity: time_cap,
        used,
    }];
    for (index, extra) in extras.iter().enumerate() {
        let used = if report.status == Status::Infeasible {
            floor
                .as_ref()
                .map(|floor| to_f64(floor) * costs[index].values().map(to_f64).sum::<f64>())
                .unwrap_or(0.0)
        } else {
            allocations
                .iter()
                .filter_map(|(name, value)| costs[index].get(name).map(|cost| to_f64(cost) * value))
                .sum()
        };
        resources.push(ResourceUse {
            label: extra.unit.name.clone(),
            unit: extra.unit.name.clone(),
            capacity: to_f64(&extra.value),
            used,
        });
    }
    Some(NotebookAnswer {
        report,
        resources,
        tasks: Vec::new(),
        fairness: None,
        effort: Some(Effort {
            allocations,
            unit: time.unit.name.clone(),
        }),
        whatif: None,
    })
}

fn quantities_in(text: &str) -> Vec<Quantity> {
    text.split(" and ")
        .flat_map(|part| part.split(','))
        .filter_map(|part| units::parse_quantity(part.trim()).ok())
        .collect()
}

fn contains_word_simple(text: &str, name: &str) -> bool {
    text.split(|ch: char| !ch.is_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case(name))
}

fn number_after(text: &str, cues: &[&str]) -> Option<Exact> {
    for cue in cues {
        if let Some(position) = text.to_ascii_lowercase().find(cue) {
            for token in text[position + cue.len()..].split_whitespace() {
                let token =
                    token.trim_matches(|ch: char| matches!(ch, ',' | ';' | ':' | '.' | '?' | '!'));
                if let Ok(value) = parse_exact(token) {
                    return Some(value);
                }
            }
        }
    }
    None
}

fn section_after<'a>(text: &'a str, cues: &[&str]) -> Option<&'a str> {
    for cue in cues {
        if let Some(position) = text.to_ascii_lowercase().find(cue) {
            return Some(&text[position + cue.len()..]);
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
/// Per-person floors from the tail after the names. `with at least 4 hours
/// each` applies to everyone; `with Alice at least 5 hours and Bob at least 2`
/// applies per person. No floor means zero.
fn parse_floors(text: &str, names: &[String], unit: &units::Unit) -> Vec<Exact> {
    let mut floors = vec![Exact::from_integer(0.into()); names.len()];
    for clause in text.split(" and ").flat_map(|part| part.split(',')) {
        let lower = clause.to_ascii_lowercase();
        let Some(at) = lower.find("at least ") else {
            continue;
        };
        let Some(quantity) = first_quantity(&clause[at + "at least ".len()..]) else {
            continue;
        };
        let Ok((value, _)) = units::convert(&quantity.value, &quantity.unit, unit) else {
            continue;
        };
        if let Some(index) = names
            .iter()
            .position(|name| contains_word_simple(&lower, name))
        {
            floors[index] = value;
        } else if lower.contains("each") || lower.contains("everyone") || lower.contains("all") {
            for floor in &mut floors {
                *floor = value.clone();
            }
        }
    }
    floors
}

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
    let floors = parse_floors(&after[names_end..], &names, &resource.unit);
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
    for (name, floor) in names.iter().zip(&floors) {
        if *floor == Exact::from_integer(0.into()) {
            continue;
        }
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
        let floors = floors.iter().map(to_f64).sum::<f64>();
        if floors > 0.0 { floors } else { capacity }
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
        effort: None,
        whatif: None,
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
    fn continuous_effort_allocates_by_value() {
        let answer = try_answer(
            "Allocate 10 hours between report and bike to maximize value; report gives 3 value per hour, bike gives 2 value per hour, at least 2 hours each.",
        )
        .expect("notebook");
        assert_eq!(answer.report.status, Status::Optimal);
        let effort = answer.effort.as_ref().expect("effort");
        assert!(
            (effort
                .allocations
                .iter()
                .find(|(name, _)| name == "report")
                .unwrap()
                .1
                - 8.0)
                .abs()
                < 1e-6
        );
        assert!(
            (effort
                .allocations
                .iter()
                .find(|(name, _)| name == "bike")
                .unwrap()
                .1
                - 2.0)
                .abs()
                < 1e-6
        );
        assert!(
            answer.render_text().contains("objective (value): 28"),
            "{}",
            answer.render_text()
        );
    }

    #[test]
    fn continuous_effort_respects_a_second_resource() {
        let answer = try_answer(
            "Allocate 10 hours and 50 dollars between report and bike to maximize value; report gives 3 value per hour and costs 5 dollars per hour, bike gives 2 value per hour and costs 10 dollars per hour, at least 2 hours each.",
        )
        .expect("notebook");
        assert_eq!(answer.report.status, Status::Optimal);
        let text = answer.render_text();
        assert!(text.contains("objective (value): 22"), "{text}");
        assert!(text.contains("USD: 50/50"), "{text}");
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
    fn per_person_fairness_floors_are_respected() {
        let answer = try_answer(
            "Split 10 hours fairly between Alice, Bob, and Carol with Alice at least 5 hours and Bob at least 2 hours.",
        )
        .expect("notebook");
        assert_eq!(answer.report.status, Status::Optimal);
        let fairness = answer.fairness.as_ref().expect("fairness");
        assert!((fairness.minimum - 2.5).abs() < 1e-6);
        assert!(
            (fairness
                .allocations
                .iter()
                .find(|(name, _)| name == "Alice")
                .unwrap()
                .1
                - 5.0)
                .abs()
                < 1e-6
        );
    }

    #[test]
    fn conflicting_per_person_floors_are_infeasible() {
        let answer = try_answer(
            "Split 10 hours fairly between Alice, Bob, and Carol with Alice at least 6 hours and Bob at least 4 hours and Carol at least 2 hours.",
        )
        .expect("notebook");
        assert_eq!(answer.report.status, Status::Infeasible);
        assert!(
            answer.render_text().contains("short by 2 hours"),
            "{}",
            answer.render_text()
        );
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
    fn a_what_if_request_prices_one_more_unit() {
        let answer = try_answer(
            "What if I have one more hour? Allocate 10 hours between report and bike to maximize value; report gives 3 value per hour, bike gives 2 value per hour, at least 2 hours each.",
        )
        .expect("notebook");
        let whatif = answer.whatif.as_ref().expect("what-if");
        assert!((whatif.baseline - 28.0).abs() < 1e-6);
        assert!((whatif.after - 31.0).abs() < 1e-6);
        assert!((whatif.delta - 3.0).abs() < 1e-6);
        assert!(
            answer.render_text().contains("delta 3"),
            "{}",
            answer.render_text()
        );
    }

    #[test]
    fn a_fair_what_if_prices_one_more_hour() {
        let answer = try_answer(
            "What if I have one more hour? Split 10 hours fairly between Alice, Bob, and Carol.",
        )
        .expect("notebook");
        let whatif = answer.whatif.as_ref().expect("what-if");
        assert!((whatif.baseline - 10.0 / 3.0).abs() < 1e-6);
        assert!((whatif.after - 11.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn a_non_feasibility_prompt_falls_through() {
        assert!(try_answer("Who was possessed?").is_none());
        assert!(try_answer("maximize 3x + 2y subject to x + y <= 10").is_none());
    }
}
