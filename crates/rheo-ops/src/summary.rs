//! `summarize`/`overview`: a condensed prose projection of one target.
//!
//! The rewrite operation is `optimize`/`simplify`/`condense`; summary is a
//! different effect. A document uses the reader's labelled lossy condensation;
//! a code file uses the reader's own contract/mechanism sentences. Neither
//! writes, and a summary never calls a lossy read sound.

use serde_json::Value;
use std::path::Path;
use std::process::ExitCode;

/// A summary verb with a target, or `None` for the normal question path.
pub(crate) fn maybe_summary(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(common) = crate::route::parse_common(args)? else {
        return Ok(None);
    };
    let prompt = common.prompt.to_lowercase();
    let question = common.request.question.to_lowercase();
    // The verb owns the sentence only when it leads the question. “Give me a
    // condensed overview of …” is the existing condense request, not summary.
    let asked = |text: &str| {
        text.split_whitespace().next().is_some_and(|word| {
            matches!(
                word.trim_matches(|ch: char| !ch.is_ascii_alphabetic()),
                "summarize" | "summarise" | "overview"
            )
        })
    };
    let overview = |text: &str| {
        let trimmed = text
            .trim()
            .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '\'')
            .to_lowercase();
        matches!(
            trimmed.as_str(),
            "what is"
                | "what is in"
                | "what is inside"
                | "what's in"
                | "what does it contain"
                | "what does this contain"
                | "what does contain"
                | "what is this about"
                | "what is it about"
        )
    };
    if !asked(&question) && !asked(&prompt) {
        let cleaned = crate::ask::document_in_question(&common.prompt).map(|(_, q)| q);
        let names_document = common.request.targets.iter().any(|target| {
            matches!(
                target,
                rheo_effect::Target::Document(_) | rheo_effect::Target::File(_)
            )
        }) || cleaned.is_some();
        if !names_document || !cleaned.as_deref().is_some_and(overview) {
            return Ok(None);
        }
    }
    let target = common
        .request
        .targets
        .first()
        .map(|target| target.path().to_path_buf())
        .or_else(|| rheo_simplify::target_in_question(&common.prompt).map(|(path, _)| path))
        .or_else(|| crate::ask::document_in_question(&common.prompt).map(|(path, _)| path));
    let missing = || {
        rheo_code::code_reader::path_like_token(&common.prompt)
            .map(|token| Err(format!("{token} is not a file or a directory")))
    };
    let Some(target) = target else {
        return match missing() {
            Some(error) => error.map(Some),
            None => Ok(None),
        };
    };
    if !target.exists() {
        return match missing() {
            Some(error) => error.map(Some),
            None => Ok(None),
        };
    }
    summary_path(&target, common.json).map(Some)
}

pub(crate) fn summary_path(path: &Path, json: bool) -> Result<ExitCode, String> {
    let display = path.display().to_string();
    let resolved = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| format!("summary: cwd: {error}"))?
            .join(path)
    };
    let (code, stdout, stderr) = run_summary(&display, &resolved, json)?;
    print!("{stdout}");
    eprint!("{stderr}");
    Ok(code)
}

/// Execute a summary against an already resolved path, keeping the display
/// path separate so workspace-root calls print relative citations.
pub(crate) fn run_summary(
    display: &str,
    resolved: &Path,
    json: bool,
) -> Result<(ExitCode, String, String), String> {
    if !resolved.exists() {
        return Err(format!("{display} is not a file or a directory"));
    }
    if resolved.is_dir() {
        // A project overview is the existing audit inventory, not a second
        // directory condenser.
        if json {
            return Err(
                "summary --json takes one document or code file; use `report <dir>` for a project"
                    .to_string(),
            );
        }
        let resolved = resolved.display().to_string();
        let (outcome, stdout, stderr) =
            crate::out::capture(|| crate::code_prompts::audit_path(&resolved, false));
        return match outcome {
            Ok(Ok(code)) => Ok((code, stdout, stderr)),
            Ok(Err(error)) => Err(error),
            Err(_) => Err("summary panicked".to_string()),
        };
    }
    if crate::ask::is_document_file(resolved) {
        return prose_summary(display, resolved, json);
    }
    if rheo_code::code_reader::is_code_path(resolved) {
        return code_summary(display, resolved, json);
    }
    Err(format!(
        "{display} is not a document or code file to summarize"
    ))
}

fn prose_summary(
    display: &str,
    path: &Path,
    json: bool,
) -> Result<(ExitCode, String, String), String> {
    let rest = vec!["--lossy".to_string()];
    let (code, json_out, _text_out) =
        crate::ask::condense_prose_json(&path.to_string_lossy(), &rest)?;
    let parsed: Value =
        serde_json::from_str(&json_out).map_err(|error| format!("reader json: {error}"))?;
    let condensation = parsed
        .get("condensation")
        .ok_or("the reader returned no condensation")?;
    if condensation.get("lossy").and_then(Value::as_bool) != Some(true) {
        return Err("the reader returned no labelled lossy condensation".to_string());
    }
    let text = condensation
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("");
    if text.is_empty() {
        return Err("the reader returned an empty condensation".to_string());
    }
    let reduction = condensation
        .get("reduction_percent")
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    let text = rheo_simplify::intent::strip_page_markers(text);
    let stdout = if json {
        let mut rendered = crate::json_out::render(
            serde_json::json!({
                "status": "lossy",
                "target_kind": "prose_document",
                "file": display,
                "lossy": true,
                "reduction_percent": reduction,
                "text": text,
            }),
            path,
            false,
        )?;
        rendered.push('\n');
        rendered
    } else {
        format!(
            "--- condensed prose (labelled lossy, not sound; {reduction:.1}% shorter) ---\n{}\n",
            text.trim()
        )
    };
    Ok((ExitCode::from(code), stdout, String::new()))
}

fn code_summary(
    display: &str,
    path: &Path,
    json: bool,
) -> Result<(ExitCode, String, String), String> {
    let adapter = rheo_code::code_reader::adapter_for(path)
        .ok_or_else(|| format!("{display} has no code adapter"))?;
    let language = adapter
        .language
        .filter(|_| adapter.has(rheo_code::code_reader::Verb::Read))
        .ok_or_else(|| {
            format!(
                "{display}: no `read` pass for {}; {}",
                adapter.name,
                adapter.capabilities()
            )
        })?;
    let source = std::fs::read_to_string(path).map_err(|error| format!("{display}: {error}"))?;
    let report = rheo_code::code_reader::audit(language, &source);
    let explained = report
        .iter()
        .filter(|function| function.outcome.is_ok())
        .count();
    let mut lines = Vec::new();
    for function in report.iter().take(12) {
        let line = match &function.outcome {
            Ok(line) => format!("{}: {line}", function.name),
            Err(reason) => format!("{}: refused: {reason}", function.name),
        };
        lines.push(line);
    }
    if report.len() > 12 {
        lines.push(format!("… {} more", report.len() - 12));
    }
    let stdout = if json {
        let mut rendered = crate::json_out::render(
            serde_json::json!({
                "status": "ok",
                "target_kind": "code_file",
                "file": display,
                "language": format!("{language:?}"),
                "functions": report.len(),
                "explained": explained,
                "refused": report.len() - explained,
                "summary": lines.join("\n"),
            }),
            path,
            false,
        )?;
        rendered.push('\n');
        rendered
    } else {
        let mut output = format!(
            "code summary: {display} ({} functions, {explained} explained, {} refused)\n",
            report.len(),
            report.len() - explained
        );
        for line in lines {
            output.push_str(&format!("  {line}\n"));
        }
        output
    };
    Ok((ExitCode::SUCCESS, stdout, String::new()))
}

/// A top-level `summarize`/`overview` is the same question route, so the
/// summary has one parser and one reader.
pub(crate) fn summary_command(args: &[String]) -> Result<ExitCode, String> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        println!("usage: rheo summarize <document|code> [--json]");
        println!("  condensed prose of one document or code file; read-only");
        return Ok(ExitCode::SUCCESS);
    }
    let mut ask = vec!["summarize".to_string()];
    ask.extend(args.iter().cloned());
    crate::ask::ask_command(&ask)
}
