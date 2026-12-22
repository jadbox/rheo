//! One detached git worktree at a base revision, shared by the diff receipt
//! and the content gate. It lives under the repository's own `.git` directory
//! so staging stays inside the target workspace and leaves no visible tree;
//! when a manifest has a relative path dependency escaping the repository
//! (`../dzog3d`), it falls back to a sibling worktree so that dependency still
//! resolves. One shared warm worktree is reused and reset between gates so
//! Cargo keeps its fingerprints across every gate tag; a busy lock falls back
//! to a disposable path.

use std::fs::{self, OpenOptions};
use std::os::unix::io::AsRawFd;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

pub(crate) struct Worktree {
    root: PathBuf,
    dir: PathBuf,
    warm: bool,
    _lock: Option<fs::File>,
}

impl Worktree {
    /// `tag` names the caller (`diff`, `proposal`); `key` makes the path
    /// deterministic for one input.
    pub(crate) fn new(root: &Path, rev: &str, tag: &str, key: &str) -> Result<Self, String> {
        let _ = crate::gc::gc_stale_worktrees(root);
        let name = format!(
            "rheo-{tag}-{}-{:016x}",
            std::process::id(),
            rheo_read::index::document_hash(key)
        );
        let external = has_external_relative_path_dependency(root);
        if let Some(warm) = Self::warm(root, rev, tag, external)? {
            return Ok(warm);
        }
        let mut candidates = Vec::new();
        if !external {
            let git_dir = root.join(".git");
            if git_dir.is_dir() {
                candidates.push(git_dir.join("rheo-worktrees").join(&name));
            }
        }
        candidates.push(root.parent().unwrap_or(Path::new(".")).join(&name));
        let mut last_error = String::new();
        for dir in candidates {
            let _ = fs::remove_dir_all(&dir);
            let _ = git(root, &["worktree", "prune"]);
            if let Some(parent) = dir.parent()
                && let Err(error) = fs::create_dir_all(parent)
            {
                last_error = format!("worktree dir: {error}");
                continue;
            }
            match git(
                root,
                &[
                    "worktree",
                    "add",
                    "--detach",
                    dir.to_str().unwrap_or_default(),
                    rev,
                ],
            ) {
                Ok(output) if output.status.success() => {
                    return Ok(Self {
                        root: root.to_path_buf(),
                        dir,
                        warm: false,
                        _lock: None,
                    });
                }
                Ok(output) => {
                    last_error = format!(
                        "worktree add: {}",
                        String::from_utf8_lossy(&output.stderr).trim()
                    );
                }
                Err(error) => last_error = error,
            }
            let _ = fs::remove_dir_all(&dir);
            let _ = git(root, &["worktree", "prune"]);
        }
        Err(last_error)
    }

    /// One reusable worktree shared by every gate tag under
    /// `.git/rheo-worktrees` (or a stable sibling at the same depth when an
    /// external relative path dependency requires it), so Cargo keeps one warm
    /// fingerprint set and never recompiles from a fresh path each call. The
    /// lock is non-blocking: a concurrent gate takes the disposable fallback.
    fn warm(root: &Path, rev: &str, _tag: &str, external: bool) -> Result<Option<Self>, String> {
        let parent = root.join(".git").join("rheo-worktrees");
        if !root.join(".git").is_dir() {
            return Ok(None);
        }
        fs::create_dir_all(&parent)
            .map_err(|error| format!("worktree dir {}: {error}", parent.display()))?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(parent.join("rheo-warm-gate.lock"))
            .map_err(|error| format!("worktree lock: {error}"))?;
        let locked = unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
        if !locked {
            return Ok(None);
        }
        let dir = if external {
            let name = root
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("repo")
                .chars()
                .map(|ch| {
                    if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') {
                        ch
                    } else {
                        '_'
                    }
                })
                .collect::<String>();
            root.parent()
                .unwrap_or(Path::new("."))
                .join(format!(".rheo-warm-gate-{name}"))
        } else {
            parent.join("rheo-warm-gate")
        };
        let reusable = git(&dir, &["rev-parse", "--is-inside-work-tree"])
            .is_ok_and(|output| output.status.success());
        if reusable {
            let base = git(root, &["rev-parse", "--verify", rev])
                .ok()
                .filter(|output| output.status.success())
                .and_then(|output| String::from_utf8(output.stdout).ok())
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty());
            let reset = git(&dir, &["reset", "--hard", base.as_deref().unwrap_or(rev)])
                .is_ok_and(|output| output.status.success());
            let clean = git(&dir, &["clean", "-fdq"]).is_ok_and(|output| output.status.success());
            if reset && clean {
                return Ok(Some(Self {
                    root: root.to_path_buf(),
                    dir,
                    warm: true,
                    _lock: Some(lock),
                }));
            }
            let _ = fs::remove_dir_all(&dir);
            let _ = git(root, &["worktree", "prune"]);
        }
        let added = git(
            root,
            &[
                "worktree",
                "add",
                "--detach",
                dir.to_str().unwrap_or_default(),
                rev,
            ],
        )
        .is_ok_and(|output| output.status.success());
        if added {
            return Ok(Some(Self {
                root: root.to_path_buf(),
                dir,
                warm: true,
                _lock: Some(lock),
            }));
        }
        let _ = fs::remove_dir_all(&dir);
        let _ = git(root, &["worktree", "prune"]);
        Ok(None)
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for Worktree {
    fn drop(&mut self) {
        if self.warm {
            return;
        }
        let _ = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["worktree", "remove", "--force"])
            .arg(&self.dir)
            .output();
        let _ = fs::remove_dir_all(&self.dir);
        if let Some(parent) = self.dir.parent() {
            let _ = fs::remove_dir(parent);
        }
        let _ = git(&self.root, &["worktree", "prune"]);
    }
}

/// Whether any manifest under `root` names a relative path dependency that
/// climbs above the repository. Such a dependency only resolves when the
/// worktree keeps the repository's depth (a sibling directory).
fn has_external_relative_path_dependency(root: &Path) -> bool {
    fn visit(root: &Path, dir: &Path) -> bool {
        let Ok(entries) = fs::read_dir(dir) else {
            return false;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if path.is_dir() {
                if matches!(
                    name,
                    ".git" | ".rheo" | "target" | "node_modules" | "tmpagents" | "tmpagent"
                ) {
                    continue;
                }
                if visit(root, &path) {
                    return true;
                }
            } else if name == "Cargo.toml" {
                let depth = path
                    .strip_prefix(root)
                    .ok()
                    .and_then(Path::parent)
                    .map(|parent| {
                        parent
                            .components()
                            .filter(|component| matches!(component, Component::Normal(_)))
                            .count()
                    })
                    .unwrap_or(0);
                if manifest_escapes(&path, depth) {
                    return true;
                }
            }
        }
        false
    }
    fn manifest_escapes(manifest: &Path, depth: usize) -> bool {
        let Ok(text) = fs::read_to_string(manifest) else {
            return false;
        };
        for line in text.lines() {
            let mut rest = line;
            while let Some(at) = rest.find("path") {
                let after = &rest[at + 4..];
                if let Some(eq) = after.find('=') {
                    let value = after[eq + 1..].trim_start();
                    if let Some(quoted) = value.strip_prefix('"')
                        && let Some(end) = quoted.find('"')
                    {
                        let dependency = &quoted[..end];
                        if dependency.starts_with("..") {
                            let mut level = depth as isize;
                            for part in dependency.split('/') {
                                match part {
                                    "" | "." => {}
                                    ".." => {
                                        level -= 1;
                                        if level < 0 {
                                            return true;
                                        }
                                    }
                                    _ => level += 1,
                                }
                            }
                        }
                    }
                }
                rest = &rest[at + 4..];
            }
        }
        false
    }
    visit(root, root)
}

pub(crate) fn git(root: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|error| format!("git {}: {error}", args.join(" ")))
}

/// Nearest ancestor directory containing `.git` (directory or file) for a path.
pub(crate) fn enclosing_git_root(path: &Path) -> Option<PathBuf> {
    let mut current = if path.is_dir() {
        path.to_path_buf()
    } else {
        path.parent()?.to_path_buf()
    };
    loop {
        if current.join(".git").exists() {
            return Some(current.canonicalize().unwrap_or(current));
        }
        let parent = current.parent()?;
        if parent == current {
            return None;
        }
        current = parent.to_path_buf();
    }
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

pub(crate) fn dirty_paths(root: &Path) -> Result<Vec<String>, String> {
    let output = git(root, &["status", "--porcelain", "--untracked-files=no"])?;
    if !output.status.success() {
        return Err(format!(
            "git status: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let rest = line.get(3..)?.trim();
            if rest.is_empty() {
                return None;
            }
            Some(
                rest.split_once(" -> ")
                    .map(|(_, after)| after)
                    .unwrap_or(rest)
                    .to_string(),
            )
        })
        .collect())
}

pub(crate) fn dirty(root: &Path) -> Result<bool, String> {
    Ok(!dirty_paths(root)?.is_empty())
}

/// Whether one tracked path differs from HEAD in the working tree (staged or
/// unstaged). Used to auto-snapshot the file an edit is changing without
/// pulling unrelated dirty files into the gate worktree.
pub(crate) fn path_dirty(root: &Path, relative: &Path) -> Result<bool, String> {
    let output = git(
        root,
        &["diff", "--quiet", "HEAD", "--", &relative.to_string_lossy()],
    )?;
    if output.status.success() {
        Ok(false)
    } else if output.status.code() == Some(1) {
        Ok(true)
    } else {
        Err(format!(
            "git diff {}: {}",
            relative.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git_ok(root: &Path, args: &[&str]) {
        let output = git(root, args).expect("git");
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn commit(root: &Path, message: &str) {
        git_ok(root, &["add", "."]);
        git_ok(
            root,
            &[
                "-c",
                "user.email=fixture@example.com",
                "-c",
                "user.name=fixture",
                "commit",
                "-q",
                "-m",
                message,
            ],
        );
    }

    #[test]
    fn warm_worktree_handles_external_relative_path_dependency() {
        let root = std::env::temp_dir().join(format!("rheo-worktree-ext-{}", std::process::id()));
        let sibling = root.parent().unwrap().join(format!(
            ".rheo-warm-gate-rheo-worktree-ext-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&sibling);
        fs::create_dir_all(root.join("src")).expect("src");
        fs::write(
            root.join("Cargo.toml"),
            "[dependencies]\nx = { path = \"../x\" }\n",
        )
        .expect("manifest");
        fs::write(root.join("src/lib.rs"), "pub fn v() -> i64 { 1 }\n").expect("one");
        git_ok(&root, &["init", "-q"]);
        commit(&root, "one");
        let first = Worktree::new(&root, "HEAD", "proposal", "external-head").expect("first");
        let first_dir = first.dir().to_path_buf();
        assert_eq!(first_dir, sibling);
        drop(first);

        fs::write(root.join("src/lib.rs"), "pub fn v() -> i64 { 2 }\n").expect("two");
        commit(&root, "two");
        let second = Worktree::new(&root, "HEAD", "proposal", "external-head").expect("second");
        assert_eq!(second.dir(), sibling, "one shared warm sibling path");
        assert_eq!(
            fs::read_to_string(second.dir().join("src/lib.rs")).expect("warm file"),
            "pub fn v() -> i64 { 2 }\n"
        );
        drop(second);
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&sibling);
    }

    #[test]
    fn warm_worktree_resets_to_the_repository_head() {
        let root = std::env::temp_dir().join(format!("rheo-worktree-head-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("src")).expect("src");
        fs::write(root.join("src/lib.rs"), "pub fn v() -> i64 { 1 }\n").expect("one");
        git_ok(&root, &["init", "-q"]);
        commit(&root, "one");
        let first = Worktree::new(&root, "HEAD", "proposal", "warm-head").expect("first");
        let first_dir = first.dir().to_path_buf();
        drop(first);

        fs::write(root.join("src/lib.rs"), "pub fn v() -> i64 { 2 }\n").expect("two");
        commit(&root, "two");
        let second = Worktree::new(&root, "HEAD", "proposal", "warm-head").expect("second");
        assert_eq!(second.dir(), first_dir, "one shared warm path");
        assert_eq!(
            fs::read_to_string(second.dir().join("src/lib.rs")).expect("warm file"),
            "pub fn v() -> i64 { 2 }\n"
        );
        let root_head = git(&root, &["rev-parse", "HEAD"]).expect("root head");
        let warm_head = git(second.dir(), &["rev-parse", "HEAD"]).expect("warm head");
        assert_eq!(warm_head.stdout, root_head.stdout);
        drop(second);
        let _ = fs::remove_dir_all(&root);
    }
}
