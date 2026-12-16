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

fn question_and_json(args: &[String]) -> Option<(String, bool, bool)> {
    let mut json = false;
    let mut model_only = false;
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
    Some((parts.join(" "), json, model_only))
}

pub(crate) fn maybe_answer(args: &[String]) -> Result<Option<ExitCode>, String> {
    let parsed = question_and_json(args);
    if parsed.is_none() && args.iter().any(|arg| arg == "--model-only") {
        return Err("`--model-only` accepts a bare question without a source path".to_string());
    }
    let Some((question, json, model_only)) = parsed else {
        return Ok(None);
    };
    // Model-only answers are for the source-absent case unless the user
    // explicitly asks for the trained model over the library.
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
    match model.answer_question(&question) {
        DomainAnswer::Unmatched if model_only => {
            if json {
                let value = serde_json::json!({
                    "status": "refused",
                    "target": question,
                    "source": {"kind": "model", "model_id": model.model_id},
                    "reason_code": "model_unmatched",
                    "reason": "no model-derived answer for this question",
                    "next": [],
                    "rows": [],
                    "model_id": model.model_id,
                    "tier": "Inferred",
                    "basis": "model",
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
                );
            } else {
                println!("refused: model_unmatched: no model-derived answer for this question");
            }
            Ok(Some(ExitCode::from(1)))
        }
        DomainAnswer::Unmatched => Ok(None),
        DomainAnswer::Answered { json: value, text } => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
                );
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
                    "tier": "Inferred",
                    "basis": "model",
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
                );
            } else {
                println!("refused: {code}: {reason}");
            }
            Ok(Some(ExitCode::from(1)))
        }
    }
}
