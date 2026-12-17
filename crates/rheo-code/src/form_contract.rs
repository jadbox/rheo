//! Form-based contract explanations for generated programs.
//!
//! The explanation projects the composed plan's matched core forms, component
//! obligations, spatial/kinetic forms, and learned contributions. It is
//! derived from typed form data, never parsed from source comments.

use rheo_reason::form;
use rheo_reason::program_plan::ProgramPlan;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormContractLine {
    pub form: String,
    pub slot: String,
    pub obligation: String,
    pub realization: String,
}

pub fn explain_plan(plan: &ProgramPlan) -> Vec<FormContractLine> {
    let mut lines = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for matched in form::match_forms(plan) {
        for (slot, component) in &matched.slots {
            let key = (
                matched.form.name.to_string(),
                (*slot).to_string(),
                component.obligation.clone(),
            );
            if seen.insert(key) {
                lines.push(FormContractLine {
                    form: matched.form.name.to_string(),
                    slot: (*slot).to_string(),
                    obligation: component.obligation.clone(),
                    realization: component.realization_label(),
                });
            }
        }
    }
    for component in &plan.components {
        let key = (
            "component".to_string(),
            component.kind.label().to_string(),
            component.obligation.clone(),
        );
        if seen.insert(key.clone()) {
            lines.push(FormContractLine {
                form: "component".to_string(),
                slot: component.kind.label().to_string(),
                obligation: component.obligation.clone(),
                realization: component.realization_label(),
            });
        }
    }
    if let Some(spatial) = &plan.spatial {
        for obligation in &spatial.obligations {
            lines.push(FormContractLine {
                form: spatial.form.to_string(),
                slot: "spatial".to_string(),
                obligation: obligation.clone(),
                realization: format!("atoms: {}", spatial.form_names().join(" + ")),
            });
        }
    }
    if let Some(kinetic) = &plan.kinetic {
        let form_name = kinetic.forms.join(" + ");
        for obligation in &kinetic.obligations {
            lines.push(FormContractLine {
                form: form_name.clone(),
                slot: "kinetic".to_string(),
                obligation: obligation.clone(),
                realization: format!("{} states", kinetic.states.len()),
            });
        }
    }
    for learned in &plan.learned {
        lines.push(FormContractLine {
            form: format!("{}/{}", learned.scheme, learned.form),
            slot: "learned".to_string(),
            obligation: learned.obligation.clone(),
            realization: learned.sources.join(", "),
        });
    }
    lines
}

/// Explain a generated body from its plan. The body is checked non-empty so a
/// contract is never projected from a missing artifact; comments are ignored.
pub fn explain_program(
    plan: &ProgramPlan,
    source: &str,
) -> Result<Vec<FormContractLine>, String> {
    if source.trim().is_empty() {
        return Err("cannot explain an empty generated body".to_string());
    }
    let lines = explain_plan(plan);
    if lines.is_empty() {
        return Err("no forms matched the generated plan".to_string());
    }
    Ok(lines)
}

pub fn render(lines: &[FormContractLine]) -> String {
    lines
        .iter()
        .map(|line| {
            format!(
                "{}::{}: {} [{}]",
                line.form, line.slot, line.obligation, line.realization
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assemble::assemble;
    use rheo_reason::learned::LearnedContext;
    use rheo_reason::template::{LearnedTemplate, LearnedTemplateAtom, TemplateBinding};
    use rheo_reason::program_plan::{plan_program, plan_program_with_learned};

    #[test]
    fn generated_body_projects_form_obligations_not_comments() {
        let request = "a 20x20 maze with ghosts, pellets, score, arrows";
        let plan = plan_program(request).expect("plan");
        let program = assemble(&plan, request).expect("assemble");
        let source = program.file("src/main.rs").expect("main");
        let stripped = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        let full = explain_program(&plan, source).expect("contract");
        let without_comments = explain_program(&plan, &stripped).expect("contract");
        assert_eq!(full, without_comments);
        assert!(full
            .iter()
            .any(|line| line.form == "maze" && line.slot == "motion"));
        assert!(full
            .iter()
            .any(|line| line.slot == "spatial" && line.obligation.contains("portal") || line.obligation.contains("mirror")));
        assert!(full
            .iter()
            .any(|line| line.slot == "kinetic" && line.obligation.contains("mode")));
        assert!(full
            .iter()
            .any(|line| line.form == "component" && line.obligation.contains("collectible")));
        let text = render(&full);
        assert!(text.contains("maze::motion"), "{text}");
        assert!(explain_program(&plan, "").is_err());

        let context = LearnedContext {
            model_id: Some("digest".to_string()),
            templates: vec![LearnedTemplate {
                name: "compact_window".to_string(),
                replaces: Some("timed_window".to_string()),
                params: vec![
                    "state".to_string(),
                    "state_ty".to_string(),
                    "open_window".to_string(),
                    "advance_window".to_string(),
                    "transition_mode".to_string(),
                    "window_ticks".to_string(),
                ],
                atoms: vec![
                    LearnedTemplateAtom {
                        template: "timed_window".to_string(),
                        bindings: std::collections::BTreeMap::from([
                            ("on_window_open".to_string(), TemplateBinding::Const("learned_open".to_string())),
                            ("on_window_close".to_string(), TemplateBinding::Const("learned_close".to_string())),
                            ("open_window".to_string(), TemplateBinding::Port("open_window".to_string())),
                            ("advance_window".to_string(), TemplateBinding::Port("advance_window".to_string())),
                            ("state".to_string(), TemplateBinding::Port("state".to_string())),
                            ("state_ty".to_string(), TemplateBinding::Port("state_ty".to_string())),
                            ("window_ticks".to_string(), TemplateBinding::Const("12".to_string())),
                        ]),
                    },
                ],
                sources: vec!["digest:test".to_string()],
                provenance: vec![],
            }],
            ..Default::default()
        };
        let learned_plan = plan_program_with_learned(request, &context).expect("learned");
        let learned_lines = explain_plan(&learned_plan);
        assert!(learned_lines
            .iter()
            .any(|line| line.form == "template/compact_window"));
    }
}
