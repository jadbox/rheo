//! V20.3: Authoritative `learning-ledger.rheom` mirror and replay bridge for
//! `FormActivity` (`Latent` / `Active` / `Quiescent`).
//!
//! Bohm & Hiley (§15.3): `shape-staging.rheom` is a disposable projection;
//! `learning-ledger.rheom` is the single implicate history. Deleting
//! `shape-staging.rheom` and replaying rebuilds the exact same field.

use crate::ledger::{self, LearningEvent};
use crate::privacy::{self, StagingPool};
use std::path::Path;

pub const HOLON_FIELD_MODEL: &str = "holon-field";

/// Append a privacy-safe projection snapshot of `shape-staging.rheom` into
/// `learning-ledger.rheom` (idempotent by digest — no duplicate events).
pub fn sync_field_to_ledger(model_dir: &Path) -> Result<bool, String> {
    let pool = privacy::load_staging(model_dir)?;
    let projection = serde_json::to_value(&pool).map_err(|error| error.to_string())?;
    let digest = crate::learn::short_digest(&projection.to_string());
    let mut led = ledger::load(model_dir)?.unwrap_or_default();
    let already_latest = led
        .events
        .iter()
        .rev()
        .find_map(|record| match &record.event {
            LearningEvent::Projection {
                model, model_id, ..
            } if model == HOLON_FIELD_MODEL => Some(model_id.as_str()),
            _ => None,
        });
    if already_latest == Some(digest.as_str()) {
        return Ok(false);
    }
    led.append(LearningEvent::Projection {
        model: HOLON_FIELD_MODEL.to_string(),
        model_id: digest,
        projection,
    });
    ledger::save_verified(model_dir, &led)?;
    Ok(true)
}

/// Rebuild `shape-staging.rheom` deterministically from the latest
/// `holon-field` projection stored in `learning-ledger.rheom`.
pub fn replay_field_from_ledger(model_dir: &Path) -> Result<Option<StagingPool>, String> {
    let Some(led) = ledger::load(model_dir)? else {
        return Ok(None);
    };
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

        // Verify zero private leak in ledger projection.
        let raw_ledger = std::fs::read_to_string(dir.join("learning-ledger.rheom")).unwrap();
        assert!(!raw_ledger.contains("alice_secret"));
        assert!(!raw_ledger.contains("src/private.rs"));
        assert!(raw_ledger.contains("library:guide.md"));

        // Delete disposable staging cache and replay identically from ledger.
        std::fs::remove_file(dir.join("shape-staging.rheom")).unwrap();
        let replayed = replay_field_from_ledger(&dir).unwrap().expect("replayed");
        assert!(!replayed.records.is_empty());
        let after = privacy::field_counts(&dir).unwrap();
        assert_eq!(before, after);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
