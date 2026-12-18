//! Unified execution router for `TargetKind × AskIntent`.

use crate::args::flag_value;
use crate::intent::{AskIntent, TargetKind};
use crate::save::offer_or_save_condensed;
use serde_json::Value;
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Host-supplied prose compaction runner (keeps `rheo-simplify` decoupled from
/// `rheo-read`'s WordNet/reader dependencies and PDF cache).
pub trait ProseRunner {
    /// Run prose compaction for `doc_path` with `rest` flags (`--chapter`,
    /// `--pages`, `--roster`, `--wordnet`, `--cache-dir`, `--refresh`).
    /// Must return `(exit_code, json_stdout, human_text_stdout)`.
    fn compact_prose(
        &self,
        doc_path: &str,
        rest: &[String],
    ) -> Result<(u8, String, String), String>;
}

/// Host-supplied in-place editor. The host owns the undo snapshot; the router
/// only asks for the write. A host without undo support refuses.
pub trait EditApplier {
    /// Apply machine-applicable edits in place and return the files written.
    fn apply_in_place(
        &self,
        root: &Path,
        edits: &[plugin_lsp::CodeEdit],
    ) -> Result<Vec<PathBuf>, String>;
}

/// The default applier: in-place writes are refused, copies still work.
pub struct NoEditApplier;

impl EditApplier for NoEditApplier {
    fn apply_in_place(
        &self,
        _root: &Path,
        _edits: &[plugin_lsp::CodeEdit],
    ) -> Result<Vec<PathBuf>, String> {
        Err(
            "in-place apply requires a host undo snapshot; save a copy with \"and save\""
                .to_string(),
        )
    }
}

/// Request payload passed from `rheo-cli` into `rheo_simplify::execute`.
pub struct SimplifyRequest<'a> {
    pub target: TargetKind,
    pub intent: AskIntent,
    pub prompt: &'a str,
    pub prompts: &'a [String],
    pub positionals: &'a [String],
    pub rest: &'a [String],
    pub lsp: Option<&'a str>,
    pub json: bool,
    /// Wall-clock budget for one external phase (LSP index, cargo check).
    pub timeout: Option<u64>,
    pub prose_doc_path: Option<String>,
}

fn print_condensed_block(label: &str, content: &str) {
    let clean = content.replace('\u{c}', "\n");
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return;
    }
    println!("\n--- {label} ---");
    println!("{trimmed}");
}

/// A function-explanation question: `what does fn add do?`, `explain add`.
/// Only an identifier is a target; a phrase falls through to the old route.
fn explain_target(prompt: &str) -> Option<String> {
    let lower = prompt.trim().to_lowercase();
    let lower = lower.trim_end_matches('?').trim();
    // The question is lowercased to find the cue, but an identifier is
    // case-sensitive: `sumOf` is not `sumof`.
    let source = prompt.trim().trim_end_matches('?').trim();
    // A name the audit prints is a name this accepts: a method is qualified by
    // its owner with one separator style (`Class.method`, `Type::method`).
    let valid = |name: &str| {
        !name.is_empty()
            && !name.starts_with(['.', ':'])
            && !name.ends_with(['.', ':'])
            && name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | ':'))
            && !name.chars().next().is_some_and(|ch| ch.is_ascii_digit())
    };
    for prefix in ["what does fn ", "what does function ", "what does "] {
        if let Some(rest) = lower.strip_prefix(prefix)
            && rest.ends_with(" do")
            && source.len() >= prefix.len() + 3
        {
            let name = source[prefix.len()..source.len() - 3].trim();
            if valid(name) {
                return Some(name.to_string());
            }
        }
    }
    for prefix in ["explain fn ", "explain function ", "explain "] {
        if lower.strip_prefix(prefix).is_some_and(valid) && source.len() >= prefix.len() {
            let name = source[prefix.len()..].trim();
            if valid(name) {
                return Some(name.to_string());
            }
        }
    }
    None
}

/// Answer a code→prose question for one function. A body outside the declared
/// shapes is an engine refusal, not a routing refusal.
fn explain_function(file: &Path, name: &str, json: bool) -> Result<ExitCode, String> {
    let source = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let language = rheo_code::code_reader::language_of(file);
    let line = rheo_code::code_reader::function_line(language, &source, name);
    let answer = rheo_code::code_reader::explain(language, &source, name);
    match answer {
        Ok(prose) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({"status": "ok", "function": name, "line": line, "prose": prose})
                );
            } else {
                match line {
                    Some(line) => println!("{name}:{line}  {prose}"),
                    None => println!("{prose}"),
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        Err(reason) => {
            if json {
                println!(
                    "{}",
                    serde_json::json!({"status": "refused", "function": name, "line": line, "reason": reason, "next": "name a Rust file and function"})
                );
            } else {
                println!("refused: `{name}`: {reason}");
            }
            Ok(ExitCode::from(1))
        }
    }
}

/// A whole-word hit of `name` in a free-form question.
fn contains_name(prompt: &str, name: &str) -> bool {
    let mut at = 0usize;
    while let Some(found) = prompt[at..].find(name) {
        let start = at + found;
        let before = prompt[..start].chars().next_back();
        let after = prompt[start + name.len()..].chars().next();
        let boundary = |ch: Option<char>| !ch.is_some_and(|ch| ch.is_alphanumeric() || ch == '_');
        if boundary(before) && boundary(after) {
            return true;
        }
        at = start + name.len();
    }
    false
}

fn focused_names(prompt: &str, names: &[String]) -> Vec<String> {
    let mut hits: Vec<(usize, String)> = names
        .iter()
        .filter(|name| name.len() >= 3 && contains_name(prompt, name))
        .map(|name| (prompt.find(name).unwrap_or(usize::MAX), name.clone()))
        .collect();
    hits.sort_by_key(|(at, _)| *at);
    hits.dedup_by(|left, right| left.1 == right.1);
    hits.into_iter().map(|(_, name)| name).collect()
}

const BODY_LIMIT: usize = 1200;

/// A focus packet is evidence, not a transcript. A 300-line body would drown
/// the line, contract and mechanism; `explain` still has the full sentence.
fn bounded_body(body: &str) -> String {
    if body.chars().count() <= BODY_LIMIT {
        return body.to_string();
    }
    let cut = body
        .char_indices()
        .nth(BODY_LIMIT)
        .map(|(at, _)| at)
        .unwrap_or(body.len());
    let end = body[..cut].rfind("; ").map(|at| at + 2).unwrap_or(cut);
    format!(
        "{} … (truncated; `explain` has the full body)",
        &body[..end]
    )
}

const QUESTION_STOP: &[&str] = &[
    "does", "what", "with", "from", "this", "that", "have", "into", "uses", "used",
    "using", "about", "which", "where", "when", "your", "their", "there", "they",
    "them", "then", "than", "also", "only", "more", "most", "some", "such",
    "function", "functions", "file", "code", "avoid", "avoids", "versus", "between",
];

fn normalize_contract(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn bounded_contract(text: &str) -> String {
    let text = normalize_contract(text);
    if text.chars().count() <= 900 {
        text
    } else {
        format!("{} …", text.chars().take(900).collect::<String>())
    }
}

fn question_terms(prompt: &str) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    for raw in prompt
        .to_lowercase()
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
    {
        if raw.len() < 4
            || QUESTION_STOP.contains(&raw)
            || raw.chars().all(|ch| ch.is_ascii_digit())
            || terms.iter().any(|known| known == raw)
        {
            continue;
        }
        terms.push(raw.to_string());
    }
    terms.truncate(16);
    terms
}

fn term_matches(line_lower: &str, term: &str) -> bool {
    let hit = |candidate: &str| {
        line_lower
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .any(|word| {
                word == candidate
                    || (candidate.len() >= 4 && word.starts_with(candidate))
                    || (word.len() >= 4 && candidate.starts_with(word))
            })
    };
    hit(term)
        || (term == "colour" && hit("color"))
        || (term == "color" && hit("colour"))
}

fn evidence_quote(line: &str) -> String {
    let trimmed = line.trim();
    let stripped = trimmed
        .strip_prefix("///")
        .or_else(|| trimmed.strip_prefix("//!"))
        .or_else(|| trimmed.strip_prefix("//"))
        .unwrap_or(trimmed)
        .trim();
    let stripped = stripped
        .strip_prefix('*')
        .map(str::trim)
        .unwrap_or(stripped);
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct EvidenceLine {
    line: usize,
    quote: String,
    matches: Vec<String>,
}

fn function_evidence(
    language: rheo_code::code_reader::Language,
    source: &str,
    audit: &rheo_code::code_reader::FunctionAudit,
    terms: &[String],
) -> Vec<EvidenceLine> {
    if terms.is_empty() {
        return Vec::new();
    }
    let doc_line = rheo_code::code_reader::reader(language)
        .doc_claim(source, &audit.name)
        .map(|(_, line)| line)
        .unwrap_or(audit.line);
    let end = rheo_code::code_reader::function_line_range(language, source, &audit.name)
        .map(|(_, end)| end)
        .unwrap_or(audit.line);
    let lines: Vec<&str> = source.lines().collect();
    let mut found = Vec::new();
    for line_no in doc_line.max(1)..=end.min(lines.len()) {
        let quote = evidence_quote(lines[line_no - 1]);
        if quote.is_empty() {
            continue;
        }
        let lower = quote.to_lowercase();
        let matches: Vec<String> = terms
            .iter()
            .filter(|term| term_matches(&lower, term))
            .cloned()
            .collect();
        if !matches.is_empty() {
            found.push(EvidenceLine {
                line: line_no,
                quote,
                matches,
            });
        }
    }
    found.sort_by(|left, right| {
        right
            .matches
            .len()
            .cmp(&left.matches.len())
            .then(left.line.cmp(&right.line))
    });
    found.truncate(4);
    found.sort_by_key(|row| row.line);
    found
}

fn focus_names(file: &Path, prompt: &str) -> Vec<String> {
    let Ok(source) = fs::read_to_string(file) else {
        return Vec::new();
    };
    let language = rheo_code::code_reader::language_of(file);
    let names = rheo_code::code_reader::function_names(language, &source);
    focused_names(prompt, &names)
}

/// A free-form question over a code file. The answer is attested evidence —
/// line, contract, body, mechanism — never prose invented for the question.
fn focus_code_file(
    file: &Path,
    prompt: &str,
    json: bool,
    intent: AskIntent,
) -> Result<ExitCode, String> {
    let source = fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let language = rheo_code::code_reader::language_of(file);
    let audits = rheo_code::code_reader::audit(language, &source);
    if audits.is_empty() {
        let message = format!("refused: `{}` has no functions to focus", file.display());
        if json {
            println!(
                "{}",
                serde_json::json!({"status": "refused", "target": file.display().to_string(), "reason": message})
            );
        } else {
            println!("{message}");
        }
        return Ok(ExitCode::from(1));
    }
    let names: Vec<String> = audits.iter().map(|audit| audit.name.clone()).collect();
    let matched = focused_names(prompt, &names);
    let selected: Vec<&rheo_code::code_reader::FunctionAudit> = if matched.is_empty() {
        audits.iter().take(8).collect()
    } else {
        audits
            .iter()
            .filter(|audit| matched.contains(&audit.name))
            .take(4)
            .collect()
    };
    let terms = question_terms(prompt);
    let display_prompt = prompt.trim().replace(
        &file.display().to_string(),
        file.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("the file"),
    );
    let evidence_rows: Vec<(String, Vec<EvidenceLine>)> = selected
        .iter()
        .map(|audit| {
            (
                audit.name.clone(),
                function_evidence(language, &source, audit, &terms),
            )
        })
        .collect();
    if json {
        let rows: Vec<Value> = selected
            .iter()
            .map(|audit| {
                let contract =
                    rheo_code::code_reader::documented_contract(language, &source, &audit.name);
                let evidence: Vec<Value> = evidence_rows
                    .iter()
                    .find(|(name, _)| name == &audit.name)
                    .map(|(_, rows)| rows)
                    .unwrap_or(&Vec::new())
                    .iter()
                    .map(|row| {
                        serde_json::json!({
                            "line": row.line,
                            "quote": row.quote,
                            "matches": row.matches,
                        })
                    })
                    .collect();
                serde_json::json!({
                    "name": audit.name,
                    "line": audit.line,
                    "contract": contract.as_deref().map(bounded_contract),
                    "body": audit.sentence.as_ref().ok().map(|body| bounded_body(body)),
                    "explain": audit.outcome.as_ref().ok(),
                    "refusal": audit.sentence.as_ref().err(),
                    "evidence": evidence,
                })
            })
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "status": "ok",
                "target_kind": "code_file",
                "intent": format!("{intent:?}"),
                "target": file.display().to_string(),
                "language": language.name(),
                "question": display_prompt,
                "matched": matched,
                "question_terms": terms,
                "functions": rows,
            })
        );
    } else {
        println!("code focus: {}", file.display());
        println!("language: {}", language.name());
        println!("question: {display_prompt}");
        if matched.is_empty() {
            println!(
                "matched: none; showing {} of {} functions",
                selected.len(),
                audits.len()
            );
        } else {
            println!("matched: {}", matched.join(", "));
        }
        if language == rheo_code::code_reader::Language::Wgsl {
            println!(
                "note: WGSL has no contract reader; the body and mechanism are the evidence."
            );
        }
        for audit in &selected {
            println!();
            println!("  {}:{}", audit.name, audit.line);
            match rheo_code::code_reader::documented_contract(language, &source, &audit.name) {
                Some(contract) => println!("    contract: {}", bounded_contract(&contract)),
                None => println!("    contract: none stated"),
            }
            match &audit.sentence {
                Ok(body) => println!("    body: {}", bounded_body(body)),
                Err(reason) => println!("    body: refused: {reason}"),
            }
            match &audit.outcome {
                Ok(line) => println!("    explain: {line}"),
                Err(reason) => println!("    explain: refused: {reason}"),
            }
            if let Some((_, evidence)) =
                evidence_rows.iter().find(|(name, _)| name == &audit.name)
                && !evidence.is_empty()
            {
                println!("    evidence:");
                for row in evidence {
                    println!("      {}: {}", row.line, row.quote);
                }
            }
        }
        println!();
        println!(
            "focus: attested structure, not a prose answer; cited contract/source evidence is shown; a semantic claim is answered only from a contract or quoted source line, never invented."
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// `is fn X illogical?`, `is this function illogical?`. `Some(None)` names no
/// function, so the caller can ask for one. `is this file illogical?` is not
/// this question and falls through to the file audit.
fn illogical_target(prompt: &str) -> Option<Option<String>> {
    let lower = prompt.trim().to_lowercase();
    let lower = lower.trim_end_matches('?').trim();
    let rest = lower.strip_prefix("is ")?;
    let subject = rest.strip_suffix(" illogical")?.trim();
    if matches!(subject, "this function" | "the function" | "it" | "this") {
        return Some(None);
    }
    let name = subject
        .strip_prefix("fn ")
        .or_else(|| subject.strip_prefix("function "))
        .unwrap_or(subject)
        .trim();
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        && !name.chars().next().is_some_and(|ch| ch.is_ascii_digit());
    valid.then(|| Some(name.to_string()))
}

/// Whether a doc comment's leading predicate is a declared mechanism. A
/// description (`Project a trace onto effects`) refuses; a contract
/// (`returns the sum of xs`, `opens the door when …`) passes.
fn mechanism_contract(doc: &str) -> bool {
    let mut text = doc.trim();
    if let Some(rest) = text.strip_prefix('`')
        && let Some((_, tail)) = rest.split_once('`')
    {
        text = tail.trim();
    }
    let first = text.split_whitespace().next().unwrap_or("").to_lowercase();
    matches!(
        first.as_str(),
        "returns"
            | "keeps"
            | "maps"
            | "opens"
            | "closes"
            | "starts"
            | "stops"
            | "reports"
            | "turns"
            | "binds"
            | "evicts"
            | "runs"
    )
}

/// The mechanism a spec states, with the function's own label erased so a
/// contract and a body can be compared.
fn anonymous(mut spec: rheo_reason::spec::Spec) -> rheo_reason::spec::Spec {
    spec.effects.retain(|effect| effect.kind != "name");
    // A sum fold and a sum reduction are one mechanism in two spellings: the
    // loop's accumulator binding and tail are its scaffolding, not its law.
    if let Some(fold) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "fold")
        .cloned()
    {
        spec.effects = vec![rheo_reason::spec::Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "reduce",
            subject: fold.relation,
            relation: fold.object,
            object: "value".to_string(),
            span: fold.span,
        }];
        return spec;
    }
    for effect in &mut spec.effects {
        if effect.kind == "return" {
            effect.subject = "value".to_string();
        }
    }
    spec
}

fn check_contract(file: &Path, name: Option<&str>, json: bool) -> Result<ExitCode, String> {
    let Some(name) = name else {
        return Ok(emit_verdict(
            "refused",
            "refused: name the function (`is fn <name> illogical?`)",
            1,
            json,
        ));
    };
    let source = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let Some(slice) = rheo_reason::code_source::function_slice(&source, name) else {
        return Ok(emit_verdict(
            "refused",
            &format!("refused: no function `{name}` in the file"),
            1,
            json,
        ));
    };
    // A mechanism-shaped doc is the primary contract. `project_prose` is
    // permissive with prose; a description would become a bogus contract, so
    // the leading predicate decides.
    if let Some(doc) = rheo_reason::code_source::documented_contract(&source, name)
        && mechanism_contract(&doc)
    {
        let contract = match rheo_reason::spec::project_prose("contract", &doc) {
            Ok(spec) => anonymous(spec),
            Err(reason) => {
                return Ok(emit_verdict(
                    "refused",
                    &format!("refused: the contract is outside the declared mechanisms: {reason}"),
                    1,
                    json,
                ));
            }
        };
        let body = match rheo_rust::code_prose::explain_function(slice)
            .and_then(|explanation| rheo_reason::spec::project_prose("body", &explanation))
        {
            Ok(spec) => anonymous(spec),
            Err(reason) => {
                return Ok(emit_verdict(
                    "refused",
                    &format!("refused: the body is outside the declared mechanisms: {reason}"),
                    1,
                    json,
                ));
            }
        };
        let (status, message, code) = match rheo_reason::spec::compare(&contract, &body) {
            rheo_reason::spec::Verdict::Satisfies => (
                "satisfies",
                format!("yes: the body of `{name}` satisfies its documented contract."),
                0,
            ),
            rheo_reason::spec::Verdict::Violates(field) => (
                "violates",
                format!("no: the body of `{name}` violates the contract at {field}."),
                0,
            ),
            rheo_reason::spec::Verdict::Refuses(reason) => {
                ("refused", format!("refused: {reason}"), 1)
            }
        };
        return Ok(emit_verdict(status, &message, code, json));
    }
    // No mechanism doc: the function's own literal-argument tests are the
    // contract. A disagreement is the test's own witness.
    let (status, message, code) = match rheo_reason::test_contract::check(&source, name) {
        rheo_reason::test_contract::TestVerdict::Satisfies { checked, skipped } => {
            let skipped = if skipped > 0 {
                format!("; {skipped} skipped")
            } else {
                String::new()
            };
            (
                "satisfies",
                format!(
                    "yes: the body of `{name}` satisfies {checked} literal-argument test(s){skipped}."
                ),
                0,
            )
        }
        rheo_reason::test_contract::TestVerdict::Violates { call, got, want } => (
            "violates",
            format!("no: the body gives `{call} = {got}`, the test expects `{want}`."),
            0,
        ),
        rheo_reason::test_contract::TestVerdict::Refused(reason) => {
            ("refused", format!("refused: {reason}"), 1)
        }
    };
    Ok(emit_verdict(status, &message, code, json))
}

/// Print a verdict in text or JSON and return its exit code.
fn emit_verdict(status: &str, message: &str, code: u8, json: bool) -> ExitCode {
    if json {
        println!(
            "{}",
            serde_json::json!({"status": status, "message": message})
        );
    } else {
        println!("{message}");
    }
    ExitCode::from(code)
}

fn finish_code_report(
    report: &plugin_lsp::CodeCompactReport,
    kind_label: &str,
    req: &SimplifyRequest<'_>,
    status: &str,
    edit_applier: &dyn EditApplier,
) -> Result<(), String> {
    let edits = plugin_lsp::proposed_edits(report);
    let overwrite = crate::intent::wants_overwrite(req.prompt)
        || req.rest.iter().any(|arg| arg == "--overwrite");
    let apply = (overwrite
        || crate::intent::wants_apply(req.prompt)
        || req
            .rest
            .iter()
            .any(|arg| matches!(arg.as_str(), "--apply" | "--write" | "--yes" | "-y")))
        && report.compile_errors.is_empty();

    if req.json {
        let mut extra: Vec<(&str, Value)> = Vec::new();
        if !edits.is_empty() {
            extra.push(("proposed_edits", Value::from(edits.len() as u64)));
            if let Ok(preview) = plugin_lsp::preview_edits(&edits) {
                extra.push(("preview", Value::String(preview)));
            }
            if apply {
                let applied = if overwrite {
                    edit_applier.apply_in_place(&report.root, &edits)
                } else {
                    plugin_lsp::apply_edits_to_copy(&edits)
                };
                match applied {
                    Ok(paths) => {
                        extra.push((
                            "saved",
                            Value::Array(
                                paths
                                    .iter()
                                    .map(|path| Value::String(path.display().to_string()))
                                    .collect(),
                            ),
                        ));
                    }
                    Err(error) => extra.push(("apply_error", Value::String(error))),
                }
            }
        }
        emit_routed_json(&report.to_json(), status, kind_label, req.intent, extra)?;
        return Ok(());
    }

    println!("{}", report.format_text());
    if edits.is_empty() {
        println!("  no machine-applicable edits");
        return Ok(());
    }
    println!("\n--- proposed changes ---");
    println!("{}", plugin_lsp::preview_edits(&edits)?);

    if apply {
        let applied = if overwrite {
            edit_applier.apply_in_place(&report.root, &edits)?
        } else {
            plugin_lsp::apply_edits_to_copy(&edits)?
        };
        for path in applied {
            println!(
                "{}: {}",
                if overwrite { "applied" } else { "saved copy" },
                path.display()
            );
        }
        return Ok(());
    }

    if std::io::stdin().is_terminal() {
        print!("[c]opy / [n]o > ");
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        std::io::stdin()
            .read_line(&mut answer)
            .map_err(|error| error.to_string())?;
        if matches!(
            answer.trim().to_lowercase().as_str(),
            "c" | "copy" | "s" | "save" | "y" | "yes"
        ) {
            for path in plugin_lsp::apply_edits_to_copy(&edits)? {
                println!("saved copy: {}", path.display());
            }
        } else {
            println!("not saved");
        }
    } else {
        let copies: std::collections::BTreeSet<PathBuf> = edits
            .iter()
            .map(|edit| plugin_lsp::condensed_code_path(&edit.file))
            .collect();
        for path in copies {
            println!(
                "save options: copy {} (re-run with \"and save\")",
                path.display()
            );
        }
    }
    Ok(())
}

fn weed_status(parsed: &Value) -> (&'static str, u8) {
    let findings = parsed
        .get("weed")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let severe = findings.iter().any(|finding| {
        matches!(
            finding.get("kind").and_then(Value::as_str),
            Some("contradiction" | "temporal_conflict" | "dimension_error" | "overrun")
        )
    });
    if severe {
        ("contradiction", 2)
    } else if findings.is_empty() {
        ("ok", 0)
    } else {
        ("unknown", 1)
    }
}

fn emit_routed_json(
    base_json: &str,
    status: &str,
    target_kind: &str,
    intent: AskIntent,
    extra: Vec<(&str, Value)>,
) -> Result<(), String> {
    let mut val: Value =
        serde_json::from_str(base_json).map_err(|e| format!("invalid report json: {e}"))?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert("status".to_string(), Value::String(status.to_string()));
        obj.insert(
            "target_kind".to_string(),
            Value::String(target_kind.to_string()),
        );
        obj.insert("intent".to_string(), Value::String(format!("{intent:?}")));
        for (k, v) in extra {
            obj.insert(k.to_string(), v);
        }
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&val).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn refuse_code_query(
    target_kind: &str,
    target_str: &str,
    intent: AskIntent,
    json: bool,
) -> ExitCode {
    let message = format!(
        "refused: `{target_str}` is a {target_kind} (intent: {intent:?}); use a compaction or audit prompt (no prose/library fallback)"
    );
    if json {
        println!(
            "{}",
            serde_json::json!({
                "status": "refused",
                "target_kind": target_kind,
                "target": target_str,
                "intent": format!("{intent:?}"),
                "reason": message,
            })
        );
    } else {
        println!("{message}");
    }
    ExitCode::from(1)
}

/// A recognised source the reader does not read. `audit` denies this file, so
/// pointing at it would be a circle; name the verb the adapter lacks instead.
fn refuse_unread(
    file: &Path,
    adapter: rheo_code::code_reader::Adapter,
    intent: AskIntent,
    json: bool,
) -> ExitCode {
    let target = file.display().to_string();
    let message = format!(
        "refused: `{target}`: no `read` pass for {}; {}",
        adapter.name,
        adapter.capabilities()
    );
    if json {
        println!(
            "{}",
            serde_json::json!({
                "status": "refused",
                "target_kind": "code_file",
                "target": target,
                "intent": format!("{intent:?}"),
                "reason": message,
            })
        );
    } else {
        println!("{message}");
    }
    ExitCode::from(1)
}

/// Execute a routed simplify/condense or code-audit request.
/// Returns `Ok(None)` when the request belongs to the standard `ask` query path.
pub fn execute(
    req: &SimplifyRequest<'_>,
    prose_runner: &dyn ProseRunner,
    edit_applier: &dyn EditApplier,
) -> Result<Option<ExitCode>, String> {
    match &req.target {
        TargetKind::CodeWorkspace(root) => {
            let kind_label = "code_workspace";
            let target_str = root.display().to_string();
            if rheo_reason::adapter::is_construction(req.prompt) {
                return Ok(None);
            }
            if !matches!(req.intent, AskIntent::Compact | AskIntent::AuditLogic) {
                return Ok(Some(refuse_code_query(
                    kind_label,
                    &target_str,
                    req.intent,
                    req.json,
                )));
            }
            let use_lsp = req.lsp != Some("none");
            let budget = req.timeout.map(std::time::Duration::from_secs);
            let report = plugin_lsp::compact::compact_workspace_with(root, use_lsp, budget)?;
            let status = if report.compile_errors.is_empty() {
                "ok"
            } else {
                "compile_error"
            };
            finish_code_report(&report, kind_label, req, status, edit_applier)?;
            let exit = if report.compile_errors.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            };
            Ok(Some(exit))
        }
        TargetKind::CodeFile(file) => {
            let kind_label = "code_file";
            // A file the adapter recognises but cannot read is not a routing
            // question: say which verb is missing, not "use audit" when audit
            // denies the same file.
            if let Some(adapter) = rheo_code::code_reader::adapter_for(file)
                && !adapter.has(rheo_code::code_reader::Verb::Read)
            {
                return Ok(Some(refuse_unread(file, adapter, req.intent, req.json)));
            }
            if let Some(name) = explain_target(req.prompt)
                .or_else(|| req.prompts.iter().find_map(|prompt| explain_target(prompt)))
            {
                return Ok(Some(explain_function(file, &name, req.json)?));
            }
            // `is fn X illogical?` judges the documented contract against the
            // body, both projected onto the shared effect IR.
            if let Some(name) = illogical_target(req.prompt) {
                return Ok(Some(check_contract(file, name.as_deref(), req.json)?));
            }
            if rheo_reason::adapter::is_construction(req.prompt) {
                return Ok(None);
            }
            if req.intent == AskIntent::Query
                || (req.intent == AskIntent::AuditLogic
                    && req.prompt.trim_start().to_lowercase().starts_with("review ")
                    && !focus_names(file, req.prompt).is_empty())
            {
                return Ok(Some(focus_code_file(
                    file,
                    req.prompt,
                    req.json,
                    req.intent,
                )?));
            }
            let report = plugin_lsp::compact::compact_file(file)?;
            finish_code_report(&report, kind_label, req, "ok", edit_applier)?;
            Ok(Some(ExitCode::SUCCESS))
        }
        TargetKind::RhlProgram(file) => {
            if !matches!(req.intent, AskIntent::Compact | AskIntent::AuditLogic) {
                return Ok(None);
            }
            let source =
                fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
            if let Some(query) = req
                .prompts
                .iter()
                .find(|q| rheo_reason::parse_atom(q).is_ok())
            {
                let min = rheo_reason::simplify::minimal_for_query(&source, query)?;
                if req.json {
                    emit_routed_json(
                        &min.to_json().render(),
                        "ok",
                        "rhl_program",
                        req.intent,
                        vec![("file", Value::String(file.display().to_string()))],
                    )?;
                } else {
                    println!("query: {}", min.query);
                    println!(
                        "supports: {} -> {}, kept_rules: {}/{}, check: {}, irreducible: {}",
                        min.supports_before,
                        min.supports_after,
                        min.kept_rules,
                        min.total_rules,
                        min.verified,
                        min.irreducible
                    );
                    print_condensed_block("minimal .rhl", &min.core_program);
                }
                return Ok(Some(ExitCode::SUCCESS));
            }
            let report = rheo_reason::simplify::simplify_program(&source)?;
            let compacted = report.render_compacted()?;
            if req.json {
                let (saved_path, save_options) =
                    offer_or_save_condensed(file, &compacted, req.rest, true)?;
                let _ = saved_path;
                emit_routed_json(
                    &report.to_json().render(),
                    "ok",
                    "rhl_program",
                    req.intent,
                    vec![
                        ("file", Value::String(file.display().to_string())),
                        ("compacted_program", Value::String(compacted)),
                        ("save_options", save_options),
                    ],
                )?;
            } else {
                println!("{}", report.format_text());
                if req.intent == AskIntent::Compact {
                    print_condensed_block("condensed .rhl", &compacted);
                    let (saved_path, _) =
                        offer_or_save_condensed(file, &compacted, req.rest, false)?;
                    if let Some(saved) = saved_path {
                        println!("saved: {saved}");
                    }
                }
            }
            Ok(Some(ExitCode::SUCCESS))
        }
        TargetKind::ProseDocument => {
            // Prose logic questions (`is this document logical?`) belong to the
            // reader's consistency handler, which is the tested audit path.
            // Compaction is the only intent this router owns for prose.
            if req.intent != AskIntent::Compact {
                return Ok(None);
            }
            let doc_arg = flag_value(req.rest, "--document")
                .map(str::to_string)
                .or_else(|| {
                    req.positionals
                        .iter()
                        .find(|p| Path::new(p).is_file())
                        .cloned()
                })
                .or_else(|| req.prose_doc_path.clone());
            let Some(doc_path) = doc_arg else {
                return Ok(None);
            };
            let orig_path = PathBuf::from(&doc_path);
            let has_scope_flag = req.rest.iter().any(|a| {
                a == "--chapter"
                    || a == "--pages"
                    || a.starts_with("--chapter=")
                    || a.starts_with("--pages=")
            });
            let mut effective_rest: Vec<String> = req.rest.to_vec();
            if !has_scope_flag && let Some(ch) = crate::intent::extract_chapter_cue(req.prompt) {
                effective_rest.push("--chapter".to_string());
                effective_rest.push(ch);
            }
            let (code, json_out, text_out) =
                prose_runner.compact_prose(&doc_path, &effective_rest)?;
            let parsed: Value = serde_json::from_str(&json_out)
                .map_err(|e| format!("invalid rheo-read --compact json: {e}"))?;
            let sound = parsed
                .get("invariance")
                .and_then(|i| i.get("sound"))
                .and_then(|s| s.as_bool())
                .unwrap_or(false);
            let compacted_text = parsed
                .get("compacted_text")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let (weed_label, weed_exit) = weed_status(&parsed);
            // A labelled lossy condensation is the reader's reading artifact,
            // not the invariance witness. It may be previewed and saved beside
            // the source, never substituted for it.
            let lossy = req.rest.iter().any(|arg| arg == "--lossy");
            if lossy {
                if req.rest.iter().any(|arg| arg == "--overwrite") {
                    return Err(
                        "`--lossy` cannot overwrite the source; use --save-condensed for a copy"
                            .to_string(),
                    );
                }
                let condensation = parsed.get("condensation");
                let labelled =
                    condensation.and_then(|c| c.get("lossy")).and_then(Value::as_bool) == Some(true);
                let text = condensation
                    .and_then(|c| c.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if !labelled || text.is_empty() {
                    return Err(
                        "the reader returned no labelled lossy condensation; use --lossy without --core"
                            .to_string(),
                    );
                }
                let reduction = condensation
                    .and_then(|c| c.get("reduction_percent"))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                let save_requested = req
                    .rest
                    .iter()
                    .any(|arg| arg == "--save-condensed" || arg == "--out");
                let display_text = if crate::intent::wants_page_numbers(req.prompt) {
                    text.to_string()
                } else {
                    crate::intent::strip_page_markers(text)
                };
                if req.json {
                    let (_, save_options) = if save_requested {
                        offer_or_save_condensed(&orig_path, &display_text, req.rest, true)?
                    } else {
                        (None, Value::Null)
                    };
                    let mut extra = vec![
                        ("lossy", Value::Bool(true)),
                        ("reduction_percent", Value::from(reduction)),
                    ];
                    if !save_options.is_null() {
                        extra.push(("save_options", save_options));
                    }
                    emit_routed_json(&json_out, "lossy", "prose_document", req.intent, extra)?;
                } else {
                    println!(
                        "--- lossy condensation (labelled, not sound; {reduction:.1}% shorter) ---"
                    );
                    println!("{}", display_text.trim());
                    if save_requested {
                        let (saved_path, _) =
                            offer_or_save_condensed(&orig_path, &display_text, req.rest, false)?;
                        if let Some(saved) = saved_path {
                            println!("saved: {saved}");
                        }
                    } else {
                        println!(
                            "save: `rheo optimize {} --lossy --write` writes a copy",
                            orig_path.display()
                        );
                    }
                }
                return Ok(Some(ExitCode::from(code.max(weed_exit))));
            }
            // An unsound condensation is a refusal, not a successful preview:
            // a write is withheld and the exit says so. The JSON status
            // already says `refused`; the code must agree.
            let unsound = u8::from(!sound);
            if req.json {
                let (saved_path, save_options) = if sound && !compacted_text.is_empty() {
                    offer_or_save_condensed(&orig_path, compacted_text, req.rest, true)?
                } else {
                    (None, Value::Null)
                };
                let _ = saved_path;
                let status = if !sound {
                    "refused"
                } else if weed_exit == 2 {
                    weed_label
                } else {
                    "ok"
                };
                let extra = if save_options.is_null() {
                    Vec::new()
                } else {
                    vec![("save_options", save_options)]
                };
                emit_routed_json(&json_out, status, "prose_document", req.intent, extra)?;
            } else {
                let display_text = if crate::intent::wants_page_numbers(req.prompt) {
                    text_out
                } else {
                    crate::intent::strip_page_markers(&text_out)
                };
                print!("{display_text}");
                if sound && !compacted_text.is_empty() {
                    let (saved_path, _) =
                        offer_or_save_condensed(&orig_path, compacted_text, req.rest, false)?;
                    if let Some(saved) = saved_path {
                        println!("saved: {saved}");
                    }
                }
            }
            Ok(Some(ExitCode::from(code.max(weed_exit).max(unsound))))
        }
    }
}

#[cfg(test)]
mod explain_target_tests {
    use super::explain_target;

    #[test]
    fn a_qualified_name_is_an_explain_target() {
        assert_eq!(
            explain_target("explain RoomManager.connect").as_deref(),
            Some("RoomManager.connect")
        );
        assert_eq!(
            explain_target("what does Vec::insert do").as_deref(),
            Some("Vec::insert")
        );
        assert_eq!(
            explain_target("explain connect").as_deref(),
            Some("connect")
        );
    }

    #[test]
    fn a_sentence_is_not_an_explain_target() {
        assert_eq!(explain_target("explain how the cache works"), None);
        assert_eq!(explain_target("explain ."), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct NoProse;

    impl ProseRunner for NoProse {
        fn compact_prose(&self, _: &str, _: &[String]) -> Result<(u8, String, String), String> {
            Err("no prose".to_string())
        }
    }

    #[test]
    fn execute_simplifies_an_rhl_program() {
        let dir = std::env::temp_dir().join(format!("rheo-execute-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("program.rhl");
        fs::write(
            &path,
            "sort item.\npred p(item).\nfact @src(\"a\") p(a).\nrule @src(\"r\") p(?x) :- p(?x).\n",
        )
        .unwrap();
        let request = SimplifyRequest {
            target: TargetKind::RhlProgram(path),
            intent: AskIntent::Compact,
            prompt: "compact",
            prompts: &[],
            positionals: &[],
            rest: &[],
            lsp: None,
            json: true,
            timeout: None,
            prose_doc_path: None,
        };
        let code = execute(&request, &NoProse, &NoEditApplier).expect("execute");
        assert_eq!(code, Some(ExitCode::SUCCESS));
        let _ = fs::remove_dir_all(&dir);
    }
}
