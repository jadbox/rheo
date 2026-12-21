//! Daily trace log shared by MCP, CLI, and OpenAI-compatible service.
//!
//! The trace stores full request parameters, a 144-character sample, and a
//! plain-text sidecar with the full output (`raw_answer_file`). It is enabled
//! by default at `~/.cache/rheo/trace/`, rotates daily, and deletes earlier
//! days before appending today's first event. `RHEO_TRACE_LOG=0` disables it;
//! any other value is a directory override.

use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const SAMPLE_CHARS: usize = 144;
const DEFAULT_DIR: &str = ".cache/rheo/trace";
static RAW_SEQ: AtomicU64 = AtomicU64::new(0);

/// First `SAMPLE_CHARS` Unicode scalar values of an output.
pub fn sample(text: &str) -> String {
    text.chars().take(SAMPLE_CHARS).collect()
}

/// Trace directory, or `None` when `RHEO_TRACE_LOG=0`.
pub fn dir() -> Option<PathBuf> {
    match std::env::var("RHEO_TRACE_LOG").ok().as_deref() {
        Some("0") => None,
        Some("1") | Some("") | None => std::env::var_os("HOME")
            .map(|home| PathBuf::from(home).join(DEFAULT_DIR)),
        Some(path) => Some(PathBuf::from(path)),
    }
}

/// UTC calendar day for a Unix timestamp, `YYYY-MM-DD`.
pub fn day_name(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Today's trace file path without creating it.
pub fn today_path() -> Option<PathBuf> {
    let dir = dir()?;
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    Some(dir.join(format!("trace-{}.jsonl", day_name(secs))))
}

/// Append one trace event. Earlier daily files are removed first.
pub fn log(
    surface: &str,
    method: &str,
    params: &Value,
    output: &str,
    error: bool,
    ms: u128,
) {
    let Some(dir) = dir() else {
        return;
    };
    if fs::create_dir_all(&dir).is_err() {
        return;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let day = day_name(secs);
    let today = format!("trace-{day}.jsonl");
    prune_old(&dir, &today, &day);
    let path = dir.join(&today);
    let raw_file = write_raw(&dir, &day, output, now);
    let mut record = json!({
        "ts": secs,
        "ts_ms": secs.saturating_mul(1000).saturating_add(now.subsec_millis() as u64),
        "surface": surface,
        "method": method,
        "params": params,
        "output_sample": sample(output),
        "output_chars": output.chars().count(),
        "raw_answer_file": raw_file.map(|path| path.to_string_lossy().into_owned()),
        "error": error,
        "ms": ms,
    })
    .to_string()
    .into_bytes();
    record.push(b'\n');
    append_record(&path, &record);
}

/// Append one JSONL line under an exclusive lock and in one write. CLI and
/// MCP processes share the daily file; separate line and newline writes
/// interleaved into concatenated JSON objects.
fn append_record(path: &Path, record: &[u8]) {
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let _ = file.lock();
    let _ = file.write_all(record);
}

/// The full output as plain text beside the JSONL metadata; a debugging aid
/// that keeps the sampled row small and unescaped in the sidecar file.
fn write_raw(dir: &Path, day: &str, output: &str, now: std::time::Duration) -> Option<PathBuf> {
    let raw_dir = dir.join("raw");
    fs::create_dir_all(&raw_dir).ok()?;
    let seq = RAW_SEQ.fetch_add(1, Ordering::Relaxed);
    let stamp = now.as_millis();
    let name = format!("raw-{day}-{stamp}-{}-{seq}.txt", std::process::id());
    let path = raw_dir.join(name);
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
        .ok()?;
    file.write_all(output.as_bytes()).ok()?;
    Some(path)
}

fn prune_old(dir: &Path, today: &str, day: &str) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name.starts_with("trace-") && name.ends_with(".jsonl") && name != today {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    let raw_dir = dir.join("raw");
    let keep = format!("raw-{day}-");
    if let Ok(entries) = fs::read_dir(raw_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name.starts_with("raw-") && !name.starts_with(&keep) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_is_limited_to_144_characters() {
        let long = "x".repeat(300);
        assert_eq!(sample(&long).chars().count(), SAMPLE_CHARS);
        let unicode = "é".repeat(200);
        assert_eq!(sample(&unicode).chars().count(), SAMPLE_CHARS);
        assert_eq!(sample("short"), "short");
    }

    #[test]
    fn day_name_formats_utc_calendar_days() {
        assert_eq!(day_name(0), "1970-01-01");
        assert_eq!(day_name(86_400), "1970-01-02");
        assert_eq!(day_name(1_797_357_279), "2026-12-15");
    }

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn concurrent_trace_appends_stay_valid_jsonl() {
        let _guard = ENV_LOCK.lock().expect("env lock");
        let dir = std::env::temp_dir().join(format!("rheo-trace-append-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let previous = std::env::var_os("RHEO_TRACE_LOG");
        unsafe { std::env::set_var("RHEO_TRACE_LOG", &dir) };
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_secs();
        let path = dir.join(format!("trace-{}.jsonl", day_name(now)));
        let workers: Vec<_> = (0..8)
            .map(|worker| {
                std::thread::spawn(move || {
                    for index in 0..25 {
                        let params = json!({
                            "worker": worker,
                            "index": index,
                            "pad": "x".repeat(4096),
                        });
                        log("test", "concurrent", &params, "ok", false, 1);
                    }
                })
            })
            .collect();
        for worker in workers {
            worker.join().expect("worker");
        }
        match previous {
            Some(value) => unsafe { std::env::set_var("RHEO_TRACE_LOG", value) },
            None => unsafe { std::env::remove_var("RHEO_TRACE_LOG") },
        }
        let text = fs::read_to_string(&path).expect("trace file");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 200, "one line per event");
        for line in lines {
            let row: Value =
                serde_json::from_str(line).unwrap_or_else(|error| panic!("{error}: {line}"));
            assert_eq!(row["method"], "concurrent");
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
