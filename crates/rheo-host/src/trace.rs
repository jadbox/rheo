//! Daily trace log shared by MCP, CLI, and OpenAI-compatible service.
//!
//! The trace stores full request parameters and a 144-character sample of the
//! output. It is enabled by default at `~/.cache/rheo/trace/`, rotates daily,
//! and deletes earlier days before appending today's first event.
//! `RHEO_TRACE_LOG=0` disables it; any other value is a directory override.

use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const SAMPLE_CHARS: usize = 144;
const DEFAULT_DIR: &str = ".cache/rheo/trace";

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
    let today = format!("trace-{}.jsonl", day_name(secs));
    prune_old(&dir, &today);
    let path = dir.join(&today);
    let line = json!({
        "ts": secs,
        "ts_ms": secs.saturating_mul(1000).saturating_add(now.subsec_millis() as u64),
        "surface": surface,
        "method": method,
        "params": params,
        "output_sample": sample(output),
        "output_chars": output.chars().count(),
        "error": error,
        "ms": ms,
    })
    .to_string();
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(line.as_bytes());
        let _ = file.write_all(b"\n");
    }
}

fn prune_old(dir: &Path, today: &str) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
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
}
