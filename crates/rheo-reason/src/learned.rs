//! Bridge from learned library forms to program plans.
//!
//! A learned context is a domain-neutral list of forms extracted from the
//! global library model (construction, conditional, operation, ...). Matching
//! asks which learned forms are compatible with the composed plan's phases,
//! slots, and operations. Matches become explicit `LearnedContribution`s on
//! the plan, citations in the test plan, and provenance comments in generated
//! source. Unmatched learned forms never change a build.

use crate::program_plan::{ComponentKind, ProgramPlan};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedForm {
    pub scheme: String,
    pub name: String,
    pub constraints: Vec<String>,
    pub slots: Vec<String>,
    pub phases: Vec<String>,
    /// Generic operation/effect labels extracted from the learned pattern.
    pub tokens: Vec<String>,
    /// Optional expression for domain rules/laws learned from books.
    pub expression: String,
    /// Distinct library source keys, prefixed `library:`.
    pub sources: Vec<String>,
    pub provenance: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LearnedContext {
    pub model_id: Option<String>,
    pub forms: Vec<LearnedForm>,
}

impl LearnedContext {
    pub fn is_empty(&self) -> bool {
        self.forms.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedContribution {
    pub scheme: String,
    pub form: String,
    pub obligation: String,
    pub sources: Vec<String>,
}

impl LearnedContribution {
    pub fn summary(&self) -> String {
        format!(
            "{}/{}: {} [{}]",
            self.scheme,
            self.form,
            self.obligation,
            self.sources.join(", ")
        )
    }
}

struct PlanDemand {
    phases: Vec<&'static str>,
    slots: Vec<&'static str>,
    operation_tokens: Vec<&'static str>,
    has_kinetic: bool,
}

fn demand_for(plan: &ProgramPlan) -> PlanDemand {
    let kinds: BTreeSet<ComponentKind> = plan.components.iter().map(|component| component.kind).collect();
    let mut phases = Vec::new();
    if kinds.contains(&ComponentKind::Input) {
        phases.push("input");
    }
    if [
        ComponentKind::Motion,
        ComponentKind::Spawn,
        ComponentKind::Growth,
        ComponentKind::Collision,
        ComponentKind::Clear,
        ComponentKind::Adversary,
        ComponentKind::Score,
    ]
    .iter()
    .any(|kind| kinds.contains(kind))
    {
        phases.push("logic");
    }
    if kinds.contains(&ComponentKind::Render) {
        phases.push("render");
    }
    let mut operation_tokens = Vec::new();
    if kinds.contains(&ComponentKind::Input) {
        operation_tokens.push("input");
    }
    if kinds.contains(&ComponentKind::Loop) {
        operation_tokens.push("loop");
    }
    if [
        ComponentKind::State,
        ComponentKind::Board,
        ComponentKind::Spawn,
        ComponentKind::Growth,
        ComponentKind::Score,
    ]
    .iter()
    .any(|kind| kinds.contains(kind))
    {
        operation_tokens.push("bind");
    }
    if [
        ComponentKind::Collision,
        ComponentKind::Adversary,
        ComponentKind::Clear,
    ]
    .iter()
    .any(|kind| kinds.contains(kind))
    {
        operation_tokens.push("when");
    }
    if [ComponentKind::Motion, ComponentKind::Render]
        .iter()
        .any(|kind| kinds.contains(kind))
    {
        operation_tokens.push("stmt");
    }
    PlanDemand {
        phases,
        slots: vec!["state", "input", "rules", "render", "running"],
        operation_tokens,
        has_kinetic: plan.kinetic.is_some(),
    }
}

fn construction_compatible(form: &LearnedForm, demand: &PlanDemand) -> bool {
    for constraint in &form.constraints {
        if let Some((before, after)) = constraint.split_once("_before_") {
            let before = match before {
                "input" => "input",
                "logic" | "rules" | "resolve" => "logic",
                "render" | "output" => "render",
                _ => return false,
            };
            let after = match after {
                "input" => "input",
                "logic" | "rules" | "resolve" => "logic",
                "render" | "output" => "render",
                _ => return false,
            };
            let position = |phase: &str| demand.phases.iter().position(|known| *known == phase);
            let (Some(left), Some(right)) = (position(before), position(after)) else {
                return false;
            };
            if left >= right {
                return false;
            }
        }
    }
    if !form.phases.is_empty() {
        if !form
            .phases
            .iter()
            .all(|phase| demand.phases.iter().any(|known| known == phase))
        {
            return false;
        }
    } else if !form
        .slots
        .iter()
        .any(|slot| demand.slots.iter().any(|known| known == slot))
    {
        return false;
    }
    true
}

fn construction_obligation(form: &LearnedForm, demand: &PlanDemand) -> String {
    let mut parts = Vec::new();
    if !form.phases.is_empty() {
        parts.push(format!("phases {}", form.phases.join(" -> ")));
    } else if !demand.phases.is_empty() {
        parts.push(format!("generalized loop over {}", demand.phases.join(" -> ")));
    }
    if !form.constraints.is_empty() {
        parts.push(format!("constraints {}", form.constraints.join(", ")));
    }
    if !form.slots.is_empty() {
        let shared: Vec<&str> = form
            .slots
            .iter()
            .filter(|slot| demand.slots.iter().any(|known| known == &slot.as_str()))
            .map(String::as_str)
            .collect();
        if !shared.is_empty() {
            parts.push(format!("slots {}", shared.join(", ")));
        }
    }
    if parts.is_empty() {
        "construction form".to_string()
    } else {
        parts.join("; ")
    }
}

/// Match learned library forms to the composed program plan.
pub fn match_plan(plan: &ProgramPlan, context: &LearnedContext) -> Vec<LearnedContribution> {
    if context.forms.is_empty() {
        return Vec::new();
    }
    let demand = demand_for(plan);
    let mut contributions = Vec::new();
    if !demand.phases.is_empty() {
        let mut forms: Vec<&LearnedForm> = context
            .forms
            .iter()
            .filter(|form| form.scheme == "construction" && construction_compatible(form, &demand))
            .collect();
        forms.sort_by(|left, right| {
            right
                .sources
                .len()
                .cmp(&left.sources.len())
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| left.constraints.cmp(&right.constraints))
        });
        let mut seen = BTreeSet::new();
        for form in forms {
            let key = (
                form.name.clone(),
                form.phases.clone(),
                form.constraints.clone(),
            );
            if !seen.insert(key) {
                continue;
            }
            contributions.push(LearnedContribution {
                scheme: "construction".to_string(),
                form: if form.name.is_empty() {
                    "construction".to_string()
                } else {
                    form.name.clone()
                },
                obligation: construction_obligation(form, &demand),
                sources: form.sources.iter().take(4).cloned().collect(),
            });
            if contributions
                .iter()
                .filter(|item| item.scheme == "construction")
                .count()
                >= 2
            {
                break;
            }
        }
    }
    if demand.has_kinetic {
        let mut forms: Vec<&LearnedForm> = context
            .forms
            .iter()
            .filter(|form| {
                form.scheme == "conditional"
                    && (form.slots.iter().any(|slot| slot == "premise" || slot == "conclusion")
                        || form.tokens.iter().any(|token| token == "conditional"))
            })
            .collect();
        forms.sort_by(|left, right| {
            right
                .sources
                .len()
                .cmp(&left.sources.len())
                .then_with(|| left.name.cmp(&right.name))
        });
        if let Some(form) = forms.first() {
            contributions.push(LearnedContribution {
                scheme: "conditional".to_string(),
                form: if form.name.is_empty() {
                    "conditional".to_string()
                } else {
                    form.name.clone()
                },
                obligation: format!(
                    "guarded transition form (slots: {})",
                    form.slots.join(", ")
                ),
                sources: form.sources.iter().take(4).cloned().collect(),
            });
        }
    }
    if !demand.operation_tokens.is_empty() {
        let mut forms: Vec<&LearnedForm> = context
            .forms
            .iter()
            .filter(|form| {
                form.scheme == "operation"
                    && form
                        .tokens
                        .iter()
                        .any(|token| demand.operation_tokens.iter().any(|known| known == token))
            })
            .collect();
        forms.sort_by(|left, right| {
            right
                .sources
                .len()
                .cmp(&left.sources.len())
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| left.tokens.cmp(&right.tokens))
        });
        let mut seen = BTreeSet::new();
        for form in forms {
            let shared: Vec<&str> = form
                .tokens
                .iter()
                .filter(|token| demand.operation_tokens.iter().any(|known| known == &token.as_str()))
                .map(String::as_str)
                .collect();
            let key = (shared.join(","), form.sources.clone());
            if !seen.insert(key) {
                continue;
            }
            contributions.push(LearnedContribution {
                scheme: "operation".to_string(),
                form: if form.name.is_empty() {
                    "operation".to_string()
                } else {
                    form.name.clone()
                },
                obligation: format!("operations {}", shared.join(", ")),
                sources: form.sources.iter().take(4).cloned().collect(),
            });
            if contributions
                .iter()
                .filter(|item| item.scheme == "operation")
                .count()
                >= 3
            {
                break;
            }
        }
    }
    // Domain model rules/laws: merge identical rules across books and match
    // their predicate words against the plan's component/effect vocabulary.
    let mut law_demand = BTreeSet::new();
    for component in &plan.components {
        law_demand.insert(component.kind.label());
    }
    for word in ["component", "effect", "role", "form", "structure", "state", "input", "render", "loop"] {
        law_demand.insert(word);
    }
    #[derive(Default)]
    struct LawGroup {
        sources: BTreeSet<String>,
        matched: usize,
    }
    let mut law_groups: BTreeMap<(String, String), LawGroup> = BTreeMap::new();
    for form in context
        .forms
        .iter()
        .filter(|form| form.scheme == "law" && !form.expression.trim().is_empty())
    {
        let matched = form
            .tokens
            .iter()
            .filter(|token| law_demand.contains(token.as_str()))
            .count();
        if matched == 0 {
            continue;
        }
        let entry = law_groups
            .entry((form.name.clone(), form.expression.clone()))
            .or_default();
        entry.sources.extend(form.sources.iter().cloned());
        entry.matched = entry.matched.max(matched);
    }
    let mut laws = law_groups.into_iter().collect::<Vec<_>>();
    laws.sort_by(|left, right| {
        right
            .1
            .matched
            .cmp(&left.1.matched)
            .then_with(|| right.1.sources.len().cmp(&left.1.sources.len()))
            .then_with(|| left.0.cmp(&right.0))
    });
    for ((name, expression), group) in laws.into_iter().take(3) {
        contributions.push(LearnedContribution {
            scheme: "law".to_string(),
            form: if name.is_empty() {
                "law".to_string()
            } else {
                name
            },
            obligation: expression,
            sources: group.sources.into_iter().take(4).collect(),
        });
    }
    contributions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program_plan::{plan_program, plan_program_with_learned};

    fn form(
        scheme: &str,
        name: &str,
        constraints: &[&str],
        slots: &[&str],
        phases: &[&str],
        tokens: &[&str],
        source: &str,
    ) -> LearnedForm {
        LearnedForm {
            scheme: scheme.to_string(),
            name: name.to_string(),
            constraints: constraints.iter().map(|item| (*item).to_string()).collect(),
            slots: slots.iter().map(|item| (*item).to_string()).collect(),
            phases: phases.iter().map(|item| (*item).to_string()).collect(),
            tokens: tokens.iter().map(|item| (*item).to_string()).collect(),
            expression: String::new(),
            sources: vec![source.to_string()],
            provenance: vec![source.to_string()],
        }
    }

    #[test]
    fn learned_forms_match_plan_demands_and_reject_incompatible_phases() {
        let context = LearnedContext {
            model_id: Some("model_test".to_string()),
            forms: vec![
                form(
                    "construction",
                    "generalized_loop",
                    &["phases_sequential", "state_shared"],
                    &["state", "input", "rules", "render", "running"],
                    &[],
                    &[],
                    "library:books/rust_book.pdf",
                ),
                form(
                    "construction",
                    "output_only",
                    &["phases_sequential"],
                    &["state"],
                    &["output"],
                    &[],
                    "library:books/ignored.pdf",
                ),
                form(
                    "conditional",
                    "conditional",
                    &[],
                    &["premise", "conclusion"],
                    &[],
                    &["conditional"],
                    "library:books/Improve_your_Writing_Skills.pdf",
                ),
                form(
                    "operation",
                    "read_input",
                    &[],
                    &["effect"],
                    &[],
                    &["input"],
                    "library:books/rust_book.pdf",
                ),
                LearnedForm {
                    expression: "provides_role(?x, ?role) :- has_effect(?x, ?effect), effect_role(?effect, ?role).".to_string(),
                    ..form(
                        "law",
                        "provides_role",
                        &[],
                        &[],
                        &[],
                        &["provides", "role", "has", "effect", "effect", "role"],
                        "library:books/rust_book.pdf",
                    )
                },
            ],
        };
        let request = "a 28x31 maze with pellets, ghosts, score, arrows and tunnels";
        let plain = plan_program(request).expect("plan");
        assert!(plain.learned.is_empty());
        let plan = plan_program_with_learned(request, &context).expect("learned plan");
        assert_eq!(plan.learned_model.as_deref(), Some("model_test"));
        assert!(plan
            .learned
            .iter()
            .any(|item| item.scheme == "construction" && item.form == "generalized_loop"));
        assert!(plan
            .learned
            .iter()
            .any(|item| item.scheme == "conditional"));
        assert!(plan
            .learned
            .iter()
            .any(|item| item.scheme == "operation" && item.obligation.contains("input")));
        assert!(plan
            .learned
            .iter()
            .any(|item| item.scheme == "law" && item.obligation.contains("provides_role")));
        assert!(!plan.learned.iter().any(|item| item.form == "output_only"));
        assert!(plan
            .learned
            .iter()
            .all(|item| item.sources.iter().all(|source| source.starts_with("library:"))));
    }
}
