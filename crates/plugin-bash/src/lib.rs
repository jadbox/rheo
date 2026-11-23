//! Deterministic bash action planning and sandboxed execution.
//!
//! The planner is a small clause compiler, not a language model. It recognizes
//! a conservative fragment — `cd`, folder creation, file create/write/append,
//! `run <cmd> ...`, and `list files ...` — and refuses anything else. Command
//! flags are resolved through a caller-supplied `--help`/`man` lookup, so the
//! CLI's `agent` plugin supplies the attested flags.
//!
//! Nothing runs without an explicit plan: the caller presents the numbered
//! commands and asks the user to approve them before `execute` is called.

use std::path::{Component, Path, PathBuf};
use std::process::Command;

/// One page of the optional source document used for plan provenance.
#[derive(Debug, Clone)]
pub struct Page {
    pub number: usize,
    pub text: String,
}

/// `(source, quote)` for a command flag or document line.
pub type Basis = (String, String);

/// A `--help` / `man` lookup: `(command, modifier) -> (source, matched flags)`.
pub type HelpLookup<'a> = dyn Fn(&str, &str) -> Option<(String, Vec<(String, String)>)> + 'a;

#[derive(Debug, Clone)]
pub enum Check {
    DirExists(PathBuf),
    FileContains { path: PathBuf, text: Option<String> },
    FileAbsent(PathBuf),
    Cwd(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Step {
    pub command: String,
    pub basis: Option<Basis>,
    pub checks: Vec<Check>,
}

#[derive(Debug, Clone)]
pub struct CheckReport {
    pub label: String,
    pub ok: bool,
}

#[derive(Debug, Clone)]
pub struct Execution {
    pub exit: i32,
    pub stdout: String,
    pub stderr: String,
    pub checks: Vec<CheckReport>,
    pub verified: bool,
}

/// Compile a prompt into sequential bash steps.
pub fn plan(
    prompt: &str,
    root: &Path,
    pages: &[Page],
    help: &HelpLookup<'_>,
) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    let mut cwd = root.to_path_buf();
    let mut last_file: Option<PathBuf> = None;
    let mut last_cwd: Option<PathBuf> = None;
    for clause in split_clauses(prompt) {
        steps.push(compile_clause(
            &clause,
            root,
            &mut cwd,
            &mut last_file,
            &mut last_cwd,
            pages,
            help,
        )?);
    }
    Ok(steps)
}

/// Run each step in the sandbox and verify its postconditions immediately, so
/// a later rename does not invalidate an earlier file check.
pub fn execute(root: &Path, steps: &[Step]) -> Result<Execution, String> {
    let mut cwd = root.to_path_buf();
    let mut exit = 0;
    let mut stdout = String::new();
    let mut stderr = String::new();
    let mut verified = true;
    let mut checks = Vec::new();
    for step in steps {
        let output = run_sandboxed(root, &cwd, &step.command)?;
        exit = output.status.code().unwrap_or(1);
        append_output(&mut stdout, &output.stdout);
        append_output(&mut stderr, &output.stderr);
        if exit != 0 {
            verified = false;
            break;
        }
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
                Check::FileAbsent(rel) => !cwd.join(rel).exists(),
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
            checks.push(CheckReport {
                label: describe_check(check),
                ok,
            });
            if !ok {
                break;
            }
        }
        if !verified {
            break;
        }
    }
    Ok(Execution {
        exit,
        stdout,
        stderr,
        checks,
        verified,
    })
}

fn append_output(buffer: &mut String, bytes: &[u8]) {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_end();
    if text.is_empty() {
        return;
    }
    if !buffer.is_empty() {
        buffer.push('\n');
    }
    buffer.push_str(text);
}

/// Short, single-line description of a check for the approval report.
pub fn compact_quote(quote: &str) -> String {
    let trimmed = quote.split_whitespace().collect::<Vec<_>>().join(" ");
    if trimmed.chars().count() <= 80 {
        trimmed
    } else {
        let prefix: String = trimmed.chars().take(77).collect();
        format!("{prefix}…")
    }
}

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
        } else if rest.to_ascii_lowercase().starts_with(" and then ") {
            Some(10)
        } else if rest.to_ascii_lowercase().starts_with(", then ") {
            Some(7)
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

#[derive(Debug, Clone)]
struct CodeExample {
    file: String,
    code: Vec<String>,
    commands: Vec<String>,
    page: usize,
    quote: String,
}

fn code_tokens(text: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "into", "make", "create", "write",
        "file", "program", "how", "do", "does", "did", "can", "use", "using", "a", "an", "to",
        "in", "on", "of",
    ];
    let mut seen = std::collections::BTreeSet::new();
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|token| token.len() >= 3 && !STOP.contains(token) && seen.insert(token.to_string()))
        .map(str::to_string)
        .collect()
}

/// Split `make a hello world rust file that says hello cat` into the program
/// description and the requested output.
fn split_output_clause(prompt: &str) -> (String, Option<String>) {
    let lower = prompt.to_ascii_lowercase();
    for marker in [
        " that says ",
        " that prints ",
        " which says ",
        " which prints ",
        " saying ",
        " to print ",
        " prints ",
        " says ",
        " outputs ",
    ] {
        if let Some(position) = lower.find(marker) {
            let program = prompt[..position].to_string();
            let output = prompt[position + marker.len()..]
                .trim()
                .trim_end_matches(['?', '.', '!'])
                .trim()
                .trim_matches(['"', '\''])
                .trim();
            if !output.is_empty() {
                return (program, Some(output.to_string()));
            }
        }
    }
    (prompt.to_string(), None)
}

fn is_print_line(line: &str) -> bool {
    [
        "println!",
        "print!",
        "puts",
        "printf",
        "console.log",
        "echo",
    ]
    .iter()
    .any(|needle| line.contains(needle))
}

fn replace_first_literal(line: &str, output: &str) -> Option<String> {
    let quote_index = line.find(['"', '\''])?;
    let quote = line.as_bytes()[quote_index] as char;
    let rest = &line[quote_index + 1..];
    let end = rest.find(quote)?;
    let escaped = output
        .replace('\\', "\\\\")
        .replace(quote, &format!("\\{quote}"));
    Some(format!(
        "{}{}{}",
        &line[..=quote_index],
        escaped,
        &rest[end..]
    ))
}

/// Replace the first print literal with the requested output.
fn substitute_output(code: &[String], output: Option<&str>) -> Vec<String> {
    let Some(output) = output else {
        return code.to_vec();
    };
    let mut result = Vec::new();
    let mut replaced = false;
    for line in code {
        if !replaced
            && is_print_line(line)
            && let Some(new_line) = replace_first_literal(line, output)
        {
            result.push(new_line);
            replaced = true;
            continue;
        }
        result.push(line.clone());
    }
    result
}

/// Find an attested `Filename: ...` code block whose local context matches the
/// prompt content words, plus the commands the page shows after it.
fn find_code_example(prompt: &str, pages: &[Page]) -> Option<CodeExample> {
    let (program, output) = split_output_clause(prompt);
    let tokens = code_tokens(&program);
    if tokens.len() < 2 {
        return None;
    }
    let mut best: Option<(usize, CodeExample)> = None;
    for page in pages {
        let lines: Vec<&str> = page.text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            let trimmed = line.trim();
            let Some(name) = trimmed.strip_prefix("Filename:") else {
                continue;
            };
            let Some(file) = name.split_whitespace().next() else {
                continue;
            };
            if !file.contains('.') {
                continue;
            }
            let mut code = Vec::new();
            let mut next = index + 1;
            while next < lines.len() && code.len() < 60 {
                let line = lines[next].trim();
                if line.is_empty() {
                    if code.is_empty() {
                        next += 1;
                        continue;
                    }
                    break;
                }
                if line.starts_with("Listing ")
                    || line.starts_with("Figure ")
                    || line.starts_with("Note ")
                    || line.starts_with("Filename:")
                    || line.starts_with("$ ")
                {
                    break;
                }
                code.push(line.to_string());
                next += 1;
            }
            if code.is_empty() {
                continue;
            }
            // Score the code block itself, not the surrounding prose: an
            // unrelated Cargo.toml must not win because the chapter mentions
            // the same words.
            let code_words: std::collections::BTreeSet<String> = code
                .join(" ")
                .to_ascii_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| word.len() >= 3)
                .map(str::to_string)
                .collect();
            let score = tokens
                .iter()
                .filter(|token| code_words.contains(*token))
                .count();
            if score < 2 {
                continue;
            }
            let code = substitute_output(&code, output.as_deref());
            let stem = file.split('.').next().unwrap_or(file);
            let mut commands = Vec::new();
            for line in lines.iter().skip(index + 1) {
                let trimmed = line.trim();
                let command = if let Some(command) = trimmed.strip_prefix("$ ") {
                    Some(command.trim())
                } else if trimmed.starts_with("./") {
                    Some(trimmed)
                } else {
                    None
                };
                let Some(command) = command else {
                    continue;
                };
                if commands.len() >= 3 {
                    break;
                }
                if command.contains(stem)
                    || command.starts_with("rustc")
                    || command.starts_with("cargo")
                    || command.starts_with("python")
                    || command.starts_with("bash")
                    || command.starts_with("node")
                    || command.starts_with("./")
                {
                    commands.push(command.to_string());
                }
            }
            let example = CodeExample {
                file: file.to_string(),
                code,
                commands,
                page: page.number,
                quote: trimmed.to_string(),
            };
            if best
                .as_ref()
                .is_none_or(|(best_score, _)| score > *best_score)
            {
                best = Some((score, example));
            }
        }
    }
    best.map(|(_, example)| example)
}

fn plan_code_example(
    prompt: &str,
    root: &Path,
    cwd: &Path,
    last_file: &mut Option<PathBuf>,
    last_cwd: &mut Option<PathBuf>,
    pages: &[Page],
) -> Option<Result<Step, String>> {
    let example = find_code_example(prompt, pages)?;
    let rel = match safe_rel_path(&example.file, root, cwd) {
        Ok(rel) => rel,
        Err(error) => return Some(Err(error)),
    };
    let quoted = shell_quote(&rel.display().to_string());
    let code = example.code.join("\n");
    let mut command = format!("cat > {quoted} <<'EOF'\n{code}\nEOF");
    for extra in &example.commands {
        command.push('\n');
        command.push_str(extra);
    }
    *last_file = Some(rel.clone());
    *last_cwd = Some(cwd.to_path_buf());
    Some(Ok(Step {
        command,
        basis: Some((format!("p{}", example.page), example.quote)),
        checks: vec![Check::FileContains {
            path: rel,
            text: Some(code),
        }],
    }))
}

fn compile_clause(
    clause: &str,
    root: &Path,
    cwd: &mut PathBuf,
    last_file: &mut Option<PathBuf>,
    last_cwd: &mut Option<PathBuf>,
    pages: &[Page],
    help: &HelpLookup<'_>,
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
            basis: find_basis(pages, &["change the current directory", "cd: cd", "cd "]),
            checks: vec![Check::Cwd(rel)],
        });
    }

    // 2. Create directory/folder: `create/make a folder/directory [called/named] <name>`
    if let Some(dir_raw) = strip_mkdir_clause(clause, &lower) {
        let rel = safe_rel_path(&dir_raw, root, cwd)?;
        let quoted = shell_quote(&rel.display().to_string());
        return Ok(Step {
            command: format!("mkdir -p {quoted}"),
            basis: find_basis(pages, &["mkdir", "create a directory", "make a directory"]),
            checks: vec![Check::DirExists(rel)],
        });
    }

    // 3. Rename/move a file: `rename the file as <name>`, `rename <src> to <dst>`, `mv <src> <dst>`
    if let Some((src_raw, dst_raw)) = strip_rename_clause(clause, &lower) {
        let src_rel = match src_raw {
            Some(raw) => safe_rel_path(&raw, root, cwd)?,
            None => {
                let last = last_file
                    .clone()
                    .ok_or_else(|| "rename needs a source file; name it explicitly".to_string())?;
                if last_cwd.as_deref() != Some(cwd.as_path()) {
                    return Err(
                        "rename source is not in the current directory; name it explicitly"
                            .to_string(),
                    );
                }
                last
            }
        };
        let dst_rel = safe_rel_path(&dst_raw, root, cwd)?;
        *last_file = Some(dst_rel.clone());
        *last_cwd = Some(cwd.clone());
        let src = shell_quote(&src_rel.display().to_string());
        let dst = shell_quote(&dst_rel.display().to_string());
        return Ok(Step {
            command: format!("mv {src} {dst}"),
            basis: find_basis(pages, &["mv ", "rename", "move"]),
            checks: vec![
                Check::FileContains {
                    path: dst_rel,
                    text: None,
                },
                Check::FileAbsent(src_rel),
            ],
        });
    }

    // 4. Create/write/append file: `create a file named <name> with [the] text "<body>"`
    if let Some((file_raw, body, append)) = strip_file_clause(clause, &lower) {
        let rel = safe_rel_path(&file_raw, root, cwd)?;
        let quoted = shell_quote(&rel.display().to_string());
        let op = if append { ">>" } else { ">" };
        let (command, needles): (String, &[&str]) = match &body {
            // A one-line payload is clearest as printf; a heredoc is reserved
            // for multi-line text.
            Some(text) if !text.contains('\n') => (
                format!("printf '%s\\n' {} {op} {quoted}", shell_quote_single(text)),
                if append {
                    APPEND_NEEDLES
                } else {
                    WRITE_SINGLE_NEEDLES
                },
            ),
            Some(text) => (
                format!("cat {op} {quoted} <<'EOF'\n{text}\nEOF"),
                if append {
                    APPEND_NEEDLES
                } else {
                    WRITE_MULTI_NEEDLES
                },
            ),
            None => (format!("touch {quoted}"), TOUCH_NEEDLES),
        };
        *last_file = Some(rel.clone());
        *last_cwd = Some(cwd.clone());
        return Ok(Step {
            command,
            basis: find_basis(pages, needles),
            checks: vec![Check::FileContains {
                path: rel,
                text: body,
            }],
        });
    }

    // 4b. An attested code example in the selected document:
    //     `make a hello world rust file` -> `Filename: main.rs` + code + run.
    if let Some(result) = plan_code_example(clause, root, cwd.as_path(), last_file, last_cwd, pages)
    {
        return result;
    }

    // 5. Linux command with `--help` / `man` flag lookup:
    //    `run ls sorted by name`, `list files sorted by size`, `run du human readable`
    if let Some(step) = compile_command_help_clause(clause, &lower, pages, help)? {
        return Ok(step);
    }

    Err(format!(
        "unsupported action step `{clause}` (supports folder creation, file create/write/append, rename/mv, cd, and `run <cmd> ...`)"
    ))
}

fn compile_command_help_clause(
    raw: &str,
    lower: &str,
    pages: &[Page],
    help: &HelpLookup<'_>,
) -> Result<Option<Step>, String> {
    let trimmed = raw.trim().trim_end_matches(['.', '?', '!']);
    let (cmd, rest_mod) = if let Some(prefix_len) = ["run ", "execute "]
        .iter()
        .find_map(|prefix| lower.starts_with(prefix).then_some(prefix.len()))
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

    if !command_on_path(&cmd) {
        return Err(format!("command `{cmd}` not found on PATH"));
    }
    let modifier = rest_mod.trim();
    if modifier.is_empty() {
        return Ok(Some(Step {
            command: cmd.clone(),
            basis: find_basis(pages, &[&cmd]),
            checks: Vec::new(),
        }));
    }
    let Some((source, matched)) = help(&cmd, modifier) else {
        return Err(format!(
            "could not read `--help` or `man` for `{cmd}` (or the agent plugin is disabled)"
        ));
    };
    if matched.is_empty() {
        return Err(format!(
            "no attested flag or subcommand in `{source}` for `{modifier}`"
        ));
    }
    let flags = matched
        .iter()
        .map(|(flag, _)| flag.clone())
        .collect::<Vec<_>>()
        .join(" ");
    let quote = matched[0].1.clone();
    Ok(Some(Step {
        command: format!("{cmd} {flags}"),
        basis: Some((source, quote)),
        checks: Vec::new(),
    }))
}

/// Whether a command is found on `PATH` (or is an executable path).
pub fn command_on_path(cmd: &str) -> bool {
    let as_path = Path::new(cmd);
    if as_path.components().count() > 1 {
        return is_executable(as_path);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|dir| is_executable(&dir.join(cmd)))
}

fn is_executable(path: &Path) -> bool {
    path.is_file()
        && std::fs::metadata(path)
            .map(|meta| {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    meta.permissions().mode() & 0o111 != 0
                }
                #[cfg(not(unix))]
                {
                    let _ = meta;
                    true
                }
            })
            .unwrap_or(false)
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

fn strip_rename_clause(raw: &str, lower: &str) -> Option<(Option<String>, String)> {
    let trimmed = raw.trim().trim_end_matches(['.', '?', '!']);
    for prefix in [
        "rename the file as ",
        "rename the file to ",
        "rename it as ",
        "rename it to ",
    ] {
        if lower.starts_with(prefix) {
            return clean_name_token(trimmed[prefix.len()..].trim()).map(|dst| (None, dst));
        }
    }
    for prefix in ["rename the file ", "rename file ", "rename ", "mv "] {
        if lower.starts_with(prefix) {
            let rest = trimmed[prefix.len()..].trim();
            for separator in [" to ", " as ", " -> "] {
                if let Some((src, dst)) = rest.split_once(separator) {
                    return Some((Some(clean_name_token(src)?), clean_name_token(dst)?));
                }
            }
            let mut parts = rest.split_whitespace();
            let src = parts.next()?;
            let dst = parts.next()?;
            return Some((Some(clean_name_token(src)?), clean_name_token(dst)?));
        }
    }
    None
}

fn strip_file_clause(raw: &str, lower: &str) -> Option<(String, Option<String>, bool)> {
    let trimmed_raw = raw.trim().trim_end_matches(['.', '?', '!']);
    if let Some(rest_idx) = ["append ", "add "]
        .iter()
        .find_map(|prefix| lower.starts_with(prefix).then_some(prefix.len()))
        && let Some((payload, after_quote)) = leading_quote(&trimmed_raw[rest_idx..])
    {
        let after_lower = after_quote.trim().to_ascii_lowercase();
        if let Some(target_start) = ["to the file ", "to file ", "to "]
            .iter()
            .find_map(|prefix| after_lower.starts_with(prefix).then_some(prefix.len()))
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
            let payload = strip_location_tail(unquote(payload_raw));
            return Some((name, Some(payload), false));
        }
    }
    let name = clean_name_token(rest)?;
    Some((name, None, false))
}

fn leading_quote(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let rest = &text[quote.len_utf8()..];
    let end = rest.find(quote)?;
    Some((rest[..end].to_string(), &rest[end + quote.len_utf8()..]))
}

/// "cat in it" / "hello in the file" -> "cat" / "hello".
fn strip_location_tail(payload: String) -> String {
    let lower = payload.to_ascii_lowercase();
    for suffix in [" in it", " inside", " in the file", " into it"] {
        if lower.ends_with(suffix) {
            return payload[..payload.len() - suffix.len()].trim().to_string();
        }
    }
    payload
}

fn unquote(text: &str) -> String {
    let trimmed = text.trim();
    if let Some(inner) = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .or_else(|| {
            trimmed
                .strip_prefix('\'')
                .and_then(|s| s.strip_suffix('\''))
        })
    {
        inner.to_string()
    } else {
        trimmed.to_string()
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

const WRITE_SINGLE_NEEDLES: &[&str] = &[
    "printf \"",
    "printf '",
    "printf ",
    "cat > ",
    "create the file",
    "create a file",
];
const WRITE_MULTI_NEEDLES: &[&str] = &["cat > ", "create the file", "create a file"];
const APPEND_NEEDLES: &[&str] = &["cat >> ", ">> file", "append to", "create the file"];
const TOUCH_NEEDLES: &[&str] = &["touch ", "create the file"];

fn shell_quote_single(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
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

fn find_basis(pages: &[Page], needles: &[&str]) -> Option<Basis> {
    for needle in needles {
        let needle_low = needle.to_ascii_lowercase();
        for page in pages {
            for line in page.text.lines() {
                if line.to_ascii_lowercase().contains(&needle_low) {
                    return Some((format!("p{}", page.number), line.trim().to_string()));
                }
            }
        }
    }
    None
}

fn describe_check(check: &Check) -> String {
    match check {
        Check::DirExists(path) => format!("dir {}", path.display()),
        Check::FileContains {
            path,
            text: Some(_),
        } => format!("file {} (content)", path.display()),
        Check::FileContains { path, text: None } => format!("file {}", path.display()),
        Check::FileAbsent(path) => format!("absent {}", path.display()),
        Check::Cwd(path) => format!("cwd {}", path.display()),
    }
}

fn run_sandboxed(root: &Path, cwd: &Path, script: &str) -> Result<std::process::Output, String> {
    let bwrap = Path::new("/usr/bin/bwrap");
    if bwrap.is_file() {
        let mut cmd = Command::new(bwrap);
        cmd.args(["--die-with-parent", "--ro-bind", "/", "/"])
            .args(["--dev", "/dev", "--proc", "/proc"])
            .arg("--bind")
            .arg(root)
            .arg(root)
            .args(["--unshare-net", "--clearenv"])
            .arg("--setenv")
            .arg("PATH")
            .arg(std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string()))
            .arg("--setenv")
            .arg("HOME")
            .arg(root)
            .args(["--setenv", "LANG", "C.UTF-8"])
            .arg("--chdir")
            .arg(cwd)
            .args(["bash", "-c", script]);
        return cmd.output().map_err(|error| format!("bwrap: {error}"));
    }
    Command::new("bash")
        .args(["-c", script])
        .current_dir(cwd)
        .output()
        .map_err(|error| format!("bash: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_multi_step_folder_and_file_safely() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let steps = plan(
            "create a folder called test and create a file named hello.txt with the text \"world\"",
            &root,
            &[],
            &|_, _| None,
        )
        .expect("plan");
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].command, "mkdir -p test");
        assert_eq!(steps[1].command, "printf '%s\\n' 'world' > hello.txt");
    }

    #[test]
    fn file_payload_drops_a_location_tail() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let steps = plan(
            "make a file test.txt with cat in it",
            &root,
            &[],
            &|_, _| None,
        )
        .expect("plan");
        assert_eq!(steps[0].command, "printf '%s\\n' 'cat' > test.txt");
    }

    #[test]
    fn plans_create_then_rename() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let steps = plan(
            "make a file test.txt with cat in it and then rename the file as hello.txt",
            &root,
            &[],
            &|_, _| None,
        )
        .expect("plan");
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].command, "printf '%s\\n' 'cat' > test.txt");
        assert_eq!(steps[1].command, "mv test.txt hello.txt");
        assert!(matches!(steps[1].checks[1], Check::FileAbsent(_)));
    }

    #[test]
    fn resolves_a_subcommand_by_description() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let help = |_cmd: &str, _modifier: &str| {
            Some((
                "cargo --help".to_string(),
                vec![(
                    "build".to_string(),
                    "build, b    Compile a local package".to_string(),
                )],
            ))
        };
        let steps = plan("run cargo compile for rust", &root, &[], &help).expect("plan");
        assert_eq!(steps[0].command, "cargo build");
        assert_eq!(
            steps[0].basis,
            Some((
                "cargo --help".to_string(),
                "build, b    Compile a local package".to_string()
            ))
        );
    }

    #[test]
    fn plans_an_attested_code_example() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let pages = vec![Page {
            number: 350,
            text: "Filename: main.rs\nfn main() {\nprintln!(\"Hello, world!\");\n}\nListing 1-1: A program that prints Hello, world!\n$ rustc main.rs\n$ ./main\n".to_string(),
        }];
        let steps =
            plan("make a hello world rust file", &root, &pages, &|_, _| None).expect("plan");
        assert!(steps[0].command.contains("cat > main.rs <<'EOF'"));
        assert!(steps[0].command.contains("Hello, world!"));
        assert!(steps[0].command.contains("rustc main.rs"));
        assert!(steps[0].command.contains("./main"));
    }

    #[test]
    fn selects_the_matching_block_and_rewrites_its_output() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let pages = vec![
            Page {
                number: 22,
                text: "Filename: Cargo.toml\n[package]\nname = \"guessing_game\"\nListing 2-1: Cargo manifest\n".to_string(),
            },
            Page {
                number: 13,
                text: "Filename: main.rs\nfn main() {\nprintln!(\"Hello, world!\");\n}\nListing 1-1: A program that prints Hello, world!\n$ rustc main.rs\n$ ./main\n".to_string(),
            },
        ];
        let steps = plan(
            "make a hello world rust file that says hello cat",
            &root,
            &pages,
            &|_, _| None,
        )
        .expect("plan");
        assert!(steps[0].command.contains("cat > main.rs"), "{:?}", steps[0]);
        assert!(
            steps[0].command.contains("println!(\"hello cat\");"),
            "{:?}",
            steps[0]
        );
        assert!(!steps[0].command.contains("Cargo.toml"), "{:?}", steps[0]);
    }

    #[test]
    fn refuses_path_escape() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        assert!(
            plan("create a file named ../escape.txt", &root, &[], &|_, _| {
                None
            })
            .is_err()
        );
        assert!(plan("create a folder called /etc/evil", &root, &[], &|_, _| None).is_err());
    }
}
