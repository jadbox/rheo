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
}

struct Patch {
    path: PathBuf,
    line: usize,
    insertion: String,
}

pub(crate) fn fix_command(args: &[String]) -> Result<ExitCode, String> {
    let request = parse(args)?;
    let root = request
        .root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", request.root.display()))?;
    let session = crate::undo::session_id(request.session.as_deref());

    let first = run(&root, &request)?;
    if first.status.success() {
        return Err("reproduction is already green; nothing to fix".to_string());
    }
    let first_output = output_text(&first);

    let red_stdout = String::from_utf8_lossy(&first.stdout);
    let red_stderr = String::from_utf8_lossy(&first.stderr);
    for &source in SOURCE_ORDER {
        match source {
            Source::Lsp => {
                if let Some(success) = try_lsp_repair(&root, &request, &session, &first_output)? {
                    return finish_repair(&request, &root, &session, &success, &first);
                }
            }
            Source::Sarif => {
                if let Some(log) = sarif_text(&root, &request, &red_stdout, &red_stderr)?
                    && let Some(success) = try_sarif(&root, &request, &session, &log)?
                {
                    return finish_repair(&request, &root, &session, &success, &first);
                }
            }
            Source::Dependency => {
                if let Some(success) = try_dependency(&root, &request, &session, &first_output)? {
                    return finish_repair(&request, &root, &session, &success, &first);
                }
            }
            Source::Planner => {
                if let Some(code) = try_planner(&root, &request, &session)? {
                    return Ok(code);
                }
            }
            Source::Attested => {
                let Some(patch) = find_parse_form(&root)? else {
                    continue;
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
                let candidate = Candidate {
                    source: "attested repair",
                    title: "insert `_ = r.ParseForm()`".to_string(),
                    edits,
                };
                if let Some(success) = try_candidate(&root, &request, &session, &candidate, 1)? {
                    return finish_repair(&request, &root, &session, &success, &first);
                }
                if request.json {
                    println!(
                        "{}",
                        Json::object(vec![
                            ("status", Json::string("unknown")),
                            (
                                "reason",
                                Json::string("candidate repair did not pass the reproduction")
                            ),
                            ("repro", Json::string(&request.repro)),
                            ("patch", Json::string(patch.path.display().to_string())),
                            ("output", Json::string(&first_output)),
                            ("restored", Json::bool(true)),
                        ])
                        .render()
                    );
                } else {
                    println!("repro: {} (still failed)", request.repro);
                    println!("{first_output}");
                    println!(
                        "unknown: candidate repair at {} did not pass; file restored",
                        patch.path.display()
                    );
                }
                return Ok(ExitCode::from(1));
            }
        }
    }

    if request.json {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("unknown")),
                (
                    "reason",
                    Json::string("no attested repair for this failure")
                ),
                ("repro", Json::string(&request.repro)),
                ("output", Json::string(&first_output)),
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

fn finish_repair(
    request: &Request,
    root: &Path,
    session: &str,
    success: &RepairSuccess,
    red: &std::process::Output,
) -> Result<ExitCode, String> {
    let red_digest = crate::repair_ledger::digest_output(red);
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
    })?;
    let certificate = crate::ledger_io::write(root, &success.plan_id, &ledger)?;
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

    let plan_id = crate::undo::plan_id();
    let mut backup = crate::undo::Backup::capture_tree(root, session, &plan_id)?;
    let planner_request = rheo_repair::planner::Request {
        root,
        repro: &search_repro,
        suite: suite.as_deref(),
        provider: provider.as_ref(),
        sandbox: request.sandbox,
        max_depth: 6,
    };
    match rheo_repair::planner::search(&planner_request) {
        Ok(Some(plan)) => {
            backup.finish(root)?;
            let certificate = crate::ledger_io::write(root, &plan_id, &plan.ledger)?;
            print_plan_success(request, root, session, &plan_id, &plan, &certificate);
            Ok(Some(ExitCode::SUCCESS))
        }
        Ok(None) => {
            backup.restore(root)?;
            backup.discard();
            Ok(None)
        }
        Err(error) => {
            backup.restore(root)?;
            backup.discard();
            eprintln!("fix: multi-step planner: {error}");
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
        println!("repro: {} (passes after)", request.repro);
        println!(
            "undo: rheo-llm undo --session {session} --root {}",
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
}

fn print_repair_success(
    request: &Request,
    root: &Path,
    session: &str,
    success: &RepairSuccess,
    certificate: &Path,
) {
    if request.json {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("answer")),
                ("plan_id", Json::string(&success.plan_id)),
                ("session", Json::string(session)),
                ("repro", Json::string(&request.repro)),
                ("source", Json::string(&success.source)),
                ("action", Json::string(&success.action)),
                ("file", Json::string(success.file.display().to_string())),
                ("line", Json::number(success.line + 1)),
                ("attempts", Json::number(success.attempts)),
                ("verified", Json::bool(true)),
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
        println!("source: {}", success.source);
        println!("action: {}", success.action);
        println!("patch: {}:{}", success.file.display(), success.line + 1);
        println!("plan: {} (session {session})", success.plan_id);
        println!("ledger: recoverable({})", success.plan_id);
        println!("certificate: {}", certificate.display());
        println!("repro: {} (passes after)", request.repro);
        println!(
            "undo: rheo-llm undo --session {session} --root {}",
            root.display()
        );
        if let Some(symptom) = &request.symptom {
            println!("symptom: {symptom}");
        }
    }
}

fn try_lsp_repair(
    root: &Path,
    request: &Request,
    session: &str,
    red_output: &str,
) -> Result<Option<RepairSuccess>, String> {
    let mode = request.lsp.as_deref().unwrap_or("auto");
    if mode == "none" {
        return if root.join("Cargo.toml").is_file() {
            try_rust_suggestions(root, request, session, 0)
        } else {
            Ok(None)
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
                return try_rust_suggestions(root, request, session, 0);
            }
            return Ok(None);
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
    let mut attempts = 0usize;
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
                attempts += 1;
                let candidate = Candidate {
                    source: "LSP code action",
                    title: action.title,
                    edits: action.edits,
                };
                if let Some(mut success) =
                    try_candidate(root, request, session, &candidate, attempts)?
                {
                    success.file = file.clone();
                    success.line = range.start.line as usize;
                    return Ok(Some(success));
                }
            }
            for (title, edits) in auto_imports(&mut lsp, &file, diagnostic, range) {
                attempts += 1;
                let candidate = Candidate {
                    source: "LSP auto-import",
                    title,
                    edits,
                };
                if let Some(mut success) =
                    try_candidate(root, request, session, &candidate, attempts)?
                {
                    success.file = file.clone();
                    success.line = range.start.line as usize;
                    return Ok(Some(success));
                }
            }
        }
    }
    if profile.name == "rust"
        && let Some(success) = try_rust_suggestions(root, request, session, attempts)?
    {
        return Ok(Some(success));
    }
    Ok(None)
}

/// A compiler error that names an unresolved crate is a dependency request.
/// `cargo add` resolves the version; the reproduction decides whether the
/// manifest change is a repair. The tree backup restores source and manifest on
/// refusal.
fn try_dependency(
    root: &Path,
    request: &Request,
    session: &str,
    red_output: &str,
) -> Result<Option<RepairSuccess>, String> {
    if !root.join("Cargo.toml").is_file() {
        return Ok(None);
    }
    let Some(krate) = missing_crate(red_output) else {
        return Ok(None);
    };
    if local_module(root, &krate) {
        return Ok(None);
    }
    let plan_id = crate::undo::plan_id();
    let mut backup = crate::undo::Backup::capture_tree(root, session, &plan_id)?;
    let before = fs::read(root.join("Cargo.toml")).unwrap_or_default();
    match plugin_bash::run_sandboxed(root, root, &format!("cargo add {krate}"), request.sandbox) {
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
        source: "cargo dependency".to_string(),
        action: format!("cargo add {krate}"),
        attempts: 1,
        file: PathBuf::from("Cargo.toml"),
        line: 0,
        green_digest: crate::repair_ledger::digest_output(&green),
        edit_digest: format!("{:016x}", rheo_reason::canonical::fnv1a64(&edit_bytes)),
    }))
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

/// One candidate repair: a source, a title, and the exact edits. The source
/// loop applies it, runs the reproduction, and keeps the ledger; no stage
/// owns a private apply/verify path.
struct Candidate {
    source: &'static str,
    title: String,
    edits: Vec<plugin_api::FileEdit>,
}

fn try_candidate(
    root: &Path,
    request: &Request,
    session: &str,
    candidate: &Candidate,
    attempts: usize,
) -> Result<Option<RepairSuccess>, String> {
    if candidate.edits.is_empty() {
        return Ok(None);
    }
    let paths: BTreeSet<PathBuf> = candidate
        .edits
        .iter()
        .map(|edit| edit.path.clone())
        .collect();
    let originals = read_originals(root, &paths);
    let plan_id = crate::undo::plan_id();
    let mut backup = crate::undo::Backup::capture(
        root,
        session,
        &plan_id,
        &paths.iter().cloned().collect::<Vec<_>>(),
        false,
    )?;
    let edit_digest =
        crate::repair_ledger::digest_edits(candidate.source, &candidate.title, &candidate.edits);
    let step = plugin_api::EditStep {
        title: candidate.title.clone(),
        files: candidate.edits.clone(),
        basis: None,
    };
    if plugin_api::apply(root, &step).is_err() {
        restore_originals(root, &originals);
        backup.discard();
        return Ok(None);
    }
    let output = run(root, request)?;
    if !output.status.success() {
        restore_originals(root, &originals);
        backup.discard();
        return Ok(None);
    }
    backup.finish(root)?;
    let green_digest = crate::repair_ledger::digest_output(&output);
    let first = candidate.edits.first();
    Ok(Some(RepairSuccess {
        plan_id,
        source: candidate.source.to_string(),
        action: candidate.title.clone(),
        attempts,
        file: first.map(|edit| edit.path.clone()).unwrap_or_default(),
        line: first
            .and_then(|edit| edit.edits.first())
            .map(|edit| edit.range.start.line as usize)
            .unwrap_or(0),
        green_digest,
        edit_digest,
    }))
}

fn try_rust_suggestions(
    root: &Path,
    request: &Request,
    session: &str,
    mut attempts: usize,
) -> Result<Option<RepairSuccess>, String> {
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
        attempts += 1;
        let candidate = Candidate {
            source: "compiler suggestion",
            title,
            edits,
        };
        if let Some(success) = try_candidate(root, request, session, &candidate, attempts)? {
            return Ok(Some(success));
        }
    }
    Ok(None)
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

fn try_sarif(
    root: &Path,
    request: &Request,
    session: &str,
    log: &serde_json::Value,
) -> Result<Option<RepairSuccess>, String> {
    for (index, candidate) in crate::sarif::candidates(root, log).into_iter().enumerate() {
        let attempts = index + 1;
        let candidate = Candidate {
            source: "SARIF fix",
            title: candidate.title,
            edits: candidate.edits,
        };
        if let Some(success) = try_candidate(root, request, session, &candidate, attempts)? {
            return Ok(Some(success));
        }
    }
    Ok(None)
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
    for line in output.lines() {
        let Some((path, line_no, column, message)) = parse_error_line(line) else {
            continue;
        };
        let path = resolve_path(root, &path, extension);
        let Some(path) = path else {
            continue;
        };
        let Some(range) = token_range(&path, line_no, column) else {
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
        let diagnostic = plugin_lsp::json::Value::object(vec![
            (
                "range",
                plugin_lsp::json::Value::object(vec![
                    ("start", position_value(range.start)),
                    ("end", position_value(range.end)),
                ]),
            ),
            ("message", plugin_lsp::json::Value::String(message)),
            ("severity", plugin_lsp::json::Value::number(1)),
        ]);
        out.push((path, diagnostic));
    }
    out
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

fn read_originals(root: &Path, paths: &BTreeSet<PathBuf>) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    paths
        .iter()
        .map(|path| (path.clone(), fs::read(root.join(path)).ok()))
        .collect()
}

fn restore_originals(root: &Path, originals: &[(PathBuf, Option<Vec<u8>>)]) {
    for (path, bytes) in originals {
        let target = root.join(path);
        match bytes {
            Some(bytes) => {
                if let Some(parent) = target.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let _ = fs::write(target, bytes);
            }
            None => {
                let _ = fs::remove_file(target);
            }
        }
    }
}

fn parse(args: &[String]) -> Result<Request, String> {
    let mut root: Option<PathBuf> = None;
    let mut repro = None;
    let mut session = None;
    let mut symptom = None;
    let mut json = false;
    let mut sandbox = SandboxPolicy::Bwrap;
    let mut lsp = None;
    let mut sarif = None;
    let mut prompt = Vec::new();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                root =
                    Some(PathBuf::from(args.get(index + 1).ok_or_else(|| {
                        "`--root` requires a directory".to_string()
                    })?));
                index += 2;
            }
            "--repro" => {
                repro = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--repro` requires a command".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--session" => {
                session = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--session` requires an id".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--symptom" => {
                symptom = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--symptom` requires text".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--allow-unsandboxed" => {
                sandbox = SandboxPolicy::None;
                index += 1;
            }
            "--lsp" => {
                lsp = Some(
                    args.get(index + 1)
                        .ok_or_else(|| {
                            "`--lsp` requires auto|rust|go|python|typescript|none".to_string()
                        })?
                        .clone(),
                );
                index += 2;
            }
            "--sarif" => {
                sarif = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--sarif` requires a file or -".to_string())?
                        .clone(),
                );
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown fix argument `{value}`"));
            }
            value => {
                prompt.push(value.to_string());
                index += 1;
            }
        }
    }
    if root.is_none()
        && prompt
            .first()
            .is_some_and(|value| Path::new(value).is_dir())
    {
        root = Some(PathBuf::from(prompt.remove(0)));
    }
    let root = root.ok_or_else(|| {
        "repair request needs `--root DIR` or a project directory: \
         rheo-llm ask --root DIR \"Fix the failing request\""
            .to_string()
    })?;
    let repro = match repro
        .or_else(|| crate::project::discover(&root).map(|profile| profile.repro.to_string()))
    {
        Some(repro) => repro,
        None => {
            return Err("no reproduction discovered; pass `--repro \"<command>\"`".to_string());
        }
    };
    let symptom = symptom.or_else(|| (!prompt.is_empty()).then(|| prompt.join(" ")));
    if symptom.as_deref().unwrap_or("").trim().is_empty() {
        return Err("repair request needs a prompt".to_string());
    }
    Ok(Request {
        root,
        repro,
        session,
        symptom,
        json,
        sandbox,
        lsp,
        sarif,
    })
}

fn run(root: &Path, request: &Request) -> Result<std::process::Output, String> {
    plugin_bash::run_sandboxed(root, root, &request.repro, request.sandbox)
        .map_err(|error| format!("repro: {error}"))
}

fn output_text(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let text = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    text.lines().take(12).collect::<Vec<_>>().join("\n")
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
