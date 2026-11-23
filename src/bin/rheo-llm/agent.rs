//! `--agent` mode: grounded command planning from an optional document,
//! mandatory confirmation before execution, `bwrap` write containment, and
//! postcondition verification.

use crate::{ask, cmd_help};
use rheo_reason::json::Json;
use std::io::{self, BufRead, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

#[derive(Debug, Clone)]
enum Check {
    DirExists(PathBuf),
    FileContains { path: PathBuf, text: Option<String> },
    Cwd(PathBuf),
}

#[derive(Debug, Clone)]
struct Step {
    command: String,
    basis: Option<(String, String)>,
    checks: Vec<Check>,
}

pub(crate) fn agent_command(args: &[String]) -> Result<ExitCode, String> {
    let mut root: Option<PathBuf> = None;
    let mut document: Option<String> = None;
    let mut prompts: Vec<String> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut yes = false;
    let mut json = false;
    let mut cache_dir: Option<String> = None;
    let mut refresh = false;
    let mut top = 5usize;

    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--agent" => index += 1,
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
            "--top" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--top` requires a number".to_string())?;
                let parsed: usize = value
                    .parse()
                    .map_err(|_| "`--top` requires a positive number".to_string())?;
                if parsed == 0 {
                    return Err("`--top` requires a positive number".to_string());
                }
                top = parsed;
                index += 2;
            }
            "--root" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--root` requires a directory".to_string())?;
                root = Some(PathBuf::from(value));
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
                if let Some((path, cleaned)) = ask::document_in_question(value) {
                    document.get_or_insert_with(|| path.display().to_string());
                    prompts.push(cleaned);
                } else {
                    prompts.push(value.clone());
                }
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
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
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" and ");
    if prompt.is_empty() {
        return Err("`--agent` requires a prompt (`-p \"...\"`)".to_string());
    }

    let root = root.unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    let root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;

    let doc_text = match &document {
        Some(path) => Some(ask::load_document(path, cache_dir.as_deref(), refresh)?),
        None if crate::library::has_books() => {
            let picked = crate::library::resolve_for_question(&prompt, top, cache_dir.as_deref())?;
            Some(ask::load_document(&picked, cache_dir.as_deref(), refresh)?)
        }
        None => None,
    };

    let steps = plan_steps(&prompt, &root, doc_text.as_deref())?;
    if steps.is_empty() {
        return Err(format!("could not plan safe commands for `{prompt}`"));
    }

    let script = steps
        .iter()
        .map(|s| s.command.as_str())
        .collect::<Vec<_>>()
        .join(" && ");

    if json && !yes {
        println!(
            "{}",
            Json::object(vec![
                ("status", Json::string("confirmation_required")),
                ("root", Json::string(root.display().to_string())),
                ("command", Json::string(&script)),
                ("steps", steps_json(&steps)),
            ])
            .render()
        );
        return Ok(ExitCode::from(1));
    }

    if !json {
        println!("approve running: {script}");
        println!("  root: {}", root.display());
        for (i, step) in steps.iter().enumerate() {
            if let Some((source, quote)) = &step.basis {
                println!(
                    "  {}. basis: {source} — \"{}\"",
                    i + 1,
                    compact_quote(quote)
                );
            }
        }
    }

    if !yes {
        eprint!("Proceed? [y/N]: ");
        io::stderr().flush().ok();
        let mut line = String::new();
        io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|e| format!("stdin: {e}"))?;
        let answer = line.trim().to_ascii_lowercase();
        if !matches!(answer.as_str(), "y" | "yes") {
            println!("aborted: no commands executed");
            return Ok(ExitCode::from(1));
        }
    }
    let output = run_sandboxed(&root, &script)?;
    let code = output.status.code().unwrap_or(1);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    let mut verified = code == 0;
    let mut check_reports = Vec::new();
    let mut cwd = root.clone();
    for step in &steps {
        for check in &step.checks {
            let ok = match check {
                Check::DirExists(rel) => cwd.join(rel).is_dir(),
                Check::FileContains { path, text } => {
                    let full = cwd.join(path);
                    match text {
                        Some(expected) => std::fs::read_to_string(&full)
                            .map(|body| body.contains(expected))
                            .unwrap_or(false),
                        None => full.is_file(),
                    }
                }
                Check::Cwd(rel) => {
                    let next = cwd.join(rel);
                    if next.is_dir() {
                        cwd = next;
                        true
                    } else {
                        false
                    }
                }
            };
            verified &= ok;
            check_reports.push((describe_check(check), ok));
        }
    }

    if json {
        println!(
            "{}",
            Json::object(vec![
                (
                    "status",
                    Json::string(if verified { "ok" } else { "failed" })
                ),
                ("exit", Json::number(code)),
                ("root", Json::string(root.display().to_string())),
                ("stdout", Json::string(stdout.trim())),
                ("stderr", Json::string(stderr.trim())),
                ("steps", steps_json(&steps)),
                (
                    "checks",
                    Json::array(
                        check_reports
                            .iter()
                            .map(|(label, ok)| {
                                Json::object(vec![
                                    ("check", Json::string(label.as_str())),
                                    ("ok", Json::bool(*ok)),
                                ])
                            })
                            .collect(),
                    ),
                ),
            ])
            .render()
        );
    } else {
        if !stdout.trim().is_empty() {
            println!("stdout: {}", stdout.trim());
        }
        if !stderr.trim().is_empty() {
            println!("stderr: {}", stderr.trim());
        }
        println!("exit: {code}");
        for (label, ok) in &check_reports {
            println!("verify {label}: {}", if *ok { "ok" } else { "FAILED" });
        }
    }

    Ok(if verified {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn plan_steps(prompt: &str, root: &Path, doc: Option<&str>) -> Result<Vec<Step>, String> {
    let clauses = split_clauses(prompt);
    let mut steps = Vec::new();
    let mut cwd = root.to_path_buf();
    for clause in clauses {
        let step = compile_clause(&clause, root, &mut cwd, doc)?;
        steps.push(step);
    }
    Ok(steps)
}

/// Split on ` and ` / ` then ` / `; ` outside quotes.
fn split_clauses(prompt: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let chars: Vec<(usize, char)> = prompt.char_indices().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let (byte_at, ch) = chars[i];
        if let Some(q) = quote {
            current.push(ch);
            if ch == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if matches!(ch, '"' | '\'') {
            quote = Some(ch);
            current.push(ch);
            i += 1;
            continue;
        }
        let rest = &prompt[byte_at..];
        let sep = if rest.starts_with("; ") {
            Some(2)
        } else if rest.to_ascii_lowercase().starts_with(" and ") {
            Some(5)
        } else if rest.to_ascii_lowercase().starts_with(" then ") {
            Some(6)
        } else {
            None
        };
        if let Some(len) = sep {
            let trimmed = current.trim().to_string();
            if !trimmed.is_empty() {
                out.push(trimmed);
            }
            current.clear();
            let target_byte = byte_at + len;
            while i < chars.len() && chars[i].0 < target_byte {
                i += 1;
            }
            continue;
        }
        current.push(ch);
        i += 1;
    }
    let trimmed = current.trim().to_string();
    if !trimmed.is_empty() {
        out.push(trimmed);
    }
    out
}

fn compile_clause(
    clause: &str,
    root: &Path,
    cwd: &mut PathBuf,
    doc: Option<&str>,
) -> Result<Step, String> {
    let lower = clause
        .trim()
        .trim_end_matches(['.', '?', '!'])
        .to_ascii_lowercase();

    // 1. Change directory: `cd <dir>` / `change [current/working] directory to <dir>`
    if let Some(dir_raw) = strip_cd_clause(clause, &lower) {
        let rel = safe_rel_path(&dir_raw, root, cwd)?;
        let next = cwd.join(&rel);
        *cwd = next;
        let quoted = shell_quote(&rel.display().to_string());
        return Ok(Step {
            command: format!("cd {quoted}"),
            basis: find_basis(doc, &["change the current directory", "cd: cd", "cd "]),
            checks: vec![Check::Cwd(rel)],
        });
    }

    // 2. Create directory/folder: `create/make a folder/directory [called/named] <name>`
    if let Some(dir_raw) = strip_mkdir_clause(clause, &lower) {
        let rel = safe_rel_path(&dir_raw, root, cwd)?;
        let quoted = shell_quote(&rel.display().to_string());
        return Ok(Step {
            command: format!("mkdir -p {quoted}"),
            basis: find_basis(doc, &["mkdir", "create a directory", "make a directory"]),
            checks: vec![Check::DirExists(rel)],
        });
    }

    // 3. Create/write/append file: `create a file named <name> with [the] text "<body">"`
    if let Some((file_raw, body, append)) = strip_file_clause(clause, &lower) {
        let rel = safe_rel_path(&file_raw, root, cwd)?;
        let quoted = shell_quote(&rel.display().to_string());
        let command = match &body {
            Some(text) => {
                let op = if append { ">>" } else { ">" };
                format!("cat {op} {quoted} <<'EOF'\n{text}\nEOF")
            }
            None => format!("touch {quoted}"),
        };
        return Ok(Step {
            command,
            basis: find_basis(
                doc,
                &["cat >", "create the file", "create a file", ">> file"],
            ),
            checks: vec![Check::FileContains {
                path: rel,
                text: body,
            }],
        });
    }

    // 4. Linux command with `--help` / `man` flag lookup:
    //    `run ls sorted by name`, `list files sorted by size`, `run du human readable`
    if let Some(step) = compile_command_help_clause(clause, &lower, doc)? {
        return Ok(step);
    }

    Err(format!(
        "unsupported agent step `{clause}` (supports folder creation, file create/write/append, cd, and `run <cmd> ...`)"
    ))
}

fn compile_command_help_clause(
    raw: &str,
    lower: &str,
    doc: Option<&str>,
) -> Result<Option<Step>, String> {
    let trimmed = raw.trim().trim_end_matches(['.', '?', '!']);
    let (cmd, rest_mod) = if let Some(prefix_len) = ["run ", "execute "]
        .iter()
        .find_map(|p| lower.starts_with(p).then_some(p.len()))
    {
        let after = trimmed[prefix_len..].trim();
        let mut parts = after.splitn(2, char::is_whitespace);
        let cmd = parts.next().unwrap_or("").trim();
        let rest = parts.next().unwrap_or("").trim();
        (cmd.to_ascii_lowercase(), rest.to_string())
    } else if lower.starts_with("list files") || lower.starts_with("list directory") {
        let rest = lower
            .strip_prefix("list files")
            .or_else(|| lower.strip_prefix("list directory"))
            .unwrap_or("")
            .trim();
        ("ls".to_string(), rest.to_string())
    } else {
        return Ok(None);
    };

    if cmd_help::resolve_on_path(&cmd).is_none() {
        return Err(format!("command `{cmd}` not found on PATH"));
    }
    let modifier = rest_mod.trim();
    if modifier.is_empty() {
        return Ok(Some(Step {
            command: cmd.clone(),
            basis: find_basis(doc, &[&cmd]),
            checks: Vec::new(),
        }));
    }
    let registry = crate::plugin_host::CliRegistry::load();
    let Some((source, matched)) = registry.lookup_command_flags(&cmd, modifier) else {
        return Err(format!(
            "could not read `--help` or `man` for `{cmd}` (or `bash-help` plugin disabled)"
        ));
    };
    if matched.is_empty() {
        return Err(format!("no attested flag in `{source}` for `{modifier}`"));
    }
    let (flag, quote) = &matched[0];
    Ok(Some(Step {
        command: format!("{cmd} {flag}"),
        basis: Some((source, quote.clone())),
        checks: Vec::new(),
    }))
}

fn strip_cd_clause(raw: &str, lower: &str) -> Option<String> {
    for prefix in [
        "cd ",
        "change current directory to ",
        "change the current directory to ",
        "change working directory to ",
        "change directory to ",
        "go to ",
        "enter ",
    ] {
        if lower.starts_with(prefix) {
            let tail = raw.trim().trim_end_matches(['.', '?', '!']);
            let arg = tail[prefix.len()..].trim();
            return clean_name_token(arg);
        }
    }
    None
}

fn strip_mkdir_clause(raw: &str, lower: &str) -> Option<String> {
    let trimmed_raw = raw.trim().trim_end_matches(['.', '?', '!']);
    for prefix in [
        "create a folder called ",
        "create a folder named ",
        "create folder called ",
        "create folder named ",
        "create a folder ",
        "create folder ",
        "make a folder called ",
        "make a folder named ",
        "make a folder ",
        "create a directory called ",
        "create a directory named ",
        "create directory called ",
        "create directory named ",
        "create a directory ",
        "create directory ",
        "make a directory called ",
        "make a directory named ",
        "make a directory ",
        "mkdir ",
    ] {
        if lower.starts_with(prefix) {
            return clean_name_token(trimmed_raw[prefix.len()..].trim());
        }
    }
    None
}

fn strip_file_clause(raw: &str, lower: &str) -> Option<(String, Option<String>, bool)> {
    let trimmed_raw = raw.trim().trim_end_matches(['.', '?', '!']);
    if let Some(rest_idx) = ["append ", "add "]
        .iter()
        .find_map(|p| lower.starts_with(p).then_some(p.len()))
        && let Some((payload, after_quote)) = leading_quote(&trimmed_raw[rest_idx..])
    {
        let after_lower = after_quote.trim().to_ascii_lowercase();
        if let Some(target_start) = ["to the file ", "to file ", "to "]
            .iter()
            .find_map(|p| after_lower.starts_with(p).then_some(p.len()))
            && let Some(name) = clean_name_token(after_quote.trim()[target_start..].trim())
        {
            return Some((name, Some(payload), true));
        }
    }

    let start = [
        "create a file named ",
        "create a file called ",
        "create file named ",
        "create file called ",
        "create a file ",
        "create file ",
        "make a file named ",
        "make a file called ",
        "make a file ",
        "write a file named ",
        "write a file called ",
        "write a file ",
        "touch ",
    ]
    .iter()
    .find_map(|prefix| lower.starts_with(prefix).then_some(prefix.len()))?;

    let rest = trimmed_raw[start..].trim();
    let rest_lower = rest.to_ascii_lowercase();
    for sep in [
        " with the text ",
        " with the content ",
        " with text ",
        " with content ",
        " containing ",
        " with ",
    ] {
        if let Some(pos) = rest_lower.find(sep) {
            let name = clean_name_token(rest[..pos].trim())?;
            let payload_raw = rest[pos + sep.len()..].trim();
            let payload = unquote(payload_raw);
            return Some((name, Some(payload), false));
        }
    }
    let name = clean_name_token(rest)?;
    Some((name, None, false))
}

fn leading_quote(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let q = text.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let rest = &text[q.len_utf8()..];
    let end = rest.find(q)?;
    Some((rest[..end].to_string(), &rest[end + q.len_utf8()..]))
}

fn unquote(text: &str) -> String {
    let t = text.trim();
    if let Some(inner) = t
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| t.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
    {
        inner.to_string()
    } else {
        t.to_string()
    }
}

fn clean_name_token(raw: &str) -> Option<String> {
    let token = unquote(raw.split_whitespace().next()?);
    (!token.is_empty()).then_some(token)
}

/// Refuse absolute paths, `..` traversal, or paths escaping `root`.
fn safe_rel_path(raw: &str, root: &Path, cwd: &Path) -> Result<PathBuf, String> {
    let path = Path::new(raw);
    if path.is_absolute() {
        return Err(format!("path `{raw}` is absolute; refused"));
    }
    let mut depth = 0usize;
    let rel_cwd = cwd.strip_prefix(root).unwrap_or(Path::new(""));
    for comp in rel_cwd.components() {
        if matches!(comp, Component::Normal(_)) {
            depth += 1;
        }
    }
    for comp in path.components() {
        match comp {
            Component::Normal(_) => depth += 1,
            Component::CurDir => {}
            Component::ParentDir => {
                if depth == 0 {
                    return Err(format!("path `{raw}` escapes workspace root; refused"));
                }
                depth -= 1;
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!("path `{raw}` is not workspace-relative; refused"));
            }
        }
    }
    Ok(path.to_path_buf())
}

fn shell_quote(value: &str) -> String {
    if value
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/'))
    {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', "'\\''"))
    }
}

fn find_basis(doc: Option<&str>, needles: &[&str]) -> Option<(String, String)> {
    let doc = doc?;
    let pages = ask::parse_pages(doc);
    for needle in needles {
        let needle_low = needle.to_ascii_lowercase();
        for page in &pages {
            for line in page.text.lines() {
                if line.to_ascii_lowercase().contains(&needle_low) {
                    return Some((format!("p{}", page.number), line.trim().to_string()));
                }
            }
        }
    }
    None
}

fn compact_quote(quote: &str) -> String {
    let trimmed = quote.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.chars().count() <= 80 {
        trimmed
    } else {
        let prefix: String = trimmed.chars().take(77).collect();
        format!("{prefix}…")
    }
}

fn run_sandboxed(root: &Path, script: &str) -> Result<std::process::Output, String> {
    let bwrap = Path::new("/usr/bin/bwrap");
    if bwrap.is_file() {
        let mut cmd = Command::new(bwrap);
        cmd.args(["--die-with-parent", "--ro-bind", "/", "/"])
            .args(["--dev", "/dev", "--proc", "/proc"])
            .arg("--bind")
            .arg(root)
            .arg(root)
            .args(["--unshare-net", "--clearenv"])
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .arg("--setenv")
            .arg("PATH")
            .arg(std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string()))
            .arg("--setenv")
            .arg("HOME")
            .arg(root)
            .args(["--setenv", "LANG", "C.UTF-8"])
            .arg("--chdir")
            .arg(root)
            .args(["bash", "-c", script]);
        return cmd.output().map_err(|e| format!("bwrap: {e}"));
    }
    Command::new("bash")
        .args(["-c", script])
        .current_dir(root)
        .output()
        .map_err(|e| format!("bash: {e}"))
}

fn describe_check(check: &Check) -> String {
    match check {
        Check::DirExists(p) => format!("dir {}", p.display()),
        Check::FileContains {
            path,
            text: Some(_),
        } => format!("file {} (content)", path.display()),
        Check::FileContains { path, text: None } => format!("file {}", path.display()),
        Check::Cwd(p) => format!("cwd {}", p.display()),
    }
}

fn steps_json(steps: &[Step]) -> Json {
    Json::array(
        steps
            .iter()
            .map(|step| {
                let basis = match &step.basis {
                    Some((source, quote)) => Json::object(vec![
                        ("source", Json::string(source)),
                        ("quote", Json::string(quote)),
                    ]),
                    None => Json::Null,
                };
                Json::object(vec![
                    ("command", Json::string(&step.command)),
                    ("basis", basis),
                ])
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_multi_step_folder_and_file_safely() {
        let root = PathBuf::from("/tmp/rheo-agent-plan-test");
        let steps = plan_steps(
            "create a folder called test and create a file named hello.txt with the text \"world\"",
            &root,
            None,
        )
        .expect("plan");
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].command, "mkdir -p test");
        assert_eq!(steps[1].command, "cat > hello.txt <<'EOF'\nworld\nEOF");
    }

    #[test]
    fn refuses_path_escape() {
        let root = PathBuf::from("/tmp/rheo-agent-plan-test");
        assert!(plan_steps("create a file named ../escape.txt", &root, None).is_err());
        assert!(plan_steps("create a folder called /etc/evil", &root, None).is_err());
    }
}
