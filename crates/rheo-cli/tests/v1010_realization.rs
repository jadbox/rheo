//! Phase 10.10 realization-lattice witness: capability forms select a backend,
//! retracting a realization selects the next admissible alternative or refuses
//! by name, and plan/test views round-trip through the field.

use rheo_code::feature_spec::parse_document;
use rheo_code::generator::generate_feature_with_field;
use rheo_code::obligations::{Backend, Obligations};
use rheo_code::realization::{
    realization_field, realization_specs, retract_realization, select_realization,
};
use rheo_code::test_plan::TestPlan;
use rheo_reason::field::Field;
use rheo_reason::field_views::FieldProjection;
use rheo_reason::learned::LearnedContext;
use std::collections::BTreeSet;
use std::fs;
use std::process::Command;

fn counting_feature() -> rheo_code::feature_spec::FeatureSpec {
    parse_document(
        "docs/feature.md",
        "Feature: a cli that counts words from stdin\nInputs: words\nOutputs: a count\nAcceptance: it counts words\n",
    )
    .remove(0)
}

#[test]
fn v1010_realization_lattice_selects_retracts_and_rejoins() {
    let feature = counting_feature();
    let obligations = Obligations::from_feature(&feature);
    let preferred = obligations.select_backend(&feature).expect("preferred");
    assert_eq!(preferred, Backend::WordCount);
    assert_eq!(realization_specs().len(), 11);

    let mut field = realization_field();
    let first = select_realization(&obligations, &feature, &BTreeSet::new(), Some(&field))
        .expect("preferred realization");
    assert_eq!(first.backend, Backend::WordCount);
    let selected = generate_feature_with_field(
        &feature,
        &LearnedContext::default(),
        &BTreeSet::new(),
        Some(&field),
    );
    assert!(selected.ready(), "{selected:?}");
    assert_eq!(selected.realization.as_deref(), Some("backend:wordcount"));
    assert!(selected.test_plan.is_some());

    let plan = selected.test_plan.clone().expect("plan");
    let mut plan_field = Field::new();
    plan.project_into(&mut plan_field);
    assert_eq!(
        TestPlan::from_field(&Field::replay(plan_field.events())).expect("plan replay"),
        plan
    );

    // Retracting the preferred realization removes both its main and capability
    // cells; the next admissible capability form is selected instead.
    assert!(retract_realization(
        &mut field,
        &Backend::WordCount.realization_id(),
        "failed oracle"
    ));
    let alternative = select_realization(&obligations, &feature, &BTreeSet::new(), Some(&field))
        .expect("alternative realization");
    assert_eq!(alternative.backend, Backend::Counts);
    let fallback = generate_feature_with_field(
        &feature,
        &LearnedContext::default(),
        &BTreeSet::new(),
        Some(&field),
    );
    assert!(fallback.ready(), "{fallback:?}");
    assert_eq!(fallback.realization.as_deref(), Some("backend:counts"));
    assert_ne!(fallback.changes, selected.changes);
    assert_eq!(Field::replay(field.events()), field);

    // Exhausting both admissible realizations is a named refusal with targets.
    assert!(retract_realization(
        &mut field,
        &Backend::Counts.realization_id(),
        "failed oracle"
    ));
    let error = select_realization(&obligations, &feature, &BTreeSet::new(), Some(&field))
        .expect_err("exhausted realizations");
    assert!(error.contains("backend:wordcount"), "{error}");
    assert!(error.contains("backend:counts"), "{error}");
    let refused = generate_feature_with_field(
        &feature,
        &LearnedContext::default(),
        &BTreeSet::new(),
        Some(&field),
    );
    assert!(!refused.ready());
    assert!(refused.changes.is_empty());
    assert!(
        refused
            .gap
            .as_deref()
            .is_some_and(|gap| gap.contains("backend:wordcount")),
        "{refused:?}"
    );
}

#[test]
fn v1010_generate_cli_uses_the_realization_lattice_for_a_feature() {
    let root = std::env::temp_dir().join(format!("rheo-v1010-cli-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("root");
    let doc = root.join("feature.md");
    fs::write(
        &doc,
        "Feature: a cli that counts words from stdin\nInputs: words\nOutputs: a count\nAcceptance: it counts words\n",
    )
    .expect("feature doc");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args([
            "generate",
            doc.to_str().expect("doc"),
            "--root",
            root.to_str().expect("root"),
            "--json",
        ])
        .output()
        .expect("rheo generate");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value =
        serde_json::from_str(stdout.trim()).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    assert_eq!(value["status"], "preview", "{value}");
    assert_eq!(
        value["changes"].as_array().map(Vec::len),
        Some(1),
        "{value}"
    );
    assert_eq!(value["features"][0]["generation"]["ready"], true, "{value}");
    assert_eq!(
        value["features"][0]["generation"]["templated"][0], "words_main",
        "{value}"
    );
    let _ = fs::remove_dir_all(&root);
}
