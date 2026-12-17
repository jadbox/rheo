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

pub(crate) fn maybe_answer(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(parsed) = parse_args(args) else {
        return Ok(None);
    };
    if rheo_build::code_request(&parsed.question) {
        return Ok(None);
    }
    let Some(outcome) = write_document(
        &parsed.question,
        parsed.model_dir.as_deref(),
        crate::library::has_books(),
    )?
    else {
        return Ok(None);
    };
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
    fn code_generation_prompts_are_not_prose_shapes() {
        assert!(
            maybe_answer(&["write a hello world program in Rust".to_string()])
                .unwrap()
                .is_none()
        );
    }
}
