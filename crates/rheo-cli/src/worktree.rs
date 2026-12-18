//! One detached git worktree at a base revision, shared by the diff receipt
//! and the content gate. The worktree is a **sibling** of the repository, so
//! a relative path dependency (`../dzog3d`) still resolves; it is removed on
//! drop, so the user's tree is never the scratch space.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) struct Worktree {
    root: PathBuf,
    dir: PathBuf,
}

impl Worktree {
    /// `tag` names the caller (`diff`, `proposal`); `key` makes the path
    /// deterministic for one input.
    pub(crate) fn new(root: &Path, rev: &str, tag: &str, key: &str) -> Result<Self, String> {
        let parent = root.parent().unwrap_or(Path::new("."));
        let dir = parent.join(format!(
            "rheo-{tag}-{}-{:016x}",
            std::process::id(),
            rheo_read::index::document_hash(key)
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

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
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

pub(crate) fn git(root: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|error| format!("git {}: {error}", args.join(" ")))
}

pub(crate) fn git_toplevel(root: &Path) -> Result<PathBuf, String> {
    let output = git(root, &["rev-parse", "--show-toplevel"])?;
    if !output.status.success() {
        return Err(format!(
            "{} is not a git repository: {}; next: run `git init` and commit the tree, or pass a tracked checkout",
            root.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(PathBuf::from(path))
}

pub(crate) fn git_rev(root: &Path, base: &str) -> Result<String, String> {
    let output = git(root, &["rev-parse", "--verify", base])?;
    if !output.status.success() {
        return Err(format!(
            "base `{base}`: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub(crate) fn tracked_at_head(root: &Path, relative: &Path) -> Result<bool, String> {
    let spec = format!("HEAD:{}", relative.display());
    let output = git(root, &["cat-file", "-e", &spec])?;
    Ok(output.status.success())
}

pub(crate) fn dirty(root: &Path) -> Result<bool, String> {
    let output = git(root, &["status", "--porcelain", "--untracked-files=no"])?;
    if !output.status.success() {
        return Err(format!(
            "git status: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(!String::from_utf8_lossy(&output.stdout).trim().is_empty())
}
