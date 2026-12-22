//! Visibility scopes, allowlisted surface cues, blind source references,
//! hashed query keys, and privacy verification gates.

use super::crypto::{hmac_sha256_hex, local_salt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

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
    format!("blind:{}", hmac_sha256_hex(salt, &format!("{kind}|{key}")))
}

pub fn is_hashed_query_key(key: &str) -> bool {
    key.strip_prefix("query:")
        .is_some_and(|rest| rest.len() == 16 && rest.chars().all(|ch| ch.is_ascii_hexdigit()))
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
    surface.split_once(':').is_some_and(|(language, kind)| {
        matches!(
            language,
            "rust" | "typescript" | "javascript" | "python" | "go" | "bash" | "wgsl"
        ) && matches!(kind, "manual_loop" | "event_callback")
    })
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

/// Reject non-allowlisted surface cues before shared storage.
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
