//! `receipt --diff`: a read-only audit of a unified patch.
//!
//! The patch is applied in a detached worktree at the base commit, never in
//! the user's tree. The checks are the existing two-span laws over the changed
//! crates: a doc/body contract finding, an architecture contradiction or a
//! missing test, a frozen path, and a proved prose contradiction. A hunk
//! outside the declared scope is a `narrow` row; an unchecked contract is
//! `unknown`. The verdict is clean, finding, or refused.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

use serde_json::json;

use crate::diff::Patch;
use crate::receipt::{prose_contradictions, prose_wordnet};

/// One receipt row. A finding cites both sides; a narrow/unknown/refused row
/// names one side or a reason.
struct Row {
    kind: &'static str,
    left: String,
    right: String,
    detail: String,
}

struct DiffReport {
    patch: String,
    files: Vec<String>,
    rows: Vec<Row>,
}

impl DiffReport {
    fn status(&self) -> &'static str {
        if self.rows.iter().any(|row| row.kind == "refused") {
            "refused"
        } else if self.rows.iter().any(|row| row.kind == "finding") {
            "finding"
        } else {
            "clean"
        }
    }

    fn rows_of(&self, kind: &str) -> Vec<&Row> {
        self.rows.iter().filter(|row| row.kind == kind).collect()
    }
}

pub(crate) fn diff_receipt(
    patch_arg: &str,
    root_arg: Option<&str>,
    scopes: &[String],
    base: Option<&str>,
    strict: bool,
    as_json: bool,
) -> Result<ExitCode, String> {
    let patch_text = if patch_arg == "-" {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
            .map_err(|error| format!("diff: stdin: {error}"))?;
        text
    } else {
        fs::read_to_string(patch_arg).map_err(|error| format!("diff: {patch_arg}: {error}"))?
    };
    let patch = crate::diff::parse(&patch_text)?;
    let root = root_arg
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let root = git_toplevel(&root)?;
    let explicit_base = base.is_some();
    let base = base.unwrap_or("HEAD");
    if !explicit_base && dirty(&root)? {
        return Err(
            "the tree has uncommitted changes; commit them or pass `--base REV`".to_string(),
        );
    }
    let rev = git_rev(&root, base)?;
    let worktree = Worktree::new(&root, &rev, &patch_text)?;
    let files = patch.paths();
    let added: BTreeMap<String, Vec<usize>> = patch
        .files
        .iter()
        .map(|file| (file.path().to_string(), file.added_lines.clone()))
        .collect();
    let mut rows = Vec::new();

    if let Err(reason) = apply(&worktree.dir, &patch_text) {
        rows.push(Row {
            kind: "refused",
            left: String::new(),
            right: String::new(),
            detail: format!("the patch does not apply: {reason}"),
        });
        return print_report(
            &patch,
            &rev,
            scopes,
            DiffReport {
                patch: patch_arg.to_string(),
                files,
                rows,
            },
            as_json,
        );
    }

    frozen_rows(&root, &files, &mut rows);
    scope_rows(&files, scopes, strict, &mut rows);
    contract_rows(&worktree.dir, &files, &added, &mut rows);
    arch_rows(&worktree.dir, &files, &added, &mut rows);
    prose_rows(&worktree.dir, &files, &added, &mut rows);

    print_report(
        &patch,
        &rev,
        scopes,
        DiffReport {
            patch: patch_arg.to_string(),
            files,
            rows,
        },
        as_json,
    )
}

fn print_report(
    patch: &Patch,
    rev: &str,
    scopes: &[String],
    report: DiffReport,
    as_json: bool,
) -> Result<ExitCode, String> {
    let files = &report.files;
    let status = report.status();
    if as_json {
        let json_rows = |kind: &str| {
            report
                .rows_of(kind)
                .iter()
                .map(|row| {
                    json!({
                        "kind": row.kind,
                        "left": &row.left,
                        "right": &row.right,
                        "detail": &row.detail,
                    })
                })
                .collect::<Vec<_>>()
        };
        let findings = json_rows("finding");
        let narrow = json_rows("narrow");
        let unknown = json_rows("unknown");
        let refused = json_rows("refused");
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "status": status,
                "patch": report.patch,
                "base": rev,
                "files": files,
                "hunks": patch.hunks(),
                "added": patch.added(),
                "removed": patch.removed(),
                "scope": scopes,
                "findings": findings,
                "narrow": narrow,
                "unknown": unknown,
                "refused": refused,
            }))
            .map_err(|error| format!("diff: {error}"))?
        );
    } else {
        println!(
            "diff: {} ({} file{}, {} hunk{}, +{} -{})",
            report.patch,
            files.len(),
            if files.len() == 1 { "" } else { "s" },
            patch.hunks(),
            if patch.hunks() == 1 { "" } else { "s" },
            patch.added(),
            patch.removed()
        );
        println!("base: {rev}");
        println!("files: {}", files.join(", "));
        if scopes.is_empty() {
            println!("scope: all changed");
        } else {
            println!("scope: {}", scopes.join(", "));
        }
        for (kind, label) in [
            ("finding", "findings"),
            ("narrow", "narrow"),
            ("unknown", "unknown"),
            ("refused", "refused"),
        ] {
            let rows = report.rows_of(kind);
            if rows.is_empty() {
                continue;
            }
            println!("{label}: {}", rows.len());
            for row in rows {
                if row.left.is_empty() && row.right.is_empty() {
                    println!("  {}", row.detail);
                } else if row.right.is_empty() {
                    println!("  {} — {}", row.left, row.detail);
                } else {
                    println!("  {} vs {} — {}", row.left, row.right, row.detail);
                }
            }
        }
        println!("status: {status}");
    }
    Ok(match status {
        "refused" => ExitCode::from(1),
        "finding" => ExitCode::from(2),
        _ => ExitCode::SUCCESS,
    })
}

fn frozen_rows(root: &Path, files: &[String], rows: &mut Vec<Row>) {
    let Ok(Some(policy)) = crate::policy::Policy::load(root) else {
        return;
    };
    for path in files {
        if policy.is_frozen(root, &root.join(path)) {
            rows.push(Row {
                kind: "refused",
                left: path.clone(),
                right: String::new(),
                detail: "a frozen path".to_string(),
            });
        }
    }
}

fn scope_rows(files: &[String], scopes: &[String], strict: bool, rows: &mut Vec<Row>) {
    if scopes.is_empty() {
        return;
    }
    let normalize = |scope: &str| {
        scope
            .trim_start_matches("./")
            .trim_end_matches('/')
            .to_string()
    };
    let scopes: Vec<String> = scopes.iter().map(|scope| normalize(scope)).collect();
    for path in files {
        let in_scope = scopes
            .iter()
            .any(|scope| path == scope || path.starts_with(&format!("{scope}/")));
        if in_scope {
            continue;
        }
        rows.push(Row {
            kind: if strict { "refused" } else { "narrow" },
            left: path.clone(),
            right: String::new(),
            detail: if strict {
                "outside the declared scope".to_string()
            } else {
                "outside the declared scope; drop the hunk or widen `--scope`".to_string()
            },
        });
    }
}

fn contract_rows(
    worktree: &Path,
    files: &[String],
    added: &BTreeMap<String, Vec<usize>>,
    rows: &mut Vec<Row>,
) {
    let report = rheo_read::contracts::report(worktree);
    for finding in &report.findings {
        let doc = relative(&finding.doc, worktree);
        let body = relative(&finding.body, worktree);
        if !cites(&doc, files) && !cites(&body, files) {
            continue;
        }
        if !line_added(&doc, added) && !function_contains_added(&body, added, worktree) {
            continue;
        }
        rows.push(Row {
            kind: "finding",
            left: doc,
            right: body,
            detail: format!("contract `{}`", finding.law),
        });
    }
    for refusal in &report.refusals {
        let doc = relative(&refusal.doc, worktree);
        let body = relative(&refusal.body, worktree);
        if (cites(&doc, files) || cites(&body, files))
            && (line_added(&doc, added) || function_contains_added(&body, added, worktree))
        {
            rows.push(Row {
                kind: "unknown",
                left: doc,
                right: body,
                detail: format!("contract refused: {}", refusal.reason),
            });
        }
    }
}

fn arch_rows(
    worktree: &Path,
    files: &[String],
    added: &BTreeMap<String, Vec<usize>>,
    rows: &mut Vec<Row>,
) {
    for finding in crate::arch::findings(worktree) {
        let claim = relative(&finding.claim, worktree);
        let manifest = relative(&finding.manifest, worktree);
        if !cites(&claim, files) && !cites(&manifest, files) {
            continue;
        }
        if !line_added(&claim, added) && !line_added(&manifest, added) {
            continue;
        }
        rows.push(Row {
            kind: "finding",
            left: claim,
            right: manifest,
            detail: format!("architecture `{}` -> `{}`", finding.from, finding.to),
        });
    }
    for finding in crate::arch::test_findings(worktree) {
        let file = relative(&finding.file, worktree);
        if !cites(&file, files) || !function_contains_added(&file, added, worktree) {
            continue;
        }
        rows.push(Row {
            kind: "finding",
            left: relative(&finding.claim, worktree),
            right: file,
            detail: format!("`{}` has no covering test", finding.name),
        });
    }
}

/// A citation under the worktree, relative to it. `contracts` and `arch`
/// report absolute paths; the patch names relative ones.
fn relative(citation: &str, worktree: &Path) -> String {
    let prefix = format!("{}/", worktree.display());
    citation.strip_prefix(&prefix).unwrap_or(citation).to_string()
}

fn prose_rows(
    worktree: &Path,
    files: &[String],
    added: &BTreeMap<String, Vec<usize>>,
    rows: &mut Vec<Row>,
) {
    let docs: Vec<&String> = files
        .iter()
        .filter(|path| path.ends_with(".md") || path.ends_with(".txt"))
        .collect();
    if docs.is_empty() {
        return;
    }
    if docs.len() > 1 {
        rows.push(Row {
            kind: "unknown",
            left: String::new(),
            right: String::new(),
            detail: "cross-document prose is not checked in this slice".to_string(),
        });
    }
    let wordnet = match prose_wordnet() {
        Ok(wordnet) => wordnet,
        Err(reason) => {
            rows.push(Row {
                kind: "unknown",
                left: String::new(),
                right: String::new(),
                detail: format!("prose: {reason}"),
            });
            return;
        }
    };
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    for path in docs {
        let Ok(text) = fs::read_to_string(worktree.join(path)) else {
            continue;
        };
        for (left, right) in prose_contradictions(&text, &is_verb) {
            let left = re_cite(path, &left);
            let right = re_cite(path, &right);
            if !line_added(&left, added) && !line_added(&right, added) {
                continue;
            }
            rows.push(Row {
                kind: "finding",
                left,
                right,
                detail: "prose contradiction".to_string(),
            });
        }
    }
}

/// The claim pack cites `doc:line:order`; the receipt names the file.
fn re_cite(path: &str, cite: &str) -> String {
    let rest = cite.split_once(':').map(|(_, rest)| rest).unwrap_or(cite);
    format!("{path}:{rest}")
}

/// The line of a citation: `path:line` or `path:line:order`.
fn cite_line(cite: &str) -> Option<(String, usize)> {
    let parts: Vec<&str> = cite.split(':').collect();
    if parts.len() < 2 {
        return None;
    }
    let last = parts[parts.len() - 1].parse::<usize>().ok()?;
    if parts.len() >= 3
        && let Some(line) = parts[parts.len() - 2].parse::<usize>().ok()
    {
        return Some((parts[..parts.len() - 2].join(":"), line));
    }
    Some((parts[..parts.len() - 1].join(":"), last))
}

/// A citation's line is one the patch added.
fn line_added(cite: &str, added: &BTreeMap<String, Vec<usize>>) -> bool {
    let Some((path, line)) = cite_line(cite) else {
        return false;
    };
    added
        .get(&path)
        .is_some_and(|lines| lines.contains(&line))
}

/// A function contains an added line: the citation names a function (its
/// `fn` line) and the patch edits its body. A pre-existing missing test in an
/// untouched function is not the patch's finding.
fn function_contains_added(
    cite: &str,
    added: &BTreeMap<String, Vec<usize>>,
    worktree: &Path,
) -> bool {
    let Some((path, line)) = cite_line(cite) else {
        return false;
    };
    let Some(lines) = added.get(&path) else {
        return false;
    };
    let Ok(source) = fs::read_to_string(worktree.join(&path)) else {
        return false;
    };
    function_ranges(&source).iter().any(|(start, end)| {
        line >= *start && line <= *end && lines.iter().any(|added| added >= start && added <= end)
    })
}

/// The `(start, end)` line ranges of the functions in a Rust source. A
/// duplicate name uses its first slice; a missing slice is skipped.
fn function_ranges(source: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    for name in rheo_code::code_reader::function_names(
        rheo_code::code_reader::Language::Rust,
        source,
    ) {
        let Some(slice) = rheo_reason::adapter::function_slice(source, &name) else {
            continue;
        };
        let Some(at) = source.find(slice) else {
            continue;
        };
        let start = source[..at].matches('\n').count() + 1;
        let end = start + slice.lines().count().saturating_sub(1);
        ranges.push((start, end));
    }
    ranges
}

/// A citation names a changed path: `path`, `path:line`, or `path(suffix)`.
fn cites(citation: &str, files: &[String]) -> bool {
    files.iter().any(|path| {
        citation == path
            || citation.starts_with(&format!("{path}:"))
            || citation.starts_with(&format!("{path}("))
    })
}

/// A detached worktree at `rev`; removed on drop, so the user's tree is never
/// touched and a failed check leaves no worktree behind.
struct Worktree {
    root: PathBuf,
    dir: PathBuf,
}

impl Worktree {
    fn new(root: &Path, rev: &str, patch: &str) -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!(
            "rheo-diff-{}-{:016x}",
            std::process::id(),
            rheo_read::index::document_hash(patch)
        ));
        let _ = fs::remove_dir_all(&dir);
        let _ = git(root, &["worktree", "prune"]);
        let output = git(
            root,
            &[
                "worktree",
                "add",
                "--detach",
                dir.to_str().unwrap_or_default(),
                rev,
            ],
        )?;
        if !output.status.success() {
            return Err(format!(
                "worktree add: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        Ok(Self {
            root: root.to_path_buf(),
            dir,
        })
    }
}

impl Drop for Worktree {
    fn drop(&mut self) {
        let _ = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["worktree", "remove", "--force"])
            .arg(&self.dir)
            .output();
        let _ = fs::remove_dir_all(&self.dir);
        let _ = git(&self.root, &["worktree", "prune"]);
    }
}

fn git(root: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|error| format!("git {}: {error}", args.join(" ")))
}

fn git_toplevel(root: &Path) -> Result<PathBuf, String> {
    let output = git(root, &["rev-parse", "--show-toplevel"])?;
    if !output.status.success() {
        return Err(format!(
            "{} is not a git repository: {}",
            root.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(PathBuf::from(path))
}

fn git_rev(root: &Path, base: &str) -> Result<String, String> {
    let output = git(root, &["rev-parse", "--verify", base])?;
    if !output.status.success() {
        return Err(format!(
            "base `{base}`: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn dirty(root: &Path) -> Result<bool, String> {
    let output = git(root, &["status", "--porcelain", "--untracked-files=no"])?;
    if !output.status.success() {
        return Err(format!(
            "git status: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(!String::from_utf8_lossy(&output.stdout).trim().is_empty())
}

/// `git apply --check` then `git apply`; the context is the oracle, not this
/// crate's parser. A failure is the patch's own refusal.
fn apply(worktree: &Path, patch: &str) -> Result<(), String> {
    for check in [true, false] {
        let mut command = Command::new("git");
        command.arg("-C").arg(worktree).arg("apply");
        if check {
            command.arg("--check");
        }
        command
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = command
            .spawn()
            .map_err(|error| format!("git apply: {error}"))?;
        if let Some(stdin) = child.stdin.as_mut() {
            stdin
                .write_all(patch.as_bytes())
                .map_err(|error| format!("git apply: {error}"))?;
        }
        drop(child.stdin.take());
        let output = child
            .wait_with_output()
            .map_err(|error| format!("git apply: {error}"))?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
    }
    Ok(())
}
