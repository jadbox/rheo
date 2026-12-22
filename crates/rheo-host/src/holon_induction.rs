//! V20.2: Externalized seed-form loader and bounded AST-LGG `code_form`
//! induction (Bohm & Hiley: break the static-table ceiling by discovering new
//! `Latent` structural skeletons directly from paired functions).

use crate::holon_router::{ParamAccess, ReceiverAccess, ReturnEffect, parse_rust_signature};
use crate::privacy::{self, BlindedCandidate, FormActivity, StagingPool, StagingRecord};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const DEFAULT_SEEDS_JSON: &str = include_str!("holon_seeds.json");
pub const MAX_INDUCED_HOLES: usize = 4;
pub const MIN_SHARED_STEPS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeedLaw {
    pub kind: String,
    pub shape: String,
    pub tag: String,
    pub principle: String,
    pub prose_all: Vec<String>,
    pub code_any: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeedCatalog {
    pub semantics: String,
    #[serde(default)]
    pub laws: Vec<SeedLaw>,
}

/// Load seed laws from `models/seed-forms.json` when present, falling back to
/// the embedded `holon_seeds.json` baseline (never requires recompiling).
pub fn load_seed_catalog(model_dir: Option<&Path>) -> Result<SeedCatalog, String> {
    if let Some(dir) = model_dir {
        let override_path = dir.join("seed-forms.json");
        if override_path.is_file() {
            let text = std::fs::read_to_string(&override_path)
                .map_err(|error| format!("{}: {error}", override_path.display()))?;
            let catalog: SeedCatalog =
                serde_json::from_str(&text).map_err(|error| error.to_string())?;
            if catalog.semantics != "rheo-holon-seeds/v1" {
                return Err("seed-forms: unsupported semantics".to_string());
            }
            return Ok(catalog);
        }
    }
    serde_json::from_str(DEFAULT_SEEDS_JSON).map_err(|error| error.to_string())
}

/// Normalized, delexicalized control/effect skeleton for one function body.
/// Contains zero raw identifiers, literals, or file paths.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FunctionSkeleton {
    pub receiver_access: String,
    pub return_effect: String,
    pub param_kinds: Vec<String>,
    pub steps: Vec<String>,
}

fn receiver_label(access: ReceiverAccess) -> &'static str {
    match access {
        ReceiverAccess::None => "free",
        ReceiverAccess::Shared => "shared_recv",
        ReceiverAccess::Exclusive => "exclusive_recv",
    }
}

fn return_effect_label(effect: &ReturnEffect) -> &'static str {
    match effect {
        ReturnEffect::Value => "value",
        ReturnEffect::Optional { .. } => "optional",
        ReturnEffect::Fallible { .. } => "fallible",
    }
}

fn param_label(access: ParamAccess) -> &'static str {
    match access {
        ParamAccess::Immutable => "imm",
        ParamAccess::Mutable => "mut",
    }
}

fn extract_control_steps(body: &str) -> Vec<String> {
    let lines: Vec<&str> = body.lines().collect();
    let mut steps = Vec::new();
    let mut push_unique = |step: &str| {
        if steps.last().map(String::as_str) != Some(step) {
            steps.push(step.to_string());
        }
    };
    for (idx, raw) in lines.iter().enumerate() {
        let t = raw.trim();
        if t.starts_with("//") || t.is_empty() {
            continue;
        }
        let next = lines.get(idx + 1).map(|l| l.trim()).unwrap_or("");
        if t.starts_with("if ")
            && (t.contains("return ")
                || t.contains("continue")
                || next.starts_with("return ")
                || next.starts_with("continue"))
        {
            push_unique("guard_early_exit");
        } else if t.starts_with("if ") || t.starts_with("let Some(") || t.contains("let Some(") {
            push_unique("branch");
        } else if t.starts_with("for ") || t.starts_with("while ") || t.starts_with("loop ") {
            push_unique("loop");
        } else if t.starts_with("match ") {
            push_unique("dispatch");
        } else if t.contains("fs::read") || t.contains("read_to_string") {
            push_unique("read_source");
        } else if t.contains("fs::write") || t.contains("fs::rename") {
            push_unique("write_sink");
        } else if t.contains("from_str") || t.contains(".parse") {
            push_unique("parse");
        } else if t.contains("map_err(") || t.contains("return Err(") || t.contains("Err(") {
            push_unique("error_wrap");
        } else if t.contains(".insert(") || t.contains(".push(") {
            push_unique("accumulate");
        }
    }
    steps
}

fn extract_rust_functions(source: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = source.lines().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < lines.len() {
        let trimmed = lines[i].trim_start();
        if !trimmed.starts_with("//")
            && let Some(pos) = lines[i].find("fn ")
        {
            let after = &lines[i][pos + 3..];
            let name: String = after
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                .collect();
            if !name.is_empty() {
                let mut depth = 0i32;
                let mut started = false;
                let mut buf = Vec::new();
                let mut j = i;
                while j < lines.len() {
                    buf.push(lines[j]);
                    for ch in lines[j].chars() {
                        if ch == '{' {
                            depth += 1;
                            started = true;
                        } else if ch == '}' {
                            depth -= 1;
                        }
                    }
                    j += 1;
                    if started && depth == 0 {
                        break;
                    }
                }
                if started {
                    out.push((name, buf.join("\n")));
                    i = j;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

/// Anti-unify two control-step sequences, keeping identical steps and
/// replacing differing positions with typed `?step_N` holes. Enforces Bohm's
/// *form over magnitude*:
/// - length difference <= 2 (don't pair a tiny helper with a huge orchestrator)
/// - at least `MIN_SHARED_STEPS` shared concrete steps
/// - at least 2 *distinct* concrete step kinds (no `branch -> branch`)
/// - strict majority concrete steps (`shared > holes`)
pub fn lgg_steps(left: &[String], right: &[String]) -> Option<(Vec<String>, usize, usize)> {
    if left.len().abs_diff(right.len()) > 2 {
        return None;
    }
    let len = left.len().min(right.len());
    if len < MIN_SHARED_STEPS {
        return None;
    }
    let mut out = Vec::with_capacity(len);
    let mut shared = 0usize;
    let mut holes = 0usize;
    let mut distinct = BTreeSet::new();
    for idx in 0..len {
        if left[idx] == right[idx] {
            distinct.insert(left[idx].as_str());
            out.push(left[idx].clone());
            shared += 1;
        } else {
            if holes >= MAX_INDUCED_HOLES {
                return None;
            }
            out.push(format!("?step_{holes}"));
            holes += 1;
        }
    }
    if shared < MIN_SHARED_STEPS || distinct.len() < 2 || shared <= holes {
        return None;
    }
    Some((out, shared, holes))
}

/// Discover brand-new, strictly delexicalized `Latent` `induced_code_form`
/// candidates directly from a Rust source file by anti-unifying pairs of
/// functions sharing `(receiver_access, return_effect)` (zero raw names or literals).
pub fn induce_code_forms_from_source(source: &str) -> Vec<BlindedCandidate> {
    let mut by_bucket: BTreeMap<(String, String), Vec<FunctionSkeleton>> = BTreeMap::new();
    for (name, chunk) in extract_rust_functions(source) {
        let Some(sig) = parse_rust_signature("anon.rs", &chunk, &name) else {
            continue;
        };
        let steps = extract_control_steps(&chunk);
        if steps.len() < MIN_SHARED_STEPS {
            continue;
        }
        let skel = FunctionSkeleton {
            receiver_access: receiver_label(sig.receiver_access).to_string(),
            return_effect: return_effect_label(&sig.return_effect).to_string(),
            param_kinds: sig
                .param_access
                .iter()
                .map(|a| param_label(*a).to_string())
                .collect(),
            steps,
        };
        by_bucket
            .entry((skel.receiver_access.clone(), skel.return_effect.clone()))
            .or_default()
            .push(skel);
    }

    let mut seen = BTreeSet::new();
    let mut discovered = Vec::new();
    for ((recv, ret), group) in by_bucket {
        for i in 0..group.len() {
            for j in (i + 1)..group.len() {
                let Some((lgg, shared, holes)) = lgg_steps(&group[i].steps, &group[j].steps) else {
                    continue;
                };
                let shape = format!(
                    "induced_{}",
                    crate::learn::short_digest(&format!("{recv}|{ret}|{}", lgg.join("->")))
                );
                if !seen.insert(shape.clone()) {
                    continue;
                }
                let principle = format!(
                    "induced {recv}/{ret} skeleton ({shared} shared steps, {holes} holes): {}",
                    lgg.join(" -> ")
                );
                discovered.push(BlindedCandidate {
                    kind: "induced_code_form".to_string(),
                    pattern: json!({
                        "shape": shape,
                        "receiver_access": recv,
                        "return_effect": ret,
                        "skeleton": lgg,
                        "principle": principle,
                        "source_kind": "code",
                    }),
                    tags: BTreeSet::from([
                        "induced".to_string(),
                        "code_form".to_string(),
                        ret.clone(),
                        shape,
                    ]),
                });
            }
        }
    }
    discovered
}

/// Enfold newly induced `code_form` candidates into `pool` as `Latent`.
/// Returns the count of newly inserted records.
pub fn enfold_induced_into_pool(
    pool: &mut StagingPool,
    party: &str,
    origin: &str,
    candidates: Vec<BlindedCandidate>,
) -> usize {
    let party_ref = privacy::blind_party(party);
    let safe_origin = privacy::safe_origin_label(origin);
    let mut added = 0usize;
    for candidate in candidates {
        if let Some(existing) = pool
            .records
            .iter_mut()
            .find(|rec| rec.candidate == candidate)
        {
            existing.parties.insert(party_ref.clone());
            existing.source_refs.insert(safe_origin.clone());
            // Recurring hole-free or tight induced skeleton gains internal coherence.
            let is_tight = candidate
                .pattern
                .get("principle")
                .and_then(Value::as_str)
                .is_some_and(|p| p.contains("0 holes") || p.contains("1 holes"));
            if is_tight {
                existing
                    .channels
                    .insert(privacy::CorroborationChannel::InternalCoherence);
            }
            existing.recompute_activity();
            continue;
        }
        let mut record = StagingRecord {
            candidate,
            parties: BTreeSet::from([party_ref.clone()]),
            activity: FormActivity::Latent,
            channels: BTreeSet::new(),
            counterexamples: Vec::new(),
            source_refs: BTreeSet::from([safe_origin.clone()]),
        };
        record.recompute_activity();
        pool.records.push(record);
        added += 1;
    }
    added
}

/// Read-only helper returning human-readable skeletons from induced candidates.
pub fn summarize_induced(candidates: &[BlindedCandidate]) -> Vec<String> {
    candidates
        .iter()
        .filter_map(|c| {
            let steps: Vec<&str> = c
                .pattern
                .get("skeleton")
                .and_then(Value::as_array)?
                .iter()
                .filter_map(Value::as_str)
                .collect();
            Some(steps.join(" -> "))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v20_2_loads_external_seeds_and_induces_novel_code_form_without_leaking_names() {
        let catalog = load_seed_catalog(None).expect("embedded seeds");
        assert_eq!(catalog.semantics, "rheo-holon-seeds/v1");
        assert!(catalog.laws.len() >= 3);

        let src = r#"
pub fn load_alpha_secret(path: &Path) -> Result<String, String> {
    if !path.exists() {
        return Err("missing".to_string());
    }
    let raw = std::fs::read_to_string(path).map_err(|e| format!("{e}"))?;
    let parsed = raw.parse::<String>().map_err(|e| format!("{e}"))?;
    Ok(parsed)
}

pub fn load_beta_private(file: &Path) -> Result<usize, String> {
    if !file.exists() {
        return Err("absent".to_string());
    }
    let bytes = std::fs::read_to_string(file).map_err(|e| format!("{e}"))?;
    let num = bytes.parse::<usize>().map_err(|e| format!("{e}"))?;
    Ok(num)
}
"#;
        let induced = induce_code_forms_from_source(src);
        assert_eq!(induced.len(), 1, "{induced:?}");
        let encoded = serde_json::to_string(&induced[0]).unwrap();
        assert!(!encoded.contains("alpha_secret"), "leaked name: {encoded}");
        assert!(!encoded.contains("beta_private"), "leaked name: {encoded}");
        assert!(encoded.contains("guard_early_exit"), "{encoded}");
        assert!(encoded.contains("read_source"), "{encoded}");
        assert!(encoded.contains("parse"), "{encoded}");

        let mut pool = StagingPool::empty();
        assert_eq!(
            enfold_induced_into_pool(&mut pool, "alice", "src/secret.rs", induced),
            1
        );
        assert_eq!(pool.records[0].activity, FormActivity::Latent);
        assert!(
            pool.records[0]
                .source_refs
                .iter()
                .all(|s| s.starts_with("session:"))
        );

        // Sparse skeleton (more holes than shared steps) must be rejected.
        let a: Vec<String> = ["loop", "branch", "read_source", "parse", "write_sink"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let b: Vec<String> = ["loop", "branch", "dispatch", "error_wrap", "accumulate"]
            .into_iter()
            .map(str::to_string)
            .collect();
        assert!(
            lgg_steps(&a, &b).is_none(),
            "shared=2 <= holes=3 must be rejected"
        );
        // Length mismatch > 2 must be rejected.
        let short: Vec<String> = ["loop", "branch"].into_iter().map(str::to_string).collect();
        assert!(
            lgg_steps(&short, &a).is_none(),
            "len diff > 2 must be rejected"
        );
    }
}
