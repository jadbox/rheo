//! Default `agent` plugin driver: plan sequential steps from a prompt, show
//! them for approval, then execute them in a sandbox and verify effects.
//!
//! Detection and clause planning live in the plugin host; this module parses
//! the CLI invocation, loads the optional basis document, and owns the human
//! approval, execution, and reporting surface.

use crate::ask;
use crate::plugin_host::{ActionContext, CliRegistry, FallbackContext};
use crate::route;
use plugin_api::{
    CommandOutput, Json as StepJson, Plan, PlanFailure, SandboxPolicy, StepHost, StepKind, Verifier,
};
use rheo_effect::Intent;
use rheo_reason::json::Json;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

struct Request {
    prompt: String,
    root: Option<PathBuf>,
    document: Option<String>,
    yes: bool,
    json: bool,
    cache_dir: Option<String>,
    refresh: bool,
    top: usize,
    verify: bool,
    test: Option<String>,
    session: Option<String>,
    sandbox: SandboxPolicy,
}

/// The prompt text from an invocation, when it can be parsed. Pre-ledger
/// plugins use it before any document resolution.
pub(crate) fn prompt(args: &[String]) -> Option<String> {
    parse_request(args)
        .ok()
        .flatten()
        .map(|request| request.prompt)
}

/// The prompt and the document the router split out of it. A prose path in a
/// verb prompt becomes the request's document, so a verb that takes a file
/// must read both.
pub(crate) fn prompt_and_document(args: &[String]) -> Option<(String, Option<String>)> {
    parse_request(args)
        .ok()
        .flatten()
        .map(|request| (request.prompt, request.document))
}

/// `ask` prefers cited library evidence for an implicit-library how-to; the
/// agent remains the code-example planner for `-p` and explicit targets.
pub(crate) fn maybe_run_ask(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(request) = parse_request(args)? else {
        return Ok(None);
    };
    if request.document.is_none()
        && crate::library::has_books()
        && crate::ask::asks_library_how_to(&request.prompt)
    {
        return Ok(None);
    }
    finish_request(request, None)
}

/// `root` is the global `--root` value lifted before argument routing.
pub(crate) fn maybe_run_with_root(
    args: &[String],
    root: Option<&Path>,
) -> Result<Option<ExitCode>, String> {
    let Some(mut request) = parse_request(args)? else {
        return Ok(None);
    };
    if let Some(root) = root {
        request.root = Some(root.to_path_buf());
    }
    finish_request(request, root)
}

fn finish_request(request: Request, root: Option<&Path>) -> Result<Option<ExitCode>, String> {
    // A machine answer is one envelope, a refusal included: an error on a
    // mutating request must not print prose to stderr and no JSON.
    let json = request.json;
    match run_request(request) {
        Ok(code) => Ok(code),
        Err(reason) if json => {
            let envelope = rheo_effect::Envelope::refused(
                None,
                rheo_effect::Basis::None,
                "unsupported_request",
                &reason,
                rheo_effect::Next::command("run rheo doctor to check the environment"),
            );
            crate::json_out::print_envelope(&envelope, root.unwrap_or(Path::new(".")));
            Ok(Some(ExitCode::from(1)))
        }
        Err(reason) => Err(reason),
    }
}

fn run_request(mut request: Request) -> Result<Option<ExitCode>, String> {
    // A feature request with a mechanism is rewritten to the quoted-source
    // clause the LSP mutation accepts before the code-plan classifier runs.
    let explanation = rheo_rust::request_loop(&request.prompt)
        .ok()
        .map(|(_, _, explanation)| explanation);
    match rheo_rust::lsp_request(&request.prompt) {
        // The quoted-source mutation edits a file in place, so it owns only a
        // target that already exists. A new file is the construct path's, which
        // writes and verifies it.
        Ok(Some(rewritten))
            if construct_target_exists(&request.prompt, request.root.as_deref()) =>
        {
            request.prompt = rewritten;
            // A machine answer is one JSON value: the plan result carries the
            // claim, so no prose may precede it.
            if let Some(explanation) = explanation
                && !request.json
            {
                println!("claim: {explanation}");
            }
        }
        Ok(_) => {}
        // A multi-sentence spec is the composed construct's (P5.1 slice 2):
        // the LSP mutation reads one mechanism, so its refusal must not
        // pre-empt the composition law, which refuses by clause name itself.
        Err(reason) if composed_remainder(&request.prompt).is_some() => {
            let _ = reason;
        }
        Err(reason) => return Err(format!("refused: {reason}")),
    }
    let registry = CliRegistry::load();
    match route::classify(&request.prompt).intent() {
        Intent::Question | Intent::Repair | Intent::Profile | Intent::Courtesy => return Ok(None),
        Intent::Unsupported => {
            // A certified construct: the request projects to a spec, the
            // emitted body re-projects to that spec, and the function is
            // written whole. A request outside the grammar refuses.
            if let Some(code) = adapter_construct(&request)? {
                return Ok(Some(code));
            }
            return Err(format!(
                "refused: no attested code plan for `{}`; name a file and an attested source",
                request.prompt
            ));
        }
        // A construction the grammar does not recognize names its goal
        // boundary. `ask` answers the same sentence in the one envelope before
        // this driver runs; a bare `-p` keeps the readable sentence.
        Intent::Construct
            if !rheo_build::claims(&crate::plugin_host::clean_action_prompt(&request.prompt)) =>
        {
            // An authoring verb owns a sentence the build grammar does not
            // recognize; the language adapters get the first attempt, and the
            // goal boundary is the named refusal after them.
            if let Some(code) = adapter_construct(&request)? {
                return Ok(Some(code));
            }
            return Err(format!("refused: {}", rheo_build::refusal(&request.prompt)));
        }
        Intent::Action | Intent::Construct => {}
        // The reader/transform intents are answered before this driver; an
        // unclassified sentence keeps the action planner's attempt.
        Intent::Compact
        | Intent::AuditLogic
        | Intent::Transform
        | Intent::Refuse
        | Intent::Other => {}
    }

    let root = request.root.clone().unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&root).map_err(|error| format!("{}: {error}", root.display()))?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;

    // An explicit source in the sentence wins over the scoped document.
    if let Some(path) = rheo_build::source_path(&request.prompt) {
        request.document = Some(path);
    }
    let document_path = request.document.as_deref().map(|path| {
        let path = Path::new(path);
        if path.is_absolute() || path.exists() {
            path.to_path_buf()
        } else {
            root.join(path)
        }
    });
    // An explicit document is one candidate. A code-example request resolves
    // multiple candidate books (name-matched first, then BM25) and tries each
    // until one has a matching example; an unrelated first book must not end
    // the search.
    let mut candidates: Vec<(Option<String>, PathBuf)> = Vec::new();
    if let Some(path) = &document_path {
        candidates.push((None, path.clone()));
    } else if plugin_bash::needs_evidence(&crate::plugin_host::clean_action_prompt(&request.prompt))
        && crate::library::has_books()
        && !rheo_build::claims(&crate::plugin_host::clean_action_prompt(&request.prompt))
    {
        let resolved = match crate::library::resolve_basis_candidates(&request.prompt, request.top)
        {
            Ok(resolved) => resolved,
            // With a library present, a how-to code request that cannot name
            // a basis book falls through to the evidence reader instead of
            // dying before it can search the library. No library keeps the
            // original documented-source refusal.
            Err(_) if crate::ask::asks_how_to(&request.prompt) => return Ok(None),
            Err(reason) => return Err(reason),
        };
        for (label, path) in resolved {
            candidates.push((Some(label), path));
        }
    } else {
        candidates.push((None, PathBuf::new()));
    }

    let help = |cmd: &str, modifier: &str| registry.lookup_command_flags(cmd, modifier);
    let mut plan = None;
    let mut last_error: Option<String> = None;
    for (label, path) in candidates {
        let doc_text = if path.as_os_str().is_empty() {
            None
        } else {
            Some(ask::load_document(
                &path.to_string_lossy(),
                request.cache_dir.as_deref(),
                request.refresh,
            )?)
        };
        let pages: Vec<plugin_bash::Page> = doc_text
            .as_deref()
            .map(|text| {
                ask::parse_pages(text)
                    .into_iter()
                    .map(|page| plugin_bash::Page {
                        number: page.number,
                        text: page.text,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let document = if path.as_os_str().is_empty() {
            None
        } else {
            Some(path.to_string_lossy().into_owned())
        };
        let ctx = ActionContext {
            prompt: &request.prompt,
            root: &root,
            pages: &pages,
            document: document.as_deref(),
            help: &help,
        };
        match registry.plan_action(&ctx) {
            Some(Ok(found)) => {
                if let Some(label) = &label {
                    eprintln!("basis document: {label}");
                }
                plan = Some(found);
                break;
            }
            Some(Err(PlanFailure::Help(error))) => {
                // The shell planner could not resolve a flag; offer the cited
                // --help surface, or return the error if nothing is attested.
                if let Some(fallback) = registry.resolve_fallback(&FallbackContext {
                    question: &request.prompt,
                    document: None,
                    suggest: false,
                }) {
                    eprintln!("help: {}", fallback.source);
                    for (line, quote) in fallback.lines {
                        println!("  {line} — {quote}");
                    }
                    return Ok(Some(ExitCode::SUCCESS));
                }
                return Err(error);
            }
            // Try the next book when this one has no matching code example;
            // other code-intelligence refusals are hard.
            Some(Err(PlanFailure::Refuse(error)))
                if label.is_some() && error.contains("no code example") =>
            {
                last_error = Some(error);
            }
            Some(Err(PlanFailure::Refuse(error))) => return Err(error),
            None => {
                last_error = Some(format!(
                    "refused: no attested plan for `{}`; name a file and an attested source",
                    request.prompt
                ));
                if label.is_some() {
                    continue;
                }
                break;
            }
        }
    }
    let Some(plan) = plan else {
        if crate::ask::asks_how_to(&request.prompt)
            && last_error
                .as_deref()
                .is_some_and(|error| error.contains("no code example"))
        {
            return Ok(None);
        }
        return Err(last_error.unwrap_or_else(|| {
            format!(
                "refused: no attested plan for `{}`; name a file and an attested source",
                request.prompt
            )
        }));
    };
    let verifier = registry.verifier(&root);
    run_plan(&request, &root, plan, verifier)
}

/// The value of a flag that takes one argument: the next token, with the
/// flag's own error, and the two-step index advance. One template, one row
/// per flag (the arm inversion).
fn parse_request(args: &[String]) -> Result<Option<Request>, String> {
    let Some(common) = crate::route::parse_common(args)? else {
        return Ok(None);
    };
    let root = common.root;
    let mut document = None;
    let mut yes = common.yes;
    let mut cache_dir = None;
    let mut refresh = false;
    let mut top = 5usize;
    let mut verify = true;
    let mut test = None;

    let mut index = 0usize;
    while index < common.rest.len() {
        match common.rest[index].as_str() {
            "--yes" | "-y" => {
                yes = true;
                index += 1;
            }
            "--refresh" => {
                refresh = true;
                index += 1;
            }
            "--no-verify" | "--no-check" => {
                verify = false;
                index += 1;
            }
            "--document" => {
                document = Some(rheo_read::flag_value(
                    &common.rest,
                    &mut index,
                    "--document",
                    "a file",
                )?)
            }
            "--cache-dir" => {
                cache_dir = Some(rheo_read::flag_value(
                    &common.rest,
                    &mut index,
                    "--cache-dir",
                    "a path",
                )?)
            }
            "--top" => {
                let value = common
                    .rest
                    .get(index + 1)
                    .ok_or_else(|| "`--top` requires a number".to_string())?;
                top = value
                    .parse()
                    .map_err(|_| "`--top` requires a positive number".to_string())?;
                if top == 0 {
                    return Err("`--top` requires a positive number".to_string());
                }
                index += 2;
            }
            "--test" => {
                test = Some(rheo_read::flag_value(
                    &common.rest,
                    &mut index,
                    "--test",
                    "a command",
                )?)
            }
            "--agent" => {
                return Err("`--agent` was removed; action prompts are detected \
                     automatically (see `rheo ask --help`)"
                    .to_string());
            }
            // Every other flag belongs to the normal ask surface. Defer rather
            // than rejecting it here.
            _ => return Ok(None),
        }
    }

    let mut prompts = Vec::new();
    for prompt in common.prompts {
        let cleaned = crate::plugin_host::clean_action_prompt(&prompt);
        if plugin_bash::recognizes(&cleaned) || plugin_lsp::detects(&cleaned) {
            prompts.push(prompt);
        } else if let Some((path, cleaned)) = ask::document_in_question(&prompt) {
            document.get_or_insert_with(|| path.display().to_string());
            if !cleaned.is_empty() {
                prompts.push(cleaned);
            }
        } else {
            prompts.push(prompt);
        }
    }
    let mut words = Vec::new();
    for value in common.positionals {
        if document.is_none() && ask::is_document_file(Path::new(&value)) {
            document = Some(value);
        } else if document.is_none()
            && let Some((path, cleaned)) = ask::document_in_question(&value)
        {
            document = Some(path.display().to_string());
            if !cleaned.is_empty() {
                words.push(cleaned);
            }
        } else {
            words.push(value);
        }
    }
    if !words.is_empty() {
        prompts.insert(0, words.join(" "));
    }
    let prompt = prompts
        .into_iter()
        .map(|prompt| prompt.trim().to_string())
        .filter(|prompt| !prompt.is_empty())
        .collect::<Vec<_>>()
        .join(" and ");
    if prompt.is_empty() {
        return Ok(None);
    }
    Ok(Some(Request {
        prompt,
        root,
        document,
        yes,
        json: common.json,
        cache_dir,
        refresh,
        top,
        verify,
        test,
        session: common.session,
        sandbox: common.sandbox,
    }))
}

/// The host services a step may use. The sandbox, root, and current directory
/// stay here; a step never spawns a process itself.
struct CliHost {
    root: PathBuf,
    cwd: PathBuf,
    sandbox: SandboxPolicy,
}

impl CliHost {
    fn new(root: &Path, sandbox: SandboxPolicy) -> Self {
        Self {
            root: root.to_path_buf(),
            cwd: root.to_path_buf(),
            sandbox,
        }
    }
}

impl StepHost for CliHost {
    fn root(&self) -> &Path {
        &self.root
    }

    fn cwd(&self) -> &Path {
        &self.cwd
    }

    fn sandbox(&self) -> SandboxPolicy {
        self.sandbox
    }

    fn set_cwd(&mut self, cwd: PathBuf) {
        self.cwd = cwd;
    }

    fn run_command(&mut self, command: &str) -> Result<CommandOutput, String> {
        let output = plugin_bash::run_sandboxed(&self.root, &self.cwd, command, self.sandbox)?;
        Ok(CommandOutput {
            exit: output.status.code().unwrap_or(1),
            stdout: String::from_utf8_lossy(&output.stdout)
                .trim_end()
                .to_string(),
            stderr: String::from_utf8_lossy(&output.stderr)
                .trim_end()
                .to_string(),
        })
    }

    fn read_file(&self, path: &Path) -> Result<String, String> {
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
    }

    fn path_exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }
}

#[derive(Default)]
struct Execution {
    exit: i32,
    stdout: String,
    stderr: String,
    checks: Vec<plugin_api::CheckReport>,
    verified: bool,
    edits: Vec<(PathBuf, usize)>,
}

fn run_plan(
    request: &Request,
    root: &Path,
    plan: Plan,
    verifier: Option<&dyn Verifier>,
) -> Result<Option<ExitCode>, String> {
    // Edits are planned against the pre-execution snapshot. A shell step before
    // an edit could change the file and make the later range stale.
    let mut seen_shell = false;
    for step in &plan {
        if step.command().is_some() {
            seen_shell = true;
        } else if step.as_edit().is_some() && seen_shell {
            return Err("place all code edits before shell steps in one prompt".to_string());
        }
    }
    // Edits from one snapshot apply together; line ranges stay consistent.
    let steps = plugin_api::coalesce(plan);
    // A generated empty value whose type's `Default` calls the constructor
    // would recurse (`new` -> `default` -> `new`). Refuse before any edit,
    // whichever route built the plan.
    if let Some(reason) = default_cycle_guard(&steps, root) {
        return Err(reason);
    }
    let plan_id = crate::undo::plan_id();
    // Capture the plan's precondition (before bytes) and workspace snapshot so
    // an edit run records the same `change-plan/v1` receipt as ChangePlan.
    let mut initial_files: BTreeMap<PathBuf, Option<String>> = BTreeMap::new();
    for edit in steps.iter().flat_map(|step| step.edit_steps()) {
        for file in &edit.files {
            let full = if file.path.is_absolute() {
                file.path.clone()
            } else {
                root.join(&file.path)
            };
            let relative = full
                .strip_prefix(root)
                .map(Path::to_path_buf)
                .unwrap_or_else(|_| file.path.clone());
            let before = std::fs::read_to_string(&full).ok();
            initial_files.entry(relative).or_insert(before);
        }
    }
    let snapshot_before = rheo_host::session::ProjectSession::open(root)
        .map(|session| session.snapshot_id().to_string())
        .unwrap_or_default();

    let read_only = !steps.is_empty() && steps.iter().all(|step| step.is_read_only());
    let needs_sandbox = steps.iter().any(|step| step.command().is_some())
        || (request.verify && steps.iter().any(|step| step.needs_verification()));
    if needs_sandbox {
        plugin_bash::require_sandbox(request.sandbox)?;
    }

    // Read-only reports are observations, not actions: print and exit.
    if read_only {
        if request.json {
            // The same envelope: a report is an answer, its plan the witnesses.
            let mut rows: Vec<Json> = Vec::new();
            for (index, step) in steps.iter().enumerate() {
                let value = api_json(step.json());
                let title =
                    json_detail(&value, "title").unwrap_or_else(|| format!("step {}", index + 1));
                let label = if index == 0 { "answer" } else { "witness" };
                // A report's answer is the artifact's own bytes, never the
                // notes about it; an older report step falls back to its lines.
                let detail = if index == 0 {
                    json_detail(&value, "artifact")
                        .or_else(|| json_lines(&value))
                        .unwrap_or(title)
                } else {
                    title
                };
                rows.push(Json::object(vec![
                    ("label", Json::string(label)),
                    ("detail", Json::string(&detail)),
                    ("step", value),
                ]));
            }
            let rows: Vec<plugin_api::Json> = rows.iter().map(ask::plugin_json).collect();
            // A construction is a declared goal, not an observed page: the
            // basis is declared, and there is no file target until it is
            // written.
            let mut envelope =
                rheo_effect::Envelope::rows(None, rheo_effect::Basis::Declared, rows);
            envelope.reason_code = "reported".to_string();
            crate::json_out::print_envelope(&envelope, root);
        } else {
            print_plan("", &steps);
            println!("  plan: {plan_id}");
        }
        return Ok(Some(ExitCode::SUCCESS));
    }

    if request.json && !request.yes {
        // A plan waiting for approval is still one envelope: the answer says
        // what is next, and the steps are the witnesses.
        let mut rows: Vec<Json> = Vec::new();
        for (index, step) in steps.iter().enumerate() {
            let value = api_json(step.json());
            let title =
                json_detail(&value, "title").unwrap_or_else(|| format!("step {}", index + 1));
            let label = if index == 0 { "answer" } else { "witness" };
            rows.push(Json::object(vec![
                ("label", Json::string(label)),
                ("detail", Json::string(&title)),
                ("step", value),
            ]));
        }
        let rows: Vec<plugin_api::Json> = rows.iter().map(ask::plugin_json).collect();
        let mut envelope = rheo_effect::Envelope::rows(None, rheo_effect::Basis::None, rows);
        envelope.reason_code = "confirmation_required".to_string();
        envelope.next = vec!["--yes".to_string()];
        crate::json_out::print_envelope(&envelope, root);
        return Ok(Some(ExitCode::from(1)));
    }

    if !request.json {
        print_plan("plan", &steps);
        println!("  plan: {plan_id}");
        println!("  root: {}", root.display());
        println!("  sandbox: {}", request.sandbox.label());
    }

    if !request.yes {
        eprint!("Proceed? [y/N]: ");
        io::stderr().flush().ok();
        let mut line = String::new();
        io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|error| format!("stdin: {error}"))?;
        if !matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            println!("aborted: no commands executed");
            return Ok(Some(ExitCode::from(1)));
        }
    }

    let session = crate::undo::session_id(request.session.as_deref());
    let pure_edits = !steps.is_empty()
        && steps.iter().all(|step| !step.edit_steps().is_empty())
        && steps.iter().all(|step| step.command().is_none())
        && request.test.is_none();
    if pure_edits {
        let (execution, verification, behavior, receipt_path) = run_change_plan_edits(
            request,
            root,
            &steps,
            verifier,
            &plan_id,
            &session,
            &snapshot_before,
            &initial_files,
        )?;
        return report_execution(
            request,
            root,
            &steps,
            &plan_id,
            execution,
            verification,
            behavior,
            receipt_path,
            &snapshot_before,
        );
    }
    let mut paths = BTreeSet::new();
    let mut opaque = false;
    for step in &steps {
        for edit in step.edit_steps() {
            for file in &edit.files {
                paths.insert(file.path.clone());
            }
        }
        if step.command().is_some() {
            opaque = true;
        }
    }
    let mut backup = if opaque {
        Some(crate::undo::Backup::capture_tree(root, &session, &plan_id)?)
    } else if paths.is_empty() {
        None
    } else {
        Some(crate::undo::Backup::capture(
            root,
            &session,
            &plan_id,
            &paths.into_iter().collect::<Vec<_>>(),
            opaque,
        )?)
    };

    let mut host = CliHost::new(root, request.sandbox);
    let mut execution = Execution {
        verified: true,
        ..Execution::default()
    };
    let mut failed_shell: Option<String> = None;
    for step in &steps {
        match step.execute(&mut host) {
            Ok(outcome) => {
                append_output(&mut execution.stdout, &outcome.stdout);
                append_output(&mut execution.stderr, &outcome.stderr);
                execution.checks.extend(outcome.checks);
                execution.edits.extend(outcome.edits);
                execution.exit = outcome.exit;
                if !outcome.verified {
                    failed_shell = step.command().map(str::to_string);
                    execution.verified = false;
                    break;
                }
            }
            Err(error) => {
                execution.verified = false;
                execution.exit = 1;
                append_output(&mut execution.stderr, &error);
                break;
            }
        }
    }

    let mut verification = VerifyOutcome::skipped();
    // A plan that explicitly runs `cargo check` marks the execution failed
    // before the gate can repair it; that check is the gate's cue, not a
    // terminal failure. Other failed commands still stop here.
    let check_failed = failed_shell
        .as_deref()
        .is_some_and(|command| command.contains("cargo check"));
    if request.verify
        && (execution.verified || check_failed)
        && steps.iter().any(|step| step.needs_verification())
        && let Some(verifier) = verifier
    {
        // The compiler that judges a construct is the one where the file
        // lives: a target in another crate (a tmpagent project, a second
        // workspace) is checked in that crate, not in the request's root.
        let verify_root = verify_root(request, root);
        match verify_and_repair(request, &verify_root, verifier) {
            Ok(outcome) => {
                execution.edits.extend(
                    outcome
                        .applied
                        .iter()
                        .flat_map(|applied| applied.files.iter().cloned()),
                );
                if outcome.ok && check_failed {
                    execution.verified = true;
                    execution.exit = 0;
                } else if !outcome.ok {
                    execution.verified = false;
                    execution.exit = 1;
                    // A check that rejects the body must not leave it: the
                    // mutation is applied before the compiler speaks, so the
                    // pre-edit files are restored here.
                    if let Some(backup) = &backup {
                        backup.restore(root)?;
                        if !request.json {
                            println!("reverted: the edit did not verify");
                        }
                    }
                }
                verification = outcome;
            }
            Err(error) => {
                execution.verified = false;
                execution.exit = 1;
                verification = VerifyOutcome::error(error);
            }
        }
    }

    // Existing tests are part of verification: an edit that compiles but
    // breaks the crate's own tests reverts (see below), unless the user
    // named their own test command, whose failure keeps the old contract.
    let auto_command = if request.test.is_none() {
        if crate_has_tests(&verify_root(request, root)) {
            Some("cargo test --lib --tests".to_string())
        } else if let Some(command) = ts_test_command(&verify_root(request, root)) {
            Some(command)
        } else if py_has_tests(&verify_root(request, root)) {
            Some("python3 -m unittest discover".to_string())
        } else {
            None
        }
    } else {
        None
    };
    let auto_test = auto_command.is_some() && request.verify && execution.verified;
    let behavior: Option<BehaviorOutcome> = if request.verify
        && execution.verified
        // `--lib --tests` skips doctests: rustdoc cannot create its temp
        // directory inside the read-only sandbox, and the compile gate
        // (`cargo check --tests`) already judged lib+integration targets.
        && let Some(command) = request.test.as_deref().or(auto_command.as_deref())
    {
        let mut host = CliHost::new(root, request.sandbox);
        match host.run_command(command) {
            Ok(output) => {
                // An empty suite proves nothing either way: a runner that
                // finds no tests exits non-zero, and calling that a failure
                // reverts a sound edit. It is Unknown, not a failure.
                let combined = format!("{}{}", output.stdout, output.stderr).to_lowercase();
                let empty = suite_is_empty(&combined);
                let ok = output.exit == 0 || empty;
                if !ok {
                    execution.verified = false;
                    execution.exit = output.exit.max(1);
                }
                Some(BehaviorOutcome {
                    command: command.to_string(),
                    exit: output.exit,
                    stdout: output.stdout,
                    stderr: output.stderr,
                    ok,
                    empty,
                })
            }
            Err(error) => {
                execution.verified = false;
                execution.exit = 1;
                Some(BehaviorOutcome {
                    command: command.to_string(),
                    exit: 1,
                    stdout: String::new(),
                    stderr: error,
                    ok: false,
                    empty: false,
                })
            }
        }
    } else {
        None
    };

    if auto_test
        && behavior.as_ref().is_some_and(|outcome| !outcome.ok)
        && let Some(backup) = &backup
    {
        backup.restore(root)?;
        if !request.json {
            println!("reverted: the edit broke existing tests");
        }
        execution.verified = false;
        execution.exit = 1;
    }
    if let Some(backup) = &mut backup {
        backup.finish(root)?;
    }

    let mut receipt_path: Option<PathBuf> = None;
    if !initial_files.is_empty() {
        let status = if execution.verified {
            "applied"
        } else {
            "restored"
        };
        let snapshot_after = rheo_host::session::ProjectSession::open(root)
            .map(|session| session.snapshot_id().to_string())
            .unwrap_or_default();
        let oracle_command = request
            .test
            .clone()
            .or(auto_command.clone())
            .unwrap_or_else(|| "cargo check".to_string());
        let oracle_error = if execution.verified {
            None
        } else if !execution.stderr.trim().is_empty() {
            Some(execution.stderr.trim().to_string())
        } else if let Some(behavior) = &behavior
            && !behavior.ok
        {
            Some(format!(
                "{} failed (exit {})",
                behavior.command, behavior.exit
            ))
        } else {
            Some(format!("the plan did not verify (exit {})", execution.exit))
        };
        let mut rows = Vec::new();
        for (relative, before) in &initial_files {
            let full = root.join(relative);
            let after = std::fs::read_to_string(&full).ok();
            let kind = if before.is_some() {
                rheo_code::proposal::Kind::Update
            } else {
                rheo_code::proposal::Kind::Generate
            };
            let diff = rheo_host::docdrift::unified_diff(
                relative,
                before.as_deref().unwrap_or(""),
                after.as_deref().unwrap_or(""),
            );
            rows.push(
                rheo_code::proposal::Change::new(
                    kind,
                    rheo_code::proposal::Citation::new(relative.clone(), 1, request.prompt.clone()),
                    rheo_code::proposal::Citation::new(
                        relative.clone(),
                        1,
                        format!("agent edit {}", relative.display()),
                    ),
                    diff,
                    rheo_code::proposal::ProposalBasis::Observed,
                    Default::default(),
                    rheo_code::proposal::Oracle::Command(oracle_command.clone()),
                )
                .with_files(vec![rheo_code::proposal::FileChange {
                    path: relative.clone(),
                    before: before.clone(),
                    after,
                }]),
            );
        }
        let undo_dir = root.join(".rheo/undo").join(&session).join(&plan_id);
        if let Ok(path) = crate::plan::record_edit_receipt(
            root,
            &session,
            &plan_id,
            rows,
            status,
            &oracle_command,
            oracle_error.as_deref(),
            &initial_files,
            &snapshot_before,
            &snapshot_after,
            &undo_dir,
        ) {
            receipt_path = Some(path);
        }
    }

    report_execution(
        request,
        root,
        &steps,
        &plan_id,
        execution,
        verification,
        behavior,
        receipt_path,
        &snapshot_before,
    )
}

type ChangeEditPlan = (Vec<rheo_code::proposal::Change>, Vec<(PathBuf, usize)>);
type EditRunResult = (
    Execution,
    VerifyOutcome,
    Option<BehaviorOutcome>,
    Option<PathBuf>,
);

fn planned_edit_rows(
    root: &Path,
    steps: &[Box<dyn StepKind>],
    request: &Request,
) -> Result<ChangeEditPlan, String> {
    let mut by_file: BTreeMap<PathBuf, Vec<plugin_api::TextEdit>> = BTreeMap::new();
    for edit in steps.iter().flat_map(|step| step.edit_steps()) {
        for file in &edit.files {
            if file.edits.is_empty() {
                continue;
            }
            let candidate = if file.path.is_absolute() {
                file.path.clone()
            } else {
                root.join(&file.path)
            };
            let path = candidate
                .canonicalize()
                .map_err(|error| format!("{}: {error}", candidate.display()))?;
            if !path.starts_with(root) {
                return Err(format!(
                    "edit path `{}` escapes the workspace root",
                    path.display()
                ));
            }
            by_file.entry(path).or_default().extend(file.edits.clone());
        }
    }
    if by_file.is_empty() {
        return Err("no edits to apply".to_string());
    }
    let explanation = rheo_rust::request_loop(&request.prompt)
        .ok()
        .map(|(_, _, explanation)| explanation)
        .filter(|explanation| !explanation.trim().is_empty())
        .unwrap_or_else(|| request.prompt.clone());
    let mut rows = Vec::new();
    let mut edits = Vec::new();
    for (path, file_edits) in &by_file {
        let relative = path
            .strip_prefix(root)
            .map_err(|_| format!("{} is outside {}", path.display(), root.display()))?
            .to_path_buf();
        let before = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let first_line = file_edits
            .iter()
            .map(|edit| edit.range.start.line as usize + 1)
            .min()
            .unwrap_or(1);
        let after = plugin_api::apply_edits(&before, file_edits)?;
        let language = rheo_code::code_reader::language_of(path);
        let before_names = rheo_code::code_reader::function_names(language, &before);
        let added_name = rheo_code::code_reader::function_names(language, &after)
            .into_iter()
            .find(|name| !before_names.contains(name));
        let code_sentence = added_name
            .as_deref()
            .and_then(|name| rheo_code::code_reader::explain(language, &after, name).ok())
            .filter(|sentence| !sentence.trim().is_empty())
            .unwrap_or_else(|| explanation.clone());
        let diff = rheo_host::docdrift::unified_diff(&relative, &before, &after);
        rows.push(
            rheo_code::proposal::Change::new(
                rheo_code::proposal::Kind::Update,
                rheo_code::proposal::Citation::new(relative.clone(), 1, explanation.clone()),
                rheo_code::proposal::Citation::new(relative.clone(), first_line, code_sentence),
                diff,
                rheo_code::proposal::ProposalBasis::Observed,
                Default::default(),
                rheo_code::proposal::Oracle::Command("cargo test".to_string()),
            )
            .with_files(vec![rheo_code::proposal::FileChange {
                path: relative,
                before: Some(before),
                after: Some(after),
            }]),
        );
        edits.push((path.clone(), file_edits.len()));
    }
    Ok((rows, edits))
}

#[allow(clippy::too_many_arguments)]
fn run_change_plan_edits(
    request: &Request,
    root: &Path,
    steps: &[Box<dyn StepKind>],
    verifier: Option<&dyn Verifier>,
    plan_id: &str,
    session: &str,
    snapshot_before: &str,
    initial_files: &BTreeMap<PathBuf, Option<String>>,
) -> Result<EditRunResult, String> {
    let (rows, edits) = planned_edit_rows(root, steps, request)?;
    let mut plan = crate::plan::ChangePlan::new(rows);
    plan.plan_id = plan_id.to_string();
    let expected = plan.plan_hash.clone();
    let auto_command = if crate_has_tests(&verify_root(request, root)) {
        Some("cargo test --lib --tests".to_string())
    } else if let Some(command) = ts_test_command(&verify_root(request, root)) {
        Some(command)
    } else if py_has_tests(&verify_root(request, root)) {
        Some("python3 -m unittest discover".to_string())
    } else {
        None
    };
    let mut execution = Execution {
        verified: true,
        edits,
        ..Execution::default()
    };
    let mut verification = VerifyOutcome::skipped();
    let mut behavior: Option<BehaviorOutcome> = None;
    let mut ran = false;
    let result = crate::plan::apply(
        &plan,
        root,
        Some(session),
        Some(&expected),
        &BTreeSet::new(),
        |_change| {
            if ran {
                return Ok(());
            }
            ran = true;
            if request.verify
                && steps.iter().any(|step| step.needs_verification())
                && let Some(verifier) = verifier
            {
                let verify_root = verify_root(request, root);
                match verify_and_repair(request, &verify_root, verifier) {
                    Ok(outcome) => {
                        let failed = !outcome.ok;
                        verification = outcome;
                        if failed {
                            execution.verified = false;
                            execution.exit = 1;
                            return Err("the edit did not verify".to_string());
                        }
                    }
                    Err(error) => {
                        execution.verified = false;
                        execution.exit = 1;
                        verification = VerifyOutcome::error(error.clone());
                        return Err(error);
                    }
                }
            }
            if request.verify
                && execution.verified
                && let Some(command) = request.test.as_deref().or(auto_command.as_deref())
            {
                let mut host = CliHost::new(root, request.sandbox);
                match host.run_command(command) {
                    Ok(output) => {
                        let combined = format!("{}{}", output.stdout, output.stderr).to_lowercase();
                        let empty = suite_is_empty(&combined);
                        let ok = output.exit == 0 || empty;
                        let outcome = BehaviorOutcome {
                            command: command.to_string(),
                            exit: output.exit,
                            stdout: output.stdout,
                            stderr: output.stderr,
                            ok,
                            empty,
                        };
                        behavior = Some(outcome);
                        if !ok {
                            execution.verified = false;
                            execution.exit = output.exit.max(1);
                            return Err(format!("{command} failed (exit {})", output.exit));
                        }
                    }
                    Err(error) => {
                        execution.verified = false;
                        execution.exit = 1;
                        behavior = Some(BehaviorOutcome {
                            command: command.to_string(),
                            exit: 1,
                            stdout: String::new(),
                            stderr: error.clone(),
                            ok: false,
                            empty: false,
                        });
                        return Err(error);
                    }
                }
            }
            Ok(())
        },
    );
    let _ = (snapshot_before, initial_files);
    match result {
        Ok(applied) => Ok((execution, verification, behavior, Some(applied.receipt))),
        Err(refusal) => {
            execution.verified = false;
            execution.exit = 1;
            let receipt = refusal
                .detail
                .split_once("(receipt ")
                .and_then(|(_, rest)| rest.strip_suffix(')'))
                .map(PathBuf::from);
            if execution.stderr.trim().is_empty() {
                append_output(&mut execution.stderr, &refusal.detail);
            }
            Ok((execution, verification, behavior, receipt))
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn report_execution(
    request: &Request,
    root: &Path,
    steps: &[Box<dyn StepKind>],
    plan_id: &str,
    execution: Execution,
    verification: VerifyOutcome,
    behavior: Option<BehaviorOutcome>,
    receipt_path: Option<PathBuf>,
    snapshot_before: &str,
) -> Result<Option<ExitCode>, String> {
    if request.json {
        let checks: Vec<Json> = execution
            .checks
            .iter()
            .map(|check| {
                Json::object(vec![
                    ("check", Json::string(&check.label)),
                    ("ok", Json::bool(check.ok)),
                ])
            })
            .collect();
        let edited: Vec<Json> = execution
            .edits
            .iter()
            .map(|(path, count)| {
                Json::object(vec![
                    ("path", Json::string(path.display().to_string())),
                    ("edits", Json::number(*count)),
                ])
            })
            .collect();
        let first = execution
            .edits
            .first()
            .map(|(path, _)| path.display().to_string());
        let detail = match (&first, execution.verified) {
            (Some(path), true) => format!("applied {path}"),
            (None, true) => "applied the plan".to_string(),
            (_, false) => {
                let base = format!("the plan did not verify (exit {})", execution.exit);
                receipt_path
                    .as_ref()
                    .map(|receipt| format!("{base}; receipt {}", receipt.display()))
                    .unwrap_or(base)
            }
        };
        let answer = Json::object(vec![
            ("label", Json::string("answer")),
            ("detail", Json::string(&detail)),
            ("verified", Json::bool(execution.verified)),
            ("exit", Json::number(execution.exit)),
            ("plan_id", Json::string(plan_id)),
            ("root", Json::string(root.display().to_string())),
            ("sandbox", Json::string(request.sandbox.label())),
            ("stdout", Json::string(&execution.stdout)),
            ("stderr", Json::string(&execution.stderr)),
            ("checks", Json::array(checks)),
            ("edits", Json::array(edited)),
            ("verification", verification.json()),
            (
                "behavior",
                behavior
                    .as_ref()
                    .map(BehaviorOutcome::json)
                    .unwrap_or_else(|| Json::object(vec![("status", Json::string("skipped"))])),
            ),
            (
                "receipt",
                receipt_path
                    .as_ref()
                    .map(|path| Json::string(path.display().to_string()))
                    .unwrap_or(Json::Null),
            ),
            ("snapshot_before", Json::string(snapshot_before)),
        ]);
        let mut rows = Vec::new();
        if execution.verified {
            rows.push(answer);
            for (index, step) in steps.iter().enumerate() {
                let value = api_json(step.json());
                let title =
                    json_detail(&value, "title").unwrap_or_else(|| format!("step {}", index + 1));
                rows.push(Json::object(vec![
                    ("label", Json::string("witness")),
                    ("detail", Json::string(&title)),
                    ("step", value),
                ]));
            }
        } else {
            rows.push(Json::object(vec![
                ("label", Json::string("failure")),
                ("detail", Json::string(&detail)),
            ]));
        }
        let source = match &first {
            Some(target) => rheo_effect::Basis::Explicit {
                target: target.clone(),
            },
            None => rheo_effect::Basis::None,
        };
        let rows: Vec<plugin_api::Json> = rows.iter().map(ask::plugin_json).collect();
        let mut envelope = rheo_effect::Envelope::rows(first, source, rows);
        envelope.reason_code = if execution.verified {
            "applied"
        } else {
            "not_applied"
        }
        .to_string();
        if !execution.verified {
            envelope = envelope.with_status(rheo_effect::Status::Refused);
            envelope.reason = detail.clone();
            envelope.next = vec!["inspect the diff, then re-run with --yes".to_string()];
        }
        crate::json_out::print_envelope(&envelope, root);
    } else {
        if !execution.stdout.is_empty() {
            println!("stdout: {}", execution.stdout);
        }
        if !execution.stderr.is_empty() {
            println!("stderr: {}", execution.stderr);
        }
        for (path, count) in &execution.edits {
            println!(
                "edited {}: {count} edit{}",
                path.strip_prefix(root).unwrap_or(path).display(),
                if *count == 1 { "" } else { "s" }
            );
        }
        verification.print();
        if let Some(behavior) = &behavior {
            behavior.print();
        }
        if let Some(receipt) = &receipt_path {
            println!("receipt: {}", receipt.display());
        }
        println!("exit: {}", execution.exit);
        for check in &execution.checks {
            println!(
                "verify {}: {}",
                check.label,
                if check.ok { "ok" } else { "FAILED" }
            );
        }
    }
    Ok(Some(if execution.verified {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }))
}

fn append_output(buffer: &mut String, text: &str) {
    let text = text.trim_end();
    if text.is_empty() {
        return;
    }
    if !buffer.is_empty() {
        buffer.push('\n');
    }
    buffer.push_str(text);
}

fn print_plan(title: &str, steps: &[Box<dyn StepKind>]) {
    if !title.is_empty() {
        println!("{title}:");
    }
    for (index, step) in steps.iter().enumerate() {
        let mut lines = step.preview().into_iter();
        if let Some(first) = lines.next() {
            if title.is_empty() {
                println!("{first}");
            } else {
                println!("  {}. {first}", index + 1);
            }
        }
        for line in lines {
            println!("     {line}");
        }
    }
}

fn print_preview(title: &str, step: &dyn StepKind) {
    println!("{title}:");
    let mut lines = step.preview().into_iter();
    if let Some(first) = lines.next() {
        println!("  {first}");
    }
    for line in lines {
        println!("     {line}");
    }
}

/// A report step's `lines` as one text: the artifact a report answers with.
fn json_lines(value: &Json) -> Option<String> {
    let Json::Object(fields) = value else {
        return None;
    };
    for (name, value) in fields {
        if name != "lines" {
            continue;
        }
        let Json::Array(items) = value else {
            continue;
        };
        let text = items
            .iter()
            .filter_map(|item| match item {
                Json::String(line) => Some(line.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

/// A field of a JSON object, for a witness row's `detail`.
fn json_detail(value: &Json, key: &str) -> Option<String> {
    let Json::Object(fields) = value else {
        return None;
    };
    fields.iter().find_map(|(name, value)| {
        if name != key {
            return None;
        }
        match value {
            Json::String(text) => Some(text.clone()),
            _ => None,
        }
    })
}

fn api_json(value: StepJson) -> Json {
    match value {
        StepJson::Null => Json::Null,
        StepJson::Bool(value) => Json::bool(value),
        StepJson::Number(value) => Json::Number(value),
        StepJson::String(value) => Json::string(value),
        StepJson::Array(values) => Json::array(values.into_iter().map(api_json).collect()),
        StepJson::Object(fields) => Json::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key, api_json(value)))
                .collect(),
        ),
    }
}

#[derive(Clone)]
struct VerifyOutcome {
    ok: bool,
    skipped: bool,
    aborted: bool,
    rounds: u32,
    diagnostics: Vec<plugin_api::Diagnostic>,
    repairs: Vec<plugin_api::EditStep>,
    applied: Vec<plugin_api::Applied>,
    note: Option<String>,
}

#[derive(Debug, Clone)]
struct BehaviorOutcome {
    command: String,
    exit: i32,
    stdout: String,
    stderr: String,
    ok: bool,
    /// The runner found no tests: the verdict is Unknown, not a failure.
    empty: bool,
}

impl BehaviorOutcome {
    fn json(&self) -> Json {
        Json::object(vec![
            (
                "status",
                Json::string(if self.empty {
                    "unknown"
                } else if self.ok {
                    "ok"
                } else {
                    "failed"
                }),
            ),
            ("command", Json::string(&self.command)),
            ("exit", Json::number(self.exit)),
            ("stdout", Json::string(&self.stdout)),
            ("stderr", Json::string(&self.stderr)),
            (
                "counterexample",
                Json::string(if self.ok { "" } else { &self.stderr }),
            ),
        ])
    }

    fn print(&self) {
        if self.empty {
            println!("verify: behavior: unknown, no tests ran ({})", self.command);
        } else if self.ok {
            println!("verify: behavior: ok ({})", self.command);
        } else {
            println!(
                "verify: behavior: failed (exit {}) ({})",
                self.exit, self.command
            );
            println!("counterexample:");
            let output = if self.stderr.is_empty() {
                &self.stdout
            } else {
                &self.stderr
            };
            if output.is_empty() {
                println!("  (no output; exit {})", self.exit);
            } else {
                for line in output.lines().take(12) {
                    println!("  {line}");
                }
            }
            println!("plan rejected");
        }
    }
}

impl VerifyOutcome {
    fn skipped() -> Self {
        Self {
            ok: true,
            skipped: true,
            aborted: false,
            rounds: 0,
            diagnostics: Vec::new(),
            repairs: Vec::new(),
            applied: Vec::new(),
            note: None,
        }
    }

    fn error(note: String) -> Self {
        Self {
            ok: false,
            skipped: false,
            aborted: false,
            rounds: 0,
            diagnostics: Vec::new(),
            repairs: Vec::new(),
            applied: Vec::new(),
            note: Some(note),
        }
    }

    fn print(&self) {
        if self.skipped {
            return;
        }
        if let Some(note) = &self.note {
            println!("verify: {note}");
            return;
        }
        if self.aborted {
            println!("verify: aborted by user");
            return;
        }
        if self.ok {
            println!(
                "verify: cargo check: ok{}",
                if self.rounds > 0 {
                    format!(
                        " ({} repair round{})",
                        self.rounds,
                        if self.rounds == 1 { "" } else { "s" }
                    )
                } else {
                    String::new()
                }
            );
        } else {
            println!(
                "verify: cargo check: {} error{}",
                self.diagnostics.len(),
                if self.diagnostics.len() == 1 { "" } else { "s" }
            );
            for diagnostic in self.diagnostics.iter().take(12) {
                println!("  {}", diagnostic.summary());
            }
            if self.repairs.is_empty() {
                println!("no compiler-suggested fix; stopping");
            }
        }
    }

    fn json(&self) -> Json {
        if self.skipped {
            return Json::object(vec![("status", Json::string("skipped"))]);
        }
        let errors: Vec<Json> = self
            .diagnostics
            .iter()
            .map(|diagnostic| {
                Json::object(vec![
                    ("message", Json::string(&diagnostic.message)),
                    (
                        "code",
                        diagnostic
                            .code
                            .as_ref()
                            .map(Json::string)
                            .unwrap_or(Json::Null),
                    ),
                    (
                        "file",
                        diagnostic
                            .file
                            .as_ref()
                            .map(|file| Json::string(file.display().to_string()))
                            .unwrap_or(Json::Null),
                    ),
                    (
                        "line",
                        diagnostic.line.map(Json::number).unwrap_or(Json::Null),
                    ),
                    (
                        "column",
                        diagnostic.column.map(Json::number).unwrap_or(Json::Null),
                    ),
                ])
            })
            .collect();
        let mut fields = vec![
            (
                "status",
                Json::string(if self.aborted {
                    "aborted"
                } else if self.ok {
                    "ok"
                } else {
                    "failed"
                }),
            ),
            ("rounds", Json::number(self.rounds)),
            ("errors", Json::array(errors)),
        ];
        if let Some(note) = &self.note {
            fields.push(("note", Json::string(note)));
        }
        Json::object(fields)
    }
}

const MAX_REPAIR_ROUNDS: u32 = 2;

/// Whether the crate at `root` carries tests an edit must not break:
/// an integration `tests/` file, or a `#[test]` anywhere under `src/`.
fn crate_has_tests(root: &Path) -> bool {
    fn walk(dir: &Path, depth: usize) -> bool {
        if depth == 0 {
            return false;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            if name == "target" {
                continue;
            }
            if path.is_dir() {
                if walk(&path, depth - 1) {
                    return true;
                }
            } else if path.extension().is_some_and(|ext| ext == "rs")
                && std::fs::read_to_string(&path).is_ok_and(|text| text.contains("#[test]"))
            {
                return true;
            }
        }
        false
    }
    walk(&root.join("tests"), 2) || walk(&root.join("src"), 4)
}

/// The package's own test script, when it is one simple command
/// (`node --test`, `bun test`): the auto-test gate runs exactly what the
/// project declares, and nothing with shell metacharacters in it.
fn ts_test_command(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join("package.json")).ok()?;
    let at = text.find("\"test\"")?;
    let rest = &text[at + 6..];
    let rest = &rest[rest.find(':')? + 1..];
    let rest = rest.trim_start().strip_prefix('"')?;
    let script = &rest[..rest.find('"')?];
    if script.is_empty()
        || !script.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(ch, ' ' | '-' | '_' | '.' | '/' | ':' | '=' | '@' | '+')
        })
    {
        return None;
    }
    Some(script.to_string())
}

/// A `test_*.py` / `*_test.py` under the root (bounded walk, build and
/// dependency directories skipped): the Python auto-test gate's evidence.
fn py_has_tests(root: &Path) -> bool {
    fn walk(dir: &Path, depth: usize) -> bool {
        if depth == 0 {
            return false;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if matches!(
                name.as_ref(),
                "target" | "node_modules" | ".git" | "__pycache__"
            ) {
                continue;
            }
            if path.is_dir() {
                if walk(&path, depth - 1) {
                    return true;
                }
            } else if name.starts_with("test_") && name.ends_with(".py")
                || name.ends_with("_test.py")
            {
                return true;
            }
        }
        false
    }
    walk(root, 3)
}

/// The directory whose `cargo check` judges the edited file: the crate that
/// owns the request's target, or the request root when it names no file.
fn verify_root(request: &Request, root: &Path) -> std::path::PathBuf {
    let Some(target) = construct_target(&request.prompt) else {
        return root.to_path_buf();
    };
    let target = Path::new(&target);
    let target = if target.is_absolute() {
        target.to_path_buf()
    } else {
        root.join(target)
    };
    target
        .parent()
        .and_then(crate_root)
        .unwrap_or_else(|| root.to_path_buf())
}

/// Apply one compiler repair round through the shared transaction spine:
/// one ChangePlan row per changed file, postcondition witness, receipt/undo.
fn apply_repair_plan(
    root: &Path,
    fix: &plugin_api::EditStep,
    session: &str,
) -> Result<plugin_api::Applied, String> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    let mut by_file: BTreeMap<PathBuf, Vec<plugin_api::TextEdit>> = BTreeMap::new();
    for file in &fix.files {
        if file.edits.is_empty() {
            continue;
        }
        let candidate = if file.path.is_absolute() {
            file.path.clone()
        } else {
            root.join(&file.path)
        };
        let path = candidate
            .canonicalize()
            .map_err(|error| format!("{}: {error}", candidate.display()))?;
        if !path.starts_with(&root) {
            return Err(format!(
                "edit path `{}` escapes the workspace root",
                path.display()
            ));
        }
        by_file
            .entry(path)
            .or_default()
            .extend(file.edits.iter().cloned());
    }
    if by_file.is_empty() {
        return Err("no edits to apply".to_string());
    }
    let mut rows = Vec::new();
    let mut expected = BTreeMap::new();
    let mut applied_files = Vec::new();
    let mut edits = 0usize;
    for (path, file_edits) in &by_file {
        let relative = path
            .strip_prefix(&root)
            .map_err(|_| format!("{} is outside {}", path.display(), root.display()))?
            .to_path_buf();
        let before = std::fs::read_to_string(path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let after = plugin_api::apply_edits(&before, file_edits)?;
        let diff = rheo_host::docdrift::unified_diff(&relative, &before, &after);
        rows.push(
            rheo_code::proposal::Change::new(
                rheo_code::proposal::Kind::Update,
                rheo_code::proposal::Citation::new(relative.clone(), 1, fix.title.clone()),
                rheo_code::proposal::Citation::new(relative.clone(), 1, fix.title.clone()),
                diff,
                rheo_code::proposal::ProposalBasis::Observed,
                Default::default(),
                rheo_code::proposal::Oracle::Command("postconditions".to_string()),
            )
            .with_files(vec![rheo_code::proposal::FileChange {
                path: relative.clone(),
                before: Some(before),
                after: Some(after.clone()),
            }]),
        );
        expected.insert(
            relative.display().to_string(),
            rheo_host::session::content_digest(after.as_bytes()),
        );
        applied_files.push((path.clone(), file_edits.len()));
        edits += file_edits.len();
    }
    let plan = crate::plan::ChangePlan::new(rows);
    let expected_hash = plan.plan_hash.clone();
    let spec = rheo_host::witness::OracleSpec::postconditions(expected);
    crate::plan::apply_with_witness(
        &plan,
        &root,
        Some(session),
        Some(&expected_hash),
        &BTreeSet::new(),
        &spec,
        Some(&[]),
    )
    .map_err(|refusal| format!("{}: {}", refusal.code, refusal.detail))?;
    Ok(plugin_api::Applied {
        files: applied_files,
        edits,
    })
}

fn record_verify_fix_outcome(
    request: &Request,
    status: &str,
    witness: &str,
    steps: Vec<String>,
    artifacts: Vec<String>,
) {
    let draft = rheo_host::outcome::OutcomeDraft::new(
        "fix",
        format!("verify:{}", request.prompt),
        status,
        witness,
    )
    .with_steps(steps)
    .with_artifacts(artifacts);
    if let Ok(dir) = rheo_host::model::model_dir(None) {
        let _ = rheo_host::outcome::record_outcome(Some(&dir), draft);
    }
}

fn verify_and_repair(
    request: &Request,
    root: &Path,
    verifier: &dyn Verifier,
) -> Result<VerifyOutcome, String> {
    let mut outcome = VerifyOutcome::skipped();
    outcome.skipped = false;
    let session = crate::undo::session_id(request.session.as_deref());
    loop {
        let check = verifier.check(root, request.sandbox)?;
        if check.ok {
            outcome.ok = true;
            outcome.diagnostics = check.diagnostics;
            if outcome.rounds > 0 {
                let artifacts: Vec<String> = outcome
                    .applied
                    .iter()
                    .flat_map(|applied| {
                        applied
                            .files
                            .iter()
                            .map(|(path, _)| path.display().to_string())
                    })
                    .collect();
                record_verify_fix_outcome(
                    request,
                    "verified",
                    "cargo_check:ok",
                    outcome
                        .repairs
                        .iter()
                        .map(|fix| format!("source:compiler:{}", fix.title))
                        .collect(),
                    artifacts,
                );
            }
            return Ok(outcome);
        }
        let check_witness = format!(
            "cargo_check:errors={}:{}",
            check.diagnostics.len(),
            rheo_host::learn::short_digest(
                &check
                    .diagnostics
                    .iter()
                    .map(|diagnostic| diagnostic.summary())
                    .collect::<Vec<_>>()
                    .join("|")
            )
        );
        let fix = match verifier.repair(root, &check) {
            Ok(Some(fix)) => fix,
            Ok(None) => {
                outcome.ok = false;
                outcome.diagnostics = check.diagnostics;
                if outcome.rounds > 0 {
                    record_verify_fix_outcome(
                        request,
                        "refused",
                        &check_witness,
                        outcome
                            .repairs
                            .iter()
                            .map(|fix| format!("source:compiler:{}", fix.title))
                            .collect(),
                        outcome
                            .applied
                            .iter()
                            .flat_map(|applied| {
                                applied
                                    .files
                                    .iter()
                                    .map(|(path, _)| path.display().to_string())
                            })
                            .collect(),
                    );
                }
                return Ok(outcome);
            }
            Err(error) => {
                if !request.json {
                    eprintln!("note: code actions unavailable: {error}");
                }
                outcome.ok = false;
                outcome.diagnostics = check.diagnostics;
                return Ok(outcome);
            }
        };
        if outcome.rounds >= MAX_REPAIR_ROUNDS {
            outcome.ok = false;
            outcome.diagnostics = check.diagnostics;
            return Ok(outcome);
        }
        if !request.json {
            println!(
                "verify: cargo check: {} error{}",
                check.diagnostics.len(),
                if check.diagnostics.len() == 1 {
                    ""
                } else {
                    "s"
                }
            );
            for diagnostic in check.diagnostics.iter().take(12) {
                println!("  {}", diagnostic.summary());
            }
            print_preview("repair", &fix);
        }
        if !request.yes {
            eprint!("Apply fixes? [y/N]: ");
            io::stderr().flush().ok();
            let mut line = String::new();
            io::stdin()
                .lock()
                .read_line(&mut line)
                .map_err(|error| format!("stdin: {error}"))?;
            if !matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
                outcome.aborted = true;
                outcome.ok = false;
                outcome.diagnostics = check.diagnostics;
                return Ok(outcome);
            }
        }
        let applied = apply_repair_plan(root, &fix, &session)?;
        outcome.applied.push(applied);
        outcome.repairs.push(fix);
        outcome.rounds += 1;
        outcome.diagnostics = check.diagnostics;
    }
}

/// Write a certified function into `src/` and report the claim and path.
/// Print a unified diff, capped: insight into what an apply changed
/// without flooding the transcript on large generations.
pub(crate) fn print_diff_capped(diff: &str) {
    const MAX: usize = 60;
    let lines: Vec<&str> = diff.lines().collect();
    if lines.len() <= MAX {
        print!("{diff}");
        if !diff.ends_with('\n') {
            println!();
        }
        return;
    }
    for line in &lines[..MAX] {
        println!("{line}");
    }
    println!("… ({} more diff lines)", lines.len() - MAX);
}

/// The declaration a module file needs in its crate root: `pub mod` for a
/// library, `mod` for a binary.
fn declaration_for(path: &Path) -> String {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let is_lib = path
        .parent()
        .map(|src| src.join("lib.rs").is_file())
        .unwrap_or(false);
    if is_lib {
        format!("pub mod {stem};")
    } else {
        format!("mod {stem};")
    }
}

/// Declare a freshly written module in its crate root. A new `src/foo.rs` is
/// unreachable until `mod foo;` exists, so a construct that writes a file the
/// crate never names would be a feature the program cannot call. Returns the
/// root file it edited, or `None` when the file is already a crate root, lives
/// outside a `src` directory, or is already declared.
fn planned_module_wiring(path: &Path, source: &str) -> Option<(PathBuf, String, String)> {
    let stem = path.file_stem()?.to_str()?.to_string();
    if stem == "lib" || stem == "main" {
        return None;
    }
    let src = path.parent()?;
    if src.file_name()? != "src" {
        return None;
    }
    let crate_dir = src.parent()?;
    if !crate_dir.join("Cargo.toml").is_file() {
        return None;
    }
    let lib = src.join("lib.rs");
    let root = if lib.is_file() {
        lib
    } else {
        let main = src.join("main.rs");
        main.is_file().then_some(main)?
    };
    let text = std::fs::read_to_string(&root).ok()?;
    let declared = |line: &str| {
        let line = line.trim();
        line.strip_prefix("pub mod ")
            .or_else(|| line.strip_prefix("mod "))
            .and_then(|rest| rest.strip_suffix(';'))
            .is_some_and(|name| name.trim() == stem)
    };
    if text.lines().any(declared) {
        return None;
    }
    let is_lib = root.file_name().and_then(|name| name.to_str()) == Some("lib.rs");
    let mut declaration = if is_lib {
        format!("pub mod {stem};")
    } else {
        format!("mod {stem};")
    };
    // The synthesized item carries the module's name (`src/g.rs` holds `g()`):
    // a caller writes `crate::g()`, so the item is re-exported at the root.
    if is_lib {
        let item = format!("pub fn {stem}(");
        let kind = format!("pub struct {stem}");
        if source.contains(&item) || source.contains(&kind) {
            declaration.push_str(&format!("\npub use {stem}::{stem};"));
        }
    }
    let mut next = text.clone();
    if !next.ends_with('\n') {
        next.push('\n');
    }
    next.push('\n');
    next.push_str(&declaration);
    next.push('\n');
    Some((root, text, next))
}

fn construct_plan_location(root: &Path, path: &Path) -> Result<(PathBuf, PathBuf), String> {
    crate::plan::location(root, path)
}

/// Whether a runner's output reports no test at all. Cargo prints one
/// `test result:` line per target, and a crate with a test-less lib and a
/// passing integration suite prints `0 passed` **and** `1 passed`; matching the
/// first `0 passed` alone calls a non-empty suite empty (measured: the
/// `g() -> i64` construct was reported `unknown, no tests ran` while its
/// contract test passed). Empty means every target reported zero, or nothing
/// reported at all.
fn suite_is_empty(combined: &str) -> bool {
    let lowered = combined.to_lowercase();
    let mut saw_result = false;
    let mut any_test = false;
    for line in lowered.lines() {
        let line = line.trim();
        if !line.starts_with("test result:") {
            continue;
        }
        saw_result = true;
        let tokens: Vec<&str> = line
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == ';'))
            .filter(|token| !token.is_empty())
            .collect();
        for (index, token) in tokens.iter().enumerate() {
            let token = token.trim_end_matches(';');
            if token != "passed" && token != "failed" {
                continue;
            }
            if index == 0 {
                continue;
            }
            let count = tokens[index - 1].trim_end_matches(';');
            if count.parse::<usize>().is_ok_and(|count| count > 0) {
                any_test = true;
            }
        }
    }
    if saw_result {
        return !any_test;
    }
    lowered.contains("ran 0 tests") || lowered.contains("no tests ran")
}

fn write_construct(
    root: &Path,
    extension: &str,
    name: &str,
    source: &str,
    explanation: &str,
    target: Option<&str>,
    json: bool,
) -> Result<PathBuf, String> {
    // The sentence's target wins; a construct writes a new file and never
    // silently lands somewhere else.
    let path = match target.map(str::trim).filter(|target| !target.is_empty()) {
        Some(target) => {
            let target = Path::new(target);
            if target.is_absolute() {
                target.to_path_buf()
            } else {
                root.join(target)
            }
        }
        None => root.join("src").join(format!("{name}.{extension}")),
    };
    let (plan_root, relative) = construct_plan_location(root, &path)?;
    // A named, existing file is the project context: append the function
    // after a backup, so the file's own declarations stay in scope.
    if path.exists() {
        let existing = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let signature = match extension {
            "ts" => format!("function {name}("),
            "py" => format!("def {name}("),
            _ => format!("fn {name}("),
        };
        if existing.contains(&signature) {
            return Err(format!(
                "`{name}` is already in {}; refuse to duplicate it",
                path.display()
            ));
        }
        // A composed source opens with its type declaration; appending a
        // second one shadows silently, so the duplicate refuses by name.
        let type_name = source.lines().next().and_then(|first| {
            let first = first.trim();
            ["pub struct ", "export class ", "class ", "struct "]
                .iter()
                .find_map(|prefix| first.strip_prefix(prefix))
                .map(|rest| {
                    rest.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                        .next()
                        .unwrap_or_default()
                        .to_string()
                })
        });
        if let Some(ty) = type_name
            && !ty.is_empty()
            && (existing.contains(&format!("struct {ty}"))
                || existing.contains(&format!("class {ty}")))
        {
            return Err(format!(
                "`{ty}` is already in {}; refuse to duplicate it",
                path.display()
            ));
        }
        let backup = path.with_extension(format!(
            "{}.rheo-backup",
            path.extension()
                .map(|ext| ext.to_string_lossy().to_string())
                .unwrap_or_default()
        ));
        // An import the file already declares is not repeated: the construct's
        // own import would shadow it and the compiler rejects the duplicate.
        let source = without_duplicate_imports(source, &existing);
        let before = existing.clone();
        let mut text = existing;
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push('\n');
        text.push_str(&source);
        // A file ends with a newline, as every formatter writes it.
        if !text.ends_with('\n') {
            text.push('\n');
        }
        let diff = rheo_host::docdrift::unified_diff(&path, &before, &text);
        let spec = rheo_host::witness::OracleSpec::postcondition(
            relative.display().to_string(),
            rheo_host::session::content_digest(text.as_bytes()),
        );
        std::fs::write(&backup, &before)
            .map_err(|error| format!("{}: {error}", backup.display()))?;
        crate::plan::apply_file_at_witness(
            &plan_root,
            &relative,
            Some(&before),
            &text,
            "construct append",
            &spec.id,
            &spec,
            Some(&[]),
        )
        .map_err(|refusal| format!("{}: {}", refusal.code, refusal.detail))?;
        let detail = format!(
            "appended to {} (backup {})",
            path.display(),
            backup.display()
        );
        if json {
            print_construct_envelope(&path, "appended", &detail, explanation);
        } else {
            println!("claim: {explanation}");
            println!("{detail}");
            print_diff_capped(&diff);
        }
        return Ok(path);
    }
    let diff = rheo_host::docdrift::unified_diff(&path, "", source);
    let wired = planned_module_wiring(&path, source);
    let mut files = vec![rheo_code::proposal::FileChange {
        path: relative.clone(),
        before: None,
        after: Some(source.to_string()),
    }];
    let mut rows = vec![
        rheo_code::proposal::Change::new(
            rheo_code::proposal::Kind::Generate,
            rheo_code::proposal::Citation::new(relative.clone(), 1, "construct".to_string()),
            rheo_code::proposal::Citation::new(relative.clone(), 1, name.to_string()),
            format!("construct {name} at {}", path.display()),
            rheo_code::proposal::ProposalBasis::Inferred,
            Default::default(),
            rheo_code::proposal::Oracle::Command("construct oracle".to_string()),
        )
        .with_files(vec![files[0].clone()]),
    ];
    let mut wired_root = None;
    if let Some((root_path, before, after)) = &wired
        && let Ok(trimmed) = root_path.strip_prefix(&plan_root)
    {
        let trimmed = trimmed.to_path_buf();
        let change = rheo_code::proposal::FileChange {
            path: trimmed.clone(),
            before: Some(before.clone()),
            after: Some(after.clone()),
        };
        files.push(change.clone());
        rows.push(
            rheo_code::proposal::Change::new(
                rheo_code::proposal::Kind::Update,
                rheo_code::proposal::Citation::new(trimmed.clone(), 1, "module wiring".to_string()),
                rheo_code::proposal::Citation::new(trimmed, 1, name.to_string()),
                format!("declare module `{name}` in {}", root_path.display()),
                rheo_code::proposal::ProposalBasis::Inferred,
                Default::default(),
                rheo_code::proposal::Oracle::Command("construct oracle".to_string()),
            )
            .with_files(vec![change]),
        );
        wired_root = Some(root_path.clone());
    }
    let plan = crate::plan::ChangePlan::new(rows);
    let expected = plan.plan_hash.clone();
    let paths: Vec<String> = files
        .iter()
        .map(|file| file.path.display().to_string())
        .collect();
    let command_crate = wired_root
        .as_deref()
        .and_then(|root_path| root_path.parent())
        .and_then(|src| src.parent())
        .or_else(|| path.parent().and_then(|src| src.parent()))
        .filter(|crate_dir| crate_dir.join("Cargo.toml").is_file());
    let spec = if let Some(crate_dir) = command_crate {
        let mut spec = rheo_host::witness::OracleSpec::command(
            "construct-check",
            "crate",
            vec![
                "cargo".to_string(),
                "check".to_string(),
                "--tests".to_string(),
                "--quiet".to_string(),
            ],
            paths,
            rheo_host::witness::BaselinePolicy::Strict,
            rheo_host::witness::RedRequirement::NotRequired,
        );
        if let Ok(relative) = crate_dir.strip_prefix(&plan_root)
            && !relative.as_os_str().is_empty()
        {
            spec = spec.with_cwd(relative.display().to_string());
        }
        spec
    } else {
        let expected = files
            .iter()
            .filter_map(|file| {
                file.after.as_ref().map(|after| {
                    (
                        file.path.display().to_string(),
                        rheo_host::session::content_digest(after.as_bytes()),
                    )
                })
            })
            .collect();
        rheo_host::witness::OracleSpec::postconditions(expected)
    };
    if let Err(refusal) = crate::plan::apply_with_witness(
        &plan,
        &plan_root,
        None,
        Some(&expected),
        &BTreeSet::new(),
        &spec,
        Some(&[]),
    ) {
        if refusal.code == "oracle" && command_crate.is_some() {
            return Err(format!(
                "the crate does not compile with {}: {}",
                path.display(),
                refusal.detail
            ));
        }
        return Err(format!("{}: {}", refusal.code, refusal.detail));
    }
    let detail = match wired_root {
        Some(root) => format!(
            "wrote {} (declared `{}` in {})",
            path.display(),
            declaration_for(&path),
            root.display()
        ),
        None => format!("wrote {}", path.display()),
    };
    if json {
        print_construct_envelope(&path, "constructed", &detail, explanation);
    } else {
        println!("claim: {explanation}");
        println!("{detail}");
        print_diff_capped(&diff);
    }
    Ok(path)
}

/// A construct's machine answer is the same envelope as every other: one
/// answer row, the file as the target, the claim as the witness of what was
/// constructed.
fn print_construct_envelope(path: &Path, code: &str, detail: &str, claim: &str) {
    let target = path.display().to_string();
    let row = Json::object(vec![
        ("label", Json::string("answer")),
        ("detail", Json::string(detail)),
        ("path", Json::string(&target)),
        ("claim", Json::string(claim)),
    ]);
    let row = ask::plugin_json(&row);
    let mut envelope = rheo_effect::Envelope::rows(
        Some(target.clone()),
        rheo_effect::Basis::Explicit { target },
        vec![row],
    );
    envelope.reason_code = code.to_string();
    crate::json_out::print_envelope(&envelope, path);
}

/// Language builtins a generated function may name without an import.
const TS_BUILTINS: &[&str] = &[
    "Array",
    "Boolean",
    "Date",
    "Error",
    "Exclude",
    "Extract",
    "JSON",
    "Map",
    "Math",
    "NonNullable",
    "Number",
    "Object",
    "Omit",
    "Partial",
    "Pick",
    "Promise",
    "Readonly",
    "Record",
    "Required",
    "ReturnType",
    "Set",
    "String",
];

/// The capitalized names a source references or declares.
fn ts_type_names(source: &str) -> Vec<String> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let ch = bytes[at] as char;
        if ch.is_ascii_uppercase() {
            let mut end = at + 1;
            while end < bytes.len()
                && ((bytes[end] as char).is_ascii_alphanumeric() || bytes[end] == b'_')
            {
                end += 1;
            }
            let before = source[..at].chars().rev().find(|ch| !ch.is_whitespace());
            if before != Some('.') {
                let name = &source[at..end];
                if !out.iter().any(|seen: &String| seen == name) {
                    out.push(name.to_string());
                }
            }
            at = end;
        } else {
            at += 1;
        }
    }
    out
}

fn ts_declares(source: &str, name: &str) -> bool {
    [
        "type ",
        "interface ",
        "class ",
        "enum ",
        "const ",
        "let ",
        "var ",
        "function ",
        "import ",
    ]
    .iter()
    .any(|cue| source.contains(&format!("{cue}{name}")))
}

fn ts_exports(source: &str, name: &str) -> bool {
    [
        format!("export type {name}"),
        format!("export interface {name}"),
        format!("export class {name}"),
        format!("export enum {name}"),
        format!("export const {name}"),
        format!("export function {name}"),
        format!("export {{ {name}"),
        format!("export {{{name}"),
        format!("export {{ {name},"),
        format!("export {{ {name} }}"),
        format!(" export {{ {name}"),
    ]
    .iter()
    .any(|pattern| source.contains(pattern))
}

/// The generated source with the imports it needs to type-check in the
/// project: a capitalized name that the function neither declares nor that is
/// a builtin is looked up among the sibling modules' exports. The nearest
/// declaring module wins; a name no module exports stays as written, and the
/// compiler is the authority on whether that is valid.
fn ts_with_imports(source: &str, target: Option<&Path>, root: &Path) -> String {
    let directory = target
        .and_then(|target| target.parent())
        .filter(|directory| directory.is_dir())
        .map(|directory| directory.to_path_buf())
        .unwrap_or_else(|| root.join("src"));
    // A name used only in the signature is a type: `import type` is the
    // spelling `verbatimModuleSyntax` requires, and it never emits a runtime
    // import for a type. A name the body uses is a value.
    let (signature, body) = source.split_at(source.find('{').unwrap_or(source.len()));
    let type_only = ts_type_names(signature)
        .into_iter()
        .filter(|name| !body.contains(name.as_str()))
        .collect::<Vec<_>>();
    let mut imports: Vec<(String, Vec<(String, bool)>)> = Vec::new();
    for name in ts_type_names(source) {
        if ts_declares(source, &name) || TS_BUILTINS.contains(&name.as_str()) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&directory) else {
            break;
        };
        let mut found = None;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|extension| extension.to_str()) != Some("ts") {
                continue;
            }
            if target.is_some_and(|target| target == path) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if ts_exports(&text, &name) {
                found = path
                    .file_stem()
                    .map(|stem| format!("./{}", stem.to_string_lossy()));
                break;
            }
        }
        if let Some(module) = found {
            let is_type = type_only.contains(&name);
            match imports.iter_mut().find(|(path, _)| *path == module) {
                Some((_, names)) => names.push((name, is_type)),
                None => imports.push((module, vec![(name, is_type)])),
            }
        }
    }
    let mut text = source.to_string();
    for (module, names) in imports {
        let values: Vec<&str> = names
            .iter()
            .filter(|(_, is_type)| !is_type)
            .map(|(name, _)| name.as_str())
            .collect();
        let types: Vec<&str> = names
            .iter()
            .filter(|(_, is_type)| *is_type)
            .map(|(name, _)| name.as_str())
            .collect();
        if !types.is_empty() {
            text = format!(
                "import type {{ {} }} from \"{}\";\n{}",
                types.join(", "),
                module,
                text
            );
        }
        if !values.is_empty() {
            text = format!(
                "import {{ {} }} from \"{}\";\n{}",
                values.join(", "),
                module,
                text
            );
        }
    }
    text
}

/// A generated module's import lines whose exact spelling is already in the
/// destination are dropped. A name imported twice is a compile error, and the
/// project's own import is the one that stays.
fn without_duplicate_imports(source: &str, existing: &str) -> String {
    // The name, not the line, is what a second import redeclares: a file's
    // `import type { Entry }` already imports `Entry`, so the generated
    // `import { Entry }` is a duplicate even though the text differs.
    let already: Vec<(String, Vec<String>)> = existing
        .lines()
        .filter_map(import_parts)
        .map(|(names, module)| (module.to_string(), names))
        .collect();
    let mut kept_lines = Vec::new();
    for line in source.lines() {
        let Some((names, module)) = import_parts(line) else {
            kept_lines.push(line.to_string());
            continue;
        };
        let missing: Vec<&String> = names
            .iter()
            .filter(|name| {
                !already
                    .iter()
                    .any(|(have_module, have)| have_module == module && have.contains(name))
            })
            .collect();
        if missing.is_empty() {
            continue;
        }
        if missing.len() == names.len() {
            kept_lines.push(line.to_string());
        } else {
            kept_lines.push(format!(
                "import {{ {} }} from \"{module}\";",
                missing
                    .iter()
                    .map(|name| name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    kept_lines.join("\n")
}

/// The names and module of an `import` line, with or without `type`.
fn import_parts(line: &str) -> Option<(Vec<String>, &str)> {
    let rest = line.trim().strip_prefix("import ")?;
    let rest = rest.strip_prefix("type ").unwrap_or(rest);
    let (names, rest) = rest.split_once(" from ")?;
    let names = names.trim().strip_prefix('{')?.strip_suffix('}')?;
    let module = rest.trim().trim_end_matches(';').trim().trim_matches('"');
    let names: Vec<String> = names
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect();
    (!names.is_empty() && !module.is_empty()).then_some((names, module))
}

/// The file a request names after ` to `, when it has an extension (the
/// target file); a trailing clause without one is not a path.
/// Appending to an existing file is a mutation, not a creation: without
/// consent (`--yes`) it previews — claim plus the full generated source,
/// nothing written — exactly like the planner's update steps. A new file
/// is the construct's own intent and writes. One gate for every adapter.
fn construct_preview_gate(
    request: &Request,
    root: &Path,
    target: Option<&str>,
    name: &str,
    extension: &str,
    source: &str,
    explanation: &str,
) -> Option<ExitCode> {
    if request.yes {
        return None;
    }
    let path = match target.map(str::trim).filter(|target| !target.is_empty()) {
        Some(target) if Path::new(target).is_absolute() => PathBuf::from(target),
        Some(target) => root.join(target),
        None => root.join("src").join(format!("{name}.{extension}")),
    };
    if !path.exists() {
        return None;
    }
    let detail = format!(
        "preview: would append to {} (re-run with --yes to apply)",
        path.display()
    );
    if request.json {
        print_construct_envelope(&path, "preview", &detail, explanation);
    } else {
        println!("claim: {explanation}");
        println!("{detail}\n{source}");
    }
    Some(ExitCode::SUCCESS)
}

/// A certified construct, tried by the language adapters. Returns `None`
/// when no adapter plan matches, so the caller keeps its own named refusal.
fn adapter_construct(request: &Request) -> Result<Option<ExitCode>, String> {
    let Some(root) = request.root.clone() else {
        return Err(
            "a certified request needs --root <dir>; no file is written without one".to_string(),
        );
    };
    let lower = request.prompt.to_lowercase();
    let target = construct_target(&request.prompt);
    // The target's extension decides the language; a word is the fallback when
    // no file is named (one law, many projections).
    let target_ts = target.as_deref().is_some_and(|file| {
        let file = file.to_ascii_lowercase();
        [".ts", ".tsx", ".js", ".jsx"]
            .iter()
            .any(|ext| file.ends_with(ext))
    });
    let typescript = target_ts || lower.contains("typescript") || lower.contains("javascript");
    if typescript {
        // The destination is the file the request names, not part of the
        // mechanism: strip it before the adapter reads the sentence.
        let prompt = codify(&without_destination(&request.prompt, target.as_deref()))
            .replace("TypeScript function", "function")
            .replace("typescript function", "function")
            .replace("JavaScript function", "function")
            .replace("javascript function", "function")
            // The literal wrapper is spelling, not a mechanism: the same
            // rule the Rust construct applies.
            .replace("returns a string that contains ", "returns ");
        // A multi-sentence spec composes in TypeScript too (P6.2): the same
        // `ComposedSpec`, spelled by this adapter, seated as one class.
        if let Some(rest) = composed_remainder(&prompt) {
            let composed = rheo_reason::adapter::project_composed_with_verbs(
                "request",
                &rest,
                &|word: &str| {
                    crate::code_prompts::claim_verbs().is_some_and(|forms| forms.contains(word))
                },
            )
            .map_err(|reason| format!("composed spec refused: {reason}"))?;
            let made = rheo_ts::synth_composed(&composed)
                .map_err(|reason| format!("composed spec refused: {reason}"))?;
            let explanation = composed
                .clauses
                .iter()
                .map(|spec| {
                    rheo_reason::adapter::render_prose(spec).unwrap_or_else(|_| spec.claim.clone())
                })
                .collect::<Vec<_>>()
                .join("; ");
            let path = target.as_ref().map(|target| {
                let path = Path::new(target);
                if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    root.join(path)
                }
            });
            verify_ts(&made.source, path.as_deref())?;
            if let Some(code) = construct_preview_gate(
                request,
                &root,
                target.as_deref(),
                &made.name,
                "ts",
                &made.source,
                &explanation,
            ) {
                return Ok(Some(code));
            }
            write_construct(
                &root,
                "ts",
                &made.name,
                &made.source,
                &explanation,
                target.as_deref(),
                request.json,
            )?;
            return Ok(Some(ExitCode::SUCCESS));
        }
        let ts_made = rheo_ts::request_loop(&prompt);
        if let Err(reason) = &ts_made {
            // The target is TypeScript: its refusal is the answer. Falling
            // through to the Rust adapter named a mechanism the user never
            // asked for.
            return Err(reason.clone());
        }
        if let Ok((made, _, explanation)) = ts_made {
            let path = target.as_ref().map(|target| {
                let path = Path::new(target);
                if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    root.join(path)
                }
            });
            // A type the function names may be declared and exported by a
            // sibling module; the construct carries the import so the new file
            // type-checks in the project.
            let source = ts_with_imports(&made.source, path.as_deref(), &root);
            verify_ts(&source, path.as_deref())?;
            if let Some(code) = construct_preview_gate(
                request,
                &root,
                target.as_deref(),
                &made.name,
                "ts",
                &source,
                &explanation,
            ) {
                return Ok(Some(code));
            }
            write_construct(
                &root,
                "ts",
                &made.name,
                &source,
                &explanation,
                target.as_deref(),
                request.json,
            )?;
            return Ok(Some(ExitCode::SUCCESS));
        }
    }
    // Python is a first-class adapter for reading and writing; its construct
    // path is the same request model, not a fall-through to Rust.
    let target_py = target
        .as_deref()
        .is_some_and(|file| file.to_ascii_lowercase().ends_with(".py"))
        || lower.contains("python");
    if target_py {
        let prompt = codify(&without_destination(&request.prompt, target.as_deref()))
            .replace("Python function", "function")
            .replace("python function", "function")
            .replace("returns a string that contains ", "returns ");
        // A multi-sentence spec composes in Python too (P6.2): the same
        // `ComposedSpec`, spelled by this adapter, seated as one class.
        if let Some(rest) = composed_remainder(&prompt) {
            let composed = rheo_reason::adapter::project_composed_with_verbs(
                "request",
                &rest,
                &|word: &str| {
                    crate::code_prompts::claim_verbs().is_some_and(|forms| forms.contains(word))
                },
            )
            .map_err(|reason| format!("composed spec refused: {reason}"))?;
            let made = rheo_py::synth_composed(&composed)
                .map_err(|reason| format!("composed spec refused: {reason}"))?;
            let explanation = composed
                .clauses
                .iter()
                .map(|spec| {
                    rheo_reason::adapter::render_prose(spec).unwrap_or_else(|_| spec.claim.clone())
                })
                .collect::<Vec<_>>()
                .join("; ");
            verify_python(&made.source)?;
            if let Some(code) = construct_preview_gate(
                request,
                &root,
                target.as_deref(),
                &made.name,
                "py",
                &made.source,
                &explanation,
            ) {
                return Ok(Some(code));
            }
            write_construct(
                &root,
                "py",
                &made.name,
                &made.source,
                &explanation,
                target.as_deref(),
                request.json,
            )?;
            return Ok(Some(ExitCode::SUCCESS));
        }
        let made = rheo_py::synthesize(&prompt)?;
        let explanation = rheo_py::explain_function(&made.source, &made.name)?;
        verify_python(&made.source)?;
        if let Some(code) = construct_preview_gate(
            request,
            &root,
            target.as_deref(),
            &made.name,
            "py",
            &made.source,
            &explanation,
        ) {
            return Ok(Some(code));
        }
        write_construct(
            &root,
            "py",
            &made.name,
            &made.source,
            &explanation,
            target.as_deref(),
            request.json,
        )?;
        return Ok(Some(ExitCode::SUCCESS));
    }
    // The builder's literal wrapper is spelling, not a mechanism: `returns a
    // string that contains X` is `returns X`, and `rust function` is
    // `function`. The mechanism itself still comes from the clause grammar.
    let prompt = codify(&without_destination(&request.prompt, target.as_deref()))
        .replace("Rust function", "function")
        .replace("rust function", "function")
        .replace("returns a string that contains ", "returns ");
    // A multi-sentence spec composes (P5.1 slice 2): `add a function that
    // <clause>. <clause>. <clause>.` Every clause is projected by the one
    // clause law; a clause that refuses refuses the whole request by name —
    // never a fall-through to a single-clause guess at the first sentence.
    if let Some(rest) = composed_remainder(&prompt) {
        let composed =
            rheo_reason::adapter::project_composed_with_verbs("request", &rest, &|word: &str| {
                crate::code_prompts::claim_verbs().is_some_and(|forms| forms.contains(word))
            })
            .map_err(|reason| format!("composed spec refused: {reason}"))?;
        let made = rheo_rust::synth_composed(&composed)
            .map_err(|reason| format!("composed spec refused: {reason}"))?;
        let explanation = composed
            .clauses
            .iter()
            .map(|spec| {
                rheo_reason::adapter::render_prose(spec).unwrap_or_else(|_| spec.claim.clone())
            })
            .collect::<Vec<_>>()
            .join("; ");
        let path = target
            .as_ref()
            .map(|target| {
                let path = Path::new(target);
                if path.is_absolute() {
                    path.to_path_buf()
                } else {
                    root.join(path)
                }
            })
            .unwrap_or_else(|| root.join("src").join(format!("{}.rs", made.name)));
        // Appending a second `pub struct` of the same name would not compile;
        // the duplicate is refused by name before verification, not discovered
        // as a broken crate after the write.
        let struct_name = made
            .source
            .lines()
            .find_map(|line| line.trim().strip_prefix("pub struct "))
            .map(|rest| rest.trim_end_matches(';').trim().to_string());
        if let (Some(ty), Ok(existing)) = (&struct_name, std::fs::read_to_string(&path))
            && existing.contains(&format!("pub struct {ty}"))
        {
            return Err(format!(
                "`{ty}` is already in {}; refuse to duplicate it",
                path.display()
            ));
        }
        verify_rust_in_crate(&made.source, Some(&path))?;
        if let Some(code) = construct_preview_gate(
            request,
            &root,
            target.as_deref(),
            &made.name,
            "rs",
            &made.source,
            &explanation,
        ) {
            return Ok(Some(code));
        }
        write_construct(
            &root,
            "rs",
            &made.name,
            &made.source,
            &explanation,
            target.as_deref(),
            request.json,
        )?;
        return Ok(Some(ExitCode::SUCCESS));
    }
    let rust = rheo_rust::request_loop(&prompt);
    if let Err(reason) = &rust
        && prompt.to_ascii_lowercase().contains("function named")
    {
        // The builder declined a function sentence it could not type; the
        // adapter's named refusal is the useful answer, not the goal catalogue.
        return Err(reason.clone());
    }
    if let Ok((generated, _, explanation)) = rust {
        // A relative destination is the root's, not the process directory's:
        // verification must read the crate the request names.
        let path = target.as_ref().map(|target| {
            let path = Path::new(target);
            if path.is_absolute() {
                path.to_path_buf()
            } else {
                root.join(path)
            }
        });
        // An empty value's `Default` that calls the constructor would recurse:
        // `new` -> `default` -> `new`. Refuse by name.
        if let Some(ty) = generated.body.trim().strip_suffix("::default()")
            && let Some(path) = path.as_deref()
            && let Ok(source) = std::fs::read_to_string(path)
            && default_cycles(&source, ty.trim(), &generated.name)
        {
            return Err(format!(
                "`{ty}::default()` calls `{}`; the constructor would recurse",
                generated.name
            ));
        }
        let mut source = generated.source.clone();
        for test in [
            rheo_rust::derived_quantifier_test(&generated),
            rheo_rust::derived_first_test(&generated),
            rheo_rust::derived_group_by_test(&generated),
            rheo_rust::derived_dedup_test(&generated),
            rheo_rust::derived_composite_test(&generated),
        ]
        .into_iter()
        .flatten()
        {
            source.push_str(&test);
        }
        verify_rust_in_crate(&source, path.as_deref())?;
        if let Some(code) = construct_preview_gate(
            request,
            &root,
            target.as_deref(),
            &generated.name,
            "rs",
            &source,
            &explanation,
        ) {
            return Ok(Some(code));
        }
        write_construct(
            &root,
            "rs",
            &generated.name,
            &source,
            &explanation,
            target.as_deref(),
            request.json,
        )?;
        return Ok(Some(ExitCode::SUCCESS));
    }
    Ok(None)
}

/// `python3 -m py_compile` judges a constructed Python function: the syntax is
/// the adapter's contract, and the language's own compiler is the oracle.
/// Syntax is not enough — `len(lines in text)` compiles and crashes at call
/// time — so an AST name check follows: every loaded name must be a
/// parameter, a binding in the body, a module-level definition, or a
/// builtin. An undefined name refuses by name before anything is written.
fn verify_python(source: &str) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "rheo-py-construct-{}-{sequence}.py",
        std::process::id()
    ));
    std::fs::write(&path, source).map_err(|error| format!("{}: {error}", path.display()))?;
    let output = std::process::Command::new("python3")
        .arg("-m")
        .arg("py_compile")
        .arg(&path)
        .output()
        .map_err(|error| format!("python3 -m py_compile: {error}"))?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&path);
        return Err(format!(
            "python3 -m py_compile failed\n{}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    const NAME_CHECK: &str = "
import ast, builtins, sys
tree = ast.parse(open(sys.argv[1]).read())
globals_ = set(dir(builtins))
for node in ast.walk(tree):
    if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
        globals_.add(node.name)
    elif isinstance(node, (ast.Import, ast.ImportFrom)):
        for alias in node.names:
            globals_.add(alias.asname or alias.name.split('.')[0])
    elif isinstance(node, ast.Assign):
        for target in node.targets:
            if isinstance(target, ast.Name):
                globals_.add(target.id)
bad = set()
for fn in [n for n in ast.walk(tree) if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef))]:
    bound = set(globals_)
    args = fn.args
    for group in (args.posonlyargs, args.args, args.kwonlyargs):
        bound.update(a.arg for a in group)
    if args.vararg: bound.add(args.vararg.arg)
    if args.kwarg: bound.add(args.kwarg.arg)
    for node in ast.walk(fn):
        if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Store):
            bound.add(node.id)
        elif isinstance(node, ast.Lambda):
            bound.update(a.arg for a in node.args.posonlyargs + node.args.args + node.args.kwonlyargs)
    for node in ast.walk(fn):
        if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Load) and node.id not in bound:
            bad.add(node.id)
print(','.join(sorted(bad)))
";
    let checked = std::process::Command::new("python3")
        .arg("-c")
        .arg(NAME_CHECK)
        .arg(&path)
        .output()
        .map_err(|error| format!("python3 name check: {error}"))?;
    let _ = std::fs::remove_file(&path);
    if !checked.status.success() {
        return Err(format!(
            "python3 name check failed\n{}",
            String::from_utf8_lossy(&checked.stderr)
        ));
    }
    let undefined = String::from_utf8_lossy(&checked.stdout).trim().to_string();
    if undefined.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the constructed body references undefined name(s) {undefined}; refusing to write it"
        ))
    }
}

/// Refuse a plan whose added function is `T::default()` when the type's
/// `Default` calls the function. The new text is the plan's, the `Default` is
/// the file's.
fn default_cycle_guard(steps: &[Box<dyn plugin_api::StepKind>], root: &Path) -> Option<String> {
    for step in steps {
        let Some(edit) = step.as_edit() else {
            continue;
        };
        for file in &edit.files {
            let Ok(existing) = std::fs::read_to_string(&file.path)
                .or_else(|_| std::fs::read_to_string(root.join(&file.path)))
            else {
                continue;
            };
            for text in &file.edits {
                let new_text = &text.new_text;
                let Some(at) = new_text.rfind("::default()") else {
                    continue;
                };
                let before = new_text[..at].trim_end();
                let ty = before
                    .rsplit(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == ':'))
                    .next()
                    .unwrap_or("")
                    .trim_end_matches("::")
                    .trim();
                let name = new_text
                    .find("fn ")
                    .map(|at| &new_text[at + 3..])
                    .and_then(|rest| rest.split('(').next())
                    .map(str::trim)
                    .unwrap_or("");
                if !ty.is_empty() && !name.is_empty() && default_cycles(&existing, ty, name) {
                    return Some(format!(
                        "`{ty}::default()` calls `{name}`; the constructor would recurse"
                    ));
                }
            }
        }
    }
    None
}

/// Whether the type's `Default` implementation calls `name` (or `Self::name`),
/// which would make a generated `name` -> `default` -> `name` cycle.
fn default_cycles(source: &str, ty: &str, name: &str) -> bool {
    let needle = format!("impl Default for {ty}");
    let Some(at) = source.find(&needle) else {
        return false;
    };
    let block = &source[at..];
    let Some(open) = block.find('{') else {
        return false;
    };
    let mut depth = 0usize;
    let mut end = block.len();
    for (offset, ch) in block[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = open + offset + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    let body = &block[open..end];
    body.contains(&format!("::{name}(")) || body.contains(&format!("Self::{name}("))
}

/// The adapters' construction verb is `make`; `code` is the user's synonym
/// for the same authoring. One alias, not a phrase table.
fn codify(prompt: &str) -> String {
    let lower = prompt.to_ascii_lowercase();
    if lower.starts_with("code a ") {
        format!("make a {}", &prompt["code a ".len()..])
    } else if lower.starts_with("code ") {
        format!("make {}", &prompt["code ".len()..])
    } else {
        prompt.to_string()
    }
}

/// The sentence without its destination clause: the adapter reads the
/// mechanism, and the destination is the file's, not the body's.
fn without_destination(prompt: &str, target: Option<&str>) -> String {
    let Some(target) = target else {
        return prompt.to_string();
    };
    let Some(before) = prompt.strip_suffix(target) else {
        return prompt.to_string();
    };
    let before = before.trim_end();
    for separator in ["in", "to"] {
        if let Some(base) = before.strip_suffix(separator) {
            return base.trim_end().to_string();
        }
    }
    before.to_string()
}

/// The clause text after the request's first `that`, when it carries at
/// least two sentence terminators — the composed-spec trigger. One sentence
/// stays the single-mechanism request it always was.
fn composed_remainder(prompt: &str) -> Option<String> {
    let lowered = prompt.to_ascii_lowercase();
    let at = lowered.find(" that ")?;
    let rest = prompt[at + " that ".len()..].trim();
    let terminators = rest
        .match_indices('.')
        .filter(|(index, _)| {
            rest[*index + 1..]
                .chars()
                .next()
                .is_none_or(|next| next.is_whitespace())
        })
        .count();
    (terminators >= 2).then(|| rest.to_string())
}

fn construct_target(prompt: &str) -> Option<String> {
    // The sentence names the file with `to` or `in`; the tail's last token is
    // the path. `in values` is an operand, not a destination.
    let (_, file) = prompt
        .rsplit_once(" to ")
        .or_else(|| prompt.rsplit_once(" in "))?;
    let file = file.trim();
    let last = file.split_whitespace().last().unwrap_or(file);
    (last.contains('.') || last.contains('/')).then(|| last.to_string())
}

/// The file a construct names, resolved beside the root when it is relative.
fn construct_target_exists(prompt: &str, root: Option<&Path>) -> bool {
    let Some(target) = construct_target(prompt) else {
        return false;
    };
    let path = Path::new(&target);
    if path.is_absolute() {
        return path.is_file();
    }
    root.map(|root| root.join(&target))
        .unwrap_or_else(|| path.to_path_buf())
        .is_file()
}

/// A file put back the way it was, whatever the command did.
struct Restore {
    path: std::path::PathBuf,
    original: String,
}

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = std::fs::write(&self.path, &self.original);
    }
}

/// Verify a Rust construct in the crate it will live in. A body may name the
/// crate's own types, so an isolated `rustc` is not the authority: the
/// construct is checked inside the crate's root module and that file is
/// restored, whatever the outcome. A construct with no crate falls back to the
/// isolated check.
fn verify_rust_in_crate(source: &str, target: Option<&Path>) -> Result<(), String> {
    let Some(root) = target
        .and_then(|target| target.parent())
        .and_then(crate_root)
    else {
        return verify_rust(source);
    };
    let Some(module) = ["src/lib.rs", "src/main.rs"]
        .iter()
        .map(|name| root.join(name))
        .find(|path| path.is_file())
    else {
        return verify_rust(source);
    };
    let original = std::fs::read_to_string(&module)
        .map_err(|error| format!("{}: {error}", module.display()))?;
    let mut text = original.clone();
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.push('\n');
    text.push_str(source);
    std::fs::write(&module, &text).map_err(|error| format!("{}: {error}", module.display()))?;
    let restored = Restore {
        path: module.clone(),
        original,
    };
    // `--tests` too: a derived test lives under `#[cfg(test)]`, which a plain
    // `cargo check` does not compile — a signed literal in an unsigned test
    // passed verification and failed `cargo test`.
    let checked = std::process::Command::new("cargo")
        .args(["check", "--quiet", "--tests"])
        .current_dir(&root)
        .output()
        .map_err(|error| format!("a certified construct needs cargo: {error}"))?;
    drop(restored);
    if checked.status.success() {
        Ok(())
    } else {
        Err(format!(
            "the generated function does not compile in {}: {}{}",
            root.display(),
            String::from_utf8_lossy(&checked.stdout),
            String::from_utf8_lossy(&checked.stderr)
        ))
    }
}

/// The nearest directory above `start` that holds a `Cargo.toml`.
fn crate_root(start: &Path) -> Option<std::path::PathBuf> {
    start
        .ancestors()
        .find(|directory| directory.join("Cargo.toml").is_file())
        // A relative `src` finds the crate at the empty ancestor; the process
        // directory is `.`, never "" (a spawn with an empty cwd is ENOENT).
        .map(|directory| {
            if directory.as_os_str().is_empty() {
                std::path::PathBuf::from(".")
            } else {
                directory.to_path_buf()
            }
        })
}

/// TypeScript's compiler is the type authority for the TS construct. When the
/// request names an existing file, the function is verified *in* that file's
/// context (a temporary copy beside it), so a type the project declares
/// resolves; otherwise it is verified in isolation.
fn verify_ts(source: &str, target: Option<&Path>) -> Result<(), String> {
    use std::process::Command;
    let out = match target.filter(|target| target.is_file()) {
        Some(target) => {
            let name = target
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| "target.ts".to_string());
            let copy =
                target.with_file_name(format!(".{name}.rheo-verify-{}.ts", std::process::id()));
            let mut text = std::fs::read_to_string(target)
                .map_err(|error| format!("{}: {error}", target.display()))?;
            // The context file's own imports stay; the construct's duplicate
            // would be a redeclaration, not a type error.
            let source = without_duplicate_imports(source, &text);
            text.push('\n');
            text.push_str(&source);
            std::fs::write(&copy, text).map_err(|error| format!("{}: {error}", copy.display()))?;
            copy
        }
        None => {
            // A new target is verified beside itself (a hidden temporary in
            // its directory), so a relative import from a sibling module
            // resolves; with no directory it falls back to the system temp.
            let directory = target
                .and_then(|target| target.parent())
                .filter(|directory| directory.is_dir())
                .map(|directory| directory.to_path_buf())
                .unwrap_or_else(std::env::temp_dir);
            let out = directory.join(format!(".rheo-verify-{}.ts", std::process::id()));
            std::fs::write(&out, source).map_err(|error| format!("{}: {error}", out.display()))?;
            out
        }
    };
    let output = Command::new("tsc")
        .args(["--noEmit", "--skipLibCheck", "--target", "es2020"])
        .arg(&out)
        .output()
        .map_err(|error| format!("a certified TypeScript construct needs tsc: {error}"))?;
    let _ = std::fs::remove_file(&out);
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "the generated function does not compile: {}{}\n---\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
            source
        ))
    }
}

/// The compiler is the type authority the engine does not have: a declared
/// signature and a quoted body can disagree (`-> String` over `&str`). A
/// construct is written only when it compiles.
fn verify_rust(source: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let out = std::env::temp_dir().join(format!("rheo-verify-{}.rmeta", std::process::id()));
    let out_text = out.to_string_lossy().to_string();
    let mut child = Command::new("rustc")
        .args([
            "--edition",
            "2021",
            "--crate-type",
            "lib",
            "--emit=metadata",
            "-o",
            &out_text,
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("a certified construct needs rustc: {error}"))?;
    child
        .stdin
        .take()
        .ok_or("rustc did not take stdin")?
        .write_all(source.as_bytes())
        .map_err(|error| format!("rustc stdin: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("rustc: {error}"))?;
    let _ = std::fs::remove_file(&out);
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(format!("the generated function does not compile: {stderr}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_default_that_calls_the_constructor_is_a_cycle() {
        let cycle = "pub struct Empty;\nimpl Default for Empty {\n    fn default() -> Self {\n        Empty::new()\n    }\n}\n";
        assert!(default_cycles(cycle, "Empty", "new"));
        let plain = "pub struct Empty;\nimpl Default for Empty {\n    fn default() -> Self {\n        Empty\n    }\n}\n";
        assert!(!default_cycles(plain, "Empty", "new"));
        assert!(!default_cycles(cycle, "Empty", "other"));
        assert!(!default_cycles(cycle, "Buffer", "new"));
    }

    #[test]
    fn a_new_ts_target_imports_the_declaring_module() {
        let dir = rheo_host::test_support::temp_crate(
            "ts-import",
            &[(
                "src/expenses.ts",
                "export type Expense = { amount: number };\n",
            )],
        );
        let src = dir.join("src");
        let source =
            "export function cheap(expenses: Expense[]): Expense[] {\n  return expenses;\n}\n";
        let with = ts_with_imports(source, None, &dir);
        // The name is used only in the signature: a type import, which is
        // also what `verbatimModuleSyntax` requires.
        assert!(
            with.contains("import type { Expense } from \"./expenses\";"),
            "{with}"
        );
        // A primitive-typed function needs no import.
        let primitive = "export function f(n: number[]): number[] {\n  return n;\n}\n";
        assert_eq!(ts_with_imports(primitive, None, &dir), primitive);
        // An existing target is not imported from itself.
        let target = src.join("expenses.ts");
        assert_eq!(ts_with_imports(source, Some(&target), &dir), source);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod import_dedupe_tests {
    use super::without_duplicate_imports;

    #[test]
    fn a_type_import_already_imports_the_name() {
        let existing = "import type { Entry } from \"./model\";\n\nexport function all(e: Entry[]): Entry[] {\n  return e;\n}\n";
        let made = "import { Entry } from \"./model\";\nexport function f(e: Entry[]): Entry[] {\n  return e;\n}\n";
        let merged = without_duplicate_imports(made, existing);
        assert!(!merged.contains("import { Entry }"), "{merged}");
        assert!(merged.contains("export function f"), "{merged}");
    }

    #[test]
    fn a_mixed_import_keeps_only_the_missing_name() {
        let existing = "import { Entry } from \"./model\";\n";
        let made = "import { Entry, Unread } from \"./model\";\nexport function f(e: Entry[]): Entry[] {\n  return e;\n}\n";
        let merged = without_duplicate_imports(made, existing);
        assert!(
            merged.contains("import { Unread } from \"./model\";"),
            "{merged}"
        );
        assert!(!merged.contains("Entry,"), "{merged}");
    }
}

#[cfg(test)]
mod request_tests {
    use super::*;

    fn args(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn every_folded_value_flag_binds_its_argument() {
        let request = parse_request(&args(&[
            "-p",
            "explain this",
            "--document",
            "book.md",
            "--cache-dir",
            "cache",
            "--test",
            "cargo test",
        ]))
        .expect("parse")
        .expect("request");
        assert_eq!(request.document.as_deref(), Some("book.md"));
        assert_eq!(request.cache_dir.as_deref(), Some("cache"));
        assert_eq!(request.test.as_deref(), Some("cargo test"));
        assert_eq!(request.prompt, "explain this");
    }

    #[test]
    fn a_missing_value_names_its_flag() {
        // `--document`, `--cache-dir`, and `--test` are shared value flags, so
        // `parse_common` names the missing value before the arm runs. The
        // arm's own error stays for a deferred flag; the binding test above is
        // the arm's oracle.
        let error = match crate::route::parse_common(&args(&["--document"])) {
            Ok(_) => panic!("expected a refusal"),
            Err(error) => error,
        };
        assert_eq!(error, "`--document` requires a value");
    }
}

#[cfg(test)]
mod verify_root_tests {
    use super::verify_root;
    use std::fs;

    /// The request struct is private to the module; build one through the
    /// parser the CLI uses.
    fn request(prompt: &str, root: &std::path::Path) -> super::Request {
        let mut request = super::parse_request(&["-p".to_string(), prompt.to_string()])
            .expect("parse")
            .expect("request");
        request.root = Some(root.to_path_buf());
        request
    }

    /// A construct that does not compile with its crate is refused and leaves
    /// nothing behind: the create path's gate.
    #[test]
    fn a_construct_that_does_not_compile_is_reverted() {
        let manifest = rheo_host::test_support::cargo_toml("gate");
        let dir = rheo_host::test_support::temp_crate(
            "gate",
            &[
                ("Cargo.toml", manifest.as_str()),
                ("src/lib.rs", "//! crate root\n"),
            ],
        );
        let before = std::fs::read_to_string(dir.join("src/lib.rs")).expect("root");
        let error = super::write_construct(
            &dir,
            "rs",
            "broken",
            "pub fn broken( -> i64 {\n",
            "returns `1`.",
            None,
            false,
        )
        .expect_err("a broken construct must refuse");
        assert!(error.contains("does not compile"), "{error}");
        assert!(!dir.join("src/broken.rs").exists(), "the file is removed");
        let after = std::fs::read_to_string(dir.join("src/lib.rs")).expect("root");
        assert_eq!(after, before, "the root declaration is restored");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A crate with a test-less lib and a passing integration suite is not an
    /// empty suite: one `0 passed` line must not hide the test that ran.
    #[test]
    fn a_zero_test_target_does_not_hide_a_passing_suite() {
        let two_targets = "running 0 tests\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\nrunning 1 test\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n";
        assert!(!super::suite_is_empty(two_targets));
        let only_empty = "running 0 tests\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n";
        assert!(super::suite_is_empty(only_empty));
        let failed = "running 1 test\ntest result: FAILED. 0 passed; 1 failed;\n";
        assert!(!super::suite_is_empty(failed));
        assert!(super::suite_is_empty("Ran 0 tests in 0.000s"));
        assert!(!super::suite_is_empty("Ran 3 tests in 0.001s"));
    }

    /// A new module file must be declared in its crate root, and an item that
    /// carries the module's name is re-exported — otherwise the "feature" the
    /// engine added cannot be called (measured: `src/g.rs` written but the
    /// contract test still said `cannot find function g`).
    #[test]
    fn a_new_module_is_declared_and_its_item_re_exported() {
        let manifest = rheo_host::test_support::cargo_toml("wiring");
        let dir = rheo_host::test_support::temp_crate(
            "wiring",
            &[
                ("Cargo.toml", manifest.as_str()),
                ("src/lib.rs", "//! crate root\n"),
            ],
        );
        let source = "pub fn g() -> i64 {\n    1\n}\n";
        let path = super::write_construct(&dir, "rs", "g", source, "returns `1`.", None, false)
            .expect("a construct");
        assert!(path.ends_with("src/g.rs"), "{}", path.display());
        let root = std::fs::read_to_string(dir.join("src/lib.rs")).expect("root");
        assert!(root.contains("pub mod g;"), "{root}");
        assert!(root.contains("pub use g::g;"), "{root}");
        // A second construct for the same name never redeclares the module.
        let again = super::write_construct(
            &dir,
            "rs",
            "h",
            "pub fn h() -> i64 {\n    2\n}\n",
            "returns `2`.",
            None,
            false,
        )
        .expect("a second construct");
        assert!(again.ends_with("src/h.rs"), "{}", again.display());
        let root = std::fs::read_to_string(dir.join("src/lib.rs")).expect("root");
        assert_eq!(root.matches("pub mod g;").count(), 1, "{root}");
        assert_eq!(root.matches("pub mod h;").count(), 1, "{root}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_target_in_another_crate_is_checked_there() {
        let dir = rheo_host::test_support::temp_crate(
            "verify-root",
            &[
                (
                    "app/Cargo.toml",
                    "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
                ),
                ("app/src/lib.rs", "pub fn f() {}\n"),
            ],
        );
        let prompt = format!(
            "add a function named g() -> i64 that returns 1 to {}",
            dir.join("app/src/lib.rs").display()
        );
        let req = request(&prompt, &dir);
        assert_eq!(
            verify_root(&req, &dir),
            dir.join("app")
                .canonicalize()
                .unwrap_or_else(|_| dir.join("app"))
        );
        // A request naming no file is checked at the request root.
        let plain = request("add a function named g() -> i64 that returns 1", &dir);
        assert_eq!(verify_root(&plain, &dir), dir);
        let _ = fs::remove_dir_all(&dir);
    }
}
