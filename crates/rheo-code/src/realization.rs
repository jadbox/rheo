//! One field-native realization lattice for code generation.
//!
//! A backend is not a branch in the generator: it is a capability form plus an
//! adapter that unfolds the selected realization into a program. Selection
//! joins the obligation demand against the capability form through the shared
//! order law, then chooses an active realization in declared form order. A
//! retracted realization cell removes that form from the lattice; the next
//! admissible form supplies the alternative, or the join refuses by name.

use crate::assemble::{GeneratedProgram, assemble};
use crate::feature_spec::FeatureSpec;
use crate::obligations::{Backend, Obligations};
use rheo_reason::field::{Cell, Field, Support};
use rheo_reason::form_spec::{FormCatalog, FormSpec};
use rheo_reason::learned::LearnedContext;
use rheo_reason::order_plan::apply_active_order;
use rheo_reason::program_plan::plan_program_with_learned;
use std::collections::BTreeSet;

pub type RealizeFn =
    fn(&FeatureSpec, &LearnedContext) -> Result<(GeneratedProgram, String), String>;

#[derive(Clone, Debug)]
pub struct RealizationSpec {
    pub id: String,
    pub backend: Backend,
    pub form: FormSpec,
    pub realize: RealizeFn,
}

fn realize_sqlite(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    crate::sqlite_kv::generate_and_plan_with_learned(feature, learned)
        .map(|(program, _)| (program, "sqlite_kv".to_string()))
}

fn realize_http(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    crate::assemble::assemble_http_with_learned(feature.claim.trim(), learned)
        .map(|program| (program, "http_route".to_string()))
}

fn realize_marks_ts(
    feature: &FeatureSpec,
    _learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    crate::assemble::assemble_marks_ts(feature.claim.trim())
        .map(|program| (program, "marks_ts".to_string()))
}

fn realize_board(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    crate::assemble::assemble_board_with_learned(feature.claim.trim(), learned)
        .map(|program| (program, "board".to_string()))
}

fn realize_counts(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    crate::assemble::assemble_counts_with_learned(feature.claim.trim(), learned)
        .map(|program| (program, "wordcount".to_string()))
}

fn realize_word_count(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    crate::assemble::assemble_word_count_with_learned(feature.claim.trim(), learned)
        .map(|program| (program, "wordcount".to_string()))
}

fn realize_task_list(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    crate::assemble::assemble_task_list_with_learned(feature.claim.trim(), learned)
        .map(|program| (program, "tasklist".to_string()))
}

fn realize_neighbours(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    crate::assemble::assemble_neighbour_count_with_learned(feature.claim.trim(), learned)
        .map(|program| (program, "neighbours".to_string()))
}

fn realize_retry(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    crate::assemble::assemble_retry_with_learned(feature.claim.trim(), learned)
        .map(|program| (program, "retry".to_string()))
}

fn realize_lines(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    crate::assemble::assemble_lines_with_learned(feature.claim.trim(), learned)
        .map(|program| (program, "linecount".to_string()))
}

fn realize_application(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, String), String> {
    let request = feature.claim.trim();
    let mut planning_text = request.to_string();
    for definition in &feature.definitions {
        planning_text.push('\n');
        planning_text.push_str(definition);
    }
    for rule in &feature.rules {
        planning_text.push('\n');
        planning_text.push_str(rule);
    }
    if let Some(graphics) = &feature.graphics {
        planning_text.push_str(&format!(" graphics: {graphics}"));
    }
    if let Some(assets) = &feature.assets {
        planning_text.push_str(&format!(" assets: {assets}"));
    }
    if let Some(level) = &feature.level {
        planning_text.push_str(&format!(" level: {level}"));
    }
    let plan = plan_program_with_learned(&planning_text, learned).map_err(|reason| {
        if reason.contains("a plan needs a grid") {
            "no deterministic backend for this feature: no declared codegen shape matches; name a supported target (grid/board game, line/word count, task list, retry, HTTP route, SQLite KV, or TypeScript marks)"
                .to_string()
        } else {
            reason
        }
    })?;
    let catalog = FormCatalog::from_context(learned);
    let application = apply_active_order(&plan, &catalog)?;
    let mut program = assemble(&application.plan, request)?;
    for applied in &application.applied {
        program
            .derived
            .push(format!("order_contract:{}", applied.connector));
    }
    Ok((program, plan.name))
}

const REALIZERS: [(Backend, RealizeFn); 11] = [
    (Backend::SqliteKv, realize_sqlite),
    (Backend::HttpRoute, realize_http),
    (Backend::MarksTs, realize_marks_ts),
    (Backend::Board, realize_board),
    (Backend::Counts, realize_counts),
    (Backend::WordCount, realize_word_count),
    (Backend::TaskList, realize_task_list),
    (Backend::Neighbours, realize_neighbours),
    (Backend::Retry, realize_retry),
    (Backend::LineCount, realize_lines),
    (Backend::Application, realize_application),
];

/// The declared realization forms and their thin unfold adapters.
pub fn realization_specs() -> Vec<RealizationSpec> {
    REALIZERS
        .into_iter()
        .map(|(backend, realize)| RealizationSpec {
            id: backend.realization_id(),
            backend,
            form: backend.capability_form(),
            realize,
        })
        .collect()
}

/// Project the realization lattice into one field movement. Each active
/// realization has one main cell and capability cells premised on it, so a
/// cascade retraction removes both.
pub fn realization_field() -> Field {
    let mut field = Field::new();
    for spec in realization_specs() {
        let main_path = vec!["realization".to_string(), spec.id.clone()];
        let main_key =
            field.observe(Cell::new(main_path, spec.id.clone()).with_law("realization:form"));
        for capability in &spec.form.effects {
            field.observe(
                Cell::new(
                    vec![
                        "realization".to_string(),
                        spec.id.clone(),
                        "capability".to_string(),
                        capability.clone(),
                    ],
                    capability.clone(),
                )
                .with_law("realization:capability")
                .with_contact(false)
                .with_support(Support {
                    premises: vec![main_key.clone()],
                    ..Support::default()
                }),
            );
        }
    }
    field
}

/// Retract one realization form and its capability cells through the cascade.
pub fn retract_realization(field: &mut Field, id: &str, reason: impl Into<String>) -> bool {
    let path = vec!["realization".to_string(), id.to_string()];
    let key = field
        .cells()
        .find(|(_, cell)| cell.path == path)
        .map(|(key, _)| key.clone());
    key.is_some_and(|key| !field.retract_cascade(&key, reason).is_empty())
}

fn realization_active(field: Option<&Field>, id: &str) -> bool {
    let Some(field) = field else {
        return true;
    };
    let path = vec!["realization".to_string(), id.to_string()];
    field.cells().any(|(_, cell)| cell.path == path)
}

/// Select an active, admissible realization. The preferred backend comes from
/// the obligation table when it is active and binds; otherwise the declared
/// realization form order supplies the next admissible form. A retracted form
/// is never selected; exhaustion is a named refusal with the obligation and
/// retracted ids.
pub fn select_realization(
    obligations: &Obligations,
    feature: &FeatureSpec,
    blocked: &BTreeSet<String>,
    field: Option<&Field>,
) -> Result<RealizationSpec, String> {
    let preferred = obligations.select_backend(feature)?;
    let specs = realization_specs();
    let admissible = |spec: &RealizationSpec| {
        !blocked.contains(&spec.id)
            && realization_active(field, &spec.id)
            && obligations.check_backend(spec.backend).is_ok()
    };
    if let Some(spec) = specs
        .iter()
        .find(|spec| spec.backend == preferred && admissible(spec))
    {
        return Ok(spec.clone());
    }
    if let Some(spec) = specs.iter().find(|spec| admissible(spec)) {
        return Ok(spec.clone());
    }
    // Preserve the obligation error when the preferred form itself cannot bind.
    if let Some(preferred_spec) = specs.iter().find(|spec| spec.backend == preferred)
        && !blocked.contains(&preferred_spec.id)
        && realization_active(field, &preferred_spec.id)
        && let Err(reason) = obligations.check_backend(preferred)
    {
        return Err(reason);
    }
    let mut excluded: Vec<String> = specs
        .iter()
        .filter(|spec| blocked.contains(&spec.id) || !realization_active(field, &spec.id))
        .map(|spec| spec.id.clone())
        .collect();
    excluded.sort();
    excluded.dedup();
    Err(format!(
        "no admissible realization after retracting {}; feature obligations are not discharged",
        if excluded.is_empty() {
            "no form".to_string()
        } else {
            excluded.join(", ")
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature_spec::parse_document;

    fn counting_feature() -> FeatureSpec {
        parse_document(
            "docs/feature.md",
            "Feature: a cli that counts words from stdin\nInputs: words\nOutputs: a count\nAcceptance: it counts words\n",
        )
        .remove(0)
    }

    #[test]
    fn an_unsupported_feature_names_the_backend_boundary_not_a_grid() {
        let feature = parse_document(
            "features.md",
            "Feature: Add `product` to `src/lib.rs` returning the product of a slice\nInputs: a slice\nOutputs: a number\nAcceptance: it returns 24\n",
        )
        .remove(0);
        let generation =
            crate::generator::generate_feature_with_learned(&feature, &LearnedContext::default());
        let gap = generation.gap.expect("gap");
        assert!(gap.contains("no deterministic backend"), "{gap}");
        assert!(gap.contains("name a supported target"), "{gap}");
        assert!(!gap.contains("a plan needs a grid"), "{gap}");
        assert!(!gap.contains(";  "), "{gap}");
    }

    #[test]
    fn capability_forms_select_preferred_and_retract_to_an_alternative() {
        let feature = counting_feature();
        let obligations = Obligations::from_feature(&feature);
        let preferred = obligations.select_backend(&feature).expect("preferred");
        assert_eq!(preferred, Backend::WordCount);
        let mut field = realization_field();
        assert!(retract_realization(
            &mut field,
            &Backend::WordCount.realization_id(),
            "failed oracle"
        ));
        let selected = select_realization(&obligations, &feature, &BTreeSet::new(), Some(&field))
            .expect("alternative realization");
        assert_eq!(selected.backend, Backend::Counts);
        let generation = crate::generator::generate_feature_with_field(
            &feature,
            &LearnedContext::default(),
            &BTreeSet::new(),
            Some(&field),
        );
        assert!(generation.ready(), "{generation:?}");
        assert_eq!(generation.realization.as_deref(), Some("backend:counts"));
    }

    #[test]
    fn exhausted_realizations_refuse_by_name_and_keep_the_projection_consistent() {
        let feature = counting_feature();
        let obligations = Obligations::from_feature(&feature);
        let mut field = realization_field();
        assert!(retract_realization(
            &mut field,
            &Backend::WordCount.realization_id(),
            "failed"
        ));
        assert!(retract_realization(
            &mut field,
            &Backend::Counts.realization_id(),
            "failed"
        ));
        let error = select_realization(&obligations, &feature, &BTreeSet::new(), Some(&field))
            .expect_err("all realizations retracted");
        assert!(error.contains("backend:wordcount"), "{error}");
        assert!(error.contains("backend:counts"), "{error}");
        assert_eq!(Field::replay(field.events()), field);
        let plan = crate::test_plan::TestPlan::new(
            "feature",
            vec![],
            vec![],
            "target/debug/wordcount",
            vec![],
        );
        let mut plan_field = Field::new();
        use rheo_reason::field_views::FieldProjection;
        plan.project_into(&mut plan_field);
        assert_eq!(
            crate::test_plan::TestPlan::from_field(&Field::replay(plan_field.events()))
                .expect("plan replay"),
            plan
        );
    }
}
