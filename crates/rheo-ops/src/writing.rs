//! Grounded writing requests on the CLI surface. The pipeline lives in
//! `rheo_host::form_writing`; this adapter only parses flags and prints the
//! text or JSON report.

use rheo_host::form_writing::write_document;
use std::path::{Path, PathBuf};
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
];

const BOOL_FLAGS: &[&str] = &[
    "--explain",
    "--why",
    "--quiet",
    "--refresh",
    "--suggest",
    "--any",
    "--all",
    "--model-only",
    "--library-only",
];

struct ParsedWriteArgs {
    question: String,
    json: bool,
    model_dir: Option<PathBuf>,
}

fn parse_args(args: &[String]) -> Option<ParsedWriteArgs> {
    let mut json = false;
    let mut model_dir = None;
    let mut parts = Vec::new();
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--json" {
            json = true;
            index += 1;
        } else if BOOL_FLAGS.contains(&arg) {
            index += 1;
        } else if arg == "--model-dir" {
            model_dir = Some(PathBuf::from(args.get(index + 1)?));
            index += 2;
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
    // A named document is the normal reader path; writing goals are bare
    // questions over the shared model/library findings.
    if parts.len() > 1
        && parts.len() <= 2
        && (Path::new(&parts[0]).exists()
            || parts[0].contains('/')
            || Path::new(&parts[0]).extension().is_some())
    {
        return None;
    }
    if parts.len() == 1 && Path::new(&parts[0]).exists() {
        return None;
    }
    Some(ParsedWriteArgs {
        question: parts.join(" "),
        json,
        model_dir,
    })
}

fn rewrite_question_argument(args: &mut [String], question: &str, replacement: &str) {
    if let Some(position) = args.iter().position(|arg| arg == question) {
        args[position] = replacement.to_string();
        return;
    }
    let wanted: Vec<&str> = question.split_whitespace().collect();
    if wanted.is_empty() {
        return;
    }
    for start in 0..args.len() {
        if start + wanted.len() > args.len() {
            break;
        }
        let candidate = args[start..start + wanted.len()]
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>();
        if candidate == wanted {
            args[start] = replacement.to_string();
            for slot in &mut args[start + 1..start + wanted.len()] {
                slot.clear();
            }
            return;
        }
    }
}

/// Extract a trailing writing-shape request (`in 3 paragraphs`, `in 2 haikus`)
/// before `maybe_answer` strips the cue for reader/library fallback.
pub(crate) fn requested_shape(args: &[String]) -> Option<(Option<usize>, String)> {
    let parsed = parse_args(args)?;
    if rheo_build::code_request(&parsed.question) {
        return None;
    }
    let normalized = rheo_host::holon_router::NormalizedPrompt::parse(&parsed.question);
    let shape = normalized.requested_shape?;
    Some((normalized.requested_count, shape))
}

pub(crate) fn maybe_answer(args: &mut [String]) -> Result<Option<ExitCode>, String> {
    let Some(parsed) = parse_args(args) else {
        return Ok(None);
    };
    if rheo_build::code_request(&parsed.question) {
        return Ok(None);
    }
    let normalized = rheo_host::holon_router::NormalizedPrompt::parse(&parsed.question);
    let explicit_writing = normalized.explicit_writing;
    if !rheo_host::form_writing::should_enter_writing(&normalized, parsed.model_dir.as_deref()) {
        if !explicit_writing && normalized.canonical != normalized.raw {
            rewrite_question_argument(args, &parsed.question, &normalized.canonical);
        }
        return Ok(None);
    }
    let outcome = match write_document(
        &parsed.question,
        parsed.model_dir.as_deref(),
        crate::library::has_books(),
    ) {
        Ok(Some(outcome)) => outcome,
        Ok(None) => return Ok(None),
        Err(reason) => {
            if !explicit_writing && normalized.canonical != normalized.raw {
                rewrite_question_argument(args, &parsed.question, &normalized.canonical);
                return Ok(None);
            }
            return Err(reason);
        }
    };
    if !explicit_writing
        && outcome.report["reason_code"] == "unknown_topic"
        && normalized.canonical != normalized.raw
    {
        rewrite_question_argument(args, &parsed.question, &normalized.canonical);
        return Ok(None);
    }
    if parsed.json || rheo_host::reflect::wants_json(&parsed.question) {
        println!(
            "{}",
            serde_json::to_string_pretty(&outcome.report).map_err(|error| error.to_string())?
        );
    } else {
        print!("{}", outcome.text);
    }
    Ok(Some(if outcome.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argument_parser_ignores_document_paths() {
        let args = vec![
            "what is Clifford math in 3 paragraphs".to_string(),
            "--json".to_string(),
        ];
        let parsed = parse_args(&args).unwrap();
        assert!(parsed.json);
        assert_eq!(parsed.question, "what is Clifford math in 3 paragraphs");
        let with_doc = vec!["doc.md".to_string(), "what is X".to_string()];
        assert!(parse_args(&with_doc).is_none());
    }

    #[test]
    fn trailing_shape_question_falls_back_to_the_bare_question() {
        let mut args = vec![
            "What does a kidney do in 3 paragraphs?".to_string(),
            "--json".to_string(),
        ];
        let normalized = rheo_host::holon_router::NormalizedPrompt::parse(&args[0]);
        rewrite_question_argument(&mut args, &normalized.raw, &normalized.canonical);
        assert_eq!(args[0], "What does a kidney do?");
        assert_eq!(args[1], "--json");
    }

    #[test]
    fn trailing_shape_question_falls_back_when_the_model_snapshot_fails() {
        let dir =
            std::env::temp_dir().join(format!("rheo-writing-broken-model-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("model dir");
        std::fs::write(dir.join("domain-model.rheom"), "not json").expect("broken model");
        let mut args = vec![
            "What does a kidney do in 3 paragraphs?".to_string(),
            "--model-dir".to_string(),
            dir.display().to_string(),
        ];
        let result = maybe_answer(&mut args).expect("fallback must not surface model error");
        assert!(result.is_none());
        assert_eq!(args[0], "What does a kidney do?");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn code_generation_prompts_are_not_prose_shapes() {
        let mut args = vec!["write a hello world program in Rust".to_string()];
        assert!(maybe_answer(&mut args).unwrap().is_none());
    }

    #[test]
    fn requested_shape_keeps_trailing_count_even_with_ask_flags() {
        let args = vec![
            "what's the difference between liver and kidney in 3 paragraphs?".to_string(),
            "--explain".to_string(),
        ];
        assert_eq!(
            requested_shape(&args),
            Some((Some(3), "paragraph".to_string()))
        );
    }
}
