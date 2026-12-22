//! Party-scoped private episodes, the blinded abstraction gate, and the
//! lightweight active episode stream (`episodes.jsonl`).

use super::crypto::blind_party;
use super::scope::{Scope, is_public_surface};
use super::staging::stage_candidate;
use crate::learn::canonical_json;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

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

    pub(super) fn file(&self) -> PathBuf {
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

pub(super) fn depth(value: &Value) -> usize {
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
