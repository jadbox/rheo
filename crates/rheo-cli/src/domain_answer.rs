//! Model-only domain answers: a canonical structural definition synthesized
//! from `domain-model.rheom`, never a copied source sentence.

use rheo_host::domain::{DomainAnswer, load_domain_model, model_dir_for_cli};
use std::path::Path;
use std::process::ExitCode;

const VALUE_FLAGS: &[&str] = &[
    "--root",
    "--profile",
    "--limit",
    "--cache-dir",
    "--lexicon",
    "--through-page",
    "--through-scope",
    "--as-of",
    "--chapter",
    "--section",
    "--pages",
    "--against",
    "--cert",
    "--what-if",
    "--roster",
    "--states",
    "--scope-tag",
    "--retract",
    "--query-atom",
    "--test",
    "--answer-cert",
    "--constants",
    "--map",
    "--top",
    "--model-dir",
];

fn question_and_json(args: &[String]) -> Option<(String, bool, bool, bool)> {
    let mut json = false;
    let mut model_only = false;
    let mut library_only = false;
    let mut parts = Vec::new();
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--json" {
            json = true;
            index += 1;
        } else if arg == "--model-only" {
            model_only = true;
            index += 1;
        } else if arg == "--library-only" {
            library_only = true;
            index += 1;
        } else if arg == "-p" || arg == "--question" {
            parts.push(args.get(index + 1)?.clone());
            index += 2;
        } else if VALUE_FLAGS.contains(&arg) {
            index += 2;
        } else if arg.starts_with('-') {
            return None;
        } else {
            parts.push(arg.to_string());
            index += 1;
        }
    }
    if parts.is_empty() {
        return None;
    }
    // A named document or folder is the normal reader path; the domain
    // model-only answer is for a bare question.
    if parts.len() > 1
        && parts
            .iter()
            .any(|part| Path::new(part).exists() || part.contains('/'))
    {
        return None;
    }
    if parts.len() == 1 && Path::new(&parts[0]).exists() {
        return None;
    }
    Some((parts.join(" "), json, model_only, library_only))
}

pub(crate) fn library_documents() -> Vec<rheo_host::finding::LibraryDocument> {
    let Ok(inputs) = rheo_host::learn::library_inputs() else {
        return Vec::new();
    };
    inputs
        .into_iter()
        .filter_map(|input| {
            let text = input.content.ok()?;
            let source_hash = rheo_host::learn::short_digest(&text);
            Some(rheo_host::finding::LibraryDocument {
                source: input.key,
                source_hash,
                text,
            })
        })
        .collect()
}

fn print_json(mut value: serde_json::Value, model_snapshot: Option<&str>) -> Result<(), String> {
    if let Some(digest) = model_snapshot
        && let Some(object) = value.as_object_mut()
    {
        object
            .entry("model_snapshot".to_string())
            .or_insert_with(|| serde_json::json!(digest));
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
    );
    Ok(())
}

fn finding_answer(
    model_id: &str,
    finding: &rheo_host::finding::Finding,
    question: &str,
    reason_code: &str,
) -> serde_json::Value {
    serde_json::json!({
        "status": "ok",
        "target": finding.key,
        "source": {"kind": "model", "model_id": model_id},
        "reason_code": reason_code,
        "reason": "",
        "next": [],
        "rows": [{
            "label": finding.form,
            "detail": format!(
                "{} support={} spans={} (question: {})",
                finding.key,
                finding.support,
                finding.spans.len(),
                question
            ),
        }],
        "model_id": model_id,
        "tier": finding.tier,
        "basis": "model",
        "finding": finding,
    })
}

pub(crate) fn maybe_answer(args: &[String]) -> Result<Option<ExitCode>, String> {
    let parsed = question_and_json(args);
    if parsed.is_none()
        && args
            .iter()
            .any(|arg| arg == "--model-only" || arg == "--library-only")
    {
        return Err(
            "`--model-only` and `--library-only` accept a bare question without a source path"
                .to_string(),
        );
    }
    let Some((question, json, model_only, library_only)) = parsed else {
        return Ok(None);
    };
    if rheo_host::soft::has_declared_match(&question) {
        return Ok(None);
    }
    if model_only && library_only {
        return Err("`--model-only` and `--library-only` are mutually exclusive".to_string());
    }
    if library_only {
        return Ok(None);
    }
    // Default policy keeps the cited library path when books exist; model-only
    // asks the trained finding resolver explicitly.
    if crate::library::has_books() && !model_only {
        return Ok(None);
    }
    let dir = model_dir_for_cli()?;
    let Some(model) = load_domain_model(&dir)? else {
        if model_only {
            return Err(format!(
                "no domain model at {}",
                rheo_host::domain::domain_paths(&dir).0.display()
            ));
        }
        return Ok(None);
    };
    let model_snapshot = rheo_host::form_model::verified_snapshot_digest(Some(&dir));
    let learned = rheo_host::form_model::load_context(Some(&dir)).unwrap_or_default();
    let documents = if crate::library::has_books() {
        library_documents()
    } else {
        Vec::new()
    };
    let mut findings: Vec<_> = model
        .lookup_findings_scored(&question)
        .into_iter()
        .filter(|(score, _)| *score >= 800)
        .map(|(_, finding)| finding)
        .collect();
    let library_spans = rheo_host::finding::attach_library_spans(&mut findings, &documents);
    let top_finding = findings.into_iter().next();
    match model.answer_question(&question) {
        DomainAnswer::Unmatched if top_finding.is_some() || model_only => {
            if let Some(finding) = &top_finding {
                if finding.status == "conflict" {
                    let (participation, event) = rheo_host::ledger::observe_prompt_participation(
                        &dir,
                        &question,
                        &learned,
                        Some("finding_conflict".to_string()),
                    )
                    .unwrap_or_default();
                    if json {
                        let mut value =
                            finding_answer(&model.model_id, finding, &question, "finding_conflict");
                        value["status"] = serde_json::json!("refused");
                        value["reason"] =
                            serde_json::json!("conflicting canonical kinds or claims");
                        value["rows"] = serde_json::json!([]);
                        value["participation"] = rheo_host::ledger::participation_json(
                            &participation,
                            event.as_deref(),
                            Some("finding_conflict"),
                        );
                        print_json(value, model_snapshot.as_deref())?;
                    } else {
                        println!(
                            "refused: finding_conflict: `{}` has conflicting canonical evidence",
                            finding.key
                        );
                    }
                    return Ok(Some(ExitCode::from(1)));
                }
                let (participation, event) = rheo_host::ledger::observe_prompt_participation(
                    &dir, &question, &learned, None,
                )
                .unwrap_or_default();
                let mut value =
                    finding_answer(&model.model_id, finding, &question, "finding_derived");
                value["participation"] =
                    rheo_host::ledger::participation_json(&participation, event.as_deref(), None);
                if json {
                    print_json(value, model_snapshot.as_deref())?;
                } else {
                    println!(
                        "{} [{}] {} support={} spans={}",
                        finding.id,
                        finding.form,
                        finding.key,
                        finding.support,
                        finding.spans.len()
                    );
                }
                return Ok(Some(ExitCode::SUCCESS));
            }
            if model_only
                && let Ok(shape_dir) = rheo_host::domain::model_dir_for_cli()
                && let Ok(Some(shape_model)) = rheo_host::model::load(&shape_dir)
                && let Some(finding) =
                    rheo_host::finding::discover_shape_finding(&shape_model, &question, &documents)
            {
                let (participation, event) = rheo_host::ledger::observe_prompt_participation(
                    &dir, &question, &learned, None,
                )
                .unwrap_or_default();
                let mut value =
                    finding_answer(&model.model_id, &finding, &question, "shape_span_derived");
                value["participation"] =
                    rheo_host::ledger::participation_json(&participation, event.as_deref(), None);
                if json {
                    print_json(value, model_snapshot.as_deref())?;
                } else {
                    println!(
                        "{} [{}] {} support={} spans={}",
                        finding.id,
                        finding.form,
                        finding.key,
                        finding.support,
                        finding.spans.len()
                    );
                }
                return Ok(Some(ExitCode::SUCCESS));
            }
            if model_only {
                let _ = rheo_host::ledger::record_unresolved(
                    &dir,
                    &question,
                    "model_unmatched",
                    &model.model_id,
                );
                let (participation, event) = rheo_host::ledger::observe_prompt_participation(
                    &dir,
                    &question,
                    &learned,
                    Some("model_unmatched".to_string()),
                )
                .unwrap_or_default();
                if json {
                    let mut value = serde_json::json!({
                        "status": "refused",
                        "target": question,
                        "source": {"kind": "model", "model_id": model.model_id},
                        "reason_code": "model_unmatched",
                        "reason": "no model-derived answer for this question",
                        "next": [format!(
                            "rephrase the question or add evidence: {} latent form(s) in `participation.latent`",
                            participation.latent.len()
                        )],
                        "rows": [],
                        "model_id": model.model_id,
                        "tier": plugin_api::Tier::Inferred.title(),
                        "basis": "model",
                    });
                    value["participation"] = rheo_host::ledger::participation_json(
                        &participation,
                        event.as_deref(),
                        Some("model_unmatched"),
                    );
                    print_json(value, model_snapshot.as_deref())?;
                } else {
                    println!("refused: model_unmatched: no model-derived answer for this question");
                }
                return Ok(Some(ExitCode::from(1)));
            }
            Ok(None)
        }
        DomainAnswer::Unmatched => Ok(None),
        DomainAnswer::Answered { json: value, text } => {
            let mut value = value;
            let (participation, event) =
                rheo_host::ledger::observe_prompt_participation(&dir, &question, &learned, None)
                    .unwrap_or_default();
            value["participation"] =
                rheo_host::ledger::participation_json(&participation, event.as_deref(), None);
            if let Some(finding) = &top_finding {
                value["finding"] = serde_json::json!(finding);
                value["library_spans_attached"] = serde_json::json!(library_spans);
            }
            if json {
                print_json(value, model_snapshot.as_deref())?;
            } else {
                print!("{text}");
            }
            Ok(Some(ExitCode::SUCCESS))
        }
        DomainAnswer::Refused {
            code,
            reason,
            term,
            model_id,
        } => {
            if json {
                let value = serde_json::json!({
                    "status": "refused",
                    "target": term,
                    "source": {"kind": "model", "model_id": model_id},
                    "reason_code": code,
                    "reason": reason,
                    "next": [],
                    "rows": [],
                    "model_id": model_id,
                    "tier": plugin_api::Tier::Inferred.title(),
                    "basis": "model",
                });
                print_json(value, model_snapshot.as_deref())?;
            } else {
                println!("refused: {code}: {reason}");
            }
            Ok(Some(ExitCode::from(1)))
        }
    }
}
