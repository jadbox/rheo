//! The guarded apply for an update proposal: backup, splice, test, revert.
//!
//! This is the impure boundary. The engine synthesizes and the service
//! proposes; only this step writes, runs `cargo test`, and restores the
//! original on a failure. A refactor runs the crate's tests; a change requires
//! the derived test to pass and the named old test to fail (reported as
//! superseded, not deleted).

use std::path::{Path, PathBuf};
use std::process::Command;

use rheo_reason::spec::update_request;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Same behavior: the crate's tests are the oracle; a failure reverts.
    Refactor,
    /// New behavior: the derived test must pass and `superseded` must fail.
    Change { superseded: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    pub name: String,
    pub backup: PathBuf,
    pub superseded: Vec<String>,
}

pub fn apply_update(root: &Path, file: &str, prompt: &str, mode: Mode) -> Result<Applied, String> {
    let path = root.join(file);
    if !path.starts_with(root) {
        return Err("the file is outside the workspace".to_string());
    }
    let source =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let update = update_request(prompt, &source)?;
    let (start, end) = update.range;
    if start > end || end > source.len() {
        return Err("the update range is outside the file".to_string());
    }
    // A replacement that ends with a newline before a remainder that starts
    // with one would add a blank line; the splice keeps the original spacing.
    let mut insert = update.source.clone();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    let spliced = match &mode {
        Mode::Refactor => format!("{}{}{}", &source[..start], insert, &source[end..]),
        Mode::Change { .. } => format!(
            "{}{}{}{}",
            &source[..start],
            insert,
            update.test,
            &source[end..]
        ),
    };
    // A second update must not destroy the first backup: keep a numbered
    // family so every step can be undone.
    let backup = backup_path(&path);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(&path, &spliced).map_err(|error| format!("{}: {error}", path.display()))?;
    let crate_dir = crate_root(&path)?;
    let outcome = match &mode {
        Mode::Refactor => run_test(&crate_dir, None).map(|()| Applied {
            name: update.name.clone(),
            backup: backup.clone(),
            superseded: Vec::new(),
        }),
        Mode::Change { superseded } => {
            let new_test = format!("{}_tests", update.name);
            match run_test(&crate_dir, Some(&new_test)) {
                Err(reason) => Err(reason),
                Ok(()) => match run_test(&crate_dir, Some(superseded)) {
                    Ok(()) => Err(format!(
                        "the test `{superseded}` still passes; the behavior did not change"
                    )),
                    Err(_) => Ok(Applied {
                        name: update.name.clone(),
                        backup: backup.clone(),
                        superseded: vec![superseded.clone()],
                    }),
                },
            }
        }
    };
    if outcome.is_err() {
        let _ = std::fs::copy(&backup, &path);
    }
    outcome
}

/// `lib.rheo-backup`, then `lib.rheo-backup.1`, `.2`, … so an earlier undo
/// point is never overwritten.
fn backup_path(path: &Path) -> PathBuf {
    let first = path.with_extension("rheo-backup");
    if !first.exists() {
        return first;
    }
    for index in 1u32.. {
        let candidate = path.with_extension(format!("rheo-backup.{index}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    unreachable!("a free backup index")
}

/// The TypeScript guarded apply: synthesize, replace the named function,
/// back it up, run `node --test` in the nearest package, and revert on a
/// failure. The oracle is the user's own tests.
pub fn apply_update_ts(root: &Path, file: &str, prompt: &str) -> Result<Applied, String> {
    let path = root.join(file);
    if !path.starts_with(root) {
        return Err("the file is outside the workspace".to_string());
    }
    let source =
        std::fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let generated = rheo_reason::code_ts::synthesize(prompt)?;
    let (start, end) = rheo_reason::code_ts::function_range(&source, &generated.name)
        .ok_or_else(|| format!("no function `{}` in the file", generated.name))?;
    let mut insert = generated.source.clone();
    if insert.ends_with('\n') && source[end..].starts_with('\n') {
        insert.pop();
    }
    let spliced = format!("{}{}{}", &source[..start], insert, &source[end..]);
    let backup = backup_path(&path);
    std::fs::write(&backup, &source).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(&path, &spliced).map_err(|error| format!("{}: {error}", path.display()))?;
    let package = package_root(&path)?;
    match run_node_test(&package) {
        Ok(()) => Ok(Applied {
            name: generated.name,
            backup,
            superseded: Vec::new(),
        }),
        Err(reason) => {
            let _ = std::fs::copy(&backup, &path);
            Err(reason)
        }
    }
}

fn package_root(file: &Path) -> Result<PathBuf, String> {
    let mut dir = file.parent();
    while let Some(current) = dir {
        if current.join("package.json").is_file() {
            return Ok(current.to_path_buf());
        }
        dir = current.parent();
    }
    Err("no package.json above the TypeScript file".to_string())
}

fn run_node_test(dir: &Path) -> Result<(), String> {
    let output = Command::new("node")
        .arg("--test")
        .current_dir(dir)
        .output()
        .map_err(|error| format!("node --test: {error}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!(
        "node --test failed\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

fn crate_root(file: &Path) -> Result<PathBuf, String> {
    let mut dir = file.parent();
    while let Some(current) = dir {
        if current.join("Cargo.toml").is_file() {
            return Ok(current.to_path_buf());
        }
        dir = current.parent();
    }
    Err(format!("no Cargo.toml above {}", file.display()))
}

fn run_test(dir: &Path, filter: Option<&str>) -> Result<(), String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command.arg("test").arg("--quiet");
    if let Some(filter) = filter {
        command.arg(filter);
    }
    let output = command
        .current_dir(dir)
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .map_err(|error| format!("cargo test: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "cargo test failed in {}:\n{}",
            dir.display(),
            String::from_utf8_lossy(&output.stderr)
        ))
    }
}
