//! Phase 10.5: the `ask` spec route — the shared changelog and accept grammar.

use crate::proposal::changelog;
use crate::route;
use rheo_code::proposal::{Accept, Change, ChangeSet, Kind, Oracle};
use rheo_effect::request::{SpecAction, SpecRequest, SpecResolution, SpecSource};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Whether the prompt is (or ends with, after joined positional document
/// tokens) a definition question or a profile-match question (which
/// diseases a described profile most likely indicates). `parse_common`
/// concatenates positionals, so `ask <doc> "what is the treatment for
/// migraine?"` arrives as one string whose cue sits mid-prompt; neither
/// shape names a spec document, so the spec route stands down for both.
fn is_definition_prompt(prompt: &str) -> bool {
    // A reader question is the reader's, not a spec prompt. The frame is a
    // wh-word that asks about a *term* (`who is Pablo?`), not a question mark:
    // `Does the code match whitepaper?` is the spec changelog's own yes/no
    // prompt, and a blanket `?` rule stood it down so the CLI refused where
    // the service previewed.
    let head = prompt
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .trim_matches(|ch: char| !ch.is_alphanumeric())
        .to_ascii_lowercase();
    if matches!(
        head.as_str(),
        "who" | "whom" | "whose" | "where" | "when" | "why" | "how"
    ) {
        return true;
    }
    if rheo_read::query::definition_question(prompt).is_some()
        || rheo_read::query::is_profile_match_question(prompt)
    {
        return true;
    }
    let lower = prompt.to_ascii_lowercase();
    [" what is ", " what are ", " define "]
        .iter()
        .filter_map(|marker| lower.find(marker).map(|at| at + 1))
        .any(|start| rheo_read::query::definition_question(&prompt[start..]).is_some())
}

pub(crate) fn maybe_spec(args: &[String]) -> Result<Option<ExitCode>, String> {
    let yes = args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--yes" | "-y" | "--write"));
    let filtered: Vec<String> = args
        .iter()
        .filter(|arg| !matches!(arg.as_str(), "--yes" | "-y" | "--write"))
        .cloned()
        .collect();
    let Some(common) = route::parse_common(&filtered)? else {
        return Ok(None);
    };
    // A literal named-file action owns its payload. Scanning the payload for
    // spec cues (`match `, `for `, `using `) would turn Rust code into a
    // missing-document refusal before the action planner sees it.
    if plugin_bash::writes_named_file(&common.prompt) {
        return Ok(None);
    }
    // An authoring/action sentence (`create a CLI that searches a file for a
    // query`) belongs to the action planner; a stray `for a ...` is not a
    // spec-document name.
    if plugin_bash::recognizes(&common.prompt) || rheo_build::recognizes(&common.prompt) {
        return Ok(None);
    }
    // `build <sentence> into <dir>` is the program builder's, not a spec
    // prompt: its trailing directory is a target, never a spec root.
    // The same holds for `update|change|modify function …`, which the
    // guarded update path owns.
    let lowered = common.prompt.trim().to_lowercase();
    // A prompt-only logic riddle is an inquiry, not a specification request:
    // its `that` clauses are propositions, never document names.
    if rheo_reason::logic_question::parse_logic_question(&common.prompt).is_some()
        || rheo_reason::inquiry::parse_choice_question(&common.prompt).is_some()
    {
        return Ok(None);
    }
    if lowered.starts_with("build ")
        || [
            "update function ",
            "change function ",
            "modify function ",
            "update the function ",
            "change the function ",
            "modify the function ",
        ]
        .iter()
        .any(|prefix| lowered.starts_with(prefix))
    {
        return Ok(None);
    }
    // A definition question is the reader's, not a spec prompt:
    // `what is the treatment for migraine?` names a term, not a document,
    // and must not be refused as a missing spec root. The prompt may begin
    // with a document token (`ask book.txt "Who is Pablo?"`); the frame is
    // read from the question, not from the path.
    let question = common
        .positionals
        .first()
        .and_then(|first| common.prompt.strip_prefix(first.as_str()))
        .map(str::trim_start)
        .unwrap_or(&common.prompt);
    if is_definition_prompt(question) {
        return Ok(None);
    }
    // A code source plus a free-form question is the code route's. Only a
    // spec cue (`using …`, `match …`, generate/update/delete) makes the same
    // prompt a spec request; a question like "does X have an edge case?" must
    // not be refused as a missing document named `a`.
    let code_source = filtered.iter().any(|arg| {
        let path = Path::new(arg);
        path.is_file() && rheo_code::code_reader::is_code_path(path)
    });
    if code_source {
        let lower = question.to_lowercase();
        let spec_cue = [
            "using ",
            "spec",
            "whitepaper",
            "match",
            "generate",
            "make ",
            "write ",
            "create ",
            "update ",
            "delete ",
        ]
        .iter()
        .any(|cue| lower.contains(cue));
        if !spec_cue {
            return Ok(None);
        }
    }
    // A prompt the file planner detects (replace/remove/move/rename over a
    // named file) is the planner's: its quoted body may itself carry `in`
    // clauses that look like document mentions to the spec resolver.
    if plugin_lsp::detects(&common.prompt) {
        return Ok(None);
    }
    // A code verb over a named file (`explain stats.go:top`) is the code
    // path's, not a spec prompt: the file token is an artifact, never a
    // spec root to refuse on.
    let lower = common.prompt.trim().to_lowercase();
    let code_verb = ["explain ", "audit ", "check ", "optimize ", "simplify "]
        .iter()
        .any(|verb| lower.starts_with(verb));
    if code_verb
        && common.prompt.split_whitespace().any(|token| {
            let token =
                token.trim_matches(|c: char| matches!(c, '"' | '\'' | '(' | ')' | ',' | ';'));
            let path_part = token.split(':').next().unwrap_or(token);
            Path::new(path_part).is_file()
        })
    {
        return Ok(None);
    }
    let root = common.root.clone().unwrap_or_else(|| PathBuf::from("."));
    let request = match rheo_effect::request::resolve_spec(&common.prompt, &root) {
        SpecResolution::Resolved(request) => request,
        SpecResolution::Clarify { candidates, why } => {
            print_clarify(&common.json, &root, &candidates, &why)?;
            return Ok(Some(ExitCode::from(2)));
        }
        SpecResolution::Refused { code, why, next } => {
            print_refused(&common.json, &root, code, &why, &next)?;
            return Ok(Some(ExitCode::from(2)));
        }
    };
    let SpecSource::Document(_) = &request.spec else {
        // A prompt-only specification is the existing construction path.
        return Ok(None);
    };
    let report = changelog(&root);
    let rows: Vec<Change> = report
        .changes
        .changes
        .into_iter()
        .filter(|change| match request.action {
            SpecAction::Delete => change.kind == Kind::Delete,
            SpecAction::Generate => change.kind == Kind::Generate,
            SpecAction::UpdateSpec => change.kind == Kind::Update,
            SpecAction::Suggest | SpecAction::Match => true,
        })
        .collect();
    let set = ChangeSet::new(rows);
    let (delete, update, generate) = counts(&set);
    let accept = if yes {
        Accept::All
    } else {
        Accept::parse(&common.prompt, args)
    };
    let frozen = frozen_paths(&root, &common.frozen);
    let outcome = if matches!(accept, Accept::Preview) {
        None
    } else {
        Some(match set.select(&accept) {
            Ok(selected) => {
                let rows = selected.into_iter().cloned().collect::<Vec<_>>();
                let plan = crate::plan::ChangePlan::new(rows);
                let expected = plan.plan_hash.clone();
                crate::plan::apply(&plan, &root, None, Some(&expected), &frozen, |change| {
                    run_oracle(&root, change)
                })
                .map(|applied| rheo_code::proposal::Applied {
                    changes: applied.rows,
                    files: applied.files,
                })
            }
            Err(error) => Err(error),
        })
    };
    print_report(
        &common.json,
        &request,
        &root,
        &set,
        &report.refused,
        (delete, update, generate),
        &outcome,
    )?;
    Ok(Some(ExitCode::SUCCESS))
}

fn counts(set: &ChangeSet) -> (usize, usize, usize) {
    let mut delete = 0;
    let mut update = 0;
    let mut generate = 0;
    for change in &set.changes {
        match change.kind {
            Kind::Delete => delete += 1,
            Kind::Update => update += 1,
            Kind::Generate => generate += 1,
        }
    }
    (delete, update, generate)
}

fn frozen_paths(root: &Path, cli: &[PathBuf]) -> BTreeSet<PathBuf> {
    let mut frozen: BTreeSet<PathBuf> = cli.iter().cloned().collect();
    if let Ok(Some(policy)) = crate::policy::Policy::load(root) {
        frozen.extend(policy.frozen.iter().map(PathBuf::from));
    }
    frozen
}

/// The declared checker: a shell command in the project root, or a named
/// refusal for a postcondition with no runner. The applier reverts on error.
fn run_oracle(root: &Path, change: &Change) -> Result<(), String> {
    match &change.oracle {
        Oracle::Command(command) => {
            let status = std::process::Command::new("sh")
                .arg("-c")
                .arg(command)
                .current_dir(root)
                .status()
                .map_err(|error| format!("`{command}`: {error}"))?;
            if status.success() {
                Ok(())
            } else {
                Err(format!("`{command}` failed"))
            }
        }
        Oracle::Postcondition { old, new } => {
            Err(format!("postcondition old={old} new={new} has no runner"))
        }
        Oracle::Refused(reason) => Err(reason.clone()),
    }
}

fn print_report(
    json: &bool,
    request: &SpecRequest,
    root: &Path,
    set: &ChangeSet,
    refused: &[String],
    counts: (usize, usize, usize),
    outcome: &Option<Result<rheo_code::proposal::Applied, rheo_code::transform::Refusal>>,
) -> Result<(), String> {
    let status = match outcome {
        None => "preview",
        Some(Ok(_)) => "applied",
        Some(Err(_)) => "refused",
    };
    if *json {
        let rows: Vec<serde_json::Value> = set
            .changes
            .iter()
            .enumerate()
            .map(|(index, change)| {
                serde_json::json!({
                    "index": index + 1,
                    "id": change.id,
                    "kind": change.kind.label(),
                    "spec": citation_json(&change.spec),
                    "code": citation_json(&change.code),
                    "diff": change.diff,
                    "oracle": change.oracle.label(),
                })
            })
            .collect();
        let mut object = serde_json::json!({
            "status": status,
            "spec": spec_json(&request.spec),
            "root": root.display().to_string(),
            "action": action_label(request.action),
            "proposals": {
                "delete": counts.0,
                "update": counts.1,
                "generate": counts.2,
                "refused": refused,
                "rows": rows,
            },
        });
        match outcome {
            Some(Ok(applied)) => {
                object["applied"] = serde_json::json!({
                    "changes": applied.changes,
                    "files": applied.files.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
                });
            }
            Some(Err(error)) => {
                object["refusal"] = serde_json::json!({
                    "code": error.code,
                    "detail": error.detail,
                });
            }
            None => {}
        }
        crate::json_out::print(object, root)?;
        return Ok(());
    }
    println!("spec: {}", spec_text(&request.spec));
    println!("root: {}", root.display());
    println!("action: {}", action_label(request.action));
    println!(
        "proposals: {} delete, {} update, {} generate",
        counts.0, counts.1, counts.2
    );
    for (index, change) in set.changes.iter().take(5).enumerate() {
        let short_id = &change.id[..change.id.len().min(8)];
        println!(
            "  {}. [{}] {}: {} -> {} ({})",
            index + 1,
            short_id,
            change.kind.label(),
            change.spec.sentence,
            change.code.sentence,
            change.oracle.label()
        );
        if !change.diff.is_empty() {
            for line in change.diff.lines() {
                println!("     {line}");
            }
        }
    }
    if set.changes.len() > 5 {
        println!("  (+{} more)", set.changes.len() - 5);
    }
    for refusal in refused.iter().take(5) {
        println!("  refused: {refusal}");
    }
    match outcome {
        None if set.changes.is_empty() => println!("status: clean (no changes to apply)"),
        None => println!(
            "preview: say `accept 1`, `accept 1,3`, `accept all`, `and save`, or use `--yes`"
        ),
        Some(Ok(applied)) => {
            println!("applied: {} change(s)", applied.changes.len());
            for file in &applied.files {
                println!("  wrote: {}", file.display());
            }
        }
        Some(Err(error)) => println!("refused: {}: {}", error.code, error.detail),
    }
    Ok(())
}

fn print_clarify(
    json: &bool,
    root: &Path,
    candidates: &[PathBuf],
    why: &str,
) -> Result<(), String> {
    if *json {
        crate::json_out::print(
            serde_json::json!({
                "status": "clarify",
                "root": root.display().to_string(),
                "why": why,
                "candidates": candidates.iter().map(|path| path.display().to_string()).collect::<Vec<_>>(),
            }),
            root,
        )?;
    } else {
        println!("clarify: {why}");
        for path in candidates {
            println!("  {}", path.display());
        }
    }
    Ok(())
}

fn print_refused(
    json: &bool,
    root: &Path,
    code: &str,
    why: &str,
    next: &str,
) -> Result<(), String> {
    if *json {
        crate::json_out::print(
            serde_json::json!({
                "status": "refused",
                "root": root.display().to_string(),
                "reason_code": code,
                "reason": why,
                "next": next,
            }),
            root,
        )?;
    } else {
        println!("refused: {code}: {why}");
        println!("next: {next}");
    }
    Ok(())
}

fn spec_text(spec: &SpecSource) -> String {
    match spec {
        SpecSource::Document(path) => path.display().to_string(),
        SpecSource::Prompt(text) => format!("prompt: {text}"),
    }
}

fn spec_json(spec: &SpecSource) -> serde_json::Value {
    match spec {
        SpecSource::Document(path) => serde_json::json!({
            "kind": "document",
            "path": path.display().to_string(),
        }),
        SpecSource::Prompt(text) => serde_json::json!({
            "kind": "prompt",
            "text": text,
        }),
    }
}

fn action_label(action: SpecAction) -> &'static str {
    match action {
        SpecAction::Suggest => "suggest",
        SpecAction::Match => "match",
        SpecAction::Delete => "delete",
        SpecAction::Generate => "generate",
        SpecAction::UpdateSpec => "update_spec",
    }
}

fn citation_json(citation: &rheo_code::proposal::Citation) -> serde_json::Value {
    serde_json::json!({
        "file": citation.file.display().to_string(),
        "line": citation.line,
        "sentence": citation.sentence,
    })
}
