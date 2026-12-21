//! Epistemic privacy membrane for shared learning artifacts.
//!
//! Private prompts, paths, symbols and one-party episodes never enter shared
//! models or the learning ledger. Only allowlisted surface cues, blind HMAC
//! source references, hashed query keys, blinded structural candidates, and
//! k >= 2 corroborated shapes may cross into the shared plane.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Which party may read a record or derived form.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Shared structural wisdom, queryable by any party.
    #[default]
    Shared,
    /// Verified public corpus (CC BY / public domain) or built-in policy.
    Public,
    /// Strictly local to one party/session; never admissible to shared stores.
    Session { party: String },
}

impl Scope {
    pub fn session(party: impl Into<String>) -> Self {
        Self::Session {
            party: party.into(),
        }
    }

    pub fn is_session(&self) -> bool {
        matches!(self, Self::Session { .. })
    }
}

/// Local secret salt kept outside shared model artifacts and git.
pub fn local_salt() -> String {
    static SALT: OnceLock<String> = OnceLock::new();
    SALT.get_or_init(|| {
        if let Ok(value) = std::env::var("RHEO_PRIVACY_SALT")
            && !value.trim().is_empty()
        {
            return value.trim().to_string();
        }
        let path = salt_path();
        if let Ok(text) = fs::read_to_string(&path) {
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        let salt = random_salt();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = fs::OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&path)
        {
            let _ = write!(file, "{salt}\n");
        }
        salt
    })
    .clone()
}

fn salt_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from(".config"));
    base.join("rheo-llm").join("privacy.salt")
}

fn random_salt() -> String {
    let mut bytes = [0u8; 32];
    if let Ok(mut file) = fs::File::open("/dev/urandom")
        && file.read_exact(&mut bytes).is_ok()
    {
        return hex(&bytes);
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    hex(&sha256(
        format!("rheo-salt:{}-{now}", std::process::id()).as_bytes(),
    ))
}

pub fn hmac_sha256_hex(key: &str, message: &str) -> String {
    let mut block = [0u8; 64];
    let key_bytes = key.as_bytes();
    if key_bytes.len() > 64 {
        let hashed = sha256(key_bytes);
        block[..32].copy_from_slice(&hashed);
    } else {
        block[..key_bytes.len()].copy_from_slice(key_bytes);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= block[i];
        opad[i] ^= block[i];
    }
    let mut inner = Vec::with_capacity(64 + message.len());
    inner.extend_from_slice(&ipad);
    inner.extend_from_slice(message.as_bytes());
    let inner_hash = sha256(&inner);
    let mut outer = Vec::with_capacity(64 + 32);
    outer.extend_from_slice(&opad);
    outer.extend_from_slice(&inner_hash);
    hex(&sha256(&outer))
}

pub fn blind_party(party: &str) -> String {
    hmac_sha256_hex(&local_salt(), &format!("party|{}", party.trim()))
}

pub fn is_public_source(source: &str) -> bool {
    source.starts_with("library:") || source.starts_with("public:")
}

/// Canonical source reference for shared provenance. Public library keys stay
/// canonical `library:*` identifiers; private path-bearing sources become
/// keyed HMAC digests that cannot be reversed without the local salt.
pub fn source_ref(kind: &str, key: &str) -> String {
    let key = key.trim();
    if is_public_source(key) {
        return key.to_string();
    }
    let private_path = key.starts_with("usage:")
        || key.contains('/')
        || key.contains('\\')
        || key.starts_with('/')
        || key.starts_with("~/");
    if private_path {
        format!(
            "blind:{}",
            hmac_sha256_hex(&local_salt(), &format!("{kind}|{key}"))
        )
    } else {
        key.to_string()
    }
}

pub fn source_ref_with_salt(salt: &str, kind: &str, key: &str) -> String {
    let key = key.trim();
    if is_public_source(key) {
        return key.to_string();
    }
    format!(
        "blind:{}",
        hmac_sha256_hex(salt, &format!("{kind}|{key}"))
    )
}

pub fn is_hashed_query_key(key: &str) -> bool {
    key.strip_prefix("query:").is_some_and(|rest| {
        rest.len() == 16 && rest.chars().all(|ch| ch.is_ascii_hexdigit())
    })
}

/// Hash-only key for a prompt: identical normalized prompts replay to one key
/// without storing the prompt text.
pub fn query_key_for(prompt: &str) -> String {
    let normalized = crate::finding::question_key(prompt);
    format!("query:{}", crate::learn::short_digest(&normalized))
}

pub fn hash_existing_query_key(key: &str) -> String {
    let key = key.trim();
    if is_hashed_query_key(key) {
        return key.to_string();
    }
    let raw = key.strip_prefix("query:").unwrap_or(key);
    format!("query:{}", crate::learn::short_digest(raw.trim()))
}

/// Abstract failure signature: never retains query tokens.
pub fn abstract_gap_signature(reason: &str) -> String {
    let reason = reason.trim().to_ascii_lowercase();
    let label = match reason.as_str() {
        "model_unmatched" | "model_not_loaded" => "missing_definition",
        "unparsed" | "unparsed_clause" => "unparsed_clause",
        "missing_link" | "unknown_missing_link" => "missing_link",
        "ambiguous_match" => "ambiguous_reference",
        "compile_red" => "compile_red",
        _ if reason.contains("parse") => "unparsed_clause",
        _ if reason.contains("match") || reason.contains("model") => "missing_definition",
        _ if reason.contains("link") => "missing_link",
        _ => "unclassified_gap",
    };
    label.to_string()
}

/// Surface allowlist: schema/grammar cues and generic codegen vocabulary only.
pub fn is_public_surface(surface: &str) -> bool {
    let normalized = normalize_surface(surface);
    if normalized.is_empty() {
        return false;
    }
    let mut allowed: BTreeSet<String> = crate::form_blocks::PLAN_VOCABULARY
        .iter()
        .map(|token| normalize_surface(token))
        .collect();
    for spec in rheo_core::shape_schema::SHAPE_SPECS.iter() {
        for (_, cue) in spec.surface_cues {
            allowed.insert(normalize_surface(cue));
        }
    }
    for cue in crate::program::RUST_EFFECT_CUES.iter() {
        allowed.insert(normalize_surface(cue.surface));
    }
    allowed.insert("prose:role_sequence".to_string());
    if allowed.contains(&normalized) {
        return true;
    }
    let language_tag = surface.split_once(':').is_some_and(|(language, kind)| {
        matches!(
            language,
            "rust" | "typescript" | "javascript" | "python" | "go" | "bash" | "wgsl"
        ) && matches!(kind, "manual_loop" | "event_callback")
    });
    language_tag
}

fn normalize_surface(surface: &str) -> String {
    surface
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

/// Reject raw private paths in shared provenance/observation sources.
pub fn verify_source_privacy(source: &str) -> Result<(), String> {
    if source.trim().is_empty() {
        return Err("privacy: empty source reference".to_string());
    }
    if is_public_source(source) {
        return Ok(());
    }
    let private_path = source.contains('/')
        || source.contains('\\')
        || source.starts_with("/")
        || source.starts_with("~/");
    if private_path {
        return Err(format!(
            "privacy: private source `{source}` must be blind-hashed before shared storage"
        ));
    }
    Ok(())
}

/// Scrub or reject a shared artifact. Kept separate from `verify_privacy` so
/// migrations can report every class.
pub fn verify_surface_privacy(surface: &str) -> Result<(), String> {
    if !is_public_surface(surface) {
        return Err(format!(
            "privacy: surface `{surface}` is not in the public allowlist"
        ));
    }
    Ok(())
}

pub fn verify_scope(scope: &Scope) -> Result<(), String> {
    if scope.is_session() {
        return Err("privacy: session-scoped record cannot enter shared store".to_string());
    }
    Ok(())
}

// ---- SHA-256 / HMAC -------------------------------------------------------

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

// ---- Shared-store migration -------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScrubReport {
    pub surfaces_dropped: usize,
    pub sources_blinded: usize,
    pub queries_hashed: usize,
    pub unresolved_scrubbed: usize,
    pub projections_updated: usize,
    pub events_rebuilt: usize,
    pub manifest_remapped: usize,
    pub model_id: Option<String>,
}

fn scrub_shape_value(value: &mut Value, report: &mut ScrubReport) -> Result<(), String> {
    let mut model: crate::model::ShapeModel =
        serde_json::from_value(value.clone()).map_err(|error| format!("shape scrub: {error}"))?;
    for shape in &mut model.shapes {
        for prov in &mut shape.provenance {
            let sanitized = source_ref(&prov.kind, &prov.source);
            if sanitized != prov.source {
                prov.source = sanitized;
                report.sources_blinded += 1;
            }
        }
    }
    let before = model.surface_bindings.len();
    model.surface_bindings.retain(|binding| {
        binding
            .get("surface")
            .and_then(Value::as_str)
            .is_some_and(is_public_surface)
    });
    report.surfaces_dropped += before.saturating_sub(model.surface_bindings.len());
    for section in &mut model.sections {
        let sanitized = source_ref(&section.kind, &section.source);
        if sanitized != section.source {
            section.source = sanitized;
            report.sources_blinded += 1;
        }
    }
    model.model_id = model.compute_id();
    report.model_id = Some(model.model_id.clone());
    model.verify()?;
    *value = serde_json::to_value(&model).map_err(|error| error.to_string())?;
    Ok(())
}

fn scrub_event(event: &mut crate::ledger::LearningEvent, report: &mut ScrubReport) -> Result<(), String> {
    use crate::ledger::LearningEvent;
    match event {
        LearningEvent::Query { participation } => {
            let key = hash_existing_query_key(&participation.query_key);
            if key != participation.query_key {
                participation.query_key = key;
                report.queries_hashed += 1;
            }
        }
        LearningEvent::Unresolved {
            query_key,
            tokens,
            reason,
            ..
        } => {
            let key = hash_existing_query_key(query_key);
            if key != *query_key {
                *query_key = key;
                report.unresolved_scrubbed += 1;
            }
            let gap = format!("gap:{}", abstract_gap_signature(reason));
            if *tokens != vec![gap.clone()] {
                *tokens = vec![gap];
                report.unresolved_scrubbed += 1;
            }
        }
        LearningEvent::Observe { observe } => {
            let source = source_ref("observe", &observe.source);
            if source != observe.source {
                observe.source = source;
                report.sources_blinded += 1;
            }
        }
        LearningEvent::Distinction { distinction } => {
            let source = source_ref("observe", &distinction.source);
            if source != distinction.source {
                distinction.source = source;
                report.sources_blinded += 1;
            }
        }
        LearningEvent::Projection {
            model,
            model_id,
            projection,
        } if model == "shape-model" => {
            scrub_shape_value(projection, report)?;
            if let Some(new_id) = projection.get("model_id").and_then(Value::as_str)
                && new_id != model_id
            {
                *model_id = new_id.to_string();
                report.projections_updated += 1;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Scrub an existing local model directory in place: hash raw query keys,
/// replace unresolved tokens with abstract gap signatures, blind private
/// provenance paths, drop non-allowlisted surface bindings, and re-chain the
/// learning ledger so every projection matches the sanitized model.
pub fn scrub_model_dir(dir: &Path) -> Result<ScrubReport, String> {
    let mut report = ScrubReport::default();
    let shape_path = dir.join(crate::model::MODEL_FILE);
    let mut model_id: Option<String> = None;
    if shape_path.exists() {
        let text = fs::read_to_string(&shape_path)
            .map_err(|error| format!("{}: {error}", shape_path.display()))?;
        let mut value: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        scrub_shape_value(&mut value, &mut report)?;
        let model: crate::model::ShapeModel =
            serde_json::from_value(value).map_err(|error| error.to_string())?;
        model_id = Some(model.model_id.clone());
        let body = crate::learn::json_body(&model)?;
        crate::learn::atomic_save(dir, crate::model::MODEL_FILE, &body)?;
    }
    let manifest_path = dir.join(crate::model::MANIFEST_FILE);
    if manifest_path.exists() {
        let text = fs::read_to_string(&manifest_path)
            .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
        let mut manifest: crate::model::ShapeManifest =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let old_sources = std::mem::take(&mut manifest.sources);
        for (key, mut row) in old_sources {
            let blind_key = source_ref("observe", &key);
            if blind_key != key {
                report.manifest_remapped += 1;
            }
            if row.path.contains('/') || row.path.contains('\\') {
                row.path = blind_key.clone();
                report.sources_blinded += 1;
            }
            manifest.sources.insert(blind_key, row);
        }
        if let Some(id) = &model_id {
            manifest.model_id = id.clone();
        }
        manifest.verify()?;
        let body = crate::learn::json_body(&manifest)?;
        crate::learn::atomic_save(dir, crate::model::MANIFEST_FILE, &body)?;
    }
    let ledger_file = crate::ledger::ledger_path(dir);
    if ledger_file.exists() {
        let text = fs::read_to_string(&ledger_file)
            .map_err(|error| format!("{}: {error}", ledger_file.display()))?;
        let old: crate::ledger::LearningLedger =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let mut events = Vec::with_capacity(old.events.len());
        for record in &old.events {
            let mut event = record.event.clone();
            scrub_event(&mut event, &mut report)?;
            events.push(event);
            report.events_rebuilt += 1;
        }
        let mut rebuilt = crate::ledger::LearningLedger::default();
        rebuilt.append_many(events)?;
        rebuilt.verify()?;
        let body = crate::learn::json_body(&rebuilt)?;
        crate::learn::atomic_save(dir, crate::ledger::LEDGER_FILE, &body)?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_and_hmac_match_known_vectors() {
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hmac_sha256_hex("key", "The quick brown fox jumps over the lazy dog"),
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
        );
    }

    #[test]
    fn private_paths_blind_stably_and_public_library_stays_canonical() {
        let first = source_ref_with_salt("salt", "code", "/private/acme/auth.rs");
        let second = source_ref_with_salt("salt", "code", "/private/acme/auth.rs");
        assert_eq!(first, second);
        assert!(first.starts_with("blind:"));
        assert!(!first.contains("acme") && !first.contains("auth"));
        assert_ne!(
            first,
            source_ref_with_salt("salt", "code", "/private/acme/other.rs")
        );
        assert_eq!(
            source_ref_with_salt("salt", "library", "library:book.md"),
            "library:book.md"
        );
    }

    #[test]
    fn sentinel_query_stays_out_of_hashed_key_and_signature() {
        let key = query_key_for("PROJECT_ZEPHYR_SECRET_42");
        assert!(is_hashed_query_key(&key), "{key}");
        assert!(!key.contains("ZEPHYR"));
        let signature = abstract_gap_signature("model_unmatched");
        assert_eq!(signature, "missing_definition");
    }

    #[test]
    fn public_surface_allowlist_accepts_connectives_and_rejects_private_symbols() {
        assert!(is_public_surface("therefore"));
        assert!(is_public_surface("fn"));
        assert!(is_public_surface("="));
        assert!(is_public_surface("parse"));
        assert!(!is_public_surface("AcmeSecretVault"));
        assert!(!is_public_surface("unlock_token"));
    }

    #[test]
    fn scrub_model_dir_removes_every_leak_class_and_rechains_the_ledger() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-privacy-scrub-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut model = crate::model::ShapeModel::empty();
        let mut shape = crate::model::ShapeRecord::new(
            "claim",
            Default::default(),
            serde_json::json!({"form": "claim"}),
            vec![crate::model::ShapeProvenance {
                source: "/private/acme/auth.rs".to_string(),
                source_hash: "h".to_string(),
                kind: "code".to_string(),
                locator: "line:1".to_string(),
            }],
        );
        shape.id = shape.compute_id();
        model.upsert(shape);
        model.normalize();
        model.model_id = model.compute_id();
        model.surface_bindings.push(serde_json::json!({
            "shape": model.shapes[0].id,
            "role": "token",
            "surface": "AcmeSecretVault",
            "source_hash": "h"
        }));
        model.model_id = model.compute_id();
        fs::write(
            dir.join(crate::model::MODEL_FILE),
            serde_json::to_string_pretty(&model).unwrap(),
        )
        .unwrap();
        let mut manifest = crate::model::ShapeManifest::default();
        manifest.model_id = model.model_id.clone();
        manifest.sources.insert(
            "dir:/private/acme/auth.rs".to_string(),
            crate::model::TrainedSource {
                path: "/private/acme/auth.rs".to_string(),
                hash: "h".to_string(),
                kind: "code".to_string(),
                extractor: crate::model::MODEL_EXTRACTOR.to_string(),
                shapes: 1,
                ledger_event: None,
            },
        );
        fs::write(
            dir.join(crate::model::MANIFEST_FILE),
            serde_json::to_string_pretty(&manifest).unwrap(),
        )
        .unwrap();
        let mut ledger = crate::ledger::LearningLedger::default();
        ledger.append(crate::ledger::LearningEvent::Query {
            participation: crate::ledger::QueryParticipation::from_participation(
                "query:PROJECT_ZEPHYR_SECRET_42",
                &rheo_reason::form_spec::FormParticipation {
                    active: vec!["claim".to_string()],
                    ..Default::default()
                },
                None,
            ),
        });
        ledger.append(crate::ledger::LearningEvent::Unresolved {
            query_key: "PROJECT_ZEPHYR_SECRET_42".to_string(),
            tokens: vec!["ZEPHYR".to_string(), "SECRET".to_string()],
            reason: "model_unmatched".to_string(),
            model_id: "model_probe".to_string(),
        });
        ledger.append(crate::ledger::LearningEvent::Projection {
            model: "shape-model".to_string(),
            model_id: model.model_id.clone(),
            projection: serde_json::to_value(&model).unwrap(),
        });
        fs::write(
            crate::ledger::ledger_path(&dir),
            serde_json::to_string_pretty(&ledger).unwrap(),
        )
        .unwrap();

        assert!(crate::model::load(&dir).is_err());
        let report = scrub_model_dir(&dir).expect("scrub");
        assert!(report.surfaces_dropped >= 1, "{report:?}");
        assert!(report.sources_blinded >= 1, "{report:?}");
        assert!(report.queries_hashed >= 1, "{report:?}");
        assert!(report.unresolved_scrubbed >= 1, "{report:?}");
        assert!(report.events_rebuilt == 3, "{report:?}");
        let scrubbed = crate::model::load(&dir).unwrap().unwrap();
        scrubbed.verify().unwrap();
        assert!(scrubbed.surface_bindings.is_empty());
        assert!(
            scrubbed.shapes[0].provenance[0]
                .source
                .starts_with("blind:")
        );
        let manifest = crate::model::load_manifest(&dir).unwrap().unwrap();
        assert!(manifest.sources.keys().all(|key| key.starts_with("blind:")));
        let ledger = crate::ledger::load(&dir).unwrap().unwrap();
        ledger.verify().unwrap();
        for file in [
            crate::model::MODEL_FILE,
            crate::model::MANIFEST_FILE,
            crate::ledger::LEDGER_FILE,
        ] {
            let text = fs::read_to_string(dir.join(file)).unwrap();
            for leaked in ["ZEPHYR", "SECRET_42", "AcmeSecretVault", "acme", "auth.rs"] {
                assert!(!text.contains(leaked), "{file} leaked {leaked}: {text}");
            }
        }
        let projection = ledger.fold_shape_model().unwrap().unwrap();
        assert_eq!(projection.model_id, scrubbed.model_id);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn privacy_verifiers_reject_private_paths_bad_surfaces_and_session_scope() {
        assert!(verify_source_privacy("/private/acme/auth.rs").is_err());
        assert!(verify_source_privacy("usage:/private/plan.json").is_err());
        assert!(verify_source_privacy("library:books/book.txt").is_ok());
        assert!(verify_source_privacy("blind:abc").is_ok());
        assert!(verify_surface_privacy("AcmeSecretVault").is_err());
        assert!(verify_surface_privacy("therefore").is_ok());
        assert!(verify_scope(&Scope::Shared).is_ok());
        assert!(verify_scope(&Scope::session("alice")).is_err());
    }
}
