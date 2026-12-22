//! The shared vision server: one fixed-port `llama-server` for every Rheo
//! image request, reused across processes and shut down by a detached reaper.
//!
//! Leases make the lifecycle crash-safe: every image request holds an
//! `active/<pid>` file; an MCP image call also names its long-lived session
//! (`RHEO_VISION_SESSION`), so a killed MCP stops the server without orphaning
//! a 5 GB child. The reaper prunes dead PIDs and stops the server after
//! `RHEO_VISION_IDLE_SECS` (default 120) of no active lease.
//!
//! Every llama.cpp image/video call takes one of two global inspection slots
//! under `<vision-dir>/queue`. The queue is file-backed so every Rheo process
//! shares the cap; extra calls wait in FIFO order until a slot frees.

use crate::image::{command_exists, env_path, vision_setting};
use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind;
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

const PORT: u16 = 8936;
const IDLE: u64 = 120;
const MAX_PARALLEL_INSPECTIONS: usize = 2;
const START_ATTEMPTS: usize = 4;
const START_RETRY: Duration = Duration::from_secs(1);
const QUEUE_POLL: Duration = Duration::from_millis(50);
static QUEUE_ENTRIES: AtomicU64 = AtomicU64::new(0);
const SERVER_BIN: &str = "llama-server";

pub(crate) struct Lease {
    active: Option<PathBuf>,
}

impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(path) = &self.active {
            let _ = fs::remove_file(path);
        }
    }
}

/// One global llama.cpp inspection slot, held for the duration of the call.
pub(crate) struct InspectSlot {
    path: PathBuf,
    _lock: File,
}

impl Drop for InspectSlot {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Wait in the global FIFO queue until fewer than two llama.cpp inspection
/// calls are active, then return the held slot guard.
pub(crate) fn acquire_inspect_slot() -> Result<InspectSlot, String> {
    acquire_inspect_slot_in(&dir())
}

fn acquire_inspect_slot_in(base: &Path) -> Result<InspectSlot, String> {
    let queue = base.join("queue");
    fs::create_dir_all(&queue).map_err(|error| format!("{}: {error}", queue.display()))?;
    let nonce = QUEUE_ENTRIES.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp = queue.join(format!(".{pid}-{nonce}.tmp"));
    let file = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(&tmp)
        .map_err(|error| format!("{}: {error}", tmp.display()))?;
    if let Err(error) = flock(&file, libc::LOCK_EX) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("{}: {error}", tmp.display()));
    }
    let published = (|| -> Result<PathBuf, String> {
        let lock_path = queue.join(".lock");
        let lock_file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .map_err(|error| format!("{}: {error}", lock_path.display()))?;
        flock(&lock_file, libc::LOCK_EX)
            .map_err(|error| format!("{}: {error}", lock_path.display()))?;
        let seq_path = queue.join(".seq");
        let next = fs::read_to_string(&seq_path)
            .ok()
            .and_then(|text| text.trim().parse::<u64>().ok())
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("vision queue sequence exhausted")?;
        let path = queue.join(format!("{next:020}.entry"));
        fs::write(&seq_path, next.to_string())
            .map_err(|error| format!("{}: {error}", seq_path.display()))?;
        fs::rename(&tmp, &path).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(path)
    })();
    let path = match published {
        Ok(path) => path,
        Err(error) => {
            let _ = fs::remove_file(&tmp);
            return Err(error);
        }
    };
    loop {
        match live_before(&queue, &path) {
            Ok(before) if before < MAX_PARALLEL_INSPECTIONS => {
                return Ok(InspectSlot { path, _lock: file });
            }
            Ok(_) => std::thread::sleep(QUEUE_POLL),
            Err(error) => {
                let _ = fs::remove_file(&path);
                return Err(error);
            }
        }
    }
}

fn live_before(queue: &Path, target: &Path) -> Result<usize, String> {
    let mut entries: Vec<PathBuf> = fs::read_dir(queue)
        .map_err(|error| format!("{}: {error}", queue.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".entry"))
        })
        .collect();
    entries.sort();
    let mut live = 0;
    for entry in entries {
        if entry == target {
            return Ok(live);
        }
        if entry_taken(&entry)? {
            live += 1;
            if live >= MAX_PARALLEL_INSPECTIONS {
                return Ok(live);
            }
        }
    }
    Err(format!(
        "vision queue entry disappeared: {}",
        target.display()
    ))
}

/// True while another live request holds this entry's flock. A free lock
/// means the owner died or finished without unlinking; prune it.
fn entry_taken(path: &Path) -> Result<bool, String> {
    let file = match OpenOptions::new().read(true).write(true).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    match flock(&file, libc::LOCK_EX | libc::LOCK_NB) {
        Ok(()) => {
            let _ = fs::remove_file(path);
            Ok(false)
        }
        Err(error) if error.kind() == ErrorKind::WouldBlock => Ok(true),
        Err(error) => Err(format!("{}: {error}", path.display())),
    }
}

fn flock(file: &File, operation: libc::c_int) -> std::io::Result<()> {
    loop {
        let result = unsafe { libc::flock(file.as_raw_fd(), operation) };
        if result == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.kind() == ErrorKind::Interrupted {
            continue;
        }
        return Err(error);
    }
}

/// Ensure the shared server is up and register this request as an active lease.
pub(crate) fn lease() -> Result<(String, Lease), String> {
    let url = ensure()?;
    let dir = dir();
    let active = dir.join("active");
    fs::create_dir_all(&active).map_err(|error| format!("{}: {error}", active.display()))?;
    let path = active.join(std::process::id().to_string());
    fs::write(&path, b"").map_err(|error| format!("{}: {error}", path.display()))?;
    if let Some(session) = std::env::var_os("RHEO_VISION_SESSION") {
        let sessions = dir.join("sessions");
        let _ = fs::create_dir_all(&sessions);
        let _ = fs::write(sessions.join(session), b"");
        let _ = fs::write(dir.join("session_seen"), b"");
    }
    touch(&dir);
    Ok((url, Lease { active: Some(path) }))
}

/// The hidden `rheo vision-reaper` entry. Returns `None` for a normal command.
pub(crate) fn maybe_command(args: &[String]) -> Result<Option<ExitCode>, String> {
    if args.first().map(String::as_str) != Some("vision-reaper") {
        return Ok(None);
    }
    let dir = flag(args, "--dir").ok_or("vision-reaper: --dir is required")?;
    let idle = flag(args, "--idle")
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .unwrap_or(IDLE);
    reap(Path::new(&dir), idle)?;
    Ok(Some(ExitCode::SUCCESS))
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|at| args.get(at + 1))
        .cloned()
}

fn dir() -> PathBuf {
    if let Some(dir) = vision_setting("RHEO_VISION_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".cache").join("rheo").join("vision")
}

fn port() -> u16 {
    vision_setting("RHEO_VISION_PORT")
        .and_then(|value| value.parse::<u16>().ok())
        .filter(|port| *port > 0)
        .unwrap_or(PORT)
}

fn url() -> String {
    format!("http://127.0.0.1:{}", port())
}

fn idle() -> u64 {
    vision_setting("RHEO_VISION_IDLE_SECS")
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .unwrap_or(IDLE)
}

fn external() -> Option<String> {
    vision_setting("RHEO_VISION_URL").map(|url| url.trim_end_matches('/').to_string())
}

fn ensure() -> Result<String, String> {
    if let Some(url) = external() {
        return Ok(url);
    }
    let dir = dir();
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let url = url();
    if healthy(&url) {
        require_vision(&url)?;
        touch(&dir);
        ensure_reaper(&dir);
        return Ok(url);
    }
    let lock = dir.join("startup");
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        if healthy(&url) {
            require_vision(&url)?;
            touch(&dir);
            ensure_reaper(&dir);
            return Ok(url);
        }
        match fs::create_dir(&lock) {
            Ok(()) => {
                if healthy(&url) {
                    require_vision(&url)?;
                    let _ = fs::remove_dir_all(&lock);
                    touch(&dir);
                    ensure_reaper(&dir);
                    return Ok(url);
                }
                let result = start_server(&dir, &url);
                let _ = fs::remove_dir_all(&lock);
                result?;
                if let Err(error) = require_vision(&url) {
                    // Do not leave a server we just started without a
                    // projector (or without a readable guard) behind.
                    if let Some(pid) = read_pid(&dir.join("server.pid")) {
                        stop(&dir, pid);
                    }
                    return Err(error);
                }
                touch(&dir);
                ensure_reaper(&dir);
                return Ok(url);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if stale(&lock) {
                    let _ = fs::remove_dir_all(&lock);
                    continue;
                }
                if Instant::now() > deadline {
                    return Err(format!(
                        "timed out waiting for the shared vision server at {url}"
                    ));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => return Err(format!("{}: {error}", lock.display())),
        }
    }
}

fn stale(path: &Path) -> bool {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_some_and(|age| age > Duration::from_secs(90))
}

fn touch(dir: &Path) {
    let _ = fs::write(dir.join("last_used"), b"");
}

fn start_server(dir: &Path, url: &str) -> Result<(), String> {
    let bin = vision_setting("RHEO_VISION_SERVER_BIN").unwrap_or_else(|| SERVER_BIN.to_string());
    if !command_exists(&bin) {
        return Err(format!(
            "the shared vision server needs `{bin}` (install llama.cpp; or set RHEO_VISION_SERVER_BIN, RHEO_VISION_URL, or RHEO_VISION_SERVER=0 for the one-shot CLI)"
        ));
    }
    // No machine default: each asset is named by a RHEO_VISION_* variable. An
    // unset model or projector refuses by name; an unset draft disables MTP.
    let model = env_path("RHEO_VISION_MODEL");
    let mmproj = env_path("RHEO_VISION_MMPROJ");
    let draft = match vision_setting("RHEO_VISION_DRAFT") {
        Some(path) if matches!(path.as_str(), "0" | "off") => None,
        Some(path) => Some(path),
        None => None,
    };
    let mut missing = Vec::new();
    match &model {
        Some(path) if path.is_file() => {}
        Some(path) => missing.push(format!(
            "model `{}` (set RHEO_VISION_MODEL)",
            path.display()
        )),
        None => missing.push("model (set RHEO_VISION_MODEL)".to_string()),
    }
    match &mmproj {
        Some(path) if path.is_file() => {}
        Some(path) => missing.push(format!(
            "mmproj `{}` (set RHEO_VISION_MMPROJ)",
            path.display()
        )),
        None => missing.push("mmproj (set RHEO_VISION_MMPROJ)".to_string()),
    }
    if let Some(path) = &draft
        && !Path::new(path).is_file()
    {
        missing.push(format!("draft `{path}` (set RHEO_VISION_DRAFT)"));
    }
    if !missing.is_empty() {
        return Err(format!(
            "the shared vision server needs Gemma-4-12B:\n  missing {}",
            missing.join("\n  missing ")
        ));
    }
    let model = model.expect("validated above").display().to_string();
    let mmproj = mmproj.expect("validated above").display().to_string();
    let log_path = dir.join("server.log");
    let mut command = Command::new(&bin);
    command.args(["-m", &model, "--mmproj", &mmproj]);
    if let Some(draft) = &draft {
        command.args([
            "--model-draft",
            draft,
            "--spec-type",
            "draft-mtp",
            "--spec-draft-n-max",
            "2",
        ]);
    }
    // The server's slot count and the file queue cap share one constant so a
    // single request per session and two concurrent images both land in a
    // real decode slot instead of queueing behind one.
    let parallel = MAX_PARALLEL_INSPECTIONS.to_string();
    command.args([
        "--host",
        "127.0.0.1",
        "--port",
        &port().to_string(),
        "-ngl",
        "99",
        "-fa",
        "on",
        "-c",
        "32768",
        "-ub",
        "2048",
        "-b",
        "2048",
        "--chat-template-kwargs",
        "{\"enable_thinking\":false}",
        "--image-min-tokens",
        "1024",
        "--video-fps",
        "6",
        "--cache-reuse",
        "256",
        "--parallel",
        &parallel,
        "--cont-batching",
    ]);
    command.stdin(Stdio::null());
    detach(&mut command)?;
    'start: for attempt in 1..=START_ATTEMPTS {
        let log_offset = fs::metadata(&log_path).map(|meta| meta.len()).unwrap_or(0);
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .map_err(|error| format!("{}: {error}", log_path.display()))?;
        command.stdout(log.try_clone().map_err(|error| error.to_string())?);
        command.stderr(log);
        let mut child = command.spawn().map_err(|error| format!("{bin}: {error}"))?;
        fs::write(dir.join("server.pid"), child.id().to_string())
            .map_err(|error| format!("{}: {error}", dir.join("server.pid").display()))?;
        for _ in 0..600 {
            if healthy(url) {
                return Ok(());
            }
            if let Ok(Some(status)) = child.try_wait() {
                let _ = fs::remove_file(dir.join("server.pid"));
                if healthy(url) {
                    return Ok(());
                }
                let log = fs::read(&log_path).unwrap_or_default();
                let start = usize::try_from(log_offset).unwrap_or(log.len());
                let tail = log.get(start..).unwrap_or_default();
                if attempt < START_ATTEMPTS && startup_oom(tail) {
                    // A previous server may still be releasing VRAM. Retry
                    // briefly instead of surfacing a transient OOM to the call.
                    std::thread::sleep(START_RETRY);
                    continue 'start;
                }
                return Err(format!(
                    "llama-server exited ({status}); see {}",
                    log_path.display()
                ));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = child.kill();
        let _ = fs::remove_file(dir.join("server.pid"));
        return Err(format!(
            "llama-server did not become healthy in 60s; see {}",
            log_path.display()
        ));
    }
    Err(format!(
        "llama-server failed to start after {START_ATTEMPTS} attempts; see {}",
        log_path.display()
    ))
}

fn startup_oom(log: &[u8]) -> bool {
    let text = String::from_utf8_lossy(log).to_ascii_lowercase();
    text.contains("out of memory")
        || text.contains("unable to allocate cuda")
        || text.contains("failed to allocate cuda")
}

fn ensure_reaper(dir: &Path) {
    let pid_file = dir.join("reaper.pid");
    if let Some(pid) = read_pid(&pid_file)
        && alive(pid)
    {
        return;
    }
    let Some(exe) = reaper_path() else {
        eprintln!("vision: reaper unavailable: no executable path");
        return;
    };
    let Ok(log) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("reaper.log"))
    else {
        eprintln!("vision: reaper unavailable: cannot open reaper.log");
        return;
    };
    let mut command = Command::new(&exe);
    command.args([
        "vision-reaper",
        "--dir",
        &dir.display().to_string(),
        "--idle",
        &idle().to_string(),
    ]);
    command.stdin(Stdio::null());
    let Ok(stdout) = log.try_clone() else {
        eprintln!("vision: reaper unavailable: cannot clone log");
        return;
    };
    command.stdout(stdout);
    command.stderr(log);
    if let Err(error) = detach(&mut command) {
        eprintln!("vision: reaper unavailable: {error}");
        return;
    }
    // A rebuild can replace the executable path between current_exe() and
    // spawn(); retry briefly, then let the image request proceed without a
    // reaper rather than turning a lifecycle helper into a 500.
    let mut child = None;
    for attempt in 0..3 {
        match command.spawn() {
            Ok(pid) => {
                child = Some(pid);
                break;
            }
            Err(error) if attempt < 2 => {
                eprintln!(
                    "vision: reaper spawn retry {} ({}): {error}",
                    attempt + 1,
                    exe.display()
                );
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(error) => {
                eprintln!("vision: reaper unavailable ({}): {error}", exe.display());
                return;
            }
        }
    }
    let Some(child) = child else {
        return;
    };
    if let Err(error) = fs::write(&pid_file, child.id().to_string()) {
        eprintln!("vision: reaper pid unavailable: {error}");
    }
}

/// The current executable, an explicit `RHEO_BIN`, or `rheo` on `PATH`. A
/// build may briefly remove the running path; the fallback keeps the reaper
/// best-effort instead of failing the image request.
fn reaper_path() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe()
        && exe.is_file()
    {
        return Some(exe);
    }
    if let Some(bin) = std::env::var_os("RHEO_BIN").map(PathBuf::from)
        && bin.is_file()
    {
        return Some(bin);
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join("rheo"))
        .find(|candidate| candidate.is_file())
}

fn detach(command: &mut Command) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    // A new session leaves the server and the reaper alive after this CLI
    // process exits; the reaper, not the starter, owns shutdown.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    Ok(())
}

/// A healthy port may be another `llama-server` without the projector; the
/// model then answers image requests with a 500. Name the conflict instead.
fn require_vision(url: &str) -> Result<(), String> {
    let output = Command::new("curl")
        .args(["-s", "--max-time", "1", &format!("{url}/props")])
        .output()
        .map_err(|error| format!("cannot check {url}/props: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "cannot verify image support at {url}/props (curl exited {}); stop the server or set RHEO_VISION_URL",
            output.status.code().unwrap_or(-1)
        ));
    }
    let props = String::from_utf8_lossy(&output.stdout);
    if props_says_no_vision(&props) {
        return Err(format!(
            "the server at {url} has no image support (another llama-server may hold the port without --mmproj); stop it or set RHEO_VISION_PORT"
        ));
    }
    Ok(())
}

/// Parse `/props` instead of matching a substring: whitespace, field order,
/// or a pretty-printed body must not hide `"vision": false`.
fn props_says_no_vision(props: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(props)
        .ok()
        .and_then(|value| value.get("vision").and_then(serde_json::Value::as_bool))
        == Some(false)
}

fn healthy(url: &str) -> bool {
    Command::new("curl")
        .args(["-s", "--max-time", "1", &format!("{url}/health")])
        .output()
        .map(|output| {
            output.status.success()
                && String::from_utf8_lossy(&output.stdout).contains("\"status\":\"ok\"")
        })
        .unwrap_or(false)
}

fn read_pid(path: &Path) -> Option<i32> {
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn alive(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}

fn live_count(dir: &Path, name: &str) -> usize {
    let path = dir.join(name);
    let Ok(entries) = fs::read_dir(&path) else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| {
            entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<i32>().ok())
        })
        .filter(|pid| alive(*pid))
        .count()
}

fn prune(dir: &Path, name: &str) {
    let path = dir.join(name);
    let Ok(entries) = fs::read_dir(&path) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|name| name.parse::<i32>().ok()) else {
            continue;
        };
        if !alive(pid) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn idle_done(dir: &Path, idle: u64) -> bool {
    fs::metadata(dir.join("last_used"))
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|modified| SystemTime::now().duration_since(modified).ok())
        .is_none_or(|age| age >= Duration::from_secs(idle))
}

fn reap(dir: &Path, idle: u64) -> Result<(), String> {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let Some(server) = read_pid(&dir.join("server.pid")) else {
            cleanup(dir);
            return Ok(());
        };
        if !alive(server) {
            cleanup(dir);
            return Ok(());
        }
        prune(dir, "active");
        prune(dir, "sessions");
        let leases = live_count(dir, "active");
        let sessions = live_count(dir, "sessions");
        if leases == 0 && idle_done(dir, idle) {
            stop(dir, server);
            return Ok(());
        }
        if leases == 0 && sessions == 0 && dir.join("session_seen").exists() {
            stop(dir, server);
            return Ok(());
        }
    }
}

fn stop(dir: &Path, pid: i32) {
    unsafe {
        libc::kill(pid, libc::SIGTERM);
    }
    for _ in 0..30 {
        if !alive(pid) {
            cleanup(dir);
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    unsafe {
        libc::kill(pid, libc::SIGKILL);
    }
    cleanup(dir);
}

fn cleanup(dir: &Path) {
    for name in ["server.pid", "reaper.pid", "last_used", "session_seen"] {
        let _ = fs::remove_file(dir.join(name));
    }
    for name in ["active", "sessions", "startup"] {
        let _ = fs::remove_dir_all(dir.join(name));
    }
}

#[cfg(test)]
mod tests {
    use super::{acquire_inspect_slot_in, props_says_no_vision, startup_oom};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    fn queue_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rheo-vision-queue-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("queue fixture");
        dir
    }

    fn entry_count(dir: &Path) -> usize {
        fs::read_dir(dir.join("queue"))
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok())
                    .filter(|entry| {
                        entry
                            .file_name()
                            .to_str()
                            .is_some_and(|name| name.ends_with(".entry"))
                    })
                    .count()
            })
            .unwrap_or(0)
    }

    #[test]
    fn two_inspections_run_and_a_third_waits_in_the_global_queue() {
        let dir = queue_dir("two");
        let first = acquire_inspect_slot_in(&dir).expect("first slot");
        let second = acquire_inspect_slot_in(&dir).expect("second slot");
        assert_eq!(entry_count(&dir), 2);

        let (started_tx, started_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let worker_dir = dir.clone();
        let worker = thread::spawn(move || {
            started_tx.send(()).expect("started");
            let slot = acquire_inspect_slot_in(&worker_dir).expect("third slot");
            done_tx.send(slot).expect("done");
        });
        started_rx.recv().expect("worker started");
        for _ in 0..100 {
            if entry_count(&dir) == 3 {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(entry_count(&dir), 3, "third request must be enqueued");
        assert!(
            done_rx.recv_timeout(Duration::from_millis(200)).is_err(),
            "third request ran while both slots were held"
        );

        drop(first);
        let third = done_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("third admitted");
        assert_eq!(entry_count(&dir), 2);
        drop(third);
        drop(second);
        worker.join().expect("worker");
        assert_eq!(entry_count(&dir), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stale_queue_entry_is_pruned_without_taking_a_slot() {
        let dir = queue_dir("stale");
        let queue = dir.join("queue");
        fs::create_dir_all(&queue).expect("queue");
        fs::write(queue.join(".seq"), "100").expect("seq");
        let stale = queue.join(format!("{:020}.entry", 99));
        fs::write(&stale, b"").expect("stale entry");

        let first = acquire_inspect_slot_in(&dir).expect("first slot");
        let second = acquire_inspect_slot_in(&dir).expect("second slot");
        assert!(!stale.exists(), "stale entry must be pruned");
        drop(first);
        drop(second);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_cuda_oom_startup_is_transient() {
        assert!(startup_oom(
            b"ggml_backend_cuda_buffer_type_alloc_buffer: allocating 6390.19 MiB on device 0: cudaMalloc failed: out of memory\n"
        ));
        assert!(startup_oom(
            b"llama_model_load: error loading model: unable to allocate CUDA0 buffer\n"
        ));
        assert!(startup_oom(
            b"failed to allocate CUDA0 buffer of size 6700597504\n"
        ));
        assert!(!startup_oom(b"address already in use\n"));
        assert!(!startup_oom(b""));
    }

    #[test]
    fn the_props_json_decides_vision_not_a_substring() {
        assert!(props_says_no_vision(r#"{"vision": false}"#));
        assert!(props_says_no_vision(
            "{\n  \"vision\": false,\n  \"model\": \"text-only\"\n}"
        ));
        assert!(!props_says_no_vision(r#"{"vision": true}"#));
        assert!(!props_says_no_vision(r#"{"model": "no-field"}"#));
        assert!(!props_says_no_vision("not json"));
    }
}
