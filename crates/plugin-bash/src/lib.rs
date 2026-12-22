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

use plugin_api::unquote;
/// Neutral plugin protocol types, re-exported so the bash planner's public
/// signature does not change.
pub use plugin_api::{Basis, HelpLookup, Page, SandboxPolicy, Source};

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
/// A structure oracle that folds a patch listing over its base.
pub type MergeFn<'a> = dyn Fn(&str, &str, &str) -> Option<String> + 'a;
/// A structure oracle that renames a part's function to its request name.
pub type BindFn<'a> = dyn Fn(&str, &str, &[String], &str) -> Option<String> + 'a;

/// The structure oracles the host injects (the language server). `merge` folds
/// a patch listing over its base; `bind` renames a part's function to the name
/// the request gives it.
/// One attested step of a construction: the rule, the source it cites, and the
/// postcondition it establishes. The program is the realization of the steps.
#[derive(Debug, Clone)]
pub struct DerivationStep {
    pub rule: String,
    pub source: String,
    pub quote: String,
    pub detail: String,
    pub postcondition: String,
    pub oracle: Option<String>,
}

pub struct Oracles<'a> {
    pub merge: &'a MergeFn<'a>,
    pub bind: &'a BindFn<'a>,
}

pub fn plan(
    prompt: &str,
    root: &Path,
    pages: &[Page],
    help: &HelpLookup<'_>,
) -> Result<Vec<Step>, String> {
    plan_with(
        prompt,
        root,
        pages,
        help,
        &Oracles {
            merge: &|_, _, _| None,
            bind: &|_, _, _, _| None,
        },
    )
}

/// Like `plan`, with structure oracles that fold a patch over its base and bind
/// a part's function name (the LSP). Each returns `None` to leave the source
/// as written.
pub fn plan_with(
    prompt: &str,
    root: &Path,
    pages: &[Page],
    help: &HelpLookup<'_>,
    oracles: &Oracles<'_>,
) -> Result<Vec<Step>, String> {
    plan_with_derivation(prompt, root, pages, help, oracles, &mut Vec::new())
}

/// Like `plan_with`, and also records the attested construction steps (rule,
/// source, quote, postcondition, oracle) for the plan certificate.
pub fn plan_with_derivation(
    prompt: &str,
    root: &Path,
    pages: &[Page],
    help: &HelpLookup<'_>,
    oracles: &Oracles<'_>,
    derivation: &mut Vec<DerivationStep>,
) -> Result<Vec<Step>, String> {
    let mut planner = Planner::new(root);
    let mut steps = Vec::new();
    for clause in split_clauses(prompt) {
        steps.extend(
            planner.clause_with_derivation(&clause, root, pages, help, oracles, derivation)?,
        );
    }
    Ok(steps)
}

/// Stateful clause planner. A composer can feed clauses one at a time and keep
/// `cwd`/last-file state across shell clauses, interleaving other plan kinds.
pub struct Planner {
    cwd: PathBuf,
    last_file: Option<PathBuf>,
    last_cwd: Option<PathBuf>,
}

impl Planner {
    pub fn new(root: &Path) -> Self {
        Self {
            cwd: root.to_path_buf(),
            last_file: None,
            last_cwd: None,
        }
    }

    pub fn clause(
        &mut self,
        clause: &str,
        root: &Path,
        pages: &[Page],
        help: &HelpLookup<'_>,
    ) -> Result<Vec<Step>, String> {
        self.clause_with(
            clause,
            root,
            pages,
            help,
            &Oracles {
                merge: &|_, _, _| None,
                bind: &|_, _, _, _| None,
            },
        )
    }

    pub fn clause_with(
        &mut self,
        clause: &str,
        root: &Path,
        pages: &[Page],
        help: &HelpLookup<'_>,
        oracles: &Oracles<'_>,
    ) -> Result<Vec<Step>, String> {
        self.clause_with_derivation(clause, root, pages, help, oracles, &mut Vec::new())
    }

    pub fn clause_with_derivation(
        &mut self,
        clause: &str,
        root: &Path,
        pages: &[Page],
        help: &HelpLookup<'_>,
        oracles: &Oracles<'_>,
        derivation: &mut Vec<DerivationStep>,
    ) -> Result<Vec<Step>, String> {
        compile_clause(
            clause,
            root,
            &mut self.cwd,
            &mut self.last_file,
            &mut self.last_cwd,
            pages,
            help,
            oracles,
            derivation,
        )
    }
}

/// Run each step in the sandbox and verify its postconditions immediately, so
/// a later rename does not invalidate an earlier file check.
pub fn execute(root: &Path, steps: &[Step]) -> Result<Execution, String> {
    let mut executor = Executor::new(root);
    for step in steps {
        executor.run_step(root, step)?;
        if !executor.verified {
            break;
        }
    }
    Ok(executor.into_execution())
}

/// Stateful sandbox executor. `cwd` advances on a `cd` step, so a heterogeneous
/// plan can run shell steps with the same directory state.
pub struct Executor {
    pub cwd: PathBuf,
    pub exit: i32,
    pub stdout: String,
    pub stderr: String,
    pub checks: Vec<CheckReport>,
    pub verified: bool,
    policy: SandboxPolicy,
}

impl Executor {
    pub fn new(root: &Path) -> Self {
        Self::with_policy(root, SandboxPolicy::Bwrap)
    }

    pub fn with_policy(root: &Path, policy: SandboxPolicy) -> Self {
        Self {
            cwd: root.to_path_buf(),
            exit: 0,
            stdout: String::new(),
            stderr: String::new(),
            checks: Vec::new(),
            verified: true,
            policy,
        }
    }

    /// Run one step. Returns `Err` only when `run_sandboxed` is `Err`.
    /// That is, when the sandbox itself cannot start.
    pub fn run_step(&mut self, root: &Path, step: &Step) -> Result<(), String> {
        let output = run_sandboxed(root, &self.cwd, &step.command, self.policy)?;
        self.exit = output.status.code().unwrap_or(1);
        append_output(&mut self.stdout, &output.stdout);
        append_output(&mut self.stderr, &output.stderr);
        if self.exit != 0 {
            self.verified = false;
            return Ok(());
        }
        for check in &step.checks {
            let ok = match check {
                Check::DirExists(rel) => self.cwd.join(rel).is_dir(),
                Check::FileContains { path, text } => {
                    let full = self.cwd.join(path);
                    match text {
                        Some(expected) => std::fs::read_to_string(&full)
                            .map(|body| body.contains(expected))
                            .unwrap_or(false),
                        None => full.is_file(),
                    }
                }
                Check::FileAbsent(rel) => !self.cwd.join(rel).exists(),
                Check::Cwd(rel) => {
                    let next = self.cwd.join(rel);
                    if next.is_dir() {
                        self.cwd = next;
                        true
                    } else {
                        false
                    }
                }
            };
            self.verified &= ok;
            self.checks.push(CheckReport {
                label: describe_check(check),
                ok,
            });
            if !ok {
                return Ok(());
            }
        }
        Ok(())
    }

    pub fn into_execution(self) -> Execution {
        Execution {
            exit: self.exit,
            stdout: self.stdout,
            stderr: self.stderr,
            checks: self.checks,
            verified: self.verified,
        }
    }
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
pub use plugin_api::compact_quote;

/// Split a prompt into action clauses, using the bash verb vocabulary for
/// `and` boundaries. The host uses `plugin_api::split_clauses` with every
/// action plugin's vocabulary; this wrapper keeps the historical API.
pub fn split_clauses(prompt: &str) -> Vec<String> {
    plugin_api::split_clauses(prompt, &starts_action)
}

/// Whether `fragment` begins with a supported bash action verb.
pub fn starts_action(fragment: &str) -> bool {
    const VERBS: &[&str] = &[
        "create", "make", "write", "add", "append", "delete", "remove", "copy", "move", "rename",
        "run", "execute", "cd", "change", "list", "touch", "update", "install", "build", "init",
    ];
    let word = fragment
        .trim_start()
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    VERBS.contains(&word.as_str())
}

/// A source-file listing observed in a document: its file, its code body, and
/// the commands the document shows for running it. rheo knows no language and
/// no file-extension list: the file, the code, and the commands all come from
/// the document, and a command is accepted only when its first word is a real
/// executable on `PATH`.
#[derive(Debug, Clone)]
struct CodeExample {
    file: String,
    code: Vec<String>,
    commands: Vec<String>,
    page: usize,
    quote: String,
    /// A label named the file; an unlabelled region does not, so its suffix is
    /// taken from the format word the request names.
    named: bool,
}

fn code_tokens(text: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "into", "make", "create", "write",
        "file", "page", "program", "how", "do", "does", "did", "can", "use", "using", "a", "an",
        "to", "in", "on", "of",
    ];
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for token in text.split(|c: char| !c.is_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if STOP.contains(&lower.as_str()) {
            continue;
        }
        // A capitalized token is a proper noun (a language or tool name: `Go`,
        // `Bun`, `Rust`) and is kept even when short; a lowercase token must be
        // a content word.
        let capital = token.chars().next().is_some_and(char::is_uppercase);
        let keep = (capital && token.len() >= 2) || token.len() >= 3;
        if keep && seen.insert(lower.clone()) {
            out.push(lower);
        }
    }
    out
}

/// Whether the clause grammar recognizes this prompt. Syntax only: no help,
/// no document, no execution. Detection and planning share the same strippers,
/// so a new clause cannot be plannable but undetected.
pub fn recognizes(prompt: &str) -> bool {
    // A how-to question ("how do I list files in bash?") asks the book,
    // it does not request the action: the reader owns it. Imperatives
    // ("list the files", "can you list the files?") still recognize.
    let lower = prompt.trim().to_ascii_lowercase();
    if lower.starts_with("how do i")
        || lower.starts_with("how can i")
        || lower.starts_with("how to ")
        || lower.starts_with("how would i")
    {
        return false;
    }
    split_clauses(prompt)
        .iter()
        .any(|clause| recognizes_clause(clause))
}

/// Whether the prompt writes a named file literally (`create a file named x
/// with the text y`). That is a file operation, not a construction over a code
/// kind: the authoring verb names the object, and the object is the file.
pub fn writes_named_file(prompt: &str) -> bool {
    split_clauses(prompt).iter().any(|clause| {
        let lower = clause
            .trim()
            .trim_end_matches(['.', '?', '!'])
            .to_ascii_lowercase();
        strip_file_clause(clause, &lower).is_some()
    })
}

pub fn recognizes_clause(clause: &str) -> bool {
    let lower = clause
        .trim()
        .trim_end_matches(['.', '?', '!'])
        .to_ascii_lowercase();
    if let Some(target) = lower
        .strip_prefix("run ")
        .or_else(|| lower.strip_prefix("execute "))
    {
        return target
            .split_whitespace()
            .next()
            .is_some_and(command_on_path);
    }
    if lower.starts_with("list ") {
        // "list files in bash" is a how-to question about the shell, not
        // an action clause; "list files in this directory" is an action.
        let context_shell = ["bash", "sh", "zsh", "fish", "shell", "powershell"]
            .iter()
            .any(|lang| {
                lower
                    .trim_end_matches(['.', '?', '!'])
                    .ends_with(&format!(" in {lang}"))
            });
        return !context_shell && (lower.contains("file") || lower.contains("director"));
    }
    strip_cd_clause(clause, &lower).is_some()
        || strip_mkdir_clause(clause, &lower).is_some()
        || strip_rename_clause(clause, &lower).is_some()
        || strip_copy_clause(clause, &lower).is_some()
        || strip_delete_clause(clause, &lower).is_some()
        || strip_replace_clause(clause).is_some()
        || strip_file_clause(clause, &lower).is_some()
        || code_request(&lower)
}

/// A how-to question about a command ("how do I list files in bash by
/// date modified?"): the command and its modifier phrase, with the
/// shell context and object nouns stripped, for `--help` inspection.
/// The reader owns plain how-tos; this is only the flag-bearing shape.
pub fn how_to_command(prompt: &str) -> Option<(String, String)> {
    let lower = prompt.trim().to_ascii_lowercase();
    let rest = ["how do i ", "how can i ", "how would i ", "how to "]
        .iter()
        .find_map(|prefix| lower.strip_prefix(prefix))?;
    if let Some(after) = rest
        .strip_prefix("run ")
        .or_else(|| rest.strip_prefix("execute "))
    {
        let mut parts = after.splitn(2, char::is_whitespace);
        let cmd = parts.next()?.trim();
        let modifier = parts
            .next()
            .unwrap_or("")
            .trim()
            .trim_end_matches(['.', '?', '!']);
        if cmd.is_empty() || modifier.is_empty() {
            return None;
        }
        return Some((cmd.to_string(), modifier.to_string()));
    }
    if rest.starts_with("list ") && (rest.contains("file") || rest.contains("director")) {
        let modifier = rest["list ".len()..]
            .split_whitespace()
            .filter(|word| {
                !matches!(
                    word.trim_matches(|c: char| !c.is_ascii_alphanumeric()),
                    "the"
                        | "file"
                        | "files"
                        | "folder"
                        | "folders"
                        | "directory"
                        | "directories"
                        | "dir"
                        | "contents"
                        | "entries"
                        | "in"
                        | "bash"
                        | "sh"
                        | "zsh"
                        | "fish"
                        | "shell"
                        | "powershell"
                )
            })
            .collect::<Vec<_>>()
            .join(" ")
            .trim_end_matches(['.', '?', '!'])
            .to_string();
        if modifier.is_empty() {
            return None;
        }
        return Some(("ls".to_string(), modifier));
    }
    None
}

/// Whether a clause asks for a code artifact. A `make a <phrase>` construction
/// is a code request unless it names a filesystem object (a folder or
/// directory), which its own clause handles. The book then attests the phrase
/// or refuses — no artifact-kind list.
fn code_request(lower: &str) -> bool {
    [
        "make a ",
        "make an ",
        "create a ",
        "create an ",
        "write a ",
        "write an ",
        "build a ",
        "build an ",
    ]
    .iter()
    .any(|verb| lower.starts_with(verb))
        && !lower.contains(" folder")
        && !lower.contains(" directory")
}

/// Whether the sentence writes a named file literally rather than asking for a
/// code artifact: `create a file named x with the text y` has a file object.
#[test]
fn named_file_examples() {
    assert!(writes_named_file(
        "create a file named hello.txt with the text \"world\""
    ));
    assert!(!writes_named_file(
        "build a rust function that returns a string"
    ));
}

/// Whether a clause is a code-example request. The host refuses a failed one
/// outright (`refused:`), so a command-`--help` listing does not hide the real
/// reason.
/// Returns `true` when `code_request(&prompt.trim().to_ascii_lowercase())`.
pub fn is_code_request(prompt: &str) -> bool {
    code_request(&prompt.trim().to_ascii_lowercase())
}

/// Whether planning this prompt could cite a document page. Callers use it to
/// load a basis document only when the code-example path might need one.
/// Returns `true` when `code_request(&lower) && !has_quoted_code(prompt.trim()) && strip_file_clause(prompt.trim(), &lower).is_none() && strip_mkdir_clause(prompt.trim(), &lower).is_none()`.
pub fn needs_evidence(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    if !code_request(&lower) {
        return false;
    }
    // A literal file body or an explicit file name is handled by
    // `strip_file_clause`, a folder by `strip_mkdir_clause`, and a quoted code
    // body (`'fn main() {}'`) is written as given — none cite a book. Ask those
    // same detectors, so a code noun that happens to share a word — `creates a
    // function called bob()` — still cites a book; only an actual file, folder,
    // or literal body opts out.
    !has_quoted_code(prompt.trim())
        && strip_file_clause(prompt.trim(), &lower).is_none()
        && strip_mkdir_clause(prompt.trim(), &lower).is_none()
}

/// Whether the request supplies a literal code body in quotes (`'fn main() {}'`),
/// which is written as given, not resolved from a book. A quoted output
/// (`'hello cats!'`) is not one: output text carries no statement or block
/// punctuation.
fn has_quoted_code(prompt: &str) -> bool {
    let mut quote = None;
    let mut start = 0;
    for (index, ch) in prompt.char_indices() {
        match quote {
            Some(open) if ch == open => {
                if prompt[start..index].contains(['{', '}', ';']) {
                    return true;
                }
                quote = None;
            }
            Some(_) => {}
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                start = index + ch.len_utf8();
            }
            None => {}
        }
    }
    false
}

/// Split `make a hello world rust file that says hello cat` into the program
/// description and the requested output.
fn split_output_clause(prompt: &str) -> (String, Option<String>) {
    let lower = prompt.to_ascii_lowercase();
    for marker in [
        " that says ",
        " that prints ",
        " that outputs ",
        " that returns ",
        " which says ",
        " which prints ",
        " which outputs ",
        " which returns ",
        " saying ",
        " to print ",
        " to output ",
        " to return ",
        " prints ",
        " says ",
        " outputs ",
        " returns ",
    ] {
        if let Some(position) = lower.find(marker) {
            let program = prompt[..position].to_string();
            let tail = prompt[position + marker.len()..]
                .trim()
                .trim_end_matches(['?', '.', '!'])
                .trim();
            // A quoted span is explicitly the output. An unquoted tail is only
            // the output when it can name a literal: a determiner or pronoun
            // head (`each line`, `it`) describes a behavior, not a string, so
            // it stays part of the program description.
            let output = literal_output(tail);
            return (program, output);
        }
    }
    (prompt.to_string(), None)
}

/// The output a clause names: its first quoted span, or an unquoted short
/// phrase that can be a literal value (not a determiner/pronoun phrase).
fn literal_output(tail: &str) -> Option<String> {
    if let Some(quoted) = first_quoted(tail) {
        return (!quoted.is_empty()).then_some(quoted);
    }
    let head = tail.split_whitespace().next()?.to_ascii_lowercase();
    const NON_LITERAL_HEADS: &[&str] = &[
        "a", "an", "the", "this", "that", "these", "those", "each", "every", "all", "any", "some",
        "no", "its", "it", "them", "him", "her", "his", "their", "our", "your", "my", "one",
        "another", "us", "me",
    ];
    if NON_LITERAL_HEADS.contains(&head.as_str()) {
        return None;
    }
    (!tail.is_empty()).then(|| tail.to_string())
}

/// The first quoted span in `text`, quotes stripped.
fn first_quoted(text: &str) -> Option<String> {
    let mut quote = None;
    let mut start = 0;
    for (index, ch) in text.char_indices() {
        match quote {
            Some(open) if ch == open => return Some(text[start..index].to_string()),
            Some(_) => {}
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                start = index + ch.len_utf8();
            }
            None => {}
        }
    }
    None
}

/// The output format a request names: a trailing `in a <phrase>` / `in an
/// <phrase>` / `as a <phrase>` / `as an <phrase>`. The article is what sets a
/// format apart from a domain (`in Rust` names the book, not a format). rheo
/// knows no format names; it returns the phrase for the finder to resolve
/// against the document's markup listings.
fn format_clause(prompt: &str) -> Option<String> {
    let lower = prompt.to_ascii_lowercase();
    for cue in [" in an ", " in a ", " as an ", " as a "] {
        if let Some(position) = lower.rfind(cue) {
            let phrase = prompt[position + cue.len()..]
                .trim()
                .trim_end_matches(['.', '?', '!'])
                .trim();
            if !phrase.is_empty() && phrase.split_whitespace().count() <= 4 {
                return Some(phrase.to_string());
            }
        }
    }
    None
}

fn is_print_line(line: &str) -> bool {
    // A print statement is a call taking a string literal. rheo names no print
    // function; the shape (`(` … quoted … `)`) is the only signal.
    line.contains('(') && line.contains(')') && (line.contains('"') || line.contains('\''))
}

fn replace_first_literal(line: &str, output: &str) -> Option<String> {
    let quote_index = line.find(['"', '\''])?;
    let quote = line.as_bytes()[quote_index] as char;
    let rest = &line[quote_index + 1..];
    let end = rest.find(quote)?;
    // Only a literal that reads as output text is substituted. A network
    // endpoint, path, or format string (`127.0.0.1:7878`, `http://…`, `{}`) is
    // not the program's output; substituting it would corrupt the example.
    if !is_output_text(&rest[..end]) {
        return None;
    }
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

/// A quoted literal that reads as human-readable output rather than a machine
/// value: it has letters and is not an endpoint, path, or format string.
fn is_output_text(literal: &str) -> bool {
    literal.chars().any(char::is_alphabetic)
        && !literal.contains("://")
        && (literal.contains(' ')
            || !literal
                .chars()
                .any(|c| c.is_ascii_digit() || c == ':' || c == '/'))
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

/// A part the program defines (`creates a function called bob()`): the listing
/// the book attests for it, the name bound to it, and the request's tokens that
/// select the function to rename.
struct Part {
    listing: CodeExample,
    name: String,
    tokens: Vec<String>,
}

/// The resolved components of a construction request: the program and the
/// template its output is cast into, each resolved from the source by the same
/// law and composed.
struct Construction {
    program: CodeExample,
    format: Option<CodeExample>,
    content: Option<String>,
    /// The deliverable's content tokens, used to bind it when the request
    /// names it (`make a function called bob()`).
    tokens: Vec<String>,
    /// The source's own output-call names, learned from listings with a
    /// standalone literal call (`fmt.Println("…")`), so `fmt.Println(s)` can
    /// receive the requested content without a hard-coded print table.
    print_names: std::collections::BTreeSet<String>,
    /// The attested construction steps, in order.
    derivation: Vec<DerivationStep>,
    /// The name the request gives the deliverable itself (not a nested part).
    name: Option<String>,
    /// The earlier listings of the program's incremental build (same file and
    /// section, oldest first), when the program is a patch the book elides with
    /// `// --snip-`. The host folds them into the complete program.
    base: Vec<CodeExample>,
    /// The parts the request names (`creates a function called bob()`).
    parts: Vec<Part>,
    /// The dependency declarations the program's imports cite (`rand` ->
    /// `Cargo.toml`), hoisted before the program.
    dependencies: Vec<CodeExample>,
}

/// Resolve a construction request into the listings that compose it. A request
/// is a conjunction of artifacts: the program ("web server"), the template its
/// output is cast into ("in an html page"), and the parts the program defines
/// ("creates a function called bob()"). rheo knows no format names and no
/// artifact kinds; every artifact resolves by the same law — match content
/// words against a listing — and links by reference: the program is the listing
/// that cites the template's file.
fn find_code_examples(prompt: &str, pages: &[Page]) -> Option<Construction> {
    let (program, content) = split_output_clause(prompt);
    // Parse the document once; every score below runs over the same listings.
    let mut corpus = listings(pages);
    corpus.extend(markup_regions(pages, &corpus));
    corpus.extend(code_regions(pages, &corpus));
    if corpus.is_empty() {
        return None;
    }
    // A markup book's corpus is predominantly markup fragments; stray prose
    // labels parsed from page captions are not candidates for a markup page.
    let markup_count = corpus
        .iter()
        .filter(|listing| is_markup(&listing.example.code))
        .count();
    if markup_count > 0 && markup_count * 2 >= corpus.len() {
        corpus.retain(|listing| is_markup(&listing.example.code));
    }
    // A markup book's listings are markup fragments: the format word
    // (`HTML page`) names the kind, not a token every fragment's tags carry.
    let all_markup = corpus
        .iter()
        .all(|listing| is_markup(&listing.example.code));
    // The deliverable is the request's most specifically attested construction,
    // so a nested part (`function bob()`) or the language name cannot outrank
    // the program itself. When the request names a multi-word artifact, a
    // single incidental word in a heading (`game` in `guessing_game`) is not
    // an attestation: require at least two artifact words in the same listing.
    let phrases = artifact_phrases(&program);
    // The behavior clause (`that reads a file …`) refines a generic
    // deliverable (`a program`). It never overrides a specific artifact, and a
    // nested part's words are excluded: the part is appended, not the whole.
    let format_phrase = format_clause(prompt);
    let behavior = behavior_tokens(prompt, &phrases);
    // "hello world output" names a tutorial genre, not a specific artifact;
    // the document's canonical opening example may answer it. Any other
    // multi-word artifact needs at least two matching words in the listing.
    let tokens = choose_artifact(&phrases).filter(|tokens| {
        !tokens
            .iter()
            .all(|token| matches!(token.as_str(), "hello" | "world" | "output"))
    });
    let eligible_program: Option<Vec<Listing>> = match &tokens {
        Some(tokens) if !tokens.is_empty() => {
            let required = if tokens.len() >= 2 { 2 } else { 1 };
            let filtered: Vec<Listing> = if all_markup {
                corpus.clone()
            } else {
                corpus
                    .iter()
                    .filter(|listing| artifact_matches(listing, tokens) >= required)
                    .cloned()
                    .collect()
            };
            // When no listing attests the artifact words, a behavior clause
            // may still select by its own words; with no behavior the request
            // is unrelated and refuses rather than falling back to the first
            // listing.
            if filtered.is_empty() && behavior.is_empty() {
                return None;
            }
            // Artifact words often name a kind (`shell script`) carried only by
            // chapter headings, while the useful match lives in the behavior
            // clause (`loops over files`). Do not let a heading-only artifact
            // hit hide a code-attested behavior candidate.
            let code_attested = filtered
                .iter()
                .any(|listing| tokens.iter().any(|token| contains_word(&listing.code_words, token)));
            Some(if filtered.is_empty() || (!behavior.is_empty() && !code_attested) {
                corpus.clone()
            } else {
                filtered
            })
        }
        _ => None,
    };
    let program_corpus = eligible_program.as_deref().unwrap_or(&corpus);
    let binding_tokens = tokens.clone().unwrap_or_default();
    // A name on the deliverable itself (`make a function called bob()`) binds
    // the chosen listing; a name on a nested definition is a part, below.
    let name = deliverable_name(&phrases);
    // The template is a markup listing, identified by its own content rather
    // than a caption, so the code body is scored without the heading.
    let format_listing: Option<CodeExample> = format_phrase.as_deref().and_then(|phrase| {
        let tokens = code_tokens(phrase);
        (!tokens.is_empty())
            .then(|| scan(&corpus, &tokens, |example| is_markup(&example.code), false))
            .flatten()
    });
    // The program is the listing that produces the request. With a template, it
    // is the one that cites the template's file (the server that reads it), not
    // the artifact kind; when no listing cites the template, degrade to a single
    // component.
    let (mut program_listing, format_listing) = match (tokens, format_listing) {
        (Some(tokens), Some(format)) => {
            // The program is the listing that cites the template's file. A
            // subsection heading may not repeat the chapter's artifact words,
            // so the reference link is tried across the whole document before
            // falling back to an unlinked program.
            let linked = scan(
                program_corpus,
                &tokens,
                |example| references_file(&example.code, &format.file),
                true,
            )
            .or_else(|| {
                corpus
                    .iter()
                    .find(|listing| {
                        references_file(&listing.example.code, &format.file)
                            && !is_fragment(&listing.example)
                    })
                    .map(|listing| listing.example.clone())
            });
            match linked {
                Some(program) => (program, Some(format)),
                None => (scan(program_corpus, &tokens, |_| true, true)?, None),
            }
        }
        (Some(tokens), None) => {
            // An explicit name is the strongest artifact: do not let the
            // behavior clause replace the listing whose symbol carries it.
            let selected = if name.is_some() {
                scan(program_corpus, &tokens, |_| true, true)?
            } else {
                // In a markup book every listing is already markup; the
                // request's object words (`form`, `table`) select the region,
                // not the wrapper's literal `<html>` token.
                let lookup: &[String] = if all_markup && !behavior.is_empty() {
                    &[]
                } else {
                    &tokens
                };
                let behavior_match =
                    scan_with_behavior(program_corpus, lookup, &behavior, |_| true);
                match behavior_match {
                    Some(found) => found,
                    // In a markup book, a requested object (`form`, `table`)
                    // that no region attests is a refusal, not a fallback to an
                    // unrelated region that merely mentions `html`.
                    None if all_markup && !behavior.is_empty() => return None,
                    None => scan(program_corpus, &tokens, |_| true, true)?,
                }
            };
            (selected, None)
        }
        (None, Some(format)) => {
            let program = corpus
                .iter()
                .find(|listing| references_file(&listing.example.code, &format.file))
                .map(|listing| listing.example.clone());
            match program {
                Some(program) => (program, Some(format)),
                None => (corpus.first()?.example.clone(), None),
            }
        }
        (None, None) => {
            // The object a request acts on (`reads a file`) decides the
            // listing when the corpus can satisfy it: a verb match alone
            // (`Netcat1 is a read-only TCP client`, whose caption says
            // "end-of-file") is not file reading. A declaration fragment
            // (a function with no body) is never the program.
            let object = object_tokens(prompt).last().cloned();
            let solid: Vec<Listing> = corpus
                .iter()
                .filter(|listing| !is_fragment(&listing.example))
                .cloned()
                .collect();
            let pool: &[Listing] = if solid.is_empty() { &corpus } else { &solid };
            let satisfying: Vec<Listing> = match &object {
                Some(object) => pool
                    .iter()
                    .filter(|listing| {
                        listing
                            .example
                            .code
                            .iter()
                            .any(|line| code_line_mentions(line, object))
                    })
                    .cloned()
                    .collect(),
                None => Vec::new(),
            };
            let candidates: &[Listing] = if satisfying.is_empty() {
                pool
            } else {
                &satisfying
            };
            let found = scan_with_behavior(candidates, &[], &behavior, |_| true)
                .or_else(|| scan(candidates, &[], |_| true, true))
                .unwrap_or_else(|| corpus.first().expect("a non-empty corpus").example.clone());
            (found, None)
        }
    };
    // Without a separate format clause, the deliverable itself may be the
    // template (`make an HTML page`). The source decides: if the request's
    // words score higher in a markup listing than in the chosen code listing,
    // the markup is the deliverable, not a program that emits it.
    if !program_listing.named && !program_listing.file.contains('.') {
        program_listing.file = format!("{}.{}", program_listing.file, format_word(&program));
    }
    // A patch the book elides (`// --snip-`, no entry point) needs its earlier
    // listings: the incremental build of the same file and section, oldest
    // first. The host folds them; here the finder only records the source.
    let is_fragment = program_listing
        .code
        .iter()
        .any(|line| line.contains("--snip-"));
    let base = if is_fragment {
        let program_index = corpus
            .iter()
            .position(|listing| listing.example.code == program_listing.code)?;
        let section = corpus[program_index].section.clone();
        corpus
            .iter()
            .enumerate()
            .filter(|(index, listing)| {
                *index < program_index
                    && listing.example.file == program_listing.file
                    && listing.section == section
            })
            .map(|(_, listing)| listing.example.clone())
            .collect()
    } else {
        Vec::new()
    };
    let parts = resolve_parts(prompt, &corpus);
    let dependencies = resolve_dependencies(&program_listing, &corpus);
    let print_names = learn_print_names(&corpus);
    let mut derivation = Vec::new();
    derivation.push(DerivationStep {
        rule: "retrieve".to_string(),
        source: format!("p{}", program_listing.page),
        quote: program_listing.quote.clone(),
        detail: program_listing.file.clone(),
        postcondition: format!("program `{}` attested", program_listing.file),
        oracle: None,
    });
    for listing in &base {
        derivation.push(DerivationStep {
            rule: "fold-base".to_string(),
            source: format!("p{}", listing.page),
            quote: listing.quote.clone(),
            detail: listing.file.clone(),
            postcondition: format!("earlier `{}` folded into the program", listing.file),
            oracle: Some("lsp".to_string()),
        });
    }
    for part in &parts {
        derivation.push(DerivationStep {
            rule: "bind".to_string(),
            source: format!("p{}", part.listing.page),
            quote: part.listing.quote.clone(),
            detail: part.name.clone(),
            postcondition: format!("symbol `{}` bound from the source", part.name),
            oracle: Some("lsp".to_string()),
        });
    }
    if let Some(name) = &name {
        derivation.push(DerivationStep {
            rule: "bind".to_string(),
            source: format!("p{}", program_listing.page),
            quote: program_listing.quote.clone(),
            detail: name.clone(),
            postcondition: format!("symbol `{name}` bound from the source"),
            oracle: Some("lsp".to_string()),
        });
    }
    if let Some(content) = &content {
        derivation.push(DerivationStep {
            rule: "substitute".to_string(),
            source: format!("p{}", program_listing.page),
            quote: program_listing.quote.clone(),
            detail: content.clone(),
            postcondition: "content placed in the attested output slot".to_string(),
            oracle: None,
        });
    }
    if let Some(format) = &format_listing {
        derivation.push(DerivationStep {
            rule: "cast".to_string(),
            source: format!("p{}", format.page),
            quote: format.quote.clone(),
            detail: format.file.clone(),
            postcondition: format!("template `{}` resolved", format.file),
            oracle: None,
        });
    }
    for dependency in &dependencies {
        derivation.push(DerivationStep {
            rule: "import".to_string(),
            source: format!("p{}", dependency.page),
            quote: dependency.quote.clone(),
            detail: dependency.file.clone(),
            postcondition: format!("dependency `{}` declared", dependency.file),
            oracle: None,
        });
    }
    Some(Construction {
        program: program_listing,
        format: format_listing,
        content,
        tokens: binding_tokens,
        print_names,
        name,
        base,
        parts,
        dependencies,
        derivation,
    })
}

/// The name the deliverable itself carries (`make a function called bob()`),
/// read from the construction phrase — never from a nested `creates …` part.
fn deliverable_name(phrases: &[(usize, String)]) -> Option<String> {
    phrases
        .iter()
        .rev()
        .find(|(_, phrase)| !code_tokens(phrase).is_empty())
        .and_then(|(_, phrase)| called_name(phrase))
}

/// Unlabelled markup regions: a tag that opens a block and its matching close
/// delimit a listing, even when the book gives it no path. Prose and page
/// furniture between the tags are skipped. The region is file-less until the
/// request's format word names its suffix.
fn markup_regions(pages: &[Page], existing: &[Listing]) -> Vec<Listing> {
    let lines: Vec<(usize, &str)> = pages
        .iter()
        .flat_map(|page| page.text.lines().map(move |line| (page.number, line)))
        .collect();
    let furniture = page_furniture(pages);
    let mut existing_code: std::collections::BTreeSet<String> = existing
        .iter()
        .map(|listing| listing.example.code.join("\n"))
        .collect();
    let mut out = Vec::new();
    for (index, _) in lines.iter().enumerate() {
        let line = lines[index].1.trim();
        let Some(root) = opening_tag(line) else {
            continue;
        };
        if !BLOCK_ROOTS.contains(&root.as_str()) {
            continue;
        }
        let mut code: Vec<String> = Vec::new();
        let mut depth: isize = 0;
        let mut closed = false;
        let limit = (index + 120).min(lines.len());
        for (_, raw) in &lines[index..limit] {
            let text = raw.trim();
            if text.is_empty() || furniture.contains(text) {
                continue;
            }
            if !text.starts_with('<') || !complete_markup_line(text) {
                continue;
            }
            let (opens, closes) = tag_balance(text, &root);
            depth += opens as isize - closes as isize;
            code.push(text.to_string());
            if depth <= 0 {
                closed = true;
                break;
            }
            if code.len() >= 60 {
                break;
            }
        }
        if !closed || code.len() < 2 {
            continue;
        }
        let joined = code.join("\n");
        if existing_code
            .iter()
            .any(|existing| existing.contains(&joined))
        {
            continue;
        }
        existing_code.insert(joined.clone());
        let section = nearest_heading(&lines, index, &furniture).map(str::to_string);
        out.push(Listing {
            example: CodeExample {
                file: slug(section.as_deref().unwrap_or("page")),
                code,
                commands: Vec::new(),
                page: lines[index].0,
                quote: section.clone().unwrap_or_else(|| "markup".to_string()),
                named: false,
            },
            code_words: words(&joined),
            heading_words: heading_context_words(&lines, index, &furniture),
            section,
        });
    }
    out
}

/// Unlabelled, delimited code snippets introduced by a colon (
/// `Here is an example of sending a JSON response:`). A region starts at a
/// code-shaped line that opens a delimiter block and ends when the block
/// closes. Snippets are file-less like markup regions; the document's dominant
/// source extension supplies the suffix.
fn code_regions(pages: &[Page], existing: &[Listing]) -> Vec<Listing> {
    let Some(extension) = dominant_extension(existing) else {
        return Vec::new();
    };
    let lines: Vec<(usize, &str)> = pages
        .iter()
        .flat_map(|page| page.text.lines().map(move |line| (page.number, line)))
        .collect();
    let furniture = page_furniture(pages);
    let mut seen: std::collections::BTreeSet<String> = existing
        .iter()
        .map(|listing| listing.example.code.join("\n"))
        .collect();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        let line = lines[index].1.trim();
        if line.is_empty()
            || line.starts_with('<')
            || line.starts_with("//")
            || line.starts_with("/*")
            || line.starts_with('#')
            || line.starts_with("$ ")
            || furniture.contains(line)
            || listing_label(line).is_some()
            || section_heading(line)
            || title_heading(line)
            || is_prose_line(line)
            || delimiter_delta(line) <= 0
            || !introduces_code(&lines, index, &furniture)
        {
            index += 1;
            continue;
        }
        let start_index = index;
        let mut code: Vec<String> = Vec::new();
        let mut depth = 0isize;
        let mut closed = false;
        let mut end = index + 1;
        let limit = (index + 80).min(lines.len());
        for (at, line) in lines.iter().enumerate().take(limit).skip(index) {
            let text = line.1.trim();
            if text.is_empty()
                || furniture.contains(text)
                || text.chars().all(|ch| ch.is_ascii_digit())
                || text.starts_with("revision ")
                || text.starts_with("SECTION ")
                || text.starts_with('\u{a9}')
            {
                end = at + 1;
                continue;
            }
            if at > index
                && (section_heading(text)
                    || title_heading(text)
                    || text.starts_with("Listing ")
                    || text.starts_with("Figure ")
                    || text.starts_with("Note ")
                    || text.starts_with("$ ")
                    || is_prose_line(text))
            {
                break;
            }
            depth += delimiter_delta(text);
            code.push(text.to_string());
            end = at + 1;
            if depth <= 0 {
                closed = true;
                break;
            }
            if code.len() >= 40 {
                break;
            }
        }
        index = end.max(index + 1);
        if !closed || code.len() < 3 || !looks_like_code(&code) {
            continue;
        }
        let joined = code.join("\n");
        if !seen.insert(joined.clone()) {
            continue;
        }
        let section = nearest_heading(&lines, start_index, &furniture).map(str::to_string);
        let file = format!(
            "{}.{}",
            slug(section.as_deref().unwrap_or("snippet")),
            extension
        );
        out.push(Listing {
            example: CodeExample {
                file,
                code,
                commands: Vec::new(),
                page: lines[start_index].0,
                quote: section
                    .clone()
                    .unwrap_or_else(|| "code snippet".to_string()),
                named: false,
            },
            code_words: words(&joined),
            heading_words: heading_context_words(&lines, start_index, &furniture),
            section,
        });
    }
    out
}

/// The most common source extension among a document's named listings.
fn dominant_extension(existing: &[Listing]) -> Option<String> {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for listing in existing {
        let leaf = listing
            .example
            .file
            .rsplit('/')
            .next()
            .unwrap_or(&listing.example.file);
        let Some((_, extension)) = leaf.rsplit_once('.') else {
            continue;
        };
        if (1..=5).contains(&extension.len())
            && extension.chars().all(|ch| ch.is_ascii_alphanumeric())
        {
            *counts.entry(extension.to_ascii_lowercase()).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        .map(|(extension, _)| extension)
}

/// Whether the nearest preceding line introduces a snippet with a colon.
fn introduces_code(
    lines: &[(usize, &str)],
    index: usize,
    furniture: &std::collections::BTreeSet<String>,
) -> bool {
    for at in (0..index).rev() {
        let text = lines[at].1.trim();
        if text.is_empty() || furniture.contains(text) || text.chars().all(|ch| ch.is_ascii_digit())
        {
            continue;
        }
        if section_heading(text) || title_heading(text) {
            return false;
        }
        let lower = text.to_ascii_lowercase();
        let cue = ["example", "following", "below", "code"]
            .iter()
            .any(|word| lower.contains(word));
        return (text.ends_with(':') || code_intro(text)) && cue;
    }
    false
}

/// Net delimiter depth of one code line, ignoring quoted strings and comments.
fn delimiter_delta(line: &str) -> isize {
    let chars: Vec<char> = line.chars().collect();
    let mut delta = 0isize;
    let mut quote: Option<char> = None;
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if let Some(open) = quote {
            if ch == '\\' {
                at += 2;
                continue;
            }
            if ch == open {
                quote = None;
            }
        } else if ch == '/' && chars.get(at + 1) == Some(&'/') {
            break;
        } else if matches!(ch, '\'' | '"' | '`') {
            quote = Some(ch);
        } else if matches!(ch, '{' | '(' | '[') {
            delta += 1;
        } else if matches!(ch, '}' | ')' | ']') {
            delta -= 1;
        }
        at += 1;
    }
    delta
}

/// Block-level markup roots: a region opens at one of these and closes at its
/// matching close tag. Inline and void tags never delimit a standalone
/// template.
const BLOCK_ROOTS: &[&str] = &[
    "html", "body", "main", "header", "footer", "nav", "section", "article", "aside", "div",
    "form", "fieldset", "table", "ul", "ol", "dl", "details", "dialog", "figure", "template",
];

/// Whether a markup line is complete: every tag closes and double-quoted
/// attribute values are balanced. Extracted PDF lines can be horizontally
/// clipped (`pattern="[0-9]{`); a clipped line is not emitted as markup.
fn complete_markup_line(text: &str) -> bool {
    let Some(gt) = text.rfind('>') else {
        return false;
    };
    if text.rfind('<').is_some_and(|lt| lt > gt) {
        return false;
    }
    let mut quote = false;
    let mut escaped = false;
    for ch in text.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            quote = !quote;
        }
    }
    !quote
}

/// How many opening and closing tags named `root` a markup line carries.
/// Self-closing tags carry no depth.
fn tag_balance(line: &str, root: &str) -> (usize, usize) {
    let open = format!("<{root}");
    let mut opens = 0usize;
    let mut closes = 0usize;
    let lower = line.to_ascii_lowercase();
    let mut rest = lower.as_str();
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix('/') {
            if after.starts_with(root)
                && after[root.len()..]
                    .starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')
            {
                closes += 1;
            }
            continue;
        }
        if rest.starts_with(&open[1..])
            && rest[root.len()..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')
        {
            let tail = &rest[root.len()..];
            if let Some(gt) = tail.find('>') {
                let before = &tail[..gt];
                if !before.trim_end().ends_with('/') {
                    opens += 1;
                }
            }
        }
    }
    (opens, closes)
}

/// The first opening tag name on a line (`<form>` -> `form`); a closing tag or
/// a doctype has no name to match.
fn opening_tag(line: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix('<')?;
    if rest.starts_with('/') || rest.starts_with('!') || rest.starts_with('?') {
        return None;
    }
    let name: String = rest
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
        .collect();
    (!name.is_empty()).then_some(name)
}

/// A file-name stem from a section heading.
fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

/// The format word a request names: the first word of its artifact phrase
/// (`HTML page` -> `html`). The suffix is the user's word, not a rheo table.
fn format_word(prompt: &str) -> String {
    let phrases = artifact_phrases(prompt);
    let phrase = phrases
        .last()
        .map(|(_, phrase)| phrase.as_str())
        .unwrap_or(prompt);
    let word = phrase.split_whitespace().next().unwrap_or("page");
    let word: String = word
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    if word.is_empty() {
        "page".to_string()
    } else {
        word
    }
}

/// The dependency declarations a program's imports cite, oldest first.
fn resolve_dependencies(program: &CodeExample, corpus: &[Listing]) -> Vec<CodeExample> {
    imported_packages(&program.code)
        .into_iter()
        .filter_map(|package| dependency_listing(corpus, &package, program))
        .collect()
}

/// Resolve the parts a request names (`creates a function called bob()`): each
/// resolves to the listing the book attests for it, its name bound.
fn resolve_parts(prompt: &str, corpus: &[Listing]) -> Vec<Part> {
    let mut parts = Vec::new();
    for phrase in part_phrases(prompt) {
        let Some(name) = called_name(&phrase) else {
            continue;
        };
        let tokens = code_tokens(&phrase);
        if tokens.is_empty() {
            continue;
        }
        let Some(listing) = scan(corpus, &tokens, |_| true, true) else {
            continue;
        };
        parts.push(Part {
            listing,
            name,
            tokens,
        });
    }
    parts
}

/// The sub-constructions a request `creates` / `defines` — components composed
/// into the deliverable, not the deliverable itself.
fn part_phrases(prompt: &str) -> Vec<String> {
    const VERBS: &[&str] = &[
        "creates a ",
        "creates an ",
        "defines a ",
        "defines an ",
        "declares a ",
        "declares an ",
        "adds a ",
        "adds an ",
    ];
    let lower = prompt.to_ascii_lowercase();
    let mut out = Vec::new();
    for verb in VERBS {
        let mut start = 0;
        while let Some(found) = lower[start..].find(verb) {
            let position = start + found;
            let rest = &prompt[position + verb.len()..];
            let rest_lower = rest.to_ascii_lowercase();
            let stop = [" in ", " that ", " which ", " to ", " with ", " for "]
                .iter()
                .filter_map(|separator| rest_lower.find(separator))
                .min()
                .unwrap_or(rest.len());
            let phrase = rest[..stop].trim().to_string();
            if !phrase.is_empty() {
                out.push(phrase);
            }
            start = position + verb.len();
        }
    }
    out
}

/// The name a phrase binds: `function called bob()` -> `bob`.
fn called_name(phrase: &str) -> Option<String> {
    let lower = phrase.to_ascii_lowercase();
    for cue in ["called ", "named "] {
        if let Some(position) = lower.find(cue) {
            let tail = phrase[position + cue.len()..].trim();
            let ident: String = tail
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                .collect();
            if !ident.is_empty() {
                return Some(ident);
            }
        }
    }
    None
}

/// The packages a listing imports, by the document's own conventions
/// (`use rand::Rng`, `import "fmt"`, `require("chalk")`, `from x import y`).
fn imported_packages(code: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for line in code {
        let trimmed = line.trim();
        let package = if let Some(rest) = trimmed.strip_prefix("use ") {
            rest.split("::")
                .next()
                .map(str::trim)
                .filter(|p| is_package(p))
                .map(str::to_string)
        } else if let Some(rest) = trimmed.strip_prefix("import ") {
            first_quoted(rest).or_else(|| {
                let name = rest.trim().trim_end_matches(';').trim();
                is_package(name).then(|| name.to_string())
            })
        } else if trimmed.contains("require(") {
            // `const chalk = require("chalk");` — the call may be mid-line.
            let position = trimmed.find("require(").unwrap();
            first_quoted(&trimmed[position..])
        } else if let Some(rest) = trimmed.strip_prefix("from ") {
            rest.find(" import ")
                .map(|index| rest[..index].trim())
                .filter(|name| is_package(name))
                .map(str::to_string)
        } else {
            None
        };
        if let Some(package) = package
            && !out.contains(&package)
        {
            out.push(package);
        }
    }
    out
}

fn is_package(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}

/// The dependency declaration the book attests for `package`: another listing
/// whose code names the package with a version (`rand = "0.8.5"`).
fn dependency_listing(
    corpus: &[Listing],
    package: &str,
    program: &CodeExample,
) -> Option<CodeExample> {
    corpus
        .iter()
        .find(|listing| {
            let example = &listing.example;
            (example.page != program.page || example.quote != program.quote)
                && example.code.iter().any(|line| {
                    let trimmed = line.trim();
                    trimmed.starts_with(package) && trimmed.contains('=') && trimmed.contains('"')
                })
        })
        .map(|listing| listing.example.clone())
}

/// A parsed source listing: its example plus the content words of its code and
/// its section heading, so the finder and the artifact selector can score it
/// without re-parsing the document.
#[derive(Clone)]
struct Listing {
    example: CodeExample,
    code_words: std::collections::BTreeSet<String>,
    heading_words: std::collections::BTreeSet<String>,
    /// The nearest numbered section heading, so the listings of one incremental
    /// build (the book's `20.1 …` web server) are told apart from another
    /// section's `src/main.rs`.
    section: Option<String>,
}

/// Lines repeated at the top of several pages: a running title, copyright, or
/// revision. They are page furniture, not code, and never part of a listing.
fn page_furniture(pages: &[Page]) -> std::collections::BTreeSet<String> {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for page in pages {
        for line in page.text.lines().take(3) {
            let line = line.trim();
            if line.len() >= 8 {
                *counts.entry(line.to_string()).or_default() += 1;
            }
        }
    }
    counts
        .into_iter()
        .filter(|(_, count)| *count >= 3)
        .map(|(line, _)| line)
        .collect()
}

/// Whether a line opens a block or closes one. A page-break continuation
/// starts with such a line; a prose line that merely contains `(` does not.
fn opens_block(line: &str) -> bool {
    let line = line.trim_end();
    line.ends_with('{')
        || line.ends_with('(')
        || line.ends_with(':')
        || line.ends_with(" do")
        || line.ends_with(" then")
        || line == "do"
        || line == "then"
}

/// Find the first line on the following page that resumes a listing: skip
/// blanks, page furniture, page numbers, and short page headings, then accept a
/// block opener in the same numbered section. A new section is a new listing.
fn resume_listing(
    lines: &[(usize, &str)],
    mut at: usize,
    section: Option<&str>,
    furniture: &std::collections::BTreeSet<String>,
    open: bool,
) -> Option<usize> {
    let mut skipped = 0usize;
    while at < lines.len() {
        let line = lines[at].1.trim();
        if line.is_empty() || furniture.contains(line) || line.chars().all(|ch| ch.is_ascii_digit())
        {
            at += 1;
            continue;
        }
        // A numbered section is a boundary only when the listing had one;
        // the Go book's listings are named by their `gopl.io/…` label, and
        // their continuation is decided by the opener alone.
        let left_section = section.is_some_and(|section| {
            nearest_heading(lines, at, furniture)
                .map(str::to_string)
                .as_deref()
                != Some(section)
        });
        if left_section
            || listing_label(line).is_some()
            || line.starts_with("Listing ")
            || line.starts_with("Figure ")
            || line.starts_with("Note ")
            || line.starts_with("$ ")
        {
            return None;
        }
        if (open && line.split_whitespace().count() <= 8) || opens_block(line) {
            return Some(at);
        }
        at += 1;
        skipped += 1;
        if skipped > 8 {
            return None;
        }
    }
    None
}

/// Parse every source listing in the document, in order.
fn listings(pages: &[Page]) -> Vec<Listing> {
    // One flat stream of `(page, line)` so a listing's run commands may sit on
    // a later page than its code.
    let lines: Vec<(usize, &str)> = pages
        .iter()
        .flat_map(|page| page.text.lines().map(move |line| (page.number, line)))
        .collect();
    // Lines repeated at the top of many pages are page furniture (a running
    // title, copyright, revision), not code. A listing may continue across a
    // page break; the header is skipped, not merged.
    let furniture = page_furniture(pages);
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        let trimmed = lines[index].1.trim();
        let Some(label) = listing_label(trimmed) else {
            index += 1;
            continue;
        };
        // The code body follows the label. Blank lines, terminal/creation
        // commands (`touch`, `mkdir`), and a prose cue that introduces code
        // (`add the following code`) are skipped; the body then runs to the
        // next blank line, caption, command, or listing label.
        let prose_caption = trimmed.contains("script,")
            || trimmed.contains("script named ")
            || trimmed.contains("script called ");
        let mut next = index + 1;
        let mut start = next;
        let mut skipped = 0usize;
        while next < lines.len() {
            let line = lines[next].1.trim();
            if line.is_empty() || is_shell_command(line) {
                next += 1;
                start = next;
                continue;
            }
            if code_intro(line) {
                next += 1;
                start = next;
                continue;
            }
            if prose_caption
                && skipped < 10
                && !line
                    .chars()
                    .any(|ch| matches!(ch, '=' | '(' | '{' | '}' | '<' | '>' | '|' | '$'))
                && !line.starts_with('#')
            {
                skipped += 1;
                next += 1;
                start = next;
                continue;
            }
            break;
        }
        let section = nearest_heading(&lines, index, &furniture).map(str::to_string);
        let mut code: Vec<String> = Vec::new();
        next = start;
        while next < lines.len() && code.len() < 60 {
            let (page, raw) = lines[next];
            let line = raw.trim();
            if line.is_empty() {
                // A blank at a page boundary may separate a listing from its
                // continuation. Skip the page's furniture and resume only in
                // the same numbered section, at a block opener.
                let mut ahead = next + 1;
                while ahead < lines.len() {
                    let text = lines[ahead].1.trim();
                    // A page break carries its running head, its section
                    // heading, and its folio between the two halves of a
                    // listing; none of them ends the code.
                    if text.is_empty()
                        || furniture.contains(text)
                        || section_heading(text)
                        || title_heading(text)
                        || text.starts_with("revision ")
                        || text.starts_with("SECTION ")
                        || text.starts_with('\u{a9}')
                        || text.chars().all(|ch| ch.is_ascii_digit())
                    {
                        ahead += 1;
                        continue;
                    }
                    break;
                }
                // A Go file continues after its completed `import ( … )`
                // block with a top-level declaration; an open brace is not
                // the only continuation.
                let continues = ahead < lines.len() && {
                    let head = lines[ahead].1.trim_start();
                    head.starts_with("func ")
                        || head.starts_with("type ")
                        || head.starts_with("package ")
                };
                let open = code.last().is_some_and(|line| opens_block(line))
                    || (continues && code.last().is_some_and(|line| line.trim() == ")"));
                // On the same page, only a top-level declaration after the
                // blank continues the file (`package main` + `import ( … )`
                // + `func main`); prose never does.
                if ahead < lines.len()
                    && (lines[ahead].0 != page || continues)
                    && let Some(resume) =
                        resume_listing(&lines, ahead, section.as_deref(), &furniture, open)
                {
                    next = resume;
                    continue;
                }
                break;
            }
            // A page's running header is not code.
            if next > start && page != lines[next - 1].0 {
                if furniture.contains(line)
                    || line.chars().all(|c| c.is_ascii_digit())
                    || (title_heading(line) && !section_heading(line))
                {
                    next += 1;
                    continue;
                }
                if section.as_deref()
                    != nearest_heading(&lines, next, &furniture)
                        .map(str::to_string)
                        .as_deref()
                {
                    break;
                }
            }
            if line.starts_with("Listing ")
                || line.starts_with("Figure ")
                || line.starts_with("Note ")
                || line.starts_with("$ ")
                || section_heading(line)
                || title_heading(line)
                || listing_label(line).is_some()
            {
                break;
            }
            // A bare number is a page footer, not code.
            if line.chars().all(|c| c.is_ascii_digit()) {
                next += 1;
                continue;
            }
            // A prose sentence after code started ends the listing; PDF text
            // extraction can omit the blank line between a code block and the
            // next paragraph, which previously pulled prose into the code body.
            if !code.is_empty() && is_prose_line(line) {
                break;
            }
            code.push(line.to_string());
            next += 1;
        }
        if code.is_empty() {
            index += 1;
            continue;
        }
        // A title or a filename in a tree listing is not a code listing: the
        // body must carry code's own punctuation (a call, assignment, block,
        // or markup tag). Prose that merely follows a filename is skipped.
        if !looks_like_code(&code[..code.len().min(6)]) {
            index += 1;
            continue;
        }
        let name = file_name(&label);
        let stem = file_stem(&label);
        // Run commands follow the listing and name its program (by the file's
        // full name) or run its built binary (`./stem`). The first word must be
        // a command on `PATH`, or a `./` path. The window is the listing's page
        // and the next, so a later chapter's identically-named program does not
        // leak in.
        let label_page = lines[index].0;
        let mut commands = Vec::new();
        for (page, line) in lines.iter().skip(next) {
            if commands.len() >= 3 || *page > label_page + 1 {
                break;
            }
            if let Some(command) = run_command(line.trim(), &name, &stem) {
                commands.push(command);
            }
        }
        // The file the command runs is the file to write; the label's own path
        // is the fallback (`Filename: src/main.rs` -> `src/main.rs`; a package
        // path like `gopl.io/ch1/helloworld` relies on the command's file).
        let file = commands
            .first()
            .and_then(|command| file_from_command(command))
            .unwrap_or_else(|| label.clone());
        let code_words = words(&code.join(" "));
        let heading_words = heading_context_words(&lines, index, &furniture);
        out.push(Listing {
            example: CodeExample {
                file,
                code,
                commands,
                page: lines[index].0,
                quote: trimmed.to_string(),
                named: true,
            },
            code_words,
            heading_words,
            section,
        });
        index += 1;
    }
    out
}

/// The words of the behavior clause (`that reads a file …`) that refine a
/// generic deliverable. Words already belonging to the artifact phrase, a part,
/// or the format clause are excluded: those are resolved by their own law.
fn behavior_tokens(prompt: &str, artifacts: &[(usize, String)]) -> Vec<String> {
    let lower = prompt.to_ascii_lowercase();
    let Some(start) = [" that ", " which ", " with ", " containing "]
        .iter()
        .filter_map(|marker| lower.find(marker).map(|at| at + marker.len()))
        .min()
    else {
        return Vec::new();
    };
    let tail = &prompt[start..];
    let mut excluded = std::collections::BTreeSet::new();
    for (_, phrase) in artifacts {
        excluded.extend(code_tokens(phrase));
    }
    for phrase in part_phrases(prompt) {
        excluded.extend(code_tokens(&phrase));
    }
    if let Some(format) = format_clause(prompt) {
        excluded.extend(code_tokens(&format));
    }
    const STOP: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "into", "a", "an", "to", "in", "on",
        "of", "or", "if", "when", "then", "than", "so", "it", "its", "as", "is", "are", "was",
        "were", "be", "by", "make", "makes", "made", "create", "creates", "write", "writes",
        "build", "builds", "call", "called", "named", "which", "who", "can", "will", "would",
        "should",
    ];
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for token in tail.split(|ch: char| !ch.is_alphanumeric()) {
        if token.is_empty() {
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if STOP.contains(&lower.as_str()) || excluded.contains(&lower) || lower.len() < 2 {
            continue;
        }
        if seen.insert(lower.clone()) {
            out.push(lower);
        }
    }
    out
}

/// A code-shaped line that names `token`: a call, an assignment, or a field
/// access. A caption paragraph (`end-of-file condition`) is prose.
fn code_line_mentions(line: &str, token: &str) -> bool {
    let code_shaped = line.contains('(')
        || line.contains('=')
        || line.contains(":=")
        || line.trim_end().ends_with(';')
        || line.trim_end().ends_with('{');
    code_shaped
        && line
            .to_ascii_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .any(|word| {
                word == token
                    || word.strip_suffix('s') == Some(token)
                    || word.strip_suffix("es") == Some(token)
            })
}

/// A declaration fragment: a function header with no body (`func f(x) T`
/// and nothing after it). A fragment is a citation, not a program.
fn is_fragment(example: &CodeExample) -> bool {
    let code = &example.code;
    for (at, line) in code.iter().enumerate() {
        let trimmed = line.trim();
        let header = (trimmed.starts_with("func ") || trimmed.starts_with("fn "))
            && trimmed.contains('(')
            && !trimmed.contains('{');
        if header {
            let body = code
                .iter()
                .skip(at + 1)
                .map(|line| line.trim())
                .find(|line| !line.is_empty());
            if !body.is_some_and(|line| line.starts_with('{') || line.contains('{')) {
                return true;
            }
        }
    }
    false
}

/// The object a request acts on: a content word right after an article
/// (`reads a file`, `sends an email`). The object names the program's subject
/// matter; the verb alone does not.
fn object_tokens(prompt: &str) -> Vec<String> {
    let words: Vec<&str> = prompt
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let mut out = Vec::new();
    for (index, word) in words.iter().enumerate() {
        if !matches!(word.to_ascii_lowercase().as_str(), "a" | "an" | "the") {
            continue;
        }
        let Some(next) = words.get(index + 1) else {
            continue;
        };
        let next = next.to_ascii_lowercase();
        const DETERMINERS: &[&str] = &["and", "or", "for", "with", "into", "from", "that", "this"];
        if next.len() > 2 && !DETERMINERS.contains(&next.as_str()) && !out.contains(&next) {
            out.push(next);
        }
    }
    out
}

/// Score the artifact words three times as heavily as the behavior words, so a
/// specific artifact (`web server`, `function bob`) is not outranked by an
/// incidental verb. A runnable listing wins a tie: a program is run; a manifest
/// beside it is not.
fn scan_with_behavior(
    corpus: &[Listing],
    artifact: &[String],
    behavior: &[String],
    keep: impl Fn(&CodeExample) -> bool,
) -> Option<CodeExample> {
    // A rare behavior word is the specific one (`hashmap`), a common one
    // (`count`) is not. Rarity refines the behavior clause only; the artifact
    // words keep their fixed weight and still decide the kind.
    let total = corpus.len().max(1);
    let weights: Vec<usize> = behavior
        .iter()
        .map(|token| {
            if is_loop_word(token) {
                return 0;
            }
            let df = corpus
                .iter()
                .filter(|listing| {
                    contains_word(&listing.code_words, token)
                        || contains_word(&listing.heading_words, token)
                })
                .count();
            total.saturating_sub(df) + 1
        })
        .collect();
    let wants_loop = behavior.iter().any(|token| is_loop_word(token));
    let mut best: Option<(usize, bool, CodeExample)> = None;
    for listing in corpus {
        if !keep(&listing.example) {
            continue;
        }
        let behavior_score: usize = behavior
            .iter()
            .zip(&weights)
            .map(|(token, weight)| {
                let code = contains_word(&listing.code_words, token) as usize;
                let heading = contains_word(&listing.heading_words, token) as usize;
                weight * (2 * code + heading)
            })
            .sum();
        let loop_bonus = if wants_loop && listing.example.code.iter().any(|line| is_loop_line(line))
        {
            if listing.example.code.iter().any(|line| is_for_line(line)) {
                total * 2
            } else {
                total
            }
        } else {
            0
        };
        let combined = 3 * score(listing, artifact, true) + behavior_score + loop_bonus;
        if combined == 0 {
            continue;
        }
        let runnable = !listing.example.commands.is_empty();
        let better = match &best {
            None => true,
            Some((best_score, best_run, _)) => {
                combined > *best_score || (combined == *best_score && runnable && !*best_run)
            }
        };
        if better {
            best = Some((combined, runnable, listing.example.clone()));
        }
    }
    best.map(|(_, _, example)| example)
}

/// Score parsed listings against `tokens` and return the best one that `keep`
/// accepts. With `score_heading`, a listing's section heading — the document's
/// own label for a program — joins the score; without it, only the code body
/// counts, which is how a template is matched (by its content, not its
/// caption). Code words weigh double.
fn scan(
    corpus: &[Listing],
    tokens: &[String],
    keep: impl Fn(&CodeExample) -> bool,
    score_heading: bool,
) -> Option<CodeExample> {
    scan_scored(corpus, tokens, keep, score_heading).map(|(_, example)| example)
}

/// How many distinct artifact tokens a listing's code or section heading
/// attests.
fn artifact_matches(listing: &Listing, tokens: &[String]) -> usize {
    tokens
        .iter()
        .filter(|token| {
            contains_word(&listing.code_words, token)
                || contains_word(&listing.heading_words, token)
        })
        .count()
}

/// The score of one listing against `tokens`, under the same weights `scan`
/// uses. Code words weigh double when the section heading joins the score.
fn score(listing: &Listing, tokens: &[String], score_heading: bool) -> usize {
    let code_score = tokens
        .iter()
        .filter(|token| contains_word(&listing.code_words, token))
        .count();
    if score_heading {
        let heading_score = tokens
            .iter()
            .filter(|token| contains_word(&listing.heading_words, token))
            .count();
        code_score * 2 + heading_score
    } else {
        code_score
    }
}

/// Whether a word set attests a request token. A singular token matches the
/// source's plural (`file` / `files`) and the reverse; this is inflection, not
/// stemming, and it keeps `file` from losing to a verb in a prose comment.
fn contains_word(words: &std::collections::BTreeSet<String>, token: &str) -> bool {
    if words.contains(token) {
        return true;
    }
    let singular = singular(token);
    let plural = plugin_api::plural(token);
    if let Some(singular) = &singular
        && words.contains(singular)
    {
        return true;
    }
    words.contains(&plural)
}

/// A light loop verb (`loops over files`) names the construct, not the example;
/// the construct bonus below handles it, and the object decides.
fn is_loop_word(token: &str) -> bool {
    matches!(token, "loop" | "loops" | "iterate" | "iterates")
}

fn is_loop_line(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("for ")
        || line.starts_with("while ")
        || line.starts_with("foreach ")
        || line.starts_with("loop ")
        || line.starts_with("for(")
        || line.starts_with("while(")
}

fn is_for_line(line: &str) -> bool {
    let line = line.trim_start();
    line.starts_with("for ") || line.starts_with("for(")
}

fn singular(word: &str) -> Option<String> {
    if let Some(stem) = word.strip_suffix("ies") {
        return Some(format!("{stem}y"));
    }
    if word.ends_with('s')
        && !word.ends_with("ss")
        && !word.ends_with("us")
        && !word.ends_with("is")
        && word.len() > 3
    {
        return Some(word[..word.len() - 1].to_string());
    }
    None
}

fn scan_scored(
    corpus: &[Listing],
    tokens: &[String],
    keep: impl Fn(&CodeExample) -> bool,
    score_heading: bool,
) -> Option<(usize, CodeExample)> {
    let mut best: Option<(usize, CodeExample)> = None;
    for listing in corpus {
        if !keep(&listing.example) {
            continue;
        }
        let score = score(listing, tokens, score_heading);
        if score == 0 {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((score, listing.example.clone()));
        }
    }
    best
}

/// Choose the deliverable of a construction request. A `make a …` /
/// `create a …` / `write a …` / `build a …` clause refines the deliverable;
/// the last such clause is the most specific kind. A clause a `creates` /
/// `defines` / `declares` relative introduces names a *part* of the deliverable,
/// not the deliverable — `artifact_phrases` omits those. rheo names no artifact
/// kind: the grammar (construction vs definition) separates whole from part, so
/// a function, a lambda, or a macro named in any language is a part.
fn choose_artifact(phrases: &[(usize, String)]) -> Option<Vec<String>> {
    for (_, phrase) in phrases.iter().rev() {
        let tokens = code_tokens(phrase);
        if !tokens.is_empty() {
            return Some(tokens);
        }
    }
    None
}

/// A prose sentence, not a code line: no code punctuation and several words
/// with a prose function word. Comment lines are excluded so a comment is not
/// mistaken for a paragraph that ends the listing.
fn is_prose_line(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.starts_with("//") || trimmed.starts_with('#') || trimmed.starts_with("/*") {
        return false;
    }
    if trimmed.chars().any(|ch| {
        matches!(
            ch,
            '=' | '(' | ')' | '{' | '}' | '[' | ']' | '<' | '>' | '|' | '$' | ';' | ':'
        )
    }) {
        return false;
    }
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    words.len() >= 5 && words.iter().any(|word| is_prose_word(word))
}

/// Whether a listing's body is code rather than a prose paragraph that follows
/// a filename in the book's text. rheo names no language: a call, assignment,
/// block, shell expansion, or markup tag is the shared signal.
fn looks_like_code(code: &[String]) -> bool {
    code.iter().any(|line| {
        line.chars()
            .any(|ch| matches!(ch, '=' | '(' | '{' | '}' | '<' | '>' | '|' | '$'))
            || line.trim_start().starts_with('#')
    })
}

/// Whether a listing's code is a markup template: most non-blank lines carry an
/// angle-bracket tag (`<`…`>`). rheo knows no markup dialect; the bracket shape
/// is the one signal shared by every markup format, and it is what sets a
/// template apart from program code.
fn is_markup(code: &[String]) -> bool {
    let lines: Vec<&str> = code
        .iter()
        .map(String::as_str)
        .filter(|line| !line.trim().is_empty())
        .collect();
    if lines.is_empty() {
        return false;
    }
    let tagged = lines
        .iter()
        .filter(|line| line.contains('<') && line.contains('>'))
        .count();
    tagged * 2 >= lines.len()
}

/// Whether a listing's code cites `file` by a quoted literal — a server that
/// reads `hello.html`. rheo knows no I/O call; the signal is the file's name
/// appearing as a string, the way `read_to_string("hello.html")` names it.
fn references_file(code: &[String], file: &str) -> bool {
    let name = file_name(file);
    code.iter()
        .any(|line| first_quoted(line).as_deref() == Some(name.as_str()))
}

/// Substitute `content` into a listing's output slot: a print literal for code,
/// or a text node for a template. One law, two surfaces.
fn substitute_content(code: &[String], content: Option<&str>) -> Vec<String> {
    substitute_content_with(code, content, &std::collections::BTreeSet::new())
}

fn substitute_content_with(
    code: &[String],
    content: Option<&str>,
    print_names: &std::collections::BTreeSet<String>,
) -> Vec<String> {
    let Some(content) = content else {
        return code.to_vec();
    };
    let with_print = substitute_output(code, Some(content));
    if with_print.iter().zip(code).any(|(a, b)| a != b) {
        return with_print;
    }
    let with_call = substitute_output_call(code, content, print_names);
    if with_call.iter().zip(code).any(|(a, b)| a != b) {
        return with_call;
    }
    substitute_text_nodes(code, content)
}

/// The output-call names the source itself uses: a standalone call with a
/// literal that reads as text. `fmt.Println("Hello")` teaches `fmt.Println`;
/// `let x = read("file")` teaches nothing (it is an assignment).
fn learn_print_names(corpus: &[Listing]) -> std::collections::BTreeSet<String> {
    let mut names = std::collections::BTreeSet::new();
    for listing in corpus {
        for line in &listing.example.code {
            if let Some((callee, inner)) = call_parts(line)
                && first_quoted(inner).is_some_and(|literal| is_output_text(&literal))
            {
                names.insert(callee.to_string());
            }
        }
    }
    names
}

/// A standalone call: `callee(argument)`, not an assignment or control line.
fn call_parts(line: &str) -> Option<(&str, &str)> {
    let text = line.trim();
    if text.starts_with("let ")
        || text.starts_with("var ")
        || text.starts_with("const ")
        || text.starts_with("return ")
        || text.starts_with("if ")
        || text.starts_with("for ")
        || text.starts_with("while ")
    {
        return None;
    }
    let open = text.find('(')?;
    let close = text.rfind(')')?;
    if close <= open {
        return None;
    }
    let callee = text[..open].trim();
    if callee.is_empty() || callee.contains(' ') || callee.contains('=') || callee.contains("->") {
        return None;
    }
    Some((callee, &text[open + 1..close]))
}

/// Put the content into the source's own output call when its argument is a
/// simple expression (`fmt.Println(s)` -> `fmt.Println("hi")`).
fn substitute_output_call(
    code: &[String],
    output: &str,
    print_names: &std::collections::BTreeSet<String>,
) -> Vec<String> {
    let mut result = Vec::new();
    let mut replaced = false;
    for line in code {
        if !replaced
            && let Some((callee, inner)) = call_parts(line)
            && print_names.contains(callee)
        {
            let argument = inner.trim();
            if !argument.is_empty()
                && argument
                    .chars()
                    .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '.')
            {
                let open = line.find('(').expect("call has a paren");
                let close = line.rfind(')').expect("call has a close");
                let escaped = output.replace('\\', "\\\\").replace('"', "\\\"");
                result.push(format!(
                    "{}\"{}\"{}",
                    &line[..=open],
                    escaped,
                    &line[close..]
                ));
                replaced = true;
                continue;
            }
        }
        result.push(line.clone());
    }
    result
}

/// Replace each text node of a markup template with `content`. A text node is
/// the run between a closing `>` and an opening `<`; rheo knows no markup
/// dialect, and this bracket shape is shared by every one.
fn substitute_text_nodes(code: &[String], content: &str) -> Vec<String> {
    code.iter()
        .map(|line| replace_text_nodes(line, content))
        .collect()
}

fn replace_text_nodes(line: &str, content: &str) -> String {
    let mut result = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(gt) = rest.find('>') {
        let before = &rest[..=gt];
        let after = &rest[gt + 1..];
        match after.find('<') {
            Some(lt) => {
                let text = &after[..lt];
                if text.trim().chars().any(char::is_alphabetic) {
                    result.push_str(before);
                    result.push_str(content);
                    rest = &after[lt..];
                } else {
                    result.push_str(before);
                    result.push_str(text);
                    result.push('<');
                    rest = &after[lt + 1..];
                }
            }
            None => {
                result.push_str(rest);
                rest = "";
            }
        }
    }
    result.push_str(rest);
    result
}

/// Content words of a text, used to score a listing by its code or heading.
fn words(text: &str) -> std::collections::BTreeSet<String> {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.len() >= 3)
        .map(str::to_string)
        .collect()
}

/// All `make a <phrase>` / `create a <phrase>` / `write a <phrase>` / `build a
/// <phrase>` constructions in a request, in document order, with their byte
/// positions. A `creates a …` / `defines a …` / `declares a …` clause names a
/// part the deliverable defines, so it is omitted: the part is a sub-construction
/// composed into the whole, not a candidate for the whole.
fn artifact_phrases(prompt: &str) -> Vec<(usize, String)> {
    const VERBS: &[&str] = &[
        "makes a ",
        "makes an ",
        "make a ",
        "make an ",
        "create a ",
        "create an ",
        "writes a ",
        "writes an ",
        "write a ",
        "write an ",
        "builds a ",
        "builds an ",
        "build a ",
        "build an ",
    ];
    let lower = prompt.to_ascii_lowercase();
    let mut out: Vec<(usize, String)> = Vec::new();
    for verb in VERBS {
        let mut start = 0;
        while let Some(found) = lower[start..].find(verb) {
            let position = start + found;
            let rest = &prompt[position + verb.len()..];
            let rest_lower = rest.to_ascii_lowercase();
            let stop = [" in ", " that ", " which ", " to ", " with ", " for "]
                .iter()
                .filter_map(|separator| rest_lower.find(separator))
                .min()
                .unwrap_or(rest.len());
            let phrase = rest[..stop].trim().to_string();
            if !phrase.is_empty() {
                out.push((position, phrase));
            }
            start = position + verb.len();
        }
    }
    out.sort_by_key(|(position, _)| *position);
    out.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    out
}

/// A section heading: a number like `1.1.`, `20.1.`, or `2.2.4` followed by a
/// title. Not a code line (`fmt.Println`) and not a bare page number.
fn section_heading(line: &str) -> bool {
    let mut parts = line.trim().splitn(2, char::is_whitespace);
    let Some(number) = parts.next() else {
        return false;
    };
    let Some(title) = parts.next() else {
        return false;
    };
    let title = title.trim();
    let digits: String = number.chars().filter(|ch| ch.is_ascii_digit()).collect();
    let dots = number.chars().filter(|ch| *ch == '.').count();
    // A numbered section has at least two numeric components (`1.2.` or
    // `2.2.4`), a short capitalized title, and no prose punctuation; a list
    // marker or a wrapped sentence numeral is not a heading.
    number.chars().all(|ch| ch.is_ascii_digit() || ch == '.')
        && !digits.is_empty()
        && dots >= 2
        && title.chars().next().is_some_and(char::is_uppercase)
        && title.split_whitespace().count() <= 10
        && title.len() <= 80
        && !title
            .chars()
            .any(|ch| matches!(ch, '(' | ')' | ';' | '?' | '!'))
}

/// A title-case prose heading from a book whose extracted text drops chapter
/// and section numbers (`Building a Single-Threaded Web Server`). The shape is
/// short, capitalized words with no code punctuation.
fn title_heading(line: &str) -> bool {
    let text = line.trim();
    if text.len() < 4 || text.len() > 80 {
        return false;
    }
    if text.chars().any(|ch| {
        matches!(
            ch,
            '=' | '('
                | ')'
                | '{'
                | '}'
                | '['
                | ']'
                | '<'
                | '>'
                | '|'
                | '$'
                | ';'
                | ':'
                | '?'
                | '!'
                | '/'
                | '\\'
                | '#'
                | '"'
                | '\''
                | '.'
                | ','
        )
    }) {
        return false;
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    if !(2..=8).contains(&words.len()) {
        return false;
    }
    let mut significant = 0usize;
    for (index, word) in words.iter().enumerate() {
        if word.chars().all(|ch| ch.is_ascii_digit()) {
            return false;
        }
        let pieces: Vec<&str> = word.split('-').filter(|piece| !piece.is_empty()).collect();
        if pieces.is_empty() {
            return false;
        }
        for piece in pieces {
            let Some(first) = piece.chars().next() else {
                return false;
            };
            if !first.is_alphabetic() {
                return false;
            }
            if first.is_uppercase() {
                significant += 1;
            } else {
                let lower = word.to_ascii_lowercase();
                const SMALL: &[&str] = &[
                    "a", "an", "the", "and", "or", "of", "for", "to", "in", "on", "with", "from",
                    "by", "as", "at", "is", "are", "be", "not", "but",
                ];
                if index == 0 || !SMALL.contains(&lower.as_str()) {
                    return false;
                }
            }
        }
    }
    significant >= 2
}

fn nearest_heading<'a>(
    lines: &[(usize, &'a str)],
    index: usize,
    furniture: &std::collections::BTreeSet<String>,
) -> Option<&'a str> {
    for at in (0..index).rev() {
        let line = lines[at].1.trim();
        if furniture.contains(line) {
            continue;
        }
        if section_heading(line) {
            return Some(lines[at].1);
        }
        if title_heading(line) && !running_header(lines, at) {
            return Some(lines[at].1);
        }
    }
    None
}

/// A title at the top of a page immediately followed by copyright, revision,
/// or page-runner marks is the book's running header, not a section.
fn running_header(lines: &[(usize, &str)], at: usize) -> bool {
    let page = lines[at].0;
    let leading = lines[..at]
        .iter()
        .rev()
        .take_while(|(number, _)| *number == page)
        .count();
    if leading >= 3 {
        return false;
    }
    lines[at + 1..]
        .iter()
        .take_while(|(number, _)| *number == page)
        .take(5)
        .any(|(_, line)| {
            let line = line.trim();
            line.starts_with('\u{a9}')
                || line.starts_with("revision ")
                || line.starts_with("SECTION ")
        })
}

/// The words of the nearest outline headings (section and its ancestors) that
/// scope a listing. A subsection (`Listening to the TCP Connection`) inherits
/// its chapter's artifact words (`Building a Single-Threaded Web Server`).
fn heading_context_words(
    lines: &[(usize, &str)],
    index: usize,
    furniture: &std::collections::BTreeSet<String>,
) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let mut count = 0usize;
    let mut nearest_heading = None;
    for at in (0..index).rev() {
        if index.saturating_sub(at) > 300 {
            break;
        }
        let line = lines[at].1.trim();
        if furniture.contains(line) {
            continue;
        }
        if section_heading(line) || (title_heading(line) && !running_header(lines, at)) {
            if nearest_heading.is_none() {
                nearest_heading = Some(at);
            }
            out.extend(words(line));
            count += 1;
            if count >= 5 {
                break;
            }
        }
    }
    // The section's introductory prose scopes its listings too: a section
    // titled "HTTP Server" may introduce "web applications" before its code.
    // Keep the window short and prose-only so incidental body words from a
    // long section cannot broaden artifact matching.
    if let Some(heading_at) = nearest_heading {
        let mut seen = 0usize;
        for raw in lines
            .iter()
            .skip(heading_at + 1)
            .take(index.saturating_sub(heading_at + 1))
        {
            let line = raw.1.trim();
            if line.is_empty()
                || furniture.contains(line)
                || line.chars().all(|ch| ch.is_ascii_digit())
                || line.starts_with("=== page")
            {
                continue;
            }
            if section_heading(line) || listing_label(line).is_some() {
                break;
            }
            if line.split_whitespace().count() < 2
                || looks_like_code(std::slice::from_ref(&line.to_string()))
            {
                continue;
            }
            out.extend(words(line));
            seen += 1;
            if seen >= 8 {
                break;
            }
        }
    }
    out
}

/// A listing label names a source file in one of the document's conventions:
/// `Filename: main.rs`, a `// main.rs` comment, a bare path token
/// (`gopl.io/ch1/helloworld`), or a prose cue (`file named index.ts`,
/// `Example index.ts:`). Returns the file token.
fn listing_label(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("Filename:") {
        return path_token(rest);
    }
    if let Some(rest) = trimmed.strip_prefix("Example ")
        && let Some(token) = path_token(rest)
    {
        return Some(token);
    }
    if let Some(rest) = trimmed.strip_prefix("//")
        && let Some(token) = path_token(rest)
        // A comment labels a file (`// main.rs`), not a blog URL
        // (`//shiflett.org/blog/...`). The last segment carries the extension.
        && file_name(&token).contains('.')
    {
        return Some(token);
    }
    for cue in ["named ", "called "] {
        if let Some(position) = trimmed.find(cue)
            // A caption introduces a file in its first words; a sentence that
            // happens to contain `called` in its middle does not. A dotfile's
            // long suffix is prose, not a source extension.
            && trimmed.split_whitespace().count() <= 12
            && trimmed[..position].split_whitespace().count() <= 8
            && let Some(token) = path_token(&trimmed[position + cue.len()..])
            && file_name(&token)
                .rsplit_once('.')
                .is_none_or(|(_, extension)| extension.len() <= 4)
        {
            return Some(token);
        }
    }
    // A prose caption can name a script without a path: "consider this
    // script, tracedir, in your home directory:".
    for cue in ["script, ", "script named ", "script called "] {
        if let Some(position) = trimmed.find(cue) {
            let tail = &trimmed[position + cue.len()..];
            let name: String = tail
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '-')
                .collect();
            let rest = tail[name.len()..].trim_start();
            if name.len() > 1
                && (rest.is_empty() || rest.starts_with(',') || rest.starts_with(" in "))
            {
                return Some(name);
            }
        }
    }
    // A shell function definition on its own line (`recls ( )`, `recls()`)
    // names the function; the body follows.
    if let Some((name, rest)) = trimmed.split_once('(') {
        let name = name.trim();
        let rest = rest.trim_start();
        if !name.is_empty()
            && name.chars().all(|ch| ch.is_alphanumeric() || ch == '_')
            && let Some(after) = rest.strip_prefix(')')
            && (after.trim().is_empty() || after.trim() == "{")
        {
            return Some(name.to_string());
        }
    }
    // A bare path token on its own line (`gopl.io/ch1/helloworld`). A trailing
    // period is the book's prose punctuation, not a file name.
    if trimmed.split_whitespace().count() == 1 && !trimmed.ends_with('.') && is_path_token(trimmed)
    {
        return Some(trimmed.to_string());
    }
    None
}

/// The first whitespace token that names a file or path: it contains `/`, or
/// ends in a short `.ext` suffix.
fn path_token(text: &str) -> Option<String> {
    let token = text
        .split_whitespace()
        .next()?
        .trim_matches(|c: char| matches!(c, ':' | ';' | ')' | ']' | '}'));
    is_path_token(token).then(|| token.to_string())
}

fn is_path_token(token: &str) -> bool {
    if token.is_empty()
        || token.starts_with('.')
        || token.contains('(')
        || token.contains('=')
        || token.contains('"')
        || token.contains('\'')
        || token.contains('<')
        || token.contains('>')
        || token.contains('#')
        || token.contains('?')
        || token.contains("://")
        || token.starts_with('-')
        // A writable artifact is relative to the workspace. A prose `called
        // /usr/local/bin/bash` names a system path, not a source file.
        || token.starts_with('/')
        || token.contains("..")
    {
        return false;
    }
    if token.contains('/') {
        // A path names a file (a dotted last segment) or a nested path; a
        // single bare slash pair (`if/else`) is a section title, not a file.
        return token.contains('.') || token.matches('/').count() >= 2;
    }
    // A bare filename has exactly one dot and a short lowercase extension.
    // This rejects a section number (`2.2.4`) and a dotted identifier
    // (`io.Writer`), which are not files.
    if token.matches('.').count() != 1 {
        return false;
    }
    token.rfind('.').is_some_and(|dot| {
        let extension = &token[dot + 1..];
        (1..=8).contains(&extension.len())
            && extension
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    })
}

/// The listing's file name: the last path segment, extension included.
fn file_name(file: &str) -> String {
    file.rsplit('/').next().unwrap_or(file).to_string()
}

/// The listing's program name: the file name minus any extension.
fn file_stem(file: &str) -> String {
    let name = file_name(file);
    name.split('.').next().unwrap_or(&name).to_string()
}

/// A line that runs the listing's program: its first word is a command on
/// `PATH` (or a `./` path) and it names the listing's file by full name, or
/// runs its built binary by stem (`./main`). A run command is short and carries
/// no prose function words, so a sentence that happens to start with an
/// executable word (`named main …`) is not one.
fn run_command(line: &str, name: &str, stem: &str) -> Option<String> {
    let command = line.strip_prefix("$ ").unwrap_or(line).trim();
    if command.is_empty() {
        return None;
    }
    let words: Vec<&str> = command.split_whitespace().collect();
    if words.len() > 4 || words.iter().any(|word| is_prose_word(word)) {
        return None;
    }
    let first = words.first().copied().unwrap_or("");
    if !command_on_path(first) && !first.starts_with("./") {
        return None;
    }
    // A sibling file with the same stem (`index.js` vs `index.ts`) is not this
    // listing; only the full name or a `./stem` binary run counts.
    let mentions = command.contains(name) || (first.starts_with("./") && command.contains(stem));
    if mentions {
        Some(command.to_string())
    } else {
        None
    }
}

/// Function words that mark a line as prose, not a command.
fn is_prose_word(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "the"
            | "a"
            | "an"
            | "that"
            | "which"
            | "this"
            | "these"
            | "those"
            | "has"
            | "have"
            | "had"
            | "is"
            | "are"
            | "was"
            | "were"
            | "it"
            | "they"
            | "we"
            | "you"
            | "and"
            | "or"
            | "of"
            | "to"
            | "in"
            | "on"
            | "for"
            | "with"
            | "by"
            | "as"
            | "if"
            | "then"
            | "not"
            | "but"
    )
}

/// A prose line that introduces a code block (`add the following code:`).
fn code_intro(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    [
        "following code",
        "the code below",
        "this code",
        "add the code",
        "code as follows",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
}

/// A terminal/creation command shown before a code body (`touch index.ts`).
fn is_shell_command(line: &str) -> bool {
    matches!(
        line.split_whitespace().next().unwrap_or(""),
        "touch"
            | "mkdir"
            | "cd"
            | "cat"
            | "echo"
            | "cp"
            | "mv"
            | "rm"
            | "chmod"
            | "chown"
            | "ls"
            | "curl"
            | "wget"
    )
}

/// The source file named in a run command (`go run helloworld.go` ->
/// `helloworld.go`; `bun index.ts` -> `index.ts`).
fn file_from_command(command: &str) -> Option<String> {
    command
        .split_whitespace()
        .map(|token| token.trim_matches(|c: char| matches!(c, ',' | ':' | ';')))
        .find_map(|token| {
            if token.starts_with('-') {
                return None;
            }
            // The file a command names may be a path: take the basename.
            let name = token.rsplit('/').next().unwrap_or(token);
            (name.contains('.') && !name.starts_with('.')).then(|| name.to_string())
        })
}

#[allow(clippy::too_many_arguments)]
fn plan_code_example(
    prompt: &str,
    root: &Path,
    cwd: &Path,
    last_file: &mut Option<PathBuf>,
    last_cwd: &mut Option<PathBuf>,
    pages: &[Page],
    oracles: &Oracles<'_>,
    derivation: &mut Vec<DerivationStep>,
) -> Option<Result<Vec<Step>, String>> {
    let lower = prompt.to_ascii_lowercase();
    if lower
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|word| word == "project")
    {
        return Some(Err(
            "project scaffolding is not attested; name a file and the listing to compose"
                .to_string(),
        ));
    }
    let construction = find_code_examples(prompt, pages)?;
    derivation.extend(construction.derivation.clone());
    let content = construction.content;
    // Fold a patch over its incremental base, then bind each part (a function
    // the request names) into the program, then flow the content to the
    // template when one is named, else to the program's own output slot.
    let mut program_code = if construction.base.is_empty() {
        construction.program.code.join("\n")
    } else {
        let file = construction.program.file.clone();
        let mut codes: Vec<String> = construction
            .base
            .iter()
            .map(|listing| listing.code.join("\n"))
            .collect();
        codes.push(construction.program.code.join("\n"));
        fold_codes(&file, &codes, oracles.merge)
            .unwrap_or_else(|| construction.program.code.join("\n"))
    };
    // Bind each part: rename the book's function to the requested name and
    // append it, with the content composed into its output slot.
    for part in &construction.parts {
        let Some(bound) = (oracles.bind)(
            &construction.program.file,
            &part.listing.code.join("\n"),
            &part.tokens,
            &part.name,
        ) else {
            return Some(Err(format!(
                "the request names a part `{}` but the structure oracle could not bind it; refusing rather than planning a program without it",
                part.name
            )));
        };
        let bound: Vec<String> = bound.lines().map(str::to_string).collect();
        let bound = substitute_content_with(&bound, content.as_deref(), &construction.print_names);
        program_code.push('\n');
        program_code.push_str(&bound.join("\n"));
    }
    // A named deliverable (`make a function called bob()`) is not appended to
    // anything: the request's own name replaces the listing's symbol, and the
    // bound symbol becomes the program.
    if let Some(name) = &construction.name {
        let Some(bound) = (oracles.bind)(
            &construction.program.file,
            &program_code,
            &construction.tokens,
            name,
        ) else {
            return Some(Err(format!(
                "the request names `{name}` but the structure oracle could not bind it; refusing rather than planning a different program"
            )));
        };
        let lines: Vec<String> = bound.lines().map(str::to_string).collect();
        program_code =
            substitute_content_with(&lines, content.as_deref(), &construction.print_names)
                .join("\n");
    }
    if construction.format.is_none() {
        let lines: Vec<String> = program_code.lines().map(str::to_string).collect();
        program_code =
            substitute_content_with(&lines, content.as_deref(), &construction.print_names)
                .join("\n");
    }
    let mut steps = Vec::new();
    // The dependency declarations the program's imports cite come first.
    for dependency in &construction.dependencies {
        let dependency_code = dependency.code.join("\n");
        match write_steps(&dependency_code, dependency, root, cwd, last_file, last_cwd) {
            Ok(more) => steps.extend(more),
            Err(error) => return Some(Err(error)),
        }
    }
    match write_steps(
        &program_code,
        &construction.program,
        root,
        cwd,
        last_file,
        last_cwd,
    ) {
        Ok(more) => steps.extend(more),
        Err(error) => return Some(Err(error)),
    }
    if let Some(format) = &construction.format {
        let format_code = substitute_content(&format.code, content.as_deref()).join("\n");
        match write_steps(&format_code, format, root, cwd, last_file, last_cwd) {
            Ok(more) => steps.extend(more),
            Err(error) => return Some(Err(error)),
        }
    }
    Some(Ok(steps))
}

/// Fold a patch and its earlier listings (oldest first) into one program. The
/// structure oracle merges a pair; rheo only records the source.
fn fold_codes(
    file: &str,
    codes: &[String],
    merge: &dyn Fn(&str, &str, &str) -> Option<String>,
) -> Option<String> {
    let mut acc = codes.first()?.clone();
    for next in &codes[1..] {
        acc = merge(file, &acc, next)?;
    }
    Some(acc)
}

/// Build the write-and-run steps for a listing whose code has already been
/// substituted (plain output, or a composed format).
fn write_steps(
    code: &str,
    example: &CodeExample,
    root: &Path,
    cwd: &Path,
    last_file: &mut Option<PathBuf>,
    last_cwd: &mut Option<PathBuf>,
) -> Result<Vec<Step>, String> {
    let rel = safe_rel_path(&example.file, root, cwd)?;
    let quoted = shell_quote(&rel.display().to_string());
    let page = format!("p{}", example.page);
    *last_file = Some(rel.clone());
    *last_cwd = Some(cwd.to_path_buf());
    let mut steps = vec![Step {
        command: format!("cat > {quoted} <<'EOF'\n{code}\nEOF"),
        basis: Some((page.clone(), example.quote.clone())),
        checks: vec![Check::FileContains {
            path: rel,
            text: Some(code.to_string()),
        }],
    }];
    // One command per step: a compile failure stops before `./main`.
    for command in &example.commands {
        steps.push(Step {
            command: command.clone(),
            basis: Some((page.clone(), format!("$ {command}"))),
            checks: Vec::new(),
        });
    }
    Ok(steps)
}

#[allow(clippy::too_many_arguments)]
fn compile_clause(
    clause: &str,
    root: &Path,
    cwd: &mut PathBuf,
    last_file: &mut Option<PathBuf>,
    last_cwd: &mut Option<PathBuf>,
    pages: &[Page],
    help: &HelpLookup<'_>,
    oracles: &Oracles<'_>,
    derivation: &mut Vec<DerivationStep>,
) -> Result<Vec<Step>, String> {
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
        return Ok(vec![Step {
            command: format!("cd -- {quoted}"),
            basis: None,
            checks: vec![Check::Cwd(rel)],
        }]);
    }

    // 2. Create directory/folder: `create/make a folder/directory [called/named] <name>`
    if let Some(dir_raw) = strip_mkdir_clause(clause, &lower) {
        let rel = safe_rel_path(&dir_raw, root, cwd)?;
        let quoted = shell_quote(&rel.display().to_string());
        return Ok(vec![Step {
            command: format!("mkdir -p -- {quoted}"),
            basis: None,
            checks: vec![Check::DirExists(rel)],
        }]);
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
        return Ok(vec![Step {
            command: format!("mv -- {src} {dst}"),
            basis: None,
            checks: vec![
                Check::FileContains {
                    path: dst_rel,
                    text: None,
                },
                Check::FileAbsent(src_rel),
            ],
        }]);
    }

    // 3b. Copy a file: `copy <src> to <dst>`, `cp <src> <dst>`
    if let Some((src_raw, dst_raw)) = strip_copy_clause(clause, &lower) {
        let src_rel = safe_rel_path(&src_raw, root, cwd)?;
        let dst_rel = safe_rel_path(&dst_raw, root, cwd)?;
        let src = shell_quote(&src_rel.display().to_string());
        let dst = shell_quote(&dst_rel.display().to_string());
        return Ok(vec![Step {
            command: format!("cp -r -- {src} {dst}"),
            basis: None,
            checks: vec![
                Check::FileContains {
                    path: dst_rel,
                    text: None,
                },
                Check::FileContains {
                    path: src_rel,
                    text: None,
                },
            ],
        }]);
    }

    // 3c. Delete a file: `delete <path>`, `remove <path>`, `rm <path>`
    if let Some(target) = strip_delete_clause(clause, &lower) {
        let rel = safe_rel_path(&target, root, cwd)?;
        let quoted = shell_quote(&rel.display().to_string());
        return Ok(vec![Step {
            command: format!("rm -rf -- {quoted}"),
            basis: None,
            checks: vec![Check::FileAbsent(rel)],
        }]);
    }

    // 3d. Replace text in a file:
    //     `in test.txt, replace 'hello' with 'cat'`
    //     `replace "hello world" with "goodbye world" in test.txt`
    if let Some((file_raw, old_text, new_text)) = strip_replace_clause(clause) {
        let rel = safe_rel_path(&file_raw, root, cwd)?;
        let quoted = shell_quote(&rel.display().to_string());
        let script = format!(
            "s|{}|{}|g",
            escape_sed_pattern(&old_text),
            escape_sed_replacement(&new_text)
        );
        return Ok(vec![Step {
            command: format!("sed -i {} {quoted}", shell_quote_single(&script)),
            basis: None,
            checks: vec![Check::FileContains {
                path: rel,
                text: Some(new_text),
            }],
        }]);
    }

    // 4. Create/write/append file: `create a file named <name> with [the] text "<body>"`
    if let Some((file_raw, body, append)) = strip_file_clause(clause, &lower) {
        let rel = safe_rel_path(&file_raw, root, cwd)?;
        let quoted = shell_quote(&rel.display().to_string());
        let op = if append { ">>" } else { ">" };
        let command = match &body {
            // A one-line payload is clearest as printf; a heredoc is reserved
            // for multi-line text.
            Some(text) if !text.contains('\n') => {
                format!("printf '%s\\n' {} {op} {quoted}", shell_quote_single(text))
            }
            Some(text) => {
                let tail = if text.ends_with('\n') { "" } else { "\n" };
                format!("cat {op} {quoted} <<'EOF'\n{text}{tail}EOF")
            }
            None => format!("touch {quoted}"),
        };
        *last_file = Some(rel.clone());
        *last_cwd = Some(cwd.clone());
        return Ok(vec![Step {
            command,
            basis: None,
            checks: vec![Check::FileContains {
                path: rel,
                text: body,
            }],
        }]);
    }

    // 4b. An attested code example in the selected document:
    //     `make a hello world go file` -> the book's listing + code + run.
    // Only file/program creation may use a code block; a `run ...` clause
    // must reach the command/help path. A recognized code request with no
    // document or no matching listing is a refusal, not an unsupported step.
    if code_request(&lower) {
        if let Some(result) = plan_code_example(
            clause,
            root,
            cwd.as_path(),
            last_file,
            last_cwd,
            pages,
            oracles,
            derivation,
        ) {
            return result;
        }
        return Err(if pages.is_empty() {
            "no source document is in scope; name the book (for example `in Go`) and add it to the library".to_string()
        } else {
            format!(
                "no code example in the scoped document matches `{clause}`; rephrase with the example's own words, name the file directly, or use `rheo generate` for a feature document"
            )
        });
    }

    // 5. Linux command with `--help` / `man` flag lookup:
    //    `run ls sorted by name`, `list files sorted by size`, `run du human readable`
    if let Some(step) = compile_command_help_clause(clause, &lower, help, cwd)? {
        return Ok(vec![step]);
    }

    Err(format!(
        "unsupported action step `{clause}` (supports folder creation, file create/write/append, rename/move/copy/delete, cd, and `run <cmd> ...`)"
    ))
}

fn compile_command_help_clause(
    raw: &str,
    lower: &str,
    help: &HelpLookup<'_>,
    cwd: &Path,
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
    } else if lower.starts_with("list ") && (lower.contains("file") || lower.contains("director")) {
        // `list files sorted by size`, `list all files including hidden`
        let rest = trimmed[trimmed.to_ascii_lowercase().find(' ').unwrap_or(0)..].trim();
        let modifier = rest
            .split_whitespace()
            .filter(|word| {
                !matches!(
                    word.to_ascii_lowercase().as_str(),
                    "the"
                        | "file"
                        | "files"
                        | "folder"
                        | "folders"
                        | "directory"
                        | "directories"
                        | "dir"
                        | "contents"
                        | "entries"
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        ("ls".to_string(), modifier)
    } else {
        return Ok(None);
    };

    if !command_on_path(&cmd) {
        return Err(format!("command `{cmd}` not found on PATH"));
    }
    let (modifier, mut operands) = split_operands(&rest_mod, cwd);
    if modifier.is_empty() {
        return Ok(Some(Step {
            command: join_command(&cmd, &[], &operands),
            basis: None,
            checks: Vec::new(),
        }));
    }
    let Some((source, matched)) = help(&cmd, &modifier) else {
        return Err(format!(
            "could not read `--help` or `man` for `{cmd}` (or the agent plugin is disabled)"
        ));
    };
    if matched.is_empty() {
        // `grep recursively for TODO`: the words after `for` are the object,
        // not modifiers. Only used when the full modifier does not resolve, so
        // `cargo build for release` still reaches `--release`.
        if let Some((head, tail)) = split_for_object(&modifier) {
            // An empty head means the object starts the clause: `grep for x`.
            let found = if head.is_empty() {
                Some((String::new(), Vec::new()))
            } else {
                help(&cmd, head).filter(|(_, flags)| !flags.is_empty())
            };
            if let Some((source, flags)) = found {
                if let Some(object) = tail {
                    operands.insert(0, object);
                }
                let quote = flags.first().map(|(_, text)| text.clone());
                let flags = flags
                    .iter()
                    .map(|(flag, _)| flag.clone())
                    .collect::<Vec<_>>();
                return Ok(Some(Step {
                    command: join_command(&cmd, &flags, &operands),
                    basis: quote.map(|quote| (source, quote)),
                    checks: Vec::new(),
                }));
            }
        }
        // A bare word the help does not explain is passed as an argument
        // (`make install`), never guessed into a flag.
        if is_bare_word(&modifier) {
            operands.push(modifier.clone());
            return Ok(Some(Step {
                command: join_command(&cmd, &[], &operands),
                basis: None,
                checks: Vec::new(),
            }));
        }
        return Err(format!(
            "no attested flag or subcommand in `{source}` for `{modifier}`"
        ));
    }
    let flags = matched
        .iter()
        .map(|(flag, _)| flag.clone())
        .collect::<Vec<_>>();
    let quote = matched[0].1.clone();
    Ok(Some(Step {
        command: join_command(&cmd, &flags, &operands),
        basis: Some((source, quote)),
        checks: Vec::new(),
    }))
}

/// Whether a command is found on `PATH` (or is an executable path).
/// Returns `true` when `std::env::split_paths(&path).any(|dir| is_executable(&dir.join(cmd)))`.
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

/// Words that are arguments, not modifiers: flags, paths, file names, quoted
/// literals, and the object of "for". `run python script.py`, `run tar extract
/// file.tar.gz`, `run grep recursively for TODO`.
fn split_operands(rest: &str, cwd: &Path) -> (String, Vec<String>) {
    let mut modifier = Vec::new();
    let mut operands = Vec::new();
    for token in shell_tokens(rest) {
        let bare = token.trim_matches(['"', '\'']);
        let operand = token.starts_with(['"', '\''])
            || bare.starts_with('-')
            || bare.contains('/')
            || bare.contains('.')
            || bare.contains('=')
            || cwd.join(bare).exists();
        if operand {
            operands.push(token);
        } else {
            modifier.push(token);
        }
    }
    (modifier.join(" "), operands)
}

/// Split on whitespace while keeping quoted spans together, quotes included.
fn shell_tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in text.chars() {
        match quote {
            Some(open) => {
                current.push(ch);
                if ch == open {
                    quote = None;
                }
            }
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                current.push(ch);
            }
            None if ch.is_whitespace() => {
                if !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn is_bare_word(text: &str) -> bool {
    !matches!(
        text.to_ascii_lowercase().as_str(),
        "a" | "an" | "the" | "for" | "in" | "of" | "on" | "to" | "with"
    ) && !text.contains(char::is_whitespace)
        && !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Split `head for object` into `(head, Some(object))`. Returns `None` when
/// there is no `for <word>` cue.
fn split_for_object(modifier: &str) -> Option<(&str, Option<String>)> {
    let lower = modifier.to_ascii_lowercase();
    let (head, tail) = if lower.starts_with("for ") {
        ("", &modifier[4..])
    } else {
        let index = lower.find(" for ")?;
        (&modifier[..index], &modifier[index + 5..])
    };
    let head = head.trim();
    let tail = tail.trim();
    let object = shell_tokens(tail)
        .into_iter()
        .filter(|word| {
            !matches!(
                word.to_ascii_lowercase().as_str(),
                "a" | "an" | "the" | "in" | "of" | "on" | "to" | "with"
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    Some((head, (!object.is_empty()).then_some(object)))
}

fn join_command(cmd: &str, flags: &[String], operands: &[String]) -> String {
    let mut parts = vec![cmd.to_string()];
    parts.extend(flags.iter().cloned());
    parts.extend(operands.iter().cloned());
    parts.join(" ")
}

fn strip_copy_clause(raw: &str, lower: &str) -> Option<(String, String)> {
    let trimmed = raw.trim().trim_end_matches(['.', '?', '!']);
    for prefix in ["copy the file ", "copy file ", "copy ", "cp "] {
        if lower.starts_with(prefix) {
            let rest = trimmed[prefix.len()..].trim();
            for separator in [" to ", " as ", " -> "] {
                if let Some((src, dst)) = rest.split_once(separator) {
                    return Some((clean_name_token(src)?, clean_name_token(dst)?));
                }
            }
            let mut parts = rest.split_whitespace();
            let src = parts.next()?;
            let dst = parts.next()?;
            return Some((clean_name_token(src)?, clean_name_token(dst)?));
        }
    }
    None
}

fn strip_delete_clause(raw: &str, lower: &str) -> Option<String> {
    let trimmed = raw.trim().trim_end_matches(['.', '?', '!']);
    for prefix in [
        "delete the file ",
        "delete file ",
        "remove the file ",
        "remove file ",
        "delete ",
        "remove ",
        "rm ",
    ] {
        if lower.starts_with(prefix) {
            let target = clean_name_token(trimmed[prefix.len()..].trim())?;
            // Only delete something that names a path; "remove the last line"
            // is a request, not a shell step.
            if target.contains('.') || target.contains('/') {
                return Some(target);
            }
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
    for prefix in [
        "rename the file ",
        "rename file ",
        "rename ",
        "move the file ",
        "move ",
        "mv ",
    ] {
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

/// Parse a text-replacement clause:
/// `in test.txt, replace 'hello' with 'cat'`
/// `replace "hello world" with "goodbye world" in test.txt`.
/// Quotes may be single or double and may contain the separator words.
fn strip_replace_clause(raw: &str) -> Option<(String, String, String)> {
    let text = raw.trim();
    // A trailing sentence mark is outside the quotes; `cat?` inside quotes is
    // content and stays.
    let text = if text.ends_with(['"', '\'']) {
        text
    } else {
        text.trim_end_matches(['.', '?', '!'])
    };
    let lower = text.to_ascii_lowercase();
    let (file_raw, body) = split_replace_location(text, &lower)?;
    let body = body.trim();
    let body_lower = body.to_ascii_lowercase();
    let prefix_len = body_lower
        .strip_prefix("replace ")
        .map(|rest| body.len() - rest.len())?;
    let rest = &body[prefix_len..];
    let (old_raw, new_raw) =
        split_outside_quotes(rest, " with ").or_else(|| split_outside_quotes(rest, " by "))?;
    let old_text = unquote(old_raw.trim());
    let new_text = unquote(new_raw.trim());
    if old_text.is_empty() {
        return None;
    }
    let file = unquote(file_raw.trim());
    if file.is_empty() || !(file.contains('.') || file.contains('/')) {
        return None;
    }
    Some((file, old_text, new_text))
}

/// `in test.txt, replace ...` or `replace ... in test.txt` ->
/// `(file, replace-body)`.
fn split_replace_location<'a>(text: &'a str, lower: &str) -> Option<(&'a str, &'a str)> {
    if let Some(after_in) = lower.strip_prefix("in ") {
        let mut offset = text.len() - after_in.len();
        offset += location_prefix_len(&lower[offset..]);
        if let Some(index) = find_outside_quotes(&lower[offset..], ", ") {
            let comma = offset + index;
            return Some((&text[offset..comma], &text[comma + 2..]));
        }
        // `in test.txt replace ...` (no comma): the first token is the file.
        let token = shell_tokens(&text[offset..]).into_iter().next()?;
        let body = &text[offset + token.len()..];
        let body = body.trim_start().trim_start_matches(',').trim_start();
        return Some((&text[offset..offset + token.len()], body));
    }
    let index = rfind_outside_quotes(lower, " in ")?;
    let mut file_start = index + 4;
    file_start += location_prefix_len(&lower[file_start..]);
    Some((&text[file_start..], &text[..index]))
}

/// `the file test.txt` and `file test.txt` name the file, not its path.
fn location_prefix_len(rest: &str) -> usize {
    ["the file ", "file "]
        .iter()
        .find_map(|prefix| rest.starts_with(prefix).then_some(prefix.len()))
        .unwrap_or(0)
}

fn split_outside_quotes<'a>(text: &'a str, separator: &str) -> Option<(&'a str, &'a str)> {
    find_outside_quotes(text, separator)
        .map(|index| (&text[..index], &text[index + separator.len()..]))
}

/// Byte index of `pattern` outside `'...'` and `"..."` spans.
fn find_outside_quotes(text: &str, pattern: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (index, ch) in text.char_indices() {
        match quote {
            Some(open) => {
                if ch == open {
                    quote = None;
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                } else if text[index..].starts_with(pattern) {
                    return Some(index);
                }
            }
        }
    }
    None
}

fn rfind_outside_quotes(text: &str, pattern: &str) -> Option<usize> {
    let mut found = None;
    let mut start = 0usize;
    while let Some(index) = find_outside_quotes(&text[start..], pattern) {
        found = Some(start + index);
        start += index + 1;
    }
    found
}

/// Escape sed BRE metacharacters and the `|` delimiter in the pattern.
fn escape_sed_pattern(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '\\' | '|' | '.' | '*' | '[' | ']' | '^' | '$') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// Escape the replacement: `&` is the whole match, `|` the delimiter, and a
/// backslash begins an escape.
fn escape_sed_replacement(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '\\' | '|' | '&') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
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

fn clean_name_token(raw: &str) -> Option<String> {
    let token = unquote(raw.split_whitespace().next()?);
    (!token.is_empty()).then_some(token)
}

/// Refuse absolute paths, `..` traversal, or paths escaping `root`.
fn safe_rel_path(raw: &str, root: &Path, cwd: &Path) -> Result<PathBuf, String> {
    let path = Path::new(raw);
    // An absolute path *inside* the sandbox root is the same file as its
    // relative form: accept it by stripping the root. Only an absolute path
    // outside the root is a refusal.
    let path = if path.is_absolute() {
        match path.strip_prefix(root) {
            Ok(rel) => rel,
            Err(_) => {
                return Err(format!(
                    "path `{raw}` is absolute and outside the root; refused"
                ));
            }
        }
    } else {
        path
    };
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

/// Resolve the sandbox binary from `RHEO_BWRAP` or `PATH`. No machine-specific
/// absolute path is compiled in.
pub fn bwrap_binary() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("RHEO_BWRAP") {
        let path = PathBuf::from(path);
        return path.is_file().then_some(path);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("bwrap"))
        .find(|candidate| candidate.is_file())
}

/// Refuse early when the chosen policy cannot be satisfied.
pub fn require_sandbox(policy: SandboxPolicy) -> Result<(), String> {
    match policy {
        SandboxPolicy::Bwrap if bwrap_binary().is_none() => Err(
            "bwrap is missing; install bubblewrap, set RHEO_BWRAP, or pass --allow-unsandboxed"
                .to_string(),
        ),
        SandboxPolicy::Bwrap | SandboxPolicy::None => Ok(()),
    }
}

/// Run `script` under `policy`. A missing `bwrap` is an error, never a silent
/// fallback to the host shell.
pub fn run_sandboxed(
    root: &Path,
    cwd: &Path,
    script: &str,
    policy: SandboxPolicy,
) -> Result<std::process::Output, String> {
    match policy {
        SandboxPolicy::Bwrap => {
            let Some(bwrap) = bwrap_binary() else {
                return Err(
                    "bwrap is missing; install bubblewrap, set RHEO_BWRAP, or pass --allow-unsandboxed"
                        .to_string(),
                );
            };
            let mut cmd = Command::new(&bwrap);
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
                .arg("--setenv")
                .arg("XDG_CONFIG_HOME")
                .arg(root.join(".rheo/xdg/config"))
                .args(["--setenv", "LANG", "C.UTF-8"]);
            // Toolchains live under the host home, which is read-only inside
            // the sandbox. Point rustup/cargo at them explicitly so
            // `cargo check` works with HOME set to the workspace.
            let host_home = std::env::var_os("HOME");
            for (key, fallback) in [("RUSTUP_HOME", ".rustup"), ("CARGO_HOME", ".cargo")] {
                let value = std::env::var_os(key).or_else(|| {
                    host_home
                        .as_ref()
                        .map(|home| Path::new(home).join(fallback).into_os_string())
                });
                if let Some(value) = value {
                    cmd.arg("--setenv").arg(key).arg(value);
                }
            }
            cmd.arg("--chdir").arg(cwd).args(["bash", "-c", script]);
            cmd.output().map_err(|error| format!("bwrap: {error}"))
        }
        SandboxPolicy::None => Command::new("bash")
            .args(["-c", script])
            .current_dir(cwd)
            .output()
            .map_err(|error| format!("bash: {error}")),
    }
}

impl plugin_api::StepKind for Step {
    fn kind(&self) -> &'static str {
        "shell"
    }

    fn command(&self) -> Option<&str> {
        Some(&self.command)
    }

    fn preview(&self) -> Vec<String> {
        let mut lines: Vec<String> = self.command.lines().map(str::to_string).collect();
        if let Some((source, quote)) = &self.basis {
            lines.push(format!("basis: {source} — {}", compact_quote(quote)));
        }
        lines
    }

    fn json(&self) -> plugin_api::Json {
        plugin_api::Json::object(vec![
            ("kind", plugin_api::Json::string("shell")),
            ("command", plugin_api::Json::string(&self.command)),
            (
                "basis",
                match &self.basis {
                    Some((source, quote)) => plugin_api::Json::object(vec![
                        ("source", plugin_api::Json::string(source)),
                        ("quote", plugin_api::Json::string(quote)),
                    ]),
                    None => plugin_api::Json::Null,
                },
            ),
        ])
    }

    fn execute(
        &self,
        host: &mut dyn plugin_api::StepHost,
    ) -> Result<plugin_api::StepOutcome, String> {
        let output = host.run_command(&self.command)?;
        let mut verified = output.exit == 0;
        let mut checks = Vec::new();
        if verified {
            for check in &self.checks {
                let ok = match check {
                    Check::DirExists(rel) => host.is_dir(&host.cwd().join(rel)),
                    Check::FileContains { path, text } => {
                        let full = host.cwd().join(path);
                        match text {
                            Some(expected) => host
                                .read_file(&full)
                                .map(|body| body.contains(expected))
                                .unwrap_or(false),
                            None => host.read_file(&full).is_ok(),
                        }
                    }
                    Check::FileAbsent(rel) => !host.path_exists(&host.cwd().join(rel)),
                    Check::Cwd(rel) => {
                        let next = host.cwd().join(rel);
                        if host.is_dir(&next) {
                            host.set_cwd(next);
                            true
                        } else {
                            false
                        }
                    }
                };
                verified &= ok;
                checks.push(plugin_api::CheckReport {
                    label: describe_check(check),
                    ok,
                });
                if !ok {
                    break;
                }
            }
        }
        Ok(plugin_api::StepOutcome {
            exit: output.exit,
            stdout: output.stdout,
            stderr: output.stderr,
            checks,
            verified,
            edits: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bwrap_denies_network_by_default() {
        if bwrap_binary().is_none() {
            eprintln!("skip: bwrap not installed");
            return;
        }
        let root = std::env::temp_dir().join(format!("rheo-bwrap-network-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        let script = "python3 -c 'import socket; socket.create_connection((\"1.1.1.1\", 80), 1)'";
        let output = match run_sandboxed(&root, &root, script, SandboxPolicy::Bwrap) {
            Ok(output) => output,
            Err(error) => {
                eprintln!("skip: bwrap unavailable: {error}");
                return;
            }
        };
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !output.status.success(),
            "sandboxed network succeeded: {text}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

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
        assert_eq!(steps[0].command, "mkdir -p -- test");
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
        assert_eq!(steps[1].command, "mv -- test.txt hello.txt");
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
        assert_eq!(steps[1].command, "rustc main.rs");
        assert_eq!(steps[2].command, "./main");
    }

    #[test]
    fn prose_after_a_listing_does_not_leak_into_the_code_body() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let pages = vec![
            Page {
                number: 22,
                text: "Filename: Cargo.toml\n[package]\nname = \"guessing_game\"\nversion = \"0.1.0\"\nedition = \"2021\"\n# See more keys at https://doc.rust-lang.org/cargo\n[dependencies]\nAs you saw in Chapter 1, cargo new generates a Hello, world! program for you.\n".to_string(),
            },
            Page {
                number: 23,
                text: "Filename: src/main.rs\nfn main() {\nprintln!(\"Hello, world!\");\n}\n$ rustc main.rs\n$ ./main\n".to_string(),
            },
        ];
        let steps =
            plan("make a hello world rust file", &root, &pages, &|_, _| None).expect("plan");
        assert!(steps[0].command.contains("main.rs"), "{:?}", steps[0]);
        assert!(
            !steps
                .iter()
                .any(|step| step.command.contains("guessing_game")),
            "{steps:?}"
        );
        assert!(!steps[0].command.contains("As you saw"), "{:?}", steps[0]);
    }

    #[test]
    fn an_unrelated_listing_is_refused_instead_of_falling_back() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let pages = vec![Page {
            number: 22,
            text: "2.1. Guessing Game\nFilename: Cargo.toml\n[package]\nname = \"guessing_game\"\nversion = \"0.1.0\"\nedition = \"2021\"\n".to_string(),
        }];
        let error = plan(
            "build a bouncing ball game in rust",
            &root,
            &pages,
            &|_, _| None,
        )
        .expect_err("an unrelated listing must refuse");
        assert!(error.contains("no code example"), "{error}");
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
    fn passes_paths_as_arguments_not_flags() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let steps = plan("run python script.py", &root, &[], &|_, _| None).expect("plan");
        assert_eq!(steps[0].command, "python script.py");
        assert_eq!(steps[0].basis, None);

        let help = |_cmd: &str, _modifier: &str| {
            Some((
                "tar --help".to_string(),
                vec![(
                    "--extract".to_string(),
                    "-x, --extract extract files from an archive".to_string(),
                )],
            ))
        };
        let steps = plan("run tar extract file.tar.gz", &root, &[], &help).expect("plan");
        assert_eq!(steps[0].command, "tar --extract file.tar.gz");
    }

    #[test]
    fn passes_an_unexplained_bare_word_as_an_argument() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let help = |_cmd: &str, _modifier: &str| Some(("make --help".to_string(), Vec::new()));
        let steps = plan("run make install", &root, &[], &help).expect("plan");
        assert_eq!(steps[0].command, "make install");
        // A multi-word unexplained modifier refuses instead of guessing.
        assert!(plan("run ls sorted by unicorn", &root, &[], &help).is_err());
    }

    #[test]
    fn replaces_quoted_text_in_a_file() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let steps = plan(
            "In test.txt, replace 'hello' with 'cat'",
            &root,
            &[],
            &|_, _| None,
        )
        .expect("plan");
        assert_eq!(steps[0].command, "sed -i 's|hello|cat|g' test.txt");

        let steps = plan(
            "replace \"hello world\" with \"goodbye world\" in test.txt",
            &root,
            &[],
            &|_, _| None,
        )
        .expect("plan");
        assert_eq!(
            steps[0].command,
            "sed -i 's|hello world|goodbye world|g' test.txt"
        );

        let steps = plan(
            "In the file notes/test.txt replace \"don't\" with \"do\"",
            &root,
            &[],
            &|_, _| None,
        )
        .expect("plan");
        assert_eq!(steps[0].command, "sed -i 's|don'\\''t|do|g' notes/test.txt");
    }

    #[test]
    fn escapes_sed_pattern_and_replacement() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let steps = plan(
            "In test.txt, replace 'a.b & c' with 'x&y|z\\w'",
            &root,
            &[],
            &|_, _| None,
        )
        .expect("plan");
        assert_eq!(
            steps[0].command,
            "sed -i 's|a\\.b & c|x\\&y\\|z\\\\w|g' test.txt"
        );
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

    #[test]
    fn a_quoted_output_still_needs_a_book() {
        // The quotes hold the requested output, not a literal file body: this
        // still cites a code example from a book.
        assert!(needs_evidence(
            "make a hello world output program in Bun that prints 'hello cat'"
        ));
        assert!(needs_evidence(
            "make a hello world output program in Bun that make a web server that returns 'hello cats!' in an html page"
        ));
        assert!(needs_evidence(
            "make a hello world program that says \"hi\""
        ));
        assert!(needs_evidence("make a web server program in Go"));
        // A code noun that shares a word with the file-clause cues ("called",
        // "named") is still a code request, not a literal file body.
        assert!(needs_evidence(
            "make a hello world output program in Rust that make a web server that creates a function called bob() that returns 'hello cats!' in an html page"
        ));
        // A literal file body or a quoted program body is handled elsewhere.
        assert!(!needs_evidence(
            "create a file named test.txt with the text 'hello'"
        ));
        assert!(!needs_evidence(
            "make a rust function 'fn main() {}' in src/main.rs"
        ));
    }

    #[test]
    fn a_listing_continues_across_a_page_break() {
        let pages = vec![
            Page {
                number: 23,
                text: "1.2. Command-Line Arguments\ngopl.io/ch1/echo1\n\n// Echo1 prints its arguments.\npackage main\nimport (\n\"fmt\"\n\"os\"\n)\n".to_string(),
            },
            Page {
                number: 24,
                text: "The Go Programming Language\n© 2016 Alan A. A. Donovan & Brian W. Kernighan\nrevision 3b600c, date 29 Sep 2015\nSECTION 1.2. COMMAND-LINE ARGUMENTS\n5\nfunc main() {\nfmt.Println(\"hi\")\n}\n".to_string(),
            },
        ];
        let corpus = listings(&pages);
        let echo = corpus
            .iter()
            .find(|listing| listing.example.file == "gopl.io/ch1/echo1")
            .expect("echo1");
        assert!(echo.example.code.join("\n").contains("func main()"));
    }

    #[test]
    fn a_new_section_does_not_continue_a_listing() {
        let pages = vec![
            Page {
                number: 23,
                text: "1.2. Command-Line Arguments\ngopl.io/ch1/echo1\n\npackage main\nimport (\n\"fmt\"\n)\n".to_string(),
            },
            Page {
                number: 24,
                text: "1.3. A New Section\nfunc helper() {\nfmt.Println(\"no\")\n}\n".to_string(),
            },
        ];
        let corpus = listings(&pages);
        let echo = corpus
            .iter()
            .find(|listing| listing.example.file == "gopl.io/ch1/echo1")
            .expect("echo1");
        assert!(!echo.example.code.join("\n").contains("func helper"));
    }

    #[test]
    fn an_unbound_part_refuses_instead_of_disappearing() {
        let pages = vec![Page {
            number: 1,
            text: "3.3. Functions\nFilename: funcs.rs\n\nfn another_function() {\nprintln!(\"x\");\n}\n\n20.1. Web Server\nFilename: server.rs\n\nuse std::net::TcpListener;\nfn main() {\nlet listener = TcpListener::bind(\"127.0.0.1:7878\").unwrap();\n}\n".to_string(),
        }];
        let root = PathBuf::from("/tmp/rheo-unbound-part");
        let help = |_: &str, _: &str| None;
        let error = plan_with(
            "make a web server in Rust that creates a function called bob()",
            &root,
            &pages,
            &help,
            &Oracles {
                merge: &|_, _, _| None,
                bind: &|_, _, _, _| None,
            },
        )
        .expect_err("an unbound part refuses");
        assert!(error.contains("could not bind"), "{error}");
        assert!(error.contains("bob"), "{error}");
    }

    #[test]
    fn a_named_struct_part_resolves() {
        let pages = vec![Page {
            number: 1,
            text: "5.1. Defining Structs\nFilename: main.rs\n\nstruct User {\nactive: bool,\n}\n\nfn main() {\nlet user = User { active: true };\n}\n".to_string(),
        }];
        let corpus = listings(&pages);
        let parts = resolve_parts(
            "make a program in Rust that defines a struct called Point and prints it",
            &corpus,
        );
        assert_eq!(parts.len(), 1, "one named part");
        assert_eq!(parts[0].name, "Point");
        assert!(parts[0].listing.code.join("\n").contains("struct User"));
    }

    #[test]
    fn a_nested_part_does_not_outrank_the_deliverable() {
        // A document with a functions section and a web-server section. A
        // request nesting `... a web server that creates a function ...` wants
        // the server: the `creates a function` clause is a definition (a part),
        // so only `web server` is a construction candidate. This holds whether
        // the function is named or unnamed — no artifact-kind list.
        let pages = vec![Page {
            number: 1,
            text: "3.3. Functions\nFilename: funcs.rs\n\nfn another_function() {\nprintln!(\"Another function.\");\n}\n\n20.1. Building a Web Server\nFilename: server.rs\n\nuse std::net::TcpListener;\nfn main() {\nlet listener = TcpListener::bind(\"127.0.0.1:8787\").unwrap();\n}\n".to_string(),
        }];
        let corpus = listings(&pages);
        for request in [
            "make a hello world output program in Rust that make a web server that creates a function called bob()",
            "make a hello world output program in Rust that make a web server that creates a function that returns 'hi'",
        ] {
            let tokens = choose_artifact(&artifact_phrases(request)).expect("a deliverable");
            let chosen = scan(&corpus, &tokens, |_| true, true).expect("a listing");
            assert!(
                chosen.code.join("\n").contains("TcpListener::bind"),
                "{request}: {chosen:?}"
            );
        }
    }

    #[test]
    fn a_returns_clause_yields_the_quoted_output() {
        let (program, output) = split_output_clause(
            "make a web server program in Bun that returns 'hello cats!' in an html page",
        );
        assert_eq!(output.as_deref(), Some("hello cats!"));
        assert!(program.contains("web server program"), "{program}");
    }

    #[test]
    fn a_command_path_yields_its_basename() {
        assert_eq!(
            file_from_command("go run src/gopl.io/ch1/server1/main.go &").as_deref(),
            Some("main.go")
        );
        assert_eq!(
            file_from_command("bun index.js").as_deref(),
            Some("index.js")
        );
        assert_eq!(file_from_command("./helloworld"), None);
    }

    #[test]
    fn section_numbers_and_dotted_identifiers_are_not_filenames() {
        assert!(!is_path_token("2.2.4"));
        assert!(!is_path_token("io.Writer"));
        assert!(!is_path_token("\"net/http\""));
        assert!(!is_path_token("http://example.com/x.html"));
        assert!(is_path_token("main.go"));
        assert!(is_path_token("index.ts"));
        assert!(is_path_token("gopl.io/ch1/helloworld"));
    }

    #[test]
    fn artifact_phrases_lists_each_construction() {
        let phrases =
            artifact_phrases("make a hello world output program in Rust that makes a web server");
        let texts: Vec<&str> = phrases.iter().map(|(_, phrase)| phrase.as_str()).collect();
        assert!(texts.contains(&"hello world output program"), "{texts:?}");
        assert!(texts.contains(&"web server"), "{texts:?}");
        let single = artifact_phrases("make a hello world program in Bun");
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].1, "hello world program");
    }

    #[test]
    fn a_section_heading_is_numbered() {
        assert!(section_heading("1.1. Hello, World"));
        assert!(section_heading(
            "20.1. Building a Single-Threaded Web Server"
        ));
        assert!(section_heading("2.2.4 Running a Bun HTTP Server"));
        assert!(!section_heading("fmt.Println(\"hi\")"));
        assert!(!section_heading("package main"));
    }

    #[test]
    fn output_text_is_not_an_endpoint_or_format() {
        assert!(is_output_text("Hello, world!"));
        assert!(is_output_text("hello"));
        assert!(is_output_text("Connection established!"));
        assert!(!is_output_text("127.0.0.1:7878"));
        assert!(!is_output_text("http://localhost:3000"));
        assert!(!is_output_text("{}"));
    }

    #[test]
    fn the_format_clause_is_the_article_phrase_not_the_domain() {
        assert_eq!(
            format_clause("returns 'hello' in an html page").as_deref(),
            Some("html page")
        );
        assert_eq!(
            format_clause("make a web server in Rust that returns 'hello cats!' in an html page")
                .as_deref(),
            Some("html page")
        );
        // `in Rust` names the book, not a format.
        assert_eq!(format_clause("make a web server program in Rust"), None);
        assert_eq!(format_clause("returns 'hello'"), None);
    }

    #[test]
    fn a_compound_request_finds_the_web_server_and_keeps_the_endpoint() {
        let pages = vec![
            Page {
                number: 1,
                text: "1.1. Hello, World\nFilename: main.rs\n\nfn main() {\nprintln!(\"Hello, world!\");\n}\n$ rustc main.rs\n$ ./main\n".to_string(),
            },
            Page {
                number: 2,
                text: "20.1. Building a Single-Threaded Web Server\nFilename: src/main.rs\n\nuse std::net::TcpListener;\nfn main() {\nlet listener = TcpListener::bind(\"127.0.0.1:7878\").unwrap();\nfor stream in listener.incoming() {\nprintln!(\"Connection established!\");\n}\n}\n$ cargo run\n".to_string(),
            },
        ];
        let root = PathBuf::from("/tmp/rheo-heading-test");
        let help = |_: &str, _: &str| None;

        // A plain web server request targets the section titled "Web Server",
        // not the hello-world, and keeps the endpoint intact.
        let steps =
            plan("make a web server program in Rust", &root, &pages, &help).expect("web server");
        let command = &steps[0].command;
        assert!(
            command.contains("TcpListener::bind(\"127.0.0.1:7878\")"),
            "{command}"
        );

        // The compound request keeps the endpoint and substitutes the output
        // line, not the bind address.
        let steps = plan(
            "make a hello world output program in Rust that makes a web server that returns 'hello cats!' in an html page",
            &root,
            &pages,
            &help,
        )
        .expect("compound");
        let command = &steps[0].command;
        assert!(command.contains("127.0.0.1:7878"), "{command}");
        assert!(command.contains("println!(\"hello cats!\")"), "{command}");
    }

    #[test]
    fn a_format_clause_composes_the_template_with_the_program() {
        // Mirrors the Rust book's web-server chapter: an echo server, a markup
        // template (`hello.html`), and the server that reads it.
        let pages = vec![Page {
            number: 1,
            text: "20.1. Building a Single-Threaded Web Server\n\
                   Filename: src/main.rs\n\n\
                   use std::net::TcpListener;\n\
                   fn main() {\n\
                   let listener = TcpListener::bind(\"127.0.0.1:7878\").unwrap();\n\
                   for stream in listener.incoming() {\n\
                   println!(\"Connection established!\");\n\
                   }\n\
                   }\n\
                   $ cargo run\n\n\
                   Filename: hello.html\n\n\
                   <!DOCTYPE html>\n\
                   <html lang=\"en\">\n\
                   <head>\n\
                   <title>Hello!</title>\n\
                   </head>\n\
                   <body>\n\
                   <h1>Hello!</h1>\n\
                   <p>Hi from Rust</p>\n\
                   </body>\n\
                   </html>\n\n\
                   Filename: src/main.rs\n\n\
                   use std::fs;\n\
                   fn handle_connection(mut stream: std::net::TcpStream) {\n\
                   let contents = fs::read_to_string(\"hello.html\").unwrap();\n\
                   let length = contents.len();\n\
                   let response = format!(\"HTTP/1.1 200 OK\\r\\nContent-Length: {length}\\r\\n\\r\\n{contents}\");\n\
                   }\n"
                .to_string(),
        }];
        let root = PathBuf::from("/tmp/rheo-format-test");
        let help = |_: &str, _: &str| None;
        let steps = plan(
            "make a web server program in Rust that returns 'hello cats!' in an html page",
            &root,
            &pages,
            &help,
        )
        .expect("composed");

        // Two artifacts: the server (which reads the template) and the template
        // itself (whose text nodes now carry the requested content).
        assert_eq!(steps.len(), 2, "{steps:?}");
        assert!(steps[0].command.contains("src/main.rs"), "{steps:?}");
        assert!(
            steps[0].command.contains("read_to_string(\"hello.html\")"),
            "{}",
            steps[0].command
        );
        assert!(steps[1].command.contains("hello.html"), "{steps:?}");
        assert!(
            steps[1].command.contains("<p>hello cats!</p>"),
            "{}",
            steps[1].command
        );
        assert!(
            steps[1].command.contains("<title>hello cats!</title>"),
            "{}",
            steps[1].command
        );
    }

    #[test]
    fn a_fragment_folds_over_its_base_with_the_merge_oracle() {
        // A base (complete) and a patch (`--snip-`, no `main`). The prompt
        // resolves the patch; the injected structure oracle folds them, so the
        // planned program carries the base's entry point.
        let pages = vec![Page {
            number: 1,
            text: "20.1. Building a Web Server\n\
                   Filename: src/main.rs\n\n\
                   use std::net::TcpListener;\n\
                   fn main() {\n\
                   let listener = TcpListener::bind(\"127.0.0.1:7878\").unwrap();\n\
                   }\n\n\
                   Filename: hello.html\n\n\
                   <!DOCTYPE html>\n\
                   <h1>Hello!</h1>\n\n\
                   Filename: src/main.rs\n\n\
                   use std::fs;\n\
                   // --snip-fn handle_connection(mut stream: std::net::TcpStream) {\n\
                   let contents = fs::read_to_string(\"hello.html\").unwrap();\n\
                   }\n"
            .to_string(),
        }];
        let root = PathBuf::from("/tmp/rheo-merge-test");
        let help = |_: &str, _: &str| None;
        let merge = |file: &str, base: &str, patch: &str| -> Option<String> {
            assert_eq!(file, "src/main.rs");
            Some(format!("// folded\n{base}\n{patch}"))
        };
        let steps = plan_with(
            "make a web server program in Rust that returns 'hello cats!' in an html page",
            &root,
            &pages,
            &help,
            &Oracles {
                merge: &merge,
                bind: &|_, _, _, _| None,
            },
        )
        .expect("plan");
        let command = steps
            .iter()
            .find(|step| step.command.contains("src/main.rs"))
            .map(|step| &step.command)
            .expect("program step");
        assert!(command.contains("fn main()"), "{command}");
        assert!(
            command.contains("read_to_string(\"hello.html\")"),
            "{command}"
        );
    }

    #[test]
    fn a_named_part_is_bound_into_the_program() {
        // A web-server section (base + patch + template) and a functions
        // section. The request names a function; the bind oracle renames the
        // book's function to `bob`, and the plan appends it to the program.
        let pages = vec![
            Page {
                number: 1,
                text: "20.1. Building a Web Server\n\
                       Filename: src/main.rs\n\n\
                       use std::net::TcpListener;\n\
                       fn main() {\n\
                       let listener = TcpListener::bind(\"127.0.0.1:7878\").unwrap();\n\
                       }\n\n\
                       Filename: hello.html\n\n\
                       <!DOCTYPE html>\n\
                       <h1>Hello!</h1>\n\n\
                       Filename: src/main.rs\n\n\
                       use std::fs;\n\
                       // --snip-fn handle_connection(mut stream: std::net::TcpStream) {\n\
                       let contents = fs::read_to_string(\"hello.html\").unwrap();\n\
                       }\n"
                .to_string(),
            },
            Page {
                number: 2,
                text: "3.3. Functions\n\
                       Filename: src/main.rs\n\n\
                       fn another_function() {\n\
                       println!(\"Another function.\");\n\
                       }\n"
                .to_string(),
            },
        ];
        let root = PathBuf::from("/tmp/rheo-bind-test");
        let help = |_: &str, _: &str| None;
        let merge = |_: &str, base: &str, patch: &str| -> Option<String> {
            Some(format!("{base}\n{patch}"))
        };
        let bind = |_: &str, _: &str, _: &[String], name: &str| -> Option<String> {
            Some(format!("fn {name}() {{\nprintln!(\"bound\");\n}}"))
        };
        let steps = plan_with(
            "make a web server program in Rust that creates a function called bob() that returns 'hello cats!' in an html page",
            &root,
            &pages,
            &help,
            &Oracles {
                merge: &merge,
                bind: &bind,
            },
        )
        .expect("plan");
        let command = steps
            .iter()
            .find(|step| step.command.contains("src/main.rs"))
            .map(|step| &step.command)
            .expect("program step");
        assert!(command.contains("fn bob()"), "{command}");
        assert!(command.contains("println!(\"hello cats!\")"), "{command}");
    }

    #[test]
    fn a_learned_output_call_takes_literal_content() {
        let code = vec!["fmt.Println(s)".to_string()];
        let names = std::collections::BTreeSet::from(["fmt.Println".to_string()]);
        let result = substitute_content_with(&code, Some("hi"), &names);
        assert_eq!(result, vec!["fmt.Println(\"hi\")".to_string()]);
    }

    #[test]
    fn an_unlabelled_markup_block_spans_a_page_break() {
        let pages = vec![
            Page {
                number: 75,
                text: "3.5. Building a Form\n<form>\n<p><label>Search <input type=\"search\" name=\"query\"></label></p>\n53\n".to_string(),
            },
            Page {
                number: 76,
                text: "Figure 3-1. A blank search field.\n<p><button type=\"submit\">Submit</button></p>\n</form>\n".to_string(),
            },
        ];
        let existing = listings(&pages);
        let regions = markup_regions(&pages, &existing);
        let form = regions
            .iter()
            .find(|listing| listing.example.code.join("\n").contains("<form>"))
            .expect("form region");
        let code = form.example.code.join("\n");
        assert!(code.contains("</form>"), "{code}");
        assert!(!code.contains("Figure"), "{code}");
        assert!(!form.example.named);
    }

    #[test]
    fn an_imported_package_precedes_the_program() {
        // A manifest (Cargo.toml) and a program that imports its package. The
        // dependency declaration is hoisted before the program write.
        let pages = vec![Page {
            number: 1,
            text: "2.1. Guessing Game\n\
                   Filename: Cargo.toml\n\n\
                   [dependencies]\n\
                   rand = \"0.8.5\"\n\n\
                   Filename: src/main.rs\n\n\
                   // Guessing game\n\
                   use rand::Rng;\n\
                   fn main() {\n\
                   let secret = rand::thread_rng().gen_range(1..=100);\n\
                   println!(\"{secret}\");\n\
                   }\n"
            .to_string(),
        }];
        let root = PathBuf::from("/tmp/rheo-import-test");
        let help = |_: &str, _: &str| None;
        let steps =
            plan("make a guessing game program in Rust", &root, &pages, &help).expect("plan");
        let toml = steps
            .iter()
            .position(|step| step.command.contains("Cargo.toml"))
            .expect("manifest step");
        let program = steps
            .iter()
            .position(|step| step.command.contains("src/main.rs"))
            .expect("program step");
        assert!(
            toml < program,
            "dependency must precede the program: {steps:?}"
        );
        assert!(
            steps[toml].command.contains("rand = \"0.8.5\""),
            "{}",
            steps[toml].command
        );
    }

    #[test]
    fn a_project_request_is_not_an_unrelated_listing() {
        let root = PathBuf::from("/tmp/rheo-action-plan-test");
        let error = plan(
            "create a new rust project that prints hello",
            &root,
            &[],
            &|_, _| None,
        )
        .expect_err("project scaffolding is not supported");
        assert!(error.contains("project scaffolding"), "{error}");
    }

    #[test]
    fn imported_packages_are_read_from_the_code() {
        let code = vec![
            "use rand::Rng;".to_string(),
            "import \"fmt\"".to_string(),
            "const chalk = require(\"chalk\");".to_string(),
        ];
        assert_eq!(
            imported_packages(&code),
            vec!["rand".to_string(), "fmt".to_string(), "chalk".to_string()]
        );
    }

    fn temp_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "rheo-bash-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&root).expect("root");
        root
    }

    #[test]
    fn the_public_planner_compiles_one_clause() {
        let root = PathBuf::from("/tmp/rheo-clause-test");
        let mut planner = Planner::new(&root);
        let steps = planner
            .clause(
                "create a file named notes.txt with the text \"ok\"",
                &root,
                &[],
                &|_, _| None,
            )
            .expect("clause");
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].command, "printf '%s\\n' 'ok' > notes.txt");
    }

    #[test]
    fn execute_with_no_steps_is_a_green_empty_run() {
        let root = PathBuf::from("/tmp/rheo-execute-test");
        let execution = execute(&root, &[]).expect("execute");
        assert_eq!(execution.exit, 0);
        assert!(execution.verified);
        assert!(execution.stdout.is_empty());
        assert!(execution.stderr.is_empty());
        assert!(execution.checks.is_empty());
    }

    #[test]
    fn run_step_observes_exit_and_file_checks() {
        let root = temp_root("run-step");
        let mut executor = Executor::with_policy(&root, SandboxPolicy::None);
        let step = Step {
            command: "printf 'hi' > out.txt".to_string(),
            basis: None,
            checks: vec![Check::FileContains {
                path: PathBuf::from("out.txt"),
                text: Some("hi".to_string()),
            }],
        };
        executor.run_step(&root, &step).expect("step");
        assert_eq!(executor.exit, 0);
        assert!(executor.verified);
        assert!(executor.checks[0].ok);
        let execution = executor.into_execution();
        assert!(execution.verified);
        assert_eq!(execution.checks.len(), 1);

        let mut failing = Executor::with_policy(&root, SandboxPolicy::None);
        failing
            .run_step(
                &root,
                &Step {
                    command: "false".to_string(),
                    basis: None,
                    checks: Vec::new(),
                },
            )
            .expect("step");
        assert_ne!(failing.exit, 0);
        assert!(!failing.verified);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn compact_quote_collapses_whitespace_and_truncates() {
        assert_eq!(compact_quote("  one \n two\tthree "), "one two three");
        let long = "word ".repeat(30);
        let compact = compact_quote(&long);
        assert_eq!(compact.chars().count(), 78);
        assert!(compact.ends_with('…'));
    }

    #[test]
    fn recognizes_bash_clauses_and_paths() {
        assert!(recognizes("list files in the folder"));
        assert!(recognizes("run printf hello"));
        assert!(!recognizes("sing a song"));
        // A how-to question asks the book; it is not an action request.
        assert!(!recognizes("how do I list files in bash?"));
        assert!(!recognizes_clause("list files in bash"));
        assert!(recognizes_clause("list files in this directory"));
        assert!(command_on_path("sh"));
        assert!(!command_on_path("rheo-no-such-command-9f3a"));
    }

    #[test]
    fn starts_action_reads_the_first_word() {
        assert!(starts_action("create a file"));
        assert!(starts_action("  Move it"));
        assert!(!starts_action("banana"));
    }

    #[test]
    fn require_sandbox_refuses_a_missing_binary() {
        assert!(require_sandbox(SandboxPolicy::None).is_ok());
        if bwrap_binary().is_some() {
            assert!(require_sandbox(SandboxPolicy::Bwrap).is_ok());
        } else {
            assert!(require_sandbox(SandboxPolicy::Bwrap).is_err());
        }
    }

    #[test]
    fn title_headings_scope_unnumbered_rust_server_listings() {
        let root = PathBuf::from("/tmp/rheo-title-heading-test");
        let pages = vec![Page {
            number: 1,
            text: "Building a Single-Threaded Web Server\n\nListening to the TCP Connection\nFilename: src/main.rs\n\nuse std::net::TcpListener;\nfn main() {\nlet listener = TcpListener::bind(\"127.0.0.1:7878\").unwrap();\n}\n".to_string(),
        }];
        let steps = plan("make a web server in Rust", &root, &pages, &|_, _| None).expect("plan");
        let command = &steps[0].command;
        assert!(command.contains("cat > src/main.rs"), "{command}");
        assert!(command.contains("TcpListener"), "{command}");
    }

    #[test]
    fn inflected_behavior_selects_the_serve_listing() {
        let root = PathBuf::from("/tmp/rheo-behavior-test");
        let pages = vec![Page {
            number: 1,
            text: "Create a new file named index.js:\ntouch index.js\n\nconsole.log(\"Hello, Bun!\");\n\nCreate a new file named server.js:\ntouch server.js\n\nconst server = Bun.serve({\nport: 3000,\nfetch(req) {\nreturn new Response(\"Hello from Bun\");\n},\n});\n$ bun server.js\n\n".to_string(),
        }];
        let steps = plan(
            "make a program in Bun that serves JSON",
            &root,
            &pages,
            &|_, _| None,
        )
        .expect("plan");
        let command = &steps[0].command;
        assert!(command.contains("cat > server.js"), "{command}");
        assert!(command.contains("Bun.serve"), "{command}");
    }

    #[test]
    fn markup_block_preserves_nested_tags_across_a_page_break() {
        let pages = vec![
            Page {
                number: 104,
                text: "<html>\n<head>\n<title>Form</title>\n</head>\n<body>\n<form>\n".to_string(),
            },
            Page {
                number: 105,
                text: "<fieldset>\n<legend>Info</legend>\n<input type=\"text\" name=\"name\">\n</fieldset>\n</form>\n</body>\n</html>\n".to_string(),
            },
        ];
        let existing = listings(&pages);
        let regions = markup_regions(&pages, &existing);
        let wrapper = regions
            .iter()
            .find(|listing| listing.example.code.join("\n").contains("<html>"))
            .expect("html region");
        let code = wrapper.example.code.join("\n");
        assert!(code.contains("</form>"), "{code}");
        assert!(code.contains("</html>"), "{code}");
    }

    #[test]
    fn unlabelled_json_server_snippet_is_attested() {
        let root = PathBuf::from("/tmp/rheo-json-snippet-test");
        let pages = vec![Page {
            number: 1,
            text: "Create a new file named index.js:\ntouch index.js\n\nconst server = Bun.serve({\nport: 3000,\nfetch(req) {\nreturn new Response(\"Hello from Bun\");\n},\n});\n$ bun server.js\n\nHere is an example of sending a JSON response:\nBun.serve({\nfetch(request) {\nreturn new Response(\nJSON.stringify({ message: \"Welcome\" }),\n{ headers: { \"Content-Type\": \"application/json\" } }\n);\n},\nport: 3000,\n});\n".to_string(),
        }];
        let steps = plan(
            "make a program in Bun that serves JSON",
            &root,
            &pages,
            &|_, _| None,
        )
        .expect("plan");
        let command = &steps[0].command;
        assert!(command.contains("JSON.stringify"), "{command}");
        assert!(command.contains("application/json"), "{command}");
        assert!(!command.contains("cat > index.js"), "{command}");
        assert!(command.contains("Bun.serve"), "{command}");

        let steps = plan(
            "make a program in Bun that uses Bun.serve to return JSON",
            &root,
            &pages,
            &|_, _| None,
        )
        .expect("plan");
        let command = &steps[0].command;
        assert!(command.contains("JSON.stringify"), "{command}");
        assert!(command.contains("application/json"), "{command}");
        assert!(
            command.contains("JSON.stringify({ message: \"JSON\" })"),
            "{command}"
        );
    }

    #[test]
    fn clipped_markup_attribute_lines_are_not_emitted() {
        let root = PathBuf::from("/tmp/rheo-clipped-markup-test");
        let pages = vec![Page {
            number: 1,
            text: "Require a Form Field\n<form>\n<fieldset>\n<legend>Login</legend>\n<p><label>Name <input type=\"text\" name=\"name\" required></label></p>\n<p><label>Phone <input type=\"tel\" name=\"phone\" required pattern=\"[0-9]{\n</fieldset>\n<p><button type=\"submit\">Submit</button></p>\n</form>\n".to_string(),
        }];
        let steps = plan(
            "make an HTML page with a form that submits a name",
            &root,
            &pages,
            &|_, _| None,
        )
        .expect("plan");
        let command = &steps[0].command;
        assert!(command.contains("<form>"), "{command}");
        assert!(command.contains("</form>"), "{command}");
        assert!(!command.contains("pattern="), "{command}");
    }

    #[test]
    fn markup_object_without_an_attested_region_refuses() {
        let root = PathBuf::from("/tmp/rheo-missing-markup-test");
        let pages = vec![Page {
            number: 1,
            text: "A Page\n<html>\n<body>\n<form>\n<label>Name <input name=\"name\"></label>\n</form>\n</body>\n</html>\n".to_string(),
        }];
        let error = plan("make an HTML page with a table", &root, &pages, &|_, _| {
            None
        })
        .expect_err("no table is attested");
        assert!(error.contains("no code example"), "{error}");
    }

    #[test]
    fn attested_table_markup_is_selected() {
        let root = PathBuf::from("/tmp/rheo-table-markup-test");
        let pages = vec![Page {
            number: 1,
            text: "Tables\n<table>\n<tr>\n<td>cell</td>\n</tr>\n</table>\n".to_string(),
        }];
        let steps = plan("make an HTML page with a table", &root, &pages, &|_, _| {
            None
        })
        .expect("plan");
        let command = &steps[0].command;
        assert!(command.contains("<table>"), "{command}");
        assert!(command.contains("</table>"), "{command}");
    }

    #[test]
    fn section_intro_prose_scopes_multi_word_artifacts() {
        let root = PathBuf::from("/tmp/rheo-section-intro-test");
        let pages = vec![
            Page {
                number: 40,
                text: "2.2.4 Running a Bun HTTP Server\nBun includes a built-in HTTP server API, making it easy to build web applications without additional dependencies.\n1. Creating a Simple HTTP Server\nCreate a new file named server.js:\n".to_string(),
            },
            Page {
                number: 41,
                text: "touch server.js\nOpen the file and add the following code:\nconst server = Bun.serve({\nport: 3000,\nfetch(req) {\nreturn new Response(\"Hello from Bun HTTP server!\");\n},\n});\nconsole.log(server.port);\n$ bun server.js\n".to_string(),
            },
        ];
        let steps = plan(
            "make a web server program in Bun",
            &root,
            &pages,
            &|_, _| None,
        )
        .expect("section intro scopes the server listing");
        assert!(steps[0].command.contains("cat > server.js"), "{steps:?}");
        assert!(steps[0].command.contains("Bun.serve"), "{steps:?}");
    }
}
