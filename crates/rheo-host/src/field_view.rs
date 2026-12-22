//! Host ledger and outcome records as explicit projections of one field.
//!
//! The host already owns one append-only `LearningLedger`; this view lowers
//! its events and `OutcomeRecord`s into the same content-addressed field cells
//! used by the engine. It is a projection, not a second history.

use crate::ledger::{
    LEDGER_ROOT, LEDGER_SEMANTICS, LearningEvent, LearningLedger, LedgerRecord, OutcomeRecord,
};
use rheo_reason::field::{Cell, Field};
use rheo_reason::field_views::FieldProjection;
use std::collections::BTreeMap;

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
        LearningEvent::Field { .. } => "field",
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
    for (name, value) in [
        ("semantics", ledger.semantics.as_str()),
        ("root", ledger.root.as_str()),
        ("ledger_id", ledger.ledger_id.as_str()),
    ] {
        field.observe(
            Cell::new(
                vec!["ledger".to_string(), "meta".to_string(), name.to_string()],
                value.to_string(),
            )
            .with_contact(false)
            .with_law("ledger:meta"),
        );
    }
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

impl FieldProjection for LearningLedger {
    fn project_into(&self, field: &mut Field) {
        learning_ledger_into_field(self, field);
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut cells: BTreeMap<Vec<String>, &Cell> = BTreeMap::new();
        for (_, cell) in field.cells() {
            if cell.path.first().map(String::as_str) != Some("ledger") {
                continue;
            }
            if let Some(existing) = cells.insert(cell.path.clone(), cell)
                && existing.label != cell.label
            {
                return Err(format!(
                    "learning ledger projection: conflicting cells at `{:?}`",
                    cell.path
                ));
            }
        }
        let scalar = |name: &str| -> Option<String> {
            cells
                .get(&vec![
                    "ledger".to_string(),
                    "meta".to_string(),
                    name.to_string(),
                ])
                .map(|cell| cell.label.clone())
        };
        let semantics = scalar("semantics").unwrap_or_else(|| LEDGER_SEMANTICS.to_string());
        let root = scalar("root").unwrap_or_else(|| LEDGER_ROOT.to_string());
        let mut records: BTreeMap<String, (String, LearningEvent)> = BTreeMap::new();
        let mut ledger_id = scalar("ledger_id");
        for (path, cell) in &cells {
            if path.len() != 3 || path[0] != "ledger" || path[2] != "event" {
                continue;
            }
            let id = path[1].clone();
            if id == "meta" {
                continue;
            }
            let payload_path = vec!["ledger".to_string(), id.clone(), "payload".to_string()];
            let payload = cells.get(&payload_path).ok_or_else(|| {
                format!("learning ledger projection: event `{id}` has no payload")
            })?;
            let event: LearningEvent = serde_json::from_str(&payload.label)
                .map_err(|error| format!("learning ledger projection: event `{id}`: {error}"))?;
            let parent = cell
                .support
                .premises
                .iter()
                .find_map(|premise| premise.strip_prefix("parent:"))
                .ok_or_else(|| format!("learning ledger projection: event `{id}` has no parent"))?
                .to_string();
            if ledger_id.is_none() {
                ledger_id = cell.support.spans.first().map(|span| span.source.clone());
            }
            records.insert(id, (parent, event));
        }
        let mut by_parent: BTreeMap<String, Vec<(String, LearningEvent)>> = BTreeMap::new();
        for (id, (parent, event)) in records {
            by_parent.entry(parent).or_default().push((id, event));
        }
        let mut events = Vec::new();
        let mut parent = root.clone();
        while let Some(mut children) = by_parent.remove(&parent) {
            if children.len() != 1 {
                return Err(format!(
                    "learning ledger projection: parent `{parent}` has {} children",
                    children.len()
                ));
            }
            let (id, event) = children.remove(0);
            events.push(LedgerRecord {
                id: id.clone(),
                parent: parent.clone(),
                event,
            });
            parent = id;
        }
        if !by_parent.is_empty() {
            return Err(format!(
                "learning ledger projection: disconnected parent(s) {:?}",
                by_parent.keys().collect::<Vec<_>>()
            ));
        }
        let mut ledger = LearningLedger {
            semantics,
            root,
            events,
            ledger_id: ledger_id.unwrap_or_default(),
        };
        if ledger.ledger_id.is_empty() {
            ledger.ledger_id = ledger.compute_id();
        }
        ledger.verify()?;
        Ok(ledger)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::LearningEvent;
    use crate::outcome::OutcomeDraft;
    use rheo_reason::field::Field;

    #[test]
    fn learning_ledger_round_trips_through_one_field_and_refuses_after_event_retraction() {
        let mut ledger = LearningLedger::default();
        ledger.append(LearningEvent::Outcome {
            outcome: OutcomeDraft::new("answer", "what is smart?", "verified", "witness:ok")
                .with_artifacts(vec!["answer:smart".to_string()])
                .record(None),
        });
        ledger.append(LearningEvent::Feedback {
            feedback: crate::ledger::FeedbackRecord {
                target: "game_loop".to_string(),
                outcome: "failed_test".to_string(),
                witness: "test:contract".to_string(),
                removed: vec!["game_loop".to_string()],
            },
        });
        let mut field = Field::new();
        ledger.project_into(&mut field);
        let replayed =
            LearningLedger::from_field(&Field::replay(field.events())).expect("ledger replay");
        assert_eq!(replayed, ledger);
        replayed.verify().expect("replayed ledger verifies");
        let event_key = field
            .cells()
            .find(|(_, cell)| cell.path.len() == 3 && cell.path[2] == "event")
            .map(|(key, _)| key.clone())
            .expect("ledger event cell");
        let mut retracted = field;
        assert!(retracted.retract(&event_key, "event withdrawn"));
        assert!(LearningLedger::from_field(&retracted).is_err());
    }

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
