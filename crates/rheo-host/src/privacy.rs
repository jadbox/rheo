//! Epistemic privacy membrane for shared learning artifacts.
//!
//! Private prompts, paths, symbols and one-party episodes never enter shared
//! models or the learning ledger. Only allowlisted surface cues, blind HMAC
//! source references, hashed query keys, blinded structural candidates, and
//! k >= 2 corroborated shapes may cross into the shared plane.

use crate::learn::canonical_json;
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
            let _ = writeln!(file, "{salt}");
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
    for offset in (0..padded.len()).step_by(64) {
        let chunk = &padded[offset..offset + 64];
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

// ---- Private episode store -------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrivateEpisode {
    pub id: String,
    pub party: String,
    pub session: String,
    pub act: String,
    #[serde(default)]
    pub raw_facts: Vec<String>,
    #[serde(default)]
    pub claims: Vec<String>,
    #[serde(default)]
    pub prompts: Vec<String>,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub symbols: Vec<String>,
    #[serde(default)]
    pub quotes: Vec<String>,
    #[serde(default)]
    pub proofs: Vec<String>,
    #[serde(default)]
    pub outcome: String,
    #[serde(default)]
    pub structure: Value,
}

/// Party-scoped, local-only episode store. Each party directory is isolated;
/// records are readable only through the matching party handle and can be
/// removed with [`PrivateStore::forget`].
#[derive(Clone, Debug)]
pub struct PrivateStore {
    dir: PathBuf,
    party: String,
}

impl PrivateStore {
    pub fn open(root: &Path, party: &str) -> Result<Self, String> {
        let base = root.join(".rheo").join("private");
        Self::open_at(&base, party)
    }

    pub fn open_at(base: &Path, party: &str) -> Result<Self, String> {
        let party = party.trim().to_string();
        if party.is_empty() {
            return Err("privacy: private store requires a party id".to_string());
        }
        let dir = base.join(blind_party(&party));
        fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        Ok(Self { dir, party })
    }

    pub fn scope(&self) -> Scope {
        Scope::session(self.party.clone())
    }

    pub fn party(&self) -> &str {
        &self.party
    }

    fn file(&self) -> PathBuf {
        self.dir.join("episodes.json")
    }

    pub fn load(&self) -> Result<Vec<PrivateEpisode>, String> {
        let path = self.file();
        if !path.exists() {
            return Ok(Vec::new());
        }
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let episodes: Vec<PrivateEpisode> =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;
        if episodes.iter().any(|episode| episode.party != self.party) {
            return Err("privacy: private store contains another party's episode".to_string());
        }
        Ok(episodes)
    }

    pub fn record(&self, mut episode: PrivateEpisode) -> Result<(), String> {
        if episode.party.trim().is_empty() {
            episode.party = self.party.clone();
        }
        if episode.party != self.party {
            return Err("privacy: episode party does not match private store".to_string());
        }
        if episode.id.trim().is_empty() {
            episode.id = format!(
                "episode_{}",
                crate::learn::short_digest(&canonical_json(&serde_json::json!({
                    "party": episode.party,
                    "session": episode.session,
                    "act": episode.act,
                    "prompts": episode.prompts,
                    "facts": episode.raw_facts,
                    "structure": episode.structure,
                })))
            );
        }
        let mut episodes = self.load()?;
        if !episodes.iter().any(|known| known.id == episode.id) {
            episodes.push(episode);
        }
        let body = serde_json::to_string_pretty(&episodes).map_err(|error| error.to_string())?;
        let path = self.file();
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, format!("{body}\n"))
            .map_err(|error| format!("{}: {error}", tmp.display()))?;
        fs::rename(&tmp, &path).map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn contains_fact(&self, fact: &str) -> bool {
        self.load().is_ok_and(|episodes| {
            episodes.iter().any(|episode| {
                episode.raw_facts.iter().any(|known| known == fact)
                    || episode.claims.iter().any(|known| known == fact)
            })
        })
    }

    pub fn forget(&self) -> Result<bool, String> {
        if !self.dir.exists() {
            return Ok(false);
        }
        fs::remove_dir_all(&self.dir)
            .map_err(|error| format!("{}: {error}", self.dir.display()))?;
        Ok(true)
    }

    pub fn forget_party(root: &Path, party: &str) -> Result<bool, String> {
        let dir = root.join(".rheo").join("private").join(blind_party(party));
        if !dir.exists() {
            return Ok(false);
        }
        fs::remove_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        Ok(true)
    }
}

// ---- Blinded abstraction gate ----------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlindedCandidate {
    pub kind: String,
    pub pattern: Value,
    #[serde(default)]
    pub tags: BTreeSet<String>,
}

impl BlindedCandidate {
    pub fn signature(&self) -> String {
        format!(
            "{}:{}",
            self.kind,
            crate::learn::short_digest(&canonical_json(&self.pattern))
        )
    }

    pub fn key(&self) -> String {
        self.signature()
    }

    pub fn slot_count(&self) -> usize {
        count_slots(&self.pattern)
    }

    pub fn contains_slot_variables(&self) -> bool {
        self.slot_count() > 0
    }
}

fn count_slots(value: &Value) -> usize {
    match value {
        Value::String(text) => usize::from(text.starts_with("?slot")),
        Value::Array(items) => items.iter().map(count_slots).sum(),
        Value::Object(map) => map.values().map(count_slots).sum(),
        _ => 0,
    }
}

fn depth(value: &Value) -> usize {
    match value {
        Value::Array(items) => 1 + items.iter().map(depth).max().unwrap_or(0),
        Value::Object(map) => 1 + map.values().map(depth).max().unwrap_or(0),
        _ => 0,
    }
}

fn structural_string_allowed(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || is_public_surface(trimmed) {
        return true;
    }
    matches!(
        trimmed,
        "answer"
            | "document"
            | "code"
            | "fix"
            | "generate"
            | "movement"
            | "read"
            | "grep"
            | "change"
            | "review"
            | "ask"
            | "verify"
            | "restore"
            | "verified"
            | "unknown"
            | "refused"
            | "contradiction"
            | "restored"
            | "passed"
            | "failed"
            | "oracle"
            | "exit"
            | "repair"
            | "change_plan"
            | "construction"
            | "claim"
            | "definition"
            | "operation"
            | "document_form"
            | "ambiguous_match"
            | "missing_snapshot_files"
            | "compile_red"
            | "broken_link_outside_scope"
            | "unknown_missing_link"
            | "model_unmatched"
            | "missing_definition"
            | "unparsed_clause"
            | "missing_link"
            | "ambiguous_reference"
            | "unclassified_gap"
            | "precondition_failure"
            | "structural_action"
            | "postcondition_pass"
    )
}

fn abstract_value(value: &Value, slots: &mut usize, key_hint: Option<&str>) -> Value {
    match value {
        Value::Null | Value::Bool(_) => value.clone(),
        Value::Number(_) => {
            let slot = *slots;
            *slots += 1;
            Value::String(format!("?slot_{slot}"))
        }
        Value::String(text) => {
            let trimmed = text.trim();
            if structural_string_allowed(trimmed) {
                return Value::String(trimmed.to_ascii_lowercase());
            }
            let hint = match key_hint {
                Some("path") | Some("file") | Some("source") => "path",
                Some("symbol") | Some("name") | Some("type") | Some("id") => "id",
                Some("quote") | Some("text") | Some("sentence") => "text",
                _ => "term",
            };
            let slot = *slots;
            *slots += 1;
            Value::String(format!("?{hint}_{slot}"))
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| abstract_value(item, slots, key_hint))
                .collect(),
        ),
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, item) in map {
                out.insert(key.clone(), abstract_value(item, slots, Some(key)));
            }
            Value::Object(out)
        }
    }
}

/// Pure deterministic abstraction gate: converts a private episode into a
/// de-identified structural candidate. Raw prompts, paths, symbols, quotes,
/// and numeric literals never survive into the candidate.
pub fn abstract_episode(episode: &PrivateEpisode) -> BlindedCandidate {
    let mut slots = 0usize;
    let pattern = if episode.structure.is_object() || episode.structure.is_array() {
        abstract_value(&episode.structure, &mut slots, None)
    } else {
        Value::Object(Default::default())
    };
    let kind = if structural_string_allowed(&episode.act) && !episode.act.trim().is_empty() {
        episode.act.trim().to_ascii_lowercase()
    } else {
        "episode".to_string()
    };
    let mut tags = BTreeSet::new();
    if !episode.outcome.trim().is_empty() {
        tags.insert(episode.outcome.trim().to_ascii_lowercase());
    }
    BlindedCandidate {
        kind,
        pattern,
        tags,
    }
}

// ---- Blinded active episode stream -----------------------------------------

pub const EPISODE_FILE: &str = "episodes.jsonl";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpisodeRecord {
    pub act: String,
    pub party_digest: String,
    pub demand_sig: String,
    #[serde(default)]
    pub active_forms: Vec<String>,
    pub outcome_status: String,
    #[serde(default)]
    pub refusal_code: String,
    pub witness_kind: String,
    pub ms_bucket: u64,
}

impl EpisodeRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        act: &str,
        party: &str,
        demand: &str,
        active_forms: Vec<String>,
        outcome_status: &str,
        refusal_code: &str,
        witness_kind: &str,
        ms: u128,
    ) -> Self {
        let act = sanitize_label(act, "unknown");
        let outcome_status = sanitize_label(outcome_status, "unknown");
        let witness_kind = sanitize_label(witness_kind, "unknown");
        let refusal_code = if refusal_code.trim().is_empty() {
            String::new()
        } else {
            classify_refusal(refusal_code)
        };
        let mut forms: Vec<String> = active_forms
            .into_iter()
            .map(|form| sanitize_label(&form, "form"))
            .filter(|form| !form.is_empty())
            .collect();
        forms.sort();
        forms.dedup();
        forms.truncate(64);
        let demand_sig = format!(
            "demand:{}",
            crate::learn::short_digest(&format!("{act}|{}", demand.trim()))
        );
        Self {
            act,
            party_digest: blind_party(party),
            demand_sig,
            active_forms: forms,
            outcome_status,
            refusal_code,
            witness_kind,
            ms_bucket: (ms / 100) as u64,
        }
    }
}

fn sanitize_label(raw: &str, fallback: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == ':' || ch == '-' {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
        if out.len() >= 64 {
            break;
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

pub fn classify_refusal(message: &str) -> String {
    let lower = message.to_ascii_lowercase();
    for code in [
        "ambiguous_match",
        "missing_snapshot_files",
        "compile_red",
        "broken_link_outside_scope",
        "unknown_missing_link",
        "model_unmatched",
        "missing_definition",
        "unparsed_clause",
        "missing_link",
        "ambiguous_reference",
        "privacy",
        "timeout",
        "error",
        "refused",
    ] {
        if lower.contains(code) {
            return code.to_string();
        }
    }
    if lower.contains("ambiguous") {
        "ambiguous_match".to_string()
    } else if lower.contains("compile") {
        "compile_red".to_string()
    } else if lower.contains("timeout") || lower.contains("timed out") {
        "timeout".to_string()
    } else if lower.contains("refus") || lower.contains("missing") || lower.contains("not found") {
        "refused".to_string()
    } else if lower.trim().is_empty() {
        String::new()
    } else {
        "error".to_string()
    }
}

/// Resolve the shared model directory for a usage episode. Explicit
/// `$RHEO_MODEL_DIR` wins; an explicit root uses only `<root>/models` (never
/// another workspace); CLI/`root=None` uses the current workspace's `models/`.
pub fn model_dir_for(root: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("RHEO_MODEL_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
    {
        return Some(dir);
    }
    if let Some(root) = root {
        let candidate = root.join("models");
        return candidate.is_dir().then_some(candidate);
    }
    std::env::current_dir()
        .ok()
        .map(|cwd| cwd.join("models"))
        .filter(|candidate| candidate.is_dir())
}

/// Append one blinded episode to the lightweight active stream. No ledger or
/// model file is read on this path.
pub fn emit_episode_at(model_dir: &Path, episode: &EpisodeRecord) -> Result<(), String> {
    fs::create_dir_all(model_dir).map_err(|error| format!("{}: {error}", model_dir.display()))?;
    let path = model_dir.join(EPISODE_FILE);
    let line = serde_json::to_string(episode).map_err(|error| error.to_string())?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    writeln!(file, "{line}").map_err(|error| format!("{}: {error}", path.display()))
}

pub fn emit_episode(root: Option<&Path>, episode: &EpisodeRecord) -> Result<bool, String> {
    let Some(dir) = model_dir_for(root) else {
        return Ok(false);
    };
    emit_episode_at(&dir, episode)?;
    Ok(true)
}

pub fn read_episodes(model_dir: &Path) -> Result<Vec<EpisodeRecord>, String> {
    let path = model_dir.join(EPISODE_FILE);
    if !path.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (index, line) in fs::read_to_string(&path)
        .map_err(|error| format!("{}: {error}", path.display()))?
        .lines()
        .enumerate()
    {
        if line.trim().is_empty() {
            continue;
        }
        let record: EpisodeRecord = serde_json::from_str(line)
            .map_err(|error| format!("{}:{}: {error}", path.display(), index + 1))?;
        out.push(record);
    }
    Ok(out)
}

/// Extract blinded refusal→fix transition shapes from the episode stream. Only
/// abstract failure/action/pass labels travel; no arguments or paths do.
pub fn repair_transitions(episodes: &[EpisodeRecord]) -> Vec<BlindedCandidate> {
    let mut out = Vec::new();
    for pair in episodes.windows(2) {
        let (failure, fix) = (&pair[0], &pair[1]);
        if failure.party_digest != fix.party_digest {
            continue;
        }
        if failure.outcome_status != "refused" && failure.outcome_status != "unknown" {
            continue;
        }
        if fix.outcome_status != "verified" {
            continue;
        }
        let precondition = if failure.refusal_code.is_empty() {
            failure.outcome_status.clone()
        } else {
            failure.refusal_code.clone()
        };
        let pattern = serde_json::json!({
            "kind": "repair",
            "precondition_failure": precondition,
            "structural_action": fix.act.clone(),
            "postcondition_pass": "verified",
        });
        let candidate = BlindedCandidate {
            kind: "repair".to_string(),
            pattern,
            tags: BTreeSet::from(["repair".to_string(), "verified".to_string()]),
        };
        if !out.contains(&candidate) {
            out.push(candidate);
        }
    }
    out
}

/// Stage blinded repair transitions from the local episode stream.
pub fn learn_transitions(model_dir: &Path) -> Result<Vec<BlindedCandidate>, String> {
    let episodes = read_episodes(model_dir)?;
    let mut staged = Vec::new();
    for pair in episodes.windows(2) {
        let (failure, fix) = (&pair[0], &pair[1]);
        if failure.party_digest != fix.party_digest
            || (failure.outcome_status != "refused" && failure.outcome_status != "unknown")
            || fix.outcome_status != "verified"
        {
            continue;
        }
        let precondition = if failure.refusal_code.is_empty() {
            failure.outcome_status.clone()
        } else {
            failure.refusal_code.clone()
        };
        let candidate = BlindedCandidate {
            kind: "repair".to_string(),
            pattern: serde_json::json!({
                "kind": "repair",
                "precondition_failure": precondition,
                "structural_action": fix.act.clone(),
                "postcondition_pass": "verified",
            }),
            tags: BTreeSet::from(["repair".to_string(), "verified".to_string()]),
        };
        let _ = stage_candidate(model_dir, &failure.party_digest, &candidate)?;
        if !staged.contains(&candidate) {
            staged.push(candidate);
        }
    }
    Ok(staged)
}

// ---- Blinded staging pool and k >= 2 LGG promotion -------------------------

pub const MAX_PROMOTION_PARTIES: usize = 16;
pub const MAX_PROMOTION_SLOTS: usize = 8;
pub const MAX_PROMOTION_DEPTH: usize = 6;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StagingRecord {
    pub candidate: BlindedCandidate,
    pub parties: BTreeSet<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct StagingPool {
    pub semantics: String,
    pub records: Vec<StagingRecord>,
}

impl StagingPool {
    pub fn empty() -> Self {
        Self {
            semantics: "rheo-staging/v1".to_string(),
            records: Vec::new(),
        }
    }
}

fn staging_path(dir: &Path) -> PathBuf {
    dir.join("shape-staging.rheom")
}

pub fn load_staging(dir: &Path) -> Result<StagingPool, String> {
    let path = staging_path(dir);
    if !path.exists() {
        return Ok(StagingPool::empty());
    }
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let pool: StagingPool = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if pool.semantics != "rheo-staging/v1" {
        return Err("staging: unsupported semantics".to_string());
    }
    Ok(pool)
}

pub fn save_staging(dir: &Path, pool: &StagingPool) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let body = serde_json::to_string_pretty(pool).map_err(|error| error.to_string())?;
    let path = staging_path(dir);
    let tmp = path.with_extension("rheom.tmp");
    fs::write(&tmp, format!("{body}\n")).map_err(|error| format!("{}: {error}", tmp.display()))?;
    fs::rename(&tmp, &path).map_err(|error| format!("{}: {error}", path.display()))
}

#[derive(Clone, Debug)]
pub enum StageOutcome {
    Staged,
    AlreadySeen,
    Promoted(BlindedCandidate),
}

fn lgg_json(left: &Value, right: &Value, slots: &mut usize) -> Option<Value> {
    if left == right {
        return Some(left.clone());
    }
    if *slots >= MAX_PROMOTION_SLOTS {
        return None;
    }
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => {
            let mut out = serde_json::Map::new();
            let mut shared = 0usize;
            for (key, left_value) in a {
                let Some(right_value) = b.get(key) else {
                    continue;
                };
                if let Some(value) = lgg_json(left_value, right_value, slots) {
                    out.insert(key.clone(), value);
                    shared += 1;
                }
            }
            if shared == 0 && !a.is_empty() && !b.is_empty() {
                return None;
            }
            Some(Value::Object(out))
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            let mut out = Vec::with_capacity(a.len());
            for (left_item, right_item) in a.iter().zip(b) {
                out.push(lgg_json(left_item, right_item, slots)?);
            }
            Some(Value::Array(out))
        }
        (Value::String(a), Value::String(b))
            if a.starts_with("?slot") || b.starts_with("?slot") =>
        {
            Some(Value::String(a.clone()))
        }
        _ => {
            let slot = *slots;
            *slots += 1;
            Some(Value::String(format!("?slot_{slot}")))
        }
    }
}

/// Stage a blinded candidate under the party's blinded id. Promotion requires
/// at least two independent parties; differing patterns are anti-unified
/// (LGG) under a bounded slot/depth cap.
pub fn stage_candidate(
    dir: &Path,
    party: &str,
    candidate: &BlindedCandidate,
) -> Result<StageOutcome, String> {
    if candidate.kind.trim().is_empty() {
        return Err("staging: candidate kind is required".to_string());
    }
    let party_ref = blind_party(party);
    let mut pool = load_staging(dir)?;
    if let Some(existing) = pool
        .records
        .iter_mut()
        .find(|record| record.candidate == *candidate)
    {
        if !existing.parties.insert(party_ref) {
            return Ok(StageOutcome::AlreadySeen);
        }
        if existing.parties.len() >= 2 {
            let promoted = existing.candidate.clone();
            save_staging(dir, &pool)?;
            return Ok(StageOutcome::Promoted(promoted));
        }
        save_staging(dir, &pool)?;
        return Ok(StageOutcome::Staged);
    }
    let mut matched = None;
    for (index, record) in pool.records.iter().enumerate() {
        if record.candidate.kind != candidate.kind
            || record.parties.contains(&party_ref)
            || record.parties.len() > MAX_PROMOTION_PARTIES
        {
            continue;
        }
        let mut slots = 0usize;
        let Some(pattern) = lgg_json(&record.candidate.pattern, &candidate.pattern, &mut slots)
        else {
            continue;
        };
        if slots > MAX_PROMOTION_SLOTS || depth(&pattern) > MAX_PROMOTION_DEPTH {
            continue;
        }
        let promoted = BlindedCandidate {
            kind: candidate.kind.clone(),
            pattern,
            tags: record
                .candidate
                .tags
                .intersection(&candidate.tags)
                .cloned()
                .collect(),
        };
        if promoted.slot_count() > MAX_PROMOTION_SLOTS
            || depth(&promoted.pattern) > MAX_PROMOTION_DEPTH
        {
            continue;
        }
        matched = Some((index, promoted));
        break;
    }
    if let Some((index, promoted)) = matched {
        let parties = {
            let record = &mut pool.records[index];
            record.parties.insert(party_ref);
            record.parties.clone()
        };
        if parties.len() >= 2 {
            pool.records.push(StagingRecord {
                candidate: promoted.clone(),
                parties,
            });
            save_staging(dir, &pool)?;
            return Ok(StageOutcome::Promoted(promoted));
        }
        save_staging(dir, &pool)?;
        return Ok(StageOutcome::Staged);
    }
    pool.records.push(StagingRecord {
        candidate: candidate.clone(),
        parties: BTreeSet::from([party_ref]),
    });
    save_staging(dir, &pool)?;
    Ok(StageOutcome::Staged)
}

/// Promote a corroborated candidate into the shared shape model as an
/// Inferred shared shape with a blind provenance witness.
pub fn promote_candidate_to_model(
    dir: &Path,
    candidate: &BlindedCandidate,
    party_refs: &[String],
) -> Result<String, String> {
    if candidate.kind.trim().is_empty() || party_refs.len() < 2 {
        return Err("staging: promotion requires kind and k >= 2 parties".to_string());
    }
    let mut model = crate::model::load(dir)?.unwrap_or_else(crate::model::ShapeModel::empty);
    let mut manifest =
        crate::model::load_manifest(dir)?.unwrap_or_else(|| crate::model::ShapeManifest {
            model_id: model.model_id.clone(),
            ..Default::default()
        });
    let mut ledger = crate::ledger::load(dir)?.unwrap_or_default();
    let provenance: Vec<crate::model::ShapeProvenance> = party_refs
        .iter()
        .map(|party| crate::model::ShapeProvenance {
            source: format!("blind:{party}"),
            source_hash: crate::learn::short_digest(party),
            kind: "shared".to_string(),
            locator: "staged".to_string(),
        })
        .collect();
    let mut slots = std::collections::BTreeMap::new();
    if let Value::Object(map) = &candidate.pattern {
        for key in map.keys() {
            slots.insert(key.clone(), "term".to_string());
        }
    }
    let mut shape = crate::model::ShapeRecord::new(
        candidate.kind.clone(),
        slots,
        candidate.pattern.clone(),
        provenance,
    );
    shape.scope = Scope::Shared;
    shape.id = shape.compute_id();
    let (added, _) = model.upsert(shape);
    if !added {
        return Ok("existing".to_string());
    }
    model.normalize();
    let new_id = model.compute_id();
    if model.model_id != new_id {
        model.parent_id = Some(model.model_id.clone());
        model.model_id = new_id.clone();
    }
    manifest.model_id = model.model_id.clone();
    crate::ledger::append_shape_projection(&mut ledger, &model)?;
    crate::ledger::save(dir, &ledger)?;
    crate::model::save(dir, &model, &manifest)?;
    Ok(new_id)
}

/// Promote every staging bucket that has reached k >= 2 independent parties.
pub fn promote_staging(dir: &Path) -> Result<Vec<String>, String> {
    let pool = load_staging(dir)?;
    let mut promoted = Vec::new();
    for record in pool
        .records
        .iter()
        .filter(|record| record.parties.len() >= 2)
    {
        let party_refs: Vec<String> = record.parties.iter().cloned().collect();
        let id = promote_candidate_to_model(dir, &record.candidate, &party_refs)?;
        if id != "existing" {
            promoted.push(id);
        }
    }
    Ok(promoted)
}

// ---- Causal form utility ---------------------------------------------------

/// Counterfactual ablation: does removing this form change the active set for
/// the demand? A form that is never active or whose removal changes nothing is
/// a no-effect miss; a form whose removal removes/reshapes activity is causal.
pub fn ablate_form_causality(
    catalog: &rheo_reason::form_spec::FormCatalog,
    demand: &rheo_reason::form_spec::FormDemand,
    form_id: &str,
) -> bool {
    let before = catalog.participation(demand).active;
    if !before.iter().any(|id| id == form_id) {
        return false;
    }
    let decayed = BTreeSet::from([form_id.to_string()]);
    let after = catalog.participation_with_decayed(demand, &decayed).active;
    before != after
}

/// Record one counterfactual form utility outcome in the shared ledger.
pub fn record_form_ablation(
    model_dir: &Path,
    catalog: &rheo_reason::form_spec::FormCatalog,
    demand: &rheo_reason::form_spec::FormDemand,
    form_id: &str,
    witness: &str,
) -> Result<Option<String>, String> {
    if form_id.trim().is_empty() {
        return Err("form utility: form_id is required".to_string());
    }
    let causal = ablate_form_causality(catalog, demand, form_id);
    let mut ledger = crate::ledger::load(model_dir)?.unwrap_or_default();
    let ablation = crate::explore::Ablation {
        kind: "form_utility".to_string(),
        target: form_id.to_string(),
        metric: "causal_ablation".to_string(),
        on: u32::from(causal),
        off: 0,
        delta: if causal { 1 } else { -1 },
        held_out_checked: 0,
        held_out_matched: 0,
        verdict: if causal { "keep" } else { "decay" }.to_string(),
        witness: if witness.trim().is_empty() {
            format!("ablation:{form_id}")
        } else {
            witness.trim().to_string()
        },
    };
    let (event_id, added) = ledger.append_once(crate::ledger::LearningEvent::Ablation { ablation });
    if added {
        crate::ledger::save(model_dir, &ledger)?;
    }
    Ok(Some(event_id))
}

// ---- Bounded incremental promotion -----------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PromotionReport {
    pub processed_episodes: usize,
    pub transitions: usize,
    pub promoted_shapes: Vec<String>,
    pub elapsed_ms: u128,
    pub rollback_digest: String,
    pub skipped_budget: bool,
}

/// Bounded, idempotent promotion from the blinded episode stream into staging
/// and then the shared model. The hot path never calls this; write a receipt
/// with a rollback digest for every pass.
pub fn promote_bounded(model_dir: &Path, budget_ms: u64) -> Result<PromotionReport, String> {
    let started = std::time::Instant::now();
    let episodes = read_episodes(model_dir)?;
    let processed = episodes.len();
    let mut transitions = 0usize;
    let mut promoted_shapes = Vec::new();
    if started.elapsed().as_millis() <= u128::from(budget_ms) {
        let learned = learn_transitions(model_dir)?;
        transitions = learned.len();
    }
    if started.elapsed().as_millis() <= u128::from(budget_ms) {
        promoted_shapes.extend(promote_staging(model_dir)?);
    }
    let elapsed_ms = started.elapsed().as_millis();
    let skipped_budget = elapsed_ms > u128::from(budget_ms);
    let rollback_digest = crate::learn::short_digest(&canonical_json(&serde_json::json!({
        "processed": processed,
        "transitions": transitions,
        "promoted": promoted_shapes,
    })));
    let report = PromotionReport {
        processed_episodes: processed,
        transitions,
        promoted_shapes,
        elapsed_ms,
        rollback_digest,
        skipped_budget,
    };
    fs::create_dir_all(model_dir).map_err(|error| format!("{}: {error}", model_dir.display()))?;
    let receipt = model_dir.join("promotion-receipt.json");
    let body = serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?;
    fs::write(&receipt, format!("{body}\n"))
        .map_err(|error| format!("{}: {error}", receipt.display()))?;
    Ok(report)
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

fn scrub_event(
    event: &mut crate::ledger::LearningEvent,
    report: &mut ScrubReport,
) -> Result<(), String> {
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
    let ledger_file = crate::ledger::ledger_path(dir);
    let rebuilt = if ledger_file.exists() {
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
        Some(rebuilt)
    } else {
        None
    };
    let observation_for = |model: &str, source: &str, hash: &str| -> Option<String> {
        rebuilt.as_ref().and_then(|ledger| {
            ledger.events.iter().find_map(|record| match &record.event {
                crate::ledger::LearningEvent::Observe { observe }
                    if observe.model == model
                        && observe.source == source
                        && observe.source_hash == hash =>
                {
                    Some(record.id.clone())
                }
                _ => None,
            })
        })
    };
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
            row.ledger_event =
                observation_for("shape-model", &blind_key, &row.hash);
            manifest.sources.insert(blind_key, row);
        }
        if let Some(id) = &model_id {
            manifest.model_id = id.clone();
        }
        manifest.verify()?;
        let body = crate::learn::json_body(&manifest)?;
        crate::learn::atomic_save(dir, crate::model::MANIFEST_FILE, &body)?;
    }
    let domain_manifest_path = dir.join(crate::domain::DOMAIN_MANIFEST_FILE);
    if domain_manifest_path.exists() {
        let text = fs::read_to_string(&domain_manifest_path)
            .map_err(|error| format!("{}: {error}", domain_manifest_path.display()))?;
        let mut manifest: crate::domain::DomainManifest =
            serde_json::from_str(&text).map_err(|error| error.to_string())?;
        for (key, row) in &mut manifest.sources {
            let source = source_ref("observe", key);
            row.ledger_event = observation_for("domain-model", &source, &row.hash);
        }
        manifest.verify()?;
        let body = crate::learn::json_body(&manifest)?;
        crate::learn::atomic_save(dir, crate::domain::DOMAIN_MANIFEST_FILE, &body)?;
    }
    if rebuilt.is_some() {
        crate::form_model::refresh_holon_projections(Some(dir))?;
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
        let mut manifest = crate::model::ShapeManifest {
            model_id: model.model_id.clone(),
            ..Default::default()
        };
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
    fn private_store_isolates_parties_and_forget_removes_raw_bytes() {
        let root = std::env::temp_dir().join(format!(
            "rheo-private-store-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&root);
        let alice = PrivateStore::open(&root, "alice").expect("alice store");
        let bob = PrivateStore::open(&root, "bob").expect("bob store");
        assert!(alice.scope().is_session());
        alice
            .record(PrivateEpisode {
                id: String::new(),
                party: "alice".to_string(),
                session: "s1".to_string(),
                act: "ask".to_string(),
                raw_facts: vec!["ALICE_PARTY_SECRET".to_string()],
                claims: Vec::new(),
                prompts: vec!["what is ALICE_PARTY_SECRET".to_string()],
                paths: Vec::new(),
                symbols: Vec::new(),
                quotes: Vec::new(),
                proofs: Vec::new(),
                outcome: "verified".to_string(),
                structure: serde_json::json!({"relation": "is", "subject": "secret"}),
            })
            .expect("record alice");
        assert!(alice.contains_fact("ALICE_PARTY_SECRET"));
        assert!(!bob.contains_fact("ALICE_PARTY_SECRET"));
        assert!(bob.load().unwrap().is_empty());
        let alice_files = fs::read_to_string(alice.file()).unwrap();
        assert!(alice_files.contains("ALICE_PARTY_SECRET"));
        let bob_dir = root.join(".rheo/private").join(blind_party("bob"));
        if bob_dir.exists() {
            assert!(fs::read_dir(&bob_dir).unwrap().next().is_none());
        }
        assert!(PrivateStore::forget_party(&root, "alice").unwrap());
        assert!(!alice.contains_fact("ALICE_PARTY_SECRET"));
        assert!(
            !root
                .join(".rheo/private")
                .join(blind_party("alice"))
                .exists()
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn abstraction_gate_blinds_disjoint_identifiers_to_one_candidate() {
        let make = |symbol: &str, path: &str, fact: &str| PrivateEpisode {
            id: String::new(),
            party: "p".to_string(),
            session: "s".to_string(),
            act: "change".to_string(),
            raw_facts: vec![fact.to_string()],
            claims: Vec::new(),
            prompts: vec![format!("change {symbol} at {path}")],
            paths: vec![path.to_string()],
            symbols: vec![symbol.to_string()],
            quotes: Vec::new(),
            proofs: Vec::new(),
            outcome: "verified".to_string(),
            structure: serde_json::json!({
                "kind": "change_plan",
                "row_kind": "update",
                "file": path,
                "symbol": symbol,
                "count": 42,
            }),
        };
        let left = abstract_episode(&make("AcmeSecretVault", "/private/acme/auth.rs", "FACT_A"));
        let right = abstract_episode(&make("OtherHiddenType", "/srv/other/token.rs", "FACT_B"));
        assert_eq!(left, right, "{left:?} vs {right:?}");
        let text = serde_json::to_string(&left).unwrap();
        for leaked in [
            "AcmeSecretVault",
            "OtherHiddenType",
            "acme",
            "auth.rs",
            "FACT_A",
            "42",
        ] {
            assert!(!text.contains(leaked), "candidate leaked {leaked}: {text}");
        }
        assert!(left.contains_slot_variables());
    }

    #[test]
    fn staging_requires_two_parties_and_promotes_lgg_common_core() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-staging-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let unique = BlindedCandidate {
            kind: "operation".to_string(),
            pattern: serde_json::json!({
                "a": "?slot_0", "b": "?slot_1", "c": "?slot_2", "d": "?slot_3",
                "e": "?slot_4", "f": "?slot_5", "g": "?slot_6", "h": "?slot_7",
                "i": "?slot_8", "j": "?slot_9"
            }),
            tags: BTreeSet::new(),
        };
        let first = stage_candidate(&dir, "alice", &unique).unwrap();
        assert!(matches!(first, StageOutcome::Staged));
        let second = stage_candidate(&dir, "alice", &unique).unwrap();
        assert!(matches!(second, StageOutcome::AlreadySeen));
        let pool = load_staging(&dir).unwrap();
        assert_eq!(pool.records.len(), 1);
        assert_eq!(pool.records[0].parties.len(), 1);

        let left = BlindedCandidate {
            kind: "repair".to_string(),
            pattern: serde_json::json!({"precondition": "?slot_0", "action": "?slot_1", "postcondition": "verified"}),
            tags: BTreeSet::from(["verified".to_string()]),
        };
        let right = BlindedCandidate {
            kind: "repair".to_string(),
            pattern: serde_json::json!({"precondition": "?slot_0", "action": "verified", "postcondition": "verified"}),
            tags: BTreeSet::from(["verified".to_string()]),
        };
        let a = stage_candidate(&dir, "alice", &left).unwrap();
        assert!(matches!(a, StageOutcome::Staged));
        let b = stage_candidate(&dir, "bob", &right).unwrap();
        let StageOutcome::Promoted(promoted) = b else {
            panic!("expected promotion, got {b:?}");
        };
        assert_eq!(promoted.kind, "repair");
        assert!(promoted.slot_count() <= MAX_PROMOTION_SLOTS);
        assert!(promoted.contains_slot_variables());
        let promoted_ids = promote_staging(&dir).unwrap();
        assert!(!promoted_ids.is_empty(), "no promoted shape id");
        let model = crate::model::load(&dir).unwrap().unwrap();
        model.verify().unwrap();
        assert!(
            model
                .shapes
                .iter()
                .any(|shape| shape.scheme == "repair" && shape.scope == Scope::Shared)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ledger_refuses_session_scoped_queries_and_domain_scope_rejects_session() {
        use rheo_reason::form_spec::FormParticipation;
        let mut ledger = crate::ledger::LearningLedger::default();
        let mut participation = crate::ledger::QueryParticipation::from_participation(
            query_key_for("secret question"),
            &FormParticipation {
                active: vec!["claim".to_string()],
                ..Default::default()
            },
            None,
        );
        participation.party = Some("alice".to_string());
        assert!(
            ledger
                .append_checked(crate::ledger::LearningEvent::Query { participation })
                .is_err()
        );
        assert!(
            crate::domain::DomainScope::Session {
                party: "alice".to_string()
            }
            .is_session()
        );
    }

    #[test]
    fn episode_stream_is_blinded_and_promotion_is_bounded_and_idempotent() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-episodes-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let first = EpisodeRecord::new(
            "change",
            "alice",
            "PROJECT_ZEPHYR_SECRET_42 /private/acme/auth.rs",
            vec!["claim".to_string()],
            "refused",
            "ambiguous_match at /private/acme/auth.rs",
            "exit",
            1240,
        );
        emit_episode_at(&dir, &first).unwrap();
        let verified_a = EpisodeRecord::new(
            "change",
            "alice",
            "fix",
            vec!["claim".to_string()],
            "verified",
            "",
            "oracle",
            80,
        );
        emit_episode_at(&dir, &verified_a).unwrap();
        let refused_b = EpisodeRecord::new(
            "change",
            "bob",
            "fix",
            Vec::new(),
            "refused",
            "ambiguous_match",
            "exit",
            1310,
        );
        emit_episode_at(&dir, &refused_b).unwrap();
        let verified_b = EpisodeRecord::new(
            "change",
            "bob",
            "fix",
            Vec::new(),
            "verified",
            "",
            "oracle",
            90,
        );
        emit_episode_at(&dir, &verified_b).unwrap();
        let raw = fs::read_to_string(dir.join(EPISODE_FILE)).unwrap();
        for leaked in ["ZEPHYR", "SECRET_42", "acme", "auth.rs", "alice", "bob"] {
            assert!(
                !raw.contains(leaked),
                "episode stream leaked {leaked}: {raw}"
            );
        }
        let bench_dir = dir.join("bench");
        let started = std::time::Instant::now();
        for _ in 0..50 {
            emit_episode_at(&bench_dir, &verified_a).unwrap();
        }
        let per_call_ms = started.elapsed().as_secs_f64() * 1000.0 / 50.0;
        assert!(
            per_call_ms < 5.0,
            "episode hot path overhead {per_call_ms:.3}ms >= 5ms"
        );
        assert!(!dir.join(crate::ledger::LEDGER_FILE).exists());
        let episodes = read_episodes(&dir).unwrap();
        assert_eq!(episodes.len(), 4);
        let transitions = learn_transitions(&dir).unwrap();
        assert!(!transitions.is_empty());
        assert!(
            transitions
                .iter()
                .all(|candidate| candidate.kind == "repair"
                    && !candidate.pattern.to_string().contains("acme"))
        );
        let report = promote_bounded(&dir, 5_000).unwrap();
        assert_eq!(report.processed_episodes, 4);
        assert!(report.transitions > 0);
        assert!(!report.promoted_shapes.is_empty(), "{report:?}");
        assert!(!report.rollback_digest.is_empty());
        assert!(dir.join("promotion-receipt.json").exists());
        let second = promote_bounded(&dir, 5_000).unwrap();
        assert!(second.promoted_shapes.is_empty(), "{second:?}");
        assert_eq!(second.transitions, report.transitions);
        let model = crate::model::load(&dir).unwrap().unwrap();
        model.verify().unwrap();
        assert!(model.shapes.iter().any(|shape| shape.scheme == "repair"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn counterfactual_ablation_keeps_causal_forms_and_decays_noop_forms() {
        use rheo_reason::form_spec::{
            FormBody, FormCatalog, FormDemand, FormProvenance, FormScheme, FormSpec, FormTier,
        };
        let dir = std::env::temp_dir().join(format!(
            "rheo-utility-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut causal = FormSpec::new(
            "causal_form",
            FormScheme::Core,
            FormBody::Composite {
                members: Vec::new(),
            },
            FormTier::Inferred,
        );
        causal.effects = vec!["persist".to_string()];
        causal.provenance = FormProvenance {
            model_id: Some("m".to_string()),
            sources: vec!["blind:abc".to_string()],
            locators: vec!["form".to_string()],
        };
        let mut noop = FormSpec::new(
            "noop_form",
            FormScheme::Core,
            FormBody::Composite {
                members: Vec::new(),
            },
            FormTier::Inferred,
        );
        noop.effects = vec!["ghost".to_string()];
        noop.provenance = causal.provenance.clone();
        let catalog = FormCatalog {
            builtin: vec![causal.clone(), noop.clone()],
            learned: Vec::new(),
            guide_digests: Default::default(),
        };
        let demand = FormDemand::new().effect("persist".to_string());
        assert!(ablate_form_causality(&catalog, &demand, "causal_form"));
        assert!(!ablate_form_causality(&catalog, &demand, "noop_form"));
        record_form_ablation(&dir, &catalog, &demand, "causal_form", "oracle:causal").unwrap();
        record_form_ablation(&dir, &catalog, &demand, "noop_form", "oracle:noop").unwrap();
        let ledger = crate::ledger::load(&dir).unwrap().unwrap();
        assert!(ledger.form_utility("causal_form").causal_hits >= 1);
        assert!(!ledger.form_utility("causal_form").decayed);
        assert!(ledger.form_utility("noop_form").decayed);
        let decayed = ledger.decayed_forms();
        assert!(decayed.contains("noop_form"));
        assert!(!decayed.contains("causal_form"));
        let participation = catalog.participation_with_decayed(&demand, &decayed);
        assert!(participation.active.contains(&"causal_form".to_string()));
        assert!(!participation.active.contains(&"noop_form".to_string()));
        assert!(
            participation
                .latent
                .iter()
                .any(|form| { form.id == "noop_form" && form.cause == "decayed_by_ablation" })
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn demand_from_prompt_drops_function_words_and_copulas() {
        let catalog = rheo_reason::form_spec::FormCatalog::from_context(
            &rheo_reason::learned::LearnedContext::default(),
        );
        let demand = catalog.demand_from_prompt("what is a closure in Rust?");
        assert!(!demand.effects.contains("in"), "{:?}", demand.effects);
        assert!(!demand.effects.contains("is"), "{:?}", demand.effects);
        assert!(!demand.slots.contains("a"), "{:?}", demand.slots);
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
