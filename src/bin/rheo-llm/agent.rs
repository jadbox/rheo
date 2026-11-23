//! Default `agent` plugin driver: plan sequential bash steps from a prompt,
//! show them for approval, then execute them in a sandbox and verify effects.
//!
//! Detection and planning live in `plugin_host::AgentPlugin`; this module
//! parses the CLI invocation, loads the optional basis document, and owns the
//! human approval and reporting surface.

use crate::ask;
use crate::plugin_host::{ActionContext, CliRegistry, FallbackContext, PlanStep};
use rheo_reason::json::Json;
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
}

/// The prompt text from an invocation, when it can be parsed. Pre-ledger
/// plugins use it before any document resolution.
pub(crate) fn prompt(args: &[String]) -> Option<String> {
    parse_request(args)
        .ok()
        .flatten()
        .map(|request| request.prompt)
}

/// Run the agent plugin when the prompt is an action; return `None` otherwise
/// so the caller falls through to the normal answer path.
pub(crate) fn maybe_run(args: &[String]) -> Result<Option<ExitCode>, String> {
    maybe_run_with_root(args, None)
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
    let registry = CliRegistry::load();
    if !registry.detects_action(&request.prompt) {
        return Ok(None);
    }

    let root = request.root.clone().unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&root).map_err(|error| format!("{}: {error}", root.display()))?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;

    let doc_text = match &request.document {
        Some(path) => Some(ask::load_document(
            path,
            request.cache_dir.as_deref(),
            request.refresh,
        )?),
        None if plugin_bash::needs_evidence(&crate::plugin_host::clean_action_prompt(
            &request.prompt,
        )) && crate::library::has_books() =>
        {
            let picked = crate::library::resolve_for_basis(&request.prompt, request.top)?;
            Some(ask::load_document(
                &picked,
                request.cache_dir.as_deref(),
                request.refresh,
            )?)
        }
        None => None,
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

    let help = |cmd: &str, modifier: &str| registry.lookup_command_flags(cmd, modifier);
    let ctx = ActionContext {
        prompt: &request.prompt,
        root: &root,
        pages: &pages,
        help: &help,
    };
    let steps = match registry.plan_action(&ctx) {
        None => return Ok(None),
        Some(Ok(steps)) if !steps.is_empty() => steps,
        Some(Ok(_)) => return Ok(None),
        Some(Err(crate::plugin_host::PlanFailure::Help(error))) => {
            // The shell planner could not resolve a flag; offer the cited
            // --help surface, or return the error if nothing is attested.
            if let Some(fallback) = registry.resolve_fallback(&FallbackContext {
                question: &request.prompt,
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
        // A code-intelligence refusal is hard: a command help listing would
        // hide the real reason.
        Some(Err(crate::plugin_host::PlanFailure::Refuse(error))) => return Err(error),
    };
    run_plan(&request, &root, &steps)
}

fn parse_request(args: &[String]) -> Result<Option<Request>, String> {
    let mut root: Option<PathBuf> = None;
    let mut document: Option<String> = None;
    let mut prompts: Vec<String> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut yes = false;
    let mut json = false;
    let mut cache_dir: Option<String> = None;
    let mut refresh = false;
    let mut top = 5usize;
    let mut verify = true;

    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--yes" | "-y" => {
                yes = true;
                index += 1;
            }
            "--json" => {
                json = true;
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
            "--top" => {
                let value = args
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
            "--root" => {
                root =
                    Some(PathBuf::from(args.get(index + 1).ok_or_else(|| {
                        "`--root` requires a directory".to_string()
                    })?));
                index += 2;
            }
            "--cache-dir" => {
                cache_dir = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--cache-dir` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "-p" | "--question" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a prompt".to_string())?;
                // A recognized action's file names are operands, not basis
                // documents: `append "x" to notes.txt` must not treat an
                // existing notes.txt as the document to read.
                let cleaned = crate::plugin_host::clean_action_prompt(value);
                if plugin_bash::recognizes(&cleaned) || plugin_lsp::detects(&cleaned) {
                    prompts.push(value.clone());
                } else if let Some((path, cleaned)) = ask::document_in_question(value) {
                    document.get_or_insert_with(|| path.display().to_string());
                    prompts.push(cleaned);
                } else {
                    prompts.push(value.clone());
                }
                index += 2;
            }
            "--agent" => {
                return Err("`--agent` was removed; action prompts are detected \
                     automatically (see `rheo ask --help`)"
                    .to_string());
            }
            // Any other flag belongs to the normal ask surface; do not hijack.
            value if value.starts_with('-') => return Ok(None),
            value => {
                if document.is_none() && ask::is_document_file(Path::new(value)) {
                    document = Some(value.to_string());
                } else if document.is_none()
                    && let Some((path, cleaned)) = ask::document_in_question(value)
                {
                    document = Some(path.display().to_string());
                    if !cleaned.is_empty() {
                        prompts.push(cleaned);
                    }
                } else {
                    words.push(value.to_string());
                }
                index += 1;
            }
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
        json,
        cache_dir,
        refresh,
        top,
        verify,
    }))
}

fn run_plan(
    request: &Request,
    root: &Path,
    steps: &[PlanStep],
) -> Result<Option<ExitCode>, String> {
    // Edits are planned against the pre-execution snapshot. A shell step before
    // an edit could change the file and make the later range stale.
    let mut seen_shell = false;
    for step in steps {
        match step {
            PlanStep::Shell(_) => seen_shell = true,
            PlanStep::Edit(_) if seen_shell => {
                return Err("place all code edits before shell steps in one prompt".to_string());
            }
            _ => {}
        }
    }
    // Read-only reports are observations, not actions: print and exit.
    if !steps.is_empty() && steps.iter().all(PlanStep::is_read_only) {
        if request.json {
            println!(
                "{}",
                Json::object(vec![
                    ("status", Json::string("ok")),
                    ("root", Json::string(root.display().to_string())),
                    ("steps", steps_json(steps)),
                ])
                .render()
            );
        } else {
            for step in steps {
                match step {
                    PlanStep::Report(report) => print_report(report),
                    PlanStep::Located(located) => print_located(located),
                    _ => {}
                }
            }
        }
        return Ok(Some(ExitCode::SUCCESS));
    }

    if request.json && !request.yes {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("confirmation_required")),
                ("root", Json::string(root.display().to_string())),
                ("steps", steps_json(steps)),
            ])
            .render()
        );
        return Ok(Some(ExitCode::from(1)));
    }

    if !request.json {
        print_plan(steps);
        println!("  root: {}", root.display());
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

    let mut executor = plugin_bash::Executor::new(root);
    let mut edits: Vec<plugin_lsp::Applied> = Vec::new();
    let mut pending: Vec<&plugin_lsp::EditStep> = Vec::new();
    let mut failed_shell: Option<String> = None;
    for step in steps {
        match step {
            PlanStep::Edit(edit) => pending.push(edit),
            PlanStep::Shell(step) => {
                if !flush_edits(root, &mut pending, &mut edits, &mut executor) {
                    break;
                }
                executor.run_step(root, step)?;
                if !executor.verified {
                    failed_shell = Some(step.command.clone());
                    break;
                }
            }
            PlanStep::Report(report) => {
                if !request.json {
                    print_report(report);
                }
            }
            PlanStep::Located(located) => {
                if !request.json {
                    print_located(located);
                }
            }
        }
    }
    if executor.verified {
        flush_edits(root, &mut pending, &mut edits, &mut executor);
    }

    let mut verification = VerifyOutcome::skipped();
    // A plan that explicitly runs `cargo check` marks the execution failed
    // before the gate can repair it; that check is the gate's cue, not a
    // terminal failure. Other failed commands still stop here.
    let check_failed = failed_shell
        .as_deref()
        .is_some_and(|command| command.contains("cargo check"));
    if request.verify
        && (executor.verified || check_failed)
        && steps.iter().any(|step| matches!(step, PlanStep::Edit(_)))
        && root.join("Cargo.toml").is_file()
    {
        match verify_and_repair(request, root) {
            Ok(outcome) => {
                edits.extend(outcome.applied.clone());
                if outcome.ok && check_failed {
                    executor.verified = true;
                    executor.exit = 0;
                } else if !outcome.ok {
                    executor.verified = false;
                    executor.exit = 1;
                }
                verification = outcome;
            }
            Err(error) => {
                executor.verified = false;
                executor.exit = 1;
                verification = VerifyOutcome::error(error);
            }
        }
    }

    if request.json {
        let checks: Vec<Json> = executor
            .checks
            .iter()
            .map(|check| {
                Json::object(vec![
                    ("check", Json::string(&check.label)),
                    ("ok", Json::bool(check.ok)),
                ])
            })
            .collect();
        let edited: Vec<Json> = edits
            .iter()
            .flat_map(|applied| {
                applied.files.iter().map(|(path, count)| {
                    Json::object(vec![
                        ("path", Json::string(path.display().to_string())),
                        ("edits", Json::number(*count)),
                    ])
                })
            })
            .collect();
        println!(
            "{}",
            Json::object(vec![
                (
                    "status",
                    Json::string(if executor.verified { "ok" } else { "failed" }),
                ),
                ("exit", Json::number(executor.exit)),
                ("root", Json::string(root.display().to_string())),
                ("stdout", Json::string(&executor.stdout)),
                ("stderr", Json::string(&executor.stderr)),
                ("steps", steps_json(steps)),
                ("checks", Json::array(checks)),
                ("edits", Json::array(edited)),
                ("verification", verification.json()),
            ])
            .render()
        );
    } else {
        if !executor.stdout.is_empty() {
            println!("stdout: {}", executor.stdout);
        }
        if !executor.stderr.is_empty() {
            println!("stderr: {}", executor.stderr);
        }
        for applied in &edits {
            for (path, count) in &applied.files {
                println!(
                    "edited {}: {count} edit{}",
                    path.strip_prefix(root).unwrap_or(path).display(),
                    if *count == 1 { "" } else { "s" }
                );
            }
        }
        verification.print();
        println!("exit: {}", executor.exit);
        for check in &executor.checks {
            println!(
                "verify {}: {}",
                check.label,
                if check.ok { "ok" } else { "FAILED" }
            );
        }
    }

    Ok(Some(if executor.verified {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }))
}

/// Apply all edits planned since the last shell step together. Ranges from
/// separate clauses were computed against the same snapshot, so merging them
/// keeps the offsets consistent.
fn flush_edits(
    root: &Path,
    pending: &mut Vec<&plugin_lsp::EditStep>,
    applied: &mut Vec<plugin_lsp::Applied>,
    executor: &mut plugin_bash::Executor,
) -> bool {
    if pending.is_empty() {
        return true;
    }
    match plugin_lsp::apply_many(root, pending) {
        Ok(result) => applied.push(result),
        Err(error) => {
            executor.verified = false;
            executor.exit = 1;
            executor.stderr = error;
            pending.clear();
            return false;
        }
    }
    pending.clear();
    true
}

fn print_report(report: &plugin_lsp::Report) {
    println!("{}", report.title);
    for line in &report.lines {
        println!("  {line}");
    }
}

fn print_located(located: &plugin_lsp::Located) {
    println!("functions containing {:?}", located.literal);
    for line in located.lines() {
        println!("  {line}");
    }
}

fn print_plan(steps: &[PlanStep]) {
    print_plan_named("plan", steps);
}

fn print_plan_named(title: &str, steps: &[PlanStep]) {
    println!("{title}:");
    for (index, step) in steps.iter().enumerate() {
        match step {
            PlanStep::Shell(step) => {
                let mut lines = step.command.lines();
                if let Some(first) = lines.next() {
                    println!("  {}. {first}", index + 1);
                }
                for line in lines {
                    println!("     {line}");
                }
                print_basis(step.basis.as_ref());
            }
            PlanStep::Edit(edit) => {
                println!("  {}. {}", index + 1, edit.title);
                for file in &edit.files {
                    if let Some(first) = file.path.file_name() {
                        println!("     file: {}", first.to_string_lossy());
                    }
                    // Whitespace-only formatting edits are numerous and
                    // unreadable; count them instead of listing each one.
                    let visible: Vec<_> = file
                        .previews
                        .iter()
                        .filter(|(_, old, new)| !(old.trim().is_empty() && new.trim().is_empty()))
                        .collect();
                    for (line, old, new) in visible.iter().take(8) {
                        print_edit_text(*line, '-', old);
                        print_edit_text(*line, '+', new);
                    }
                    if visible.len() > 8 {
                        println!("     ... {} more edits", visible.len() - 8);
                    } else if visible.is_empty() {
                        println!("     ({} formatting edits)", file.previews.len());
                    }
                }
                print_basis(edit.basis.as_ref());
            }
            PlanStep::Report(report) => {
                println!("  {}. report: {}", index + 1, report.title);
                for line in report.lines.iter().take(20) {
                    println!("     {line}");
                }
            }
            PlanStep::Located(located) => {
                println!(
                    "  {}. locate: functions containing {:?}",
                    index + 1,
                    located.literal
                );
                for line in located.lines() {
                    println!("     {line}");
                }
            }
        }
    }
}

fn print_basis(basis: Option<&(String, String)>) {
    if let Some((source, quote)) = basis {
        println!(
            "     basis: {source} — {}",
            plugin_bash::compact_quote(quote)
        );
    }
}

fn print_edit_text(line: u32, sign: char, text: &str) {
    let mut lines = text.lines();
    match lines.next() {
        Some(first) => {
            println!("     {line}: {sign} {}", truncate(first, 100));
            let mut shown = 0usize;
            let mut remaining = 0usize;
            for line in lines {
                if shown < 12 {
                    println!("        {sign} {}", truncate(line, 100));
                    shown += 1;
                } else {
                    remaining += 1;
                }
            }
            if remaining > 0 {
                println!("        … {remaining} more lines");
            }
        }
        None => println!("     {line}: {sign}"),
    }
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(limit.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn steps_json(steps: &[PlanStep]) -> Json {
    Json::array(
        steps
            .iter()
            .map(|step| match step {
                PlanStep::Shell(step) => Json::object(vec![
                    ("kind", Json::string("shell")),
                    ("command", Json::string(&step.command)),
                    ("basis", basis_json(step.basis.as_ref())),
                ]),
                PlanStep::Edit(edit) => {
                    let files: Vec<Json> = edit
                        .files
                        .iter()
                        .map(|file| {
                            let edits: Vec<Json> = file
                                .edits
                                .iter()
                                .zip(file.previews.iter())
                                .map(|(edit, (line, old, new))| {
                                    Json::object(vec![
                                        ("line", Json::number(*line)),
                                        ("old", Json::string(old)),
                                        ("new", Json::string(new)),
                                        (
                                            "start",
                                            Json::object(vec![
                                                ("line", Json::number(edit.range.start.line)),
                                                (
                                                    "character",
                                                    Json::number(edit.range.start.character),
                                                ),
                                            ]),
                                        ),
                                        (
                                            "end",
                                            Json::object(vec![
                                                ("line", Json::number(edit.range.end.line)),
                                                (
                                                    "character",
                                                    Json::number(edit.range.end.character),
                                                ),
                                            ]),
                                        ),
                                    ])
                                })
                                .collect();
                            Json::object(vec![
                                ("path", Json::string(file.path.display().to_string())),
                                ("edits", Json::array(edits)),
                            ])
                        })
                        .collect();
                    Json::object(vec![
                        ("kind", Json::string("edit")),
                        ("title", Json::string(&edit.title)),
                        ("files", Json::array(files)),
                        ("basis", basis_json(edit.basis.as_ref())),
                    ])
                }
                PlanStep::Located(located) => {
                    let functions: Vec<Json> = located
                        .functions
                        .iter()
                        .map(|function| {
                            let hits: Vec<Json> = function
                                .hits
                                .iter()
                                .map(|(line, text)| {
                                    Json::object(vec![
                                        ("line", Json::number(*line + 1)),
                                        ("text", Json::string(text)),
                                    ])
                                })
                                .collect();
                            Json::object(vec![
                                ("file", Json::string(function.file.display().to_string())),
                                ("name", Json::string(&function.name)),
                                ("kind", Json::number(function.kind)),
                                (
                                    "kind_name",
                                    Json::string(plugin_lsp::kind_name(function.kind)),
                                ),
                                (
                                    "container",
                                    function
                                        .container
                                        .as_ref()
                                        .map(Json::string)
                                        .unwrap_or(Json::Null),
                                ),
                                ("start_line", Json::number(function.start_line + 1)),
                                ("end_line", Json::number(function.end_line + 1)),
                                (
                                    "docs",
                                    function
                                        .docs
                                        .as_ref()
                                        .map(Json::string)
                                        .unwrap_or(Json::Null),
                                ),
                                ("body", Json::string(&function.body)),
                                ("body_truncated", Json::bool(function.body_truncated)),
                                ("hits", Json::array(hits)),
                            ])
                        })
                        .collect();
                    Json::object(vec![
                        ("kind", Json::string("located")),
                        ("line_base", Json::number(1)),
                        ("literal", Json::string(&located.literal)),
                        ("functions", Json::array(functions)),
                        (
                            "notes",
                            Json::array(located.notes.iter().map(Json::string).collect()),
                        ),
                    ])
                }
                PlanStep::Report(report) => Json::object(vec![
                    ("kind", Json::string("report")),
                    ("title", Json::string(&report.title)),
                    (
                        "lines",
                        Json::array(report.lines.iter().map(Json::string).collect()),
                    ),
                ]),
            })
            .collect(),
    )
}

fn basis_json(basis: Option<&(String, String)>) -> Json {
    match basis {
        Some((source, quote)) => Json::object(vec![
            ("source", Json::string(source)),
            ("quote", Json::string(quote)),
        ]),
        None => Json::Null,
    }
}

#[derive(Clone)]
struct VerifyOutcome {
    ok: bool,
    skipped: bool,
    aborted: bool,
    rounds: u32,
    diagnostics: Vec<crate::repair::Diagnostic>,
    repairs: Vec<plugin_lsp::EditStep>,
    applied: Vec<plugin_lsp::Applied>,
    note: Option<String>,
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

fn verify_and_repair(request: &Request, root: &Path) -> Result<VerifyOutcome, String> {
    let mut outcome = VerifyOutcome::skipped();
    outcome.skipped = false;
    loop {
        let check = crate::repair::cargo_check(root)?;
        if check.ok {
            outcome.ok = true;
            outcome.diagnostics = check.diagnostics;
            return Ok(outcome);
        }
        let fix = match crate::repair::repair(root, &check)? {
            Some(fix) => fix,
            None => match crate::repair::lsp_repair(root, &check) {
                Ok(Some(fix)) => fix,
                Ok(None) => {
                    outcome.ok = false;
                    outcome.diagnostics = check.diagnostics;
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
            },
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
            print_plan_named("repair", &[PlanStep::Edit(fix.clone())]);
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
        let applied = plugin_lsp::apply(root, &fix)?;
        outcome.applied.push(applied);
        outcome.repairs.push(fix);
        outcome.rounds += 1;
        outcome.diagnostics = check.diagnostics;
    }
}
