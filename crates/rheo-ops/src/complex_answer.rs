//! Prompt-only complex logic questions over the shared inquiry engine.
//!
//! This is the CLI projection of `rheo_reason::logic_question`: it loads the
//! declared pack named by the binder, calls the pure engine projection, and
//! emits the same envelope shape as the other inquiry routes. No document or
//! library guess pre-empts a recognised prompt-only riddle.

use plugin_api::Json;
use rheo_effect::{Basis, Envelope, Next};
use rheo_reason::logic_question::{
    LogicAnswer, LogicQuestion, answer_deduction, answer_knights, answer_order,
    parse_logic_question,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn question_and_json(args: &[String]) -> Option<(String, bool)> {
    let mut json = false;
    let mut parts = Vec::new();
    let mut root: Option<PathBuf> = None;
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "--json" => {
                json = true;
                index += 1;
            }
            "-p" | "--question" => {
                parts.push(args.get(index + 1)?.clone());
                index += 2;
            }
            "--root" => {
                root = Some(PathBuf::from(args.get(index + 1)?));
                index += 2;
            }
            "--profile" | "--limit" | "--cache-dir" | "--lexicon" | "--through-page"
            | "--through-scope" | "--as-of" | "--chapter" | "--section" | "--pages"
            | "--against" | "--cert" | "--what-if" | "--roster" | "--states" | "--scope-tag"
            | "--retract" | "--query-atom" | "--test" | "--answer-cert" | "--constants"
            | "--map" | "--top" | "--model-dir" => {
                index += 2;
            }
            arg if arg.starts_with('-') => return None,
            value => {
                parts.push(value.to_string());
                index += 1;
            }
        }
    }
    if parts.is_empty() {
        return None;
    }
    let exists = |path: &str| {
        let path = Path::new(path);
        path.exists() || root.as_deref().is_some_and(|root| root.join(path).exists())
    };
    // A prompt that names an existing file or directory is the document
    // route's, whether the path is the whole prompt or embedded after the
    // question. A prompt-only riddle never cites a real path.
    let names_existing_path = |part: &str| {
        part.split_whitespace().any(|token| {
            let token = token.trim_matches(|ch: char| {
                !ch.is_ascii_alphanumeric() && !matches!(ch, '/' | '.' | '_' | '-' | '~')
            });
            !token.is_empty() && exists(token)
        })
    };
    if parts.iter().any(|part| names_existing_path(part)) {
        return None;
    }
    if parts.len() > 1 && parts.iter().any(|part| exists(part) || part.contains('/')) {
        return None;
    }
    if parts.len() == 1 && exists(&parts[0]) {
        return None;
    }
    Some((parts.join(" "), json))
}

fn emit_refusal(question: &str, disconnect: &rheo_reason::inquiry::Disconnect, json: bool) -> u8 {
    let explain = disconnect.explain();
    let next_text = match rheo_reason::inquiry::next_for(disconnect) {
        rheo_reason::inquiry::NextStep::Question(text)
        | rheo_reason::inquiry::NextStep::Lookup(text)
        | rheo_reason::inquiry::NextStep::Probe(text) => text,
    };
    if json {
        let envelope = Envelope::refused(
            None,
            Basis::None,
            disconnect.kind(),
            &explain,
            Next::question(next_text.clone()),
        );
        crate::json_out::print_envelope(&envelope, Path::new("."));
    } else {
        println!("{explain}");
        println!("next: {next_text}");
    }
    let _ = question;
    if disconnect.kind() == "contradiction" {
        2
    } else {
        1
    }
}

fn answer_question(parsed: &LogicQuestion, json: bool) -> Option<u8> {
    let pack_file = parsed.pack_name();
    let pack = pack_file
        .and_then(crate::ask::find_pack_file)
        .and_then(|path| {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|text| rheo_reason::domain_pack::DomainPack::parse(&text).ok())
        });
    if pack_file.is_some() && pack.is_none() {
        if json {
            let envelope = Envelope::refused(
                None,
                Basis::None,
                "missing_pack",
                &format!(
                    "the declared pack `{}` is unavailable",
                    pack_file.unwrap_or("")
                ),
                Next::command("set RHEO_PACKS to the corpora/packs directory"),
            );
            crate::json_out::print_envelope(&envelope, Path::new("."));
        } else {
            println!(
                "refused: missing_pack: the declared pack `{}` is unavailable",
                pack_file.unwrap_or("")
            );
        }
        return Some(1);
    }
    let outcome: Result<LogicAnswer, rheo_reason::inquiry::Disconnect> = match parsed {
        LogicQuestion::Deduction(question) => {
            answer_deduction(question, pack.as_ref().expect("pack loaded"))
        }
        LogicQuestion::Order(question) => {
            answer_order(question, pack.as_ref().expect("pack loaded"))
        }
        LogicQuestion::Knights(question) => answer_knights(question),
    };
    match outcome {
        Ok(answer) => {
            if json {
                let mut fields = vec![
                    ("label", Json::string("answer")),
                    ("detail", Json::string(&answer.detail)),
                    (
                        "kind",
                        Json::string(match parsed {
                            LogicQuestion::Deduction(_) => "deduction",
                            LogicQuestion::Order(_) => "ordering",
                            LogicQuestion::Knights(_) => "knights_and_knaves",
                        }),
                    ),
                    (
                        "spans",
                        Json::array(answer.spans.iter().map(Json::string).collect()),
                    ),
                ];
                if let Some(pack) = &pack {
                    fields.push((
                        "pack",
                        Json::string(format!("{}@{:016x}", pack.name, pack.hash)),
                    ));
                }
                let row = Json::object(fields);
                let envelope = Envelope::rows(None, Basis::Declared, vec![row]);
                crate::json_out::print_envelope(&envelope, Path::new("."));
            } else {
                println!("{}", answer.detail);
                if let Some(pack) = &pack {
                    println!("basis: pack {}@{:016x}", pack.name, pack.hash);
                }
                if !answer.spans.is_empty() {
                    println!("spans: {}", answer.spans.join(", "));
                }
            }
            Some(0)
        }
        Err(disconnect) => Some(emit_refusal(original(parsed), &disconnect, json)),
    }
}

fn original(question: &LogicQuestion) -> &str {
    match question {
        LogicQuestion::Deduction(question) => &question.original,
        LogicQuestion::Order(question) => &question.original,
        LogicQuestion::Knights(question) => &question.original,
    }
}

/// Answer a bare prompt-only logic riddle, returning `None` to let the normal
/// document/library route handle it.
pub(crate) fn answer_prompt(question: &str, json: bool) -> Option<u8> {
    if let Some(code) = crate::ask::answer_choice_prompt(question, json) {
        return Some(code);
    }
    let parsed = parse_logic_question(question)?;
    answer_question(&parsed, json)
}

pub(crate) fn maybe_answer(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some((question, json)) = question_and_json(args) else {
        return Ok(None);
    };
    // A declared assertion that answers its own yes/no question belongs to the
    // soft-assertion route, not to the prompt-only logic binder.
    if rheo_host::soft::has_declared_match(&question) {
        return Ok(None);
    }
    Ok(answer_prompt(&question, json).map(ExitCode::from))
}
