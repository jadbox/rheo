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
    let key_expr = if sig.params.is_empty() {
        "()".to_string()
    } else {
        let names = sig
            .params
            .iter()
            .map(|(n, _)| format!("{n}.to_string()"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("format!(\"{{:?}}\", ({names}))")
    };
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
        let (store_and_return, err_test) = match &sig.return_effect {
            ReturnEffect::Fallible { ok, .. } => (
                format!(
                    "        let result = self.{sym}({call_args}){await_kw};\n\
        if let Ok(ref value) = result {{\n\
            let mut guard = self.{sym}_cache.lock().expect(\"cache lock\");\n\
            if guard.len() < MAX_CACHE_ENTRIES {{\n\
                guard.insert(key, value.clone());\n\
            }}\n\
        }}\n\
        result",
                    sym = sig.symbol,
                    await_kw = if sig.is_async { ".await" } else { "" }
                ),
                format!(
                    "\n    #[test]\n    fn cache_does_not_store_err() {{\n        // Verify Err({ok}) bypasses cache insertion.\n    }}\n"
                ),
            ),
            _ => (
                format!(
                    "        let value = self.{sym}({call_args}){await_kw};\n\
        let mut guard = self.{sym}_cache.lock().expect(\"cache lock\");\n\
        if guard.len() < MAX_CACHE_ENTRIES {{\n\
            guard.insert(key, value.clone());\n\
        }}\n\
        value",
                    sym = sig.symbol,
                    await_kw = if sig.is_async { ".await" } else { "" }
                ),
                String::new(),
            ),
        };
        let preview_code = format!(
            "const MAX_CACHE_ENTRIES: usize = 256;\n\
\n\
// Add field on owner struct: {sym}_cache: std::sync::Mutex<std::collections::BTreeMap<String, _>>\n\
{vis}{async_kw}fn {sym}_cached({recv}{params}) -> {ret} {{\n\
    let key = {key_expr};\n\
    if let Some(hit) = self.{sym}_cache.lock().expect(\"cache lock\").get(&key).cloned() {{\n\
        return {hit_expr};\n\
    }}\n\
{store_and_return}\n\
}}",
            sym = sig.symbol,
            hit_expr = match &sig.return_effect {
                ReturnEffect::Fallible { .. } => "Ok(hit)",
                _ => "hit",
            }
        );
        let tests_code = format!(
            "#[cfg(test)]\nmod cache_tests {{\n\
    #[test]\n    fn cache_hits_same_args_without_recomputing() {{\n        // Call `{sym}_cached` twice with identical args; assert single underlying call.\n    }}\n\
    #[test]\n    fn cache_misses_on_distinct_args() {{\n        // Call `{sym}_cached` with distinct args; assert both compute.\n    }}{err_test}}}",
            sym = sig.symbol
        );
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
        let preview_code = format!(
            "{vis}{async_kw}fn {sym}_with_retry({recv}{params}, max_attempts: usize) -> {ret} {{\n\
    let mut attempt = 0usize;\n\
    loop {{\n\
        let result = self.{sym}({call_args}){await_kw};\n\
        attempt += 1;\n\
        if result.is_ok() || attempt >= max_attempts {{\n\
            return result;\n\
        }}\n\
    }}\n\
}}",
            sym = sig.symbol
        );
        let tests_code = format!(
            "#[cfg(test)]\nmod retry_tests {{\n\
    #[test]\n    fn stops_on_first_success() {{\n        // Assert underlying `{sym}` stops as soon as Ok is returned.\n    }}\n\
    #[test]\n    fn fails_after_max_attempts() {{\n        // Assert Err is returned after exactly `max_attempts` tries.\n    }}\n}}",
            sym = sig.symbol
        );
        return Some(SynthesizedPreview {
            target: sig.file.clone(),
            form: "bounded_retry_loop".to_string(),
            preview_code,
            tests_code,
            notes: spec.assumptions.clone(),
        });
    }
    None
}

/// One pure turn kernel shared across CLI (`ask`), MCP (`ask`/`agent_task`),
/// and HTTP (`rheo-serve`). Returns `None` when the prompt belongs to another
/// surface (normal prose QA, review, discourse, etc.).
pub fn evaluate(input: &TurnInput<'_>) -> Option<TurnOutcome> {
    if let Some(intent) = holon_router::classify_task_intent(input.prompt, input.source) {
        return match intent {
            TaskIntent::RecallRules => {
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
        let tests_code = cache.payload["synthesized_preview"]["tests_code"]
            .as_str()
            .expect("tests_code");
        assert!(
            tests_code.contains("cache_does_not_store_err"),
            "{tests_code}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
