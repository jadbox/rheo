//! Reproduction-first repair, first vertical.
//!
//! The loop requires a failing reproduction. It currently has one attested
//! repair: a Go handler reads `r.Form` / `r.PostForm` without `ParseForm`.
//! The patch is applied, the same reproduction must pass, and the original
//! file is restored on failure. A plan ID and an undo backup are created.

use plugin_api::SandboxPolicy;
use plugin_lsp::{Position, Range, Session};
use rheo_reason::json::Json;
use std::collections::BTreeSet;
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
}

struct Patch {
    path: PathBuf,
    line: usize,
    receiver: String,
    before: String,
    after: String,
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

    if let Some(success) = try_lsp_repair(&root, &request, &session)? {
        print_lsp_success(&request, &root, &session, &success);
        return Ok(ExitCode::SUCCESS);
    }

    let Some(patch) = find_parse_form(&root)? else {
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
        return Ok(ExitCode::from(1));
    };

    let plan_id = crate::undo::plan_id();
    let mut backup = crate::undo::Backup::capture(
        &root,
        &session,
        &plan_id,
        std::slice::from_ref(&patch.path),
        false,
    )?;
    fs::write(root.join(&patch.path), &patch.after)
        .map_err(|error| format!("{}: {error}", patch.path.display()))?;

    let second = run(&root, &request)?;
    if !second.status.success() {
        fs::write(root.join(&patch.path), &patch.before)
            .map_err(|error| format!("{}: {error}", patch.path.display()))?;
        backup.discard();
        let second_output = output_text(&second);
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
                    ("output", Json::string(&second_output)),
                    ("restored", Json::bool(true)),
                ])
                .render()
            );
        } else {
            println!("repro: {} (still failed)", request.repro);
            println!("{second_output}");
            println!(
                "unknown: candidate repair at {} did not pass; file restored",
                patch.path.display()
            );
        }
        return Ok(ExitCode::from(1));
    }
    backup.finish(&root)?;

    if request.json {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("answer")),
                ("plan_id", Json::string(&plan_id)),
                ("session", Json::string(&session)),
                ("repro", Json::string(&request.repro)),
                ("file", Json::string(patch.path.display().to_string())),
                ("line", Json::number(patch.line + 1)),
                (
                    "cause",
                    Json::string(format!(
                        "`{}` reads the form before ParseForm",
                        patch.receiver
                    ))
                ),
                ("patch", Json::string("insert _ = r.ParseForm()")),
                ("verified", Json::bool(true)),
            ])
            .render()
        );
    } else {
        println!("repro: {} (failed before)", request.repro);
        println!(
            "cause: `{}` reads the form before ParseForm",
            patch.receiver
        );
        println!(
            "patch: insert `_ = {}.ParseForm()` at {}:{}",
            patch.receiver,
            patch.path.display(),
            patch.line + 1
        );
        println!("plan: {plan_id} (session {session})");
        println!("repro: {} (passes after)", request.repro);
        println!(
            "undo: rheo-llm undo --session {session} --root {}",
            root.display()
        );
        if let Some(symptom) = &request.symptom {
            println!("symptom: {symptom}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

struct LspSuccess {
    plan_id: String,
    action: String,
    attempts: usize,
    file: PathBuf,
    line: usize,
}

fn print_lsp_success(request: &Request, root: &Path, session: &str, success: &LspSuccess) {
    if request.json {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("answer")),
                ("plan_id", Json::string(&success.plan_id)),
                ("session", Json::string(session)),
                ("repro", Json::string(&request.repro)),
                ("source", Json::string("lsp-code-action")),
                ("action", Json::string(&success.action)),
                ("file", Json::string(success.file.display().to_string())),
                ("line", Json::number(success.line + 1)),
                ("attempts", Json::number(success.attempts)),
                ("verified", Json::bool(true)),
            ])
            .render()
        );
    } else {
        println!("repro: {} (failed before)", request.repro);
        println!("source: LSP code action");
        println!("action: {}", success.action);
        println!("patch: {}:{}", success.file.display(), success.line + 1);
        println!("plan: {} (session {session})", success.plan_id);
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
) -> Result<Option<LspSuccess>, String> {
    let mode = request.lsp.as_deref().unwrap_or("auto");
    if mode == "none" {
        return Ok(None);
    }
    let profile = match mode {
        "rust" => plugin_lsp::RUST,
        "go" => plugin_lsp::GO,
        "typescript" => plugin_lsp::TYPESCRIPT,
        "auto" => plugin_lsp::detect(root),
        other => return Err(format!("unknown --lsp mode `{other}`")),
    };
    let mut lsp = match Session::open_with(root, profile) {
        Ok(session) => session,
        Err(error) => {
            eprintln!("fix: LSP unavailable: {error}");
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
    let mut attempts = 0usize;
    for file in files {
        let diagnostics = match lsp.diagnostics(&file) {
            Ok(diagnostics) => diagnostics,
            Err(error) => {
                eprintln!("fix: LSP diagnostics unavailable: {error}");
                break;
            }
        };
        for diagnostic in diagnostics.iter().take(8) {
            let range = diagnostic_range(diagnostic);
            let actions = match lsp.code_actions(&file, range, diagnostic) {
                Ok(actions) => actions,
                Err(error) => {
                    eprintln!("fix: LSP code actions unavailable: {error}");
                    continue;
                }
            };
            for action in actions.into_iter().take(4) {
                attempts += 1;
                let paths: BTreeSet<PathBuf> =
                    action.edits.iter().map(|edit| edit.path.clone()).collect();
                let originals = read_originals(root, &paths);
                let plan_id = crate::undo::plan_id();
                let mut backup = crate::undo::Backup::capture(
                    root,
                    session,
                    &plan_id,
                    &paths.iter().cloned().collect::<Vec<_>>(),
                    false,
                )?;
                let step = plugin_api::EditStep {
                    title: action.title.clone(),
                    files: action.edits.clone(),
                    basis: None,
                };
                let applied = plugin_api::apply(root, &step);
                if applied.is_err() {
                    restore_originals(root, &originals);
                    backup.discard();
                    continue;
                }
                let output = run(root, request)?;
                if output.status.success() {
                    backup.finish(root)?;
                    return Ok(Some(LspSuccess {
                        plan_id,
                        action: action.title,
                        attempts,
                        file: file.clone(),
                        line: range.start.line as usize,
                    }));
                }
                restore_originals(root, &originals);
                backup.discard();
            }
        }
    }
    Ok(None)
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
    let mut root = PathBuf::from(".");
    let mut repro = None;
    let mut session = None;
    let mut symptom = None;
    let mut json = false;
    let mut sandbox = SandboxPolicy::Bwrap;
    let mut lsp = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                root = PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--root` requires a directory".to_string())?,
                );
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
                        .ok_or_else(|| "`--lsp` requires auto|rust|go|typescript|none".to_string())?
                        .clone(),
                );
                index += 2;
            }
            value => return Err(format!("unknown fix argument `{value}`")),
        }
    }
    let repro = repro.ok_or_else(|| {
        "`fix` requires `--repro \"<command>\"`; a green reproduction is not a fix".to_string()
    })?;
    Ok(Request {
        root,
        repro,
        session,
        symptom,
        json,
        sandbox,
        lsp,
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
            let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
            lines.insert(line, insertion.trim_end().to_string());
            let after = format!("{}\n", lines.join("\n"));
            return Ok(Some(Patch {
                path: path.strip_prefix(root).unwrap_or(&path).to_path_buf(),
                line,
                receiver,
                before: text,
                after,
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
