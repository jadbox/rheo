//! V10 active-learning witness: one field ledger, causal codegen targets,
//! feedback retraction, and an unchanged-retry refusal.

use rheo_code::assemble::GeneratedProgram;
use rheo_host::field_view::learning_ledger_field;
use rheo_host::form_model::load_snapshot;
use rheo_host::ledger::{LearningLedger, load, save};
use rheo_host::outcome::{OutcomeDraft, record_outcome};
use rheo_reason::field::Field;
use rheo_reason::field_views::FieldProjection;
use rheo_reason::form_spec::FormParticipation;
use rheo_reason::holomovement::{ActiveInformationGraph, ActivePremise};
use std::fs;

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-v10-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

#[test]
fn v10_causal_failure_retracts_form_and_ledger_round_trips_through_field() {
    let dir = scratch("feedback");
    save(&dir, &LearningLedger::default()).expect("save ledger");
    let before = load_snapshot(Some(&dir)).expect("snapshot");
    assert!(before.compiled.catalog.find("maze").is_some());

    // A failed generated program names only its causal learned form and
    // applied order connector as revision targets.
    let program = GeneratedProgram {
        files: Vec::new(),
        derived: vec!["order_contract:connector_ab".to_string()],
        templated: Vec::new(),
        test_plan: None,
        participation: FormParticipation::default(),
        active_information: Some(ActiveInformationGraph {
            demand: Vec::new(),
            premises: vec![
                ActivePremise {
                    id: "learned:core/maze".to_string(),
                    causal: true,
                    witness: None,
                },
                ActivePremise {
                    id: "learned:core/advisory".to_string(),
                    causal: false,
                    witness: None,
                },
            ],
            artifacts: Vec::new(),
            advisory: vec!["learned:core/advisory".to_string()],
            edges: Vec::new(),
            output_digest: "digest".to_string(),
        }),
        mirror_report: None,
    };
    let targets = program.causal_targets();
    assert_eq!(
        targets,
        vec!["connector_ab".to_string(), "maze".to_string()]
    );
    let draft = OutcomeDraft::new(
        "generate",
        "generate:fixture",
        "restored",
        "test_report:fail",
    )
    .with_forms(vec!["maze".to_string()])
    .with_revision_targets(vec!["maze".to_string()])
    .with_artifacts(vec!["file:src/main.rs".to_string()]);
    let first = record_outcome(Some(&dir), draft.clone())
        .expect("record outcome")
        .expect("event");
    let second = record_outcome(Some(&dir), draft)
        .expect("replay outcome")
        .expect("same event");
    assert_eq!(first, second);

    let ledger = load(&dir).expect("load").expect("ledger");
    assert_eq!(ledger.outcomes().len(), 1);
    assert_eq!(ledger.feedback().len(), 1);
    assert!(
        ledger.feedback()[0].removed.contains(&"maze".to_string()),
        "{:?}",
        ledger.feedback()
    );
    let after = load_snapshot(Some(&dir)).expect("snapshot after feedback");
    assert!(after.compiled.catalog.find("maze").is_none());
    assert!(
        after.compiled.catalog.find("game_loop").is_some(),
        "unrelated builtin form must survive"
    );

    let field = learning_ledger_field(&ledger);
    let replayed =
        LearningLedger::from_field(&Field::replay(field.events())).expect("ledger field replay");
    assert_eq!(replayed, ledger);
    replayed.verify().expect("verified replayed ledger");
    let event_key = field
        .cells()
        .find(|(_, cell)| cell.path.len() == 3 && cell.path[2] == "event")
        .map(|(key, _)| key.clone())
        .expect("ledger event cell");
    let mut retracted = field;
    assert!(retracted.retract(&event_key, "event falsified"));
    assert!(LearningLedger::from_field(&retracted).is_err());
    let _ = fs::remove_dir_all(&dir);
}
