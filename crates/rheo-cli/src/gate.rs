//! `rheo gate`: the read-only witnessed-change check on the working diff.
//!
//! It is the commit-time trigger for the same engine as `heal --diff --check`:
//! take `git diff HEAD` (or a patch), run the covering suite, revert the
//! changed production functions in a throwaway worktree, and report
//! `witnessed`, `weak`, `compile`, or `partial`. It never writes.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

pub(crate) fn gate_command(args: &[String]) -> Result<ExitCode, String> {
    let mut root = PathBuf::from(".");
    let mut base: Option<String> = None;
    let mut suite: Option<String> = None;
    let mut diff: Option<String> = None;
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--root" => {
                index += 1;
                root = PathBuf::from(
                    args.get(index)
                        .ok_or("gate: `--root` needs a directory")?,
                );
            }
            "--base" => {
                index += 1;
                base = Some(
                    args.get(index)
                        .ok_or("gate: `--base` needs a revision")?
                        .clone(),
                );
            }
            "--test" => {
                index += 1;
                suite = Some(
                    args.get(index)
                        .ok_or("gate: `--test` needs a command")?
                        .clone(),
                );
            }
            "--diff" => {
                index += 1;
                diff = Some(
                    args.get(index)
                        .ok_or("gate: `--diff` needs a patch or `-`")?
                        .clone(),
                );
            }
            "--json" => json = true,
            "--help" | "-h" => {
                println!(
                    "usage: rheo gate [--root DIR] [--base REV] [--test CMD] [--diff PATCH|-] [--json]"
                );
                println!("  read-only: run the suite, revert the production, report witnessed/weak/compile");
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(format!("gate: unexpected `{other}`")),
        }
        index += 1;
    }
    let root = crate::worktree::git_toplevel(&root)?;
    // The working diff is against HEAD; the base lets the gate read a dirty
    // tree without refusing it.
    let base = base.or_else(|| Some("HEAD".to_string()));
    let patch = match diff.as_deref() {
        Some("-") => {
            let mut text = String::new();
            std::io::stdin()
                .read_to_string(&mut text)
                .map_err(|error| format!("gate: stdin: {error}"))?;
            text
        }
        Some(path) => {
            std::fs::read_to_string(path).map_err(|error| format!("gate: {path}: {error}"))?
        }
        None => working_diff(&root)?,
    };
    if patch.trim().is_empty() {
        if json {
            println!("{}", serde_json::json!({"status": "clean", "reason": "no changes"}));
        } else {
            println!("gate: no changes");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let patch_path = std::env::temp_dir().join(format!(
        "rheo-gate-{}-{:016x}.patch",
        std::process::id(),
        rheo_read::index::document_hash(&patch)
    ));
    std::fs::write(&patch_path, &patch).map_err(|error| format!("gate: {error}"))?;
    let code = crate::content_gate::heal_diff(
        patch_path.to_str().unwrap_or_default(),
        Some(root.to_str().unwrap_or_default()),
        &[],
        base.as_deref(),
        false,
        None,
        false,
        json,
        suite.as_deref(),
        true,
    );
    let _ = std::fs::remove_file(&patch_path);
    code
}

/// The working diff against HEAD, staged and unstaged. Untracked files are not
/// included: `git add -N` names them. A repository with no commit falls back to
/// the index/worktree diff.
fn working_diff(root: &std::path::Path) -> Result<String, String> {
    let run = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .map_err(|error| format!("gate: git: {error}"))
    };
    let head = run(&["diff", "HEAD"])?;
    if head.status.success() {
        return Ok(String::from_utf8_lossy(&head.stdout).into_owned());
    }
    let unstaged = run(&["diff"])?;
    let staged = run(&["diff", "--cached"])?;
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&unstaged.stdout),
        String::from_utf8_lossy(&staged.stdout)
    ))
}
