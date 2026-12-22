//! V20.3/V26.1: Authoritative `learning-ledger.rheom` mirror and replay bridge
//! for `FormActivity` (`Latent` / `Active` / `Quiescent`).
//!
//! Bohm & Hiley (§15.3): `shape-staging.rheom` is a disposable projection;
//! `learning-ledger.rheom` is the single implicate history. V26.1 records
//! incremental `FieldEvent`s per changed staging record instead of persisting
//! the whole `StagingPool` blob; replay folds the events through
//! `rheo_reason::field::Field::replay`.

use crate::ledger::{self, LearningEvent};
use crate::privacy::{
    self, BlindedCandidate, CorroborationChannel, FormActivity, StagingPool, StagingRecord,
};
use rheo_reason::complex::Tier;
use rheo_reason::field::{Cell, CellSpan, Field, FieldEvent, Polarity, Scope, Support};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

pub const HOLON_FIELD_MODEL: &str = "holon-field";

const PARTY_PREFIX: &str = "party:";
const COUNTEREXAMPLE_PREFIX: &str = "counterexample:";
const CHANNEL_PREFIX: &str = "channel:";

fn channel_code(channel: CorroborationChannel) -> &'static str {
    match channel {
        CorroborationChannel::SecondParty => "second_party",
        CorroborationChannel::DocCodeMatch => "doc_code_match",
        CorroborationChannel::InternalCoherence => "internal_coherence",
        CorroborationChannel::OracleGreen => "oracle_green",
    }
}

fn channel_from_code(code: &str) -> Option<CorroborationChannel> {
    match code {
        "second_party" => Some(CorroborationChannel::SecondParty),
        "doc_code_match" => Some(CorroborationChannel::DocCodeMatch),
        "internal_coherence" => Some(CorroborationChannel::InternalCoherence),
        "oracle_green" => Some(CorroborationChannel::OracleGreen),
        _ => None,
    }
}

fn cell_to_json(cell: &Cell) -> Value {
    json!({
        "path": &cell.path,
        "label": &cell.label,
        "contact": cell.contact,
        "polarity": cell.polarity.code(),
        "tier": cell.tier.label(),
        "scope": {
            "context": &cell.scope.context,
            "guards": &cell.scope.guards,
            "exclusions": &cell.scope.exclusions,
            "falsifier": &cell.scope.falsifier,
        },
        "support": {
            "spans": cell.support.spans.iter().map(|span| json!({
                "source": &span.source,
                "line": span.line,
            })).collect::<Vec<_>>(),
            "premises": &cell.support.premises,
            "laws": cell.support.laws.iter().collect::<Vec<_>>(),
        },
    })
}

fn cell_from_json(value: &Value) -> Result<Cell, String> {
    let path: Vec<String> = serde_json::from_value(
        value
            .get("path")
            .cloned()
            .ok_or_else(|| "holon field: cell path missing".to_string())?,
    )
    .map_err(|error| format!("holon field: cell path: {error}"))?;
    let label = value
        .get("label")
        .and_then(Value::as_str)
        .ok_or_else(|| "holon field: cell label missing".to_string())?
        .to_string();
    let contact = value
        .get("contact")
        .and_then(Value::as_bool)
        .ok_or_else(|| "holon field: cell contact missing".to_string())?;
    let polarity = match value.get("polarity").and_then(Value::as_str) {
        Some("positive") => Polarity::Positive,
        Some("negative") => Polarity::Negative,
        _ => return Err("holon field: cell polarity invalid".to_string()),
    };
    let tier = value
        .get("tier")
        .and_then(Value::as_str)
        .and_then(Tier::from_label)
        .ok_or_else(|| "holon field: cell tier invalid".to_string())?;
    let scope_value = value
        .get("scope")
        .ok_or_else(|| "holon field: cell scope missing".to_string())?;
    let scope = Scope {
        context: serde_json::from_value(
            scope_value
                .get("context")
                .cloned()
                .unwrap_or_else(|| json!([])),
        )
        .map_err(|error| format!("holon field: scope context: {error}"))?,
        guards: serde_json::from_value(
            scope_value
                .get("guards")
                .cloned()
                .unwrap_or_else(|| json!([])),
        )
        .map_err(|error| format!("holon field: scope guards: {error}"))?,
        exclusions: serde_json::from_value(
            scope_value
                .get("exclusions")
                .cloned()
                .unwrap_or_else(|| json!([])),
        )
        .map_err(|error| format!("holon field: scope exclusions: {error}"))?,
        falsifier: scope_value
            .get("falsifier")
            .and_then(Value::as_str)
            .map(str::to_string),
    };
    let support_value = value
        .get("support")
        .ok_or_else(|| "holon field: cell support missing".to_string())?;
    let spans: Vec<CellSpan> = support_value
        .get("spans")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    let source = item
                        .get("source")
                        .and_then(Value::as_str)
                        .ok_or_else(|| "holon field: span source missing".to_string())?;
                    let line = item.get("line").and_then(Value::as_u64).unwrap_or(0) as usize;
                    Ok(CellSpan::new(source, line))
                })
                .collect::<Result<Vec<_>, String>>()
        })
        .transpose()?
        .unwrap_or_default();
    let premises: Vec<String> = serde_json::from_value(
        support_value
            .get("premises")
            .cloned()
            .unwrap_or_else(|| json!([])),
    )
    .map_err(|error| format!("holon field: support premises: {error}"))?;
    let laws: Vec<String> = serde_json::from_value(
        support_value
            .get("laws")
            .cloned()
            .unwrap_or_else(|| json!([])),
    )
    .map_err(|error| format!("holon field: support laws: {error}"))?;
    Ok(Cell {
        path,
        label,
        contact,
        polarity,
        tier,
        scope,
        support: Support {
            spans,
            premises,
            laws: laws.into_iter().collect(),
        },
    })
}

/// Encode one `FieldEvent` into the ledger's privacy-safe JSON payload.
pub fn field_event_to_json(event: &FieldEvent) -> Value {
    match event {
        FieldEvent::Observe { cell } => json!({
            "kind": "observe",
            "cell": cell_to_json(cell),
        }),
        FieldEvent::Admit { cell, law } => json!({
            "kind": "admit",
            "law": law,
            "cell": cell_to_json(cell),
        }),
        FieldEvent::Enfold {
            law,
            premises,
            cell,
        } => json!({
            "kind": "enfold",
            "law": law,
            "premises": premises,
            "cell": cell_to_json(cell),
        }),
        FieldEvent::Retract { cell, reason } => json!({
            "kind": "retract",
            "cell": cell,
            "reason": reason,
        }),
    }
}

/// Decode one ledger `Field` payload back to the engine `FieldEvent`.
pub fn decode_holon_field_event(value: &Value) -> Result<FieldEvent, String> {
    let kind = value
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| "holon field: event kind missing".to_string())?;
    let cell_value = value
        .get("cell")
        .ok_or_else(|| "holon field: event cell missing".to_string())?;
    match kind {
        "observe" => Ok(FieldEvent::Observe {
            cell: cell_from_json(cell_value)?,
        }),
        "admit" => Ok(FieldEvent::Admit {
            cell: cell_from_json(cell_value)?,
            law: value
                .get("law")
                .and_then(Value::as_str)
                .ok_or_else(|| "holon field: admit law missing".to_string())?
                .to_string(),
        }),
        "enfold" => Ok(FieldEvent::Enfold {
            cell: cell_from_json(cell_value)?,
            law: value
                .get("law")
                .and_then(Value::as_str)
                .ok_or_else(|| "holon field: enfold law missing".to_string())?
                .to_string(),
            premises: serde_json::from_value(
                value.get("premises").cloned().unwrap_or_else(|| json!([])),
            )
            .map_err(|error| format!("holon field: enfold premises: {error}"))?,
        }),
        "retract" => Ok(FieldEvent::Retract {
            cell: cell_value
                .as_str()
                .ok_or_else(|| "holon field: retract cell missing".to_string())?
                .to_string(),
            reason: value
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("retract")
                .to_string(),
        }),
        other => Err(format!("holon field: unknown event kind `{other}`")),
    }
}

fn staging_record_cell(record: &StagingRecord) -> Cell {
    let candidate_value = serde_json::to_value(&record.candidate).unwrap_or(Value::Null);
    let label = crate::learn::canonical_json(&candidate_value);
    let mut cell = Cell::new(
        vec![
            "holon".to_string(),
            "form".to_string(),
            record.candidate.kind.clone(),
            record.candidate.signature(),
        ],
        label,
    );
    let mut support = Support::default();
    for source in &record.source_refs {
        support.spans.push(CellSpan::new(source.clone(), 0));
    }
    for party in &record.parties {
        support.premises.push(format!("{PARTY_PREFIX}{party}"));
    }
    for counterexample in &record.counterexamples {
        support
            .premises
            .push(format!("{COUNTEREXAMPLE_PREFIX}{counterexample}"));
    }
    for channel in &record.channels {
        support
            .laws
            .insert(format!("{CHANNEL_PREFIX}{}", channel_code(*channel)));
    }
    cell.support = support;
    cell
}

fn record_from_cell(cell: &Cell) -> Result<StagingRecord, String> {
    let candidate: BlindedCandidate = serde_json::from_str(&cell.label)
        .map_err(|error| format!("holon field: candidate decode: {error}"))?;
    let mut parties = BTreeSet::new();
    let mut counterexamples = Vec::new();
    for premise in &cell.support.premises {
        if let Some(party) = premise.strip_prefix(PARTY_PREFIX) {
            parties.insert(party.to_string());
        } else if let Some(counterexample) = premise.strip_prefix(COUNTEREXAMPLE_PREFIX) {
            counterexamples.push(counterexample.to_string());
        }
    }
    let mut channels = BTreeSet::new();
    for law in &cell.support.laws {
        if let Some(code) = law.strip_prefix(CHANNEL_PREFIX)
            && let Some(channel) = channel_from_code(code)
        {
            channels.insert(channel);
        }
    }
    let source_refs: BTreeSet<String> = cell
        .support
        .spans
        .iter()
        .map(|span| span.source.clone())
        .collect();
    let mut record = StagingRecord {
        candidate,
        parties,
        activity: FormActivity::Latent,
        channels,
        counterexamples,
        source_refs,
    };
    record.recompute_activity();
    Ok(record)
}

fn ledger_field_events(led: &ledger::LearningLedger) -> Result<Vec<FieldEvent>, String> {
    led.events
        .iter()
        .filter_map(|record| match &record.event {
            LearningEvent::Field { event } => Some(decode_holon_field_event(event)),
            _ => None,
        })
        .collect()
}

/// Append incremental privacy-safe `FieldEvent`s for each changed staging
/// record into `learning-ledger.rheom` (idempotent by replay digest — no
/// duplicate events).
pub fn sync_field_to_ledger(model_dir: &Path) -> Result<bool, String> {
    let pool = privacy::load_staging(model_dir)?;
    let loaded = ledger::load(model_dir)?;
    let had_ledger = loaded.is_some();
    let mut led = loaded.unwrap_or_default();
    let mut current = Field::replay(&ledger_field_events(&led)?);
    let mut additions = Vec::new();
    for record in &pool.records {
        let cell = staging_record_cell(record);
        let before = current.digest();
        current.observe(cell.clone());
        if current.digest() != before {
            additions.push(FieldEvent::Observe { cell });
        }
    }
    if additions.is_empty() {
        if !had_ledger {
            ledger::save_verified(model_dir, &led)?;
            return Ok(true);
        }
        return Ok(false);
    }
    for event in additions {
        led.append(LearningEvent::Field {
            event: field_event_to_json(&event),
        });
    }
    ledger::save_verified(model_dir, &led)?;
    Ok(true)
}

/// Rebuild `shape-staging.rheom` deterministically by folding incremental
/// `Field` events through `Field::replay`. Falls back to the legacy latest
/// `holon-field` projection for pre-V26 ledgers.
pub fn replay_field_from_ledger(model_dir: &Path) -> Result<Option<StagingPool>, String> {
    let Some(led) = ledger::load(model_dir)? else {
        return Ok(None);
    };
    let field_events = ledger_field_events(&led)?;
    if !field_events.is_empty() {
        let field = Field::replay(&field_events);
        let mut records = Vec::new();
        for (_, cell) in field.cells() {
            records.push(record_from_cell(cell)?);
        }
        records.sort_by(|left, right| {
            let left_value = serde_json::to_value(&left.candidate).unwrap_or(Value::Null);
            let right_value = serde_json::to_value(&right.candidate).unwrap_or(Value::Null);
            left.candidate
                .signature()
                .cmp(&right.candidate.signature())
                .then_with(|| {
                    crate::learn::canonical_json(&left_value)
                        .cmp(&crate::learn::canonical_json(&right_value))
                })
        });
        let pool = StagingPool {
            semantics: "rheo-staging/v1".to_string(),
            records,
        };
        privacy::save_staging(model_dir, &pool)?;
        return Ok(Some(pool));
    }
    let Some(projection) = led
        .events
        .iter()
        .rev()
        .find_map(|record| match &record.event {
            LearningEvent::Projection {
                model, projection, ..
            } if model == HOLON_FIELD_MODEL => Some(projection),
            _ => None,
        })
    else {
        return Ok(None);
    };
    let mut pool: StagingPool =
        serde_json::from_value(projection.clone()).map_err(|error| error.to_string())?;
    for rec in &mut pool.records {
        rec.recompute_activity();
    }
    privacy::save_staging(model_dir, &pool)?;
    Ok(Some(pool))
}

/// Rebuild `shape-staging.rheom` only if it is missing on disk, treating
/// the staging file as a truly disposable cache backed by `learning-ledger.rheom`.
pub fn replay_if_missing(model_dir: &Path) -> Result<bool, String> {
    if model_dir.join("shape-staging.rheom").exists() {
        return Ok(false);
    }
    Ok(replay_field_from_ledger(model_dir)?.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::holon_router::enfold_source;

    #[test]
    fn v20_3_deletes_staging_and_replays_identically_from_ledger() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-v20-ledger-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        enfold_source(
            &dir,
            "library",
            "library:guide.md",
            "prose",
            "Keep Observed separate from Inferred. Use temp and rename for atomic writes.",
        )
        .unwrap();
        enfold_source(
            &dir,
            "alice_secret",
            "src/private.rs",
            "code",
            "fn save(p: &Path) -> Result<(), String> { let tmp = p.with_extension(\"tmp\"); fs::rename(tmp, p)?; Ok(()) }",
        )
        .unwrap();
        let before = privacy::field_counts(&dir).unwrap();
        assert!(sync_field_to_ledger(&dir).unwrap());
        assert!(
            !sync_field_to_ledger(&dir).unwrap(),
            "idempotent second sync"
        );

        // Verify zero private leak in ledger field events.
        let raw_ledger = std::fs::read_to_string(dir.join("learning-ledger.rheom")).unwrap();
        assert!(!raw_ledger.contains("alice_secret"));
        assert!(!raw_ledger.contains("src/private.rs"));
        assert!(raw_ledger.contains("library:guide.md"));
        let ledger = ledger::load(&dir).unwrap().unwrap();
        assert!(
            ledger
                .events
                .iter()
                .any(|record| matches!(record.event, LearningEvent::Field { .. })),
            "V26.1 ledger uses incremental field events"
        );
        assert!(
            !ledger.events.iter().any(|record| matches!(
                &record.event,
                LearningEvent::Projection { model, .. } if model == HOLON_FIELD_MODEL
            )),
            "V26.1 ledger no longer stores the holon pool blob"
        );

        // Delete disposable staging cache and replay identically from ledger.
        std::fs::remove_file(dir.join("shape-staging.rheom")).unwrap();
        let replayed = replay_field_from_ledger(&dir).unwrap().expect("replayed");
        assert!(!replayed.records.is_empty());
        let after = privacy::field_counts(&dir).unwrap();
        assert_eq!(before, after);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v26_1_second_source_appends_only_changed_field_events() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-v26-field-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        enfold_source(
            &dir,
            "library",
            "library:one.md",
            "prose",
            "Keep Observed separate from Inferred.",
        )
        .unwrap();
        assert!(sync_field_to_ledger(&dir).unwrap());
        let first_events = ledger::load(&dir)
            .unwrap()
            .unwrap()
            .events
            .iter()
            .filter(|record| matches!(record.event, LearningEvent::Field { .. }))
            .count();
        assert!(first_events > 0);
        let pool_before = privacy::load_staging(&dir).unwrap();
        let field_before = Field::replay(
            &pool_before
                .records
                .iter()
                .map(staging_record_cell)
                .map(|cell| FieldEvent::Observe { cell })
                .collect::<Vec<_>>(),
        );

        // Add one new record directly and sync: only the changed record emits an event.
        let added = BlindedCandidate {
            kind: "induced_code_form".to_string(),
            pattern: serde_json::json!({"shape": "retry_loop", "source_kind": "code"}),
            tags: std::collections::BTreeSet::from(["retry".to_string()]),
        };
        privacy::enfold_form_with_origin(&dir, "library", &added, None, "library:two.md").unwrap();
        assert!(sync_field_to_ledger(&dir).unwrap());
        let led = ledger::load(&dir).unwrap().unwrap();
        let field_events: Vec<FieldEvent> = led
            .events
            .iter()
            .filter_map(|record| match &record.event {
                LearningEvent::Field { event } => Some(decode_holon_field_event(event).unwrap()),
                _ => None,
            })
            .collect();
        assert!(field_events.len() > first_events);
        let replayed = Field::replay(&field_events);
        let pool_after = privacy::load_staging(&dir).unwrap();
        assert!(pool_after.records.len() > pool_before.records.len());
        assert_ne!(field_before.digest(), replayed.digest());

        // Replay from ledger equals the live staging projection.
        std::fs::remove_file(dir.join("shape-staging.rheom")).unwrap();
        let recovered = replay_field_from_ledger(&dir).unwrap().expect("replayed");
        assert_eq!(recovered.records.len(), pool_after.records.len());
        assert_eq!(privacy::field_counts(&dir).unwrap(), {
            let mut latent = 0;
            let mut active = 0;
            let mut quiescent = 0;
            for mut record in pool_after.records {
                record.recompute_activity();
                match record.activity {
                    FormActivity::Latent => latent += 1,
                    FormActivity::Active => active += 1,
                    FormActivity::Quiescent => quiescent += 1,
                }
            }
            (latent, active, quiescent)
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
