//! One project session: canonical root, policy, frozen paths, skip rules, and
//! a content-pinned snapshot shared by every read and write.

use plugin_lsp::{Symbol, TestedReport, WorkspaceIndex};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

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

/// One cached document page parsed from a snapshot-validated text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentPage {
    pub number: usize,
    pub text: String,
}

#[derive(Default)]
struct LspCache {
    session: Mutex<Option<WorkspaceIndex>>,
    opens: AtomicUsize,
}

impl Drop for LspCache {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.session.lock()
            && let Some(index) = slot.take()
        {
            index.shutdown();
        }
    }
}

/// One content-pinned project view. Reads verify the file still matches the
/// snapshot; committed plans refresh it. Parsed text, pages, and one lazy LSP
/// workspace are cached on the session.
#[derive(Clone)]
pub struct ProjectSession {
    root: PathBuf,
    policy: Policy,
    policy_digest: String,
    frozen: BTreeSet<PathBuf>,
    snapshot_id: String,
    files: BTreeMap<PathBuf, FileStamp>,
    texts: Arc<Mutex<BTreeMap<PathBuf, String>>>,
    pages: Arc<Mutex<BTreeMap<PathBuf, Vec<DocumentPage>>>>,
    lsp: Arc<LspCache>,
    tested: Arc<Mutex<Option<Result<TestedReport, String>>>>,
    contracts: Arc<Mutex<BTreeMap<String, rheo_read::contracts::ContractReport>>>,
}

impl fmt::Debug for ProjectSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProjectSession")
            .field("root", &self.root)
            .field("policy_digest", &self.policy_digest)
            .field("snapshot_id", &self.snapshot_id)
            .field("files", &self.files.len())
            .field("lsp_opens", &self.lsp.opens.load(Ordering::Relaxed))
            .finish()
    }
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
            texts: Arc::new(Mutex::new(BTreeMap::new())),
            pages: Arc::new(Mutex::new(BTreeMap::new())),
            lsp: Arc::new(LspCache::default()),
            tested: Arc::new(Mutex::new(None)),
            contracts: Arc::new(Mutex::new(BTreeMap::new())),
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
        // A project scan does not propose rewrites in tests, but a write plan
        // may edit them; the session snapshot must track every writable file.
        if matches!(name, "tests" | "test") {
            return false;
        }
        rheo_reason::adapter::skipped_dir(name)
    }

    fn relative(&self, path: &Path) -> Result<PathBuf, String> {
        if path.is_absolute() {
            if let Ok(relative) = path.strip_prefix(&self.root) {
                return Ok(relative.to_path_buf());
            }
            if let Ok(canonical) = path.canonicalize()
                && let Ok(relative) = canonical.strip_prefix(&self.root)
            {
                return Ok(relative.to_path_buf());
            }
            return Err(format!(
                "stale_snapshot: {} is outside {}",
                path.display(),
                self.root.display()
            ));
        }
        if path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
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
            (None, Some(_)) if snapshot_excluded(&relative) => {
                // A skipped directory (for example `tmpagent/` or `examples/`)
                // is not part of the project scan snapshot, but an explicit
                // write target inside it still reads its bytes here; the
                // ChangePlan row's before-image remains the stale guard.
                let full = self.root.join(&relative);
                std::fs::read_to_string(&full)
                    .map(Some)
                    .map_err(|error| format!("{}: {error}", full.display()))
            }
            (Some(expected), Some(actual)) if expected == &actual => {
                if let Ok(cache) = self.texts.lock()
                    && let Some(text) = cache.get(&relative)
                {
                    return Ok(Some(text.clone()));
                }
                let full = self.root.join(&relative);
                let text = std::fs::read_to_string(&full)
                    .map_err(|error| format!("{}: {error}", full.display()))?;
                if let Ok(mut cache) = self.texts.lock() {
                    cache.insert(relative, text.clone());
                }
                Ok(Some(text))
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
            (None, Some(_)) if snapshot_excluded(&relative) => Ok(true),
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

    fn reset_lsp(&self) {
        if let Ok(mut slot) = self.lsp.session.lock()
            && let Some(index) = slot.take()
        {
            index.shutdown();
        }
    }

    /// Re-pin the session to the current tree after a committed plan.
    pub fn refresh(&mut self) -> Result<(), String> {
        let policy = Policy::load(&self.root)?.unwrap_or_default();
        let policy_digest = policy.digest();
        let frozen = policy
            .frozen
            .iter()
            .map(PathBuf::from)
            .collect::<BTreeSet<_>>();
        let (snapshot_id, files) = scan_snapshot(&self.root, &policy_digest)?;
        self.policy = policy;
        self.policy_digest = policy_digest;
        self.frozen = frozen;
        self.snapshot_id = snapshot_id;
        self.files = files;
        if let Ok(mut cache) = self.texts.lock() {
            cache.clear();
        }
        if let Ok(mut cache) = self.pages.lock() {
            cache.clear();
        }
        if let Ok(mut cache) = self.tested.lock() {
            *cache = None;
        }
        if let Ok(mut cache) = self.contracts.lock() {
            cache.clear();
        }
        self.reset_lsp();
        Ok(())
    }

    /// Refresh only when the tree or policy changed; returns whether it did.
    pub fn refresh_if_stale(&mut self) -> Result<bool, String> {
        let policy = Policy::load(&self.root)?.unwrap_or_default();
        let policy_digest = policy.digest();
        let (snapshot_id, files) = scan_snapshot(&self.root, &policy_digest)?;
        if snapshot_id == self.snapshot_id && policy_digest == self.policy_digest {
            return Ok(false);
        }
        self.policy = policy;
        self.policy_digest = policy_digest;
        self.frozen = self
            .policy
            .frozen
            .iter()
            .map(PathBuf::from)
            .collect::<BTreeSet<_>>();
        self.snapshot_id = snapshot_id;
        self.files = files;
        if let Ok(mut cache) = self.texts.lock() {
            cache.clear();
        }
        if let Ok(mut cache) = self.pages.lock() {
            cache.clear();
        }
        if let Ok(mut cache) = self.tested.lock() {
            *cache = None;
        }
        if let Ok(mut cache) = self.contracts.lock() {
            cache.clear();
        }
        self.reset_lsp();
        Ok(true)
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// Absolute paths of every file in the snapshot, in path order.
    pub fn snapshot_files(&self) -> Vec<PathBuf> {
        self.files.keys().map(|path| self.root.join(path)).collect()
    }

    /// Relative paths of every file in the snapshot, in path order.
    pub fn snapshot_relative_files(&self) -> Vec<PathBuf> {
        self.files.keys().cloned().collect()
    }

    /// Whether the snapshot contains this exact file.
    pub fn has_snapshot_file(&self, relative: &Path) -> bool {
        self.files.get(relative).is_some_and(|stamp| stamp.exists)
    }

    /// Whether the snapshot contains any file under this directory (the root
    /// itself is always present).
    pub fn has_snapshot_dir(&self, relative: &Path) -> bool {
        if relative.as_os_str().is_empty() {
            return true;
        }
        self.files
            .keys()
            .any(|path| path.starts_with(relative) && path != relative)
    }

    /// Snapshot-validated source files carrying `extension` (without the dot).
    pub fn source_files(&self, extension: &str) -> Vec<PathBuf> {
        let suffix = format!(".{extension}");
        self.files
            .keys()
            .filter(|path| path.to_string_lossy().ends_with(&suffix))
            .map(|path| self.root.join(path))
            .collect()
    }

    /// Cached page split for a document in this snapshot.
    pub fn document_pages(&self, path: &Path) -> Result<Vec<DocumentPage>, String> {
        let relative = self.relative(path)?;
        if let Ok(cache) = self.pages.lock()
            && let Some(pages) = cache.get(&relative)
        {
            return Ok(pages.clone());
        }
        let text = self
            .read(&relative)?
            .ok_or_else(|| format!("{} is absent from the session snapshot", relative.display()))?;
        let pages = rheo_read::reader::pages(&text)
            .into_iter()
            .map(|page| DocumentPage {
                number: page.number,
                text: page.text,
            })
            .collect::<Vec<_>>();
        if let Ok(mut cache) = self.pages.lock() {
            cache.insert(relative, pages.clone());
        }
        Ok(pages)
    }

    /// Verify the tree and policy still match this snapshot; a changed root is
    /// a stale snapshot, never a mixed view.
    pub fn ensure_current(&self) -> Result<(), String> {
        let policy = Policy::load(&self.root)?.unwrap_or_default();
        let policy_digest = policy.digest();
        let (snapshot_id, _) = scan_snapshot(&self.root, &policy_digest)?;
        if snapshot_id != self.snapshot_id || policy_digest != self.policy_digest {
            return Err(format!(
                "stale_snapshot: project changed after session {}",
                self.snapshot_id
            ));
        }
        Ok(())
    }

    fn source_texts(&self, extension: &str) -> Result<Vec<(PathBuf, String)>, String> {
        let mut out = Vec::new();
        for file in self.source_files(extension) {
            let Some(text) = self.read(&file)? else {
                continue;
            };
            out.push((file, text));
        }
        Ok(out)
    }

    /// Cached test coverage report over the snapshot's Rust sources.
    pub fn tested_report(&self) -> Result<TestedReport, String> {
        if let Ok(cache) = self.tested.lock()
            && let Some(report) = cache.as_ref()
        {
            self.ensure_current()?;
            return report.clone();
        }
        let report = self.source_texts("rs").map(plugin_lsp::scan_sources);
        if let Ok(mut cache) = self.tested.lock() {
            *cache = Some(report.clone());
        }
        report
    }

    /// Cached contract report over the snapshot's Rust sources.
    pub fn contract_report(
        &self,
        pack: Option<&rheo_reason::domain_pack::DomainPack>,
        guide: Option<&str>,
    ) -> Result<rheo_read::contracts::ContractReport, String> {
        let key = format!(
            "{:?}:{:?}",
            pack.map(|pack| pack.hash),
            guide.map(|guide| content_digest(guide.as_bytes()))
        );
        if let Ok(cache) = self.contracts.lock()
            && let Some(report) = cache.get(&key)
        {
            self.ensure_current()?;
            return Ok(report.clone());
        }
        let sources = self.source_texts("rs")?;
        let report = rheo_read::contracts::report_sources(sources, pack, guide);
        if let Ok(mut cache) = self.contracts.lock() {
            cache.insert(key, report.clone());
        }
        Ok(report)
    }

    fn with_lsp<T>(
        &self,
        callback: impl FnOnce(&mut WorkspaceIndex) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut slot = self
            .lsp
            .session
            .lock()
            .map_err(|_| "project session LSP lock poisoned".to_string())?;
        if slot.is_none() {
            let index = WorkspaceIndex::open(&self.root, plugin_lsp::RUST, None);
            self.lsp.opens.fetch_add(1, Ordering::Relaxed);
            *slot = Some(index);
        }
        let index = slot.as_mut().expect("LSP opened");
        if !index.available() {
            return Err(format!(
                "LSP unavailable: {}",
                index.error().unwrap_or("unknown reason")
            ));
        }
        callback(index)
    }

    pub fn lsp_session_opens(&self) -> usize {
        self.lsp.opens.load(Ordering::Relaxed)
    }

    fn full_path(&self, file: &Path) -> Result<PathBuf, String> {
        let relative = self.relative(file)?;
        self.ensure_unchanged(&relative)?;
        Ok(self.root.join(relative))
    }

    pub fn document_symbols(&self, file: &Path) -> Result<Vec<Symbol>, String> {
        let full = self.full_path(file)?;
        self.with_lsp(|index| index.document_symbols(&full))
    }

    pub fn workspace_symbols(&self, query: &str) -> Result<Vec<Symbol>, String> {
        self.with_lsp(|index| index.workspace_symbols(query))
    }

    pub fn references(
        &self,
        file: &Path,
        line: u32,
        character: u32,
    ) -> Result<Vec<(PathBuf, u32, u32)>, String> {
        let full = self.full_path(file)?;
        self.with_lsp(|index| index.references(&full, line, character))
    }

    pub fn hover(
        &self,
        file: &Path,
        line: u32,
        character: u32,
    ) -> Result<Option<plugin_lsp::Hover>, String> {
        let full = self.full_path(file)?;
        self.with_lsp(|index| index.hover(&full, line, character))
    }

    pub fn rename(
        &self,
        file: &Path,
        line: u32,
        character: u32,
        new_name: &str,
    ) -> Result<Vec<plugin_lsp::FileEdit>, String> {
        let full = self.full_path(file)?;
        self.with_lsp(|index| index.rename(&full, line, character, new_name))
    }
}

fn snapshot_excluded(relative: &Path) -> bool {
    relative
        .parent()
        .map(|parent| {
            parent.components().any(|component| match component {
                Component::Normal(name) => name.to_str().is_some_and(ProjectSession::skipped_dir),
                _ => false,
            })
        })
        .unwrap_or(false)
}

fn session_root(target: &Path) -> PathBuf {
    let absolute = if target.is_absolute() {
        target.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(target))
            .unwrap_or_else(|_| target.to_path_buf())
    };
    if let Some(root) = root_for(&absolute) {
        return root;
    }
    if absolute.is_dir() {
        return absolute;
    }
    absolute
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Pin `snapshot`, `policy_digest`, and the verified `model_snapshot` on a JSON
/// object for a CLI/MCP answer. `target` may be the project root, a file inside
/// it, or a document path.
pub fn pin_snapshot(value: &mut serde_json::Value, target: &Path) {
    let Ok(session) = ProjectSession::open(&session_root(target)) else {
        return;
    };
    pin_snapshot_session(value, &session);
}

/// Pin an existing session's snapshot on a JSON object.
pub fn pin_snapshot_session(value: &mut serde_json::Value, session: &ProjectSession) {
    if let Some(object) = value.as_object_mut() {
        object
            .entry("snapshot".to_string())
            .or_insert_with(|| serde_json::json!(session.snapshot_id()));
        object
            .entry("policy_digest".to_string())
            .or_insert_with(|| serde_json::json!(session.policy_digest()));
        if let Some(digest) = crate::form_model::receipt_snapshot_digest(session.root()) {
            object
                .entry("model_snapshot".to_string())
                .or_insert_with(|| serde_json::json!(digest));
        }
    }
}

/// Pin the verified `model_snapshot` for the project containing `target`.
/// Returns whether the field was inserted.
pub fn pin_model_snapshot(value: &mut serde_json::Value, target: &Path) -> bool {
    let Some(digest) = crate::form_model::receipt_snapshot_digest(&session_root(target)) else {
        return false;
    };
    let Some(object) = value.as_object_mut() else {
        return false;
    };
    let inserted = !object.contains_key("model_snapshot");
    object
        .entry("model_snapshot".to_string())
        .or_insert_with(|| serde_json::json!(digest));
    inserted
}

/// Files above this size (videos, models, large assets) are pinned by metadata
/// plus a bounded head/tail digest instead of reading the whole file into the
/// snapshot hash on every operation.
const FAST_STAMP_FILE_BYTES: u64 = 1024 * 1024;
const FAST_STAMP_CHUNK_BYTES: u64 = 64 * 1024;

fn read_stamp(path: &Path) -> Result<Option<FileStamp>, String> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() => {
            let len = meta.len();
            let hash = if len <= FAST_STAMP_FILE_BYTES {
                let bytes =
                    std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
                content_digest(&bytes)
            } else {
                large_file_stamp(path, &meta)?
            };
            Ok(Some(FileStamp {
                exists: true,
                hash,
                len,
            }))
        }
        Ok(_) => Ok(None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn large_file_stamp(path: &Path, meta: &std::fs::Metadata) -> Result<String, String> {
    let mut file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let len = meta.len();
    let chunk = len.min(FAST_STAMP_CHUNK_BYTES) as usize;
    let mut head = vec![0u8; chunk];
    file.read_exact(&mut head)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    file.seek(SeekFrom::Start(len.saturating_sub(chunk as u64)))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let mut tail = vec![0u8; chunk];
    file.read_exact(&mut tail)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let mut canonical = Vec::with_capacity(16 + head.len() + tail.len());
    canonical.extend_from_slice(&len.to_le_bytes());
    canonical.extend_from_slice(&modified.to_le_bytes());
    canonical.extend_from_slice(&head);
    canonical.extend_from_slice(&tail);
    Ok(format!("fast-{}", content_digest(&canonical)))
}

/// Stable content digest shared by session pins and witness receipts.
pub use rheo_core::canonical::content_digest;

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
                let stamp = read_stamp(&entry.path())?.unwrap_or(FileStamp {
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
    fn an_explicit_write_target_inside_a_skipped_directory_still_reads() {
        let root = scratch("skipped-write");
        std::fs::create_dir_all(root.join("tmpagent/sample")).unwrap();
        std::fs::write(root.join("tmpagent/sample/config.json"), "{\"a\":1}\n").unwrap();
        let session = ProjectSession::open(&root).expect("session");
        assert_eq!(
            session
                .read(Path::new("tmpagent/sample/config.json"))
                .unwrap()
                .as_deref(),
            Some("{\"a\":1}\n")
        );
        assert!(
            session
                .exists(Path::new("tmpagent/sample/config.json"))
                .unwrap()
        );
        assert!(
            session
                .read(Path::new("tmpagent/sample/missing.json"))
                .unwrap()
                .is_none()
        );
        let _ = std::fs::remove_dir_all(&root);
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
    fn a_large_file_is_pinned_by_metadata_and_bounded_edges() {
        let root = scratch("large-stamp");
        let path = root.join("clip.bin");
        let size = 1024 * 1024 + 1024;
        std::fs::write(&path, vec![7u8; size]).unwrap();
        let stamp = read_stamp(&path).unwrap().unwrap();
        assert!(stamp.hash.starts_with("fast-"), "{stamp:?}");
        let session = ProjectSession::open(&root).expect("session");
        let first = session.snapshot_id().to_string();
        assert_eq!(
            ProjectSession::open(&root).unwrap().snapshot_id(),
            first,
            "large-file metadata pin is deterministic"
        );
        assert_eq!(
            session.read(Path::new("clip.bin")).err().as_deref(),
            None,
            "a large text file remains readable"
        );
        std::fs::write(&path, vec![8u8; size]).unwrap();
        let mut session = session;
        assert!(session.refresh_if_stale().unwrap());
        assert_ne!(session.snapshot_id(), first);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_session_reuses_its_page_and_lsp_cache_and_refreshes_on_change() {
        let root = scratch("indexes");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"session_index\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(root.join("src/lib.rs"), "pub fn alpha() -> i32 { 1 }\n").unwrap();
        std::fs::write(root.join("notes.md"), "p1\u{c}p2\n").unwrap();
        let mut session = ProjectSession::open(&root).expect("session");
        let pages = session.document_pages(Path::new("notes.md")).unwrap();
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[1].text.trim(), "p2");
        assert_eq!(
            session.document_pages(Path::new("notes.md")).unwrap(),
            pages
        );
        assert!(!session.refresh_if_stale().unwrap());
        // Two LSP queries share one workspace; an unavailable server is still
        // a single named refusal, not a second spawn.
        let first = session.document_symbols(Path::new("src/lib.rs"));
        let second = session.workspace_symbols("alpha");
        assert_eq!(session.lsp_session_opens(), 1);
        if first.is_ok() {
            assert!(second.is_ok(), "{second:?}");
            let _ = session.hover(Path::new("src/lib.rs"), 0, 8);
            assert_eq!(session.lsp_session_opens(), 1);
        }
        let tested = session.tested_report();
        let _ = session.tested_report();
        if tested.is_ok() {
            std::fs::write(root.join("notes.md"), "p1\u{c}p2\n").unwrap();
            assert!(
                session
                    .tested_report()
                    .unwrap_err()
                    .contains("stale_snapshot")
            );
            session.refresh().unwrap();
        }
        std::fs::write(root.join("notes.md"), "p1\u{c}p2\u{c}p3\n").unwrap();
        assert!(session.refresh_if_stale().unwrap());
        assert_eq!(
            session.document_pages(Path::new("notes.md")).unwrap().len(),
            3
        );
        let mut value = serde_json::json!({"status": "answered"});
        pin_snapshot(&mut value, &root);
        assert_eq!(value["snapshot"], session.snapshot_id());
        assert!(value["policy_digest"].is_string());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn session_rejects_parent_escape_and_tracks_new_files() {
        let root = scratch("escape");
        std::fs::write(root.join("a.txt"), "a").unwrap();
        let mut session = ProjectSession::open(&root).expect("session");
        assert!(session.read(Path::new("../outside")).is_err());
        std::fs::write(root.join("b.txt"), "b").unwrap();
        assert!(
            session
                .read(Path::new("b.txt"))
                .unwrap_err()
                .contains("stale_snapshot")
        );
        session.refresh().unwrap();
        assert_eq!(
            session.read(Path::new("b.txt")).unwrap().as_deref(),
            Some("b")
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
