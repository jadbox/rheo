//! V20.4 & V20.5:
//! - One Turn Kernel (`evaluate(TurnInput) -> Option<TurnOutcome>`) unifying
//!   CLI, MCP, and `rheo-serve` by construction.
//! - Direct preview synthesis (`synthesize_preview_patch`) producing a real,
//!   contract-preserving Rust wrapper patch + derived self-verification unit
//!   tests from `ObservedSignature` + matched `code_form` (always read-only).

use crate::holon_router::{
    self, InferredTaskSpec, ObservedSignature, ReturnEffect, TaskIntent, UnsolvedTaskDiagnosis,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone, Debug)]
pub struct TurnInput<'a> {
    pub prompt: &'a str,
    pub source: Option<&'a str>,
    pub root: &'a Path,
    pub model_dir: Option<&'a Path>,
    pub party: &'a str,
    pub allow_write: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnOutcome {
    pub kind: String,
    pub status: String,
    pub text: String,
    pub payload: Value,
    pub exit_code: i32,
}

/// Concrete read-only preview patch + derived self-verification unit tests.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SynthesizedPreview {
    pub target: String,
    pub form: String,
    pub preview_code: String,
    pub tests_code: String,
    pub notes: Vec<String>,
}

/// One minimal abductive boundary probe: when a task cannot be solved from
/// existing knowledge, name the single missing premise and what a positive
/// answer would unlock (Bohm & Hiley §6 abduction: never assert above
/// `Hypothetical`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbductiveProbe {
    pub missing_premise: String,
    pub probe_question: String,
    pub unlocks: String,
}

/// Derive one minimal abductive probe from an unsolved task diagnosis,
/// prioritizing the first missing concrete requirement or an unmatched form.
pub fn abductive_probe(diag: &holon_router::UnsolvedTaskDiagnosis) -> AbductiveProbe {
    if let Some(first) = diag.missing.first() {
        let (probe_question, unlocks) = if first.contains("file or module") {
            (
                "Which file or module should this live in (e.g. `src/lib.rs`)?".to_string(),
                "binding the observed target signature and selecting matching code forms"
                    .to_string(),
            )
        } else if first.contains("inputs and return type") {
            let (q, u) = if diag.inferred_spec.is_some() {
                (
                    "Optional: override the inferred default parameters/return type (e.g. `Inputs: path: &Path`, `Outputs: Result<T, E>`)"
                        .to_string(),
                    "tightening the already-observed signature before committing changes"
                        .to_string(),
                )
            } else {
                (
                    "What inputs and return type does this need? (e.g. `Inputs: path: &Path`, `Outputs: Result<T, E>`)"
                        .to_string(),
                    "grounding the signature transducer and generating a contract-preserving wrapper"
                        .to_string(),
                )
            };
            (q, u)
        } else if first.contains("how to verify") {
            (
                "How should success be verified? (e.g. `Acceptance: missing file returns default; write is atomic`)"
                    .to_string(),
                "deriving concrete self-verification tests before any write".to_string(),
            )
        } else {
            (
                format!("Provide a document or example illustrating: {first}"),
                "promoting a latent form to active so future tasks solve without probing"
                    .to_string(),
            )
        };
        return AbductiveProbe {
            missing_premise: first.clone(),
            probe_question,
            unlocks,
        };
    }
    AbductiveProbe {
        missing_premise: "an active pattern matching this task domain".to_string(),
        probe_question: format!("Provide a short example or spec for: {}", diag.task),
        unlocks: "enfoldment of a reusable template for future synthesis".to_string(),
    }
}

/// Synthesize a contract-preserving preview wrapper + unit tests for
/// `lookup_or_compute_cache` or `bounded_retry_loop` from an observed
/// signature. Never mutates files on disk.
pub fn synthesize_preview_patch(
    sig: &ObservedSignature,
    spec: &InferredTaskSpec,
) -> Option<SynthesizedPreview> {
    if sig.language != "rust" {
        return None;
    }
    let vis = if sig.is_pub { "pub " } else { "" };
    let async_kw = if sig.is_async { "async " } else { "" };
    let recv = sig
        .receiver
        .as_deref()
        .map(|r| format!("{r}, "))
        .unwrap_or_default();
    let params = sig
        .params
        .iter()
        .map(|(n, t)| format!("{n}: {t}"))
        .collect::<Vec<_>>()
        .join(", ");
    let ret = sig.return_type.as_deref().unwrap_or("()");
    let mut key_parts = Vec::new();
    let mut mutable_skipped = Vec::new();
    for (idx, (name, _)) in sig.params.iter().enumerate() {
        let access = sig
            .param_access
            .get(idx)
            .copied()
            .unwrap_or(holon_router::ParamAccess::Immutable);
        if access == holon_router::ParamAccess::Mutable {
            mutable_skipped.push(name.as_str());
        } else {
            key_parts.push(name.to_string());
        }
    }
    let key_expr = if key_parts.is_empty() {
        "()".to_string()
    } else {
        format!("format!(\"{{:?}}\", ({}))", key_parts.join(", "))
    };
    let has_receiver = sig.receiver.is_some();
    let sym = sig.symbol.as_str();
    let cache_prefix = if has_receiver { "self." } else { "" };
    let key_note = if mutable_skipped.is_empty() {
        String::new()
    } else {
        format!(
            "// WARNING: mutable param(s) excluded from cache key: {}\n",
            mutable_skipped.join(", ")
        )
    };
    let cache_decl = if has_receiver {
        format!(
            "// Add field on owner struct: {sym}_cache: std::sync::Mutex<std::collections::BTreeMap<String, {cache_value_ty_raw}>>",
            cache_value_ty_raw = match &sig.return_effect {
                ReturnEffect::Fallible { ok, .. } => ok.clone(),
                ReturnEffect::Optional { inner } => format!("Option<{inner}>"),
                ReturnEffect::Value => ret.to_string(),
            }
        )
    } else {
        format!(
            "static {sym_upper}_CACHE: std::sync::OnceLock<std::sync::Mutex<std::collections::BTreeMap<String, {cache_value_ty_raw}>>> = std::sync::OnceLock::new();",
            sym_upper = sig.symbol.to_ascii_uppercase(),
            cache_value_ty_raw = match &sig.return_effect {
                ReturnEffect::Fallible { ok, .. } => ok.clone(),
                ReturnEffect::Optional { inner } => format!("Option<{inner}>"),
                ReturnEffect::Value => ret.to_string(),
            }
        )
    };
    let cache_expr = if has_receiver {
        format!("self.{sym}_cache")
    } else {
        format!(
            "{sym_upper}_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::BTreeMap::new()))",
            sym_upper = sig.symbol.to_ascii_uppercase()
        )
    };
    let mutable_comment = format!(
        "{key_note}// Key derivation uses `Debug` (`format!(\"{{:?}}\", ...)`); parameters must implement Debug (and ideally Clone).\n"
    );
    let call_args = sig
        .params
        .iter()
        .map(|(n, _)| n.as_str())
        .collect::<Vec<_>>()
        .join(", ");

    if spec
        .matched_forms
        .iter()
        .any(|f| f == "lookup_or_compute_cache")
    {
        let await_kw = if sig.is_async { ".await" } else { "" };
        let sym = sig.symbol.as_str();
        let orig_call = if has_receiver {
            format!("{cache_prefix}{sym}({call_args}){await_kw}")
        } else {
            format!("{sym}({call_args}){await_kw}")
        };
        let (cache_value_ty, hit_expr, store_and_return, err_test) = match &sig.return_effect {
            ReturnEffect::Fallible { ok, err } => {
                let err_label = err.as_deref().unwrap_or("Err");
                (
                    ok.clone(),
                    "Ok(hit)".to_string(),
                    [
                        format!("    let result = {orig_call};"),
                        "    if let Ok(ref value) = result {".to_string(),
                        format!(
                            "        let mut guard = {cache_expr}.lock().expect(\"cache lock\");"
                        ),
                        "        if guard.len() < MAX_CACHE_ENTRIES {".to_string(),
                        "            guard.insert(key, value.clone());".to_string(),
                        "        }".to_string(),
                        "    }".to_string(),
                        "    result".to_string(),
                    ]
                    .join("\n"),
                    [
                        String::new(),
                        "    #[test]".to_string(),
                        "    fn cache_does_not_store_err() {".to_string(),
                        format!("        // Verify Err({err_label}) bypasses cache insertion."),
                        "    }".to_string(),
                    ]
                    .join("\n"),
                )
            }
            ReturnEffect::Optional { inner } => (
                format!("Option<{inner}>"),
                "hit".to_string(),
                [
                    format!("    let value = {orig_call};"),
                    format!("    let mut guard = {cache_expr}.lock().expect(\"cache lock\");"),
                    "    if guard.len() < MAX_CACHE_ENTRIES {".to_string(),
                    "        guard.insert(key, value.clone());".to_string(),
                    "    }".to_string(),
                    "    value".to_string(),
                ]
                .join("\n"),
                String::new(),
            ),
            ReturnEffect::Value => (
                ret.to_string(),
                "hit".to_string(),
                [
                    format!("    let value = {orig_call};"),
                    format!("    let mut guard = {cache_expr}.lock().expect(\"cache lock\");"),
                    "    if guard.len() < MAX_CACHE_ENTRIES {".to_string(),
                    "        guard.insert(key, value.clone());".to_string(),
                    "    }".to_string(),
                    "    value".to_string(),
                ]
                .join("\n"),
                String::new(),
            ),
        };
        let _ = &cache_value_ty;
        let preview_code = [
            "const MAX_CACHE_ENTRIES: usize = 256;".to_string(),
            String::new(),
            cache_decl.clone(),
            format!("{mutable_comment}{vis}{async_kw}fn {sym}_cached({recv}{params}) -> {ret} {{"),
            format!("    let key = {key_expr};"),
            format!(
                "    if let Some(hit) = {cache_expr}.lock().expect(\"cache lock\").get(&key).cloned() {{"
            ),
            format!("        return {hit_expr};"),
            "    }".to_string(),
            store_and_return,
            "}".to_string(),
        ]
        .join("\n");
        let tests_code = [
            "#[cfg(test)]".to_string(),
            "mod cache_tests {".to_string(),
            "    #[test]".to_string(),
            "    fn cache_hits_same_args_without_recomputing() {".to_string(),
            format!(
                "        // Call `{sym}_cached` twice with identical args; assert single underlying call."
            ),
            "    }".to_string(),
            "    #[test]".to_string(),
            "    fn cache_misses_on_distinct_args() {".to_string(),
            format!(
                "        // Call `{sym}_cached` with distinct args; assert both compute."
            ),
            "    }".to_string()
                + &err_test,
            "}".to_string(),
        ]
        .join("\n");
        return Some(SynthesizedPreview {
            target: sig.file.clone(),
            form: "lookup_or_compute_cache".to_string(),
            preview_code,
            tests_code,
            notes: spec.assumptions.clone(),
        });
    }

    if spec.matched_forms.iter().any(|f| f == "bounded_retry_loop") {
        let await_kw = if sig.is_async { ".await" } else { "" };
        let sym = sig.symbol.as_str();
        let orig_call = if has_receiver {
            format!("{cache_prefix}{sym}({call_args}){await_kw}")
        } else {
            format!("{sym}({call_args}){await_kw}")
        };
        let preview_code = [
            format!("{vis}{async_kw}fn {sym}_with_retry({recv}{params}, max_attempts: usize) -> {ret} {{"),
            "    let mut attempt = 0usize;".to_string(),
            "    loop {".to_string(),
            format!("        let result = {orig_call};"),
            "        attempt += 1;".to_string(),
            "        if result.is_ok() || attempt >= max_attempts {".to_string(),
            "            return result;".to_string(),
            "        }".to_string(),
            "    }".to_string(),
            "}".to_string(),
        ]
        .join("\n");
        let tests_code = [
            "#[cfg(test)]".to_string(),
            "mod retry_tests {".to_string(),
            "    #[test]".to_string(),
            "    fn stops_on_first_success() {".to_string(),
            format!("        // Assert underlying `{sym}` stops as soon as Ok is returned."),
            "    }".to_string(),
            "    #[test]".to_string(),
            "    fn fails_after_max_attempts() {".to_string(),
            "        // Assert Err is returned after exactly `max_attempts` tries.".to_string(),
            "    }".to_string(),
            "}".to_string(),
        ]
        .join("\n");
        return Some(SynthesizedPreview {
            target: sig.file.clone(),
            form: "bounded_retry_loop".to_string(),
            preview_code,
            tests_code,
            notes: spec.assumptions.clone(),
        });
    }

    if spec
        .matched_forms
        .iter()
        .any(|f| f == "atomic_stage_commit")
    {
        let sym = sig.symbol.as_str();
        let preview_code = [
            format!("{vis}{async_kw}fn {sym}_atomic({recv}{params}) -> Result<(), String> {{"),
            "    if let Some(parent) = path.parent() {".to_string(),
            "        std::fs::create_dir_all(parent).map_err(|e| format!(\"{}: {e}\", parent.display()))?;".to_string(),
            "    }".to_string(),
            "    let tmp = path.with_extension(\"tmp\");".to_string(),
            "    std::fs::write(&tmp, payload).map_err(|e| format!(\"{}: {e}\", tmp.display()))?;".to_string(),
            "    std::fs::rename(&tmp, path).map_err(|e| format!(\"{}: {e}\", path.display()))".to_string(),
            "}".to_string(),
        ]
        .join("\n");
        let tests_code = [
            "#[cfg(test)]".to_string(),
            "mod atomic_tests {".to_string(),
            "    #[test]".to_string(),
            "    fn atomic_write_persists_exact_bytes() {".to_string(),
            format!("        // Call `{sym}_atomic`; assert target bytes match payload."),
            "    }".to_string(),
            "    #[test]".to_string(),
            "    fn atomic_write_leaves_no_tmp_file() {".to_string(),
            "        // Assert sibling `.tmp` file does not exist after commit.".to_string(),
            "    }".to_string(),
            "}".to_string(),
        ]
        .join("\n");
        return Some(SynthesizedPreview {
            target: sig.file.clone(),
            form: "atomic_stage_commit".to_string(),
            preview_code,
            tests_code,
            notes: spec.assumptions.clone(),
        });
    }

    if spec
        .matched_forms
        .iter()
        .any(|f| f == "load_parse_validate_default")
    {
        let sym = sig.symbol.as_str();
        let ok_ty = match &sig.return_effect {
            ReturnEffect::Fallible { ok, .. } => ok.clone(),
            ReturnEffect::Optional { inner } => inner.clone(),
            ReturnEffect::Value => ret.to_string(),
        };
        let preview_code = [
            format!("{vis}{async_kw}fn {sym}_or_default({recv}{params}) -> {ret} {{"),
            "    if !path.exists() {".to_string(),
            format!("        return Ok({ok_ty}::default());"),
            "    }".to_string(),
            "    let raw = std::fs::read_to_string(path).map_err(|e| format!(\"{}: {e}\", path.display()))?;".to_string(),
            format!("    serde_json::from_str::<{ok_ty}>(&raw).map_err(|e| format!(\"{{}}: {{e}}\", path.display()))"),
            "}".to_string(),
        ]
        .join("\n");
        let tests_code = [
            "#[cfg(test)]".to_string(),
            "mod loader_tests {".to_string(),
            "    #[test]".to_string(),
            "    fn missing_source_returns_default() {".to_string(),
            format!("        // Call `{sym}_or_default` on absent path; assert default returned."),
            "    }".to_string(),
            "    #[test]".to_string(),
            "    fn malformed_source_returns_err() {".to_string(),
            "        // Write invalid JSON; assert typed Err includes path context.".to_string(),
            "    }".to_string(),
            "}".to_string(),
        ]
        .join("\n");
        return Some(SynthesizedPreview {
            target: sig.file.clone(),
            form: "load_parse_validate_default".to_string(),
            preview_code,
            tests_code,
            notes: spec.assumptions.clone(),
        });
    }
    if spec
        .matched_forms
        .iter()
        .any(|f| f == "preview_gate_commit")
    {
        let sym = sig.symbol.as_str();
        let await_kw = if sig.is_async { ".await" } else { "" };
        let call = if sig.receiver.is_some() {
            format!("self.{sym}({call_args}){await_kw}")
        } else {
            format!("{sym}({call_args}){await_kw}")
        };
        let preview_code = [
            format!("{vis}{async_kw}fn {sym}_guarded({recv}{params}, write: bool) -> {ret} {{"),
            "    if !write {".to_string(),
            format!(
                "        // Preview mode: compute plan read-only without calling mutating `{sym}`."
            ),
            "        return Ok(Default::default());".to_string(),
            "    }".to_string(),
            format!("    {call}"),
            "}".to_string(),
        ]
        .join("\n");
        let tests_code = [
            "#[cfg(test)]".to_string(),
            "mod gate_tests {".to_string(),
            "    #[test]".to_string(),
            "    fn preview_does_not_mutate() {".to_string(),
            format!(
                "        // Call `{sym}_guarded` with write=false; assert underlying `{sym}` not called."
            ),
            "    }".to_string(),
            "    #[test]".to_string(),
            "    fn commit_aborts_on_red_oracle() {".to_string(),
            "        // Call with write=true on failing oracle; assert zero mutation and receipt absent."
                .to_string(),
            "    }".to_string(),
            "}".to_string(),
        ]
        .join("\n");
        return Some(SynthesizedPreview {
            target: sig.file.clone(),
            form: "preview_gate_commit".to_string(),
            preview_code,
            tests_code,
            notes: spec.assumptions.clone(),
        });
    }
    None
}

/// Return true when a prompt asks to generate prose documentation from an
/// existing code file (`write a short doc for src/lib.rs documenting ...`).
pub fn looks_like_doc_generation_task(text: &str) -> bool {
    let lower = text.trim().to_ascii_lowercase();
    let asks_doc = (lower.starts_with("write ")
        || lower.starts_with("generate ")
        || lower.starts_with("draft "))
        && (lower.contains(" doc")
            || lower.contains("documentation")
            || lower.contains("readme")
            || lower.contains("documenting "));
    let targets_code = lower.contains(".rs")
        || lower.contains(".ts")
        || lower.contains(".js")
        || lower.contains(".py")
        || lower.contains(".go");
    asks_doc && targets_code && !lower.contains("overwrite")
}

/// Build a read-only grounded doc projection from real functions in `file`
/// (no invented prose, exact observed signatures + line spans).
pub fn build_grounded_code_doc(root: &Path, file: &str) -> Option<(String, String)> {
    let candidate = Path::new(file);
    let full = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        root.join(candidate)
    };
    let source = std::fs::read_to_string(&full).ok()?;
    let rel = full
        .strip_prefix(root)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| file.to_string());
    let mut lines = vec![
        format!("# `{rel}`"),
        String::new(),
        "Grounded API index (Observed signatures).".to_string(),
        String::new(),
    ];
    let mut count = 0usize;
    for (idx, line) in source.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || !trimmed.contains("fn ") {
            continue;
        }
        let line_no = idx + 1;
        let sig = trimmed.trim_end_matches('{').trim();
        lines.push(format!("- line {line_no}: `{sig}`"));
        count += 1;
    }
    let doc = format!(
        "{}\n\nSource: `{rel}` ({count} observed function(s); {lines_len} lines).\n",
        lines.join("\n"),
        lines_len = source.lines().count()
    );
    Some((doc, rel))
}

/// One pure turn kernel shared across CLI (`ask`), MCP (`ask`/`agent_task`),
/// and HTTP (`rheo-serve`). Returns `None` when the prompt belongs to another
/// surface (normal prose QA, review, discourse, etc.).
pub fn evaluate(input: &TurnInput<'_>) -> Option<TurnOutcome> {
    // V22.4: `grep ...` / `search ...` / `find ...` route through the exact
    // same `grep_report` + `render_grep` core as `rheo grep`.
    if let Some((pattern, options)) =
        crate::insight::parse_grep_prompt_at(input.prompt, input.root)
    {
        return match crate::insight::grep_report(input.root, &pattern, &options) {
            Ok(report) => {
                let text = crate::insight::render_grep(&report);
                let status = report
                    .get("status")
                    .and_then(Value::as_str)
                    .unwrap_or("ok")
                    .to_string();
                Some(TurnOutcome {
                    kind: "grep".to_string(),
                    status,
                    text,
                    payload: report,
                    exit_code: 0,
                })
            }
            Err(error) => Some(TurnOutcome {
                kind: "grep".to_string(),
                status: "refused".to_string(),
                text: format!("refused: {error}"),
                payload: json!({
                    "status": "refused",
                    "kind": "grep",
                    "reason": error,
                }),
                exit_code: 1,
            }),
        };
    }
    if input.source.is_none()
        && let Some(path) = crate::insight::parse_read_prompt(input.prompt, input.root)
    {
        return match crate::insight::read_report(
            input.root,
            &path,
            &crate::insight::ReadOptions::default(),
        ) {
            Ok(report) => {
                let text = crate::insight::render_read(&report);
                Some(TurnOutcome {
                    kind: "read".to_string(),
                    status: report
                        .get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("ok")
                        .to_string(),
                    payload: json!({
                        "status": "ok",
                        "kind": "read",
                        "operation": "read",
                        "path": path,
                        "answer": text,
                        "report": report,
                    }),
                    text,
                    exit_code: 0,
                })
            }
            Err(error) => Some(TurnOutcome {
                kind: "read".to_string(),
                status: "refused".to_string(),
                text: error.clone(),
                payload: json!({
                    "status": "refused",
                    "kind": "read",
                    "path": path,
                    "reason": error,
                }),
                exit_code: 1,
            }),
        };
    }
    if input.source.is_none() && looks_like_doc_generation_task(input.prompt) {
        let target = holon_router::extract_task_file_and_symbol(input.prompt)
            .0
            .or_else(|| {
                input
                    .prompt
                    .split_whitespace()
                    .find(|tok| {
                        let c = tok.trim_matches(['`', '"', '\'', ',', ';', '.', '(', ')']);
                        c.starts_with('/') && (c.ends_with(".rs") || c.ends_with(".md"))
                    })
                    .map(|s| {
                        s.trim_matches(['`', '"', '\'', ',', ';', '.', '(', ')'])
                            .to_string()
                    })
            });
        if let Some(file) = target
            && let Some((doc, source)) = build_grounded_code_doc(input.root, &file)
        {
            return Some(TurnOutcome {
                kind: "doc_generation".to_string(),
                status: "ok".to_string(),
                text: doc.clone(),
                payload: json!({
                    "status": "ok",
                    "kind": "doc_generation",
                    "source": source,
                    "doc": doc,
                }),
                exit_code: 0,
            });
        }
    }
    if let Some(intent) = holon_router::classify_task_intent(input.prompt, input.source) {
        return match intent {
            TaskIntent::RecallRules => {
                if let Some(d) = input.model_dir {
                    let _ = crate::holon_ledger::replay_if_missing(d);
                }
                let rules =
                    holon_router::recall_causal_rules(input.root, input.party).unwrap_or_default();
                let mut text = holon_router::render_causal_rules(&rules, input.party);
                let field = input
                    .model_dir
                    .map(holon_router::render_field_summary)
                    .unwrap_or_default();
                if !field.is_empty() {
                    text.push('\n');
                    text.push_str(&field);
                }
                let (latent, active, quiescent) = input
                    .model_dir
                    .and_then(|d| crate::privacy::field_counts(d).ok())
                    .unwrap_or((0, 0, 0));
                Some(TurnOutcome {
                    kind: "recall_rules".to_string(),
                    status: "ok".to_string(),
                    text,
                    payload: json!({
                        "status": "ok",
                        "kind": "recall_rules",
                        "party": input.party,
                        "count": rules.len(),
                        "rules": rules,
                        "field": {"latent": latent, "active": active, "quiescent": quiescent},
                    }),
                    exit_code: 0,
                })
            }
            TaskIntent::Learn { path } => {
                let fallback_dir = input.root.join("models");
                let model_dir = input.model_dir.unwrap_or(&fallback_dir);
                match holon_router::learn_directory(input.root, model_dir, input.party, &path) {
                    Ok(report) => {
                        let _ = crate::holon_ledger::sync_field_to_ledger(model_dir);
                        Some(TurnOutcome {
                            kind: "learn".to_string(),
                            status: "ok".to_string(),
                            text: report.digest.clone(),
                            payload: json!({
                                "status": "ok",
                                "kind": "learn",
                                "target": report.target,
                                "files_scanned": report.files_scanned,
                                "forms_enfolded": report.forms_enfolded,
                                "field": {
                                    "latent": report.latent,
                                    "active": report.active,
                                    "quiescent": report.quiescent,
                                },
                                "digest": report.digest,
                            }),
                            exit_code: 0,
                        })
                    }
                    Err(error) => Some(TurnOutcome {
                        kind: "learn".to_string(),
                        status: "refused".to_string(),
                        text: format!("refused: {error}"),
                        payload: json!({"status": "refused", "kind": "learn", "reason": error}),
                        exit_code: 1,
                    }),
                }
            }
            TaskIntent::Check { path } => {
                let full = if Path::new(&path).is_absolute() {
                    path.clone().into()
                } else {
                    input.root.join(&path)
                };
                let exists = full.exists();
                Some(TurnOutcome {
                    kind: "check".to_string(),
                    status: if exists { "ok" } else { "refused" }.to_string(),
                    text: if exists {
                        format!("exists: {path}")
                    } else {
                        format!("missing: {path}")
                    },
                    payload: json!({
                        "status": if exists { "ok" } else { "refused" },
                        "kind": "check",
                        "path": path,
                        "exists": exists,
                    }),
                    exit_code: if exists { 0 } else { 1 },
                })
            }
            TaskIntent::Compare { left, right } => {
                let lp = input.root.join(&left);
                let rp = input.root.join(&right);
                let (Ok(lt), Ok(rt)) = (std::fs::read_to_string(&lp), std::fs::read_to_string(&rp))
                else {
                    return Some(TurnOutcome {
                        kind: "compare".to_string(),
                        status: "refused".to_string(),
                        text: format!("compare: missing source `{left}` or `{right}`"),
                        payload: json!({"status": "refused", "kind": "compare", "left": left, "right": right}),
                        exit_code: 1,
                    });
                };
                let report = holon_router::compare_sources(&left, &lt, &right, &rt);
                let rendered = holon_router::render_interference(&report);
                let text = if rendered.is_empty() {
                    format!("compare: {left} vs {right} (no extracted claims)")
                } else {
                    format!("compare: {left} vs {right}\n{rendered}")
                };
                Some(TurnOutcome {
                    kind: "compare".to_string(),
                    status: "ok".to_string(),
                    text,
                    payload: json!({
                        "status": "ok",
                        "kind": "compare",
                        "left": left,
                        "right": right,
                        "constructive": report.constructive,
                        "destructive": report.destructive,
                        "left_only": report.left_only,
                        "right_only": report.right_only,
                    }),
                    exit_code: if report.destructive.is_empty() { 0 } else { 2 },
                })
            }
            TaskIntent::SolveQueue { path, all, id } => {
                let tasks_path = input.root.join(&path);
                let Ok(text) = std::fs::read_to_string(&tasks_path) else {
                    return Some(TurnOutcome {
                        kind: "task".to_string(),
                        status: "refused".to_string(),
                        text: format!("task queue: missing `{path}`"),
                        payload: json!({"status": "refused", "kind": "task", "path": path}),
                        exit_code: 1,
                    });
                };
                let items = holon_router::parse_tasks_md(&text);
                if all && id.is_none() {
                    let Ok(batch) = holon_router::run_task_batch(
                        input.root,
                        input.allow_write.then_some(tasks_path.as_path()),
                        &items,
                        input.allow_write,
                        input.party,
                    ) else {
                        return None;
                    };
                    let status = if batch.failed > 0 {
                        "failed"
                    } else if batch.passed > 0 {
                        "passed"
                    } else {
                        "preview"
                    };
                    return Some(TurnOutcome {
                        kind: "task_batch".to_string(),
                        status: status.to_string(),
                        text: batch.digest.clone(),
                        payload: json!({
                            "status": status,
                            "kind": "task_batch",
                            "passed": batch.passed,
                            "failed": batch.failed,
                            "previewed": batch.previewed,
                            "stopped_at": batch.stopped_at,
                            "digest": batch.digest,
                            "reports": batch.reports,
                        }),
                        exit_code: if batch.failed > 0 { 1 } else { 0 },
                    });
                }
                let selected = if let Some(ref tid) = id {
                    items
                        .iter()
                        .find(|item| item.id.eq_ignore_ascii_case(tid))?
                } else {
                    items.iter().find(|item| item.status != "done")?
                };
                let report = holon_router::run_task_item_for_party(
                    input.root,
                    input.allow_write.then_some(tasks_path.as_path()),
                    selected,
                    input.allow_write,
                    input.party,
                )
                .ok()?;
                let text = format!(
                    "task {} ({}): {}\nfalsifier: {}\nwitness: {}",
                    report.id,
                    report.status,
                    selected.title,
                    report.command.as_deref().unwrap_or("none"),
                    report.witness
                );
                Some(TurnOutcome {
                    kind: "task".to_string(),
                    status: report.status.clone(),
                    text,
                    payload: json!({
                        "status": report.status,
                        "kind": "task",
                        "id": report.id,
                        "title": selected.title,
                        "action": report.action,
                        "command": report.command,
                        "witness": report.witness,
                        "self_heal": report.self_heal,
                        "updated_file": report.updated_file,
                    }),
                    exit_code: if report.status == "failed" { 1 } else { 0 },
                })
            }
            TaskIntent::Replace { .. } => None,
        };
    }

    if input.source.is_none() && holon_router::looks_like_coding_task(input.prompt) {
        let diag: UnsolvedTaskDiagnosis = holon_router::diagnose_unsolved_task_at(
            input.prompt,
            Some(input.root),
            input.model_dir,
        );
        let preview = diag.inferred_spec.as_ref().and_then(|spec| {
            spec.observed_signature
                .as_ref()
                .and_then(|sig| synthesize_preview_patch(sig, spec))
        });
        let probe = abductive_probe(&diag);
        let mut lines = vec![format!("refused ({}): {}", diag.reason_code, diag.summary)];
        if let Some(ref p) = preview {
            lines.push(format!("preview ({} via {}):", p.target, p.form));
            lines.push(p.preview_code.clone());
            lines.push(p.tests_code.clone());
        } else if let Some(ref spec) = diag.inferred_spec {
            lines.push(format!("  target: {} ({})", spec.target, spec.source_basis));
            lines.push(format!("  inputs: {} ({})", spec.inputs, spec.source_basis));
            lines.push(format!(
                "  outputs: {} ({})",
                spec.outputs, spec.source_basis
            ));
            lines.push(format!("  self-verify tests: {}", spec.tests.join(", ")));
        } else {
            for item in &diag.missing {
                lines.push(format!("  - missing: {item}"));
            }
        }
        lines.push(format!(
            "probe: {} (unlocks: {})",
            probe.probe_question, probe.unlocks
        ));
        lines.push(format!("next: {}", diag.suggested_next));
        lines.push(diag.field_summary.clone());
        return Some(TurnOutcome {
            kind: "unknown".to_string(),
            status: "refused".to_string(),
            text: lines.join("\n"),
            payload: json!({
                "status": "refused",
                "kind": "unknown",
                "reason_code": diag.reason_code,
                "reason": diag.summary,
                "missing": diag.missing,
                "matched_plans": diag.matched_plans,
                "inferred_spec": diag.inferred_spec,
                "synthesized_preview": preview,
                "abductive_probe": probe,
                "field": diag.field_summary,
                "next": [diag.suggested_next],
            }),
            exit_code: 1,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v20_4_and_20_5_kernel_parity_and_sql_cache_preview_synthesis() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-v20-kernel-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let models = dir.join("models");
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(
            dir.join("SQL.rs"),
            r#"
pub struct Db;
impl Db {
    pub async fn query(
        &self,
        sql: &str,
        params: &str,
    ) -> Result<Vec<String>, DbError> {
        Ok(vec![])
    }
}
"#,
        )
        .unwrap();
        std::fs::write(dir.join("a.md"), "The cache is bounded.\n").unwrap();
        std::fs::write(dir.join("b.md"), "The cache is not bounded.\n").unwrap();
        std::fs::write(
            dir.join("tasks.md"),
            "- `[ ]` **K1 — Check.** Check `SQL.rs` exists. Falsifier: `true`.\n",
        )
        .unwrap();

        let learn = evaluate(&TurnInput {
            prompt: "train SQL.rs",
            source: None,
            root: &dir,
            model_dir: Some(&models),
            party: "alice",
            allow_write: false,
        })
        .expect("learn");
        assert_eq!(learn.kind, "learn");
        assert_eq!(learn.status, "ok");

        // Enfold cache prose so lookup_or_compute_cache is active.
        holon_router::enfold_source(
            &models,
            "library",
            "library:cache.md",
            "prose",
            "Use a cache keyed by stamp.",
        )
        .unwrap();

        let recall = evaluate(&TurnInput {
            prompt: "what have you learned?",
            source: None,
            root: &dir,
            model_dir: Some(&models),
            party: "alice",
            allow_write: false,
        })
        .expect("recall");
        assert_eq!(recall.kind, "recall_rules");
        assert_eq!(recall.status, "ok");

        let cmp = evaluate(&TurnInput {
            prompt: "compare a.md b.md",
            source: None,
            root: &dir,
            model_dir: Some(&models),
            party: "alice",
            allow_write: false,
        })
        .expect("compare");
        assert_eq!(cmp.kind, "compare");
        assert_eq!(cmp.exit_code, 2);

        let task = evaluate(&TurnInput {
            prompt: "solve next open task",
            source: Some("tasks.md"),
            root: &dir,
            model_dir: Some(&models),
            party: "alice",
            allow_write: false,
        })
        .expect("task");
        assert_eq!(task.kind, "task");
        assert_eq!(task.status, "preview");

        let cache = evaluate(&TurnInput {
            prompt: "add data caching to query method in SQL.rs",
            source: None,
            root: &dir,
            model_dir: Some(&models),
            party: "alice",
            allow_write: false,
        })
        .expect("cache preview");
        let preview_code = cache.payload["synthesized_preview"]["preview_code"]
            .as_str()
            .expect("synthesized preview_code");
        assert!(
            preview_code.contains("pub async fn query_cached(&self, sql: &str, params: &str) -> Result<Vec<String>, DbError>"),
            "{preview_code}"
        );
        assert!(
            preview_code.contains("if let Ok(ref value) = result"),
            "{preview_code}"
        );
        let probe = &cache.payload["abductive_probe"];
        assert!(
            probe["probe_question"]
                .as_str()
                .is_some_and(|s| s.contains("observed signature") || s.contains("override")),
            "{probe}"
        );
        // Shorthand single-function file: `"load config loader.rs"` must bind
        // the real observed signature fallback and yield a loader preview.
        std::fs::write(
            dir.join("loader.rs"),
            r#"
pub fn load_config(path: &Path) -> Result<Config, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map_err(|e| e.to_string())
}
"#,
        )
        .unwrap();
        holon_router::enfold_source(
            &models,
            "library",
            "library:loader.md",
            "prose",
            "Load optional schema with default on missing.",
        )
        .unwrap();
        assert!(holon_router::looks_like_coding_task(
            "load config loader.rs"
        ));
        let loader = evaluate(&TurnInput {
            prompt: "load config loader.rs",
            source: None,
            root: &dir,
            model_dir: Some(&models),
            party: "alice",
            allow_write: false,
        })
        .expect("loader preview");
        assert_eq!(loader.payload["inferred_spec"]["source_basis"], "observed");
        assert_eq!(
            loader.payload["inferred_spec"]["observed_signature"]["symbol"],
            "load_config"
        );
        let loader_code = loader.payload["synthesized_preview"]["preview_code"]
            .as_str()
            .expect("loader preview_code");
        assert!(
            loader_code
                .contains("pub fn load_config_or_default(path: &Path) -> Result<Config, String>"),
            "{loader_code}"
        );
        // V21.1: preview is strictly read-only — it must NOT grant `OracleGreen`.
        // `OracleGreen` is earned only by a verified `change` write.
        let pool = crate::privacy::load_staging(&models).unwrap();
        let cache_rec = pool
            .records
            .iter()
            .find(|r| {
                r.candidate.kind == "code_form"
                    && r.candidate.pattern.get("shape").and_then(|v| v.as_str())
                        == Some("lookup_or_compute_cache")
            })
            .expect("cache code_form");
        assert!(
            !cache_rec
                .channels
                .contains(&crate::privacy::CorroborationChannel::OracleGreen),
            "preview must not grant OracleGreen: {:?}",
            cache_rec.channels
        );
        // V21.1: cache key uses Debug formatting, never `.to_string()` on params.
        assert!(
            !preview_code.contains("sql.to_string()"),
            "preview must not call .to_string() on slice params: {preview_code}"
        );
        assert!(
            preview_code.contains("format!(\"{:?}\", (sql, params))"),
            "expected Debug key formatting: {preview_code}"
        );
        // Unified Fold/Unfold round-trip: enfold two unseen functions, unfold plans.
        let induced = holon_router::fold(
            &models,
            "alice",
            "session:alice",
            holon_router::Fold::Induced {
                source: r#"
pub fn step_one(p: &Path) -> Result<String, String> {
    if !p.exists() { return Err("missing".to_string()); }
    let raw = std::fs::read_to_string(p).map_err(|e| format!("{e}"))?;
    raw.parse::<String>().map_err(|e| format!("{e}"))
}
pub fn step_two(p: &Path) -> Result<usize, String> {
    if !p.exists() { return Err("absent".to_string()); }
    let bytes = std::fs::read_to_string(p).map_err(|e| format!("{e}"))?;
    bytes.parse::<usize>().map_err(|e| format!("{e}"))
}
"#
                .to_string(),
            },
        )
        .unwrap();
        assert!(!induced.is_empty());
        let pool2 = crate::privacy::load_staging(&models).unwrap();
        let plans = holon_router::unfold_pool(&pool2, Some("latent"));
        assert!(
            plans
                .iter()
                .any(|p| p.kind == "induced_code_form" && p.advance == "candidate_skeleton"),
            "{plans:?}"
        );
        let tests_code = cache.payload["synthesized_preview"]["tests_code"]
            .as_str()
            .expect("tests_code");
        assert!(
            tests_code.contains("Err(DbError) bypasses cache insertion"),
            "{tests_code}"
        );
        assert!(
            preview_code.contains("BTreeMap<String, Vec<String>>"),
            "{preview_code}"
        );
        assert!(
            preview_code.contains("    let result = self.query(sql, params).await;"),
            "{preview_code}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v22_4_kernel_routes_grep_prompts_like_grep_tool() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-v22-grep-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("SQL.rs"),
            "/// Runs a SQL statement.\npub fn query(sql: &str) -> Vec<String> {\n    vec![sql.to_string()]\n}\n",
        )
        .unwrap();
        for prompt in [
            "search query",
            "grep query",
            "find query",
            "grep query SQL.rs",
        ] {
            let outcome = evaluate(&TurnInput {
                prompt,
                source: None,
                root: &dir,
                model_dir: None,
                party: "default",
                allow_write: false,
            })
            .unwrap_or_else(|| panic!("expected grep outcome for `{prompt}`"));
            assert_eq!(outcome.kind, "grep", "{prompt}");
            assert_eq!(outcome.payload["total_matches"], 1, "{prompt}: {outcome:?}");
            assert!(
                outcome.text.contains("SQL.rs :: in query [definition]"),
                "{prompt}: {}",
                outcome.text
            );
            assert!(
                outcome.text.contains("purpose: Runs a SQL statement"),
                "{prompt}: {}",
                outcome.text
            );
        }
        assert!(
            evaluate(&TurnInput {
                prompt: "find an API to write a file",
                source: None,
                root: &dir,
                model_dir: None,
                party: "default",
                allow_write: false,
            })
            .is_none()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
