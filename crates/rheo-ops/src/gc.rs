//! Bounded local state: stale worktree cleanup and `.rheo` retention.
//!
//! Auto-snapshots live in detached staging worktrees and are removed on
//! `Drop`; a killed process can leave `.git/rheo-worktrees/rheo-*` behind.
//! Write backups and receipts accumulate under `.rheo/`. `rheo gc` removes
//! stale worktrees and temp files, keeps the latest `keep` undo backups per
//! session (plus proposal/heal receipts), and preserves the parent-plan chain
//! referenced by retained plan receipts so `receipt --verify` keeps working.

use serde_json::json;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) const DEFAULT_KEEP: usize = 5;
const WORKTREE_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
const TEMP_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
const TEMP_PREFIXES: &[&str] = &[
    "rheo-content-",
    "rheo-mcp-out-",
    "rheo-mcp-err-",
    "rheo-gate-",
    "rheo-serve-write-",
];

#[derive(Clone, Debug, Default)]
pub(crate) struct GcOptions {
    pub keep: usize,
    pub max_age_days: Option<u64>,
    pub dry_run: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct GcReport {
    pub root: PathBuf,
    pub dry_run: bool,
    pub keep: usize,
    pub worktrees: Vec<PathBuf>,
    pub undo: Vec<PathBuf>,
    pub proposals: Vec<PathBuf>,
    pub plans: Vec<PathBuf>,
    pub heal: Vec<PathBuf>,
    pub temp: Vec<PathBuf>,
    pub freed_bytes: u64,
}

impl GcReport {
    fn to_json(&self) -> serde_json::Value {
        let paths = |items: &[PathBuf]| -> Vec<String> {
            items
                .iter()
                .map(|path| path.display().to_string())
                .collect()
        };
        json!({
            "status": if self.dry_run { "dry-run" } else { "cleaned" },
            "root": self.root.display().to_string(),
            "keep": self.keep,
            "freed_bytes": self.freed_bytes,
            "worktrees": paths(&self.worktrees),
            "undo": paths(&self.undo),
            "proposals": paths(&self.proposals),
            "plans": paths(&self.plans),
            "heal": paths(&self.heal),
            "temp": paths(&self.temp),
        })
    }
}

pub(crate) fn gc_command(args: &[String]) -> Result<ExitCode, String> {
    let mut root = PathBuf::from(".");
    let mut keep = DEFAULT_KEEP;
    let mut max_age_days: Option<u64> = None;
    let mut dry_run = false;
    let mut as_json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => {
                println!(
                    "usage: rheo gc [--root DIR] [--keep N] [--max-age-days N] [--dry-run] [--json]"
                );
                println!(
                    "  prune stale staging worktrees, temp files, and old .rheo undo/proposal/plan/heal state"
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--root" => {
                index += 1;
                root = PathBuf::from(args.get(index).ok_or("gc: `--root` needs a directory")?);
            }
            "--keep" => {
                index += 1;
                let raw = args.get(index).ok_or("gc: `--keep` needs a count")?;
                keep = raw
                    .parse::<usize>()
                    .map_err(|_| format!("gc: `--keep` got `{raw}`"))?
                    .max(1);
            }
            "--max-age-days" => {
                index += 1;
                let raw = args
                    .get(index)
                    .ok_or("gc: `--max-age-days` needs a day count")?;
                max_age_days = Some(
                    raw.parse::<u64>()
                        .map_err(|_| format!("gc: `--max-age-days` got `{raw}`"))?,
                );
            }
            "--dry-run" => dry_run = true,
            "--json" => as_json = true,
            other => return Err(format!("gc: unknown argument `{other}`")),
        }
        index += 1;
    }
    let report = gc_root(
        &root,
        GcOptions {
            keep,
            max_age_days,
            dry_run,
        },
    )?;
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report.to_json())
                .map_err(|error| format!("gc: {error}"))?
        );
    } else {
        let verb = if dry_run { "would remove" } else { "removed" };
        println!(
            "gc: {verb} {} worktree(s), {} undo backup(s), {} proposal backup(s), {} plan receipt(s), {} heal receipt(s), {} temp file(s) ({:.1} MiB)",
            report.worktrees.len(),
            report.undo.len(),
            report.proposals.len(),
            report.plans.len(),
            report.heal.len(),
            report.temp.len(),
            report.freed_bytes as f64 / (1024.0 * 1024.0)
        );
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn gc_root(root: &Path, options: GcOptions) -> Result<GcReport, String> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("gc: {}: {error}", root.display()))?;
    let keep = options.keep.max(1);
    let cutoff_ms = options
        .max_age_days
        .map(|days| now_ms().saturating_sub(days.saturating_mul(86_400_000)));
    let mut report = GcReport {
        root: root.clone(),
        dry_run: options.dry_run,
        keep,
        ..Default::default()
    };
    for path in stale_worktrees(&root)? {
        take_path(
            path,
            options.dry_run,
            &mut report.worktrees,
            &mut report.freed_bytes,
        )?;
    }
    prune_worktree_admin(&root);
    prune_undo(
        &root,
        keep,
        cutoff_ms,
        options.dry_run,
        &mut report.undo,
        &mut report.freed_bytes,
    )?;
    prune_proposals(
        &root,
        keep,
        cutoff_ms,
        options.dry_run,
        &mut report.proposals,
        &mut report.freed_bytes,
    )?;
    prune_plans(
        &root,
        keep,
        cutoff_ms,
        options.dry_run,
        &mut report.plans,
        &mut report.freed_bytes,
    )?;
    prune_heal(
        &root,
        keep,
        cutoff_ms,
        options.dry_run,
        &mut report.heal,
        &mut report.freed_bytes,
    )?;
    for path in stale_temp_files_in(&std::env::temp_dir())? {
        take_path(
            path,
            options.dry_run,
            &mut report.temp,
            &mut report.freed_bytes,
        )?;
    }
    Ok(report)
}

/// Startup cleanup for a long-lived MCP server: stale worktrees, old `.rheo`
/// state, and dead temp files. Best-effort; never blocks startup on errors.
pub(crate) fn gc_startup(root: &Path) {
    let _ = gc_root(
        root,
        GcOptions {
            keep: DEFAULT_KEEP,
            max_age_days: None,
            dry_run: false,
        },
    );
}

/// Post-write cleanup. Plan receipts are tiny and pruned at startup/manual GC;
/// the large artifacts are undo/proposal backups and stale worktrees.
pub(crate) fn auto_prune(root: &Path) {
    let Ok(root) = root.canonicalize() else {
        return;
    };
    let mut report = GcReport::default();
    let _ = prune_undo(
        &root,
        DEFAULT_KEEP,
        None,
        false,
        &mut report.undo,
        &mut report.freed_bytes,
    );
    let _ = prune_proposals(
        &root,
        DEFAULT_KEEP,
        None,
        false,
        &mut report.proposals,
        &mut report.freed_bytes,
    );
    let _ = prune_heal(
        &root,
        DEFAULT_KEEP,
        None,
        false,
        &mut report.heal,
        &mut report.freed_bytes,
    );
    let _ = gc_stale_worktrees(&root);
}

/// Remove stale staging worktrees for one root. Live processes are skipped.
pub(crate) fn gc_stale_worktrees(root: &Path) -> Result<Vec<PathBuf>, String> {
    let stale = stale_worktrees(root)?;
    for path in &stale {
        let meta = fs::symlink_metadata(path)
            .map_err(|error| format!("gc: {}: {error}", path.display()))?;
        if meta.is_dir() {
            fs::remove_dir_all(path).map_err(|error| format!("gc: {}: {error}", path.display()))?;
        } else {
            fs::remove_file(path).map_err(|error| format!("gc: {}: {error}", path.display()))?;
        }
    }
    if !stale.is_empty() {
        prune_worktree_admin(root);
    }
    Ok(stale)
}

fn stale_worktrees(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut candidates = Vec::new();
    let local = root.join(".git").join("rheo-worktrees");
    if local.is_dir() {
        let entries =
            fs::read_dir(&local).map_err(|error| format!("gc: {}: {error}", local.display()))?;
        for entry in entries {
            let entry = entry.map_err(|error| error.to_string())?;
            candidates.push(entry.path());
        }
    }
    if let Some(parent) = root.parent()
        && let Ok(entries) = fs::read_dir(parent)
    {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if name.starts_with("rheo-") && worktree_pid(name).is_some() {
                candidates.push(path);
            }
        }
    }
    let now = SystemTime::now();
    let mut stale = Vec::new();
    for path in candidates {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(pid) = worktree_pid(name) else {
            continue;
        };
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.is_dir() {
            continue;
        }
        let old = meta
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > WORKTREE_MAX_AGE);
        if !pid_alive(pid) || old {
            stale.push(path);
        }
    }
    stale.sort();
    Ok(stale)
}

/// `rheo-<tag>-<pid>-<16 hex>` is the only staging-worktree shape we delete.
fn worktree_pid(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("rheo-")?;
    let mut parts = rest.rsplitn(3, '-');
    let hash = parts.next()?;
    let pid = parts.next()?;
    let tag = parts.next()?;
    if hash.len() != 16 || !hash.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    if !matches!(tag, "diff" | "diff-write" | "proposal") {
        return None;
    }
    pid.parse().ok()
}

fn prune_worktree_admin(root: &Path) {
    let _ = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["worktree", "prune"])
        .output();
}

fn pid_alive(pid: u32) -> bool {
    if pid == 0 || pid == std::process::id() {
        return true;
    }
    if pid > i32::MAX as u32 {
        return false;
    }
    let result = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if result == 0 {
        return true;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

fn stale_temp_files_in(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("gc: {}: {error}", dir.display())),
    };
    let now = SystemTime::now();
    let mut stale = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(pid) = temp_owner_pid(name) else {
            continue;
        };
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            continue;
        }
        let old = meta
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > TEMP_MAX_AGE);
        if !pid_alive(pid) || old {
            stale.push(path);
        }
    }
    stale.sort();
    Ok(stale)
}

fn temp_owner_pid(name: &str) -> Option<u32> {
    let rest = TEMP_PREFIXES
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))?;
    rest.split('-').next()?.parse().ok()
}

struct Entry {
    path: PathBuf,
    timestamp_ms: u64,
    name: String,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn timestamp_from_name(name: &str) -> Option<u64> {
    let stem = name.rsplit_once('.').map(|(stem, _)| stem).unwrap_or(name);
    let rest = stem
        .strip_prefix("plan_")
        .or_else(|| stem.strip_prefix("heal_"))?;
    rest.split('_').next()?.parse().ok()
}

fn mtime_ms(path: &Path) -> u64 {
    fs::symlink_metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn list_entries(dir: &Path, want_dir: bool) -> Result<Vec<Entry>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("gc: {}: {error}", dir.display())),
    };
    let mut rows = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("gc: {}: {error}", dir.display()))?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if want_dir != file_type.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let timestamp_ms = timestamp_from_name(&name).unwrap_or_else(|| mtime_ms(&path));
        rows.push(Entry {
            path,
            timestamp_ms,
            name,
        });
    }
    Ok(rows)
}

fn newest_first(mut entries: Vec<Entry>) -> Vec<Entry> {
    entries.sort_by(|left, right| {
        right
            .timestamp_ms
            .cmp(&left.timestamp_ms)
            .then_with(|| right.name.cmp(&left.name))
    });
    entries
}

fn beyond_retention(entries: &[Entry], keep: usize, cutoff_ms: Option<u64>) -> BTreeSet<PathBuf> {
    let mut remove = BTreeSet::new();
    for (index, entry) in entries.iter().enumerate() {
        let too_old = cutoff_ms.is_some_and(|cutoff| entry.timestamp_ms < cutoff) && index > 0;
        if index >= keep || too_old {
            remove.insert(entry.path.clone());
        }
    }
    remove
}

fn prune_undo(
    root: &Path,
    keep: usize,
    cutoff_ms: Option<u64>,
    dry_run: bool,
    removed: &mut Vec<PathBuf>,
    freed: &mut u64,
) -> Result<(), String> {
    let base = root.join(".rheo/undo");
    let sessions = match fs::read_dir(&base) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("gc: {}: {error}", base.display())),
    };
    let mut sessions: Vec<PathBuf> = sessions
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    sessions.sort();
    for session in sessions {
        let entries = newest_first(list_entries(&session, true)?);
        for path in beyond_retention(&entries, keep, cutoff_ms) {
            take_path(path, dry_run, removed, freed)?;
        }
        let _ = fs::remove_dir(&session);
    }
    let _ = fs::remove_dir(&base);
    Ok(())
}

fn prune_proposals(
    root: &Path,
    keep: usize,
    cutoff_ms: Option<u64>,
    dry_run: bool,
    removed: &mut Vec<PathBuf>,
    freed: &mut u64,
) -> Result<(), String> {
    let base = root.join(".rheo/proposal");
    let entries = newest_first(list_entries(&base, true)?);
    for path in beyond_retention(&entries, keep, cutoff_ms) {
        take_path(path, dry_run, removed, freed)?;
    }
    let _ = fs::remove_dir(&base);
    Ok(())
}

fn prune_heal(
    root: &Path,
    keep: usize,
    cutoff_ms: Option<u64>,
    dry_run: bool,
    removed: &mut Vec<PathBuf>,
    freed: &mut u64,
) -> Result<(), String> {
    let base = root.join(".rheo/heal");
    let entries: Vec<Entry> = list_entries(&base, false)?
        .into_iter()
        .filter(|entry| entry.path.extension().and_then(|ext| ext.to_str()) == Some("json"))
        .collect();
    let entries = newest_first(entries);
    for path in beyond_retention(&entries, keep, cutoff_ms) {
        take_path(path, dry_run, removed, freed)?;
    }
    let _ = fs::remove_dir(&base);
    Ok(())
}

fn prune_plans(
    root: &Path,
    keep: usize,
    cutoff_ms: Option<u64>,
    dry_run: bool,
    removed: &mut Vec<PathBuf>,
    freed: &mut u64,
) -> Result<(), String> {
    let base = root.join(".rheo/plans");
    let sessions = match fs::read_dir(&base) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("gc: {}: {error}", base.display())),
    };
    let mut sessions: Vec<PathBuf> = sessions
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    sessions.sort();
    for session in sessions {
        let entries: Vec<Entry> = list_entries(&session, false)?
            .into_iter()
            .filter(|entry| entry.path.extension().and_then(|ext| ext.to_str()) == Some("json"))
            .collect();
        let sorted = newest_first(entries);
        let mut remove = beyond_retention(&sorted, keep, cutoff_ms);
        let mut by_hash: BTreeMap<String, PathBuf> = BTreeMap::new();
        let mut parent_of: BTreeMap<PathBuf, String> = BTreeMap::new();
        for entry in &sorted {
            let Ok(text) = fs::read_to_string(&entry.path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            if let Some(hash) = value.get("plan_hash").and_then(|value| value.as_str()) {
                by_hash.insert(hash.to_string(), entry.path.clone());
            }
            if let Some(parent) = value
                .get("parent_plan_hash")
                .and_then(|value| value.as_str())
            {
                parent_of.insert(entry.path.clone(), parent.to_string());
            }
        }
        let mut kept: BTreeSet<PathBuf> = sorted
            .iter()
            .filter(|entry| !remove.contains(&entry.path))
            .map(|entry| entry.path.clone())
            .collect();
        let mut queue: VecDeque<PathBuf> = kept.iter().cloned().collect();
        while let Some(path) = queue.pop_front() {
            let Some(parent) = parent_of.get(&path) else {
                continue;
            };
            if let Some(parent_path) = by_hash.get(parent)
                && kept.insert(parent_path.clone())
            {
                remove.remove(parent_path);
                queue.push_back(parent_path.clone());
            }
        }
        for path in remove {
            take_path(path, dry_run, removed, freed)?;
        }
        let _ = fs::remove_dir(&session);
    }
    let _ = fs::remove_dir(&base);
    Ok(())
}

fn path_size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_dir() {
        let mut total = 0u64;
        let mut stack = vec![path.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                if meta.is_dir() {
                    stack.push(entry.path());
                } else if meta.is_file() {
                    total = total.saturating_add(meta.len());
                }
            }
        }
        total
    } else {
        meta.len()
    }
}

fn take_path(
    path: PathBuf,
    dry_run: bool,
    removed: &mut Vec<PathBuf>,
    freed: &mut u64,
) -> Result<(), String> {
    let bytes = path_size(&path);
    if !dry_run {
        let meta = match fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(format!("gc: {}: {error}", path.display())),
        };
        if meta.is_dir() {
            fs::remove_dir_all(&path)
                .map_err(|error| format!("gc: {}: {error}", path.display()))?;
        } else {
            fs::remove_file(&path).map_err(|error| format!("gc: {}: {error}", path.display()))?;
        }
    }
    removed.push(path);
    *freed = freed.saturating_add(bytes);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo-gc-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn prune_undo_keeps_latest_and_frees_old_backups() {
        let dir = scratch("undo");
        let session = dir.join(".rheo/undo/default");
        for stamp in [1000u64, 2000, 3000] {
            let plan = session.join(format!("plan_{stamp}"));
            fs::create_dir_all(&plan).expect("plan");
            fs::write(plan.join("before-0"), "old bytes").expect("bytes");
        }
        let report = gc_root(
            &dir,
            GcOptions {
                keep: 1,
                max_age_days: None,
                dry_run: false,
            },
        )
        .expect("gc");
        assert_eq!(report.undo.len(), 2, "{report:?}");
        assert!(session.join("plan_3000").is_dir());
        assert!(!session.join("plan_1000").exists());
        assert!(!session.join("plan_2000").exists());
        assert!(report.freed_bytes > 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn plan_retention_preserves_the_parent_chain_but_drops_orphans() {
        let dir = scratch("plans");
        let session = dir.join(".rheo/plans/default");
        fs::create_dir_all(&session).expect("session");
        let write_plan = |name: &str, hash: &str, parent: Option<&str>| {
            let mut value = json!({"plan_hash": hash, "plan_id": name});
            if let Some(parent) = parent {
                value["parent_plan_hash"] = json!(parent);
            }
            fs::write(session.join(format!("{name}.json")), value.to_string()).expect("plan");
        };
        write_plan("plan_1000", "a", None);
        write_plan("plan_1500", "orphan", None);
        write_plan("plan_2000", "b", Some("a"));
        write_plan("plan_3000", "c", Some("b"));
        let report = gc_root(
            &dir,
            GcOptions {
                keep: 1,
                max_age_days: None,
                dry_run: false,
            },
        )
        .expect("gc");
        assert_eq!(report.plans.len(), 1, "{report:?}");
        assert!(!session.join("plan_1500.json").exists());
        for kept in ["plan_1000.json", "plan_2000.json", "plan_3000.json"] {
            assert!(
                session.join(kept).is_file(),
                "parent chain must survive: {kept}"
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_worktrees_are_removed_while_live_ones_stay() {
        let dir = scratch("worktrees");
        let worktrees = dir.join(".git/rheo-worktrees");
        fs::create_dir_all(&worktrees).expect("worktrees");
        let dead = worktrees.join(format!(
            "rheo-proposal-{}-0000000000000000",
            i32::MAX as u32
        ));
        let live = worktrees.join(format!(
            "rheo-proposal-{}-1111111111111111",
            std::process::id()
        ));
        fs::create_dir_all(&dead).expect("dead");
        fs::create_dir_all(&live).expect("live");
        let report = gc_root(
            &dir,
            GcOptions {
                keep: 1,
                max_age_days: None,
                dry_run: false,
            },
        )
        .expect("gc");
        assert_eq!(report.worktrees.len(), 1, "{report:?}");
        assert!(!dead.exists());
        assert!(live.is_dir());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dry_run_reports_removals_without_deleting() {
        let dir = scratch("dry-run");
        let session = dir.join(".rheo/undo/default");
        for stamp in [1000u64, 2000] {
            fs::create_dir_all(session.join(format!("plan_{stamp}"))).expect("plan");
        }
        let report = gc_root(
            &dir,
            GcOptions {
                keep: 1,
                max_age_days: None,
                dry_run: true,
            },
        )
        .expect("gc");
        assert_eq!(report.undo.len(), 1, "{report:?}");
        assert!(session.join("plan_1000").is_dir());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_temp_files_keep_live_owner_and_remove_dead_owner() {
        let dir = scratch("temp");
        let dead = dir.join(format!("rheo-content-{}-123.tmp", i32::MAX as u32));
        let live = dir.join(format!("rheo-content-{}-456.tmp", std::process::id()));
        let unrelated = dir.join("notes.txt");
        fs::write(&dead, "dead").expect("dead");
        fs::write(&live, "live").expect("live");
        fs::write(&unrelated, "keep").expect("unrelated");
        let stale = stale_temp_files_in(&dir).expect("scan");
        assert_eq!(stale, vec![dead.clone()]);
        assert!(live.is_file());
        assert!(unrelated.is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
