//! Host ledger and outcome records as explicit projections of one field.
//!
//! The host already owns one append-only `LearningLedger`; this view lowers
//! its events and `OutcomeRecord`s into the same content-addressed field cells
//! used by the engine. It is a projection, not a second history.

use crate::ledger::{LearningEvent, LearningLedger, OutcomeRecord};
use rheo_reason::field::{Cell, Field};

fn scalar(path: Vec<String>, value: &str, law: &str, contact: bool) -> Cell {
    Cell::new(path, value).with_contact(contact).with_law(law)
}

fn project_scalar(
    field: &mut Field,
    prefix: &[String],
    attr: &str,
    value: Option<&str>,
    law: &str,
) {
    if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
        let mut path = prefix.to_vec();
        path.push(attr.to_string());
        field.observe(scalar(path, value, law, false));
    }
}

fn project_set(field: &mut Field, prefix: &[String], attr: &str, values: &[String], law: &str) {
    for value in values {
        if value.trim().is_empty() {
            continue;
        }
        let mut path = prefix.to_vec();
        path.push(attr.to_string());
        path.push(value.clone());
        field.observe(scalar(path, value, law, true));
    }
}

/// Project one outcome record into field cells. The request key prefixes the
/// path so multiple outcomes preserve their identity in one field.
pub fn outcome_record_into_field(record: &OutcomeRecord, field: &mut Field) {
    let prefix = vec!["outcome".to_string(), record.request_key.clone()];
    let law = format!("outcome:{}", record.act);
    project_scalar(field, &prefix, "act", Some(&record.act), &law);
    project_scalar(
        field,
        &prefix,
        "request_key",
        Some(&record.request_key),
        &law,
    );
    project_scalar(field, &prefix, "status", Some(&record.status), &law);
    project_scalar(field, &prefix, "witness", Some(&record.witness), &law);
    project_scalar(
        field,
        &prefix,
        "snapshot_digest",
        record.snapshot_digest.as_deref(),
        &law,
    );
    project_scalar(
        field,
        &prefix,
        "holomovement_digest",
        record.holomovement_digest.as_deref(),
        &law,
    );
    project_scalar(
        field,
        &prefix,
        "plan_digest",
        record.plan_digest.as_deref(),
        &law,
    );
    project_set(field, &prefix, "form", &record.active_forms, &law);
    project_set(field, &prefix, "connector", &record.connectors, &law);
    project_set(field, &prefix, "artifact", &record.artifacts, &law);
    project_set(
        field,
        &prefix,
        "revision_target",
        &record.revision_targets,
        &law,
    );
    project_set(field, &prefix, "step", &record.steps, &law);
    for (form, key) in &record.active_keys {
        let mut path = prefix.clone();
        path.push("form_key".to_string());
        path.push(form.clone());
        field.observe(scalar(path, key, &law, true));
    }
}

pub fn outcome_record_field(record: &OutcomeRecord) -> Field {
    let mut field = Field::new();
    outcome_record_into_field(record, &mut field);
    field
}

fn event_kind(event: &LearningEvent) -> &'static str {
    match event {
        LearningEvent::Observe { .. } => "observe",
        LearningEvent::Propose { .. } => "propose",
        LearningEvent::Judge { .. } => "judge",
        LearningEvent::Conflict { .. } => "conflict",
        LearningEvent::Exchange { .. } => "exchange",
        LearningEvent::Ablation { .. } => "ablation",
        LearningEvent::Retract { .. } => "retract",
        LearningEvent::Projection { .. } => "projection",
        LearningEvent::Unresolved { .. } => "unresolved",
        LearningEvent::Query { .. } => "query",
        LearningEvent::Feedback { .. } => "feedback",
        LearningEvent::Outcome { .. } => "outcome",
        LearningEvent::Distinction { .. } => "distinction",
    }
}

/// Project the learning ledger's append-only chain and payloads into one
/// field. Outcome events also project their structured record cells.
pub fn learning_ledger_into_field(ledger: &LearningLedger, field: &mut Field) {
    for record in &ledger.events {
        let kind = event_kind(&record.event);
        let law = format!("ledger:{kind}");
        let mut event_cell = Cell::new(
            vec!["ledger".to_string(), record.id.clone(), "event".to_string()],
            kind,
        )
        .with_contact(false)
        .with_law(law.clone())
        .with_span(ledger.ledger_id.clone(), 0);
        if !record.parent.trim().is_empty() {
            event_cell
                .support
                .premises
                .push(format!("parent:{}", record.parent));
        }
        field.observe(event_cell);
        let payload = serde_json::to_string(&record.event).unwrap_or_default();
        field.observe(
            Cell::new(
                vec![
                    "ledger".to_string(),
                    record.id.clone(),
                    "payload".to_string(),
                ],
                payload,
            )
            .with_contact(false)
            .with_law(law)
            .with_span(ledger.ledger_id.clone(), 0),
        );
        if let LearningEvent::Outcome { outcome } = &record.event {
            outcome_record_into_field(outcome, field);
        }
    }
}

pub fn learning_ledger_field(ledger: &LearningLedger) -> Field {
    let mut field = Field::new();
    learning_ledger_into_field(ledger, &mut field);
    field
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::LearningEvent;
    use crate::outcome::OutcomeDraft;
    use rheo_reason::field::Field;

    #[test]
    fn outcome_and_learning_ledger_project_into_one_replayable_field() {
        let record = OutcomeDraft::new("answer", "What is smart?", "verified", "witness:ok")
            .with_artifacts(vec!["answer:smart".to_string()])
            .with_connectors(vec!["connector:1".to_string()])
            .with_steps(vec!["step:1".to_string()])
            .record(None);
        let mut field = outcome_record_field(&record);
        assert!(!field.is_empty());
        assert_eq!(Field::replay(field.events()), field);
        let before = field.digest();
        let key = field
            .cells()
            .find(|(_, cell)| cell.path.last().map(String::as_str) == Some("status"))
            .map(|(key, _)| key.clone())
            .expect("outcome status cell");
        assert!(field.retract(&key, "retract test"));
        assert_ne!(field.digest(), before);
        assert_eq!(Field::replay(field.events()), field);

        let mut ledger = LearningLedger::default();
        let (_, added) = ledger.append_once(LearningEvent::Outcome {
            outcome: record.clone(),
        });
        assert!(added);
        let projected = learning_ledger_field(&ledger);
        assert_eq!(Field::replay(projected.events()), projected);
        assert!(
            projected
                .cells()
                .any(|(_, cell)| { cell.path.first().map(String::as_str) == Some("ledger") })
        );
        assert!(
            projected
                .cells()
                .any(|(_, cell)| { cell.path.first().map(String::as_str) == Some("outcome") })
        );
        let before = projected.digest();
        ledger.append(LearningEvent::Outcome {
            outcome: OutcomeDraft::new("answer", "Other", "unknown", "witness:gap").record(None),
        });
        assert_ne!(learning_ledger_field(&ledger).digest(), before);
    }
}
