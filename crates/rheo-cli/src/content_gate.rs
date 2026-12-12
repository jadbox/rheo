//! `heal FILE --content NEW [--goal CLAIM] [--write]`: the whole-file gate.
//!
//! This is the mode a model naturally produces: the new file, not a diff. The
//! extension selects the law:
//!
//! - `.json`/`.yaml` — parse, shape, re-read (the structured gate);
//! - `.md`/`.txt` — the claim pack; a new contradiction refuses with two cites;
//! - `.rs` — the goal/body check, the crate suite, and a **red-before**: the
//!   test module is kept, the production is reverted, and the suite must fail.
//!
//! The write runs in a sibling worktree; the user's tree is copied only after
//! green and red-before, with a backup and a digest receipt.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde_json::json;

use crate::worktree::{dirty, git_toplevel, Worktree};

pub(crate) fn content_heal(
    file: &str,
    content: &str,
    goal: Option<&str>,
    write: bool,
    as_json: bool,
) -> Result<ExitCode, String> {
    let extension = Path::new(file)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("");
    match extension {
        "json" | "yaml" | "yml" => crate::receipt::structured_heal(file, content, write, as_json),
        "md" | "txt" => prose_content(file, content, goal, write, as_json),
        "rs" => rust_content(file, content, goal, write, as_json),
        other => Err(format!(
            "heal: --content on .{other} has no gate; use --claim (prose), \
             --goal (code), or --content on .json/.yaml/.md/.rs"
        )),
    }
}

// ---------------------------------------------------------------- prose

fn prose_content(
    file: &str,
    content: &str,
    goal: Option<&str>,
    write: bool,
    as_json: bool,
) -> Result<ExitCode, String> {
    let before = fs::read_to_string(file).map_err(|error| format!("heal: {file}: {error}"))?;
    let wordnet = crate::receipt::prose_wordnet()?;
    let is_verb = |word: &str| wordnet.verb_forms().contains(word);
    let baseline = crate::receipt::prose_contradictions(&before, &is_verb);
    let introduced: Vec<(String, String)> = crate::receipt::prose_contradictions(content, &is_verb)
        .into_iter()
        .filter(|pair| !baseline.contains(pair))
        .collect();
    if !introduced.is_empty() {
        let rows: Vec<String> = introduced
            .iter()
            .map(|(left, right)| format!("  {left} vs {right}"))
            .collect();
        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "status": "refused",
                    "file": file,
                    "goal": goal,
                    "reason": "the content contradicts an attested claim",
                    "contradictions": introduced,
                }))
                .map_err(|error| format!("heal: {error}"))?
            );
        } else {
            println!("content: {file}");
            println!("status: refused");
            println!("reason: the content contradicts an attested claim");
            for row in rows {
                println!("{row}");
            }
        }
        return Ok(ExitCode::from(2));
    }
    if !write {
        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "status": "preview",
                    "file": file,
                    "goal": goal,
                    "contradictions": 0,
                }))
                .map_err(|error| format!("heal: {error}"))?
            );
        } else {
            println!("content: {file}");
            println!("contradictions: none introduced");
            println!("status: preview");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let root = git_toplevel(Path::new(file).parent().unwrap_or(Path::new(".")))?;
    let backup = backup(&root, file, &before, content)?;
    fs::write(file, content).map_err(|error| format!("heal: write {file}: {error}"))?;
    let written = fs::read_to_string(file).map_err(|error| format!("heal: {file}: {error}"))?;
    let regressions: Vec<(String, String)> = crate::receipt::prose_contradictions(&written, &is_verb)
        .into_iter()
        .filter(|pair| !baseline.contains(pair))
        .collect();
    if !regressions.is_empty() {
        fs::write(file, &before).map_err(|error| format!("heal: restore {file}: {error}"))?;
        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "status": "restored",
                    "file": file,
                    "goal": goal,
                    "reason": "the written document regressed; restored",
                    "contradictions": regressions,
                    "backup": backup.display().to_string(),
                }))
                .map_err(|error| format!("heal: {error}"))?
            );
        } else {
            println!("content: {file}");
            println!("status: restored");
            println!("reason: the written document regressed; restored");
        }
        return Ok(ExitCode::from(1));
    }
    let receipt = crate::receipt::write_heal_receipt(
        &root,
        json!({
            "semantics": "content/v1",
            "file": file,
            "goal": goal,
            "kind": "prose",
            "before": digest(&before),
            "after": digest(&written),
            "backup": backup.display().to_string(),
            "contradictions": 0,
        }),
    )?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "status": "written",
                "file": file,
                "goal": goal,
                "contradictions": 0,
                "backup": backup.display().to_string(),
                "receipt": receipt,
            }))
            .map_err(|error| format!("heal: {error}"))?
        );
    } else {
        println!("content: {file}");
        println!("status: written (re-read: no contradiction)");
        println!("backup: {}", backup.display());
        println!("receipt: {receipt}");
    }
    Ok(ExitCode::SUCCESS)
}

// ---------------------------------------------------------------- rust

fn rust_content(
    file: &str,
    content: &str,
    goal: Option<&str>,
    write: bool,
    as_json: bool,
) -> Result<ExitCode, String> {
    let before = fs::read_to_string(file).map_err(|error| format!("heal: {file}: {error}"))?;
    if before == content {
        return refused(file, goal, "the content is unchanged", as_json);
    }
    let changed = changed_functions(&before, content);
    let tests_changed = test_module(&before) != test_module(content);
    if changed.is_empty() {
        if !tests_changed {
            return refused(file, goal, "no function or test changed", as_json);
        }
        return coverage_content(file, content, &before, goal, write, as_json);
    }
    let name = match choose_function(&changed, goal) {
        Some(name) => name,
        None => {
            let names = changed.join(", ");
            let detail = format!(
                "the content changes {} functions ({names}); name one as the goal subject (or backtick it)",
                changed.len()
            );
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "status": "clarify",
                        "file": file,
                        "goal": goal,
                        "functions": changed,
                        "reason": detail,
                    }))
                    .map_err(|error| format!("heal: {error}"))?
                );
            } else {
                println!("content: {file}");
                println!("status: clarify");
                println!("functions: {names}");
                println!("reason: {detail}");
            }
            return Ok(ExitCode::from(1));
        }
    };
    let Some(goal) = goal else {
        return Err("heal: --content on a code file needs --goal".to_string());
    };
    let check = crate::receipt::goal_check(file, content, &name, goal);
    let goal_status = check.status();
    // A goal that contradicts the doc is refused; a goal the reader cannot
    // match to the body (a quote) is `unknown`, and the suite is the witness.
    if goal_status == "contradicted" {
        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "status": "refused",
                    "file": file,
                    "function": name,
                    "goal": goal,
                    "goal_check": check.to_json(),
                    "reason": check.summary(),
                }))
                .map_err(|error| format!("heal: {error}"))?
            );
        } else {
            println!("content: {file}");
            println!("function: {name}");
            println!("goal: {}", check.summary());
            println!("status: refused");
        }
        return Ok(ExitCode::from(2));
    }
    let ledger = |name: &str| {
        changed
            .iter()
            .map(|function| {
                if function == name {
                    format!("{function} (goal)")
                } else {
                    format!("{function} (unchecked)")
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let ledger_json = |name: &str| {
        changed
            .iter()
            .map(|function| {
                json!({
                    "name": function,
                    "role": if function == name { "goal" } else { "unchecked" },
                })
            })
            .collect::<Vec<_>>()
    };
    let root = git_toplevel(Path::new(file).parent().unwrap_or(Path::new(".")))?;
    let relative = Path::new(file)
        .canonicalize()
        .ok()
        .and_then(|path| path.strip_prefix(&root).ok().map(Path::to_path_buf))
        .ok_or_else(|| format!("heal: {file} is not under {}", root.display()))?;
    let test = test_command(&root, Path::new(file))?;
    let before_function = rheo_reason::adapter::function_slice(&before, &name).unwrap_or("");
    let after_function = rheo_reason::adapter::function_slice(content, &name).unwrap_or("");
    let diff = rheo_host::docdrift::unified_diff(
        Path::new(&format!("{}:{name}", relative.display())),
        before_function,
        after_function,
    );
    let before_tests = test_module(&before);
    let after_tests = test_module(content);
    let test_diff = (before_tests != after_tests).then(|| {
        rheo_host::docdrift::unified_diff(
            Path::new(&format!("{}:tests", relative.display())),
            before_tests,
            after_tests,
        )
    });
    if !write {
        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "status": "preview",
                    "file": file,
                    "function": name,
                    "goal": goal,
                    "goal_status": goal_status,
                    "goal_check": check.to_json(),
                    "functions": ledger_json(&name),
                    "test": test,
                    "red": red_content(&before, content).is_some(),
                    "diff": diff,
                    "test_diff": test_diff,
                }))
                .map_err(|error| format!("heal: {error}"))?
            );
        } else {
            println!("content: {file}");
            println!("function: {name}");
            println!("functions: {}", ledger(&name));
            println!(
                "goal: {}",
                match goal_status {
                    "proved" => "proved".to_string(),
                    "documented" => {
                        "documented (the doc states it; the suite is the witness)".to_string()
                    }
                    _ => "unread (the suite is the witness)".to_string(),
                }
            );
            println!("test: {test}");
            println!(
                "red-before: {}",
                if red_content(&before, content).is_some() {
                    if rheo_reason::adapter::function_slice(&before, &name).is_some() {
                        "planned (assert required: the function exists; the test module is kept, the production is reverted)"
                    } else {
                        "planned (compile-red is a new surface; the test module is kept, the production is reverted)"
                    }
                } else {
                    "none (no test module at the end; a write would refuse)"
                }
            );
            print!("{diff}");
            if let Some(tests) = &test_diff {
                print!("{tests}");
            }
            println!("status: preview (run with --write to execute the oracle)");
        }
        return Ok(ExitCode::SUCCESS);
    }
    if dirty(&root)? {
        return Err("heal: the tree has uncommitted changes; commit first".to_string());
    }
    let worktree = Worktree::new(&root, "HEAD", "proposal", content)?;
    link_local_inputs(&root, worktree.dir());
    write_at(worktree.dir(), &relative, content)?;
    let (green, output) = run_suite(worktree.dir(), &test, &root)?;
    if !green {
        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "status": "refused",
                    "file": file,
                    "function": name,
                    "goal": goal,
                    "reason": "the suite failed on the content",
                    "test": test,
                    "stderr": output,
                }))
                .map_err(|error| format!("heal: {error}"))?
            );
        } else {
            println!("content: {file}");
            println!("status: refused (the suite failed on the content)");
            println!("{output}");
        }
        return Ok(ExitCode::from(1));
    }
    let Some(red) = red_content(&before, content) else {
        return refused(
            file,
            Some(goal),
            "no test module at the end; the suite is green but the change is not witnessed",
            as_json,
        );
    };
    write_at(worktree.dir(), &relative, &red)?;
    let (red_green, red_output) = run_suite(worktree.dir(), &test, &root)?;
    if red_green {
        return refused(
            file,
            Some(goal),
            "the test passes on the reverted production (UnknownWeakOracle)",
            as_json,
        );
    }
    let red = if red_output.contains("could not compile") || red_output.contains("error[E") {
        "compile"
    } else {
        "assert"
    };
    let existed = rheo_reason::adapter::function_slice(&before, &name).is_some();
    if existed && red == "compile" {
        return refused(
            file,
            Some(goal),
            "the test did not compile against the reverted production; an existing function needs an assert-red (a compile-red is a new surface)",
            as_json,
        );
    }
    let backup = backup(&root, file, &before, content)?;
    fs::write(file, content).map_err(|error| format!("heal: write {file}: {error}"))?;
    let written = fs::read_to_string(file).map_err(|error| format!("heal: {file}: {error}"))?;
    if written != content {
        fs::write(file, &before).map_err(|error| format!("heal: restore {file}: {error}"))?;
        return Err("heal: the written content differs from the proposal; restored".to_string());
    }
    let receipt = crate::receipt::write_heal_receipt(
        &root,
        json!({
            "semantics": "content/v1",
            "file": file,
            "function": name,
            "goal": goal,
            "kind": "rust",
            "before": digest(&before),
            "after": digest(&written),
            "test": test,
            "functions": ledger_json(&name),
            "red": red,
            "red_new_surface": !existed && red == "compile",
            "red_stderr": red_output.lines().rev().take(20).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n"),
            "backup": backup.display().to_string(),
        }),
    )?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "status": "written",
                "file": file,
                "function": name,
                "goal": goal,
                "test": test,
                "red": "failed",
                "backup": backup.display().to_string(),
                "receipt": receipt,
            }))
            .map_err(|error| format!("heal: {error}"))?
        );
    } else {
        println!("content: {file}");
        println!("function: {name}");
        println!("functions: {}", ledger(&name));
        println!("status: written (suite green; red-before: {red})");
        println!("backup: {}", backup.display());
        println!("receipt: {receipt}");
    }
    Ok(ExitCode::SUCCESS)
}

/// A test-only edit is a **coverage** addition, not a production repair: the
/// suite must be green, but there is no production change to revert, so the
/// receipt says `coverage` and does not claim a red-before.
fn coverage_content(
    file: &str,
    content: &str,
    before: &str,
    goal: Option<&str>,
    write: bool,
    as_json: bool,
) -> Result<ExitCode, String> {
    let root = git_toplevel(Path::new(file).parent().unwrap_or(Path::new(".")))?;
    let test = test_command(&root, Path::new(file))?;
    if !write {
        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "status": "preview",
                    "file": file,
                    "goal": goal,
                    "test": test,
                    "coverage": true,
                    "red": "not applicable (test-only)",
                }))
                .map_err(|error| format!("heal: {error}"))?
            );
        } else {
            println!("content: {file}");
            println!("goal: {}", goal.unwrap_or("none"));
            println!("test: {test}");
            println!("red-before: not applicable (test-only coverage)");
            println!("status: preview (run with --write to execute the suite)");
        }
        return Ok(ExitCode::SUCCESS);
    }
    if dirty(&root)? {
        return Err("heal: the tree has uncommitted changes; commit first".to_string());
    }
    let relative = Path::new(file)
        .canonicalize()
        .ok()
        .and_then(|path| path.strip_prefix(&root).ok().map(Path::to_path_buf))
        .ok_or_else(|| format!("heal: {file} is not under {}", root.display()))?;
    let worktree = Worktree::new(&root, "HEAD", "proposal", content)?;
    link_local_inputs(&root, worktree.dir());
    write_at(worktree.dir(), &relative, content)?;
    let (green, output) = run_suite(worktree.dir(), &test, &root)?;
    if !green {
        if as_json {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "status": "refused",
                    "file": file,
                    "goal": goal,
                    "reason": "the suite failed on the test-only content",
                    "test": test,
                    "stderr": output,
                }))
                .map_err(|error| format!("heal: {error}"))?
            );
        } else {
            println!("content: {file}");
            println!("status: refused (the suite failed on the test-only content)");
            println!("{output}");
        }
        return Ok(ExitCode::from(1));
    }
    let backup = backup(&root, file, before, content)?;
    fs::write(file, content).map_err(|error| format!("heal: write {file}: {error}"))?;
    let written = fs::read_to_string(file).map_err(|error| format!("heal: {file}: {error}"))?;
    if written != content {
        fs::write(file, before).map_err(|error| format!("heal: restore {file}: {error}"))?;
        return Err("heal: the written content differs from the proposal; restored".to_string());
    }
    let receipt = crate::receipt::write_heal_receipt(
        &root,
        json!({
            "semantics": "content/v1",
            "file": file,
            "goal": goal,
            "kind": "rust",
            "coverage": true,
            "before": digest(before),
            "after": digest(&written),
            "test": test,
            "red": "not applicable (test-only)",
            "backup": backup.display().to_string(),
        }),
    )?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "status": "written",
                "file": file,
                "goal": goal,
                "test": test,
                "coverage": true,
                "red": "not applicable (test-only)",
                "backup": backup.display().to_string(),
                "receipt": receipt,
            }))
            .map_err(|error| format!("heal: {error}"))?
        );
    } else {
        println!("content: {file}");
        println!("status: written (test-only coverage; suite green)");
        println!("backup: {}", backup.display());
        println!("receipt: {receipt}");
    }
    Ok(ExitCode::SUCCESS)
}

fn test_module(source: &str) -> &str {
    source
        .find("#[cfg(test)]")
        .map(|at| &source[at..])
        .unwrap_or("")
}

fn refused(
    file: &str,
    goal: Option<&str>,
    reason: &str,
    as_json: bool,
) -> Result<ExitCode, String> {
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "status": "refused",
                "file": file,
                "goal": goal,
                "reason": reason,
            }))
            .map_err(|error| format!("heal: {error}"))?
        );
    } else {
        println!("content: {file}");
        println!("status: refused");
        println!("reason: {reason}");
    }
    Ok(ExitCode::from(1))
}

/// The production functions whose body differs between the two sources. A
/// test function (after the first `#[cfg(test)]`) is not a goal target.
fn changed_functions(before: &str, after: &str) -> Vec<String> {
    let test_at = after.find("#[cfg(test)]").unwrap_or(after.len());
    let mut changed = Vec::new();
    for name in rheo_code::code_reader::function_names(
        rheo_code::code_reader::Language::Rust,
        after,
    ) {
        let Some(after_slice) = rheo_reason::adapter::function_slice(after, &name) else {
            continue;
        };
        let at = after.find(after_slice).unwrap_or(0);
        if at >= test_at {
            continue;
        }
        if Some(after_slice) != rheo_reason::adapter::function_slice(before, &name) {
            changed.push(name);
        }
    }
    changed
}

/// One changed function is the target. Several require the goal to name one;
/// a bare goal is a clarification, not a guess.
fn choose_function(changed: &[String], goal: Option<&str>) -> Option<String> {
    if changed.len() == 1 {
        return Some(changed[0].clone());
    }
    let goal = goal?;
    let lower = goal.to_lowercase();
    let tokens: Vec<String> = lower
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect();
    // The goal's subject is the target: `step moves ...` names `step`, and
    // the object (`... not a wall`) does not steal it.
    let first = tokens.iter().find(|token| {
        !matches!(
            token.as_str(),
            "the" | "a" | "an" | "this" | "that" | "it" | "its"
        )
    });
    if let Some(first) = first
        && let Some(name) = changed.iter().find(|name| name.to_lowercase() == *first)
    {
        return Some(name.clone());
    }
    // A backticked name is explicit.
    let segments: Vec<&str> = goal.split('`').collect();
    for segment in segments.iter().skip(1).step_by(2) {
        let segment = segment.trim();
        if let Some(name) = changed.iter().find(|name| name.as_str() == segment) {
            return Some(name.clone());
        }
    }
    None
}

/// The test module at the end is kept; the production before it is reverted.
/// A test module in the middle is not split by guess.
fn red_content(before: &str, after: &str) -> Option<String> {
    let test_at = after.find("#[cfg(test)]")?;
    let after_test = &after[test_at..];
    if after_test
        .lines()
        .any(|line| line.starts_with("fn ") || line.starts_with("pub fn "))
    {
        return None;
    }
    let before_production = match before.find("#[cfg(test)]") {
        Some(at) => &before[..at],
        None => before,
    };
    Some(format!("{before_production}{after_test}"))
}

fn test_command(root: &Path, file: &Path) -> Result<String, String> {
    let crate_dir = nearest_manifest(file)?;
    let manifest =
        fs::read_to_string(crate_dir.join("Cargo.toml")).map_err(|error| error.to_string())?;
    let name = package_name(&manifest)
        .ok_or_else(|| format!("{} has no package name", crate_dir.display()))?;
    let workspace = fs::read_to_string(root.join("Cargo.toml"))
        .map(|text| text.contains("[workspace]"))
        .unwrap_or(false);
    if workspace {
        Ok(format!("cargo test -p {name}"))
    } else if crate_dir == root {
        Ok("cargo test".to_string())
    } else {
        Ok(format!(
            "cargo test --manifest-path {}",
            crate_dir.join("Cargo.toml").display()
        ))
    }
}

fn nearest_manifest(file: &Path) -> Result<PathBuf, String> {
    let mut dir = file.parent().unwrap_or(Path::new("."));
    loop {
        if dir.join("Cargo.toml").is_file() {
            return Ok(dir.to_path_buf());
        }
        dir = dir
            .parent()
            .ok_or_else(|| format!("no Cargo.toml above {}", file.display()))?;
    }
}

fn package_name(manifest: &str) -> Option<String> {
    manifest.lines().find_map(|line| {
        let line = line.trim();
        line.strip_prefix("name")
            .and_then(|rest| rest.trim_start().strip_prefix('='))
            .map(|value| value.trim().trim_matches('"').to_string())
            .filter(|name| !name.is_empty())
    })
}

fn run_suite(worktree: &Path, command: &str, real_root: &Path) -> Result<(bool, String), String> {
    let mut process = Command::new("sh");
    process.arg("-c").arg(command).current_dir(worktree);
    let target = real_root.join("target");
    if target.is_dir() {
        process.env("CARGO_TARGET_DIR", &target);
    }
    let output = process
        .output()
        .map_err(|error| format!("suite `{command}`: {error}"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok((output.status.success(), text))
}

/// A worktree has the tracked tree only. The lexicons, corpora, and local
/// papers are gitignored inputs the suite reads; link them from the real root
/// so a refusal is the change, not a missing lexicon.
fn link_local_inputs(root: &Path, worktree: &Path) {
    for name in [
        "training/lexicons",
        "corpora/text",
        "corpora/zim",
        "corpora/raw",
        "corpora/manifest.toml",
        "docs/papers",
    ] {
        let source = root.join(name);
        let target = worktree.join(name);
        if !source.exists() || target.exists() {
            continue;
        }
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = std::os::unix::fs::symlink(&source, &target);
    }
}

fn write_at(root: &Path, relative: &Path, content: &str) -> Result<(), String> {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("heal: {}: {error}", parent.display()))?;
    }
    fs::write(&path, content).map_err(|error| format!("heal: {}: {error}", path.display()))
}

fn backup(root: &Path, file: &str, before: &str, after: &str) -> Result<PathBuf, String> {
    let relative = Path::new(file)
        .canonicalize()
        .ok()
        .and_then(|path| path.strip_prefix(root).ok().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from(file));
    let dir = root
        .join(".rheo")
        .join("proposal")
        .join(format!("{:016x}", digest(after)));
    let path = dir.join(&relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("heal backup: {error}"))?;
    }
    fs::write(&path, before).map_err(|error| format!("heal backup {}: {error}", path.display()))?;
    Ok(path)
}

fn digest(text: &str) -> u64 {
    rheo_read::index::document_hash(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_only_edit_has_no_production_target() {
        let before = "pub fn f() -> i64 { 1 }\n";
        let after = "pub fn f() -> i64 { 1 }\n#[cfg(test)]\nmod tests { #[test] fn t() { assert_eq!(super::f(), 1); } }\n";
        assert!(changed_functions(before, after).is_empty());
    }

    #[test]
    fn a_body_change_is_the_production_target() {
        let before = "pub fn f() -> i64 { 1 }\n";
        let after = "pub fn f() -> i64 { 2 }\n";
        assert_eq!(changed_functions(before, after), vec!["f"]);
    }

    #[test]
    fn the_first_word_names_the_target() {
        let changed = vec!["step".to_string(), "wall".to_string()];
        assert_eq!(
            choose_function(&changed, Some("step moves the player, not a wall")),
            Some("step".to_string())
        );
        assert_eq!(
            choose_function(&changed, Some("moves the player, not a wall")),
            None
        );
    }

    #[test]
    fn a_test_module_at_the_end_is_the_red_split() {
        let before = "pub fn f() -> i64 { 1 }\n";
        let after = "pub fn f() -> i64 { 2 }\n#[cfg(test)]\nmod tests { #[test] fn t() { assert_eq!(super::f(), 2); } }\n";
        let red = red_content(before, after).expect("red");
        assert!(red.contains("pub fn f() -> i64 { 1 }"), "{red}");
        assert!(red.contains("assert_eq!(super::f(), 2)"), "{red}");
    }
}
