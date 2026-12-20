//! Reproduction-first repair.
//!
//! The loop requires a failing reproduction. Candidates come from LSP
//! diagnostics with `textDocument/codeAction`; when rust-analyzer is
//! unavailable, Rust compiler suggestions (`cargo check --message-format=json`)
//! are used instead. Then SARIF 2.1.0 fixes, then one attested Go repair (a
//! handler reads `r.Form` without `ParseForm`). Each candidate is applied, the
//! same reproduction must pass, and the original file is restored on failure.
//! A plan ID and an undo backup are created.

use plugin_api::SandboxPolicy;
use plugin_lsp::{Position, Range, Session};
use rheo_reason::evidence::Witness;
use rheo_reason::json::Json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

struct Request {
    root: PathBuf,
    repro: String,
    session: Option<String>,
    symptom: Option<String>,
    json: bool,
    sandbox: SandboxPolicy,
    lsp: Option<String>,
    sarif: Option<String>,
    trace: Option<PathBuf>,
    frozen: Vec<PathBuf>,
    timeout: Option<u64>,
    min_free_mb: Option<u64>,
}

struct Patch {
    path: PathBuf,
    line: usize,
    insertion: String,
}

fn record_fix_outcome(
    repro: &str,
    status: &str,
    witness: &str,
    plan_id: Option<&str>,
    artifacts: Vec<String>,
    steps: Vec<String>,
) {
    let mut draft = rheo_host::outcome::OutcomeDraft::new("fix", repro, status, witness)
        .with_artifacts(artifacts)
        .with_steps(steps);
    if let Some(plan_id) = plan_id {
        draft = draft.with_plan_digest(plan_id);
    }
    let model_dir = rheo_host::model::model_dir(None).ok();
    let _ = rheo_host::outcome::record_outcome(model_dir.as_deref(), draft);
}

pub(crate) fn fix_command(args: &[String]) -> Result<ExitCode, String> {
    let request = parse(args)?;
    let root = request
        .root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", request.root.display()))?;
    let session = crate::undo::session_id(request.session.as_deref());
    if let Some(budget) = request.min_free_mb {
        let free = free_mb(&root)?;
        if free < budget {
            return Err(format!(
                "refused: disk budget: {free} MB free is below the {budget} MB floor"
            ));
        }
    }

    let first = run(&root, &request)?;
    if first.status.success() {
        return Err("refused: reproduction is already green; nothing to fix".to_string());
    }
    let first_output = output_text(&first);

    let red_stdout = String::from_utf8_lossy(&first.stdout);
    let red_stderr = String::from_utf8_lossy(&first.stderr);
    let mut attempts = 0usize;
    for &source in SOURCE_ORDER {
        let candidates = match source {
            Source::Lsp => lsp_candidates(&root, &request, &first_output)?,
            Source::Sarif => match sarif_text(&root, &request, &red_stdout, &red_stderr)? {
                Some(log) => sarif_candidates(&root, &log),
                None => Vec::new(),
            },
            Source::Dependency => dependency_candidate(&root, &first_output)?
                .into_iter()
                .collect(),
            Source::Planner => {
                if let Some(code) = try_planner(&root, &request, &session)? {
                    return Ok(code);
                }
                Vec::new()
            }
            Source::Attested => attested_candidates(&root)?,
        };
        for candidate in candidates {
            attempts += 1;
            let success = try_candidate(&root, &request, &session, &candidate, attempts)?;
            if let Some(path) = &request.trace {
                trace_candidate(path, &root, &candidate, attempts, success.is_some())?;
            }
            if let Some(success) = success {
                return finish_repair(&request, &root, &session, &success, &first);
            }
            record_fix_outcome(
                &request.repro,
                "restored",
                &format!(
                    "fix_candidate:{}:{}:attempt={attempts}:red={}",
                    candidate.source,
                    candidate.title,
                    crate::repair_ledger::digest_output(&first)
                ),
                None,
                candidate
                    .edits()
                    .iter()
                    .map(|edit| edit.path.display().to_string())
                    .collect(),
                vec![
                    format!("source:{}", candidate.source),
                    format!("action:{}", candidate.title),
                ],
            );
        }
    }

    record_fix_outcome(
        &request.repro,
        "unknown",
        &format!(
            "fix_no_attested:{}",
            crate::repair_ledger::digest_output(&first)
        ),
        None,
        Vec::new(),
        vec!["reason:no_attested_answer".to_string()],
    );
    if request.json {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("unknown")),
                ("outcome", Json::string("unknown")),
                ("reason_code", Json::string("no_attested_answer")),
                (
                    "reason",
                    Json::string("no attested repair for this failure")
                ),
                ("repro", Json::string(&request.repro)),
                ("output", Json::string(&first_output)),
                (
                    "next",
                    Json::string("name a function with a failing covering test")
                ),
            ])
            .render()
        );
    } else {
        println!("repro: {} (failed)", request.repro);
        println!("{first_output}");
        println!("unknown: no attested repair for this failure");
    }
    Ok(ExitCode::from(1))
}

fn attested_candidates(root: &Path) -> Result<Vec<Candidate>, String> {
    let Some(patch) = find_parse_form(root)? else {
        return Ok(Vec::new());
    };
    let edit = plugin_api::TextEdit {
        range: plugin_api::Range {
            start: plugin_api::Position {
                line: patch.line as u32,
                character: 0,
            },
            end: plugin_api::Position {
                line: patch.line as u32,
                character: 0,
            },
        },
        new_text: patch.insertion.clone(),
    };
    let edits = vec![plugin_api::FileEdit {
        path: root.join(&patch.path),
        edits: vec![edit],
        previews: Vec::new(),
    }];
    Ok(vec![Candidate::from_edits(
        "attested repair",
        "insert `_ = r.ParseForm()`",
        edits,
    )])
}

fn finish_repair(
    request: &Request,
    root: &Path,
    session: &str,
    success: &RepairSuccess,
    red: &std::process::Output,
) -> Result<ExitCode, String> {
    let red_digest = crate::repair_ledger::digest_output(red);
    let mut frozen = Vec::new();
    for path in &request.frozen {
        let full = if path.is_absolute() {
            path.clone()
        } else {
            root.join(path)
        };
        let digest = crate::repair_ledger::digest_file(&full)
            .map_err(|error| format!("frozen `{}`: {error}", full.display()))?;
        frozen.push((full.clone(), digest));
    }
    let live = match (&success.mutant_killed, &success.mutant_digest) {
        (Some(killed), Some(digest)) => Witness::LiveTest {
            red_before: true,
            red_digest: red_digest.clone(),
            mutant_killed: *killed,
            mutant_digest: digest.clone(),
        },
        _ => Witness::Unknown {
            reason: "no reversible edit (command candidate)".to_string(),
        },
    };
    let ledger = crate::repair_ledger::check(&crate::repair_ledger::RepairFacts {
        repro: &request.repro,
        session,
        plan_id: &success.plan_id,
        source: &success.source,
        action: &success.action,
        file: &success.file,
        line: success.line,
        red_digest: &red_digest,
        green_digest: &success.green_digest,
        edit_digest: &success.edit_digest,
        frozen: &frozen,
        live: &live,
    })?;
    let certificate = crate::ledger_io::write(root, &success.plan_id, &ledger)?;
    record_fix_outcome(
        &request.repro,
        "verified",
        &format!("fix_ledger:{}", ledger.claim.key()),
        Some(&success.plan_id),
        vec![success.file.display().to_string()],
        vec![
            format!("source:{}", success.source),
            format!("action:{}", success.action),
            format!("repair_live:{}", success.mutant_killed.is_some()),
        ],
    );
    print_repair_success(request, root, session, success, &certificate);
    Ok(ExitCode::SUCCESS)
}

fn try_planner(root: &Path, request: &Request, session: &str) -> Result<Option<ExitCode>, String> {
    let mode = request.lsp.as_deref().unwrap_or("auto");
    if mode == "none" {
        return Ok(None);
    }
    let project = crate::project::discover(root);

    let compiler = project
        .filter(|profile| profile.name == "cargo")
        .and_then(|profile| profile.check.zip(profile.diagnostics))
        .filter(|_| !matches!(mode, "go" | "typescript"))
        .filter(|_| request.repro.contains("cargo"));

    let (search_repro, suite, provider): (
        String,
        Option<String>,
        Box<dyn rheo_repair::provider::Provider>,
    ) = if let Some((check, diagnostics)) = compiler {
        let suite = if request.repro.trim() == check {
            None
        } else {
            Some(request.repro.clone())
        };
        (
            check.to_string(),
            suite,
            Box::new(rheo_repair::provider::CompilerProvider {
                command: diagnostics.to_string(),
                sandbox: request.sandbox,
            }),
        )
    } else {
        let lsp_profile = match mode {
            "go" => plugin_lsp::GO,
            "typescript" => plugin_lsp::TYPESCRIPT,
            "rust" => plugin_lsp::RUST,
            _ => plugin_lsp::detect(root),
        };
        if project.is_some_and(|profile| profile.name == "make") {
            return Ok(None);
        }
        if project.is_some_and(|profile| profile.name == "cargo") && lsp_profile.name != "rust" {
            return Ok(None);
        }
        if project.is_some_and(|profile| profile.name == "node") && lsp_profile.name != "typescript"
        {
            return Ok(None);
        }
        (
            request.repro.clone(),
            None,
            Box::new(rheo_repair::provider::LspProvider::new(root, lsp_profile)?),
        )
    };

    let scratch_id = crate::undo::plan_id();
    let backup = crate::undo::Backup::capture_tree(root, session, &scratch_id)?;
    let planner_request = rheo_repair::planner::Request {
        root,
        repro: &search_repro,
        suite: suite.as_deref(),
        provider: provider.as_ref(),
        sandbox: request.sandbox,
        frozen: &request.frozen,
        max_depth: 6,
    };
    let (plan, attempts) = match rheo_repair::planner::search_with_attempts(&planner_request) {
        Ok(result) => result,
        Err(error) => {
            backup.restore(root)?;
            backup.discard();
            eprintln!("fix: multi-step planner: {error}");
            return Ok(None);
        }
    };
    for attempt in attempts.iter().filter(|attempt| !attempt.green) {
        record_fix_outcome(
            &request.repro,
            "restored",
            &format!(
                "fix_candidate:{}:{}:planner:red={}",
                attempt.action.source, attempt.action.diagnostic, attempt.digest
            ),
            None,
            attempt
                .action
                .edits
                .iter()
                .map(|edit| edit.path.display().to_string())
                .collect(),
            vec![
                format!("source:{}", attempt.action.source),
                format!("action:{}", attempt.action.diagnostic),
            ],
        );
    }
    match plan {
        Some(plan) => {
            // The search leaves the green tree in place. Revert to the
            // pre-search snapshot and commit the same result through one
            // ChangePlan row per changed file, with the reproduction as the
            // declarative witness and the plan's own undo receipt.
            let mut relatives = BTreeSet::new();
            for action in &plan.steps {
                for edit in &action.edits {
                    let (_, relative) = crate::plan::location(root, &edit.path)?;
                    relatives.insert(relative);
                }
            }
            let mut changed: Vec<(PathBuf, Option<String>, Option<String>)> = Vec::new();
            for relative in &relatives {
                let full = root.join(relative);
                let after = fs::read_to_string(&full).ok();
                changed.push((relative.clone(), None, after));
            }
            backup.restore(root)?;
            backup.discard();
            for (relative, before, _) in &mut changed {
                let full = root.join(&relative);
                *before = fs::read_to_string(&full).ok();
            }
            let mut rows = Vec::new();
            let mut paths = Vec::new();
            for (relative, before, after) in changed {
                if before == after || after.is_none() {
                    continue;
                }
                let (line, source, title) = plan
                    .steps
                    .iter()
                    .find(|step| {
                        step.edits.iter().any(|edit| {
                            edit.path.ends_with(&relative) || relative.ends_with(&edit.path)
                        })
                    })
                    .map(|step| (step.line + 1, step.source.clone(), step.diagnostic.clone()))
                    .unwrap_or((
                        1,
                        "multi-step repair plan".to_string(),
                        "repair".to_string(),
                    ));
                let before = before.unwrap_or_default();
                let after = after.unwrap_or_default();
                let diff = rheo_host::docdrift::unified_diff(&relative, &before, &after);
                rows.push(
                    rheo_code::proposal::Change::new(
                        rheo_code::proposal::Kind::Update,
                        rheo_code::proposal::Citation::new(relative.clone(), line, source),
                        rheo_code::proposal::Citation::new(relative.clone(), line, title),
                        diff,
                        rheo_code::proposal::ProposalBasis::Observed,
                        Default::default(),
                        rheo_code::proposal::Oracle::Command(request.repro.clone()),
                    )
                    .with_files(vec![rheo_code::proposal::FileChange {
                        path: relative.clone(),
                        before: Some(before),
                        after: Some(after),
                    }]),
                );
                paths.push(relative.display().to_string());
            }
            if rows.is_empty() {
                return Ok(None);
            }
            let change_plan = crate::plan::ChangePlan::new(rows);
            let expected = change_plan.plan_hash.clone();
            let command = match suite.as_deref() {
                Some(suite) => format!("{search_repro} && {suite}"),
                None => search_repro.clone(),
            };
            let mut spec = rheo_host::witness::OracleSpec::shell(
                "repair-plan",
                "project",
                command,
                paths,
                rheo_host::witness::BaselinePolicy::Strict,
                rheo_host::witness::RedRequirement::MustFail,
            );
            if let Some(seconds) = request.timeout {
                spec = spec.with_timeout_ms(seconds.saturating_mul(1000).saturating_add(5000));
            }
            let applied = match crate::plan::apply_with_witness(
                &change_plan,
                root,
                Some(session),
                Some(&expected),
                &BTreeSet::new(),
                &spec,
                Some(&[]),
            ) {
                Ok(applied) => applied,
                Err(refusal) => {
                    eprintln!(
                        "fix: multi-step planner: {}: {}",
                        refusal.code, refusal.detail
                    );
                    return Ok(None);
                }
            };
            let certificate = crate::ledger_io::write(root, &applied.plan_id, &plan.ledger)?;
            record_fix_outcome(
                &request.repro,
                "verified",
                &format!("repair_ledger:{}", plan.ledger.claim.key()),
                Some(&applied.plan_id),
                plan.steps
                    .iter()
                    .flat_map(|step| step.edits.iter())
                    .map(|edit| edit.path.display().to_string())
                    .collect(),
                plan.steps
                    .iter()
                    .map(|step| format!("source:{}:{}", step.source, step.diagnostic))
                    .collect(),
            );
            print_plan_success(
                request,
                root,
                session,
                &applied.plan_id,
                &plan,
                &certificate,
                &applied.receipt,
            );
            Ok(Some(ExitCode::SUCCESS))
        }
        None => {
            backup.restore(root)?;
            backup.discard();
            Ok(None)
        }
    }
}

fn print_plan_success(
    request: &Request,
    root: &Path,
    session: &str,
    plan_id: &str,
    plan: &rheo_repair::planner::Plan,
    certificate: &Path,
    receipt: &Path,
) {
    if request.json {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("answer")),
                ("plan_id", Json::string(plan_id)),
                ("session", Json::string(session)),
                ("repro", Json::string(&request.repro)),
                ("source", Json::string("multi-step repair plan")),
                (
                    "live",
                    Json::string("unknown (multi-step plan; no reversible single edit)")
                ),
                (
                    "steps",
                    Json::array(
                        plan.steps
                            .iter()
                            .map(|step| Json::string(step.diagnostic.clone()))
                            .collect()
                    )
                ),
                ("ledger", Json::string(plan.ledger.claim.key())),
                (
                    "certificate",
                    Json::string(certificate.display().to_string())
                ),
                ("receipt", Json::string(receipt.display().to_string())),
                ("verified", Json::bool(true)),
            ])
            .render()
        );
    } else {
        println!("repro: {} (failed before)", request.repro);
        println!("source: multi-step repair plan");
        for (index, step) in plan.steps.iter().enumerate() {
            println!(
                "  {}. {}  [{}:{}]",
                index + 1,
                step.diagnostic,
                step.file.display(),
                step.line + 1
            );
        }
        println!("plan: {plan_id} (session {session})");
        println!("ledger: {}", plan.ledger.claim.key());
        println!("certificate: {}", certificate.display());
        println!("receipt: {}", receipt.display());
        println!("repro: {} (passes after)", request.repro);
        println!("live: unknown (multi-step plan; no reversible single edit)");
        println!(
            "undo: rheo undo --session {session} --root {}",
            root.display()
        );
        if let Some(symptom) = &request.symptom {
            println!("symptom: {symptom}");
        }
    }
}

struct RepairSuccess {
    plan_id: String,
    source: String,
    action: String,
    attempts: usize,
    file: PathBuf,
    line: usize,
    green_digest: String,
    edit_digest: String,
    mutant_killed: Option<bool>,
    mutant_digest: Option<String>,
}

fn live_summary(success: &RepairSuccess) -> &'static str {
    match success.mutant_killed {
        Some(true) => "live: red before; mutant killed",
        Some(false) => "live: red before; mutant NOT killed (weak test)",
        None => "live: unknown (no reversible edit)",
    }
}

fn print_repair_success(
    request: &Request,
    root: &Path,
    session: &str,
    success: &RepairSuccess,
    certificate: &Path,
) {
    let live = live_summary(success);
    if request.json {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("answer")),
                ("outcome", Json::string("answered")),
                ("reason_code", Json::string("answered")),
                ("plan_id", Json::string(&success.plan_id)),
                ("session", Json::string(session)),
                ("repro", Json::string(&request.repro)),
                ("source", Json::string(&success.source)),
                ("action", Json::string(&success.action)),
                ("live", Json::string(live)),
                (
                    "mutant_killed",
                    success.mutant_killed.map_or(Json::Null, Json::bool)
                ),
                ("file", Json::string(success.file.display().to_string())),
                ("line", Json::number(success.line + 1)),
                ("attempts", Json::number(success.attempts)),
                ("timeout", request.timeout.map_or(Json::Null, Json::number)),
                ("verified", Json::bool(true)),
                ("frozen", Json::number(request.frozen.len())),
                (
                    "ledger",
                    Json::string(format!("recoverable({})", success.plan_id))
                ),
                (
                    "certificate",
                    Json::string(certificate.display().to_string())
                ),
            ])
            .render()
        );
    } else {
        println!("repro: {} (failed before)", request.repro);
        println!("outcome: answered");
        println!("source: {}", success.source);
        println!("action: {}", success.action);
        println!("patch: {}:{}", success.file.display(), success.line + 1);
        println!("plan: {} (session {session})", success.plan_id);
        println!("ledger: recoverable({})", success.plan_id);
        println!("certificate: {}", certificate.display());
        println!("repro: {} (passes after)", request.repro);
        println!("{live}");
        if !request.frozen.is_empty() {
            println!("frozen: {}", request.frozen.len());
            for path in &request.frozen {
                println!("  {}", path.display());
            }
        }
        println!(
            "undo: rheo undo --session {session} --root {}",
            root.display()
        );
        if let Some(symptom) = &request.symptom {
            println!("symptom: {symptom}");
        }
    }
}

fn lsp_candidates(
    root: &Path,
    request: &Request,
    red_output: &str,
) -> Result<Vec<Candidate>, String> {
    let mode = request.lsp.as_deref().unwrap_or("auto");
    if mode == "none" {
        return if root.join("Cargo.toml").is_file() {
            compiler_candidates(root, request)
        } else {
            Ok(Vec::new())
        };
    }
    let profile = match mode {
        "rust" => plugin_lsp::RUST,
        "go" => plugin_lsp::GO,
        "python" => plugin_lsp::PYTHON,
        "typescript" => plugin_lsp::TYPESCRIPT,
        "auto" => plugin_lsp::detect(root),
        other => return Err(format!("unknown --lsp mode `{other}`")),
    };
    let mut lsp = match Session::open_with(root, profile) {
        Ok(session) => session,
        Err(error) => {
            eprintln!("fix: LSP unavailable: {error}");
            if profile.name == "rust" {
                return compiler_candidates(root, request);
            }
            return Ok(Vec::new());
        }
    };
    let mut files = Vec::new();
    walk(root, &mut files)?;
    files.retain(|path| {
        path.extension()
            .is_some_and(|ext| ext == &profile.extension[1..])
    });
    files.sort();
    let mentioned: Vec<PathBuf> = files
        .iter()
        .filter(|path| {
            red_output.contains(&path.display().to_string())
                || path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| red_output.contains(name))
        })
        .cloned()
        .collect();
    if !mentioned.is_empty() {
        files = mentioned;
    } else {
        files.truncate(32);
    }
    let reported = output_diagnostics(root, red_output, &profile.extension[1..]);
    let mut candidates = Vec::new();
    for file in files {
        let diagnostics = match lsp.diagnostics(&file) {
            Ok(diagnostics) => diagnostics,
            Err(error) => {
                eprintln!("fix: LSP diagnostics unavailable: {error}");
                break;
            }
        };
        let mut diagnostics = diagnostics;
        for (path, diagnostic) in &reported {
            if path == &file {
                diagnostics.push(diagnostic.clone());
            }
        }
        for diagnostic in diagnostics.iter().take(12) {
            let range = diagnostic_range(diagnostic);
            let mut actions = match lsp.code_actions(&file, range, diagnostic) {
                Ok(actions) => actions,
                Err(error) => {
                    eprintln!("fix: LSP code actions unavailable: {error}");
                    continue;
                }
            };
            // A definition-side fix (make the item public) is a rewrite on a
            // hint, not a quick fix on the error. Widen only for hints; an
            // arbitrary refactor on an error could compile while changing
            // meaning.
            if actions.is_empty()
                && diagnostic
                    .get("severity")
                    .and_then(plugin_lsp::json::Value::as_i64)
                    == Some(4)
            {
                actions = lsp
                    .code_actions_with(&file, range, diagnostic, false)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|action| {
                        action.kind.as_deref().is_some_and(|kind| {
                            kind == "quickfix" || kind.starts_with("refactor.rewrite")
                        })
                    })
                    .take(2)
                    .collect();
            }
            for action in actions.into_iter().take(4) {
                let public = action.title.contains("pub(crate)").then(|| {
                    action
                        .edits
                        .iter()
                        .map(|file_edit| plugin_api::FileEdit {
                            path: file_edit.path.clone(),
                            edits: file_edit
                                .edits
                                .iter()
                                .map(|edit| plugin_api::TextEdit {
                                    range: edit.range,
                                    new_text: edit.new_text.replace("pub(crate)", "pub"),
                                })
                                .collect(),
                            previews: Vec::new(),
                        })
                        .collect::<Vec<_>>()
                });
                let title = action.title;
                let edits = action.edits;
                candidates.push(
                    Candidate::from_edits("LSP code action", title.clone(), edits)
                        .at(file.clone(), range.start.line as usize),
                );
                if let Some(public) = public {
                    candidates.push(
                        Candidate::from_edits(
                            "LSP public visibility",
                            title.replace("pub(crate)", "pub"),
                            public,
                        )
                        .at(file.clone(), range.start.line as usize),
                    );
                }
            }
            for (title, edits) in auto_imports(&mut lsp, &file, diagnostic, range) {
                candidates.push(
                    Candidate::from_edits("LSP auto-import", title, edits)
                        .at(file.clone(), range.start.line as usize),
                );
            }
        }
    }
    if profile.name == "rust" {
        // Compiler suggestions are machine-applicable and often smaller than
        // the LSP action (a deletion beats an insertion). Merge them and let
        // the smallest edit reach the oracle first. Non-Rust workspaces never
        // run `cargo`.
        candidates.extend(compiler_candidates(root, request)?);
        candidates.sort_by_key(edit_cost);
    }
    Ok(candidates)
}

/// A compiler error that names an unresolved crate is a dependency request.
/// `cargo add` resolves the version; the reproduction decides whether the
/// manifest change is a repair. The tree backup restores source and manifest on
/// refusal.
fn dependency_candidate(root: &Path, red_output: &str) -> Result<Option<Candidate>, String> {
    if !root.join("Cargo.toml").is_file() {
        return Ok(None);
    }
    let Some(krate) = missing_crate(red_output) else {
        return Ok(None);
    };
    if local_module(root, &krate) {
        return Ok(None);
    }
    let command = format!("cargo add {krate}");
    Ok(Some(Candidate::command(
        "cargo dependency",
        command.clone(),
        command,
        PathBuf::from("Cargo.toml"),
        0,
    )))
}

fn local_module(root: &Path, name: &str) -> bool {
    let src = root.join("src");
    src.join(format!("{name}.rs")).is_file() || src.join(name).join("mod.rs").is_file()
}

fn missing_crate(output: &str) -> Option<String> {
    for line in output.lines() {
        let message = line
            .strip_prefix("error[E0432]:")
            .or_else(|| line.strip_prefix("error[E0433]:"))
            .or_else(|| line.strip_prefix("error[E0463]:"));
        let Some(message) = message else {
            continue;
        };
        let Some(crate_name) = identifier_in(message, "") else {
            continue;
        };
        if matches!(
            crate_name.as_str(),
            "crate" | "self" | "super" | "std" | "core" | "alloc"
        ) {
            continue;
        }
        // Cargo package names are lowercase; a type or module in an E0433
        // (`HashMap`) must not trigger a registry lookup.
        if crate_name
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '_' | '-'))
        {
            return Some(crate_name);
        }
    }
    None
}

/// The precedence table. Adding or removing a source is one row plus one
/// match arm; the order is not encoded in control flow.
#[derive(Clone, Copy)]
enum Source {
    Lsp,
    Sarif,
    Dependency,
    Planner,
    Attested,
}

const SOURCE_ORDER: &[Source] = &[
    Source::Lsp,
    Source::Sarif,
    Source::Dependency,
    Source::Planner,
    Source::Attested,
];

/// What a candidate does. Edit candidates enter the text gate; command
/// candidates (a dependency install) enter the same reproduction gate with a
/// tree backup.
enum CandidateAction {
    Edits(Vec<plugin_api::FileEdit>),
    Command {
        command: String,
        file: PathBuf,
        line: usize,
    },
}

/// One candidate repair: a source, a title, and the action. The source loop
/// applies it, runs the reproduction, and keeps the ledger; no stage owns a
/// private apply/verify path.
/// Append one candidate to the trace: the order the oracle saw, and whether it
/// was chosen. The cost is the ranking key, so a regression is visible as data.
fn trace_candidate(
    path: &Path,
    root: &Path,
    candidate: &Candidate,
    attempt: usize,
    chosen: bool,
) -> Result<(), String> {
    use std::io::Write;
    let (fallback, inserted, count) = edit_cost(candidate);
    let files = candidate
        .edits()
        .iter()
        .map(|file| {
            file.path
                .strip_prefix(root)
                .unwrap_or(&file.path)
                .display()
                .to_string()
        })
        .collect::<Vec<_>>();
    let row = Json::object(vec![
        ("attempt", Json::number(attempt)),
        ("source", Json::string(candidate.source)),
        ("title", Json::string(&candidate.title)),
        ("fallback", Json::number(fallback)),
        ("inserted", Json::number(inserted)),
        ("edits", Json::number(count)),
        (
            "files",
            Json::Array(files.into_iter().map(Json::string).collect()),
        ),
        ("chosen", Json::bool(chosen)),
    ]);
    let mut handle = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    writeln!(handle, "{}", row.render()).map_err(|error| format!("{}: {error}", path.display()))
}

/// The text a candidate inserts: a deletion costs nothing and wins the tie.
/// The widened `pub` visibility is a fallback for the cross-crate case, so it
/// queues behind the server's own `pub(crate)` candidate.
fn edit_cost(candidate: &Candidate) -> (usize, usize, usize) {
    let files = candidate.edits();
    let inserted = files
        .iter()
        .flat_map(|file| &file.edits)
        .map(|edit| edit.new_text.chars().count())
        .sum();
    let count = files.iter().map(|file| file.edits.len()).sum();
    let fallback = usize::from(candidate.source == "LSP public visibility");
    (fallback, inserted, count)
}

struct Candidate {
    source: &'static str,
    title: String,
    action: CandidateAction,
    report_file: Option<PathBuf>,
    report_line: Option<usize>,
}

impl Candidate {
    fn from_edits(
        source: &'static str,
        title: impl Into<String>,
        edits: Vec<plugin_api::FileEdit>,
    ) -> Self {
        Self {
            source,
            title: title.into(),
            action: CandidateAction::Edits(edits),
            report_file: None,
            report_line: None,
        }
    }

    fn command(
        source: &'static str,
        title: impl Into<String>,
        command: String,
        file: PathBuf,
        line: usize,
    ) -> Self {
        Self {
            source,
            title: title.into(),
            action: CandidateAction::Command {
                command,
                file,
                line,
            },
            report_file: None,
            report_line: None,
        }
    }

    fn at(mut self, file: PathBuf, line: usize) -> Self {
        self.report_file = Some(file);
        self.report_line = Some(line);
        self
    }

    fn edits(&self) -> &[plugin_api::FileEdit] {
        match &self.action {
            CandidateAction::Edits(edits) => edits,
            CandidateAction::Command { .. } => &[],
        }
    }
}

fn frozen_match(path: &Path, root: &Path, frozen: &Path) -> bool {
    let path = path.strip_prefix(root).unwrap_or(path);
    let frozen = frozen.strip_prefix(root).unwrap_or(frozen);
    path == frozen || path.starts_with(frozen)
}

fn try_candidate(
    root: &Path,
    request: &Request,
    session: &str,
    candidate: &Candidate,
    attempts: usize,
) -> Result<Option<RepairSuccess>, String> {
    if let Some(edit) = candidate.edits().iter().find(|edit| {
        request
            .frozen
            .iter()
            .any(|frozen| frozen_match(&edit.path, root, frozen))
    }) {
        return Err(format!(
            "refused: candidate edits frozen path `{}`",
            edit.path.display()
        ));
    }
    match &candidate.action {
        CandidateAction::Edits(edits) if !edits.is_empty() => {
            try_edits(root, request, session, candidate, attempts)
        }
        CandidateAction::Command { .. } => try_command(root, request, session, candidate, attempts),
        _ => Ok(None),
    }
}

fn try_edits(
    root: &Path,
    request: &Request,
    session: &str,
    candidate: &Candidate,
    attempts: usize,
) -> Result<Option<RepairSuccess>, String> {
    let edits = candidate.edits();
    let mut grouped: BTreeMap<PathBuf, Vec<plugin_api::TextEdit>> = BTreeMap::new();
    for file in edits {
        if file.edits.is_empty() {
            continue;
        }
        let absolute = if file.path.is_absolute() {
            file.path.clone()
        } else {
            root.join(&file.path)
        };
        let normalized = absolute.canonicalize().unwrap_or_else(|_| absolute.clone());
        let relative = normalized
            .strip_prefix(root)
            .map(Path::to_path_buf)
            .unwrap_or_else(|_| file.path.clone());
        grouped
            .entry(relative)
            .or_default()
            .extend(file.edits.clone());
    }
    if grouped.is_empty() {
        return Ok(None);
    }
    let mut rows = Vec::new();
    let mut paths = Vec::new();
    for (relative, file_edits) in grouped {
        let Ok(before) = fs::read_to_string(root.join(&relative)) else {
            return Ok(None);
        };
        let Ok(after) = plugin_api::apply_edits(&before, &file_edits) else {
            return Ok(None);
        };
        let diff = rheo_host::docdrift::unified_diff(&relative, &before, &after);
        rows.push(
            rheo_code::proposal::Change::new(
                rheo_code::proposal::Kind::Update,
                rheo_code::proposal::Citation::new(
                    relative.clone(),
                    1,
                    candidate.source.to_string(),
                ),
                rheo_code::proposal::Citation::new(relative.clone(), 1, candidate.title.clone()),
                diff,
                rheo_code::proposal::ProposalBasis::Observed,
                Default::default(),
                rheo_code::proposal::Oracle::Command(request.repro.clone()),
            )
            .with_files(vec![rheo_code::proposal::FileChange {
                path: relative.clone(),
                before: Some(before),
                after: Some(after),
            }]),
        );
        paths.push(relative.display().to_string());
    }
    let plan = crate::plan::ChangePlan::new(rows);
    let expected = plan.plan_hash.clone();
    let command = match request.timeout {
        Some(seconds) => timed_script(&request.repro, seconds),
        None => request.repro.clone(),
    };
    let mut spec = rheo_host::witness::OracleSpec::shell(
        "fix-repro",
        "project",
        command,
        paths,
        rheo_host::witness::BaselinePolicy::Strict,
        rheo_host::witness::RedRequirement::MustFail,
    );
    if let Some(seconds) = request.timeout {
        spec = spec.with_timeout_ms(seconds.saturating_mul(1000).saturating_add(5000));
    }
    let applied = match crate::plan::apply_with_witness(
        &plan,
        root,
        Some(session),
        Some(&expected),
        &BTreeSet::new(),
        &spec,
        Some(&[]),
    ) {
        Ok(applied) => applied,
        Err(refusal) => {
            if refusal.detail.contains("spawn") || refusal.detail.contains("timeout") {
                return Err(format!("{}: {}", refusal.code, refusal.detail));
            }
            return Ok(None);
        }
    };
    let witness = applied.witness.as_ref();
    let green_digest = witness
        .map(|witness| {
            rheo_host::session::content_digest(
                format!("{}{}", witness.stdout_digest, witness.stderr_digest).as_bytes(),
            )
        })
        .unwrap_or_default();
    let mutant_killed = witness
        .is_some_and(|witness| witness.red_before == rheo_host::witness::RedBefore::Confirmed);
    let mutant_digest = witness
        .map(|witness| witness.spec_digest.clone())
        .unwrap_or_default();
    let edit_digest = crate::repair_ledger::digest_edits(candidate.source, &candidate.title, edits);
    let first = edits.first();
    Ok(Some(RepairSuccess {
        plan_id: applied.plan_id,
        source: candidate.source.to_string(),
        action: candidate.title.clone(),
        attempts,
        file: candidate
            .report_file
            .clone()
            .or_else(|| first.map(|edit| edit.path.clone()))
            .unwrap_or_default(),
        line: candidate.report_line.unwrap_or_else(|| {
            first
                .and_then(|edit| edit.edits.first())
                .map(|edit| edit.range.start.line as usize)
                .unwrap_or(0)
        }),
        green_digest,
        edit_digest,
        mutant_killed: Some(mutant_killed),
        mutant_digest: Some(mutant_digest),
    }))
}

fn try_command(
    root: &Path,
    request: &Request,
    session: &str,
    candidate: &Candidate,
    attempts: usize,
) -> Result<Option<RepairSuccess>, String> {
    let CandidateAction::Command {
        command,
        file,
        line,
    } = &candidate.action
    else {
        return Ok(None);
    };
    let plan_id = crate::undo::plan_id();
    let mut backup = crate::undo::Backup::capture_tree(root, session, &plan_id)?;
    let before = fs::read(root.join("Cargo.toml")).unwrap_or_default();
    let script = match request.timeout {
        Some(seconds) => timed_script(command, seconds),
        None => command.to_string(),
    };
    match plugin_bash::run_sandboxed(root, root, &script, request.sandbox) {
        Ok(output) if output.status.success() => {}
        _ => {
            backup.restore(root)?;
            backup.discard();
            return Ok(None);
        }
    }
    let green = match run(root, request) {
        Ok(output) if output.status.success() => output,
        _ => {
            backup.restore(root)?;
            backup.discard();
            return Ok(None);
        }
    };
    backup.finish(root)?;
    let after = fs::read(root.join("Cargo.toml")).unwrap_or_default();
    let mut edit_bytes = before;
    edit_bytes.push(0);
    edit_bytes.extend_from_slice(&after);
    Ok(Some(RepairSuccess {
        plan_id,
        source: candidate.source.to_string(),
        action: candidate.title.clone(),
        attempts,
        file: file.clone(),
        line: *line,
        green_digest: crate::repair_ledger::digest_output(&green),
        edit_digest: format!("{:016x}", rheo_reason::canonical::fnv1a64(&edit_bytes)),
        mutant_killed: None,
        mutant_digest: None,
    }))
}

fn compiler_candidates(root: &Path, request: &Request) -> Result<Vec<Candidate>, String> {
    let mut candidates = Vec::new();
    let output = plugin_bash::run_sandboxed(
        root,
        root,
        "cargo check --message-format=json",
        request.sandbox,
    )
    .map_err(|error| format!("cargo diagnostics: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if value.get("reason").and_then(|reason| reason.as_str()) != Some("compiler-message") {
            continue;
        }
        let Some(message) = value.get("message") else {
            continue;
        };
        if message.get("level").and_then(|level| level.as_str()) != Some("error") {
            continue;
        }
        let title = message
            .get("message")
            .and_then(|message| message.as_str())
            .unwrap_or("compiler suggestion")
            .to_string();
        let mut files: BTreeMap<PathBuf, Vec<plugin_api::TextEdit>> = BTreeMap::new();
        for child in message
            .get("children")
            .and_then(|children| children.as_array())
            .into_iter()
            .flatten()
        {
            for span in child
                .get("spans")
                .and_then(|spans| spans.as_array())
                .into_iter()
                .flatten()
            {
                let Some(replacement) = span
                    .get("suggested_replacement")
                    .and_then(|value| value.as_str())
                else {
                    continue;
                };
                let Some(file) = span.get("file_name").and_then(|value| value.as_str()) else {
                    continue;
                };
                let line_start = span
                    .get("line_start")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(1) as u32;
                let column_start = span
                    .get("column_start")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(1) as u32;
                let line_end = span
                    .get("line_end")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(line_start as u64) as u32;
                let column_end = span
                    .get("column_end")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(column_start as u64) as u32;
                files
                    .entry(PathBuf::from(file))
                    .or_default()
                    .push(plugin_api::TextEdit {
                        range: Range {
                            start: Position {
                                line: line_start.saturating_sub(1),
                                character: column_start.saturating_sub(1),
                            },
                            end: Position {
                                line: line_end.saturating_sub(1),
                                character: column_end.saturating_sub(1),
                            },
                        },
                        new_text: replacement.to_string(),
                    });
            }
        }
        if files.is_empty() {
            continue;
        }
        let edits = files
            .into_iter()
            .map(|(path, edits)| plugin_api::FileEdit {
                path,
                edits,
                previews: Vec::new(),
            })
            .collect::<Vec<_>>();
        candidates.push(Candidate::from_edits("compiler suggestion", title, edits));
    }
    Ok(candidates)
}

/// `--sarif FILE` reads a log. `--sarif -` or no flag reads the red
/// reproduction's output, stdout and stderr, because a failing analyzer may
/// print its log after a summary. A log on disk must be named: no file is
/// guessed.
fn sarif_text(
    root: &Path,
    request: &Request,
    red_stdout: &str,
    red_stderr: &str,
) -> Result<Option<serde_json::Value>, String> {
    match request.sarif.as_deref() {
        Some("-") => Ok(crate::sarif::log(&format!("{red_stdout}\n{red_stderr}"))),
        Some(path) => {
            let file = root.join(path);
            let text = fs::read_to_string(&file)
                .map_err(|error| format!("{}: {error}", file.display()))?;
            Ok(crate::sarif::log(&text))
        }
        None => Ok(crate::sarif::log(red_stdout).or_else(|| crate::sarif::log(red_stderr))),
    }
}

fn sarif_candidates(root: &Path, log: &serde_json::Value) -> Vec<Candidate> {
    crate::sarif::candidates(root, log)
        .into_iter()
        .map(|candidate| Candidate::from_edits("SARIF fix", candidate.title, candidate.edits))
        .collect()
}

/// A server may not offer an unresolved name as a code action, but its
/// completion list carries the import edit (`additionalTextEdits`). Ask at the
/// name, keep items that match it, and let the reproduction accept or reject
/// each one. This is the generic auto-import path; no language table.
fn auto_imports(
    lsp: &mut Session,
    file: &Path,
    diagnostic: &plugin_lsp::json::Value,
    range: Range,
) -> Vec<(String, Vec<plugin_api::FileEdit>)> {
    let message = diagnostic
        .get("message")
        .and_then(plugin_lsp::json::Value::as_str)
        .unwrap_or_default();
    let source = fs::read_to_string(file).unwrap_or_default();
    let token = plugin_api::text_at(&source, &range).unwrap_or_default();
    let Some(identifier) = identifier_in(message, token.trim()) else {
        return Vec::new();
    };
    let offset = if token.trim().chars().count() > 1 {
        1
    } else {
        0
    };
    let position = Position {
        line: range.start.line,
        character: range.start.character + offset,
    };
    let Ok(items) = lsp.completion(file, position) else {
        return Vec::new();
    };
    let mut matches: Vec<_> = items
        .into_iter()
        .filter(|item| item.name == identifier)
        .collect();
    matches.sort_by_key(|item| item.edits.len());
    let mut out = Vec::new();
    for mut item in matches.into_iter().take(4) {
        if item.edits.is_empty() {
            let _ = lsp.resolve(&mut item);
        }
        if item.edits.is_empty() {
            continue;
        }
        let title = item
            .edits
            .iter()
            .flat_map(|edit| edit.new_text.lines())
            .find(|line| !line.trim().is_empty())
            .map(|line| line.trim().to_string())
            .unwrap_or_else(|| format!("Import {identifier}"));
        if let Ok(edits) = plugin_api::make_file_edit(file, item.edits) {
            out.push((title, vec![edits]));
        }
    }
    out
}

fn identifier_in(message: &str, token: &str) -> Option<String> {
    let is_identifier = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .next()
                .is_some_and(|ch| ch.is_alphabetic() || ch == '_')
            && text.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
    };
    if is_identifier(token) {
        return Some(token.to_string());
    }
    for (open, close) in [('`', '`'), ('\'', '\''), ('"', '"')] {
        let mut rest = message;
        while let Some(start) = rest.find(open) {
            rest = &rest[start + 1..];
            let Some(end) = rest.find(close) else {
                break;
            };
            let candidate = &rest[..end];
            if is_identifier(candidate) {
                return Some(candidate.to_string());
            }
            rest = &rest[end + 1..];
        }
    }
    None
}

/// A reproduction often names the failing file, line, and column even when the
/// language server publishes no diagnostic (tsserver in a headless session, a
/// compiler without JSON output). Turn those lines into diagnostics so the same
/// code-action and completion path can run.
fn output_diagnostics(
    root: &Path,
    output: &str,
    extension: &str,
) -> Vec<(PathBuf, plugin_lsp::json::Value)> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut pending: Option<(String, i64, Option<String>)> = None;
    for line in output.lines() {
        let trimmed = line.trim();
        if let Some((code, message)) = trimmed
            .strip_prefix("error[")
            .and_then(|rest| rest.split_once("]: "))
        {
            pending = Some((message.to_string(), 1, Some(code.to_string())));
            continue;
        }
        if let Some(message) = trimmed.strip_prefix("error: ") {
            pending = Some((message.to_string(), 1, None));
            continue;
        }
        if let Some(message) = trimmed.strip_prefix("warning: ") {
            pending = Some((message.to_string(), 2, None));
            continue;
        }
        if let Some(message) = trimmed.strip_prefix("note: ") {
            let code = pending.as_ref().and_then(|(_, _, code)| code.clone());
            pending = Some((message.to_string(), 4, code));
            continue;
        }
        let parsed = parse_arrow_line(trimmed)
            .map(|(path, line, column)| {
                let (message, severity, code) = pending
                    .clone()
                    .unwrap_or_else(|| ("compiler note".to_string(), 1, None));
                (path, line, column, message, severity, code)
            })
            .or_else(|| {
                parse_error_line(line).map(|item| (item.0, item.1, item.2, item.3, 1, None))
            });
        let Some((path, line_no, column, message, severity, code)) = parsed else {
            continue;
        };
        let path = resolve_path(root, &path, extension);
        let Some(path) = path else {
            continue;
        };
        let range = if severity == 4 {
            line_range(&path, line_no)
        } else {
            token_range(&path, line_no, column)
        };
        let Some(range) = range else {
            continue;
        };
        let key = (
            path.clone(),
            range.start.line,
            range.start.character,
            message.clone(),
        );
        if !seen.insert(key) {
            continue;
        }
        let mut fields = vec![
            (
                "range",
                plugin_lsp::json::Value::object(vec![
                    ("start", position_value(range.start)),
                    ("end", position_value(range.end)),
                ]),
            ),
            ("message", plugin_lsp::json::Value::String(message)),
            ("severity", plugin_lsp::json::Value::number(severity as f64)),
            (
                "source",
                plugin_lsp::json::Value::String("rustc".to_string()),
            ),
        ];
        if let Some(code) = code {
            fields.push(("code", plugin_lsp::json::Value::String(code)));
        }
        let diagnostic = plugin_lsp::json::Value::object(fields);
        out.push((path, diagnostic));
    }
    out
}

/// rustc/gcc arrow: `  --> path:line:column`. It follows the error, warning, or
/// note line that supplies the message and severity.
fn parse_arrow_line(line: &str) -> Option<(String, u32, u32)> {
    let rest = line.strip_prefix("--> ")?;
    let mut parts = rest.splitn(3, ':');
    let path = parts.next()?.trim();
    let line = parts.next()?.trim().parse::<u32>().ok()?;
    let column = parts.next()?.trim().parse::<u32>().ok()?;
    (!path.is_empty()).then(|| (path.to_string(), line, column))
}

fn parse_error_line(line: &str) -> Option<(String, u32, u32, String)> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    // tsc: main.ts(1,14): error TS2304: Cannot find name 'x'.
    if let Some(open) = line.find('(')
        && let Some(close) = line[open..].find(')').map(|offset| open + offset)
    {
        let inside = &line[open + 1..close];
        if let Some((row, column)) = inside.split_once(',')
            && let (Ok(row), Ok(column)) = (row.parse::<u32>(), column.parse::<u32>())
        {
            let rest = line[close + 1..].trim_start_matches(':').trim();
            if rest.contains("error") || rest.contains("warning") {
                return Some((line[..open].to_string(), row, column, rest.to_string()));
            }
        }
    }
    // gcc/rust/go: src/main.rs:2:19: message
    let mut parts = line.splitn(4, ':');
    let path = parts.next()?;
    let row = parts.next()?.trim().parse::<u32>().ok()?;
    let column = parts.next()?.trim().parse::<u32>().ok()?;
    let message = parts.next()?.trim().to_string();
    if path.is_empty() || message.is_empty() {
        return None;
    }
    Some((path.to_string(), row, column, message))
}

fn resolve_path(root: &Path, path: &str, extension: &str) -> Option<PathBuf> {
    let path = path.trim().trim_start_matches("./");
    let candidates = [
        root.join(path),
        root.join("src").join(path),
        PathBuf::from(path),
    ];
    for candidate in candidates {
        if candidate.is_file()
            && candidate
                .extension()
                .and_then(|value| value.to_str())
                .is_some_and(|value| value == extension)
        {
            return candidate.canonicalize().ok();
        }
    }
    None
}

fn line_range(path: &Path, line: u32) -> Option<Range> {
    let source = fs::read_to_string(path).ok()?;
    let line = line.saturating_sub(1);
    let content = source.lines().nth(line as usize)?;
    Some(Range {
        start: Position { line, character: 0 },
        end: Position {
            line,
            character: content.chars().map(|ch| ch.len_utf16() as u32).sum(),
        },
    })
}

fn token_range(path: &Path, line: u32, column: u32) -> Option<Range> {
    let source = fs::read_to_string(path).ok()?;
    let start = Position {
        line: line.saturating_sub(1),
        character: column.saturating_sub(1),
    };
    let offset = plugin_api::offset_of(&source, start).ok()?;
    let token: String = source[offset..]
        .chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
        .collect();
    if token.is_empty() {
        return None;
    }
    Some(Range {
        start,
        end: plugin_api::position_of(&source, offset + token.len()),
    })
}

fn position_value(position: Position) -> plugin_lsp::json::Value {
    plugin_lsp::json::Value::object(vec![
        ("line", plugin_lsp::json::Value::number(position.line)),
        (
            "character",
            plugin_lsp::json::Value::number(position.character),
        ),
    ])
}

fn diagnostic_range(diagnostic: &plugin_lsp::json::Value) -> Range {
    let start = diagnostic.get("range").and_then(|range| range.get("start"));
    let position = |value: Option<&plugin_lsp::json::Value>| Position {
        line: value
            .and_then(|value| value.get("line"))
            .and_then(|line| line.as_i64())
            .unwrap_or(0) as u32,
        character: value
            .and_then(|value| value.get("character"))
            .and_then(|character| character.as_i64())
            .unwrap_or(0) as u32,
    };
    let start = position(start);
    Range {
        start,
        end: position(diagnostic.get("range").and_then(|range| range.get("end"))),
    }
}

fn parse(args: &[String]) -> Result<Request, String> {
    let Some(common) = crate::route::parse_common(args)? else {
        return Err("unknown fix argument".to_string());
    };
    if let Some(flag) = common.rest.first() {
        return Err(format!("refused: unknown fix argument `{flag}`"));
    }
    let mut positionals = common.positionals;
    let root = if let Some(root) = common.root {
        Some(root)
    } else if positionals
        .first()
        .is_some_and(|value| Path::new(value).is_dir())
    {
        Some(PathBuf::from(positionals.remove(0)))
    } else {
        None
    };
    let prompt = if positionals.is_empty() {
        common.prompts.join(" ")
    } else {
        positionals.join(" ")
    };
    let root = root.ok_or_else(|| {
        "refused: repair request needs `--root DIR` or a project directory: \
         rheo ask --root DIR \"Fix the failing request\""
            .to_string()
    })?;
    let repro = match common
        .repro
        .or_else(|| crate::project::discover(&root).map(|profile| profile.repro.to_string()))
    {
        Some(repro) => repro,
        None => {
            return Err(
                "refused: no reproduction discovered; pass `--repro \"<command>\"`".to_string(),
            );
        }
    };
    let symptom = common
        .symptom
        .or_else(|| (!prompt.trim().is_empty()).then(|| prompt.clone()));
    if symptom.as_deref().unwrap_or("").trim().is_empty() {
        return Err("refused: repair request needs a prompt".to_string());
    }
    Ok(Request {
        root,
        repro,
        session: common.session,
        symptom,
        json: common.json,
        sandbox: common.sandbox,
        lsp: common.lsp,
        sarif: common.sarif,
        trace: common.trace.map(PathBuf::from),
        frozen: common.frozen,
        timeout: common.timeout,
        min_free_mb: common.min_free_mb,
    })
}

fn free_mb(path: &Path) -> Result<u64, String> {
    let output = std::process::Command::new("df")
        .args(["-Pk"])
        .arg(path)
        .output()
        .map_err(|error| format!("df: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text
        .lines()
        .nth(1)
        .ok_or_else(|| "df: no data row".to_string())?;
    let available = line
        .split_whitespace()
        .nth(3)
        .ok_or_else(|| "df: no available column".to_string())?
        .parse::<u64>()
        .map_err(|_| "df: available column is not a number".to_string())?;
    Ok(available / 1024)
}

fn timed_script(script: &str, seconds: u64) -> String {
    format!(
        "timeout -k 5 {seconds} bash -c '{}'",
        script.replace('\'', "'\\''")
    )
}

fn run(root: &Path, request: &Request) -> Result<std::process::Output, String> {
    let script = match request.timeout {
        Some(seconds) => timed_script(&request.repro, seconds),
        None => request.repro.clone(),
    };
    let output = plugin_bash::run_sandboxed(root, root, &script, request.sandbox)
        .map_err(|error| format!("repro: {error}"))?;
    if let Some(seconds) = request.timeout
        && output.status.code() == Some(124)
    {
        return Err(format!("refused: reproduction exceeded {seconds}s"));
    }
    Ok(output)
}

fn output_text(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let text = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    text.lines().take(80).collect::<Vec<_>>().join("\n")
}

fn find_parse_form(root: &Path) -> Result<Option<Patch>, String> {
    let mut files = Vec::new();
    walk(root, &mut files)?;
    files.sort();
    for path in files
        .into_iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "go"))
    {
        let Some(text) = fs::read_to_string(&path).ok() else {
            continue;
        };
        if text.contains(".ParseForm(") {
            continue;
        }
        for (line, raw) in text.lines().enumerate() {
            let Some(at) = raw.find(".Form[").or_else(|| raw.find(".PostForm[")) else {
                continue;
            };
            let receiver: String = raw[..at]
                .chars()
                .rev()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            if receiver.is_empty() {
                continue;
            }
            let indent: String = raw.chars().take_while(|ch| ch.is_whitespace()).collect();
            let insertion = format!("{indent}_ = {receiver}.ParseForm()\n");
            return Ok(Some(Patch {
                path: path.strip_prefix(root).unwrap_or(&path).to_path_buf(),
                line,
                insertion,
            }));
        }
    }
    Ok(None)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            if matches!(
                name.as_ref(),
                ".git" | ".rheo" | "vendor" | "testdata" | "node_modules"
            ) {
                continue;
            }
            walk(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{missing_crate, parse_error_line};

    fn edit_candidate(source: &'static str, text: &str) -> super::Candidate {
        super::Candidate::from_edits(
            source,
            "edit",
            vec![plugin_api::FileEdit {
                path: std::path::PathBuf::from("src/lib.rs"),
                edits: vec![plugin_api::TextEdit {
                    range: plugin_api::Range {
                        start: plugin_api::Position {
                            line: 0,
                            character: 0,
                        },
                        end: plugin_api::Position {
                            line: 0,
                            character: 0,
                        },
                    },
                    new_text: text.to_string(),
                }],
                previews: Vec::new(),
            }],
        )
    }

    #[test]
    fn a_deletion_outranks_an_insertion() {
        let deletion = edit_candidate("compiler suggestion", "");
        let insertion = edit_candidate("LSP code action", "&");
        assert!(super::edit_cost(&deletion) < super::edit_cost(&insertion));
    }

    #[test]
    fn a_visibility_escalation_is_a_fallback() {
        let narrowed = edit_candidate("LSP code action", "pub(crate)");
        let widened = edit_candidate("LSP public visibility", "pub");
        assert!(super::edit_cost(&narrowed) < super::edit_cost(&widened));
    }

    #[test]
    fn reads_a_missing_crate_from_compiler_errors() {
        assert_eq!(
            missing_crate("error[E0433]: cannot find module or crate `serde_json` in this scope"),
            Some("serde_json".to_string())
        );
        assert_eq!(
            missing_crate("error[E0432]: unresolved import `serde_json`"),
            Some("serde_json".to_string())
        );
        assert_eq!(
            missing_crate("error[E0463]: can't find crate for `foo`"),
            Some("foo".to_string())
        );
        assert_eq!(
            missing_crate("error[E0432]: unresolved import `crate::missing`"),
            None
        );
        assert_eq!(
            missing_crate("error[E0433]: cannot find module or crate `HashMap` in this scope"),
            None
        );
    }

    #[test]
    fn a_missing_crate_becomes_a_command_candidate() {
        let root = std::path::PathBuf::from("/tmp/opencode")
            .join("rheo-cli")
            .join(format!("dependency-candidate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"x\"\n").expect("manifest");
        let candidate = super::dependency_candidate(
            &root,
            "error[E0433]: cannot find module or crate `serde_json` in this scope",
        )
        .expect("candidate")
        .expect("some");
        match &candidate.action {
            super::CandidateAction::Command { command, .. } => {
                assert_eq!(command, "cargo add serde_json");
            }
            _ => panic!("expected a command candidate"),
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_file_line_and_column_from_error_output() {
        assert_eq!(
            parse_error_line("main.ts(1,14): error TS2304: Cannot find name 'readFileSync'."),
            Some((
                "main.ts".to_string(),
                1,
                14,
                "error TS2304: Cannot find name 'readFileSync'.".to_string()
            ))
        );
        assert_eq!(
            parse_error_line("./main.go:6:2: undefined: fmt"),
            Some(("./main.go".to_string(), 6, 2, "undefined: fmt".to_string()))
        );
        assert_eq!(
            parse_error_line("src/main.rs:2:19: error[E0308]: mismatched types"),
            Some((
                "src/main.rs".to_string(),
                2,
                19,
                "error[E0308]: mismatched types".to_string()
            ))
        );
    }
}
