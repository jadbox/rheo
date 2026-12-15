//! One project session: canonical root, policy, frozen paths, skip rules, and
//! a content-pinned snapshot shared by every read and write.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

/// Workspace policy from `rheo.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Policy {
    /// Paths the write gate must not edit (relative to the workspace root).
    pub frozen: Vec<String>,
    /// The suite the write gate runs instead of the whole crate.
    pub test: Option<String>,
    /// Whether a write is the default (else preview-first).
    pub write: Option<bool>,
    /// Turn a frozen violation or an `Unknown` into a non-zero exit.
    pub strict: bool,
}

impl Policy {
    pub fn load(root: &Path) -> Result<Option<Self>, String> {
        let path = root.join("rheo.toml");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        Self::parse(&text)
            .map(Some)
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut policy = Self::default();
        for (number, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!("line {}: not `key = value`", number + 1));
            };
            let key = key.trim();
            let value = value.trim();
            let fail = |what: String| format!("line {}: {what}", number + 1);
            match key {
                "frozen" => policy.frozen = parse_list(value).map_err(fail)?,
                "test" => policy.test = Some(parse_string(value).map_err(fail)?),
                "write" => policy.write = Some(parse_bool(value).map_err(fail)?),
                "strict" => policy.strict = parse_bool(value).map_err(fail)?,
                other => return Err(fail(format!("unknown key `{other}`"))),
            }
        }
        Ok(policy)
    }

    /// A stable digest over the canonical fields; receipts carry it.
    pub fn digest(&self) -> String {
        let mut frozen = self.frozen.clone();
        frozen.sort();
        let canonical = format!(
            "frozen={frozen:?};test={:?};write={:?};strict={}",
            self.test, self.write, self.strict
        );
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for byte in canonical.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100_0000_01b3);
        }
        format!("{hash:016x}")
    }

    /// Whether `file` is a frozen path this policy declares (relative to
    /// `root`).
    pub fn is_frozen(&self, root: &Path, file: &Path) -> bool {
        let Ok(relative) = file.strip_prefix(root) else {
            return false;
        };
        self.frozen
            .iter()
            .any(|frozen| Path::new(frozen) == relative)
    }
}

/// The nearest directory with a manifest or `.git`: the policy root.
pub fn root_for(path: &Path) -> Option<PathBuf> {
    let mut current = if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(Path::new("."))
    };
    loop {
        if current.join("Cargo.toml").is_file() || current.join(".git").exists() {
            return Some(current.to_path_buf());
        }
        match current.parent() {
            Some(parent) if parent != current => current = parent,
            _ => return None,
        }
    }
}

fn parse_list(value: &str) -> Result<Vec<String>, String> {
    let inner = value
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .ok_or_else(|| format!("`frozen` is not an array: {value}"))?;
    if inner.trim().is_empty() {
        return Ok(Vec::new());
    }
    inner
        .split(',')
        .map(|item| parse_string(item.trim()))
        .collect()
}

fn parse_string(value: &str) -> Result<String, String> {
    value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .map(str::to_string)
        .ok_or_else(|| format!("not a quoted string: {value}"))
}

fn parse_bool(value: &str) -> Result<bool, String> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("not a boolean: {value}")),
    }
}

/// One file's content pin in a session snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStamp {
    pub exists: bool,
    pub hash: String,
    pub len: u64,
}

/// One content-pinned project view. Reads verify the file still matches the
/// snapshot; committed plans refresh it.
#[derive(Clone, Debug)]
pub struct ProjectSession {
    root: PathBuf,
    policy: Policy,
    policy_digest: String,
    frozen: BTreeSet<PathBuf>,
    snapshot_id: String,
    files: BTreeMap<PathBuf, FileStamp>,
}

impl ProjectSession {
    pub fn open(root: &Path) -> Result<Self, String> {
        let root = root
            .canonicalize()
            .map_err(|error| format!("{}: {error}", root.display()))?;
        if !root.is_dir() {
            return Err(format!("{} is not a directory", root.display()));
        }
        let policy = Policy::load(&root)?.unwrap_or_default();
        let policy_digest = policy.digest();
        let frozen = policy
            .frozen
            .iter()
            .map(PathBuf::from)
            .collect::<BTreeSet<_>>();
        let (snapshot_id, files) = scan_snapshot(&root, &policy_digest)?;
        Ok(Self {
            root,
            policy,
            policy_digest,
            frozen,
            snapshot_id,
            files,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn policy(&self) -> &Policy {
        &self.policy
    }

    pub fn policy_digest(&self) -> &str {
        &self.policy_digest
    }

    pub fn snapshot_id(&self) -> &str {
        &self.snapshot_id
    }

    pub fn frozen(&self) -> &BTreeSet<PathBuf> {
        &self.frozen
    }

    pub fn test_command(&self) -> Option<&str> {
        self.policy.test.as_deref()
    }

    pub fn write_default(&self) -> Option<bool> {
        self.policy.write
    }

    pub fn strict(&self) -> bool {
        self.policy.strict
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.root.join(".rheo/cache")
    }

    pub fn skipped_dir(name: &str) -> bool {
        name.starts_with('.')
            || matches!(
                name,
                "target"
                    | "node_modules"
                    | "__pycache__"
                    | "dist"
                    | "build"
                    | "out"
                    | "vendor"
                    | "third_party"
                    | "third-party"
                    | "external"
                    | "deps"
                    | "generated"
                    | "autogen"
                    | "bower_components"
                    | "venv"
                    | "site-packages"
                    | "coverage"
                    | "Pods"
                    | "DerivedData"
                    | "tmpagent"
            )
    }

    fn relative(&self, path: &Path) -> Result<PathBuf, String> {
        if path.is_absolute() {
            return path
                .strip_prefix(&self.root)
                .map(Path::to_path_buf)
                .map_err(|_| format!("stale_snapshot: {} is outside {}", path.display(), self.root.display()));
        }
        if path
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
        {
            return Err(format!(
                "stale_snapshot: {} escapes the root",
                path.display()
            ));
        }
        Ok(path.to_path_buf())
    }

    /// Read a file only if its current bytes still match the snapshot.
    pub fn read(&self, path: &Path) -> Result<Option<String>, String> {
        let relative = self.relative(path)?;
        let stamp = self.files.get(&relative);
        let current = read_stamp(&self.root.join(&relative))?;
        match (stamp, current) {
            (None, None) => Ok(None),
            (Some(expected), Some(actual)) if expected == &actual => {
                let full = self.root.join(&relative);
                std::fs::read_to_string(&full)
                    .map(Some)
                    .map_err(|error| format!("{}: {error}", full.display()))
            }
            _ => Err(format!(
                "stale_snapshot: {} changed after session {}",
                relative.display(),
                self.snapshot_id
            )),
        }
    }

    pub fn exists(&self, path: &Path) -> Result<bool, String> {
        let relative = self.relative(path)?;
        let current = read_stamp(&self.root.join(&relative))?;
        match (self.files.get(&relative), current) {
            (None, None) => Ok(false),
            (Some(expected), Some(actual)) if expected == &actual => Ok(expected.exists),
            (Some(expected), None) if !expected.exists => Ok(false),
            _ => Err(format!(
                "stale_snapshot: {} changed after session {}",
                relative.display(),
                self.snapshot_id
            )),
        }
    }

    pub fn hash(&self, path: &Path) -> Result<Option<String>, String> {
        let relative = self.relative(path)?;
        Ok(self
            .files
            .get(&relative)
            .filter(|stamp| stamp.exists)
            .map(|stamp| stamp.hash.clone()))
    }

    pub fn ensure_unchanged(&self, path: &Path) -> Result<(), String> {
        let relative = self.relative(path)?;
        let current = read_stamp(&self.root.join(&relative))?;
        match (self.files.get(&relative), current) {
            (None, None) => Ok(()),
            (Some(expected), Some(actual)) if expected == &actual => Ok(()),
            _ => Err(format!(
                "stale_snapshot: {} changed after session {}",
                relative.display(),
                self.snapshot_id
            )),
        }
    }

    /// Re-pin the session to the current tree after a committed plan.
    pub fn refresh(&mut self) -> Result<(), String> {
        let (snapshot_id, files) = scan_snapshot(&self.root, &self.policy_digest)?;
        self.snapshot_id = snapshot_id;
        self.files = files;
        Ok(())
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }
}

fn read_stamp(path: &Path) -> Result<Option<FileStamp>, String> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => {
            let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
            let hash = content_digest(&bytes);
            Ok(Some(FileStamp {
                exists: true,
                hash,
                len: meta.len(),
            }))
        }
        Ok(_) => Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

/// Stable content digest shared by session pins and witness receipts.
pub fn content_digest(bytes: &[u8]) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn scan_snapshot(
    root: &Path,
    policy_digest: &str,
) -> Result<(String, BTreeMap<PathBuf, FileStamp>), String> {
    let mut files = BTreeMap::new();
    let mut stack = vec![(root.to_path_buf(), PathBuf::new())];
    while let Some((dir, relative)) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("{}: {error}", dir.display())),
        };
        for entry in entries {
            let entry = entry.map_err(|error| error.to_string())?;
            let file_type = entry.file_type().map_err(|error| error.to_string())?;
            if file_type.is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let child_relative = relative.join(&name);
            if file_type.is_dir() {
                if ProjectSession::skipped_dir(&name) {
                    continue;
                }
                stack.push((entry.path(), child_relative));
            } else if file_type.is_file() && name != "rheo.toml" {
                let stamp = read_stamp(&entry.path())?
                    .unwrap_or(FileStamp {
                        exists: false,
                        hash: String::new(),
                        len: 0,
                    });
                files.insert(child_relative, stamp);
            }
        }
    }
    let mut canonical = format!("root={};policy={policy_digest}\n", root.display());
    for (path, stamp) in &files {
        canonical.push_str(&format!(
            "{}:{}:{}\n",
            path.display(),
            stamp.hash,
            stamp.len
        ));
    }
    let snapshot_id = content_digest(canonical.as_bytes());
    Ok((snapshot_id, files))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo-session-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn policy_parses_and_digest_changes_on_tamper() {
        let policy = Policy::parse(
            "frozen = [\"src/lib.rs\", \"tests/a.rs\"]\ntest = \"cargo test\"\nwrite = false\nstrict = true\n",
        )
        .expect("policy");
        assert_eq!(policy.frozen, vec!["src/lib.rs", "tests/a.rs"]);
        assert_eq!(policy.test.as_deref(), Some("cargo test"));
        assert_eq!(policy.write, Some(false));
        assert!(policy.strict);
        let before = policy.digest();
        let tampered = Policy::parse(
            "frozen = [\"src/lib.rs\"]\ntest = \"cargo test\"\nwrite = false\nstrict = true\n",
        )
        .expect("tampered");
        assert_ne!(before, tampered.digest());
        assert!(Policy::parse("nope = true").is_err());
    }

    #[test]
    fn a_session_pins_content_policy_and_frozen_paths() {
        let root = scratch("snapshot");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("rheo.toml"), "frozen = [\"src/lib.rs\"]\n").unwrap();
        std::fs::write(root.join("src/lib.rs"), "pub fn f() -> i32 { 1 }\n").unwrap();
        let mut session = ProjectSession::open(&root).expect("session");
        assert!(session.frozen().contains(&PathBuf::from("src/lib.rs")));
        assert_eq!(
            session.read(Path::new("src/lib.rs")).unwrap().as_deref(),
            Some("pub fn f() -> i32 { 1 }\n")
        );
        let before = session.snapshot_id().to_string();
        std::fs::write(root.join("src/lib.rs"), "pub fn f() -> i32 { 2 }\n").unwrap();
        assert!(
            session
                .read(Path::new("src/lib.rs"))
                .unwrap_err()
                .contains("stale_snapshot")
        );
        session.refresh().unwrap();
        assert_ne!(session.snapshot_id(), before);
        assert_eq!(
            session.read(Path::new("src/lib.rs")).unwrap().as_deref(),
            Some("pub fn f() -> i32 { 2 }\n")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn session_rejects_parent_escape_and_tracks_new_files() {
        let root = scratch("escape");
        std::fs::write(root.join("a.txt"), "a").unwrap();
        let mut session = ProjectSession::open(&root).expect("session");
        assert!(session.read(Path::new("../outside")).is_err());
        std::fs::write(root.join("b.txt"), "b").unwrap();
        assert!(session.read(Path::new("b.txt")).unwrap_err().contains("stale_snapshot"));
        session.refresh().unwrap();
        assert_eq!(session.read(Path::new("b.txt")).unwrap().as_deref(), Some("b"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
