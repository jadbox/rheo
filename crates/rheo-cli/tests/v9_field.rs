//! V9 cross-surface witness: one movement across reading, prose closure,
//! codegen obligations/capability forms, strategy feedback, and envelopes.

use rheo_code::feature_spec::{FeatureSpec, FeatureStatus, parse_document};
use rheo_code::generator::generate_feature;
use rheo_code::obligations::{Backend, Obligations};
use rheo_read::chain::FactBundle;
use rheo_reason::argument::ArgumentLexicon;
use rheo_reason::envelope::{AnswerEnvelope, AnswerStatus};
use rheo_reason::field::{Field, Witness};
use rheo_reason::field_views::FieldProjection;
use rheo_reason::holomovement::{InsightKind, MovementField};
use rheo_reason::order::{Highest, highest};
use rheo_reason::reading::{CandidateCut, ReadingResolution, resolve_candidates};

#[test]
fn v9_one_movement_covers_reading_prose_codegen_and_feedback() {
    // Whole-context reading: the attested field chooses one cut, is independent
    // of candidate order, and falls to a named frontier after retraction.
    let context = ArgumentLexicon::from_sentences([
        "the lamp is on",
        "the door is closed",
        "some unrelated premise",
    ])
    .field();
    let lamp = CandidateCut::new("cut-1", "lamp").requiring(&["the lamp is on"]);
    let door = CandidateCut::new("cut-2", "door").requiring(&["the door is open"]);
    let chosen = resolve_candidates(&[lamp.clone(), door.clone()], &context);
    assert_eq!(chosen, ReadingResolution::Chosen(lamp.clone()));
    assert_eq!(
        resolve_candidates(&[door.clone(), lamp.clone()], &context),
        chosen
    );
    let envelope = AnswerEnvelope::from_reading("the lamp is on", &chosen);
    assert_eq!(envelope.status, AnswerStatus::Supported);
    let mut answer_field = Field::new();
    envelope.project_into(&mut answer_field);
    let replayed = AnswerEnvelope::from_field(&Field::replay(answer_field.events()))
        .expect("envelope projection");
    assert_eq!(replayed, envelope);
    let lamp_key = context
        .cells()
        .find(|(_, cell)| {
            cell.path.len() == 2
                && cell.path[0] == "argument"
                && cell.path[1] == "clause"
                && cell.label == "the lamp is on"
        })
        .map(|(key, _)| key.clone())
        .expect("lamp clause cell");
    let mut retracted = context.clone();
    assert!(retracted.retract(&lamp_key, "attested context withdrawn"));
    assert!(matches!(
        resolve_candidates(&[lamp.clone(), door], &retracted),
        ReadingResolution::Frontier(_)
    ));
    assert_eq!(Field::replay(retracted.events()), retracted);
    let claim_key = answer_field
        .cells()
        .find(|(_, cell)| {
            cell.path.len() == 2 && cell.path[0] == "answer" && cell.path[1] == "claim"
        })
        .map(|(key, _)| key.clone())
        .expect("answer claim cell");
    let mut retracted_answer = answer_field;
    assert!(retracted_answer.retract(&claim_key, "answer claim withdrawn"));
    assert!(AnswerEnvelope::from_field(&retracted_answer).is_err());

    // One prose/code complex: closure facts live in a field movement with
    // proof spans and cascade retraction.
    let (closure, closure_field) =
        FactBundle::from_text("A dog is a mammal.\nA mammal is an animal.").close_with_field();
    let fact = closure.is("a dog", "an animal").expect("two-step closure");
    assert_eq!(fact.proof.len(), 2);
    let witness = Witness::from_field(&closure_field, "prose:closure", "dog is an animal");
    assert!(witness.verify(&closure_field));
    let mut projected = Field::new();
    closure.project_into(&mut projected);
    let closure_view = rheo_read::chain::Closure::from_field(&Field::replay(projected.events()))
        .expect("closure field view");
    assert!(closure_view.is("a dog", "an animal").is_some());

    // Obligations and backend capability forms join through one order law.
    let feature_text = "Feature: a 20x20 maze with ghosts, pellets, walls, score, and arrows\nInputs: a grid\nOutputs: a game\nAcceptance: the suite passes\n";
    let feature = parse_document("docs/feature.md", feature_text).remove(0);
    assert_eq!(feature.status, FeatureStatus::Defined);
    let mut feature_field = Field::new();
    feature.project_into(&mut feature_field);
    let feature_view = FeatureSpec::from_field(&Field::replay(feature_field.events()))
        .expect("feature field view");
    assert_eq!(feature_view, feature);
    let obligations = Obligations::from_feature(&feature);
    let mut obligation_field = Field::new();
    obligations.project_into(&mut obligation_field);
    let obligation_view = Obligations::from_field(&Field::replay(obligation_field.events()))
        .expect("obligation field view");
    assert_eq!(obligation_view, obligations);
    let demand = obligations.demand_form();
    let backend = Backend::Application.capability_form();
    match highest(&[demand.clone(), backend]) {
        Highest::Found(found) => assert!(
            demand
                .effects
                .iter()
                .all(|effect| found.form.common_effects.contains(effect))
        ),
        other => panic!("expected capability order contact, got {other:?}"),
    }
    assert!(obligations.check_backend(Backend::Application).is_ok());
    let generation = generate_feature(&feature);
    assert!(generation.ready(), "{generation:?}");
    assert!(generation.test_plan.is_some());
    assert!(
        generation
            .changes
            .iter()
            .all(|change| change.files.iter().all(|file| file.before.is_none()))
    );

    // A failed test/strategy feedback retracts dependents through the same
    // field movement and replays exactly.
    let mut movement = MovementField::default();
    movement.insert_domain("build_plan", &[], "a failed build revises the plan");
    movement.insert_strategy(
        InsightKind::Strategy,
        "strategy:codegen",
        &["build_plan"],
        "a failed oracle revises the strategy",
    );
    movement.insert_strategy(
        InsightKind::Oracle,
        "oracle:test_report",
        &["strategy:codegen"],
        "a mismatched report revises the oracle",
    );
    let removed = movement
        .apply_feedback("build_plan", "failed_test", "report:digest")
        .expect("feedback");
    assert!(removed.contains("build_plan"));
    assert!(removed.contains("strategy:codegen"));
    assert!(removed.contains("oracle:test_report"));
    assert!(movement.active().is_empty());
    let mut movement_field = Field::new();
    movement.project_into(&mut movement_field);
    assert_eq!(
        MovementField::from_field(&Field::replay(movement_field.events()))
            .expect("movement replay"),
        movement
    );
    assert_eq!(Field::replay(movement_field.events()), movement_field);
}
