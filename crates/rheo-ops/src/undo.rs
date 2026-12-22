//! A deliberately small working-copy undo.
//!
//! Before a plan edits files, the host records their bytes under
//! `.rheo/undo/<session>/<plan>/`. `undo` restores the latest plan only when
//! every file still has the recorded post-plan hash. Session-scoped, no
//! cross-session reach, no server claim without a restore.

use rheo_reason::json::Json;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
struct Snapshot {
    path: String,
    existed: bool,
    before_hash: String,
    after_hash: String,
}

#[derive(Debug)]
struct Manifest {
    plan_id: String,
    session: String,
    opaque: bool,
    mode: String,
    files: Vec<Snapshot>,
}

pub(crate) struct Backup {
    dir: PathBuf,
    manifest: Manifest,
}

impl Backup {
    /// Record every file the edit steps will touch. Call after approval and
    /// before the first step executes.
    pub(crate) fn capture(
        root: &Path,
        session: &str,
        plan_id: &str,
        paths: &[PathBuf],
        opaque: bool,
    ) -> Result<Self, String> {
        let dir = root.join(".rheo/undo").join(session).join(plan_id);
        fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let mut files = Vec::new();
        for (index, path) in paths.iter().enumerate() {
            let absolute = root.join(path);
            let (existed, bytes) = match fs::read(&absolute) {
                Ok(bytes) => (true, bytes),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => (false, Vec::new()),
                Err(error) => return Err(format!("{}: {error}", absolute.display())),
            };
            let before_hash = hash(&bytes);
            if existed {
                fs::write(dir.join(format!("before-{index}")), &bytes)
                    .map_err(|error| format!("{}: {error}", dir.display()))?;
            }
            files.push(Snapshot {
                path: path.to_string_lossy().into_owned(),
                existed,
                before_hash,
                after_hash: String::new(),
            });
        }
        let manifest = Manifest {
            plan_id: plan_id.to_string(),
            session: session.to_string(),
            opaque,
            mode: "files".to_string(),
            files,
        };
        let backup = Self { dir, manifest };
        backup.write()?;
        Ok(backup)
    }

    /// Snapshot the whole working tree for a plan with opaque shell steps.
    /// Build caches and VCS metadata are excluded; source and data files are
    /// kept so a shell-created or overwritten file can be restored.
    pub(crate) fn capture_tree(root: &Path, session: &str, plan_id: &str) -> Result<Self, String> {
        let dir = root.join(".rheo/undo").join(session).join(plan_id);
        fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let mut files = Vec::new();
        let mut paths = Vec::new();
        walk(root, root, &mut paths)?;
        paths.sort();
        for (index, relative) in paths.iter().enumerate() {
            let absolute = root.join(relative);
            let bytes =
                fs::read(&absolute).map_err(|error| format!("{}: {error}", absolute.display()))?;
            fs::write(dir.join(format!("before-{index}")), &bytes)
                .map_err(|error| format!("{}: {error}", dir.display()))?;
            files.push(Snapshot {
                path: relative.to_string_lossy().into_owned(),
                existed: true,
                before_hash: hash(&bytes),
                after_hash: String::new(),
            });
        }
        let manifest = Manifest {
            plan_id: plan_id.to_string(),
            session: session.to_string(),
            opaque: true,
            mode: "tree".to_string(),
            files,
        };
        let backup = Self { dir, manifest };
        backup.write()?;
        Ok(backup)
    }

    pub(crate) fn discard(self) {
        let _ = fs::remove_dir_all(self.dir);
    }

    /// Restore the captured state without the conflict check used by `undo`.
    /// This is for an aborted candidate search, not a user undo.
    pub(crate) fn restore(&self, root: &Path) -> Result<(), String> {
        for (index, file) in self.manifest.files.iter().enumerate() {
            let target = root.join(&file.path);
            if file.existed {
                let bytes = fs::read(self.dir.join(format!("before-{index}")))
                    .map_err(|error| format!("{}: {error}", self.dir.display()))?;
                if hash(&bytes) != file.before_hash {
                    return Err(format!("backup for `{}` is corrupt", file.path));
                }
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|error| format!("{}: {error}", parent.display()))?;
                }
                fs::write(&target, bytes)
                    .map_err(|error| format!("{}: {error}", target.display()))?;
            } else if target.exists() {
                fs::remove_file(&target)
                    .map_err(|error| format!("{}: {error}", target.display()))?;
            }
        }
        Ok(())
    }

    pub(crate) fn finish(&mut self, root: &Path) -> Result<(), String> {
        let mut current = std::collections::BTreeMap::new();
        if self.manifest.mode == "tree" {
            let mut paths = Vec::new();
            walk(root, root, &mut paths)?;
            for relative in paths {
                let bytes = fs::read(root.join(&relative)).unwrap_or_default();
                current.insert(relative.to_string_lossy().into_owned(), hash(&bytes));
            }
            for file in &mut self.manifest.files {
                file.after_hash = current.remove(&file.path).unwrap_or_else(|| hash(&[]));
            }
            for (path, after_hash) in current {
                self.manifest.files.push(Snapshot {
                    path,
                    existed: false,
                    before_hash: hash(&[]),
                    after_hash,
                });
            }
        } else {
            for file in &mut self.manifest.files {
                let bytes = fs::read(root.join(&file.path)).unwrap_or_default();
                file.after_hash = hash(&bytes);
            }
        }
        self.write()
    }

    fn write(&self) -> Result<(), String> {
        fs::write(self.dir.join("manifest.json"), self.render())
            .map_err(|error| format!("{}: {error}", self.dir.join("manifest.json").display()))
    }

    fn render(&self) -> String {
        let files = self
            .manifest
            .files
            .iter()
            .map(|file| {
                Json::object(vec![
                    ("path", Json::string(&file.path)),
                    ("existed", Json::bool(file.existed)),
                    ("before_hash", Json::string(&file.before_hash)),
                    ("after_hash", Json::string(&file.after_hash)),
                ])
            })
            .collect();
        Json::object(vec![
            ("plan_id", Json::string(&self.manifest.plan_id)),
            ("session", Json::string(&self.manifest.session)),
            ("opaque", Json::bool(self.manifest.opaque)),
            ("mode", Json::string(&self.manifest.mode)),
            ("files", Json::array(files)),
        ])
        .render()
    }
}

pub(crate) fn plan_id() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    format!("plan_{millis}")
}

pub(crate) fn session_id(request: Option<&str>) -> String {
    request
        .map(str::to_string)
        .or_else(|| std::env::var("RHEO_SESSION").ok())
        .filter(|session| !session.trim().is_empty())
        .unwrap_or_else(|| "default".to_string())
}

pub(crate) fn execute_undo(
    root: &Path,
    session: Option<&str>,
) -> Result<serde_json::Value, String> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    let session = session_id(session);
    let dir = root.join(".rheo/undo").join(&session);
    let Some(plan) = latest(&dir)? else {
        return Err(format!(
            "no plan to undo in session `{session}`; run a gated write first, or use git for older changes"
        ));
    };
    let manifest_path = plan.join("manifest.json");
    let manifest = fs::read_to_string(&manifest_path)
        .map_err(|error| format!("{}: {error}", manifest_path.display()))?;
    let parsed = parse(&manifest)?;
    if parsed.session != session {
        return Err(format!(
            "plan belongs to session `{}`, not `{session}`",
            parsed.session
        ));
    }
    for file in &parsed.files {
        let current = fs::read(root.join(&file.path)).unwrap_or_default();
        if !file.after_hash.is_empty() && hash(&current) != file.after_hash {
            return Err(format!(
                "conflict: `{}` changed after {}; nothing restored",
                file.path, parsed.plan_id
            ));
        }
    }
    for (index, file) in parsed.files.iter().enumerate() {
        let target = root.join(&file.path);
        if file.existed {
            let bytes = fs::read(plan.join(format!("before-{index}")))
                .map_err(|error| format!("{}: {error}", plan.display()))?;
            if hash(&bytes) != file.before_hash {
                return Err(format!("backup for `{}` is corrupt", file.path));
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("{}: {error}", parent.display()))?;
            }
            fs::write(&target, bytes).map_err(|error| format!("{}: {error}", target.display()))?;
        } else if target.exists() {
            fs::remove_file(&target).map_err(|error| format!("{}: {error}", target.display()))?;
        }
    }
    let _ = fs::remove_dir_all(&plan);
    let files: Vec<&str> = parsed.files.iter().map(|file| file.path.as_str()).collect();
    Ok(serde_json::json!({
        "status": "undone",
        "plan_id": parsed.plan_id,
        "session": session,
        "files": parsed.files.len(),
        "file_list": files,
        "mode": if parsed.mode == "tree" {
            "tree snapshot"
        } else {
            "file edits"
        },
    }))
}

pub(crate) fn render_undo(value: &serde_json::Value, json: bool) -> String {
    let plan_id = value["plan_id"].as_str().unwrap_or("");
    let session = value["session"].as_str().unwrap_or("");
    let count = value["files"].as_u64().unwrap_or(0) as usize;
    let mode = value["mode"].as_str().unwrap_or("file edits");
    if json {
        return format!(
            "{}\n",
            Json::object(vec![
                ("status", Json::string("undone")),
                ("plan_id", Json::string(plan_id)),
                ("session", Json::string(session)),
                ("files", Json::number(count)),
                ("mode", Json::string(mode)),
            ])
            .render()
        );
    }
    let mut out = format!("undo: restored {count} file(s) from {plan_id} (session {session})\n");
    if let Some(files) = value["file_list"].as_array()
        && !files.is_empty()
    {
        let joined = files
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("files: {joined}\n"));
    }
    if mode == "tree snapshot" {
        out.push_str("note: shell steps restored from the tree snapshot\n");
    }
    out
}

pub(crate) fn undo_command(args: &[String]) -> Result<ExitCode, String> {
    let mut root = PathBuf::from(".");
    let mut session = None;
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => {
                println!("usage: rheo undo [--root DIR] [--session ID] [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "--root" => {
                root = PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--root` requires a directory".to_string())?,
                );
                index += 2;
            }
            "--session" => {
                session = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--session` requires an id".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            value => return Err(format!("unknown undo argument `{value}`")),
        }
    }
    let value = execute_undo(&root, session.as_deref())?;
    print!("{}", render_undo(&value, json));
    Ok(ExitCode::SUCCESS)
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_symlink()
        {
            continue;
        }
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            if matches!(
                name.as_ref(),
                ".git"
                    | ".rheo"
                    | "target"
                    | "node_modules"
                    | ".venv"
                    | "dist"
                    | "build"
                    | ".next"
                    | ".cache"
            ) {
                continue;
            }
            walk(root, &path, out)?;
        } else if path.starts_with(root.join(".rheo")) {
            continue;
        } else {
            out.push(
                path.strip_prefix(root)
                    .map_err(|error| error.to_string())?
                    .to_path_buf(),
            );
        }
    }
    Ok(())
}

fn latest(dir: &Path) -> Result<Option<PathBuf>, String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("{}: {error}", dir.display())),
    };
    let mut plans = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            plans.push(entry.path());
        }
    }
    plans.sort();
    Ok(plans.pop())
}

fn parse(input: &str) -> Result<Manifest, String> {
    let value: serde_json::Value =
        serde_json::from_str(input).map_err(|error| error.to_string())?;
    let files = value
        .get("files")
        .and_then(|files| files.as_array())
        .ok_or_else(|| "manifest has no files".to_string())?
        .iter()
        .map(|file| {
            Ok(Snapshot {
                path: file
                    .get("path")
                    .and_then(|path| path.as_str())
                    .ok_or_else(|| "file path".to_string())?
                    .to_string(),
                existed: file
                    .get("existed")
                    .and_then(|existed| existed.as_bool())
                    .unwrap_or(false),
                before_hash: file
                    .get("before_hash")
                    .and_then(|hash| hash.as_str())
                    .unwrap_or("")
                    .to_string(),
                after_hash: file
                    .get("after_hash")
                    .and_then(|hash| hash.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Manifest {
        plan_id: value
            .get("plan_id")
            .and_then(|plan| plan.as_str())
            .ok_or_else(|| "manifest has no plan id".to_string())?
            .to_string(),
        session: value
            .get("session")
            .and_then(|session| session.as_str())
            .unwrap_or("default")
            .to_string(),
        opaque: value
            .get("opaque")
            .and_then(|opaque| opaque.as_bool())
            .unwrap_or(false),
        mode: value
            .get("mode")
            .and_then(|mode| mode.as_str())
            .unwrap_or("files")
            .to_string(),
        files,
    })
}

fn hash(bytes: &[u8]) -> String {
    // FNV-1a, the project's small stable hash.
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}
