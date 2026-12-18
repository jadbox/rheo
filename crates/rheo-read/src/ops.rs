//! Prose operations promoted from laboratory scripts into the reader library:
//!
//! - [`prose_rename`]: ledger-gated declared substitution (`OLD=NEW`) with
//!   occurrence and vacuity checks.
//! - [`check_modality`]: specification `must`/`should`/`may` obligations checked
//!   against Rust source and tests through a declared, inspectable term map.
//! - [`check_policy`]: structural workspace policy check joining a document
//!   obligation with `Cargo.toml` workspace members.
//! - [`compact_prose`]: ledger-gated prose compaction into `essential`,
//!   `duplicate`, `scaffolding`, and `unparsed` sentences with integrated
//!   consistency and numeric/dimensional weeding.

use crate::graph::{self, GraphReport};
use crate::index::{self, IndexReport, Roster};
use crate::prose_filters::{is_meta_discourse, is_page_furniture};
use crate::query::consistency;
use crate::query::{ConsistencyKind, Scope, Verdict};
use crate::reader;
use crate::scope;
use crate::wordnet::WordNet;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Shared word-boundary helpers
// ---------------------------------------------------------------------------

use rheo_effect::is_word_char;

/// Case-insensitive word-boundary search.
/// Returns `true` when `count` is greater than 0.
pub fn contains_word_ci(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let (_, count) = replace_word_ci(haystack, needle, needle);
    count > 0
}

/// Case-insensitive word-boundary replacement. Returns `(rewritten, count)`.
pub fn replace_word_ci(text: &str, old: &str, new: &str) -> (String, usize) {
    if old.is_empty() {
        return (text.to_string(), 0);
    }
    let text_chars: Vec<char> = text.chars().collect();
    let old_lower: Vec<char> = old.to_lowercase().chars().collect();
    let text_lower: Vec<char> = text_chars
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    if old_lower.len() > text_lower.len() {
        return (text.to_string(), 0);
    }
    let mut out = String::with_capacity(text.len());
    let mut count = 0usize;
    let mut i = 0usize;
    let n = old_lower.len();
    while i < text_chars.len() {
        if i + n <= text_lower.len() && text_lower[i..i + n] == old_lower[..] {
            let left_ok = i == 0 || !is_word_char(text_chars[i - 1]);
            let right_ok = i + n == text_chars.len() || !is_word_char(text_chars[i + n]);
            if left_ok && right_ok {
                out.push_str(new);
                count += 1;
                i += n;
                continue;
            }
        }
        out.push(text_chars[i]);
        i += 1;
    }
    (out, count)
}

// ---------------------------------------------------------------------------
// 1. Prose rename
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubstitutionCount {
    pub old: String,
    pub new: String,
    pub replacements: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameReport {
    pub substitutions: Vec<SubstitutionCount>,
    pub claims_before: usize,
    pub claims_after: usize,
    pub claim_diff: Vec<String>,
    pub events_before: usize,
    pub events_after: usize,
    pub event_diff: Vec<String>,
    pub entities_before: usize,
    pub entities_after: usize,
    pub entity_diff: Vec<String>,
    pub vacuous: Vec<String>,
    pub sound: bool,
    pub rewritten: String,
}

impl RenameReport {
    pub fn to_json(&self, source: &str) -> Value {
        json!({
            "text": source,
            "substitutions": self.substitutions.iter().map(|s| json!({
                "old": s.old,
                "new": s.new,
                "replacements": s.replacements,
            })).collect::<Vec<_>>(),
            "claims": {
                "before": self.claims_before,
                "after": self.claims_after,
                "diff": self.claim_diff.len(),
            },
            "events": {
                "before": self.events_before,
                "after": self.events_after,
                "diff": self.event_diff.len(),
            },
            "entities": {
                "before": self.entities_before,
                "after": self.entities_after,
                "diff": self.entity_diff.len(),
            },
            "vacuous": self.vacuous,
            "sound": self.sound,
        })
    }

    pub fn format_text(&self, source: &str) -> String {
        let mut out = format!("text: {source}\n");
        for sub in &self.substitutions {
            out.push_str(&format!(
                "  rename {} -> {}: {} replacements\n",
                sub.old, sub.new, sub.replacements
            ));
        }
        out.push_str(&format!(
            "  claims {} -> {}, diff {}; events diff {}; entities diff {}\n",
            self.claims_before,
            self.claims_after,
            self.claim_diff.len(),
            self.event_diff.len(),
            self.entity_diff.len()
        ));
        if !self.vacuous.is_empty() {
            out.push_str(&format!(
                "  vacuous: {} appears in no claim atom; the gate proves nothing\n",
                self.vacuous.join(", ")
            ));
        }
        for diff in self.claim_diff.iter().take(4) {
            out.push_str(&format!("  differing claim: {diff}\n"));
        }
        if self.sound {
            out.push_str("sound\n");
        } else {
            out.push_str("refused: the rename changed the atom set\n");
        }
        out
    }
}

fn claim_atoms(report: &GraphReport) -> BTreeSet<[String; 6]> {
    report
        .claims
        .iter()
        .map(|c| {
            [
                c.pattern.clone(),
                c.subject.clone(),
                c.verb.clone(),
                c.object.clone(),
                c.page.to_string(),
                c.status.clone(),
            ]
        })
        .collect()
}

fn event_atoms(report: &GraphReport) -> BTreeSet<[String; 5]> {
    report
        .events
        .iter()
        .map(|e| {
            let roles = e
                .roles
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(",");
            [
                e.kind.clone(),
                roles,
                e.page.to_string(),
                e.voice.clone(),
                e.status.clone(),
            ]
        })
        .collect()
}

fn entity_atoms(report: &IndexReport) -> BTreeSet<[String; 3]> {
    report
        .admitted()
        .map(|e| [e.id.clone(), e.display.clone(), e.status.clone()])
        .collect()
}

fn substitute_array<const N: usize>(atom: &[String; N], pairs: &[(String, String)]) -> [String; N] {
    std::array::from_fn(|idx| {
        let mut field = atom[idx].clone();
        for (old, new) in pairs {
            let (replaced, _) = replace_word_ci(&field, old, new);
            field = replaced;
        }
        field
    })
}

/// Apply declared substitutions (`OLD=NEW`) to `text` and gate the edit on the
/// claim, event, and admitted-entity ledger.
pub fn prose_rename(
    text: &str,
    substitutions: &[(String, String)],
    wordnet: &WordNet,
    roster: Option<&Roster>,
) -> Result<RenameReport, String> {
    if substitutions.is_empty() {
        return Err("refused: no substitution declared".to_string());
    }
    let mut rewritten = text.to_string();
    let mut applied = Vec::with_capacity(substitutions.len());
    for (old, new) in substitutions {
        if old.is_empty() || new.is_empty() {
            return Err(format!("refused: `{old}={new}` has an empty side"));
        }
        let (next, count) = replace_word_ci(&rewritten, old, new);
        if count == 0 {
            return Err(format!("refused: `{old}` does not occur in the text"));
        }
        rewritten = next;
        applied.push(SubstitutionCount {
            old: old.clone(),
            new: new.clone(),
            replacements: count,
        });
    }

    let base_index = index::build_filtered(text, roster, Some(wordnet));
    let base_graph = graph::build(text, &base_index, wordnet);
    let after_index = index::build_filtered(&rewritten, roster, Some(wordnet));
    let after_graph = graph::build(&rewritten, &after_index, wordnet);

    let base_claims = claim_atoms(&base_graph);
    let after_claims = claim_atoms(&after_graph);
    let base_events = event_atoms(&base_graph);
    let after_events = event_atoms(&after_graph);
    let base_entities = entity_atoms(&base_index);
    let after_entities = entity_atoms(&after_index);

    let mapped_claims: BTreeSet<[String; 6]> = base_claims
        .iter()
        .map(|a| substitute_array(a, substitutions))
        .collect();
    let mapped_events: BTreeSet<[String; 5]> = base_events
        .iter()
        .map(|a| substitute_array(a, substitutions))
        .collect();
    let mapped_entities: BTreeSet<[String; 3]> = base_entities
        .iter()
        .map(|a| substitute_array(a, substitutions))
        .collect();

    let claim_diff: Vec<String> = mapped_claims
        .symmetric_difference(&after_claims)
        .map(|a| format!("{} | {} | {}", a[1], a[2], a[3]))
        .collect();
    let event_diff: Vec<String> = mapped_events
        .symmetric_difference(&after_events)
        .map(|a| format!("{} | {} | p{}", a[0], a[1], a[2]))
        .collect();
    let entity_diff: Vec<String> = mapped_entities
        .symmetric_difference(&after_entities)
        .map(|a| format!("{} ({})", a[0], a[1]))
        .collect();

    let vacuous: Vec<String> = applied
        .iter()
        .filter(|sub| {
            !base_claims.iter().any(|c| {
                let joined = format!("{} {} {}", c[1], c[2], c[3]);
                contains_word_ci(&joined, &sub.old)
            })
        })
        .map(|sub| sub.old.clone())
        .collect();

    let sound = claim_diff.is_empty() && event_diff.is_empty() && entity_diff.is_empty();
    Ok(RenameReport {
        substitutions: applied,
        claims_before: base_claims.len(),
        claims_after: after_claims.len(),
        claim_diff,
        events_before: base_events.len(),
        events_after: after_events.len(),
        event_diff,
        entities_before: base_entities.len(),
        entities_after: after_entities.len(),
        entity_diff,
        vacuous,
        sound,
        rewritten,
    })
}

// ---------------------------------------------------------------------------
// 2. Modality bridge
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalityMapping {
    pub cue: String,
    pub test_pattern: String,
    pub reject_pattern: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedModal {
    pub line: usize,
    pub modality: String,
    pub cue: String,
    pub sentence: String,
    pub cite: Option<String>,
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedModal {
    pub line: usize,
    pub modality: String,
    pub sentence: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModalityReport {
    pub spec: String,
    pub total_modals: usize,
    pub mapped: Vec<MappedModal>,
    pub refused: Vec<RefusedModal>,
    pub violations: Vec<MappedModal>,
    pub refusal_rate: f64,
}

impl ModalityReport {
    pub fn to_json(&self) -> Value {
        json!({
            "spec": self.spec,
            "total_modals": self.total_modals,
            "mapped": self.mapped.iter().map(|m| json!({
                "line": m.line,
                "modality": m.modality,
                "cue": m.cue,
                "sentence": m.sentence,
                "cite": m.cite,
                "ok": m.ok,
            })).collect::<Vec<_>>(),
            "refused": self.refused.iter().map(|r| json!({
                "line": r.line,
                "modality": r.modality,
                "sentence": r.sentence,
            })).collect::<Vec<_>>(),
            "violations": self.violations.iter().map(|v| json!({
                "line": v.line,
                "modality": v.modality,
                "cue": v.cue,
                "sentence": v.sentence,
                "cite": v.cite,
            })).collect::<Vec<_>>(),
            "refusal_rate": self.refusal_rate,
        })
    }

    pub fn format_text(&self) -> String {
        let spec_name = Path::new(&self.spec)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&self.spec);
        let mut out = format!(
            "{}: {} modals, {} mapped, {} refused ({:.0}%), {} violations\n",
            self.spec,
            self.total_modals,
            self.mapped.len(),
            self.refused.len(),
            100.0 * self.refusal_rate,
            self.violations.len()
        );
        for item in &self.mapped {
            let status = if item.ok { "ok" } else { "VIOLATION" };
            let cite = item.cite.as_deref().unwrap_or("none");
            out.push_str(&format!(
                "  [{status}] {spec_name}:{} ({} `{}`) -> {cite}\n",
                item.line, item.modality, item.cue
            ));
        }
        out
    }
}

pub fn default_modality_map() -> Vec<ModalityMapping> {
    vec![
        ModalityMapping {
            cue: "one sort".to_string(),
            test_pattern: "sort".to_string(),
            reject_pattern: String::new(),
        },
        ModalityMapping {
            cue: "discovery certificate".to_string(),
            test_pattern: "discovery.*cert|cert.*discovery".to_string(),
            reject_pattern: String::new(),
        },
        ModalityMapping {
            cue: "propose".to_string(),
            test_pattern: "propose".to_string(),
            reject_pattern: r"panic!\(.*propose".to_string(),
        },
        ModalityMapping {
            cue: "page break".to_string(),
            test_pattern: "page_break|cross.*page".to_string(),
            reject_pattern: r"panic!\(.*page break".to_string(),
        },
        ModalityMapping {
            cue: "temporary identity".to_string(),
            test_pattern: "soft_fact|identity".to_string(),
            reject_pattern: r"panic!\(.*temporary identity".to_string(),
        },
    ]
}

pub fn load_modality_map(path: &Path) -> Result<Vec<ModalityMapping>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rows = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 2 {
            return Err(format!(
                "{}:{}: expected `cue\\ttest_pattern[\\treject_pattern]`",
                path.display(),
                idx + 1
            ));
        }
        rows.push(ModalityMapping {
            cue: parts[0].trim().to_string(),
            test_pattern: parts[1].trim().to_string(),
            reject_pattern: parts
                .get(2)
                .map(|s| s.trim().to_string())
                .unwrap_or_default(),
        });
    }
    Ok(rows)
}

fn split_line_sentences(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if matches!(bytes[i], b'.' | b'!' | b'?')
            && i + 1 < bytes.len()
            && bytes[i + 1].is_ascii_whitespace()
        {
            let slice = line[start..=i].trim();
            if !slice.is_empty() {
                out.push(slice.to_string());
            }
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            start = i;
            continue;
        }
        i += 1;
    }
    let tail = line[start..].trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    out
}

fn extract_modal_sentences(text: &str) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("```") {
            continue;
        }
        for sent in split_line_sentences(line) {
            if contains_word_ci(&sent, "must") {
                out.push((idx + 1, "must".to_string(), sent));
            } else if contains_word_ci(&sent, "should") {
                out.push((idx + 1, "should".to_string(), sent));
            } else if contains_word_ci(&sent, "may") {
                out.push((idx + 1, "may".to_string(), sent));
            }
        }
    }
    out
}

fn unescape_literal(part: &str) -> String {
    let mut out = String::with_capacity(part.len());
    let mut chars = part.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && let Some(next) = chars.next()
        {
            out.push(next);
            continue;
        }
        out.push(ch);
    }
    out
}

/// Case-insensitive matcher supporting `|` alternation and `.*` wildcards.
fn pattern_matches(line: &str, pattern: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    let lower = line.to_lowercase();
    for branch in pattern.split('|') {
        let mut cursor = 0usize;
        let mut ok = true;
        for part in branch.split(".*") {
            let needle = unescape_literal(part).to_lowercase();
            if needle.is_empty() {
                continue;
            }
            if let Some(pos) = lower[cursor..].find(&needle) {
                cursor += pos + needle.len();
            } else {
                ok = false;
                break;
            }
        }
        if ok {
            return true;
        }
    }
    false
}

fn collect_rust_files(root: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut all = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if path.is_dir() {
                if name != "target" && !name.starts_with('.') {
                    stack.push(path);
                }
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                all.push(path);
            }
        }
    }
    all.sort();
    let mut tests = Vec::new();
    let mut src = Vec::new();
    for path in all {
        if path.components().any(|c| c.as_os_str() == "tests") {
            tests.push(path);
        } else {
            src.push(path);
        }
    }
    (tests, src)
}

fn find_pattern_in_files(
    paths: &[PathBuf],
    pattern: &str,
    root: &Path,
    skip_cfg_test: bool,
) -> Option<String> {
    if pattern.is_empty() {
        return None;
    }
    for path in paths {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        for (idx, line) in text.lines().enumerate() {
            if skip_cfg_test && line.trim().starts_with("#[cfg(test)]") {
                break;
            }
            if pattern_matches(line, pattern) {
                let rel = path.strip_prefix(root).unwrap_or(path);
                return Some(format!("{}:{}", rel.display(), idx + 1));
            }
        }
    }
    None
}

/// Evaluate specification modal sentences (`must`/`should`/`may`) against Rust
/// source and test files under `root` through a declared mapping.
pub fn check_modality(
    spec_path: &Path,
    mapping: &[ModalityMapping],
    root: &Path,
) -> Result<ModalityReport, String> {
    let text =
        fs::read_to_string(spec_path).map_err(|e| format!("{}: {e}", spec_path.display()))?;
    let modals = extract_modal_sentences(&text);
    let (test_files, src_files) = collect_rust_files(root);

    let mut mapped = Vec::new();
    let mut refused = Vec::new();
    let mut violations = Vec::new();

    for (line, modality, sentence) in modals {
        let low = sentence.to_lowercase();
        let Some(hit) = mapping.iter().find(|m| low.contains(&m.cue.to_lowercase())) else {
            refused.push(RefusedModal {
                line,
                modality,
                sentence,
            });
            continue;
        };
        if modality == "must" || modality == "should" {
            let witness = find_pattern_in_files(&test_files, &hit.test_pattern, root, false)
                .or_else(|| find_pattern_in_files(&src_files, &hit.test_pattern, root, false));
            let ok = witness.is_some();
            let entry = MappedModal {
                line,
                modality,
                cue: hit.cue.clone(),
                sentence,
                cite: witness,
                ok,
            };
            if !ok {
                violations.push(entry.clone());
            }
            mapped.push(entry);
        } else {
            let rejected_at = find_pattern_in_files(&src_files, &hit.reject_pattern, root, true);
            let ok = rejected_at.is_none();
            let entry = MappedModal {
                line,
                modality,
                cue: hit.cue.clone(),
                sentence,
                cite: rejected_at,
                ok,
            };
            if !ok {
                violations.push(entry.clone());
            }
            mapped.push(entry);
        }
    }

    let total = mapped.len() + refused.len();
    let refusal_rate = if total == 0 {
        0.0
    } else {
        refused.len() as f64 / total as f64
    };
    Ok(ModalityReport {
        spec: spec_path.display().to_string(),
        total_modals: total,
        mapped,
        refused,
        violations,
        refusal_rate,
    })
}

// ---------------------------------------------------------------------------
// 3. Policy check (AGENTS.md / spec obligation vs Cargo.toml workspace)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyViolation {
    pub member: String,
    pub manifest_line: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyReport {
    pub policy_file: String,
    pub policy_line: usize,
    pub policy_sentence: String,
    pub manifest_file: String,
    pub total_members: usize,
    pub violations: Vec<PolicyViolation>,
}

impl PolicyReport {
    pub fn to_json(&self) -> Value {
        json!({
            "policy_file": self.policy_file,
            "policy_line": self.policy_line,
            "policy_sentence": self.policy_sentence,
            "manifest_file": self.manifest_file,
            "total_members": self.total_members,
            "ok": self.violations.is_empty(),
            "violations": self.violations.iter().map(|v| json!({
                "member": v.member,
                "manifest_line": v.manifest_line,
            })).collect::<Vec<_>>(),
        })
    }

    pub fn format_text(&self) -> String {
        let policy_name = Path::new(&self.policy_file)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&self.policy_file);
        let manifest_name = Path::new(&self.manifest_file)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&self.manifest_file);
        let mut out = format!(
            "policy: {policy_name}:{}  {}\n",
            self.policy_line, self.policy_sentence
        );
        if self.violations.is_empty() {
            out.push_str("ok: `members` covers every crate\n");
        } else {
            for v in &self.violations {
                let loc = v
                    .manifest_line
                    .map(|l| format!("{manifest_name}:{l}"))
                    .unwrap_or_else(|| manifest_name.to_string());
                out.push_str(&format!(
                    "violation: {} is not covered by `members` ({loc})\n",
                    v.member
                ));
            }
            out.push_str(&format!(
                "{} of {} crates uncovered\n",
                self.violations.len(),
                self.total_members
            ));
        }
        out
    }
}

/// Extract a TOML string array `key = [ "a", "b" ]` inside `[workspace]`.
fn parse_workspace_array(manifest: &str, key: &str) -> Result<Vec<String>, String> {
    let mut in_workspace = false;
    let mut collecting = false;
    let mut buf = String::new();
    for raw in manifest.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_workspace = line == "[workspace]";
            if collecting {
                break;
            }
            continue;
        }
        if !in_workspace {
            continue;
        }
        if !collecting {
            if let Some(rest) = line.strip_prefix(key) {
                let rest = rest.trim_start();
                if let Some(after_eq) = rest.strip_prefix('=') {
                    let after_eq = after_eq.trim_start();
                    if let Some(inside) = after_eq.strip_prefix('[') {
                        collecting = true;
                        if let Some(end) = inside.find(']') {
                            buf.push_str(&inside[..end]);
                            break;
                        }
                        buf.push_str(inside);
                    }
                }
            }
        } else if let Some(end) = line.find(']') {
            buf.push_str(&line[..end]);
            break;
        } else {
            buf.push_str(line);
        }
    }
    if !collecting {
        return Err(format!("manifest: missing `[workspace]` `{key}`"));
    }
    let mut items = Vec::new();
    let mut chars = buf.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let mut val = String::new();
            for next in chars.by_ref() {
                if next == quote {
                    break;
                }
                val.push(next);
            }
            items.push(val);
        }
    }
    Ok(items)
}

/// The policy sentence that states the virtual-workspace obligation.
fn virtual_workspace_sentence(policy: &str) -> Option<(usize, &str)> {
    policy
        .lines()
        .enumerate()
        .find(|(_, line)| line.contains("virtual workspace") && line.contains("crates/*"))
}

/// The line that sets `default-members`, if any. A virtual workspace has none.
fn default_members_line(manifest: &str) -> Option<usize> {
    manifest
        .lines()
        .position(|line| line.trim_start().starts_with("default-members"))
}

/// Check the declared virtual-workspace policy in `policy_path` against
/// `[workspace]` `members` in `manifest_path`: the manifest must not set
/// `default-members`, and `members` must carry a glob that covers the crates.
pub fn check_policy(policy_path: &Path, manifest_path: &Path) -> Result<PolicyReport, String> {
    let policy =
        fs::read_to_string(policy_path).map_err(|e| format!("{}: {e}", policy_path.display()))?;
    let manifest = fs::read_to_string(manifest_path)
        .map_err(|e| format!("{}: {e}", manifest_path.display()))?;

    let Some((index, line)) = virtual_workspace_sentence(&policy) else {
        return Err("refused: no obligation about a virtual workspace in the policy".to_string());
    };
    let policy_line = index + 1;
    let policy_sentence = line.trim().trim_start_matches("> ").trim().to_string();

    let members = parse_workspace_array(&manifest, "members")?;
    let mut violations = Vec::new();
    if let Some(line) = default_members_line(&manifest) {
        violations.push(PolicyViolation {
            member: "default-members".to_string(),
            manifest_line: Some(line + 1),
        });
    }
    if !members.iter().any(|member| member.contains('*')) {
        violations.push(PolicyViolation {
            member: "members".to_string(),
            manifest_line: manifest
                .lines()
                .position(|line| line.trim_start().starts_with("members"))
                .map(|line| line + 1),
        });
    }

    Ok(PolicyReport {
        policy_file: policy_path.display().to_string(),
        policy_line,
        policy_sentence,
        manifest_file: manifest_path.display().to_string(),
        total_members: members.len(),
        violations,
    })
}

/// One structural predicate checked against the workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuralFinding {
    pub predicate: String,
    pub policy_file: String,
    pub policy_line: usize,
    pub policy_sentence: String,
    pub code_file: String,
    pub code_line: Option<usize>,
    pub detail: String,
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StructuralReport {
    pub policy_file: String,
    pub root: String,
    pub checked_manifests: usize,
    pub findings: Vec<StructuralFinding>,
    /// `(predicate, reason)` for a policy sentence that could not be mapped.
    pub refused: Vec<(String, String)>,
}

impl StructuralReport {
    pub fn violations(&self) -> usize {
        self.findings.iter().filter(|finding| !finding.ok).count()
    }

    pub fn predicates(&self) -> usize {
        let found: BTreeSet<&str> = self
            .findings
            .iter()
            .map(|finding| finding.predicate.as_str())
            .collect();
        found.len() + self.refused.len()
    }

    pub fn to_json(&self) -> Value {
        json!({
            "policy_file": self.policy_file,
            "root": self.root,
            "checked_manifests": self.checked_manifests,
            "predicates": self.predicates(),
            "violations": self.violations(),
            "ok": self.violations() == 0 && self.refused.is_empty(),
            "refused": self.refused.iter().map(|(predicate, reason)| json!({
                "predicate": predicate,
                "reason": reason,
            })).collect::<Vec<_>>(),
            "findings": self.findings.iter().map(|finding| json!({
                "predicate": finding.predicate,
                "policy_file": finding.policy_file,
                "policy_line": finding.policy_line,
                "policy_sentence": finding.policy_sentence,
                "code_file": finding.code_file,
                "code_line": finding.code_line,
                "detail": finding.detail,
                "ok": finding.ok,
            })).collect::<Vec<_>>(),
        })
    }

    pub fn format_text(&self) -> String {
        let mut out = format!("structural policy: {} ↔ {}\n", self.policy_file, self.root);
        for finding in &self.findings {
            let code = finding
                .code_line
                .map(|line| format!("{}:{line}", finding.code_file))
                .unwrap_or_else(|| finding.code_file.clone());
            if finding.ok {
                out.push_str(&format!(
                    "  ok: {} — {} ({code}) [{}:{}]\n",
                    finding.predicate, finding.detail, finding.policy_file, finding.policy_line
                ));
            } else {
                out.push_str(&format!(
                    "  violation: {} — {} ({code}) [{}:{}]\n",
                    finding.predicate, finding.detail, finding.policy_file, finding.policy_line
                ));
            }
        }
        for (predicate, reason) in &self.refused {
            out.push_str(&format!("  refused: {predicate} — {reason}\n"));
        }
        out.push_str(&format!(
            "{}/{} predicates mapped; {} refused; {} manifests\n",
            self.predicates() - self.refused.len(),
            self.predicates(),
            self.refused.len(),
            self.checked_manifests
        ));
        out
    }
}

/// Check the declared structural policies in `policy_path` against `root`:
/// `core_cpu_only` (no `wgpu`/`bevy`/`rheo-dzog` dependency) and
/// `default_members` (every workspace member is a default member). Each
/// finding cites the policy line and the code line.
pub fn check_structural(
    policy_path: &Path,
    root: &Path,
    public_tested: bool,
) -> Result<StructuralReport, String> {
    let policy =
        fs::read_to_string(policy_path).map_err(|e| format!("{}: {e}", policy_path.display()))?;
    let root_manifest_path = root.join("Cargo.toml");
    let root_manifest = fs::read_to_string(&root_manifest_path)
        .map_err(|e| format!("{}: {e}", root_manifest_path.display()))?;
    let members = parse_workspace_array(&root_manifest, "members")?;
    let mut crates: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(root.join("crates")) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.join("Cargo.toml").is_file()
                && let Some(name) = path.file_name().and_then(|name| name.to_str())
            {
                crates.push(format!("crates/{name}"));
            }
        }
    }
    crates.sort();

    let mut manifests = vec![("Cargo.toml".to_string(), root_manifest.clone())];
    for krate in &crates {
        let relative = format!("{krate}/Cargo.toml");
        if let Ok(text) = fs::read_to_string(root.join(&relative)) {
            manifests.push((relative, text));
        }
    }

    let mut findings = Vec::new();
    let mut refused = Vec::new();

    let cpu_sentence = policy.lines().enumerate().find(|(_, line)| {
        line.contains("no `wgpu`") || line.contains("no `bevy`") || line.contains("no `rheo-dzog`")
    });
    if let Some((index, line)) = cpu_sentence {
        let mut violations = 0usize;
        for (file, text) in &manifests {
            for (code_line, dependency) in forbidden_dependencies(text) {
                violations += 1;
                findings.push(StructuralFinding {
                    predicate: "core_cpu_only".to_string(),
                    policy_file: policy_path.display().to_string(),
                    policy_line: index + 1,
                    policy_sentence: clean_policy_line(line),
                    code_file: file.clone(),
                    code_line: Some(code_line),
                    detail: format!("forbidden dependency `{dependency}`"),
                    ok: false,
                });
            }
        }
        if violations == 0 {
            findings.push(StructuralFinding {
                predicate: "core_cpu_only".to_string(),
                policy_file: policy_path.display().to_string(),
                policy_line: index + 1,
                policy_sentence: clean_policy_line(line),
                code_file: "Cargo.toml".to_string(),
                code_line: None,
                detail: format!("no forbidden dependency in {} manifests", manifests.len()),
                ok: true,
            });
        }
    } else {
        refused.push((
            "core_cpu_only".to_string(),
            "no `wgpu`/`bevy`/`rheo-dzog` sentence in the policy".to_string(),
        ));
    }

    if let Some((index, line)) = virtual_workspace_sentence(&policy) {
        let covered = |krate: &str| {
            members.iter().any(|member| {
                member == krate
                    || member
                        .strip_suffix('*')
                        .is_some_and(|prefix| krate.starts_with(prefix))
            })
        };
        let mut violations = 0usize;
        for krate in &crates {
            if covered(krate) {
                continue;
            }
            violations += 1;
            findings.push(StructuralFinding {
                predicate: "workspace_members".to_string(),
                policy_file: policy_path.display().to_string(),
                policy_line: index + 1,
                policy_sentence: clean_policy_line(line),
                code_file: "Cargo.toml".to_string(),
                code_line: root_manifest
                    .lines()
                    .position(|source| source.trim_start().starts_with("members"))
                    .map(|line| line + 1),
                detail: format!("`{krate}` is a crate but no `members` pattern covers it"),
                ok: false,
            });
        }
        if let Some(default_line) = default_members_line(&root_manifest) {
            violations += 1;
            findings.push(StructuralFinding {
                predicate: "workspace_members".to_string(),
                policy_file: policy_path.display().to_string(),
                policy_line: index + 1,
                policy_sentence: clean_policy_line(line),
                code_file: "Cargo.toml".to_string(),
                code_line: Some(default_line + 1),
                detail: "`default-members` is set; a virtual workspace defaults to every member"
                    .to_string(),
                ok: false,
            });
        }
        if violations == 0 {
            findings.push(StructuralFinding {
                predicate: "workspace_members".to_string(),
                policy_file: policy_path.display().to_string(),
                policy_line: index + 1,
                policy_sentence: clean_policy_line(line),
                code_file: "Cargo.toml".to_string(),
                code_line: None,
                detail: format!("all {} crates are covered by `members`", crates.len()),
                ok: true,
            });
        }
    } else {
        refused.push((
            "workspace_members".to_string(),
            "no virtual-workspace sentence in the policy".to_string(),
        ));
    }

    if public_tested {
        refused.push((
            "public_tested".to_string(),
            "the code scan is owned by the CLI/host; run `rheo report <dir>` (the reader does not link plugin-lsp)".to_string(),
        ));
    }

    Ok(StructuralReport {
        policy_file: policy_path.display().to_string(),
        root: root.display().to_string(),
        checked_manifests: manifests.len(),
        findings,
        refused,
    })
}

fn clean_policy_line(line: &str) -> String {
    line.trim()
        .trim_start_matches('>')
        .trim()
        .trim_start_matches('-')
        .trim()
        .trim_matches('*')
        .trim()
        .to_string()
}

/// Dependency lines in a manifest section whose header contains
/// `dependencies`; the package name is before `=` or `.`.
fn forbidden_dependencies(manifest: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut in_dependencies = false;
    for (index, raw) in manifest.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_dependencies = line.contains("dependencies");
            continue;
        }
        if !in_dependencies || line.is_empty() {
            continue;
        }
        let name = line.split(['=', '.']).next().unwrap_or("").trim();
        if name == "wgpu" || name == "rheo-dzog" || name == "bevy" || name.starts_with("bevy_") {
            out.push((index + 1, name.to_string()));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// 4. Prose compaction projection
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SentenceClass {
    Essential,
    Duplicate,
    /// A claim a retained compound claim derives (`and-elimination`); the
    /// sentence is removed only with the derivation as the invariance witness.
    Entailed,
    Scaffolding,
    /// A speculative/hedged claim: visible and kept, never cut.
    Candidate,
    Unparsed,
}

/// Why a compact sentence is unparsed. Structural causes stay data; a
/// `NoVerb` or `NoTerminal` cause is a reader gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoverageCause {
    Code,
    Table,
    Heading,
    PageFurniture,
    NoVerb,
    NoTerminal,
    NotDeclarative,
    /// The reader projected a claim but the graph did not admit it.
    ClaimCandidate,
    ClaimSpeculative,
    ClaimNegative,
    ClaimRelationRefused,
    ClaimParseMissCopular,
    ClaimParseMissNegative,
    ClaimParseMissAuxiliary,
    ClaimParseMissNoShape,
    ClaimShapeMiss,
    ClaimSeamMiss,
    ClaimIndexMiss,
    /// The sentence is led by a subordinating conjunction: a complex
    /// sentence, not a simple claim.
    SubordinateClause,
    /// `Other` residue, subdivided by surface shape: the sentence did
    /// not parse and matches no named cause above.
    OtherSymbolLed,
    OtherNumeric,
    OtherShortFragment,
    OtherCodeBraces,
    OtherBracketed,
    Other,
}

impl CoverageCause {
    pub fn label(self) -> &'static str {
        match self {
            CoverageCause::Code => "code",
            CoverageCause::Table => "table",
            CoverageCause::Heading => "heading",
            CoverageCause::PageFurniture => "page_furniture",
            CoverageCause::NoVerb => "no_verb",
            CoverageCause::NoTerminal => "no_terminal",
            CoverageCause::NotDeclarative => "not_declarative",
            CoverageCause::ClaimCandidate => "claim_candidate",
            CoverageCause::ClaimSpeculative => "claim_speculative",
            CoverageCause::ClaimNegative => "claim_negative",
            CoverageCause::ClaimRelationRefused => "claim_relation_refused",
            CoverageCause::ClaimParseMissCopular => "claim_copula_miss",
            CoverageCause::ClaimParseMissNegative => "claim_negative_miss",
            CoverageCause::ClaimParseMissAuxiliary => "claim_auxiliary_miss",
            CoverageCause::ClaimParseMissNoShape => "claim_no_shape_miss",
            CoverageCause::ClaimShapeMiss => "claim_shape_miss",
            CoverageCause::ClaimSeamMiss => "claim_seam_miss",
            CoverageCause::ClaimIndexMiss => "claim_index_miss",
            CoverageCause::SubordinateClause => "subordinate_clause",
            CoverageCause::OtherSymbolLed => "other_symbol_led",
            CoverageCause::OtherNumeric => "other_numeric",
            CoverageCause::OtherShortFragment => "other_short_fragment",
            CoverageCause::OtherCodeBraces => "other_code_braces",
            CoverageCause::OtherBracketed => "other_bracketed",
            CoverageCause::Other => "other",
        }
    }
}

/// The one next step a coverage cause names: structural causes are
/// correct abstentions; reader-gap causes name their candidate law;
/// claim-shape causes are queued candidates, never admissions.
pub fn coverage_next(cause: CoverageCause) -> &'static str {
    match cause {
        CoverageCause::Code
        | CoverageCause::Table
        | CoverageCause::Heading
        | CoverageCause::PageFurniture => "correct structural abstention",
        CoverageCause::NoVerb => "fragment role assignment (already assessed)",
        CoverageCause::NoTerminal => "completeness candidate: join to the governing sentence",
        CoverageCause::NotDeclarative => "question/imperative: clarification-oracle candidate",
        CoverageCause::ClaimCandidate => {
            "candidate class by design (rule 29); admission needs its own gate"
        }
        CoverageCause::ClaimSpeculative => {
            "hedged claim: correct abstention unless attested elsewhere"
        }
        CoverageCause::ClaimNegative => "negative-shape candidate (precision-gated class)",
        CoverageCause::ClaimRelationRefused => {
            "relation-class candidate (precision-gated; never whole parsed set)"
        }
        CoverageCause::ClaimParseMissCopular
        | CoverageCause::ClaimParseMissNegative
        | CoverageCause::ClaimParseMissAuxiliary
        | CoverageCause::ClaimParseMissNoShape => "parse-shape candidate (labelled sample first)",
        CoverageCause::ClaimShapeMiss => "shape-admission candidate (precision-gated)",
        CoverageCause::ClaimSeamMiss => "seam-resolution candidate",
        CoverageCause::ClaimIndexMiss => "index-admission candidate",
        CoverageCause::SubordinateClause => {
            "subordinate-clause candidate (governing-clause trim family)"
        }
        CoverageCause::OtherSymbolLed
        | CoverageCause::OtherNumeric
        | CoverageCause::OtherBracketed => "correct structural abstention (symbol/numeric residue)",
        CoverageCause::OtherShortFragment => "fragment role assignment (already assessed)",
        CoverageCause::OtherCodeBraces => "correct structural abstention (code-shaped residue)",
        CoverageCause::Other => "assess shape; no lawful conversion named",
    }
}

pub const COVERAGE_CAUSES: &[CoverageCause] = &[
    CoverageCause::Code,
    CoverageCause::Table,
    CoverageCause::Heading,
    CoverageCause::PageFurniture,
    CoverageCause::NoVerb,
    CoverageCause::NoTerminal,
    CoverageCause::NotDeclarative,
    CoverageCause::ClaimCandidate,
    CoverageCause::ClaimSpeculative,
    CoverageCause::ClaimNegative,
    CoverageCause::ClaimRelationRefused,
    CoverageCause::ClaimParseMissCopular,
    CoverageCause::ClaimParseMissNegative,
    CoverageCause::ClaimParseMissAuxiliary,
    CoverageCause::ClaimParseMissNoShape,
    CoverageCause::ClaimShapeMiss,
    CoverageCause::ClaimSeamMiss,
    CoverageCause::ClaimIndexMiss,
    CoverageCause::SubordinateClause,
    CoverageCause::OtherSymbolLed,
    CoverageCause::OtherNumeric,
    CoverageCause::OtherShortFragment,
    CoverageCause::OtherCodeBraces,
    CoverageCause::OtherBracketed,
    CoverageCause::Other,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoverageCount {
    pub cause: CoverageCause,
    pub sentences: usize,
    pub chars: usize,
}

fn coverage_cause(reason: &str) -> CoverageCause {
    match reason {
        "code fence" => CoverageCause::Code,
        "table row" => CoverageCause::Table,
        "heading" | "horizontal rule" => CoverageCause::Heading,
        "no claim in the declared verb lexicon" => CoverageCause::NoVerb,
        "subordinate clause, not a simple claim" => CoverageCause::SubordinateClause,
        "no terminal period" => CoverageCause::NoTerminal,
        "not a declarative claim" => CoverageCause::NotDeclarative,
        _ => CoverageCause::Other,
    }
}

/// Subdivide the `Other` residue by surface shape: bracketed spans,
/// symbol-led lines, numeric-only spans, code-braced spans, and short
/// fragments are structural residue; the rest stays `Other`.
fn other_subcause(text: &str) -> CoverageCause {
    let text = text.trim();

    if text.starts_with('[') && text.contains(']') {
        return CoverageCause::OtherBracketed;
    }
    if text.chars().next().is_some_and(|ch| {
        matches!(
            ch,
            '=' | '('
                | ')'
                | '{'
                | '}'
                | '<'
                | '>'
                | '|'
                | '/'
                | '\\'
                | '*'
                | '+'
                | '-'
                | '#'
                | '_'
                | '.'
                | ','
                | ';'
                | ':'
        )
    }) {
        return CoverageCause::OtherSymbolLed;
    }
    if !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_digit() || ch.is_whitespace() || !ch.is_ascii_alphabetic())
    {
        return CoverageCause::OtherNumeric;
    }
    if text.contains('{') || text.contains('}') || text.contains(":=") || text.contains("=>") {
        return CoverageCause::OtherCodeBraces;
    }
    if text.split_whitespace().count() <= 3 {
        return CoverageCause::OtherShortFragment;
    }
    CoverageCause::Other
}

fn fallback_cause(sentence: &str) -> CoverageCause {
    let text = sentence.trim();
    if text.starts_with("```") || text.starts_with("~~~") {
        CoverageCause::Code
    } else if text.starts_with('#') {
        CoverageCause::Heading
    } else if text.starts_with('|') {
        CoverageCause::Table
    } else if is_page_furniture(text) {
        CoverageCause::PageFurniture
    } else if text.ends_with('?') || text.ends_with('!') {
        CoverageCause::NotDeclarative
    } else if !text.ends_with('.') {
        CoverageCause::NoTerminal
    } else {
        other_subcause(text)
    }
}

/// Partition the reader's empty parse by the cue that is missing. The order is
/// deliberate: a copular negative is a negative miss first, because the
/// negation is what the reader failed to project.
fn parse_miss_cause(sentence: &str) -> CoverageCause {
    // A sentence that did not parse is not always a claim shape: a heading, a
    // link fragment, a fenced token, or a very short fragment is a boundary or
    // scaffolding, and counting it as `claim_no_shape` hid where the real
    // shapes are. Measured on `docs/philosophy.md`: the no-shape class was led
    // by `### Heading` lines and `](https://…)` fragments.
    let trimmed = sentence.trim();
    let words = trimmed.split_whitespace().count();
    if trimmed.starts_with('#') || (trimmed.ends_with(':') && words <= 12) {
        return CoverageCause::Heading;
    }
    if trimmed.contains("://")
        || trimmed.contains("](")
        || trimmed.contains("</")
        || trimmed.contains("www.")
    {
        return CoverageCause::OtherBracketed;
    }
    if trimmed.contains('{') || trimmed.contains('}') || trimmed.contains('`') {
        return CoverageCause::OtherCodeBraces;
    }
    if words < 5 {
        return CoverageCause::OtherShortFragment;
    }
    let tokens = crate::reader::tokenize(sentence);
    let has = |words: &[&str]| tokens.iter().any(|token| words.contains(&token.as_str()));
    if has(&["not", "never", "no", "none", "without", "cannot"])
        || tokens.iter().any(|token| token.contains("n't"))
    {
        CoverageCause::ClaimParseMissNegative
    } else if has(&["is", "are", "was", "were", "be", "been", "being"]) {
        CoverageCause::ClaimParseMissCopular
    } else if has(&[
        "has", "have", "had", "can", "will", "would", "could", "should", "may", "might", "must",
        "do", "does", "did",
    ]) {
        CoverageCause::ClaimParseMissAuxiliary
    } else {
        CoverageCause::ClaimParseMissNoShape
    }
}

#[cfg(test)]
mod cause_tests {
    use super::*;

    /// The word-boundary predicate the effect census uses: case-insensitive,
    /// whole-word, and an empty needle is false. A break (substring match or
    /// case-sensitive match) fails here; `ops` calls it in production.
    #[test]
    fn contains_word_ci_matches_whole_words_case_insensitively() {
        assert!(contains_word_ci("We MUST act", "must"));
        assert!(!contains_word_ci("mustard", "must"));
        assert!(!contains_word_ci("We must act", "may"));
        assert!(!contains_word_ci("We must act", ""));
    }

    #[test]
    fn a_heading_or_link_is_not_a_claim_shape() {
        assert_eq!(
            parse_miss_cause("### Form that organizes activity").label(),
            "heading"
        );
        assert_eq!(
            parse_miss_cause("His [account](https://example.org/x) develops this").label(),
            "other_bracketed"
        );
        assert_eq!(parse_miss_cause("a b c").label(), "other_short_fragment");
        assert_eq!(
            parse_miss_cause("Process-oriented thinking reverses a familiar explanatory order")
                .label(),
            "claim_no_shape_miss"
        );
    }
}

fn claim_not_admitted_cause(
    sentence: &str,
    page: usize,
    candidates: &BTreeSet<String>,
    graph_keys: &BTreeSet<(String, String, String)>,
    wordnet: &WordNet,
) -> CoverageCause {
    if candidates.contains(&sentence_key(sentence)) {
        return CoverageCause::ClaimCandidate;
    }
    let parses =
        crate::patterns::parse_sentence_with_wordnet(sentence, page, wordnet.verb_forms(), wordnet);
    if parses.is_empty() {
        return parse_miss_cause(sentence);
    }
    if parses
        .iter()
        .any(|parse| parse.negative && parse.pattern != "rule")
    {
        return CoverageCause::ClaimNegative;
    }
    if crate::graph::speculative(sentence, wordnet) {
        return CoverageCause::ClaimSpeculative;
    }
    if parses.iter().any(|parse| {
        matches!(
            parse.pattern.as_str(),
            "relation_active" | "relation_passive" | "relation_reported"
        )
    }) {
        return CoverageCause::ClaimRelationRefused;
    }
    let admitted_shape = |pattern: &str| {
        matches!(
            pattern,
            "definition"
                | "instance"
                | "property"
                | "value"
                | "state"
                | "requires"
                | "depends_on"
                | "has"
                | "negative_definition"
                | "particular_definition"
                | "particular_negative"
                | "rule"
        )
    };
    if !parses.iter().any(|parse| admitted_shape(&parse.pattern)) {
        return CoverageCause::ClaimShapeMiss;
    }
    if parses.iter().any(|parse| {
        graph_keys.contains(&(
            normalize_claim_term(&parse.subject),
            parse.verb.clone(),
            normalize_claim_term(&parse.object),
        ))
    }) {
        return CoverageCause::ClaimSeamMiss;
    }
    CoverageCause::ClaimIndexMiss
}

/// The closed connective classes for the prose-law coverage table. A rule id
/// that does not map here is a new class and must be added, not hidden.
/// A closed class of collective adjectives. A member is not distributed over
/// its class (`All men are numerous` does not make one man numerous), so the
/// property-instantiation law refuses it by name. A collective outside this
/// list is a named gap, not a silent over-derivation.
const COLLECTIVE_PROPERTIES: &[&str] = &[
    "numerous",
    "many",
    "few",
    "several",
    "various",
    "countless",
    "myriad",
    "manifold",
    "numberless",
    "innumerable",
];

pub const PROSE_LAW_CLASSES: &[&str] = &[
    "identity",
    "conjunction",
    "implication",
    "comparative",
    "quantifier",
    "temporal",
    "causal",
];

/// The connective a fired entailment belongs to. `identity` is the duplicate
/// law; `and-elimination` is conjunction. Every other class is a named gap
/// until a rule fires.
pub fn prose_law_class(rule: &str) -> &str {
    match rule {
        "identity" => "identity",
        "and-elimination" => "conjunction",
        "definitional-subsumption" => "implication",
        "set-definitional-subsumption" => "implication",
        other => other,
    }
}

impl SentenceClass {
    pub fn label(self) -> &'static str {
        match self {
            SentenceClass::Essential => "essential",
            SentenceClass::Duplicate => "duplicate",
            SentenceClass::Entailed => "entailed",
            SentenceClass::Scaffolding => "scaffolding",
            SentenceClass::Candidate => "candidate",
            SentenceClass::Unparsed => "unparsed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactSentence {
    pub page: usize,
    /// Page-local source line, for coverage mapping.
    pub line: usize,
    pub sentence: String,
    pub class: SentenceClass,
    pub first_page: Option<usize>,
    pub reason: String,
    /// Why the sentence is unparsed (or a candidate); `None` for admitted
    /// classes. The aggregate is `coverage`; this is the per-sentence cause.
    pub cause: Option<CoverageCause>,
}

/// One cut, with the derivation the renderer writes beside it. The sentence is
/// the source's; the reason is the proof or the layout class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cut {
    pub page: usize,
    pub class: SentenceClass,
    pub reason: String,
    pub sentence: String,
    pub first_page: Option<usize>,
}

impl Cut {
    fn rows(sents: &[CompactSentence]) -> Vec<Self> {
        sents
            .iter()
            .filter(|sentence| {
                matches!(
                    sentence.class,
                    SentenceClass::Duplicate | SentenceClass::Entailed | SentenceClass::Scaffolding
                )
            })
            .map(|sentence| Cut {
                page: sentence.page,
                class: sentence.class,
                reason: sentence.reason.clone(),
                sentence: sentence.sentence.clone(),
                first_page: sentence.first_page,
            })
            .collect()
    }
}

fn flat(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('`', "'")
}

fn short(text: &str, limit: usize) -> String {
    if text.chars().count() > limit {
        format!("{}…", text.chars().take(limit).collect::<String>())
    } else {
        text.to_string()
    }
}

/// A fenced appendix. A semantic cut (duplicate/entailed) gets its own line
/// and derivation; layout cuts (page furniture, meta-discourse) are grouped by
/// page and reason. The full sentence list is the `cuts` field. The fence is
/// inert to the claim reader, so the annotated render re-extracts soundly.
fn cut_ledger(cuts: &[Cut]) -> String {
    let semantic: Vec<&Cut> = cuts
        .iter()
        .filter(|cut| {
            matches!(
                cut.class,
                SentenceClass::Duplicate | SentenceClass::Entailed
            )
        })
        .collect();
    let mut layout: BTreeMap<(usize, String), usize> = BTreeMap::new();
    for cut in cuts {
        if cut.class == SentenceClass::Scaffolding {
            *layout.entry((cut.page, flat(&cut.reason))).or_default() += 1;
        }
    }
    if semantic.is_empty() && layout.is_empty() {
        return String::new();
    }
    let mut out = String::from("\n```text\nrheo cut ledger\n");
    for cut in semantic {
        out.push_str(&format!(
            "p{}: [{}] {} — {}\n",
            cut.page,
            cut.class.label(),
            short(&flat(&cut.sentence), 200),
            short(&flat(&cut.reason), 200)
        ));
    }
    for ((page, reason), count) in layout {
        out.push_str(&format!(
            "p{page}: {count} layout cut(s) — {}\n",
            short(&reason, 80)
        ));
    }
    out.push_str("```\n");
    out
}

/// A read's attested graph and derived body, loaded from cache. The graph is
/// the full document's; a chapter/page slice ignores it and rebuilds.
pub struct CachedRead<'a> {
    pub index: &'a index::IndexReport,
    pub graph: &'a graph::GraphReport,
    pub knowledge: Option<&'a DerivedKnowledge>,
}

/// The reader's derived body: the entailment edges, the class closure, and the
/// weed receipts. It carries no rendered text. A sidecar may persist it; a
/// derived edge is never `Observed`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DerivedKnowledge {
    pub entailments: Vec<Entailment>,
    pub closure: ClosureReport,
    pub weed: Vec<WeedFinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeedFinding {
    pub kind: String,
    pub page: Option<usize>,
    pub detail: String,
    /// The two cited spans for a contradiction/revision; empty for a numeric or
    /// dimensional finding that has no pair.
    pub left: Option<Citation>,
    pub right: Option<Citation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    pub page: usize,
    pub quote: String,
}

/// One illogicality or superfluity receipt: the two cited spans, the
/// derivation, the cut (when one exists), and the render's soundness. The same
/// shape is the projection of a code contract finding: subject/predicate/
/// polarity with two spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IllogicalityReceipt {
    pub kind: String,
    pub left: Option<Citation>,
    pub right: Option<Citation>,
    pub derivation: String,
    pub cut: Option<String>,
    pub sound: bool,
}

impl IllogicalityReceipt {
    /// Project a code contract finding into the same two-span receipt as a
    /// prose contradiction or duplicate. A refused check is a named refusal,
    /// not a finding.
    pub fn from_contract(
        verdict: &rheo_reason::contract::Verdict,
        doc: Option<&str>,
    ) -> Option<IllogicalityReceipt> {
        use rheo_reason::contract::Verdict;
        let citation = |span: &str, quote: Option<&str>| Citation {
            page: span
                .rsplit(':')
                .next()
                .and_then(|tail| tail.split_whitespace().next())
                .and_then(|line| line.parse().ok())
                .unwrap_or(0),
            quote: quote.unwrap_or(span).to_string(),
        };
        match verdict {
            Verdict::Violated {
                law,
                doc_span,
                source_span,
            } => Some(IllogicalityReceipt {
                kind: "contract".to_string(),
                left: Some(citation(doc_span, doc)),
                right: Some(citation(source_span, None)),
                derivation: format!("{law} contract"),
                cut: None,
                sound: true,
            }),
            Verdict::Refused(reason) => Some(IllogicalityReceipt {
                kind: "refusal".to_string(),
                left: None,
                right: None,
                derivation: reason.clone(),
                cut: None,
                sound: true,
            }),
            Verdict::Satisfied => None,
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "kind": self.kind,
            "left": self.left.as_ref().map(|c| json!({"page": c.page, "quote": c.quote})),
            "right": self.right.as_ref().map(|c| json!({"page": c.page, "quote": c.quote})),
            "derivation": self.derivation,
            "cut": self.cut,
            "sound": self.sound,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvarianceCheck {
    pub checked: bool,
    pub claims_before: usize,
    pub claims_after: usize,
    pub claim_diff: Vec<String>,
    pub events_before: usize,
    pub events_after: usize,
    pub event_diff: Vec<String>,
    pub numbers_before: usize,
    pub numbers_after: usize,
    pub number_diff: Vec<String>,
    pub sound: bool,
}

/// One proved entailment: a retained claim (or a rule) derives the conclusion
/// on the conclusion's interval. The pair is the witness; a caller that cuts
/// the conclusion must carry it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entailment {
    pub premise: String,
    pub rule_id: String,
    pub conclusion: String,
    pub page: usize,
    pub interval: String,
    pub witness: String,
}

/// A review-only near-duplicate pair. It is a candidate for a prose gap, not a
/// proof; nothing is removed on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearDuplicate {
    pub a_page: usize,
    pub a: String,
    pub b_page: usize,
    pub b: String,
    /// `intersection/smaller` as integers: a containment proof, not a score.
    pub containment: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompactOptions {
    pub chapter: Option<usize>,
    pub pages: Option<(usize, usize)>,
    /// Emit the lossy condensation (the admitted claim ledger) beside the
    /// lossless render. A condensation is never `sound`.
    pub condense: bool,
    /// Keep only the law core: definitions and normative sentences. Implies
    /// `condense`.
    pub core: bool,
    /// Build the span-cut condensation: cut unparsed/scaffolding/duplicate
    /// source spans, keep every candidate (rule 29), and restore any sentence
    /// the ledger diff names. The result is source bytes, not a reflow.
    pub span_cut: bool,
}

/// A sentence the span-cut retained because the ledger diff named it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanRetained {
    pub cause: &'static str,
    pub sentence: String,
}

/// A licence sample is a citation pointer, not a paragraph: collapse layout
/// and stop at 80 characters.
fn clean_sample(sentence: &str) -> String {
    let collapsed: String = sentence.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= 80 {
        return collapsed;
    }
    let cut: String = collapsed.chars().take(79).collect();
    format!("{cut}…")
}

/// A cause whose span the ledger ignores: the layout laws may remove it. One
/// predicate, shared by the cut and the licensed ceiling.
fn cuttable_cause(cause: CoverageCause) -> bool {
    // `Code` and `PageFurniture` are not cut causes. A fenced block is a
    // boundary, not a sentence (rule 270); a page marker is a page boundary and
    // a standalone page number classifies as no-verb/other, so neither cause
    // reaches the cut. Measured: both are 0 across 12 packed corpora including
    // a 60-page OCR slice with 183 standalone numbers. The laws are retired as
    // causes, not deleted from the licence table (a hypothetical cause maps).
    matches!(
        cause,
        CoverageCause::NoVerb
            | CoverageCause::NoTerminal
            | CoverageCause::NotDeclarative
            | CoverageCause::Other
    )
}

/// A neighbour whose removal can reclassify: a candidate, a table, a heading.
/// The layout boundary is retained with its neighbour.
fn is_layout_neighbour(sentence: &CompactSentence) -> bool {
    sentence.class == SentenceClass::Candidate
        || matches!(
            sentence.cause,
            Some(CoverageCause::Table) | Some(CoverageCause::Heading)
        )
}

/// One licensed class of removal: the cut law, the obligations the compaction
/// verifier discharged, and the count with one cited sample. The counts
/// partition the dropped sentences, so a class with no law is a visible hole in
/// the receipt rather than a silent removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutLicence {
    pub law: &'static str,
    pub cause: &'static str,
    pub obligations: &'static [&'static str],
    pub dropped: usize,
    pub chars: usize,
    pub sample_page: usize,
    pub sample: String,
}

/// The span-cut condensation: source bytes minus the verified cuts. It keeps
/// every candidate; only unparsed/scaffolding/duplicate spans are cut, and a
/// sentence named by the claim/event/number diff is restored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanCondensation {
    pub text: Option<String>,
    pub before_chars: usize,
    pub after_chars: usize,
    /// Basis points, so the report stays Eq and no float hides a one-cut change.
    pub reduction_bps: u32,
    pub sound: bool,
    pub iterations: usize,
    pub retained: Vec<SpanRetained>,
    /// Every dropped class with its law, obligations, count, and one citation.
    pub licences: Vec<CutLicence>,
    /// Sentences the render drops; the licences must sum to this.
    pub dropped: usize,
    /// The residual ledger diff when the cut is unsound, prefixed by kind.
    pub diffs: Vec<String>,
    pub refusal: Option<String>,
}

/// One dropped class in a condensation, with its size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CondensationDrop {
    pub class: String,
    pub sentences: usize,
    pub chars: usize,
}

/// A labelled, lossy projection: the admitted claim ledger with its citations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condensation {
    pub lossy: bool,
    /// The law-core selection: definitions and normative sentences only.
    pub core: bool,
    /// Antecedent sentences carried so a deictic opener has a referent.
    pub antecedents: usize,
    /// OCR equation law spans kept in the core (unparsed but law-bearing).
    pub law_spans: usize,
    /// Terms defined by the term-roster definitions.
    pub defined_terms: usize,
    /// Admitted claims whose subject or object head is a defined term.
    pub supported_claims: usize,
    /// Terms used by admitted claims but not defined, with their claim counts
    /// and `common`/`technical` kind.
    pub undefined_frontier: Vec<(String, usize, &'static str)>,
    pub kept_sentences: usize,
    pub kept_chars: usize,
    pub before_chars: usize,
    pub after_chars: usize,
    pub dropped: Vec<CondensationDrop>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureReport {
    /// Stated universal class definitions (the distinctions).
    pub direct: usize,
    /// Closure edges not stated (the rest the distinctions entail).
    pub derived: usize,
    /// Closure edges (direct + derived).
    pub covered: usize,
    /// Classes with no incoming edge (the top of the order).
    pub top: usize,
    /// Each derived link with its two-premise middle: `a -> c via b`.
    pub pairs: Vec<String>,
    /// The minimal direct edges whose closure equals the full closure.
    pub reduction: usize,
    /// Stated direct edges implied by a path of other direct edges.
    pub redundant: usize,
    /// Each redundant direct edge with its path's last middle.
    pub redundant_pairs: Vec<String>,
    /// Derived class properties: `a is p via b` (a class edge and b's
    /// class-level property). Read-only; the text does not state them.
    pub properties: Vec<String>,
    /// The number of derived class properties.
    pub property_derived: usize,
    /// A definite description resolved to a named term: `general order =
    /// implicate order`. An inferred reference, not a class edge.
    pub aliases: Vec<String>,
    /// Descriptions refused because no unique same-head referent carried the
    /// modifier.
    pub refused_aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactReport {
    pub scope_label: Option<String>,
    pub page_range: Option<(usize, usize)>,
    pub total_sentences: usize,
    pub essential_count: usize,
    pub duplicate_count: usize,
    pub scaffolding_count: usize,
    pub unparsed_count: usize,
    pub sentences: Vec<CompactSentence>,
    /// Every cut, with its derivation; the render appends them as a fenced
    /// ledger.
    pub cuts: Vec<Cut>,
    /// Fired entailment rules by connective; every `PROSE_LAW_CLASSES` row is
    /// present, including zeros.
    pub law_coverage: BTreeMap<String, usize>,
    pub weed_findings: Vec<WeedFinding>,
    pub entailments: Vec<Entailment>,
    /// Prose derivations (`when C, S` and an asserted `C` give `S`), each with
    /// the rule's citation and the premise's citation.
    pub derivations: Vec<rheo_reason::spec::Derivation>,
    pub entailed_count: usize,
    pub entailed_sentence_count: usize,
    /// The transitive class closure: stated distinctions and the rest they
    /// entail, whether or not the text states the rest.
    pub closure: ClosureReport,
    pub candidate_count: usize,
    /// Every unparsed sentence's coverage cause, with characters.
    pub coverage: Vec<CoverageCount>,
    /// Review-only near-duplicate candidates (`suggested`, never a cut).
    pub near_duplicates: Vec<NearDuplicate>,
    pub prose_gap_count: usize,
    /// The admitted claim rows behind the ledger, for measurement and review.
    pub claims: Vec<crate::graph::ClaimRow>,
    pub invariance: InvarianceCheck,
    /// A named refusal when the render is not sound; `None` on a sound render.
    pub refusal: Option<String>,
    /// The lossy condensation, when requested. It never claims soundness.
    pub condensation: Option<Condensation>,
    /// The span-cut condensation: source bytes minus the cuts whose removal
    /// leaves the ledger unchanged. Candidates are never cut (rule 29).
    pub span_cut: Option<SpanCondensation>,
    /// Characters the layout laws can remove without changing the ledger (an
    /// upper bound: boundary retention and the soundness restore remove some),
    /// and the same as basis points of the rendered source. The user-facing
    /// ceiling — a request above it is a labelled lossy condensation.
    pub licensed_chars: usize,
    pub licensed_bps: u32,
    /// The clean deletion render: the invariance witness.
    pub compacted_text: Option<String>,
    /// The same render plus the fenced cut ledger; the appendix is inert to
    /// the claim reader. This is the human render.
    pub annotated_text: Option<String>,
}

impl CompactReport {
    /// Every two-citation receipt: contradictions first, then each duplicate
    /// cut. A clean document has no receipts; that is a result, not a claim of
    /// success.
    pub fn illogicality_receipts(&self) -> Vec<IllogicalityReceipt> {
        let mut out = Vec::new();
        for finding in &self.weed_findings {
            if finding.kind != "contradiction" {
                continue;
            }
            if let (Some(left), Some(right)) = (&finding.left, &finding.right) {
                out.push(IllogicalityReceipt {
                    kind: "contradiction".to_string(),
                    left: Some(left.clone()),
                    right: Some(right.clone()),
                    derivation: "positive/negative polarity on one subject".to_string(),
                    cut: None,
                    sound: self.invariance.sound,
                });
            }
        }
        for cut in self
            .cuts
            .iter()
            .filter(|cut| cut.class == SentenceClass::Duplicate && cut.first_page.is_some())
        {
            let first_page = cut.first_page.unwrap_or(cut.page);
            let left = self
                .sentences
                .iter()
                .find(|sentence| sentence.page == first_page && sentence.sentence == cut.sentence)
                .map(|sentence| Citation {
                    page: sentence.page,
                    quote: sentence.sentence.clone(),
                })
                .or_else(|| {
                    // The duplicate's first occurrence may have been normalized
                    // differently; the cut still cites its first page and text.
                    Some(Citation {
                        page: first_page,
                        quote: cut.sentence.clone(),
                    })
                });
            out.push(IllogicalityReceipt {
                kind: "duplicate".to_string(),
                left,
                right: Some(Citation {
                    page: cut.page,
                    quote: cut.sentence.clone(),
                }),
                derivation: cut.reason.clone(),
                cut: Some(cut.sentence.clone()),
                sound: self.invariance.sound,
            });
        }
        out
    }

    /// One receipt: the first contradiction, else the first duplicate cut, else
    /// `none`.
    pub fn illogicality_receipt(&self) -> IllogicalityReceipt {
        self.illogicality_receipts()
            .into_iter()
            .next()
            .unwrap_or_else(|| IllogicalityReceipt {
                kind: "none".to_string(),
                left: None,
                right: None,
                derivation: "no contradiction or duplicate cut".to_string(),
                cut: None,
                sound: self.invariance.sound,
            })
    }

    pub fn to_json(&self, source: &str) -> Value {
        json!({
            "text": source,
            "scope": self.scope_label,
            "page_range": self.page_range.map(|(a, b)| json!([a, b])),
            "refusal": self.refusal,
            "counts": {
                "total": self.total_sentences,
                "essential": self.essential_count,
                "duplicate": self.duplicate_count,
                "scaffolding": self.scaffolding_count,
                "candidate": self.candidate_count,
                "unparsed": self.unparsed_count,
                "coverage": self.coverage.iter().map(|count| json!({
                    "cause": count.cause.label(),
                    "sentences": count.sentences,
                    "chars": count.chars,
                    "next": crate::ops::coverage_next(count.cause),
                })).collect::<Vec<_>>(),
                "dispositions": self.coverage.iter().map(|count| json!({
                    "cause": count.cause.label(),
                    "sentences": count.sentences,
                    "next": crate::ops::coverage_next(count.cause),
                })).collect::<Vec<_>>(),
                "entailed": self.entailed_sentence_count,
            },
            "sentences": self.sentences.iter().map(|s| json!({
                "page": s.page,
                "line": s.line,
                "class": s.class.label(),
                "first_page": s.first_page,
                "reason": s.reason,
                "cause": s.cause.map(|cause| cause.label()),
                "sentence": s.sentence,
            })).collect::<Vec<_>>(),
            "cuts": self.cuts.iter().map(|cut| json!({
                "page": cut.page,
                "class": cut.class.label(),
                "first_page": cut.first_page,
                "reason": cut.reason,
                "sentence": cut.sentence,
            })).collect::<Vec<_>>(),
            "law_coverage": self.law_coverage,
            "prose_gap": {
                "count": self.prose_gap_count,
                "suggested": true,
                "pairs": self.near_duplicates.iter().map(|pair| json!({
                    "a_page": pair.a_page,
                    "a": pair.a,
                    "b_page": pair.b_page,
                    "b": pair.b,
                    "containment": pair.containment,
                })).collect::<Vec<_>>(),
            },
            "claims": self.claims.iter().map(|claim| json!({
                "id": claim.id,
                "pattern": claim.pattern,
                "subject": claim.subject,
                "verb": claim.verb,
                "object": claim.object,
                "page": claim.page,
                "status": claim.status,
                "sentence": claim.sentence,
                "clause": claim.clause,
            })).collect::<Vec<_>>(),
            "entails": {
                "count": self.entailed_count,
                "removed": self.entailed_sentence_count,
                "pairs": self.entailments.iter().map(|e| json!({
                    "premise": e.premise,
                    "rule": e.rule_id,
                    "conclusion": e.conclusion,
                    "page": e.page,
                    "interval": e.interval,
                    "witness": e.witness,
                })).collect::<Vec<_>>(),
            },
            "weed": self.weed_findings.iter().map(|w| json!({
                "kind": w.kind,
                "page": w.page,
                "detail": w.detail,
                "left": w.left.as_ref().map(|c| json!({"page": c.page, "quote": c.quote})),
                "right": w.right.as_ref().map(|c| json!({"page": c.page, "quote": c.quote})),
            })).collect::<Vec<_>>(),
            "illogicality": self.illogicality_receipt().to_json(),
            "invariance": {
                "checked": self.invariance.checked,
                "sound": self.invariance.sound,
                "claims_before": self.invariance.claims_before,
                "claims_after": self.invariance.claims_after,
                "claim_diff": self.invariance.claim_diff,
                "events_before": self.invariance.events_before,
                "events_after": self.invariance.events_after,
                "event_diff": self.invariance.event_diff,
                "numbers_before": self.invariance.numbers_before,
                "numbers_after": self.invariance.numbers_after,
                "number_diff": self.invariance.number_diff,
            },
            "core": {
                "status": if self.entailed_count > 0 && self.invariance.sound {
                    "checked"
                } else {
                    "unknown"
                },
                "admitted": self.claims.iter().filter(|claim| claim.status == "admitted").count(),
                "entailed": self.entailed_count,
                "arguments": {
                    "count": self.derivations.len(),
                    "stated": self.derivations.iter().filter(|d| d.stated).count(),
                    "rules": self.derivations.iter().map(|d| d.rule).collect::<Vec<_>>(),
                },
                "roots": self
                    .claims
                    .iter()
                    .filter(|claim| claim.status == "admitted")
                    .count()
                    .saturating_sub(self.entailed_count),
                "dropped_non_entailed": 0,
                "udr": 0.0,
                "closure_coverage": {
                    "entailed": self.entailed_count,
                    "admitted": self
                        .claims
                        .iter()
                        .filter(|claim| claim.status == "admitted")
                        .count(),
                },
                "closure": {
                    "direct": self.closure.direct,
                    "derived": self.closure.derived,
                    "covered": self.closure.covered,
                    "top": self.closure.top,
                    "pairs": self.closure.pairs,
                    "reduction": self.closure.reduction,
                    "redundant": self.closure.redundant,
                    "redundant_pairs": self.closure.redundant_pairs,
                    "properties": self.closure.properties,
                    "property_derived": self.closure.property_derived,
                    "aliases": self.closure.aliases,
                    "refused_aliases": self.closure.refused_aliases,
                },
                "unparsed_frontier": self.unparsed_count,
                "term_basis": self
                    .condensation
                    .as_ref()
                    .filter(|c| c.core)
                    .map(|c| c.kept_sentences),
                "law_spans": self
                    .condensation
                    .as_ref()
                    .map(|c| c.law_spans)
                    .unwrap_or(0),
                "support": self.condensation.as_ref().filter(|c| c.core).map(|c| json!({
                    "defined_terms": c.defined_terms,
                    "supported_claims": c.supported_claims,
                    "undefined_frontier": c.undefined_frontier.iter().map(|(term, count, kind)| json!({
                        "term": term,
                        "claims": count,
                        "kind": kind,
                    })).collect::<Vec<_>>(),
                })),
                "note": if self.entailed_count > 0 && self.invariance.sound {
                    "only entailed claims are dropped; the closure is the admitted ledger"
                } else if !self.derivations.is_empty() {
                    "no chain conclusion is cuttable; the arguments are reported beside the core"
                } else {
                    "no checked derivation relation covers the dropped claims; the core is the admitted ledger"
                },
            },
            "licensed": {
                "chars": self.licensed_chars,
                "bps": self.licensed_bps,
                "percent": self.licensed_bps as f64 / 100.0,
            },
            "span_cut": self.span_cut.as_ref().map(|s| json!({
                "kind": "span_cut",
                "sound": s.sound,
                "before_chars": s.before_chars,
                "after_chars": s.after_chars,
                "reduction_bps": s.reduction_bps,
                "reduction_percent": s.reduction_bps as f64 / 100.0,
                "iterations": s.iterations,
                "retained": s.retained.iter().map(|r| json!({"cause": r.cause, "sentence": r.sentence})).collect::<Vec<_>>(),
                "licences": s.licences.iter().map(|l| json!({
                    "law": l.law,
                    "cause": l.cause,
                    "obligations": l.obligations,
                    "dropped": l.dropped,
                    "chars": l.chars,
                    "sample_page": l.sample_page,
                    "sample": l.sample,
                })).collect::<Vec<_>>(),
                "diffs": s.diffs,
                "refusal": s.refusal,
                "text": s.text,
            })),
            "condensation": self.condensation.as_ref().map(|c| json!({
                "lossy": c.lossy,
                "core": c.core,
                "candidate": c.core,
                "kind": if c.core { "term_basis" } else { "condensation" },
                "derives_claims": false,
                "kept_sentences": c.kept_sentences,
                "antecedents": c.antecedents,
                "law_spans": c.law_spans,
                "kept_chars": c.kept_chars,
                "before_chars": c.before_chars,
                "after_chars": c.after_chars,
                "reduction_percent": if c.before_chars == 0 {
                    0.0
                } else {
                    100.0 * (1.0 - c.after_chars as f64 / c.before_chars as f64)
                },
                "dropped": c.dropped.iter().map(|d| json!({
                    "class": d.class,
                    "sentences": d.sentences,
                    "chars": d.chars,
                })).collect::<Vec<_>>(),
                "text": c.text,
            })),
            "derivations": self.derivations.iter().map(|d| json!({
                "rule": d.rule,
                "condition": d.condition,
                "premise": d.premise,
                "consequent": d.consequent,
                "rule_line": d.rule_span.line,
                "premise_line": d.premise_span.line,
                "extra_lines": d.extra_spans.iter().map(|span| span.line).collect::<Vec<_>>(),
                "stated": d.stated,
            })).collect::<Vec<_>>(),
            "compacted_text": self.compacted_text,
            "annotated_text": self.annotated_text,
        })
    }

    pub fn format_text(&self, source: &str) -> String {
        let mut out = format!("compact: {source}");
        if let Some(label) = &self.scope_label {
            out.push_str(&format!(" ({label})"));
        }
        out.push('\n');
        out.push_str(&format!(
            "  sentences: {} total (essential={}, duplicate={}, entailed={}, candidate={}, scaffolding={}, unparsed={})\n",
            self.total_sentences,
            self.essential_count,
            self.duplicate_count,
            self.entailed_sentence_count,
            self.candidate_count,
            self.scaffolding_count,
            self.unparsed_count
        ));
        out.push_str(&format!(
            "  entails: {} pair(s), {} sentence(s) removed\n",
            self.entailed_count, self.entailed_sentence_count
        ));
        let stated = self.derivations.iter().filter(|d| d.stated).count();
        let ponens = self
            .derivations
            .iter()
            .filter(|d| d.rule == "modus ponens")
            .count();
        let tollens = self
            .derivations
            .iter()
            .filter(|d| d.rule == "modus tollens")
            .count();
        let disjunctive = self
            .derivations
            .iter()
            .filter(|d| d.rule == "disjunctive syllogism")
            .count();
        if self.derivations.is_empty() {
            out.push_str("  derivations: 0 (modus ponens, modus tollens, hypothetical syllogism, contraposition, constructive dilemma, destructive dilemma, absorption, exportation, material implication, double negation, disjunctive syllogism)\n");
        } else {
            out.push_str(&format!(
                "  derivations: {} ({} modus ponens, {} modus tollens, {} disjunctive, {} stated conclusion(s))\n",
                self.derivations.len(),
                ponens,
                tollens,
                disjunctive,
                stated
            ));
            for d in self.derivations.iter().take(8) {
                out.push_str(&format!(
                    "    - L{} {} | L{} {} => {}{}  [{}]\n",
                    d.rule_span.line,
                    d.condition,
                    d.premise_span.line,
                    d.premise,
                    d.consequent,
                    if d.stated { "  [stated]" } else { "" },
                    d.rule
                ));
            }
        }
        out.push_str(&format!("  cuts: {}\n", self.cuts.len()));
        for count in &self.coverage {
            out.push_str(&format!(
                "  coverage {}: {} sentence(s), {} chars\n",
                count.cause.label(),
                count.sentences,
                count.chars
            ));
        }
        let coverage = self
            .law_coverage
            .iter()
            .map(|(class, count)| format!("{class}={count}"))
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("  law coverage: {coverage}\n"));
        out.push_str(&format!(
            "  prose_gap: {} candidate(s) (suggested, not observed)\n",
            self.prose_gap_count
        ));
        for pair in self.near_duplicates.iter().take(4) {
            out.push_str(&format!(
                "    - p{} `{}` ~ p{} `{}` [{}]\n",
                pair.a_page,
                pair.a.chars().take(60).collect::<String>(),
                pair.b_page,
                pair.b.chars().take(60).collect::<String>(),
                pair.containment
            ));
        }
        for e in self.entailments.iter().take(8) {
            out.push_str(&format!(
                "    - p{} `{}` => p{} `{}` [{}]\n",
                e.page, e.premise, e.page, e.conclusion, e.rule_id
            ));
        }
        if self.weed_findings.is_empty() {
            out.push_str("  weed: 0 findings\n");
        } else {
            out.push_str(&format!(
                "  weed: {} finding(s)\n",
                self.weed_findings.len()
            ));
            for w in &self.weed_findings {
                let loc = w.page.map(|p| format!("p{p} ")).unwrap_or_default();
                out.push_str(&format!("    - [{}] {loc}{}\n", w.kind, w.detail));
            }
        }
        if self.invariance.checked {
            out.push_str(&format!(
                "  invariance: claims {}->{}, events {}->{}, numbers {}->{} ({})\n",
                self.invariance.claims_before,
                self.invariance.claims_after,
                self.invariance.events_before,
                self.invariance.events_after,
                self.invariance.numbers_before,
                self.invariance.numbers_after,
                if self.invariance.sound {
                    "sound"
                } else {
                    "REFUSED"
                }
            ));
            for d in self.invariance.claim_diff.iter().take(4) {
                out.push_str(&format!("    claim diff: {d}\n"));
            }
            for d in self.invariance.event_diff.iter().take(4) {
                out.push_str(&format!("    event diff: {d}\n"));
            }
            for d in self.invariance.number_diff.iter().take(4) {
                out.push_str(&format!("    number diff: {d}\n"));
            }
        }
        if self.licensed_chars > 0 || self.span_cut.is_some() {
            out.push_str(&format!(
                "\nlicensed ceiling: up to {} chars ({:.2}%) — layout the ledger ignores; the verified cut is lower (boundary retention and the ledger restore), and a larger cut is the labelled lossy condensation\n",
                self.licensed_chars,
                self.licensed_bps as f64 / 100.0
            ));
        }
        if let Some(span_cut) = &self.span_cut {
            out.push_str(&format!(
                "\nspan cut: {} -> {} chars ({:.2}%), sound={}, retained={}\n",
                span_cut.before_chars,
                span_cut.after_chars,
                span_cut.reduction_bps as f64 / 100.0,
                span_cut.sound,
                span_cut.retained.len()
            ));
            for licence in &span_cut.licences {
                out.push_str(&format!(
                    "  licence {} / {} [{}]: {} sentence(s), {} chars, p{}, {}\n",
                    licence.law,
                    licence.cause,
                    licence.obligations.join(" & "),
                    licence.dropped,
                    licence.chars,
                    licence.sample_page,
                    licence.sample
                ));
            }
            if let Some(refusal) = &span_cut.refusal {
                out.push_str(&format!("  {refusal}\n"));
            }
        }
        if let Some(condensation) = &self.condensation {
            out.push_str(&format!(
                "\n--- condensed (lossy={}, core={} term_basis, derives_claims=false, kept {} sentence(s) / {} chars; {} -> {} chars, {:.1}%) ---\n",
                condensation.lossy,
                condensation.core,
                condensation.kept_sentences,
                condensation.kept_chars,
                condensation.before_chars,
                condensation.after_chars,
                if condensation.before_chars == 0 {
                    0.0
                } else {
                    100.0
                        * (1.0
                            - condensation.after_chars as f64
                                / condensation.before_chars as f64)
                }
            ));
            for drop in &condensation.dropped {
                out.push_str(&format!(
                    "  dropped {}: {} sentence(s), {} chars\n",
                    drop.class, drop.sentences, drop.chars
                ));
            }
            out.push_str(&format_compacted_display(&condensation.text));
        } else if let Some(compacted) = self
            .annotated_text
            .as_ref()
            .or(self.compacted_text.as_ref())
        {
            out.push_str("\n--- compacted ---\n");
            out.push_str(&format_compacted_display(compacted));
        }
        out
    }
}

fn format_compacted_display(compacted: &str) -> String {
    let mut out = String::new();
    for page_chunk in compacted.split('\u{c}') {
        let mut lines = page_chunk.lines();
        let Some(header) = lines.next() else {
            continue;
        };
        let header = header.trim();
        if header.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(header);
        out.push('\n');
        let mut paragraph = String::new();
        let mut in_fence = false;
        for raw in lines {
            let line = raw.trim_end();
            let trimmed = line.trim();
            if in_fence {
                out.push_str(line);
                out.push('\n');
                if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                    in_fence = false;
                }
                continue;
            }
            if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
                flush_paragraph(&mut out, &mut paragraph);
                out.push_str(line);
                out.push('\n');
                in_fence = true;
                continue;
            }
            if trimmed.is_empty() {
                flush_paragraph(&mut out, &mut paragraph);
                if !out.ends_with("\n\n") {
                    out.push('\n');
                }
                continue;
            }
            if is_structural_line(trimmed) {
                flush_paragraph(&mut out, &mut paragraph);
                out.push_str(line);
                out.push('\n');
                continue;
            }
            // A PDF wraps a word across lines; heal only a lower-case continuation.
            if paragraph.ends_with('-')
                && trimmed
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_lowercase())
            {
                paragraph.pop();
                paragraph.push_str(trimmed);
            } else {
                if !paragraph.is_empty() {
                    paragraph.push(' ');
                }
                paragraph.push_str(trimmed);
            }
        }
        flush_paragraph(&mut out, &mut paragraph);
    }
    out
}

fn flush_paragraph(out: &mut String, paragraph: &mut String) {
    if paragraph.is_empty() {
        return;
    }
    out.push_str(paragraph);
    out.push('\n');
    paragraph.clear();
}

/// A line whose leading marker carries structure: a heading, blockquote, table
/// row, list item, rule, page marker, or inline HTML. Joining it into a
/// paragraph would destroy the document's form, so it stands alone.
fn is_structural_line(line: &str) -> bool {
    let Some(first) = line.chars().next() else {
        return false;
    };
    if matches!(first, '#' | '>' | '|' | '<' | '=') {
        return true;
    }
    if line.starts_with("---") || line.starts_with("***") || line.starts_with("___") {
        return true;
    }
    if line.starts_with("- ") || line.starts_with("* ") || line.starts_with("+ ") {
        return true;
    }
    // Ordered list: `1. `, `12) `.
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && (line[digits..].starts_with(". ") || line[digits..].starts_with(") "))
}

/// Remove the cut spans and keep every other byte. The text outside a cut is
/// untouched, so the document's form survives.
fn redact_spans(text: &str, cuts: &[(usize, usize)]) -> String {
    if cuts.is_empty() {
        return text.to_string();
    }
    let mut sorted = cuts.to_vec();
    sorted.sort_unstable();
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    for (start, end) in sorted {
        if start < cursor || end > text.len() {
            continue;
        }
        out.push_str(&text[cursor..start]);
        cursor = end;
    }
    out.push_str(&text[cursor..]);
    out.lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
}

/// An irregular plural a class term uses. WordNet lists some (`men`) as their
/// own noun lemma, so `noun_lemma` returns the plural unchanged; the class
/// chain needs the singular. A closed table, not a general English pluralizer.
fn irregular_plural(word: &str) -> Option<&'static str> {
    match word {
        "men" => Some("man"),
        "women" => Some("woman"),
        "children" => Some("child"),
        "people" => Some("person"),
        "teeth" => Some("tooth"),
        "feet" => Some("foot"),
        "geese" => Some("goose"),
        "mice" => Some("mouse"),
        "lice" => Some("louse"),
        "dice" => Some("die"),
        "oxen" => Some("ox"),
        _ => None,
    }
}

fn normalize_claim_term(term: &str) -> String {
    let mut norm = index::normalize(term);
    for prefix in ["a ", "an "] {
        if let Some(rest) = norm.strip_prefix(prefix) {
            norm = rest.to_string();
            break;
        }
    }
    // A sentence-final additive adverb is not part of the object: `a dog is
    // an animal too` asserts `dog is animal`.
    for suffix in [" too", " also", " as well", " either", " even"] {
        if norm.ends_with(suffix) {
            norm.truncate(norm.len() - suffix.len());
            break;
        }
    }
    norm
}

/// The conjunction's operands at top level: `logic and code` -> two, and a
/// comma list with a final `and` -> each. A quote or a parenthesized group is
/// one operand.
fn conjuncts(object: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let chars: Vec<char> = object.chars().collect();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if let Some(mark) = quote {
            current.push(ch);
            if ch == mark {
                quote = None;
            }
            at += 1;
            continue;
        }
        match ch {
            '\'' | '"' | '`' => {
                quote = Some(ch);
                current.push(ch);
            }
            '(' | '[' | '{' => {
                depth += 1;
                current.push(ch);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                current.push(ch);
            }
            ',' if depth == 0 => {
                parts.push(current.trim().to_string());
                current.clear();
            }
            _ if depth == 0
                && object[..].chars().count() > 0
                && text_starts_with(&chars, at, " and ") =>
            {
                parts.push(current.trim().to_string());
                current.clear();
                at += " and ".len();
                continue;
            }
            _ => current.push(ch),
        }
        at += 1;
    }
    parts.push(current.trim().to_string());
    let mut out: Vec<String> = parts
        .into_iter()
        .map(|part| part.trim().trim_start_matches("and ").trim().to_string())
        .filter(|part| !part.is_empty())
        .collect();
    out.retain(|part| !part.is_empty());
    out
}

fn text_starts_with(chars: &[char], at: usize, token: &str) -> bool {
    let token: Vec<char> = token.chars().collect();
    at + token.len() <= chars.len() && chars[at..at + token.len()] == token[..]
}

/// The document's entailed-claim pairs, over the one `GraphReport`:
///
/// - `identity`: the same canonical claim (the existing duplicate witness);
/// - `and-elimination`: a retained compound object (`A and B`, `A, B, and C`)
///   derives each conjunct as its own claim on the same subject/verb when the
///   compound's interval starts no later than the simple claim's.
///
/// A premise that is not admitted is never a witness; a hedge/rule is not a
/// conjunction premise. The edge is a finding; removing the conclusion is a
/// separate move that must carry it.
pub fn entailments(graph: &GraphReport) -> Vec<Entailment> {
    entailments_with(graph, None)
}

/// The compact path supplies the lexicon: a definitional head-subsumption
/// needs to know the head is a noun and the modifier is not.
pub fn entailments_with_wordnet(graph: &GraphReport, wordnet: &WordNet) -> Vec<Entailment> {
    entailments_with(graph, Some(wordnet))
}

/// A premise or bridge stated after the conclusion is not its support: the
/// discourse order is the interval order. A conclusion line is the argument's
/// result, not a premise for a later one.
fn chain_precedes(
    premise: &crate::graph::ClaimRow,
    bridge: &crate::graph::ClaimRow,
    conclusion: &crate::graph::ClaimRow,
) -> bool {
    !premise_is_conclusion(premise)
        && !premise_is_conclusion(bridge)
        && premise.page <= conclusion.page
        && bridge.page <= conclusion.page
        // A declared theory is stated on one page spread; a worked example in
        // another chapter is not a premise of it.
        && premise.page.abs_diff(conclusion.page) <= 1
        && bridge.page.abs_diff(conclusion.page) <= 1
}

fn premise_is_conclusion(claim: &crate::graph::ClaimRow) -> bool {
    rheo_reason::spec::is_conclusion(&claim.clause)
        || rheo_reason::spec::is_conclusion(&claim.sentence)
}

fn entailments_with(graph: &GraphReport, wordnet: Option<&WordNet>) -> Vec<Entailment> {
    let admitted: Vec<&crate::graph::ClaimRow> = graph
        .claims
        .iter()
        .filter(|claim| claim.status == "admitted")
        .collect();
    let mut out = Vec::new();
    // A sentence states its own conclusion when it says "therefore": the
    // premise clause and the conclusion clause are both attested, and the
    // connective is the derivation witness. This is local to one sentence;
    // a conclusion marker on another sentence is rule 200's provenance.
    let mut by_sentence: BTreeMap<&str, Vec<&crate::graph::ClaimRow>> = BTreeMap::new();
    for claim in &admitted {
        by_sentence
            .entry(claim.sentence.as_str())
            .or_default()
            .push(claim);
    }
    for (sentence, claims) in by_sentence {
        let lower = sentence.to_lowercase();
        let Some(at) = lower.rfind("therefore") else {
            continue;
        };
        let tail = &lower[at..];
        for conclusion in &claims {
            let object = normalize_claim_term(&conclusion.object).to_lowercase();
            if object.is_empty() || !tail.contains(&object) {
                continue;
            }
            for premise in &claims {
                if premise.id == conclusion.id
                    || normalize_claim_term(&premise.subject)
                        != normalize_claim_term(&conclusion.subject)
                {
                    continue;
                }
                let edge = Entailment {
                    premise: premise.id.clone(),
                    rule_id: "sentence-conclusion".to_string(),
                    conclusion: conclusion.id.clone(),
                    page: conclusion.page,
                    interval: format!("p{}-p{}", premise.page, conclusion.page),
                    witness: "the sentence says therefore".to_string(),
                };
                if !out.contains(&edge) {
                    out.push(edge);
                }
            }
        }
    }
    let mut first: BTreeMap<CanonicalClaimKey, &crate::graph::ClaimRow> = BTreeMap::new();
    for claim in &admitted {
        let key = canonical_claim_key(claim);
        if let Some(premise) = first.get(&key) {
            out.push(Entailment {
                premise: premise.id.clone(),
                rule_id: "identity".to_string(),
                conclusion: claim.id.clone(),
                page: claim.page,
                interval: format!("p{}-p{}", premise.page, claim.page),
                witness: format!("the same claim as p{}", premise.page),
            });
        } else {
            first.insert(key, claim);
        }
    }
    for compound in &admitted {
        let parts = conjuncts(&compound.object);
        if parts.len() < 2 {
            continue;
        }
        for simple in &admitted {
            if simple.id == compound.id || simple.page < compound.page {
                continue;
            }
            if normalize_claim_term(&compound.subject) != normalize_claim_term(&simple.subject)
                || compound.verb != simple.verb
            {
                continue;
            }
            let simple_object = normalize_claim_term(&simple.object);
            if parts
                .iter()
                .any(|part| normalize_claim_term(part) == simple_object)
            {
                out.push(Entailment {
                    premise: compound.id.clone(),
                    rule_id: "and-elimination".to_string(),
                    conclusion: simple.id.clone(),
                    page: simple.page,
                    interval: format!("p{}-p{}", compound.page, simple.page),
                    witness: format!("`{}` is a conjunct of p{}", simple.object, compound.page),
                });
            }
        }
    }
    // Definitional subsumption: `X is <head> <postpositive adjective>` and
    // `X is <head>` is a retained claim. The head must be a noun and the
    // modifier must not be one; this is the doc-036 pair
    // (`query is observer idempotent` -> `query is observer`). The conclusion
    // is reported, not cut: its sentence may carry more than the definition.
    if let Some(wordnet) = wordnet {
        for premise in &admitted {
            for conclusion in &admitted {
                if conclusion.id == premise.id || conclusion.page < premise.page {
                    continue;
                }
                if let Some(witness) = definitional_witness(premise, conclusion, wordnet) {
                    out.push(Entailment {
                        premise: premise.id.clone(),
                        rule_id: "definitional-subsumption".to_string(),
                        conclusion: conclusion.id.clone(),
                        page: conclusion.page,
                        interval: format!("p{}-p{}", premise.page, conclusion.page),
                        witness,
                    });
                }
            }
        }
    }
    // Definitional chain: `A is B` and `B is C` (a definition) give `A is C`.
    // The middle premise is a definition and is not itself entailed; the first
    // premise is checked by the retained-claim set in the compaction.
    let mut concluded: BTreeSet<String> = out.iter().map(|edge| edge.conclusion.clone()).collect();
    // Singular and plural surfaces name the same class; compare lemmas so
    // `A dog is a mammal` and `Mammals are animals` form one chain.
    let lemma = |term: &str| -> String {
        let base = normalize_claim_term(term);
        // An irregular plural that is also a WordNet noun lemma (`men`) is
        // returned unchanged by `noun_lemma`; the class chain needs `man`.
        if let Some(singular) = irregular_plural(&base) {
            return singular.to_string();
        }
        wordnet
            .map(|wordnet| wordnet.noun_lemma(&base))
            .unwrap_or(base)
    };
    // A class term's head is its first word: `employees working in the lab` and
    // `employee working in the lab` are one class. The modifiers stay verbatim.
    let class_key = |term: &str| -> String {
        let mut words = term.split_whitespace();
        let Some(head) = words.next() else {
            return String::new();
        };
        // A symmetric plural stem: `humans`/`human` -> `human`, and a word
        // WordNet lists unchanged (`humans`) still matches its singular.
        let lower = head.to_ascii_lowercase();
        let stem = if let Some(base) = lower.strip_suffix("ies") {
            format!("{base}y")
        } else if lower.ends_with("ss") {
            lower.clone()
        } else if let Some(base) = lower.strip_suffix('s') {
            base.to_string()
        } else {
            lower.clone()
        };
        let head = lemma(&stem);
        let rest: Vec<String> = words.map(|word| word.to_ascii_lowercase()).collect();
        if rest.is_empty() {
            head
        } else {
            format!("{head} {}", rest.join(" "))
        }
    };
    // A rule predicate is a content verb plus an object phrase. The verb is
    // lemmatized (`wears` = `wear`); a multiword modal keeps its modal word
    // (`must wear`). The object keeps its modifiers and lemmatizes its head
    // (last word: `funny hats` = `funny hat`), so one predicate key serves
    // both the rule index and the instance target.
    let verb_key = |verb: &str| -> String {
        let mut words: Vec<String> = normalize_claim_term(verb)
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if let Some(last) = words.last_mut() {
            *last = wordnet
                .map(|wordnet| wordnet.lemmatize(last.as_str()))
                .unwrap_or_else(|| last.clone());
        }
        words.join(" ")
    };
    let object_key = |term: &str| -> String {
        let mut words: Vec<String> = normalize_claim_term(term)
            .split_whitespace()
            .map(str::to_string)
            .collect();
        if let Some(last) = words.last_mut() {
            *last = lemma(last.as_str());
        }
        words.join(" ")
    };
    let mut definitions_by_subject: BTreeMap<String, Vec<&crate::graph::ClaimRow>> =
        BTreeMap::new();
    let mut defined_terms: BTreeSet<String> = BTreeSet::new();
    let mut has_by_subject: BTreeMap<String, Vec<&crate::graph::ClaimRow>> = BTreeMap::new();
    let mut negative_by_subject: BTreeMap<String, Vec<&crate::graph::ClaimRow>> = BTreeMap::new();
    let mut positive_by_object: BTreeMap<String, Vec<&crate::graph::ClaimRow>> = BTreeMap::new();
    let mut positive_by_subject: BTreeMap<String, Vec<&crate::graph::ClaimRow>> = BTreeMap::new();
    let mut particular_by_object: BTreeMap<String, Vec<&crate::graph::ClaimRow>> = BTreeMap::new();
    let mut rule_by_class: BTreeMap<String, Vec<&crate::graph::ClaimRow>> = BTreeMap::new();
    let mut rule_conclusions: BTreeMap<(String, String, String), Vec<&crate::graph::ClaimRow>> =
        BTreeMap::new();
    let mut by_subject_object: BTreeMap<(String, String), Vec<&crate::graph::ClaimRow>> =
        BTreeMap::new();
    for claim in &admitted {
        let premise_ok = !premise_is_conclusion(claim);
        if claim.pattern == "definition" {
            if premise_ok {
                definitions_by_subject
                    .entry(lemma(&claim.subject))
                    .or_default()
                    .push(claim);
            }
            defined_terms.insert(lemma(&claim.subject));
        }
        if claim.pattern == "has" && premise_ok {
            has_by_subject
                .entry(lemma(&claim.subject))
                .or_default()
                .push(claim);
        }
        if claim.pattern == "negative_definition" && premise_ok {
            negative_by_subject
                .entry(lemma(&claim.subject))
                .or_default()
                .push(claim);
        }
        if claim.pattern == "particular_definition" && premise_ok {
            particular_by_object
                .entry(lemma(&claim.object))
                .or_default()
                .push(claim);
        }
        if claim.pattern == "rule" {
            // A rule is a class obligation (`All C must V P`); its conclusion is
            // an instance obligation (`x must V P`), stated on the same page.
            rule_conclusions
                .entry((
                    lemma(&claim.subject),
                    verb_key(&claim.verb),
                    object_key(&claim.object),
                ))
                .or_default()
                .push(claim);
            if premise_ok {
                rule_by_class
                    .entry(class_key(&claim.subject))
                    .or_default()
                    .push(claim);
            }
        }
        if premise_ok
            && matches!(claim.pattern.as_str(), "definition" | "property" | "rule")
            && (matches!(claim.verb.as_str(), "is" | "are" | "was" | "were")
                || claim.verb.starts_with("is ")
                || claim.verb.starts_with("are ")
                || claim.verb.starts_with("was ")
                || claim.verb.starts_with("were "))
        {
            positive_by_object
                .entry(lemma(&claim.object))
                .or_default()
                .push(claim);
            positive_by_subject
                .entry(lemma(&claim.subject))
                .or_default()
                .push(claim);
        }
        by_subject_object
            .entry((lemma(&claim.subject), lemma(&claim.object)))
            .or_default()
            .push(claim);
    }
    for premise in &admitted {
        if !matches!(premise.verb.as_str(), "am" | "is" | "are") {
            continue;
        }
        // The positive chain (Barbara/Darii/property) never starts from a
        // negative claim; the negative forms have their own rules.
        if matches!(
            premise.pattern.as_str(),
            "negative_definition" | "particular_negative"
        ) {
            continue;
        }
        let middle = lemma(&premise.object);
        if let Some(bridges) = definitions_by_subject.get(&middle) {
            for bridge in bridges {
                if bridge.id == premise.id || concluded.contains(&bridge.id) {
                    continue;
                }
                // A kind-of chain is a chain of nouns; an adjective object
                // (`X is invariant`) is a property, not a class. A multi-word
                // noun phrase is judged by its head (`cold-blooded animals`).
                let head = |term: &str| term.split_whitespace().last().unwrap_or(term).to_string();
                if let Some(wordnet) = wordnet {
                    // A term the text defines is a class even when it is not in
                    // WordNet (`holomovement`).
                    let noun = |term: &str| {
                        wordnet.is_noun(&head(&lemma(term))) || defined_terms.contains(&lemma(term))
                    };
                    if !noun(&bridge.object) || !noun(&bridge.subject) {
                        continue;
                    }
                }
                let target = (lemma(&premise.subject), lemma(&bridge.object));
                let Some(conclusions) = by_subject_object.get(&target) else {
                    continue;
                };
                for conclusion in conclusions {
                    if conclusion.id == premise.id
                        || conclusion.id == bridge.id
                        || concluded.contains(&conclusion.id)
                    {
                        continue;
                    }
                    // A universal premise does not entail an existence claim;
                    // a particular premise does not entail a universal. The
                    // conclusion is a class definition, not a value.
                    let expected = if premise.pattern == "particular_definition" {
                        "particular_definition"
                    } else {
                        "definition"
                    };
                    if conclusion.pattern != expected {
                        continue;
                    }
                    if !chain_precedes(premise, bridge, conclusion) {
                        continue;
                    }
                    out.push(Entailment {
                        premise: premise.id.clone(),
                        rule_id: if premise.pattern == "particular_definition" {
                            "darii".to_string()
                        } else {
                            "definitional-chain".to_string()
                        },
                        conclusion: conclusion.id.clone(),
                        page: conclusion.page,
                        interval: format!(
                            "p{}-p{}-p{}",
                            premise.page, bridge.page, conclusion.page
                        ),
                        witness: format!(
                            "`{}` (p{}) and `{}` (p{})",
                            premise.clause, premise.page, bridge.clause, bridge.page
                        ),
                    });
                    concluded.insert(conclusion.id.clone());
                    break;
                }
            }
        }
        // Property inheritance: `A is B` and `B has P` give `A has P`.
        if let Some(bridges) = has_by_subject.get(&middle) {
            for bridge in bridges {
                if bridge.id == premise.id || concluded.contains(&bridge.id) {
                    continue;
                }
                let target = (lemma(&premise.subject), lemma(&bridge.object));
                let Some(conclusions) = by_subject_object.get(&target) else {
                    continue;
                };
                for conclusion in conclusions {
                    if conclusion.pattern != "has"
                        || conclusion.id == premise.id
                        || conclusion.id == bridge.id
                        || concluded.contains(&conclusion.id)
                        || !chain_precedes(premise, bridge, conclusion)
                    {
                        continue;
                    }
                    out.push(Entailment {
                        premise: premise.id.clone(),
                        rule_id: "property-inheritance".to_string(),
                        conclusion: conclusion.id.clone(),
                        page: conclusion.page,
                        interval: format!(
                            "p{}-p{}-p{}",
                            premise.page, bridge.page, conclusion.page
                        ),
                        witness: format!(
                            "`{}` (p{}) and `{}` (p{})",
                            premise.clause, premise.page, bridge.clause, bridge.page
                        ),
                    });
                    concluded.insert(conclusion.id.clone());
                    break;
                }
            }
        }
        // Property instantiation: `x is C` and `All C are P` give `x is P`.
        // The property is an adjective (`mortal`), not a class; the conclusion
        // must be stated, so the law marks an attested claim and never invents
        // one. A collective statement (`All men are numerous`) is a named gap:
        // the edge is reported, but the compact never cuts the conclusion.
        if premise.pattern == "definition"
            && let Some(bridges) = positive_by_subject.get(&middle)
        {
            for bridge in bridges {
                if bridge.id == premise.id
                    || bridge.pattern != "property"
                    || concluded.contains(&bridge.id)
                {
                    continue;
                }
                // A collective adjective does not distribute: `All men are
                // numerous` does not give `one man is numerous`. Refuse the
                // closed class by name.
                let property = lemma(&bridge.object);
                let head = property.split_whitespace().last().unwrap_or(&property);
                if COLLECTIVE_PROPERTIES.contains(&head) {
                    continue;
                }
                let target = (lemma(&premise.subject), lemma(&bridge.object));
                let Some(conclusions) = by_subject_object.get(&target) else {
                    continue;
                };
                for conclusion in conclusions {
                    if conclusion.pattern != "property"
                        || conclusion.id == premise.id
                        || conclusion.id == bridge.id
                        || concluded.contains(&conclusion.id)
                        || !chain_precedes(premise, bridge, conclusion)
                    {
                        continue;
                    }
                    out.push(Entailment {
                        premise: premise.id.clone(),
                        rule_id: "property-instantiation".to_string(),
                        conclusion: conclusion.id.clone(),
                        page: conclusion.page,
                        interval: format!(
                            "p{}-p{}-p{}",
                            premise.page, bridge.page, conclusion.page
                        ),
                        witness: format!(
                            "`{}` (p{}) and `{}` (p{})",
                            premise.clause, premise.page, bridge.clause, bridge.page
                        ),
                    });
                    concluded.insert(conclusion.id.clone());
                    break;
                }
            }
        }

        // Rule inheritance: `All C must V P` and `x is a C` give `x must V P`.
        // A universal deontic instantiates over its class; the conclusion must
        // be stated, so the law marks an attested claim, never invents one.
        if matches!(premise.pattern.as_str(), "definition" | "instance")
            && let Some(rules) = rule_by_class.get(&class_key(&premise.object))
        {
            for rule in rules {
                if rule.id == premise.id || concluded.contains(&rule.id) {
                    continue;
                }
                let target = (
                    lemma(&premise.subject),
                    verb_key(&rule.verb),
                    object_key(&rule.object),
                );
                let Some(conclusions) = rule_conclusions.get(&target) else {
                    continue;
                };
                for conclusion in conclusions {
                    if conclusion.pattern != "rule"
                        || conclusion.id == premise.id
                        || conclusion.id == rule.id
                        || concluded.contains(&conclusion.id)
                        || !chain_precedes(premise, rule, conclusion)
                    {
                        continue;
                    }
                    out.push(Entailment {
                        premise: premise.id.clone(),
                        rule_id: "rule-inheritance".to_string(),
                        conclusion: conclusion.id.clone(),
                        page: conclusion.page,
                        interval: format!("p{}-p{}-p{}", premise.page, rule.page, conclusion.page),
                        witness: format!(
                            "`{}` (p{}) and `{}` (p{})",
                            premise.clause, premise.page, rule.clause, rule.page
                        ),
                    });
                    concluded.insert(conclusion.id.clone());
                    break;
                }
            }
        }
        // Negative class inheritance: `A is B` and `No B are P` give `No A are P`.
        if let Some(bridges) = negative_by_subject.get(&middle) {
            for bridge in bridges {
                if bridge.id == premise.id || concluded.contains(&bridge.id) {
                    continue;
                }
                let target = (lemma(&premise.subject), lemma(&bridge.object));
                let Some(conclusions) = by_subject_object.get(&target) else {
                    continue;
                };
                for conclusion in conclusions {
                    if conclusion.pattern != "negative_definition"
                        || conclusion.id == premise.id
                        || conclusion.id == bridge.id
                        || concluded.contains(&conclusion.id)
                        || !chain_precedes(premise, bridge, conclusion)
                    {
                        continue;
                    }
                    out.push(Entailment {
                        premise: premise.id.clone(),
                        rule_id: "negative-inheritance".to_string(),
                        conclusion: conclusion.id.clone(),
                        page: conclusion.page,
                        interval: format!(
                            "p{}-p{}-p{}",
                            premise.page, bridge.page, conclusion.page
                        ),
                        witness: format!(
                            "`{}` (p{}) and `{}` (p{})",
                            premise.clause, premise.page, bridge.clause, bridge.page
                        ),
                    });
                    concluded.insert(conclusion.id.clone());
                    break;
                }
            }
        }
    }
    // Cesare: `All A are B` and `No C are B` give `No C are A`.
    for bridge in &admitted {
        if bridge.pattern != "negative_definition" {
            continue;
        }
        let Some(premises) = positive_by_object.get(&lemma(&bridge.object)) else {
            continue;
        };
        for premise in premises {
            if premise.id == bridge.id || concluded.contains(&premise.id) {
                continue;
            }
            let target = (lemma(&bridge.subject), lemma(&premise.subject));
            let Some(conclusions) = by_subject_object.get(&target) else {
                continue;
            };
            for conclusion in conclusions {
                if conclusion.pattern != "negative_definition"
                    || conclusion.id == premise.id
                    || conclusion.id == bridge.id
                    || concluded.contains(&conclusion.id)
                    || !chain_precedes(premise, bridge, conclusion)
                {
                    continue;
                }
                out.push(Entailment {
                    premise: premise.id.clone(),
                    rule_id: "cesare".to_string(),
                    conclusion: conclusion.id.clone(),
                    page: conclusion.page,
                    interval: format!("p{}-p{}-p{}", premise.page, bridge.page, conclusion.page),
                    witness: format!(
                        "`{}` (p{}) and `{}` (p{})",
                        premise.clause, premise.page, bridge.clause, bridge.page
                    ),
                });
                concluded.insert(conclusion.id.clone());
                break;
            }
        }
    }
    // Ferio: `No A are B` and `Some C are A` give `Some C are not B`.
    for bridge in &admitted {
        if bridge.pattern != "negative_definition" {
            continue;
        }
        let Some(particulars) = particular_by_object.get(&lemma(&bridge.subject)) else {
            continue;
        };
        for particular in particulars {
            if particular.id == bridge.id || concluded.contains(&particular.id) {
                continue;
            }
            let target = (lemma(&particular.subject), lemma(&bridge.object));
            let Some(conclusions) = by_subject_object.get(&target) else {
                continue;
            };
            for conclusion in conclusions {
                if conclusion.pattern != "particular_negative"
                    || conclusion.id == bridge.id
                    || conclusion.id == particular.id
                    || concluded.contains(&conclusion.id)
                    || !chain_precedes(particular, bridge, conclusion)
                {
                    continue;
                }
                out.push(Entailment {
                    premise: particular.id.clone(),
                    rule_id: "ferio".to_string(),
                    conclusion: conclusion.id.clone(),
                    page: conclusion.page,
                    interval: format!("p{}-p{}-p{}", particular.page, bridge.page, conclusion.page),
                    witness: format!(
                        "`{}` (p{}) and `{}` (p{})",
                        particular.clause, particular.page, bridge.clause, bridge.page
                    ),
                });
                concluded.insert(conclusion.id.clone());
                break;
            }
        }
    }
    // Festino: `No A are B` and `Some C are B` give `Some C are not A`.
    for bridge in &admitted {
        if bridge.pattern != "negative_definition" {
            continue;
        }
        let Some(particulars) = particular_by_object.get(&lemma(&bridge.object)) else {
            continue;
        };
        for particular in particulars {
            if particular.id == bridge.id || concluded.contains(&particular.id) {
                continue;
            }
            let target = (lemma(&particular.subject), lemma(&bridge.subject));
            let Some(conclusions) = by_subject_object.get(&target) else {
                continue;
            };
            for conclusion in conclusions {
                if conclusion.pattern != "particular_negative"
                    || conclusion.id == bridge.id
                    || conclusion.id == particular.id
                    || concluded.contains(&conclusion.id)
                    || !chain_precedes(particular, bridge, conclusion)
                {
                    continue;
                }
                out.push(Entailment {
                    premise: particular.id.clone(),
                    rule_id: "festino".to_string(),
                    conclusion: conclusion.id.clone(),
                    page: conclusion.page,
                    interval: format!("p{}-p{}-p{}", particular.page, bridge.page, conclusion.page),
                    witness: format!(
                        "`{}` (p{}) and `{}` (p{})",
                        particular.clause, particular.page, bridge.clause, bridge.page
                    ),
                });
                concluded.insert(conclusion.id.clone());
                break;
            }
        }
    }
    // Baroco: `All A are B` and `Some C are not B` give `Some C are not A`.
    for particular in &admitted {
        if particular.pattern != "particular_negative" {
            continue;
        }
        let Some(positives) = positive_by_object.get(&lemma(&particular.object)) else {
            continue;
        };
        for positive in positives {
            if positive.id == particular.id || concluded.contains(&positive.id) {
                continue;
            }
            let target = (lemma(&particular.subject), lemma(&positive.subject));
            let Some(conclusions) = by_subject_object.get(&target) else {
                continue;
            };
            for conclusion in conclusions {
                if conclusion.pattern != "particular_negative"
                    || conclusion.id == positive.id
                    || conclusion.id == particular.id
                    || concluded.contains(&conclusion.id)
                    || !chain_precedes(particular, positive, conclusion)
                {
                    continue;
                }
                out.push(Entailment {
                    premise: particular.id.clone(),
                    rule_id: "baroco".to_string(),
                    conclusion: conclusion.id.clone(),
                    page: conclusion.page,
                    interval: format!(
                        "p{}-p{}-p{}",
                        particular.page, positive.page, conclusion.page
                    ),
                    witness: format!(
                        "`{}` (p{}) and `{}` (p{})",
                        particular.clause, particular.page, positive.clause, positive.page
                    ),
                });
                concluded.insert(conclusion.id.clone());
                break;
            }
        }
    }
    // Dimatis: `Some P are M` and `All M are S` give `Some S are P`.
    for definition in positive_by_subject.values().flatten() {
        let Some(particulars) = particular_by_object.get(&lemma(&definition.subject)) else {
            continue;
        };
        for particular in particulars {
            if particular.id == definition.id || concluded.contains(&particular.id) {
                continue;
            }
            let target = (lemma(&definition.object), lemma(&particular.subject));
            let Some(conclusions) = by_subject_object.get(&target) else {
                continue;
            };
            for conclusion in conclusions {
                if conclusion.pattern != "particular_definition"
                    || conclusion.id == definition.id
                    || conclusion.id == particular.id
                    || concluded.contains(&conclusion.id)
                    || !chain_precedes(particular, definition, conclusion)
                {
                    continue;
                }
                out.push(Entailment {
                    premise: particular.id.clone(),
                    rule_id: "dimatis".to_string(),
                    conclusion: conclusion.id.clone(),
                    page: conclusion.page,
                    interval: format!(
                        "p{}-p{}-p{}",
                        particular.page, definition.page, conclusion.page
                    ),
                    witness: format!(
                        "`{}` (p{}) and `{}` (p{})",
                        particular.clause, particular.page, definition.clause, definition.page
                    ),
                });
                concluded.insert(conclusion.id.clone());
                break;
            }
        }
    }
    // A lexical synonym: `X is B` and the stated `X is C`, where B and C are
    // WordNet synonyms, name one distinction. The derivation is labelled and
    // cites the two claims; the synonym is the lexicon witness, not a fact.
    if let Some(wordnet) = wordnet {
        for premise in &admitted {
            if premise.pattern != "definition" || premise_is_conclusion(premise) {
                continue;
            }
            let subject = lemma(&premise.subject);
            let object = lemma(&premise.object);
            for synonym in wordnet.synonyms(&object) {
                let target = (subject.clone(), lemma(&synonym));
                let Some(conclusions) = by_subject_object.get(&target) else {
                    continue;
                };
                for conclusion in conclusions {
                    if !matches!(conclusion.pattern.as_str(), "definition" | "instance")
                        || conclusion.id == premise.id
                        || concluded.contains(&conclusion.id)
                        || !chain_precedes(premise, premise, conclusion)
                    {
                        continue;
                    }
                    out.push(Entailment {
                        premise: premise.id.clone(),
                        rule_id: "synonym".to_string(),
                        conclusion: conclusion.id.clone(),
                        page: conclusion.page,
                        interval: format!("p{}-p{}", premise.page, conclusion.page),
                        witness: format!(
                            "`{}` (p{}) and the synonym `{}` (p{})",
                            premise.clause, premise.page, synonym, conclusion.page
                        ),
                    });
                    concluded.insert(conclusion.id.clone());
                    break;
                }
            }
        }
    }
    out
}

/// One constraint for the definitional law: a noun head, a postpositive
/// intersective adjective, and a conclusion with the head as its object.
pub fn definitional_witness(
    premise: &crate::graph::ClaimRow,
    conclusion: &crate::graph::ClaimRow,
    wordnet: &WordNet,
) -> Option<String> {
    if premise.pattern != "definition" || !matches!(premise.verb.as_str(), "is" | "are") {
        return None;
    }
    let words: Vec<&str> = premise.object.split_whitespace().collect();
    let [head, modifier] = words.as_slice() else {
        return None;
    };
    if !wordnet.is_noun(head) || wordnet.is_noun(modifier) || !postpositive_adjective(modifier) {
        return None;
    }
    if normalize_claim_term(&conclusion.subject) != normalize_claim_term(&premise.subject)
        || conclusion.verb != premise.verb
        || normalize_claim_term(&conclusion.object) != normalize_claim_term(head)
    {
        return None;
    }
    Some(format!(
        "`{head}` is the head of `{}`; `{modifier}` is a postpositive adjective",
        premise.object
    ))
}

/// A cross-document cut: the weaker sentence in one document is entailed by a
/// definition in another. The set ledger must allow exactly this conclusion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetCut {
    pub premise_doc: String,
    pub premise: String,
    pub premise_page: usize,
    pub premise_sentence: String,
    pub conclusion_doc: String,
    pub conclusion: String,
    pub page: usize,
    pub sentence: String,
    pub rule_id: String,
    pub witness: String,
}

impl SetCut {
    /// The same two-citation receipt as a single-document finding: the
    /// retained premise span and the cut conclusion span, with the derivation.
    pub fn receipt(&self) -> IllogicalityReceipt {
        IllogicalityReceipt {
            kind: "set-cut".to_string(),
            left: Some(Citation {
                page: self.premise_page,
                quote: self.premise_sentence.clone(),
            }),
            right: Some(Citation {
                page: self.page,
                quote: self.sentence.clone(),
            }),
            derivation: format!(
                "{}: {} -> {} ({})",
                self.rule_id, self.premise_doc, self.conclusion_doc, self.witness
            ),
            cut: Some(self.sentence.clone()),
            sound: true,
        }
    }
}

/// Find cross-document definitional cuts. A sentence is cut only when it is
/// the conclusion claim's **only** admitted claim; a sentence carrying more
/// than the definition is refused, not truncated.
pub fn document_set_cuts(reports: &[(&str, &CompactReport)], wordnet: &WordNet) -> Vec<SetCut> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (premise_doc, premise_report) in reports {
        for premise in &premise_report.claims {
            if premise.status != "admitted" {
                continue;
            }
            for (conclusion_doc, conclusion_report) in reports {
                if premise_doc == conclusion_doc {
                    continue;
                }
                for conclusion in &conclusion_report.claims {
                    if conclusion.status != "admitted" {
                        continue;
                    }
                    if conclusion.pattern != "definition" {
                        continue;
                    }
                    let Some(witness) = definitional_witness(premise, conclusion, wordnet) else {
                        continue;
                    };
                    // A cross-document cut must not drop a number or a second
                    // clause. The semicolon in doc-036's "The query is an
                    // observer; it may propose a cut" is exactly the content
                    // the claim graph does not represent.
                    if conclusion.sentence.chars().any(|ch| ch.is_ascii_digit())
                        || conclusion.sentence.contains([';', ':'])
                    {
                        continue;
                    }
                    let claims_in_sentence = conclusion_report
                        .claims
                        .iter()
                        .filter(|claim| {
                            claim.status == "admitted" && claim.sentence == conclusion.sentence
                        })
                        .count();
                    if claims_in_sentence != 1 {
                        continue;
                    }
                    let key = (
                        premise_doc.to_string(),
                        premise.id.clone(),
                        conclusion_doc.to_string(),
                        conclusion.id.clone(),
                    );
                    if !seen.insert(key) {
                        continue;
                    }
                    out.push(SetCut {
                        premise_doc: premise_doc.to_string(),
                        premise: premise.id.clone(),
                        premise_page: premise.page,
                        premise_sentence: premise.sentence.clone(),
                        conclusion_doc: conclusion_doc.to_string(),
                        conclusion: conclusion.id.clone(),
                        page: conclusion.page,
                        sentence: conclusion.sentence.clone(),
                        rule_id: "set-definitional-subsumption".to_string(),
                        witness,
                    });
                }
            }
        }
    }

    out
}

/// Apply one cross-document cut to a rendered set: remove the entailed
/// sentence from the body and append a fenced set ledger. The sentence is
/// quoted in the ledger, never in the body.
pub fn render_set_cut(rendered: &str, cut: &SetCut) -> String {
    let body = rendered.replace(&cut.sentence, "");
    format!(
        "{body}\n```text\nrheo set cut ledger\n{}: [{}] {} — {} {} ({})\n```\n",
        cut.conclusion_doc,
        cut.rule_id,
        short(&flat(&cut.sentence), 200),
        cut.premise_doc,
        cut.premise,
        short(&flat(&cut.witness), 200)
    )
}

/// A postpositive adjective that can be dropped from a definitional predicate.
/// The suffix list is a morphological class, not a per-phrase table; privative
/// `-ed`/`-ing` modifiers are deliberately excluded.
fn postpositive_adjective(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    [
        "ent", "ive", "ous", "al", "ic", "able", "ible", "less", "ful",
    ]
    .iter()
    .any(|suffix| word.ends_with(suffix) && word.len() > suffix.len())
}

type CanonicalClaimKey = (String, String, String, String);

fn canonical_claim_key(claim: &crate::graph::ClaimRow) -> CanonicalClaimKey {
    (
        claim.pattern.clone(),
        normalize_claim_term(&claim.subject),
        claim.verb.clone(),
        normalize_claim_term(&claim.object),
    )
}

/// A line with two or more runs of two-plus spaces is a table row, not prose:
/// the columns are the source's layout, not a clause. The row is data; the
/// invariance ledger compares prose. The render still keeps every kept row's
/// bytes.
pub(crate) fn has_table_layout(text: &str) -> bool {
    let mut runs = 0usize;
    for line in text.lines() {
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            if chars[i] != ' ' {
                i += 1;
                continue;
            }
            let start = i;
            while i < chars.len() && chars[i] == ' ' {
                i += 1;
            }
            if start > 0 && i < chars.len() && i - start >= 2 {
                runs += 1;
            }
        }
    }
    runs >= 2
}

/// A table-of-contents entry or page: lines that end in a folio, or a run of
/// them. Navigation is not a claim; its numbers are page numbers, not
/// quantities. A single prose sentence that ends in a number is not a TOC.
fn is_toc_line(text: &str) -> bool {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.is_empty() {
        return false;
    }
    let ends_in_number = |line: &str| {
        line.split_whitespace()
            .last()
            .map(|word| {
                let word = word.trim_end_matches(['.', ',']);
                !word.is_empty() && word.chars().all(|ch| ch.is_ascii_digit())
            })
            .unwrap_or(false)
    };
    if lines.len() == 1 {
        let first = lines[0].split_whitespace().next().unwrap_or("");
        return first.chars().next().is_some_and(|ch| ch.is_ascii_digit())
            && first.contains('.')
            && ends_in_number(lines[0]);
    }
    let numbered = lines.iter().filter(|line| ends_in_number(line)).count();
    numbered * 2 >= lines.len()
}

/// A navigation page (contents, list of figures): short lines with a high
/// density of section numbers or folios. The page number is a location, not a
/// quantity, so a condensation drops the whole page as `navigation`.
fn is_toc_page(text: &str) -> bool {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if lines.len() < 10 {
        return false;
    }
    let short = lines
        .iter()
        .filter(|line| line.chars().count() < 80)
        .count();
    if short * 10 < lines.len() * 7 {
        return false;
    }
    let navigation = lines
        .iter()
        .filter(|line| {
            let mut words = line.split_whitespace();
            let first = words.next().unwrap_or("");
            let section =
                first.chars().next().is_some_and(|ch| ch.is_ascii_digit()) && first.contains('.');
            let ends_in_number = line.split_whitespace().last().is_some_and(|word| {
                let word = word.trim_end_matches(['.', ',']);
                !word.is_empty() && word.chars().all(|ch| ch.is_ascii_digit())
            });
            let number_list = line.split_whitespace().all(|word| {
                let word = word.trim_end_matches(['.', ',']);
                !word.is_empty() && word.chars().all(|ch| ch.is_ascii_digit())
            });
            section || ends_in_number || number_list
        })
        .count();
    navigation * 100 >= lines.len() * 15
}

fn admitted_claim_keys(graph: &GraphReport) -> BTreeSet<CanonicalClaimKey> {
    graph
        .claims
        .iter()
        .filter(|c| {
            c.status == "admitted" && !has_table_layout(&c.sentence) && !is_toc_line(&c.sentence)
        })
        .map(canonical_claim_key)
        .collect()
}

fn admitted_event_keys(graph: &GraphReport) -> BTreeSet<[String; 4]> {
    graph
        .admitted()
        .filter(|e| !is_toc_line(&e.sentence))
        .map(|e| {
            let roles = e
                .roles
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(",");
            [e.kind.clone(), roles, e.page.to_string(), e.voice.clone()]
        })
        .collect()
}

/// A number's identity is what it asserts (unit, dimension, value, role,
/// subject), not the sentence that happens to carry it. A table row is data and
/// is outside the prose number ledger.
fn numeric_claim_keys(audit: &rheo_prose_audit::Audit) -> BTreeSet<[String; 5]> {
    audit
        .claims
        .iter()
        .filter(|c| !has_table_layout(&c.sentence) && !is_toc_line(&c.sentence))
        .map(|c| {
            [
                c.unit.clone(),
                format!("{:?}", c.dimension),
                c.value_text(),
                format!("{:?}", c.role),
                c.subject.clone().unwrap_or_default(),
            ]
        })
        .collect()
}

/// Normalize a document through `reader::pages` so markdown page-break comments
/// and `file:///` lines are stripped before `rheo_prose_audit::audit`.
/// One sentence for matching: whitespace is the reader's layout, not the
/// claim. The LP audit and the sentence reader disagree on a wrapped line.
fn sentence_key(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches(['.', '!', '?'])
        .to_string()
}

/// A definitional relation: the subject is a document term (a recurring noun
/// head) and the object is a noun phrase, not an adjective, a clause, or a
/// parse fragment. This replaces the broad `definition` copula with a term
/// roster; a copular classification (`the first is ...`) is not a definition.
fn definitional_relation(
    subject: &str,
    object: &str,
    wordnet: &WordNet,
    terms: &BTreeMap<String, usize>,
) -> bool {
    let clean = |word: &str| {
        word.trim_matches(|ch: char| !ch.is_alphanumeric())
            .to_ascii_lowercase()
    };
    let words: Vec<String> = subject.split_whitespace().map(clean).collect();
    // The head noun is the term; a leading adjective (`ontological`, `quantum`,
    // `relativistic`) is not a reason to reject the definition.
    let Some(head) = words
        .iter()
        .rev()
        .find(|word| !word.is_empty() && wordnet.is_noun(word) && !wordnet.is_adjective(word))
    else {
        return false;
    };
    if terms.get(head).copied().unwrap_or(0) < 2 {
        return false;
    }
    let object_words: Vec<String> = object.split_whitespace().map(clean).collect();
    if object_words
        .iter()
        .any(|word| matches!(word.as_str(), "that" | "which" | "who" | "because" | "if"))
    {
        return false;
    }
    object_words
        .iter()
        .rev()
        .find(|word| !word.is_empty() && wordnet.is_noun(word))
        .is_some()
}

/// An example or authorial frame: it introduces a case, not a law. A bounded
/// table; a law introduced by one of these is a named loss.
fn is_framing(sentence: &str) -> bool {
    let lower = sentence.to_ascii_lowercase();
    [
        "for example",
        "for instance",
        "in this connection",
        "in this section",
        "in this chapter",
        "as we ",
        "we have ",
        "we now ",
        "we shall ",
        "we will ",
    ]
    .iter()
    .any(|cue| lower.starts_with(cue))
}

/// Named definitions the copula pattern misses: `we call the implicate order`,
/// `what is called an observable`, `we call spin`. The cue names the term; the
/// head noun is the term.
fn cue_term_heads(sentence: &str) -> Vec<String> {
    let lower = sentence.to_ascii_lowercase();
    let cues = [
        "we call the ",
        "we call a ",
        "we call ",
        "we shall define what we call the ",
        "what is called the ",
        "what is called a ",
        "what is called ",
        "will be called the ",
        "will be called an ",
        "will be called a ",
        "will be called ",
        "is called the ",
        "is called a ",
        "is called ",
        "are called ",
        "we mean by ",
        "refers to ",
    ];
    for cue in cues {
        let Some(at) = lower.find(cue) else {
            continue;
        };
        let rest = &sentence[at + cue.len()..];
        let mut stop = rest.len();
        for (index, ch) in rest.char_indices() {
            if ch == ',' || ch == '.' || ch == ';' || ch == ':' {
                stop = index;
                break;
            }
        }
        let phrase = &rest[..stop];
        let mut kept: Vec<&str> = Vec::new();
        for word in phrase.split_whitespace() {
            let bare = word.trim_matches(|ch: char| !ch.is_alphanumeric());
            let stop_word = matches!(
                bare,
                "which"
                    | "that"
                    | "where"
                    | "when"
                    | "who"
                    | "whose"
                    | "of"
                    | "in"
                    | "for"
                    | "from"
                    | "to"
                    | "with"
                    | "by"
            );
            if stop_word {
                break;
            }
            kept.push(word);
            if kept.len() == 6 {
                break;
            }
        }
        if kept.is_empty() {
            continue;
        }
        let phrase = kept.join(" ");
        for word in phrase.split_whitespace().rev() {
            let bare = word
                .trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_ascii_lowercase();
            if !bare.is_empty() {
                return vec![bare];
            }
        }
    }
    Vec::new()
}

/// A normative cue: a word that marks a law, constraint, or definition. This
/// is a bounded table, not a general semantic rank; a law without a cue is a
/// named loss.
fn has_law_cue(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    // "in principle" is an adverb, not a normative claim; a named principle is
    // a term, not a law. Both are the dominant false positives in a physics
    // book.
    if is_framing(text)
        || lower.contains("in principle")
        || lower.starts_with("we ")
        || lower.starts_with("this ")
        || lower.starts_with("it ")
        || lower.starts_with("there ")
    {
        return false;
    }
    ["must", "invariant", "contract", "guarantee"]
        .iter()
        .any(|cue| {
            text.split(|ch: char| !ch.is_alphanumeric())
                .any(|word| word.eq_ignore_ascii_case(cue))
        })
}

/// A condensation is a reading render, not the byte-preserving witness: join
/// the kept sentences, heal a PDF hyphen at a wrap, and collapse the page's
/// layout. A kept citation stays in `CompactSentence` (page/line).
/// An OCR equation law: a span with `=` or an `(N.N)` reference. The reader
/// may not parse it, but it is a law-bearing span, not prose to drop.
fn equation_law(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.chars().count() < 20 || crate::prose_filters::is_page_furniture(trimmed) {
        return false;
    }
    if trimmed.contains('=') {
        return true;
    }
    trimmed.match_indices('(').any(|(at, _)| {
        let rest = &trimmed[at + 1..];
        let window: String = rest.chars().take(8).collect();
        rest.chars().next().is_some_and(|ch| ch.is_ascii_digit()) && window.contains('.')
    })
}

/// A numbered section heading (`2.1 Classical ontology`) is structure, not a
/// claim: short, no terminal, opens with a section number. It is kept in the
/// reading render and never counted as an essential claim.
fn heading_like(text: &str) -> bool {
    let trimmed = text.trim();
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() < 2 || words.len() > 12 || trimmed.chars().count() >= 100 {
        return false;
    }
    if trimmed.ends_with(['.', '!', '?', ';', ',', ':']) {
        return false;
    }
    let first = words[0];
    first.chars().next().is_some_and(|ch| ch.is_ascii_digit()) && first.contains('.')
}

/// A structural heading keeps its own Markdown marker when the source
/// already carries one (`# Notes` is not `## # Notes`).
fn heading_line(clean: &str) -> String {
    if clean.starts_with('#') {
        clean.to_string()
    } else {
        format!("## {clean}")
    }
}

fn clean_sentence(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if out.ends_with('-') && line.chars().next().is_some_and(char::is_lowercase) {
            out.pop();
            out.push_str(line);
        } else if out.is_empty() {
            out.push_str(line);
        } else {
            out.push(' ');
            out.push_str(line);
        }
    }
    out
}

fn page_normalized_text(text: &str) -> String {
    reader::pages(text)
        .into_iter()
        .map(|page| page.text)
        .collect::<Vec<_>>()
        .join("\u{c}")
}

/// Verify that `compacted_text` preserves the exact admitted claim, admitted
/// event, and numeric-constraint ledgers of `original_slice`.
/// Content words for the review-only containment report. A word of three or
/// fewer letters and a small function-word list are not content.
fn content_words(text: &str) -> BTreeSet<String> {
    const FUNCTION: &[&str] = &[
        "the", "a", "an", "is", "are", "was", "were", "be", "been", "being", "of", "to", "and",
        "or", "in", "on", "for", "with", "as", "by", "that", "this", "it", "its", "has", "have",
        "had", "which", "who", "from", "at", "not", "no", "can", "may", "will", "would", "should",
        "could", "do", "does", "did", "than", "then", "so", "but", "if", "all", "any", "each",
        "more", "most", "such", "their", "his", "her", "they", "we", "you", "them", "our", "your",
        "also", "into", "about", "over", "under", "between", "during", "before", "after", "while",
        "because", "through", "against", "above", "below", "once", "here", "there", "when",
        "where", "why", "how", "what", "whom", "whose",
    ];
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| word.len() > 3 && !FUNCTION.contains(&word.to_ascii_lowercase().as_str()))
        .map(|word| word.to_ascii_lowercase())
        .collect()
}

/// The review-only near-duplicate report: one sentence's content words
/// contained in another (at least four, and at least 70% of the smaller).
/// Bibliographic lines and page furniture are excluded; a candidate is never a
/// cut.
/// The exact near-duplicate pairs. A pair needs `inter >= 4` and 70% of the
/// smaller set. Probe the globally rarest `s - ceil(0.7 s) + 1` words of the
/// smaller row: if the overlap is at least `ceil(0.7 s)`, that prefix cannot
/// be disjoint from the other row. The candidate list is therefore a superset
/// of the true pairs; the same intersection check keeps it exact.
fn near_pairs(rows: &[(usize, String, BTreeSet<String>)]) -> Vec<(usize, usize, usize, usize)> {
    let mut frequency: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, _, words) in rows {
        for word in words {
            *frequency.entry(word.as_str()).or_default() += 1;
        }
    }
    let mut postings: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, (_, _, words)) in rows.iter().enumerate() {
        for word in words {
            postings.entry(word.as_str()).or_default().push(index);
        }
    }
    let mut pairs = Vec::new();
    for (i, (_, _, a)) in rows.iter().enumerate() {
        let size = a.len();
        if size < 4 {
            continue;
        }
        let required = (7 * size).div_ceil(10);
        let prefix_len = size - required + 1;
        let mut prefix: Vec<&str> = a.iter().map(String::as_str).collect();
        prefix.sort_by_key(|word| frequency.get(word).copied().unwrap_or(usize::MAX));
        let mut candidates: BTreeSet<usize> = BTreeSet::new();
        for word in prefix.into_iter().take(prefix_len) {
            if let Some(ids) = postings.get(word) {
                for &j in ids {
                    if j != i {
                        candidates.insert(j);
                    }
                }
            }
        }
        for j in candidates {
            let b = &rows[j].2;
            // i is the smaller row, or the equal row with the lower index; a
            // smaller (or equal higher-index) j is handled when j is processed.
            if b.len() < size || (b.len() == size && j < i) || a == b {
                continue;
            }
            let inter = a.intersection(b).count();
            if inter >= 4 && inter * 10 >= size * 7 {
                pairs.push((inter, size, i.min(j), i.max(j)));
            }
        }
    }
    pairs
}

#[cfg(test)]
fn near_pairs_naive(
    rows: &[(usize, String, BTreeSet<String>)],
) -> Vec<(usize, usize, usize, usize)> {
    let mut pairs = Vec::new();
    for i in 0..rows.len() {
        for j in i + 1..rows.len() {
            let (_, _, a) = &rows[i];
            let (_, _, b) = &rows[j];
            if a.len() < 4 || b.len() < 4 || a == b {
                continue;
            }
            let inter = a.intersection(b).count();
            let smaller = a.len().min(b.len());
            if inter >= 4 && inter * 10 >= smaller * 7 {
                pairs.push((inter, smaller, i, j));
            }
        }
    }
    pairs
}

fn near_duplicates(sentences: &[CompactSentence]) -> (Vec<NearDuplicate>, usize) {
    let rows: Vec<(usize, String, BTreeSet<String>)> = sentences
        .iter()
        .filter(|sentence| !matches!(sentence.class, SentenceClass::Scaffolding))
        .filter(|sentence| {
            !is_page_furniture(&sentence.sentence)
                && !is_meta_discourse(&sentence.sentence)
                && !crate::prose_filters::is_reference(&sentence.sentence)
        })
        .map(|sentence| {
            (
                sentence.page,
                sentence.sentence.clone(),
                content_words(&sentence.sentence),
            )
        })
        .collect();
    let mut pairs = near_pairs(&rows);
    pairs.sort_by(|left, right| right.cmp(left));
    let count = pairs.len();
    let list = pairs
        .into_iter()
        .take(12)
        .map(|(inter, smaller, i, j)| NearDuplicate {
            a_page: rows[i].0,
            a: rows[i].1.clone(),
            b_page: rows[j].0,
            b: rows[j].1.clone(),
            containment: format!("{inter}/{smaller}"),
        })
        .collect();
    (list, count)
}

pub fn verify_compaction_invariance(
    original_slice: &str,
    compacted_text: &str,
    wordnet: &WordNet,
    roster: Option<&Roster>,
) -> InvarianceCheck {
    verify_compaction_invariance_with(
        original_slice,
        compacted_text,
        wordnet,
        roster,
        &BTreeSet::new(),
    )
}

fn verify_compaction_invariance_with(
    original_slice: &str,
    compacted_text: &str,
    wordnet: &WordNet,
    roster: Option<&Roster>,
    allowed: &BTreeSet<CanonicalClaimKey>,
) -> InvarianceCheck {
    let base_idx = index::build_filtered(original_slice, roster, Some(wordnet));
    let base_graph = graph::build(original_slice, &base_idx, wordnet);
    let base = invariance_base(original_slice, &base_graph);
    verify_with_base(&base, compacted_text, wordnet, roster, allowed)
}

/// The original side of the invariance ledger, computed once. Every candidate
/// render is compared against the same claims, events, and numbers; rebuilding
/// them per trial was five full index/graph passes on the book.
struct InvarianceBase {
    claims: BTreeSet<CanonicalClaimKey>,
    events: BTreeSet<[String; 4]>,
    numbers: BTreeSet<[String; 5]>,
}

fn invariance_base(original_slice: &str, graph: &GraphReport) -> InvarianceBase {
    InvarianceBase {
        claims: admitted_claim_keys(graph),
        events: admitted_event_keys(graph),
        numbers: numeric_claim_keys(&rheo_prose_audit::audit(&page_normalized_text(
            original_slice,
        ))),
    }
}

use rheo_effect::fnv1a64 as profile_hash;

fn verify_with_base(
    base: &InvarianceBase,
    compacted_text: &str,
    wordnet: &WordNet,
    roster: Option<&Roster>,
    allowed: &BTreeSet<CanonicalClaimKey>,
) -> InvarianceCheck {
    let profile = std::env::var_os("RHEO_PROFILE").is_some();
    let lap = std::time::Instant::now();
    if profile {
        eprintln!(
            "  verify candidate: {} bytes, fnv {:016x}",
            compacted_text.len(),
            profile_hash(compacted_text.as_bytes())
        );
    }
    let after_idx = index::build_filtered(compacted_text, roster, Some(wordnet));
    let after_norm = page_normalized_text(compacted_text);
    let after_graph = graph::build(compacted_text, &after_idx, wordnet);
    let after_lp = rheo_prose_audit::audit(&after_norm);
    if profile {
        eprintln!(
            "  verify after (index+graph+audit): {} ms",
            lap.elapsed().as_millis()
        );
    }

    let after_claims = admitted_claim_keys(&after_graph);
    let after_events = admitted_event_keys(&after_graph);
    let after_numbers = numeric_claim_keys(&after_lp);
    let base_claims = &base.claims;
    let base_events = &base.events;
    let base_numbers = &base.numbers;

    let claim_diff: Vec<String> = base_claims
        .symmetric_difference(&after_claims)
        .filter(|key| !(allowed.contains(*key) && !after_claims.contains(*key)))
        .map(|(p, s, v, o)| format!("{p}: {s} | {v} | {o}"))
        .collect();
    let event_diff: Vec<String> = base_events
        .symmetric_difference(&after_events)
        .map(|a| format!("{} | {} | p{}", a[0], a[1], a[2]))
        .collect();
    let number_diff: Vec<String> = base_numbers
        .symmetric_difference(&after_numbers)
        .map(|a| format!("{} {} {} ({})", a[2], a[0], a[3], a[4]))
        .collect();

    let sound = claim_diff.is_empty() && event_diff.is_empty() && number_diff.is_empty();
    if profile {
        eprintln!(
            "  verify diff: claim {} event {} number {} sound {}",
            claim_diff.len(),
            event_diff.len(),
            number_diff.len(),
            sound
        );
    }
    InvarianceCheck {
        checked: true,
        claims_before: base_claims.len(),
        claims_after: after_claims.len(),
        claim_diff,
        events_before: base_events.len(),
        events_after: after_events.len(),
        event_diff,
        numbers_before: base_numbers.len(),
        numbers_after: after_numbers.len(),
        number_diff,
        sound,
    }
}

struct DocumentSlice {
    text: String,
    scope_label: Option<String>,
    page_range: Option<(usize, usize)>,
}

fn slice_document(
    text: &str,
    index: &IndexReport,
    chapter: Option<usize>,
    pages_opt: Option<(usize, usize)>,
) -> Result<DocumentSlice, String> {
    let mut resolved = Vec::new();
    if let Some((start, end)) = pages_opt {
        resolved.push((start, end, format!("pages {start}-{end}")));
    }
    if let Some(number) = chapter {
        resolved.push(scope::resolve(
            &scope::Cue::Chapter(number.to_string()),
            &index.structure,
        )?);
    }
    if resolved.is_empty() {
        let all_pages = reader::pages(text);
        let range = all_pages
            .first()
            .zip(all_pages.last())
            .map(|(a, b)| (a.number, b.number));
        return Ok(DocumentSlice {
            text: text.to_string(),
            scope_label: None,
            page_range: range,
        });
    }
    let (start, end, label) = scope::intersect(&resolved)?;
    let mut slice = String::new();
    for page in reader::pages(text) {
        if page.number >= start && page.number <= end {
            if !slice.is_empty() {
                slice.push('\u{c}');
            }
            slice.push_str(&format!("=== page {} ===\n{}\n", page.number, page.text));
        }
    }
    if slice.is_empty() {
        return Err(format!("refused: no pages found in {label}"));
    }
    Ok(DocumentSlice {
        text: slice,
        scope_label: Some(label),
        page_range: Some((start, end)),
    })
}

/// Stated definitions implied by a path of other stated definitions: the
/// transitive-reduction cuts. The proof is the path's last edge plus the path
/// witness; the conclusion is the redundant direct claim.
pub fn reduction_entailments(
    claims: &[crate::graph::ClaimRow],
    wordnet: &WordNet,
) -> Vec<Entailment> {
    let lemma = |term: &str| -> String {
        let base = normalize_claim_term(term);
        irregular_plural(&base)
            .map(str::to_string)
            .unwrap_or_else(|| wordnet.noun_lemma(&base))
    };
    let mut direct: BTreeMap<(String, String), &crate::graph::ClaimRow> = BTreeMap::new();
    let mut adjacency: BTreeMap<String, Vec<(String, &crate::graph::ClaimRow)>> = BTreeMap::new();
    for claim in claims {
        if claim.status != "admitted"
            || claim.pattern != "definition"
            || !matches!(claim.verb.as_str(), "is" | "are")
        {
            continue;
        }
        if premise_is_conclusion(claim) {
            continue;
        }
        if claim.subject.split_whitespace().count() > 8
            || claim.object.split_whitespace().count() > 8
        {
            continue;
        }
        let subject = lemma(&claim.subject);
        let object = lemma(&claim.object);
        direct.insert((subject.clone(), object.clone()), claim);
        adjacency.entry(subject).or_default().push((object, claim));
    }
    let mut out = Vec::new();
    for ((subject, object), conclusion) in &direct {
        let mut seen = BTreeSet::new();
        let mut parent: BTreeMap<String, (&crate::graph::ClaimRow, String)> = BTreeMap::new();
        let mut stack: Vec<String> = adjacency
            .get(subject)
            .map(|edges| {
                edges
                    .iter()
                    .filter(|(target, _)| target != object)
                    .map(|(target, _)| target.clone())
                    .collect()
            })
            .unwrap_or_default();
        while let Some(node) = stack.pop() {
            if !seen.insert(node.clone()) {
                continue;
            }
            if let Some(edges) = adjacency.get(&node) {
                for (target, claim) in edges {
                    if !seen.contains(target) {
                        parent
                            .entry(target.clone())
                            .or_insert((claim, node.clone()));
                        if target != object {
                            stack.push(target.clone());
                        }
                    }
                }
            }
        }
        let Some((last, via)) = parent.get(object) else {
            continue;
        };
        if last.page.abs_diff(conclusion.page) > 1 {
            continue;
        }
        // A path through the subject or the object is the edge itself, not a
        // reduction: `f -> x via f` proves nothing.
        if via.as_str() == subject.as_str() || via.as_str() == object.as_str() {
            continue;
        }
        out.push(Entailment {
            premise: last.id.clone(),
            rule_id: "transitive-reduction".to_string(),
            conclusion: conclusion.id.clone(),
            page: conclusion.page,
            interval: format!("p{}-p{}", conclusion.page, last.page),
            witness: format!("{subject} -> {object} via {via}"),
        });
    }
    out
}

/// Class-level properties a definition inherits. A subjective or evaluative
/// adjective ("interesting", "important") is not a class property; this is a
/// closed cue class, not a domain lexicon.
const CLASS_PROPERTIES: &[&str] = &[
    "universal",
    "general",
    "necessary",
    "local",
    "nonlocal",
    "causal",
    "deterministic",
    "continuous",
    "objective",
    "physical",
    "mathematical",
];

/// The transitive closure of the admitted universal class definitions. The
/// direct edges are the distinctions the text states; the derived edges are the
/// rest those distinctions entail, whether or not the text states them.
pub fn class_closure(claims: &[crate::graph::ClaimRow], wordnet: &WordNet) -> ClosureReport {
    let lemma = |term: &str| {
        let base = normalize_claim_term(term);
        wordnet.lemmatize(&base)
    };
    let mut direct: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for claim in claims {
        if claim.status != "admitted" || claim.pattern != "definition" {
            continue;
        }
        if !matches!(claim.verb.as_str(), "is" | "are") {
            continue;
        }
        // A class term is a short noun phrase; a 30-word OCR clause is not a
        // distinction. This is the closure's precision bound, not the chain's.
        if claim.subject.split_whitespace().count() > 8
            || claim.object.split_whitespace().count() > 8
        {
            continue;
        }
        direct
            .entry(lemma(&claim.subject))
            .or_default()
            .insert(lemma(&claim.object));
    }
    // A proposed definition is not a stated distinction, but it can carry a
    // hypothetical property chain; the tier is labelled, the stated closure is
    // unchanged.
    let mut candidate_edges: BTreeSet<(String, String)> = BTreeSet::new();
    for claim in claims {
        if claim.status != "candidate" || claim.pattern != "definition" {
            continue;
        }
        if !matches!(claim.verb.as_str(), "is" | "are") {
            continue;
        }
        if claim.subject.split_whitespace().count() > 8
            || claim.object.split_whitespace().count() > 8
        {
            continue;
        }
        candidate_edges.insert((lemma(&claim.subject), lemma(&claim.object)));
    }
    let nodes: BTreeSet<String> = direct
        .keys()
        .chain(direct.values().flatten())
        .cloned()
        .collect();
    let mut closure: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut pairs = Vec::new();
    for start in &nodes {
        let mut seen = BTreeSet::new();
        let mut via: BTreeMap<String, String> = BTreeMap::new();
        let mut stack = vec![start.clone()];
        while let Some(node) = stack.pop() {
            if let Some(targets) = direct.get(&node) {
                for target in targets {
                    if seen.insert(target.clone()) {
                        via.insert(target.clone(), node.clone());
                        stack.push(target.clone());
                    }
                }
            }
        }
        let direct_targets = direct.get(start).cloned().unwrap_or_default();
        for target in &seen {
            if !direct_targets.contains(target) {
                let middle = via.get(target).cloned().unwrap_or_default();
                pairs.push(format!("{start} -> {target} via {middle}"));
            }
        }
        closure.insert(start.clone(), seen);
    }
    pairs.sort();
    // A definite description is an object `<modifier> <head>` that is not a
    // named subject. It resolves to the nearest preceding subject with the same
    // head on the same page whose claim carries the modifier; zero or several
    // candidates refuse. The alias is an inferred reference, not a class edge.
    let mut referents: Vec<(usize, String, String, String, bool)> = Vec::new();
    for (index, claim) in claims.iter().enumerate() {
        if claim.subject.trim().is_empty() {
            continue;
        }
        // A candidate modifier is a hypothesis, not an admission; the alias
        // carries the tier, never upgrades it.
        let admitted = claim.status == "admitted";
        if !admitted && claim.status != "candidate" {
            continue;
        }
        if claim.subject.split_whitespace().count() > 8 {
            continue;
        }
        let subject = lemma(&claim.subject);
        let head = lemma(claim.subject.split_whitespace().last().unwrap_or(""));
        let words = claim.object.to_ascii_lowercase();
        referents.push((index, subject, head, words, admitted));
    }
    let subjects: BTreeSet<String> = referents
        .iter()
        .map(|(_, subject, _, _, _)| subject.clone())
        .collect();
    let mut alias_map: BTreeMap<String, String> = BTreeMap::new();
    let mut hypothetical_aliases: BTreeSet<String> = BTreeSet::new();
    let mut aliases = Vec::new();
    let mut refused_aliases = Vec::new();
    for (index, claim) in claims.iter().enumerate() {
        if (claim.status != "admitted" && claim.status != "candidate")
            || claim.pattern != "definition"
        {
            continue;
        }
        let description_hypothetical = claim.status == "candidate";
        let parts: Vec<&str> = claim.object.split_whitespace().collect();
        if parts.len() != 2 {
            continue;
        }
        let description = lemma(&claim.object);
        if subjects.contains(&description) {
            continue;
        }
        let modifier = parts[0].to_ascii_lowercase();
        let head = lemma(parts[1]);
        let candidates: Vec<(&str, bool)> = referents
            .iter()
            .filter(|(other, subject, other_head, words, _)| {
                *other < index
                    && *other_head == head
                    && *subject != description
                    && claims[*other].page == claim.page
                    && words.split_whitespace().any(|word| word == modifier)
            })
            .map(|(_, subject, _, _, admitted)| (subject.as_str(), *admitted))
            .collect();
        match candidates.as_slice() {
            [(referent, admitted)] => {
                let hypothetical = description_hypothetical || !*admitted;
                alias_map.insert(description.clone(), referent.to_string());
                if hypothetical {
                    hypothetical_aliases.insert(description.clone());
                    aliases.push(format!(
                        "{description} = {referent} (hypothetical: a premise is a candidate)"
                    ));
                } else {
                    aliases.push(format!("{description} = {referent}"));
                }
            }
            [] => {}
            _ => refused_aliases.push(format!(
                "{description}: {} same-head candidates",
                candidates.len()
            )),
        }
    }
    // A class edge `a -> b` and a class-level property `b is p` give `a is p`.
    // A property the text states directly is not reported as derived. A
    // description resolved to a named term uses the term's property.
    let mut direct_properties: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for claim in claims {
        if claim.status != "admitted" || claim.pattern != "property" {
            continue;
        }
        if !matches!(claim.verb.as_str(), "is" | "are") {
            continue;
        }
        if claim.subject.split_whitespace().count() > 8
            || claim.object.split_whitespace().count() > 8
        {
            continue;
        }
        let property = claim.object.trim().to_ascii_lowercase();
        if !CLASS_PROPERTIES.contains(&property.as_str()) {
            continue;
        }
        direct_properties
            .entry(lemma(&claim.subject))
            .or_default()
            .insert(lemma(&claim.object));
    }
    // A proposed property is a hypothesis; it can still carry a hypothetical
    // chain. The stated property is the admitted map.
    let mut candidate_properties: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for claim in claims {
        if claim.status != "candidate" || claim.pattern != "property" {
            continue;
        }
        if !matches!(claim.verb.as_str(), "is" | "are") {
            continue;
        }
        if claim.subject.split_whitespace().count() > 8
            || claim.object.split_whitespace().count() > 8
        {
            continue;
        }
        let property = claim.object.trim().to_ascii_lowercase();
        if !CLASS_PROPERTIES.contains(&property.as_str()) {
            continue;
        }
        candidate_properties
            .entry(lemma(&claim.subject))
            .or_default()
            .insert(lemma(&claim.object));
    }
    // A candidate class edge is a hypothetical premise; the stated closure
    // stays the admitted direct edges.
    let mut edges: BTreeMap<String, BTreeSet<String>> = closure.clone();
    for (subject, object) in &candidate_edges {
        edges.entry(subject.clone()).or_default().insert(object.clone());
    }
    let mut properties = Vec::new();
    for (subject, reaches) in &edges {
        for middle in reaches {
            let edge_hypothetical = candidate_edges.contains(&(subject.clone(), middle.clone()));
            let mut candidates = vec![(middle.clone(), edge_hypothetical)];
            if let Some(referent) = alias_map.get(middle) {
                candidates.push((
                    referent.clone(),
                    edge_hypothetical || hypothetical_aliases.contains(middle),
                ));
            }
            for (candidate, hypothetical) in candidates {
                for (inherited, property_hypothetical) in [
                    (direct_properties.get(&candidate), hypothetical),
                    (candidate_properties.get(&candidate), true),
                ] {
                    let Some(inherited) = inherited else {
                        continue;
                    };
                    for property in inherited {
                        if direct_properties
                            .get(subject)
                            .is_none_or(|own| !own.contains(property))
                        {
                            let suffix = if property_hypothetical {
                                " (hypothetical)"
                            } else {
                                ""
                            };
                            properties.push(format!(
                                "{subject} is {property} via {middle}{suffix}"
                            ));
                        }
                    }
                }
            }
        }
    }
    properties.sort();
    let property_derived = properties.len();
    let direct_count: usize = direct.values().map(BTreeSet::len).sum();
    let covered: usize = closure.values().map(BTreeSet::len).sum();
    // A direct edge is redundant when the other direct edges already reach its
    // object from its subject; the minimal edge set is the transitive
    // reduction (the smallest distinctions).
    let mut redundant_pairs = Vec::new();
    for (subject, targets) in &direct {
        for object in targets {
            let mut seen = BTreeSet::new();
            let mut parent: BTreeMap<String, String> = BTreeMap::new();
            let mut stack: Vec<String> = targets
                .iter()
                .filter(|target| *target != object)
                .cloned()
                .collect();
            while let Some(node) = stack.pop() {
                if !seen.insert(node.clone()) {
                    continue;
                }
                if let Some(next) = direct.get(&node) {
                    for target in next {
                        if !seen.contains(target) {
                            parent.entry(target.clone()).or_insert(node.clone());
                            if target != object {
                                stack.push(target.clone());
                            }
                        }
                    }
                }
            }
            if let Some(via) = parent.get(object) {
                redundant_pairs.push(format!("{subject} -> {object} via {via}"));
            }
        }
    }
    redundant_pairs.sort();
    let redundant = redundant_pairs.len();
    let incoming: BTreeSet<String> = direct.values().flatten().cloned().collect();
    let top = nodes
        .iter()
        .filter(|node| !incoming.contains(*node))
        .count();
    ClosureReport {
        direct: direct_count,
        derived: covered.saturating_sub(direct_count),
        covered,
        top,
        pairs,
        reduction: direct_count.saturating_sub(redundant),
        redundant,
        redundant_pairs,
        properties,
        property_derived,
        aliases,
        refused_aliases,
    }
}

/// Answer a class-membership question from the definitional closure with a
/// two-premise proof. `None` is a refusal: the pair is neither stated nor
/// derived.
pub fn closure_answer(
    report: &CompactReport,
    wordnet: &WordNet,
    subject: &str,
    object: &str,
) -> Option<String> {
    let lemma = |term: &str| -> String {
        let base = normalize_claim_term(term);
        irregular_plural(&base)
            .map(str::to_string)
            .unwrap_or_else(|| wordnet.noun_lemma(&base))
    };
    let subject = lemma(subject);
    let object = lemma(object);
    if report.claims.iter().any(|claim| {
        claim.status == "admitted"
            && claim.pattern == "definition"
            && matches!(claim.verb.as_str(), "is" | "are")
            && lemma(&claim.subject) == subject
            && lemma(&claim.object) == object
    }) {
        return Some(format!("{subject} -> {object} (stated)"));
    }
    let prefix = format!("{subject} -> {object} via ");
    let pair = report
        .closure
        .pairs
        .iter()
        .find(|pair| pair.starts_with(&prefix))?;
    let middle = pair.strip_prefix(&prefix)?;
    let first = report
        .closure
        .pairs
        .iter()
        .find(|other| other.starts_with(&format!("{subject} -> {middle} via ")))
        .cloned()
        .unwrap_or_else(|| format!("{subject} -> {middle} (stated)"));
    Some(format!("{first}; {middle} -> {object}"))
}

/// The essence of a document over its compact ledger: the most condensed
/// faithful form, selected from essential sentences only. Definition and
/// rule claims outrank property claims; the lead essential sentences and
/// normative cues (must/never/invariant/…) break ties upward; length
/// penalizes. Selection is greedy by score under a fixed budget (14
/// sentences, 1,800 chars); output returns to source order. Every returned
/// sentence is the source's own, cited by its page/line — the essence is a
/// projection of the ledger, never a paraphrase.
pub fn essence_sentences(report: &CompactReport) -> Vec<CompactSentence> {
    const MAX_SENTENCES: usize = 14;
    const MAX_CHARS: usize = 1_800;
    const MAX_SENTENCE_CHARS: usize = 600;
    let pattern_rank = |pattern: &str| match pattern {
        "definition" => 3,
        "rule" | "instance" => 2,
        "property" => 1,
        _ => 0,
    };
    let mut best: BTreeMap<(usize, String), i64> = BTreeMap::new();
    for claim in &report.claims {
        let rank = pattern_rank(&claim.pattern) * 10;
        if rank > 0 {
            let slot = best
                .entry((claim.page, claim.sentence.clone()))
                .or_insert(0);
            *slot = (*slot).max(rank);
        }
    }
    const CUES: [&str; 9] = [
        "must",
        "never",
        "always",
        "invariant",
        "contract",
        "guarantee",
        "law",
        "principle",
        "only",
    ];
    struct Candidate {
        index: usize,
        score: i64,
        sentence: CompactSentence,
    }
    // The lead is forced: the first essential sentences of the document
    // outrank every later cue, because an essence that opens mid-document
    // has lost the subject it is an essence of.
    let mut lead_bonus: BTreeMap<usize, i64> = BTreeMap::new();
    {
        let mut lead_rank = 0usize;
        for (index, sentence) in report.sentences.iter().enumerate() {
            if lead_rank >= 4 {
                break;
            }
            let trimmed = sentence.sentence.trim();
            if sentence.class != SentenceClass::Essential
                || sentence.sentence.chars().count() > MAX_SENTENCE_CHARS
                || trimmed.starts_with('#')
                || !trimmed.ends_with('.')
            {
                continue;
            }
            lead_bonus.insert(index, 100 - 10 * lead_rank as i64);
            lead_rank += 1;
        }
    }
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut essential_index = 0usize;
    let mut after_heading = false;
    for (index, sentence) in report.sentences.iter().enumerate() {
        // Markdown headings classify as essential sentences with claims;
        // structure is detected textually, and headings themselves are
        // never essence content.
        if sentence.sentence.trim_start().starts_with('#') {
            after_heading = true;
            continue;
        }
        if sentence.sentence.trim_start().starts_with('|') {
            continue;
        }
        if sentence.class != SentenceClass::Essential {
            continue;
        }
        let section_bonus = if after_heading { 25 } else { 0 };
        after_heading = false;
        let lead = match essential_index {
            0 => 6,
            1 => 3,
            2 => 1,
            _ => 0,
        };
        essential_index += 1;
        let chars = sentence.sentence.chars().count();
        if chars > MAX_SENTENCE_CHARS {
            continue;
        }
        let pattern = best
            .get(&(sentence.page, sentence.sentence.clone()))
            .copied()
            .unwrap_or(0);
        let cue_hits = CUES
            .iter()
            .filter(|cue| {
                sentence
                    .sentence
                    .to_lowercase()
                    .split(|ch: char| !ch.is_ascii_alphabetic())
                    .any(|word| word == **cue)
            })
            .count() as i64;
        candidates.push(Candidate {
            index,
            score: pattern
                + cue_hits
                + section_bonus
                + lead
                + lead_bonus.get(&index).copied().unwrap_or(0)
                - chars as i64 / 400,
            sentence: sentence.clone(),
        });
    }
    candidates.sort_by(|a, b| b.score.cmp(&a.score).then(a.index.cmp(&b.index)));
    let mut picked: Vec<Candidate> = Vec::new();
    let mut total_chars = 0usize;
    for candidate in candidates {
        let chars = candidate.sentence.sentence.chars().count();
        if !picked.is_empty() && (picked.len() >= MAX_SENTENCES || total_chars + chars > MAX_CHARS)
        {
            continue;
        }
        total_chars += chars;
        picked.push(candidate);
        if picked.len() >= MAX_SENTENCES {
            break;
        }
    }
    picked.sort_by_key(|candidate| candidate.index);
    picked
        .into_iter()
        .map(|candidate| CompactSentence {
            sentence: candidate
                .sentence
                .sentence
                .trim_start_matches(['#', '>', ' '])
                .replace("**", "")
                .split_whitespace()
                .filter(|word| *word != ">")
                .collect::<Vec<_>>()
                .join(" "),
            ..candidate.sentence
        })
        .collect()
}

/// Classify sentences in `text` (or a chapter/page slice) into `essential`,
/// `duplicate`, `scaffolding`, and `unparsed`, run the integrated consistency
/// and numeric/dimensional weed, and optionally emit compacted prose gated by
/// zero-diff extraction invariance.
pub fn compact_prose(
    text: &str,
    wordnet: &WordNet,
    roster: Option<&Roster>,
    opts: CompactOptions,
) -> Result<CompactReport, String> {
    compact_prose_with_pack(text, wordnet, roster, opts, None)
}

/// The same reader with a domain pack as a premise source. The pack's aliases
/// enter the one graph before entailment, cited at page 0; a document claim
/// then chains with a domain definition it does not restate.
pub fn compact_prose_with_pack(
    text: &str,
    wordnet: &WordNet,
    roster: Option<&Roster>,
    opts: CompactOptions,
    pack: Option<&rheo_reason::domain_pack::DomainPack>,
) -> Result<CompactReport, String> {
    compact_prose_with_knowledge(text, wordnet, roster, opts, pack, None)
}

/// The same reader with a derived body from a sidecar. The render is rebuilt;
/// the entailments, closure, and weed are reused. A pack is a premise source
/// and is not cacheable with the derived body.
pub fn compact_prose_with_knowledge(
    text: &str,
    wordnet: &WordNet,
    roster: Option<&Roster>,
    opts: CompactOptions,
    pack: Option<&rheo_reason::domain_pack::DomainPack>,
    knowledge: Option<&DerivedKnowledge>,
) -> Result<CompactReport, String> {
    compact_prose_inner(text, wordnet, roster, opts, pack, knowledge, None)
}

/// The same reader with the full document's attested index and graph loaded
/// from cache. The graph is reused only for a whole-document read; a slice has
/// its own graph. The derived body is reused independently.
pub fn compact_prose_with_read(
    text: &str,
    wordnet: &WordNet,
    roster: Option<&Roster>,
    opts: CompactOptions,
    pack: Option<&rheo_reason::domain_pack::DomainPack>,
    read: CachedRead<'_>,
) -> Result<CompactReport, String> {
    compact_prose_inner(
        text,
        wordnet,
        roster,
        opts,
        pack,
        read.knowledge,
        Some((read.index, read.graph)),
    )
}

fn compact_prose_inner(
    text: &str,
    wordnet: &WordNet,
    roster: Option<&Roster>,
    opts: CompactOptions,
    pack: Option<&rheo_reason::domain_pack::DomainPack>,
    knowledge: Option<&DerivedKnowledge>,
    cached: Option<(&index::IndexReport, &graph::GraphReport)>,
) -> Result<CompactReport, String> {
    if pack.is_some() && knowledge.is_some() {
        return Err("a knowledge cache does not carry a domain pack".to_string());
    }
    let profile = std::env::var_os("RHEO_PROFILE").is_some();
    let profile_start = std::time::Instant::now();
    let built_index;
    let full_index: &index::IndexReport = match cached {
        Some((index, _)) => index,
        None => {
            built_index = index::build_filtered(text, roster, Some(wordnet));
            &built_index
        }
    };
    if profile {
        eprintln!(
            "profile index: {} ms{}",
            profile_start.elapsed().as_millis(),
            if cached.is_some() { " (supplied)" } else { "" }
        );
    }
    let graph_start = std::time::Instant::now();
    let term_counts: BTreeMap<String, usize> = full_index
        .terms
        .iter()
        .map(|term| (term.term.to_ascii_lowercase(), term.count))
        .collect();
    let DocumentSlice {
        text: slice_text,
        scope_label,
        page_range,
    } = slice_document(text, full_index, opts.chapter, opts.pages)?;

    let built_slice_index;
    let slice_index: &index::IndexReport = if scope_label.is_some() {
        built_slice_index = index::build_filtered(&slice_text, roster, Some(wordnet));
        &built_slice_index
    } else {
        full_index
    };
    let mut slice_graph = match cached {
        Some((_, graph)) if scope_label.is_none() => graph.clone(),
        _ => graph::build(&slice_text, slice_index, wordnet),
    };
    // The original ledger is the same for every candidate render; compute it
    // once, before a pack adds its cited premises.
    let base = invariance_base(&slice_text, &slice_graph);
    if profile {
        eprintln!("profile graph: {} ms", graph_start.elapsed().as_millis());
    }
    let entail_start = std::time::Instant::now();
    if let Some(pack) = pack {
        for (index, (from, to)) in pack.aliases().into_iter().enumerate() {
            let sentence = format!("{from} is {to}");
            slice_graph.claims.push(crate::graph::ClaimRow {
                id: format!("pack:{}:{index}", pack.name),
                pattern: "definition".to_string(),
                subject: from,
                verb: "is".to_string(),
                object: to,
                page: 0,
                sentence: sentence.clone(),
                clause: sentence,
                status: "admitted".to_string(),
            });
        }
    }
    let mut entailments = match knowledge {
        Some(knowledge) => knowledge.entailments.clone(),
        None => {
            let mut entailments = entailments_with_wordnet(&slice_graph, wordnet);
            entailments.extend(reduction_entailments(&slice_graph.claims, wordnet));
            entailments
        }
    };
    if profile {
        eprintln!(
            "profile entailments: {} ms{}",
            entail_start.elapsed().as_millis(),
            if knowledge.is_some() { " (cached)" } else { "" }
        );
    }
    let render_start = std::time::Instant::now();
    // A pack law is a cited premise: when the document states X <premise> and
    // X <conclusion>, the pack supplies the step. The subject must be the same
    // claim and the classes must be the pack's two phrases; anything else is a
    // class mismatch and does not fire.
    if let Some(pack) = pack {
        let admitted: Vec<&crate::graph::ClaimRow> = slice_graph
            .claims
            .iter()
            .filter(|claim| claim.status == "admitted")
            .collect();
        for (premise, conclusion) in pack.inheritances() {
            for premise_claim in &admitted {
                if normalize_claim_term(&premise_claim.object) != normalize_claim_term(&premise) {
                    continue;
                }
                for conclusion_claim in &admitted {
                    if conclusion_claim.subject != premise_claim.subject
                        || normalize_claim_term(&conclusion_claim.object)
                            != normalize_claim_term(&conclusion)
                    {
                        continue;
                    }
                    entailments.push(Entailment {
                        premise: premise_claim.id.clone(),
                        rule_id: "pack-inheritance".to_string(),
                        conclusion: conclusion_claim.id.clone(),
                        page: conclusion_claim.page,
                        interval: format!("p0-p{}", conclusion_claim.page),
                        witness: format!("pack:{}: `{premise}` -> `{conclusion}`", pack.name),
                    });
                }
            }
        }
    }
    let mut entailed_claims: BTreeMap<String, (CanonicalClaimKey, &Entailment)> = BTreeMap::new();
    for edge in &entailments {
        if matches!(
            edge.rule_id.as_str(),
            "and-elimination"
                | "definitional-chain"
                | "property-inheritance"
                | "property-instantiation"
                | "negative-inheritance"
                | "cesare"
                | "darii"
                | "ferio"
                | "festino"
                | "baroco"
                | "dimatis"
                | "transitive-reduction"
                | "rule-inheritance"
                | "sentence-conclusion"
                | "pack-inheritance"
        ) && let Some(claim) = slice_graph.claims.iter().find(|c| c.id == edge.conclusion)
        {
            entailed_claims.insert(claim.id.clone(), (canonical_claim_key(claim), edge));
        }
    }
    let mut retained_claim_ids: BTreeSet<String> = BTreeSet::new();
    let mut allowed: BTreeSet<CanonicalClaimKey> = BTreeSet::new();
    let lp_audit = rheo_prose_audit::audit(&page_normalized_text(&slice_text));

    // Index admitted claims, admitted events, and numeric constraints by (page, sentence) / sentence.
    let mut claims_by_span: BTreeMap<(usize, String), Vec<&crate::graph::ClaimRow>> =
        BTreeMap::new();
    for claim in &slice_graph.claims {
        if claim.status == "admitted" {
            claims_by_span
                .entry((claim.page, claim.sentence.clone()))
                .or_default()
                .push(claim);
        }
    }
    let mut candidate_by_span: BTreeMap<(usize, String), Vec<&crate::graph::ClaimRow>> =
        BTreeMap::new();
    for claim in &slice_graph.claims {
        if claim.status == "candidate" {
            candidate_by_span
                .entry((claim.page, claim.sentence.clone()))
                .or_default()
                .push(claim);
        }
    }
    let mut events_by_span: BTreeMap<(usize, String), Vec<&crate::graph::EventRow>> =
        BTreeMap::new();
    for event in slice_graph.admitted() {
        events_by_span
            .entry((event.page, event.sentence.clone()))
            .or_default()
            .push(event);
    }
    // The LP audit normalizes a line break to a space; the reader keeps the
    // source's break. Match on the whitespace-normalized sentence, or a
    // numeric claim in a wrapped sentence is mistaken for meta-discourse and
    // cut. A raw-string match loses the number.
    let numeric_sentences: BTreeSet<String> = lp_audit
        .claims
        .iter()
        .map(|c| sentence_key(&c.sentence))
        .collect();

    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let reading = crate::query::prose::read_document("compact", &slice_text, &is_verb);
    let mut causes: BTreeMap<String, CoverageCause> = BTreeMap::new();
    for skip in &reading.skipped {
        causes
            .entry(sentence_key(&skip.sentence))
            .or_insert_with(|| coverage_cause(&skip.reason));
    }
    let read_claims: BTreeSet<String> = reading
        .specs
        .iter()
        .map(|spec| sentence_key(&spec.claim))
        .collect();
    let mut derivations =
        rheo_reason::spec::derivations_in(&reading.specs, |a, b| reading.same_block(a, b));
    mark_pronoun_stated(&mut derivations, &reading.specs, &slice_index.pronouns);
    let candidate_sentences: BTreeSet<String> = slice_graph
        .claims
        .iter()
        .filter(|claim| claim.status == "candidate")
        .map(|claim| sentence_key(&claim.sentence))
        .collect();
    let graph_keys: BTreeSet<(String, String, String)> = slice_graph
        .claims
        .iter()
        .map(|claim| {
            (
                normalize_claim_term(&claim.subject),
                claim.verb.clone(),
                normalize_claim_term(&claim.object),
            )
        })
        .collect();
    let page_read_start = std::time::Instant::now();
    let mut page_causes: BTreeMap<(usize, usize), CoverageCause> = BTreeMap::new();
    let mut page_claims: BTreeSet<(usize, usize)> = BTreeSet::new();
    for page in reader::pages(&slice_text) {
        let page_reading = crate::query::prose::read_document("compact-page", &page.text, &is_verb);
        for skip in page_reading.skipped {
            page_causes
                .entry((page.number, skip.span.line))
                .or_insert_with(|| coverage_cause(&skip.reason));
        }
        for spec in page_reading.specs {
            if let Some(effect) = rheo_reason::spec::claim_effect(&spec) {
                page_claims.insert((page.number, effect.span.line));
            }
        }
    }
    if profile {
        eprintln!(
            "profile page read: {} ms",
            page_read_start.elapsed().as_millis()
        );
    }
    let ledger_start = std::time::Instant::now();
    let mut seen_claims: BTreeMap<CanonicalClaimKey, usize> = BTreeMap::new();
    let mut sentences = Vec::new();
    let mut essential_count = 0usize;
    let mut duplicate_count = 0usize;
    let mut entailed_sentence_count = 0usize;
    let mut scaffolding_count = 0usize;
    let mut candidate_count = 0usize;
    let mut unparsed_count = 0usize;

    let mut kept_by_page: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut span_index: Vec<(usize, (usize, usize), SentenceClass)> = Vec::new();

    let sentence_loop_start = std::time::Instant::now();
    let mut span_parse_ns = 0u128;
    for page in reader::pages(&slice_text) {
        let span_start = std::time::Instant::now();
        let page_spans = reader::sentence_spans(&page.text);
        let page_sentences = reader::sentences(&page.text);
        span_parse_ns += span_start.elapsed().as_nanos();
        for ((start, end), sent) in page_spans.into_iter().zip(page_sentences) {
            let line = page.text[..start].matches('\n').count() + 1;
            let key = (page.number, sent.clone());
            let span_claims = claims_by_span
                .get(&key)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let span_candidates = candidate_by_span
                .get(&key)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let span_events = events_by_span
                .get(&key)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let has_numeric = numeric_sentences.contains(&sentence_key(&sent));

            if !span_events.is_empty() || has_numeric {
                for claim in span_claims {
                    seen_claims
                        .entry(canonical_claim_key(claim))
                        .or_insert(page.number);
                    retained_claim_ids.insert(claim.id.clone());
                }
                let reason = if !span_claims.is_empty() {
                    format!("claim:{}", span_claims[0].pattern)
                } else if !span_events.is_empty() {
                    format!("event:{}", span_events[0].kind)
                } else {
                    "numeric_constraint".to_string()
                };
                essential_count += 1;
                kept_by_page
                    .entry(page.number)
                    .or_default()
                    .push(sent.clone());
                sentences.push(CompactSentence {
                    page: page.number,
                    line,
                    sentence: sent,
                    class: SentenceClass::Essential,
                    first_page: None,
                    reason,
                    cause: None,
                });
            } else if !span_claims.is_empty() {
                // A sentence whose every claim is derived by a retained
                // compound claim is removed, with the derivation allowed at
                // the invariance gate.
                if !span_claims.is_empty()
                    && span_claims.iter().all(|claim| {
                        entailed_claims
                            .get(&claim.id)
                            .is_some_and(|(_, edge)| retained_claim_ids.contains(&edge.premise))
                    })
                {
                    entailed_sentence_count += 1;
                    for claim in span_claims {
                        if let Some((key, _)) = entailed_claims.get(&claim.id) {
                            allowed.insert(key.clone());
                        }
                    }
                    sentences.push(CompactSentence {
                        page: page.number,
                        line,
                        sentence: sent,
                        class: SentenceClass::Entailed,
                        first_page: entailed_claims
                            .get(&span_claims[0].id)
                            .map(|(_, edge)| edge.page),
                        reason: format!(
                            "entailed: {}",
                            entailed_claims
                                .get(&span_claims[0].id)
                                .map(|(_, edge)| edge.witness.clone())
                                .unwrap_or_default()
                        ),
                        cause: None,
                    });
                    span_index.push((page.number, (start, end), SentenceClass::Entailed));
                    continue;
                }
                let mut has_new = false;
                let mut first_dup_page = None;
                for claim in span_claims {
                    let ckey = canonical_claim_key(claim);
                    if let Some(&first_page) = seen_claims.get(&ckey) {
                        if first_dup_page.is_none() {
                            first_dup_page = Some(first_page);
                        }
                    } else {
                        seen_claims.insert(ckey, page.number);
                        has_new = true;
                    }
                }
                if has_new {
                    essential_count += 1;
                    for claim in span_claims {
                        retained_claim_ids.insert(claim.id.clone());
                    }
                    kept_by_page
                        .entry(page.number)
                        .or_default()
                        .push(sent.clone());
                    sentences.push(CompactSentence {
                        page: page.number,
                        line,
                        sentence: sent,
                        class: SentenceClass::Essential,
                        first_page: None,
                        reason: format!("claim:{}", span_claims[0].pattern),
                        cause: None,
                    });
                } else {
                    duplicate_count += 1;
                    sentences.push(CompactSentence {
                        page: page.number,
                        line,
                        sentence: sent,
                        class: SentenceClass::Duplicate,
                        first_page: first_dup_page,
                        reason: format!(
                            "duplicate of p{} ({})",
                            first_dup_page.unwrap_or(page.number),
                            span_claims[0].pattern
                        ),
                        cause: None,
                    });
                }
            } else if !span_candidates.is_empty() {
                candidate_count += 1;
                kept_by_page
                    .entry(page.number)
                    .or_default()
                    .push(sent.clone());
                sentences.push(CompactSentence {
                    page: page.number,
                    line,
                    sentence: sent,
                    class: SentenceClass::Candidate,
                    first_page: None,
                    reason: format!("candidate:{}", span_candidates[0].pattern),
                    cause: None,
                });
            } else if is_toc_line(&sent) {
                scaffolding_count += 1;
                sentences.push(CompactSentence {
                    page: page.number,
                    line,
                    sentence: sent,
                    class: SentenceClass::Scaffolding,
                    first_page: None,
                    reason: "table_of_contents".to_string(),
                    cause: None,
                });
            } else if is_page_furniture(&sent) {
                scaffolding_count += 1;
                sentences.push(CompactSentence {
                    page: page.number,
                    line,
                    sentence: sent,
                    class: SentenceClass::Scaffolding,
                    first_page: None,
                    reason: "page_furniture".to_string(),
                    cause: None,
                });
            } else if is_meta_discourse(&sent) {
                scaffolding_count += 1;
                sentences.push(CompactSentence {
                    page: page.number,
                    line,
                    sentence: sent,
                    class: SentenceClass::Scaffolding,
                    first_page: None,
                    reason: "meta_discourse".to_string(),
                    cause: None,
                });
            } else {
                let key = sentence_key(&sent);
                let cause = page_causes
                    .get(&(page.number, line))
                    .copied()
                    .or_else(|| {
                        page_claims.contains(&(page.number, line)).then(|| {
                            claim_not_admitted_cause(
                                &sent,
                                page.number,
                                &candidate_sentences,
                                &graph_keys,
                                wordnet,
                            )
                        })
                    })
                    .or_else(|| causes.get(&key).copied())
                    .unwrap_or_else(|| {
                        if read_claims.contains(&key) {
                            claim_not_admitted_cause(
                                &sent,
                                page.number,
                                &candidate_sentences,
                                &graph_keys,
                                wordnet,
                            )
                        } else {
                            fallback_cause(&sent)
                        }
                    });
                kept_by_page
                    .entry(page.number)
                    .or_default()
                    .push(sent.clone());
                if matches!(
                    cause,
                    CoverageCause::ClaimNegative | CoverageCause::ClaimSpeculative
                ) {
                    candidate_count += 1;
                    sentences.push(CompactSentence {
                        page: page.number,
                        line,
                        sentence: sent,
                        class: SentenceClass::Candidate,
                        first_page: None,
                        reason: format!("candidate:{}", cause.label()),
                        cause: Some(cause),
                    });
                } else {
                    unparsed_count += 1;
                    sentences.push(CompactSentence {
                        page: page.number,
                        line,
                        sentence: sent,
                        class: SentenceClass::Unparsed,
                        first_page: None,
                        reason: "outside extractor grammar; kept intact".to_string(),
                        cause: Some(cause),
                    });
                }
            }
            let class = sentences
                .last()
                .map(|sentence| sentence.class)
                .unwrap_or(SentenceClass::Unparsed);
            span_index.push((page.number, (start, end), class));
        }
    }

    if profile {
        eprintln!(
            "profile sentence loop: {} ms",
            sentence_loop_start.elapsed().as_millis()
        );
    }
    // Integrated illogicality weed: consistency::check + rheo_prose_audit findings.
    let weed_start = std::time::Instant::now();
    let mut weed_findings = Vec::new();
    let (start_p, end_p) = page_range.unwrap_or((1, usize::MAX));
    let check_scope = Scope {
        start: start_p,
        end: end_p,
        label: scope_label
            .clone()
            .unwrap_or_else(|| "whole document".to_string()),
    };
    if knowledge.is_none()
        && let Ok(reply) = consistency::check(
            "weed",
            Some(&slice_text),
            &check_scope,
            wordnet,
            roster,
            ConsistencyKind::List,
        )
        && let Verdict::Consistency {
            pairs, temporal, ..
        } = reply.verdict
    {
        for p in pairs {
            // A revision candidate is a later value of one functional relation,
            // not a denial: it must not be reported as a contradiction.
            let revision = p.revision;
            weed_findings.push(WeedFinding {
                kind: if revision {
                    "revision".to_string()
                } else {
                    "contradiction".to_string()
                },
                page: Some(p.positive.page),
                detail: format!(
                    "p{}: `{}` vs p{}: `{}`{}",
                    p.positive.page,
                    p.positive.quote,
                    p.negative.page,
                    p.negative.quote,
                    if revision {
                        " [revision candidate]"
                    } else {
                        ""
                    }
                ),
                left: Some(Citation {
                    page: p.positive.page,
                    quote: p.positive.quote.clone(),
                }),
                right: Some(Citation {
                    page: p.negative.page,
                    quote: p.negative.quote.clone(),
                }),
            });
        }
        for t in temporal {
            weed_findings.push(WeedFinding {
                kind: "temporal_conflict".to_string(),
                page: Some(t.later.page),
                detail: format!(
                    "{} ({} p{} -> {} p{}): state `{}`",
                    t.subject, t.earlier_year, t.earlier.page, t.later_year, t.later.page, t.state
                ),
                left: None,
                right: None,
            });
        }
    }
    for finding in knowledge
        .map(|knowledge| &knowledge.weed)
        .into_iter()
        .flatten()
    {
        weed_findings.push(finding.clone());
    }
    if knowledge.is_none() {
        for finding in &lp_audit.findings {
            match finding {
            rheo_prose_audit::Finding::DimensionError {
                section,
                sentence,
                left_unit,
                left_dimension,
                right_unit,
                right_dimension,
            } => weed_findings.push(WeedFinding {
                kind: "dimension_error".to_string(),
                page: None,
                detail: format!(
                    "{section}: `{sentence}` ({left_unit} [{left_dimension:?}] vs {right_unit} [{right_dimension:?}])"
                ),
                left: None,
                right: None,
            }),
            rheo_prose_audit::Finding::Overrun(overrun) => weed_findings.push(WeedFinding {
                kind: "overrun".to_string(),
                page: None,
                detail: format!(
                    "{}: total {} > limit {}",
                    overrun.unit,
                    overrun.total_text(),
                    overrun.limit_text()
                ),
                left: None,
                right: None,
            }),
            rheo_prose_audit::Finding::Unattributed { unit, bounds } => {
                weed_findings.push(WeedFinding {
                    kind: "unattributed_bound".to_string(),
                    page: None,
                    detail: format!("{unit}: {} competing bounds", bounds.len()),
                    left: None,
                    right: None,
                })
            }
        }
        }
    }

    let build_render = |spans: &[(usize, (usize, usize), SentenceClass)],
                        keep: &dyn Fn(usize, SentenceClass) -> bool| {
        let mut emitted = String::new();
        for page in reader::pages(&slice_text) {
            // Cut exact source spans from the page's own bytes. Re-joining
            // sentences loses table columns and line-sensitive rows; the
            // redaction preserves every kept byte.
            let cuts: Vec<(usize, usize)> = spans
                .iter()
                .enumerate()
                .filter(|(index, (number, _, class))| {
                    *number == page.number && !keep(*index, *class)
                })
                .map(|(_, (_, span, _))| *span)
                .collect();
            let body = redact_spans(&page.text, &cuts);
            if body.trim().is_empty() {
                continue;
            }
            if !emitted.is_empty() {
                emitted.push('\u{c}');
            }
            emitted.push_str(&format!("=== page {} ===\n{}\n", page.number, body));
        }
        emitted
    };
    if profile {
        eprintln!(
            "profile sentence ledger: {} ms (span parse {} ms, weed {} ms)",
            ledger_start.elapsed().as_millis(),
            span_parse_ns / 1_000_000,
            weed_start.elapsed().as_millis()
        );
    }
    let near_start = std::time::Instant::now();
    let (near_duplicates, prose_gap_count) = near_duplicates(&sentences);
    if profile {
        eprintln!(
            "profile near duplicates: {} ms",
            near_start.elapsed().as_millis()
        );
    }

    let lossless_keep = |_: usize, class: SentenceClass| {
        !matches!(
            class,
            SentenceClass::Scaffolding | SentenceClass::Duplicate | SentenceClass::Entailed
        )
    };
    let mut emitted = build_render(&span_index, &lossless_keep);
    let mut inv = verify_with_base(&base, &emitted, wordnet, roster, &allowed);
    if !inv.sound && !inv.event_diff.is_empty() {
        // Retain pruned sentences that supply entity mentions needed to keep
        // attested event roles admitted in the rebuilt index.
        let role_terms: BTreeSet<String> = slice_graph
            .admitted()
            .flat_map(|e| e.roles.values().map(|v| index::normalize(v)))
            .filter(|t| !t.is_empty())
            .collect();
        for (index, s) in sentences.iter_mut().enumerate() {
            if matches!(
                s.class,
                SentenceClass::Scaffolding | SentenceClass::Duplicate | SentenceClass::Entailed
            ) && role_terms
                .iter()
                .any(|term| contains_word_ci(&s.sentence, term))
            {
                match s.class {
                    SentenceClass::Scaffolding => scaffolding_count -= 1,
                    SentenceClass::Duplicate => duplicate_count -= 1,
                    SentenceClass::Entailed => entailed_sentence_count -= 1,
                    _ => {}
                }
                s.class = SentenceClass::Unparsed;
                span_index[index].2 = SentenceClass::Unparsed;
                s.first_page = None;
                s.reason = "kept to preserve entity admission".to_string();
                s.cause = Some(other_subcause(&s.sentence));
                unparsed_count += 1;
            }
        }
    }
    // A duplicate cut is legal only when the rebuilt ledger is unchanged. If
    // it is not, keep the duplicate rather than take a rewrite that changes a
    // claim. A table header is the common cause: its removal reflows the table.
    // A folio is a bare page number: its removal cannot carry a claim, so it
    // is always safe to cut. A meta-discourse sentence or a running header is
    // retained when its removal changes the rebuilt ledger.
    let is_folio = |text: &str| {
        text.trim()
            .trim_end_matches('.')
            .chars()
            .all(|c| c.is_ascii_digit())
    };
    let stages: [&dyn Fn(&CompactSentence) -> bool; 3] = [
        &|s| s.class == SentenceClass::Duplicate,
        &|s| s.class == SentenceClass::Scaffolding && s.reason != "page_furniture",
        &|s| {
            matches!(
                s.class,
                SentenceClass::Scaffolding | SentenceClass::Entailed
            ) && !is_folio(&s.sentence)
        },
    ];
    // The entailed sentences are retried one at a time after the coarse
    // restore: one unsafe conclusion must not restore every sound one.
    let entailed_cuts: Vec<(usize, String, Option<usize>)> = sentences
        .iter()
        .enumerate()
        .filter(|(_, s)| s.class == SentenceClass::Entailed)
        .map(|(index, s)| (index, s.reason.clone(), s.first_page))
        .collect();
    // The stages are a union: one rebuild after marking every matching
    // sentence is the same final text as the staged restores, with one
    // verification instead of one per stage. The staged loop remains the
    // fallback if the union is not sound.
    if !inv.sound {
        let mut changed = false;
        for (index, s) in sentences.iter_mut().enumerate() {
            if !(stages[0](s) || stages[1](s) || stages[2](s)) {
                continue;
            }
            match s.class {
                SentenceClass::Scaffolding => scaffolding_count -= 1,
                SentenceClass::Duplicate => duplicate_count -= 1,
                SentenceClass::Entailed => entailed_sentence_count -= 1,
                _ => {}
            }
            s.class = SentenceClass::Unparsed;
            span_index[index].2 = SentenceClass::Unparsed;
            s.first_page = None;
            s.reason = "kept: its cut changes the ledger".to_string();
            s.cause = Some(other_subcause(&s.sentence));
            unparsed_count += 1;
            changed = true;
        }
        if changed {
            emitted = build_render(&span_index, &lossless_keep);
            inv = verify_with_base(&base, &emitted, wordnet, roster, &allowed);
        }
    }
    for restore in stages {
        if inv.sound {
            break;
        }
        let mut changed = false;
        for (index, s) in sentences.iter_mut().enumerate() {
            if !restore(s) {
                continue;
            }
            match s.class {
                SentenceClass::Scaffolding => scaffolding_count -= 1,
                SentenceClass::Duplicate => duplicate_count -= 1,
                SentenceClass::Entailed => entailed_sentence_count -= 1,
                _ => {}
            }
            if std::env::var("RHEO_DEBUG_CUT").is_ok() {
                eprintln!(
                    "CUT p{} {:?} claim_diff={:?} event_diff={:?}",
                    s.page, s.sentence, inv.claim_diff, inv.event_diff
                );
            }
            s.class = SentenceClass::Unparsed;
            span_index[index].2 = SentenceClass::Unparsed;
            s.first_page = None;
            s.reason = "kept: its cut changes the ledger".to_string();
            s.cause = Some(other_subcause(&s.sentence));
            unparsed_count += 1;
            changed = true;
        }
        if changed {
            emitted = build_render(&span_index, &lossless_keep);
            inv = verify_with_base(&base, &emitted, wordnet, roster, &allowed);
        }
    }
    // A cut is verified per sentence: keep every entailed cut whose own render
    // leaves the ledger sound, and retain only the ones that change it.
    for (index, reason, first_page) in entailed_cuts {
        if sentences[index].class != SentenceClass::Unparsed {
            continue;
        }
        sentences[index].class = SentenceClass::Entailed;
        span_index[index].2 = SentenceClass::Entailed;
        let trial = build_render(&span_index, &lossless_keep);
        let trial_inv = verify_with_base(&base, &trial, wordnet, roster, &allowed);
        if trial_inv.sound {
            sentences[index].reason = reason;
            sentences[index].first_page = first_page;
            sentences[index].cause = None;
            entailed_sentence_count += 1;
            unparsed_count -= 1;
            emitted = trial;
            inv = trial_inv;
        } else {
            if std::env::var("RHEO_DEBUG_CUT").is_ok() {
                eprintln!(
                    "SALVAGE-RETAIN p{} {:?} claim_diff={:?}",
                    sentences[index].page, sentences[index].sentence, trial_inv.claim_diff
                );
            }
            sentences[index].class = SentenceClass::Unparsed;
            span_index[index].2 = SentenceClass::Unparsed;
            sentences[index].cause = Some(other_subcause(&sentences[index].sentence));
            sentences[index].reason = "kept: its cut changes the ledger".to_string();
        }
    }
    // The span-cut condensation: source bytes minus the cuts whose removal
    // leaves the claim/event/number ledger unchanged. Candidates are never cut
    // (rule 29); unparsed/scaffolding/duplicate spans are. A sentence the
    // ledger diff names is restored, so the cut is counterexample-guided, not
    // a class whitelist.
    // The licensed ceiling: the characters the layout laws may remove without
    // changing the ledger. It is computed from the same predicates the span cut
    // uses, so a user asking for a ratio is answered with the number the engine
    // can actually license — never with the lossy condensation's ratio.
    let baseline_chars = build_render(&span_index, &|_, _| true).chars().count();
    let mut licensed_chars = 0usize;
    for (index, sentence) in sentences.iter().enumerate() {
        if sentence.class != SentenceClass::Unparsed {
            continue;
        }
        let Some(cause) = sentence.cause else {
            continue;
        };
        if !cuttable_cause(cause) {
            continue;
        }
        let boundary = index
            .checked_sub(1)
            .and_then(|previous| sentences.get(previous))
            .map(is_layout_neighbour)
            .unwrap_or(false)
            || sentences
                .get(index + 1)
                .map(is_layout_neighbour)
                .unwrap_or(false);
        if !boundary {
            licensed_chars += sentence.sentence.chars().count();
        }
    }
    let licensed_bps = if baseline_chars == 0 {
        0
    } else {
        (licensed_chars as u64 * 10_000 / baseline_chars as u64) as u32
    };
    let span_cut = opts.span_cut.then(|| {
        let mut cut = vec![false; sentences.len()];
        for (index, sentence) in sentences.iter().enumerate() {
            let boundary = index
                .checked_sub(1)
                .and_then(|previous| sentences.get(previous))
                .map(is_layout_neighbour)
                .unwrap_or(false)
                || sentences.get(index + 1).map(is_layout_neighbour).unwrap_or(false);
            if sentence.class == SentenceClass::Unparsed
                && sentence.cause.map(cuttable_cause).unwrap_or(false)
                && !boundary
            {
                cut[index] = true;
            }
        }
        let keep = |cut: &[bool], index: usize, class: SentenceClass| {
            !matches!(
                class,
                SentenceClass::Scaffolding | SentenceClass::Duplicate | SentenceClass::Entailed
            ) && !(class == SentenceClass::Unparsed
                && cut.get(index).copied().unwrap_or(false))
        };
        // The baseline is the same renderer with no cuts, so the page headers
        // it adds are not counted as a reduction and a one-line cut is visible.
        let before_chars = baseline_chars;
        let mut text = build_render(&span_index, &|index, class| keep(&cut, index, class));
        let mut check =
            verify_with_base(&base, &text, wordnet, roster, &allowed);
        let mut iterations = 0usize;
        let mut retained: Vec<SpanRetained> = Vec::new();
        // An attested event's role terms are entities: a cut sentence that
        // mentions one may be the only support that admits it, so it is
        // restored before the diff keys are matched.
        let role_terms: BTreeSet<String> = slice_graph
            .admitted()
            .flat_map(|event| event.roles.values().map(|value| index::normalize(value)))
            .filter(|term| !term.is_empty())
            .collect();
        while !check.sound && iterations < 12 {
            iterations += 1;
            if !check.event_diff.is_empty() {
                for index in 0..sentences.len() {
                    if !cut[index] {
                        continue;
                    }
                    if role_terms
                        .iter()
                        .any(|term| contains_word_ci(&sentences[index].sentence, term))
                    {
                        cut[index] = false;
                        if !retained
                            .iter()
                            .any(|r| r.sentence == sentences[index].sentence)
                        {
                            retained.push(SpanRetained {
                                cause: "event",
                                sentence: sentences[index].sentence.clone(),
                            });
                        }
                    }
                }
            }
            let mut keys: Vec<(String, &'static str, bool)> = Vec::new();
            for diff in &check.number_diff {
                let mut parts = diff.split_whitespace();
                if let Some(value) = parts.next() {
                    // A number key carries punctuation (0.767, 79/103); a strict
                    // whole-word match cannot see it, so use a raw substring.
                    keys.push((value.to_string(), "number", true));
                }
                // The number's subject is the phrase the audit bound it to; a
                // cut sentence that mentions it is the usual cause.
                if let Some(subject) = parts
                    .nth(1)
                    .filter(|subject| subject.chars().count() >= 3 && *subject != "()")
                {
                    keys.push((subject.to_string(), "number", false));
                }
            }
            for diff in &check.event_diff {
                if let Some(agent) = diff.split('|').next() {
                    keys.push((agent.trim().to_string(), "event", false));
                }
            }
            for diff in &check.claim_diff {
                let rest = diff.split_once(':').map(|(_, rest)| rest).unwrap_or(diff);
                if let Some(subject) = rest.split('|').next() {
                    keys.push((subject.trim().to_string(), "claim", false));
                }
            }
            let mut restored = 0usize;
            for (key, cause, raw) in keys {
                if key.chars().count() < 3 {
                    continue;
                }
                // A cut sentence that carries the key is the cause; a source
                // neighbour is the cause when the cut reflowed a wrapped line.
                let mut hit: Vec<usize> = Vec::new();
                for (index, sentence) in sentences.iter().enumerate() {
                    if !cut[index] {
                        continue;
                    }
                    let matched = if raw {
                        sentence.sentence.contains(&key)
                    } else {
                        contains_word_ci(&sentence.sentence, &key)
                    };
                    if matched {
                        hit.push(index);
                    }
                }
                if hit.is_empty() {
                    for (index, _sentence) in sentences.iter().enumerate() {
                        if !cut[index] {
                            continue;
                        }
                        let near = index
                            .checked_sub(1)
                            .and_then(|previous| sentences.get(previous))
                            .map(|other| contains_word_ci(&other.sentence, &key))
                            .unwrap_or(false)
                            || sentences
                                .get(index + 1)
                                .map(|other| contains_word_ci(&other.sentence, &key))
                                .unwrap_or(false);
                        if near {
                            hit.push(index);
                        }
                    }
                }
                for index in hit {
                    if !cut[index] {
                        continue;
                    }
                    cut[index] = false;
                    if !retained
                        .iter()
                        .any(|r| r.sentence == sentences[index].sentence)
                    {
                        retained.push(SpanRetained {
                            cause,
                            sentence: sentences[index].sentence.clone(),
                        });
                    }
                    restored += 1;
                }
            }
            if restored == 0 {
                break;
            }
            text = build_render(&span_index, &|index, class| keep(&cut, index, class));
            check =
                verify_with_base(&base, &text, wordnet, roster, &allowed);
        }
        // The key heuristic is not a proof. When it leaves a residual diff,
        // restore cuts largest-first until the ledger is unchanged; the
        // all-kept render is the verified sound base, so this always lands on
        // a sound cut rather than emitting an unsound one.
        if !check.sound {
            let mut order: Vec<usize> = (0..sentences.len()).filter(|index| cut[*index]).collect();
            order.sort_by_key(|index| {
                std::cmp::Reverse(sentences[*index].sentence.chars().count())
            });
            for index in order {
                cut[index] = false;
                text = build_render(&span_index, &|index, class| keep(&cut, index, class));
                check = verify_compaction_invariance_with(
                    &slice_text,
                    &text,
                    wordnet,
                    roster,
                    &allowed,
                );
                if !retained
                    .iter()
                    .any(|r| r.sentence == sentences[index].sentence)
                {
                    retained.push(SpanRetained {
                        cause: "ledger",
                        sentence: sentences[index].sentence.clone(),
                    });
                }
                if check.sound {
                    break;
                }
            }
        }
        let after_chars = text.chars().count();
        let reduction_bps = if before_chars == 0 {
            0
        } else {
            (before_chars.saturating_sub(after_chars) as u64 * 10_000 / before_chars as u64) as u32
        };
        let refusal = if check.sound {
            None
        } else {
            Some(format!(
                "the span cut is unsound: {} claim, {} event, {} number diff(s); {} sentence(s) retained",
                check.claim_diff.len(),
                check.event_diff.len(),
                check.number_diff.len(),
                retained.len()
            ))
        };
        // Every dropped sentence names its law. The counts partition the
        // dropped set, so a class with no licence is a hole in the receipt.
        let cause_law = |cause: CoverageCause| match cause {
            CoverageCause::Code => rheo_reason::license::CutLaw::LayoutCode,
            CoverageCause::PageFurniture => rheo_reason::license::CutLaw::LayoutFurniture,
            CoverageCause::NoVerb
            | CoverageCause::NoTerminal
            | CoverageCause::NotDeclarative => rheo_reason::license::CutLaw::LayoutNonClaim,
            _ => rheo_reason::license::CutLaw::LayoutOther,
        };
        let mut licences: Vec<(&'static str, &'static str, usize, usize, usize, String)> =
            Vec::new();
        let mut dropped_sentences = 0usize;
        for (index, sentence) in sentences.iter().enumerate() {
            let (law, cause) = if cut[index] {
                let cause = sentence.cause.unwrap_or(CoverageCause::Other);
                (cause_law(cause), cause.label())
            } else {
                match sentence.class {
                    SentenceClass::Scaffolding => (rheo_reason::license::CutLaw::Scaffolding, "scaffolding"),
                    SentenceClass::Duplicate => (rheo_reason::license::CutLaw::Duplicate, "duplicate"),
                    SentenceClass::Entailed => (rheo_reason::license::CutLaw::Entailed, "entailed"),
                    _ => continue,
                }
            };
            let chars = sentence.sentence.chars().count();
            dropped_sentences += 1;
            match licences
                .iter_mut()
                .find(|(name, cited, ..)| *name == law.name() && *cited == cause)
            {
                Some(entry) => {
                    entry.2 += 1;
                    entry.3 += chars;
                }
                None => licences.push((
                    law.name(),
                    cause,
                    1,
                    chars,
                    sentence.page,
                    sentence.sentence.clone(),
                )),
            }
        }
        licences.sort_by_key(|(law, cause, ..)| (*law, *cause));
        let licences: Vec<CutLicence> = licences
            .into_iter()
            .map(|(law, cause, dropped, chars, sample_page, sample)| CutLicence {
                law,
                cause,
                obligations: rheo_reason::license::CutLaw::ALL
                    .iter()
                    .find(|candidate| candidate.name() == law)
                    .map(|candidate| candidate.obligations())
                    .unwrap_or(&[]),
                dropped,
                chars,
                sample_page,
                sample: clean_sample(&sample),
            })
            .collect();
        SpanCondensation {
            text: check.sound.then_some(text),
            before_chars,
            after_chars,
            reduction_bps,
            sound: check.sound,
            iterations,
            retained,
            licences,
            dropped: dropped_sentences,
            diffs: check
                .claim_diff
                .iter()
                .map(|d| format!("claim {d}"))
                .chain(check.event_diff.iter().map(|d| format!("event {d}")))
                .chain(check.number_diff.iter().map(|d| format!("number {d}")))
                .take(12)
                .collect(),
            refusal,
        }
    });
    let condensation = opts.condense.then(|| {
        // The law core is the admitted ledger: essential sentences keep their
        // exact source spans. Everything else is dropped and counted; this is
        // a labelled condensation, never a sound render.
        let toc_pages: BTreeSet<usize> = reader::pages(&slice_text)
            .into_iter()
            .filter(|page| is_toc_page(&page.text))
            .map(|page| page.number)
            .collect();
        let mut definitions: BTreeSet<&str> = slice_graph
            .claims
            .iter()
            .filter(|claim| {
                claim.status == "admitted"
                    && claim.pattern == "definition"
                    && definitional_relation(&claim.subject, &claim.object, wordnet, &term_counts)
                    && !is_framing(&claim.sentence)
            })
            .map(|claim| claim.sentence.as_str())
            .collect();

        let head_term = |text: &str| -> String {
            text.split_whitespace()
                .rev()
                .map(|word| {
                    word.trim_matches(|ch: char| !ch.is_alphanumeric())
                        .to_ascii_lowercase()
                })
                .find(|word| !word.is_empty())
                .unwrap_or_default()
        };
        let mut defined_terms: BTreeSet<String> = BTreeSet::new();
        let mut definition_claims = Vec::new();
        for claim in slice_graph.claims.iter().filter(|claim| {
            claim.status == "admitted"
                && claim.pattern == "definition"
                && definitional_relation(&claim.subject, &claim.object, wordnet, &term_counts)
                && !is_framing(&claim.sentence)
        }) {
            let term = head_term(&claim.subject);
            if !term.is_empty() {
                defined_terms.insert(term);
                definition_claims.push(claim);
            }
        }
        // The cue often lives in a sentence the claim reader left unparsed
        // ("we call the implicate order"). Read the whole sentence ledger.
        for sentence in &sentences {
            if matches!(
                sentence.class,
                SentenceClass::Scaffolding | SentenceClass::Duplicate
            ) {
                continue;
            }
            for term in cue_term_heads(&sentence.sentence) {
                if wordnet.is_noun(&term) {
                    defined_terms.insert(term);
                    definitions.insert(sentence.sentence.as_str());
                }
            }
        }
        let admitted_total = slice_graph
            .claims
            .iter()
            .filter(|claim| claim.status == "admitted")
            .count();
        // A term used by at least 2% of the admitted claims is common; the
        // rest of the frontier is the technical review list.
        let common_threshold = (admitted_total / 50).max(5);
        let mut supported_claims = 0usize;
        let mut undefined: BTreeMap<String, usize> = BTreeMap::new();
        for claim in slice_graph
            .claims
            .iter()
            .filter(|claim| claim.status == "admitted")
        {
            let subject = head_term(&claim.subject);
            let object = head_term(&claim.object);
            if defined_terms.contains(&subject) || defined_terms.contains(&object) {
                supported_claims += 1;
            } else {
                for term in [subject, object] {
                    if term.chars().count() > 2
                        && !crate::reader::stopword(&term)
                        && wordnet.is_noun(&term)
                    {
                        *undefined.entry(term).or_default() += 1;
                    }
                }
            }
        }
        let mut undefined_frontier: Vec<(String, usize, &'static str)> = undefined
            .into_iter()
            .filter(|(term, _)| term.chars().count() >= 3 && !term.contains('.'))
            .map(|(term, claims)| {
                let kind = if claims >= common_threshold {
                    "common"
                } else {
                    "technical"
                };
                (term, claims, kind)
            })
            .collect();
        undefined_frontier.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
        undefined_frontier.truncate(20);
        let _ = &definition_claims;
        // A cue names a term the copula pattern misses; it is a definition only
        // when the head is a recurring noun term.
        for claim in slice_graph
            .claims
            .iter()
            .filter(|claim| claim.status == "admitted" || claim.status == "candidate")
        {
            for term in cue_term_heads(&claim.sentence) {
                if wordnet.is_noun(&term) {
                    defined_terms.insert(term);
                    definitions.insert(claim.sentence.as_str());
                }
            }
        }
        let equations: BTreeSet<usize> = if opts.core {
            sentences
                .iter()
                .enumerate()
                .filter(|(_, sentence)| {
                    sentence.class == SentenceClass::Unparsed
                        && !toc_pages.contains(&sentence.page)
                        && equation_law(&sentence.sentence)
                })
                .map(|(index, _)| index)
                .collect()
        } else {
            BTreeSet::new()
        };
        let core_keep: Vec<bool> = sentences
            .iter()
            .enumerate()
            .map(|(index, sentence)| {
                !opts.core
                    || (sentence.class == SentenceClass::Essential
                        && (definitions.contains(sentence.sentence.as_str())
                            || has_law_cue(&sentence.sentence)))
                    || equations.contains(&index)
            })
            .collect();
        let starts_deictic = |sentence: &str| {
            sentence
                .split_whitespace()
                .next()
                .map(|word| {
                    matches!(
                        word.trim_matches(|ch: char| !ch.is_alphanumeric()),
                        "This"
                            | "These"
                            | "It"
                            | "They"
                            | "Such"
                            | "Nor"
                            | "But"
                            | "Thus"
                            | "Hence"
                            | "That"
                    )
                })
                .unwrap_or(false)
        };
        let mut antecedents = 0usize;
        let mut text = String::new();
        if opts.core {
            // A core is ranked by the kind of distinction, not page order:
            // definitions first, then invariants, then other constraints.
            let invariant = |sentence: &str| {
                sentence
                    .split(|ch: char| !ch.is_alphanumeric())
                    .any(|word| word.eq_ignore_ascii_case("invariant"))
            };
            let mut items: Vec<(u8, usize, usize)> = sentences
                .iter()
                .enumerate()
                .filter(|(index, sentence)| {
                    (sentence.class == SentenceClass::Essential || equations.contains(index))
                        && core_keep.get(*index).copied().unwrap_or(false)
                        && !toc_pages.contains(&sentence.page)
                })
                .map(|(index, sentence)| {
                    let rank = if definitions.contains(sentence.sentence.as_str()) {
                        0
                    } else if equations.contains(&index) {
                        1
                    } else if invariant(&sentence.sentence) {
                        2
                    } else {
                        3
                    };
                    (rank, sentence.page, index)
                })
                .collect();
            items.sort_by_key(|(rank, page, index)| (*rank, *page, *index));
            for (_, page, index) in items {
                let clean = clean_sentence(&sentences[index].sentence);
                if clean.is_empty() {
                    continue;
                }
                if !text.is_empty() {
                    text.push('\u{c}');
                }
                text.push_str(&format!("=== page {page} ===\n{clean}\n"));
            }
        } else {
            for page in reader::pages(&slice_text) {
                if toc_pages.contains(&page.number) {
                    continue;
                }
                let mut paragraph = String::new();
                let mut paragraphs: Vec<String> = Vec::new();
                let mut previous_end: Option<usize> = None;
                let mut previous_kept: Option<usize> = None;
                for (index, sentence) in sentences.iter().enumerate() {
                    if sentence.page != page.number {
                        continue;
                    }
                    let structural = sentence.class == SentenceClass::Unparsed
                        && (sentence.cause == Some(CoverageCause::Heading)
                            || heading_like(&sentence.sentence));
                    if !structural
                        && (sentence.class != SentenceClass::Essential
                            || !core_keep.get(index).copied().unwrap_or(false))
                    {
                        continue;
                    }
                    let span = span_index
                        .get(index)
                        .map(|(_, (start, end), _)| (*start, *end));
                    let gap = match (previous_end, span) {
                        (Some(end), Some((start, _)))
                            if end <= start && start <= page.text.len() =>
                        {
                            &page.text[end..start]
                        }
                        _ => "",
                    };
                    if !paragraph.is_empty()
                        && (gap.contains("\n\n") || gap.matches('\n').count() >= 2)
                    {
                        paragraphs.push(std::mem::take(&mut paragraph));
                    }
                    let clean = clean_sentence(&sentence.sentence);
                    if !clean.is_empty() {
                        if structural {
                            if !paragraph.is_empty() {
                                paragraphs.push(std::mem::take(&mut paragraph));
                            }
                            paragraphs.push(heading_line(&clean));
                        } else {
                            let needs_antecedent = starts_deictic(&clean)
                                && previous_kept.is_none_or(|previous| previous + 1 < index);
                            if needs_antecedent
                                && let Some(antecedent) =
                                    (0..index).rev().take(40).find(|candidate| {
                                        matches!(
                                            sentences[*candidate].class,
                                            SentenceClass::Essential | SentenceClass::Candidate
                                        ) && !toc_pages.contains(&sentences[*candidate].page)
                                            && sentences[*candidate]
                                                .sentence
                                                .trim_end()
                                                .ends_with('.')
                                    })
                            {
                                let text = clean_sentence(&sentences[antecedent].sentence);
                                if !text.is_empty() {
                                    if !paragraph.is_empty() {
                                        paragraph.push(' ');
                                    }
                                    paragraph.push_str(&text);
                                    antecedents += 1;
                                }
                            }
                            if !paragraph.is_empty() {
                                paragraph.push(' ');
                            }
                            paragraph.push_str(&clean);
                        }
                    }
                    previous_end = span.map(|(_, end)| end);
                    previous_kept = Some(index);
                }
                if !paragraph.is_empty() {
                    paragraphs.push(paragraph);
                }
                if paragraphs.is_empty() {
                    continue;
                }
                if !text.is_empty() {
                    text.push('\u{c}');
                }
                // The reading render double-spaces paragraphs, like every
                // other prose response surface.
                text.push_str(&format!(
                    "=== page {} ===\n{}\n",
                    page.number,
                    paragraphs.join("\n\n\n")
                ));
            }
        }
        let before_chars = slice_text.chars().count();
        let kept_chars: usize = sentences
            .iter()
            .enumerate()
            .filter(|(index, sentence)| {
                (sentence.class == SentenceClass::Essential || equations.contains(index))
                    && core_keep.get(*index).copied().unwrap_or(false)
                    && !toc_pages.contains(&sentence.page)
            })
            .map(|(_, sentence)| sentence.sentence.chars().count())
            .sum();
        let kept_sentences = sentences
            .iter()
            .enumerate()
            .filter(|(index, sentence)| {
                (sentence.class == SentenceClass::Essential || equations.contains(index))
                    && core_keep.get(*index).copied().unwrap_or(false)
                    && !toc_pages.contains(&sentence.page)
            })
            .count();
        let mut dropped = Vec::new();
        for (class, label) in [
            (SentenceClass::Candidate, "candidate"),
            (SentenceClass::Unparsed, "unparsed"),
            (SentenceClass::Scaffolding, "scaffolding"),
            (SentenceClass::Duplicate, "duplicate"),
            (SentenceClass::Entailed, "entailed"),
        ] {
            let rows: Vec<&CompactSentence> = sentences
                .iter()
                .filter(|sentence| sentence.class == class && !toc_pages.contains(&sentence.page))
                .collect();
            if rows.is_empty() {
                continue;
            }
            dropped.push(CondensationDrop {
                class: label.to_string(),
                sentences: rows.len(),
                chars: rows
                    .iter()
                    .map(|sentence| sentence.sentence.chars().count())
                    .sum(),
            });
        }
        let navigation: Vec<&CompactSentence> = sentences
            .iter()
            .filter(|sentence| toc_pages.contains(&sentence.page))
            .collect();
        if !navigation.is_empty() {
            dropped.push(CondensationDrop {
                class: "navigation".to_string(),
                sentences: navigation.len(),
                chars: navigation
                    .iter()
                    .map(|sentence| sentence.sentence.chars().count())
                    .sum(),
            });
        }
        Condensation {
            lossy: true,
            core: opts.core,
            antecedents,
            law_spans: equations.len(),
            defined_terms: defined_terms.len(),
            supported_claims,
            undefined_frontier,
            kept_sentences,
            kept_chars,
            before_chars,
            after_chars: text.chars().count(),
            dropped,
            text,
        }
    });
    let cuts = Cut::rows(&sentences);
    // Coverage partitions the final unparsed set by construction: a sentence
    // reclassified to Unparsed after a salvage is counted with its cause, so
    // the table cannot drift from the sentences it describes.
    let mut coverage_by_cause: BTreeMap<CoverageCause, (usize, usize)> = COVERAGE_CAUSES
        .iter()
        .map(|cause| (*cause, (0, 0)))
        .collect();
    for sentence in sentences
        .iter()
        .filter(|sentence| sentence.class == SentenceClass::Unparsed)
    {
        let entry = coverage_by_cause
            .entry(sentence.cause.unwrap_or(CoverageCause::Other))
            .or_default();
        entry.0 += 1;
        entry.1 += sentence.sentence.chars().count();
    }
    let coverage: Vec<CoverageCount> = COVERAGE_CAUSES
        .iter()
        .map(|cause| {
            let (sentences, chars) = coverage_by_cause.get(cause).copied().unwrap_or((0, 0));
            CoverageCount {
                cause: *cause,
                sentences,
                chars,
            }
        })
        .collect();
    let annotated_text = inv.sound.then(|| format!("{emitted}{}", cut_ledger(&cuts)));
    let compacted_text = if inv.sound { Some(emitted) } else { None };
    let invariance = inv;
    let refusal = if invariance.sound {
        None
    } else {
        let first_claim = invariance
            .claim_diff
            .first()
            .map(String::as_str)
            .unwrap_or("none");
        let first_event = invariance
            .event_diff
            .first()
            .map(String::as_str)
            .unwrap_or("none");
        let first_number = invariance
            .number_diff
            .first()
            .map(String::as_str)
            .unwrap_or("none");
        Some(format!(
            "unsound compaction: {} claim, {} event, {} number diff(s); first claim: {first_claim}; first event: {first_event}; first number: {first_number}",
            invariance.claim_diff.len(),
            invariance.event_diff.len(),
            invariance.number_diff.len()
        ))
    };
    let mut law_coverage: BTreeMap<String, usize> = PROSE_LAW_CLASSES
        .iter()
        .map(|class| ((*class).to_string(), 0))
        .collect();
    for edge in &entailments {
        *law_coverage
            .entry(prose_law_class(&edge.rule_id).to_string())
            .or_default() += 1;
    }

    let closure = match knowledge {
        Some(knowledge) => knowledge.closure.clone(),
        None => class_closure(&slice_graph.claims, wordnet),
    };
    if profile {
        eprintln!(
            "profile render/condense: {} ms (total {} ms)",
            render_start.elapsed().as_millis(),
            profile_start.elapsed().as_millis()
        );
    }
    Ok(CompactReport {
        scope_label,
        page_range,
        total_sentences: sentences.len(),
        essential_count,
        duplicate_count,
        scaffolding_count,
        unparsed_count,
        sentences,
        cuts,
        law_coverage,
        weed_findings,
        entailed_count: entailed_claims.len(),
        entailed_sentence_count,
        closure,
        candidate_count,
        coverage,
        entailments,
        derivations,
        near_duplicates,
        prose_gap_count,
        claims: slice_graph.claims.clone(),
        invariance,
        refusal,
        condensation,
        span_cut,
        licensed_chars,
        licensed_bps,
        compacted_text,
        annotated_text,
    })
}

/// A derivation is `stated` when its consequent is an **unguarded** admitted
/// claim (a conditional states its antecedent, not its consequent) or a
/// pronoun whose antecedent is the condition's subject (`Jane is smart -> she
/// is fast`; the conclusion is `Jane is fast`). The reader's pronoun row is
/// the witness: a single candidate and a sentence that contains the clause.
/// The law only marks the derivation's `stated` flag; it never rewrites a
/// claim or a cut. A row with zero or several candidates refuses.
fn mark_pronoun_stated(
    derivations: &mut [rheo_reason::spec::Derivation],
    specs: &[rheo_reason::spec::Spec],
    pronouns: &[crate::index::PronounRow],
) {
    let conclusions: Vec<(String, String)> = specs
        .iter()
        .filter_map(|spec| {
            // A guarded spec states a conditional, not its consequent; only an
            // unguarded claim can be the derivation's stated conclusion.
            if spec.effects.iter().any(|effect| effect.kind == "guard") {
                return None;
            }
            let claim = rheo_reason::spec::claim_effect(spec)?;
            let raw = format!("{} {} {}", claim.subject, claim.relation, claim.object);
            Some((raw.clone(), rheo_reason::spec::condition_key(&raw)))
        })
        .collect();
    let resolve = |text: &str| -> Option<String> {
        let first = text.split_whitespace().next()?;
        let pronoun = first
            .trim_matches(|ch: char| !ch.is_alphabetic())
            .to_ascii_lowercase();
        if !matches!(pronoun.as_str(), "he" | "she" | "it" | "they") {
            return None;
        }
        let row = pronouns.iter().find(|row| {
            row.pronoun.eq_ignore_ascii_case(&pronoun)
                && row.sentence.contains(text.trim())
                && row.candidates.len() == 1
        })?;
        let entity = row.candidates.first()?;
        let rest = text[first.len()..].trim_start();
        Some(format!("{entity} {rest}"))
    };
    for derivation in derivations.iter_mut().filter(|d| !d.stated) {
        // A demonstrative implication's consequent is the sentence's own
        // complement ("This implies that S"); the text states S even with no
        // `therefore` marker, so the label is true by construction.
        if derivation.rule == "demonstrative implication" {
            derivation.stated = true;
            continue;
        }
        let base = rheo_reason::spec::condition_key(&derivation.consequent);
        let resolved =
            resolve(&derivation.consequent).map(|text| rheo_reason::spec::condition_key(&text));
        let stated = conclusions.iter().any(|(raw, key)| {
            *key == base
                || resolved.as_deref() == Some(key.as_str())
                || resolve(raw)
                    .map(|text| rheo_reason::spec::condition_key(&text))
                    .as_deref()
                    == Some(base.as_str())
        });
        if stated {
            derivation.stated = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prefix_join_matches_the_naive_pair_scan() {
        let mut rows: Vec<(usize, String, BTreeSet<String>)> = (0..80)
            .map(|index| {
                let size = 4 + (index % 9);
                let words: BTreeSet<String> = (0..size)
                    .map(|word| format!("w{}", (index * 3 + word * 5) % 17))
                    .collect();
                (index / 10, format!("s{index}"), words)
            })
            .collect();
        rows.push((
            8,
            "crafted-a".to_string(),
            ["alpha", "beta", "gamma", "delta"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ));
        rows.push((
            8,
            "crafted-b".to_string(),
            ["alpha", "beta", "gamma", "delta", "epsilon"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        ));
        let mut fast = near_pairs(&rows);
        let mut slow = near_pairs_naive(&rows);
        fast.sort();
        slow.sort();
        let only_fast: Vec<_> = fast.iter().filter(|pair| !slow.contains(pair)).collect();
        let only_slow: Vec<_> = slow.iter().filter(|pair| !fast.contains(pair)).collect();
        assert!(
            only_fast.is_empty() && only_slow.is_empty(),
            "fast-only {only_fast:?} slow-only {only_slow:?}"
        );
        assert!(!fast.is_empty());
    }

    #[test]
    fn an_additive_suffix_is_not_the_object() {
        assert_eq!(normalize_claim_term("animal too"), "animal");
        assert_eq!(normalize_claim_term("a dog"), "dog");
        assert_eq!(normalize_claim_term("animal"), "animal");
    }

    #[test]
    fn cue_terms_read_named_definitions() {
        assert_eq!(
            cue_term_heads("a framework which we call the implicate order"),
            vec!["order"]
        );
        assert_eq!(
            cue_term_heads("which is called an observable"),
            vec!["observable"]
        );
        assert_eq!(cue_term_heads("we call spin"), vec!["spin"]);
        assert_eq!(
            cue_term_heads(
                "In chapter 15, the final chapter of the book, we introduce a radically new overall framework which we call the implicate or enfolded order."
            ),
            vec!["order"]
        );
    }

    #[test]
    fn clean_sentence_heals_a_wrap_and_collapses_layout() {
        assert_eq!(
            clean_sentence("theory nec-\nessarily causal"),
            "theory necessarily causal"
        );
        assert_eq!(clean_sentence("one\n    two"), "one two");
        assert_eq!(clean_sentence("keep  the  space?"), "keep  the  space?");
        assert_eq!(heading_line("# Notes"), "# Notes");
        assert_eq!(heading_line("2.1 Ontology"), "## 2.1 Ontology");
    }

    #[test]
    fn modality_falsifiers_flag_missing_test_and_enforced_may() {
        let dir = std::env::temp_dir().join(format!("rheo-ops-modality-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("tests")).unwrap();
        fs::write(
            dir.join("src/lib.rs"),
            "pub fn f() { panic!(\"page break forbidden\"); }\n",
        )
        .unwrap();
        fs::write(dir.join("tests/basic.rs"), "#[test] fn checks_sort() {}\n").unwrap();
        let spec = dir.join("spec.md");
        fs::write(
            &spec,
            "Values must stay in one sort.\n\
             Values must satisfy phantom_invariant.\n\
             A listing may cross a page break.\n\
             An unmapped rule should hold.\n",
        )
        .unwrap();
        let mapping = vec![
            ModalityMapping {
                cue: "one sort".to_string(),
                test_pattern: "checks_sort".to_string(),
                reject_pattern: String::new(),
            },
            ModalityMapping {
                cue: "phantom_invariant".to_string(),
                test_pattern: "checks_phantom".to_string(),
                reject_pattern: String::new(),
            },
            ModalityMapping {
                cue: "page break".to_string(),
                test_pattern: String::new(),
                reject_pattern: r"panic!\(.*page break".to_string(),
            },
        ];
        let report = check_modality(&spec, &mapping, &dir).expect("modality");
        assert_eq!(report.total_modals, 4);
        assert_eq!(report.refused.len(), 1);
        assert_eq!(report.violations.len(), 2);
        let kinds: BTreeSet<&str> = report
            .violations
            .iter()
            .map(|v| v.modality.as_str())
            .collect();
        assert_eq!(kinds, BTreeSet::from(["must", "may"]));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn policy_check_passes_and_falsifies_missing_default_member() {
        let dir = std::env::temp_dir().join(format!("rheo-ops-policy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let policy = dir.join("AGENTS.md");
        fs::write(
            &policy,
            "The root is a virtual workspace; `members = [\"crates/*\"]` covers every crate.\n",
        )
        .unwrap();
        let manifest = dir.join("Cargo.toml");
        fs::write(&manifest, "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();
        let ok = check_policy(&policy, &manifest).expect("ok policy");
        assert!(ok.violations.is_empty());
        assert_eq!(ok.total_members, 1);

        // Falsifier: reintroduce default-members.
        fs::write(
            &manifest,
            "[workspace]\nmembers = [\"crates/*\"]\ndefault-members = [\"crates/a\"]\n",
        )
        .unwrap();
        let bad = check_policy(&policy, &manifest).expect("bad policy");
        assert_eq!(bad.violations.len(), 1);
        assert_eq!(bad.violations[0].member, "default-members");

        // Refusal: policy without obligation.
        fs::write(&policy, "Nothing about manifests here.\n").unwrap();
        assert!(check_policy(&policy, &manifest).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn prose_rename_is_sound_non_vacuous_and_refuses_absent_term() {
        let wordnet_dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
        if !wordnet_dir.is_dir() {
            return;
        }
        let wordnet = WordNet::load_cached(&wordnet_dir, Some(&crate::wordnet::shared_cache_dir()))
            .expect("wordnet");
        let text = "=== page 1 ===\nA declaration is a binding of a name.\nKeywords must not be used as names.\n";
        let report = prose_rename(
            text,
            &[("declaration".to_string(), "statement".to_string())],
            &wordnet,
            None,
        )
        .expect("rename");
        assert!(report.sound, "{report:?}");
        assert!(report.vacuous.is_empty(), "{report:?}");
        assert!(report.claims_before >= 1, "{report:?}");

        // Absent term refuses.
        let err = prose_rename(
            text,
            &[("nonexistent".to_string(), "other".to_string())],
            &wordnet,
            None,
        );
        assert!(err.is_err());
    }

    #[test]
    fn structural_policy_falsifiers() {
        let dir = std::env::temp_dir().join(format!("rheo-structural-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("crates/a")).unwrap();
        fs::create_dir_all(dir.join("crates/b")).unwrap();
        fs::write(
            dir.join("AGENTS.md"),
            "The core is CPU-only: no `wgpu`, no `bevy`, no `rheo-dzog`.\n\
             The root is a virtual workspace; `members = [\"crates/*\"]` covers every crate.\n\
             Every public function must have a test.\n",
        )
        .unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/a\"]\n",
        )
        .unwrap();
        fs::write(
            dir.join("crates/a/Cargo.toml"),
            "[package]\nname = \"a\"\n\n[dependencies]\nbevy = \"0.14\"\n",
        )
        .unwrap();
        fs::write(dir.join("crates/b/Cargo.toml"), "[package]\nname = \"b\"\n").unwrap();

        let policy = dir.join("AGENTS.md");
        let report = check_structural(&policy, &dir, false).expect("structural");
        assert_eq!(report.violations(), 2, "{report:?}");
        assert!(
            report.findings.iter().any(|finding| {
                finding.predicate == "core_cpu_only"
                    && finding.code_file == "crates/a/Cargo.toml"
                    && finding.code_line == Some(5)
            }),
            "{report:?}"
        );
        assert!(
            report.findings.iter().any(|finding| {
                finding.predicate == "workspace_members" && finding.detail.contains("crates/b")
            }),
            "{report:?}"
        );

        // Clean: no forbidden dependency, one glob covers both crates.
        fs::write(dir.join("crates/a/Cargo.toml"), "[package]\nname = \"a\"\n").unwrap();
        fs::write(
            dir.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n",
        )
        .unwrap();
        let clean = check_structural(&policy, &dir, false).expect("clean");
        assert_eq!(clean.violations(), 0, "{clean:?}");
        assert!(clean.refused.is_empty(), "{clean:?}");
        assert_eq!(clean.predicates(), 2);
        assert_eq!(clean.to_json()["predicates"].as_u64(), Some(2));
        assert!(
            clean.format_text().contains("structural policy:"),
            "{}",
            clean.format_text()
        );

        // The reader does not link the LSP scanner; the check is the
        // CLI/host's, and the reader refuses with a concrete next.
        let moved = check_structural(&policy, &dir, true).expect("public");
        assert!(
            moved
                .refused
                .iter()
                .any(|(predicate, detail)| predicate == "public_tested"
                    && detail.contains("rheo report")),
            "{moved:?}"
        );
        assert!(
            moved
                .findings
                .iter()
                .all(|finding| finding.predicate != "public_tested"),
            "{moved:?}"
        );

        // A missing policy sentence refuses rather than guessing.
        fs::write(
            dir.join("AGENTS.md"),
            "Only the default-members sentence: add it.\n",
        )
        .unwrap();
        let refused = check_structural(&policy, &dir, false).expect("refused");
        assert!(
            refused
                .refused
                .iter()
                .any(|(predicate, _)| predicate == "core_cpu_only"),
            "{refused:?}"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn modality_maps_load_from_the_declared_tsv() {
        let map = default_modality_map();
        assert!(map.iter().any(|mapping| mapping.cue == "one sort"));
        let dir = std::env::temp_dir().join(format!("rheo-modality-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("map.tsv");
        fs::write(&path, "cue\ttest\treject\n\n# comment\nother\tother\t\n").unwrap();
        let loaded = load_modality_map(&path).expect("map");
        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].cue, "cue");
        assert_eq!(loaded[0].reject_pattern, "reject");
        assert!(loaded[1].reject_pattern.is_empty());
        assert!(load_modality_map(&dir.join("missing.tsv")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sentence_classes_have_stable_labels() {
        assert_eq!(SentenceClass::Essential.label(), "essential");
        assert_eq!(SentenceClass::Duplicate.label(), "duplicate");
        assert_eq!(SentenceClass::Scaffolding.label(), "scaffolding");
        assert_eq!(SentenceClass::Candidate.label(), "candidate");
        assert_eq!(SentenceClass::Unparsed.label(), "unparsed");
    }

    #[test]
    fn a_numeric_claim_across_a_line_break_is_kept() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        // The LP audit normalizes the line break to a space; the reader keeps
        // it. A raw-string match misses the numeric claim and cuts the
        // sentence as meta-discourse.
        let text = "# Notes\nHowever, as we shall see, for states with high quantum\nnumbers there may be significant differences between the two types of state.\n";
        let report =
            compact_prose(text, &wordnet, None, CompactOptions::default()).expect("compact");
        assert!(
            report.invariance.sound,
            "number_diff: {:?}",
            report.invariance.number_diff
        );
        let compacted = report.compacted_text.expect("a sound compaction renders");
        assert!(compacted.contains("two types of state"), "{compacted}");
    }

    #[test]
    fn a_cached_derived_body_is_used_without_reasoning() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let text = "=== page 1 ===\nThe door is open.\n";
        let cached = DerivedKnowledge {
            entailments: vec![Entailment {
                premise: "cached-premise".to_string(),
                rule_id: "sentence-conclusion".to_string(),
                conclusion: "cached-conclusion".to_string(),
                page: 1,
                interval: "p1".to_string(),
                witness: "cached".to_string(),
            }],
            closure: ClosureReport {
                direct: 7,
                derived: 8,
                covered: 15,
                top: 1,
                pairs: vec!["cached -> pair".to_string()],
                reduction: 7,
                redundant: 0,
                redundant_pairs: Vec::new(),
                properties: Vec::new(),
                property_derived: 0,
                aliases: Vec::new(),
                refused_aliases: Vec::new(),
            },
            weed: vec![WeedFinding {
                kind: "contradiction".to_string(),
                page: Some(1),
                detail: "cached weed".to_string(),
                left: None,
                right: None,
            }],
        };
        let report = compact_prose_with_knowledge(
            text,
            &wordnet,
            None,
            CompactOptions::default(),
            None,
            Some(&cached),
        )
        .expect("cached compact");
        assert_eq!(report.entailments, cached.entailments);
        assert_eq!(report.closure, cached.closure);
        assert_eq!(report.weed_findings, cached.weed);
    }

    #[test]
    fn compact_prose_classifies_every_sentence() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let text = "# Notes\nThe sprint takes 5 weeks.\nThe sprint takes 5 weeks.\n";
        let report =
            compact_prose(text, &wordnet, None, CompactOptions::default()).expect("compact");
        assert!(report.total_sentences >= 1);
        assert_eq!(
            report.total_sentences,
            report.essential_count
                + report.duplicate_count
                + report.entailed_sentence_count
                + report.candidate_count
                + report.scaffolding_count
                + report.unparsed_count
        );
    }
    #[test]
    fn every_coverage_cause_names_a_next_step() {
        for cause in COVERAGE_CAUSES.iter().copied() {
            assert!(!coverage_next(cause).is_empty(), "{cause:?}");
        }
        assert_eq!(
            coverage_next(CoverageCause::Heading),
            "correct structural abstention"
        );
        assert!(coverage_next(CoverageCause::ClaimShapeMiss).contains("candidate"));
    }

    #[test]
    fn other_subcauses_are_surface_shapes() {
        assert_eq!(other_subcause("[a b]."), CoverageCause::OtherBracketed);
        assert_eq!(other_subcause("= A + B."), CoverageCause::OtherSymbolLed);
        assert_eq!(other_subcause("1-1."), CoverageCause::OtherNumeric);
        assert_eq!(
            other_subcause("Computation 291."),
            CoverageCause::OtherShortFragment
        );
        assert_eq!(
            other_subcause("f(x) := {a, b}."),
            CoverageCause::OtherCodeBraces
        );
        assert_eq!(
            other_subcause("The operator was defined in chapter four and studied later."),
            CoverageCause::Other
        );
    }

    #[test]
    fn essence_prefers_definitions_lead_and_normative_sentences() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../training/lexicons/wordnet-3.1/dict");
        if !dir.is_dir() {
            eprintln!("skip: WordNet not found");
            return;
        }
        let wordnet =
            WordNet::load_cached(&dir, Some(&crate::wordnet::shared_cache_dir())).expect("wordnet");
        let text = "# Notes\n\
            The kettle is a vessel for boiling water.\n\
            The kettle whistles when the water boils.\n\
            A user must never pour cold water into a hot kettle.\n\
            The kettle sits on the counter.\n";
        let report =
            compact_prose(text, &wordnet, None, CompactOptions::default()).expect("compact");
        let essence = essence_sentences(&report);
        assert!(!essence.is_empty(), "{report:?}");
        let joined = essence
            .iter()
            .map(|s| s.sentence.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        // The definition leads the essence; the normative rule is kept.
        assert!(joined.starts_with("The kettle is a vessel"), "{joined}");
        assert!(joined.contains("must never"), "{joined}");
        assert!(essence.len() <= 14, "budget: {} sentences", essence.len());
    }
}
