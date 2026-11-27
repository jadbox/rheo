//! Process and machine measurements shared by the benchmark binaries.
//!
//! These are observation helpers, not engine semantics. Keeping one copy keeps
//! the JSON reports comparable across binaries.

use crate::json::Json;
use std::time::Duration;

/// Peak resident set size (`VmHWM`) in KiB.
pub fn peak_rss_kb() -> u64 {
    status_kb("VmHWM:")
}

/// Current resident set size (`VmRSS`) in KiB.
pub fn current_rss_kb() -> u64 {
    status_kb("VmRSS:")
}

fn status_kb(field: &str) -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix(field))
                .and_then(|line| line.split_whitespace().next())
                .and_then(|kb| kb.parse().ok())
        })
        .unwrap_or(0)
}

/// Nearest-rank percentile in nanoseconds. Empty samples return 0.
pub fn percentile(samples: &[Duration], p: f64) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    let index = ((samples.len() - 1) as f64 * p).round() as usize;
    samples[index].as_nanos() as u64
}

pub fn machine_json() -> Json {
    Json::object(vec![
        ("os", Json::string(std::env::consts::OS)),
        ("arch", Json::string(std::env::consts::ARCH)),
        ("cpu", Json::string(cpu_model())),
        ("ram_gb", Json::float(ram_gb())),
        ("rustc", Json::string(rustc_version())),
    ])
}

pub fn git_commit() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|commit| commit.trim().to_string())
        .filter(|commit| !commit.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("model name"))
                .and_then(|line| line.split_once(':'))
                .map(|(_, value)| value.trim().to_string())
        })
        .unwrap_or_else(|| "unknown".to_string())
}

fn ram_gb() -> f64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("MemTotal:"))
                .and_then(|line| line.split_whitespace().next())
                .and_then(|kb| kb.parse::<f64>().ok())
        })
        .map_or(0.0, |kb| kb / 1024.0 / 1024.0)
}

fn rustc_version() -> String {
    std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|version| version.trim().to_string())
        .filter(|version| !version.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn process_and_machine_measurements_are_reported() {
        assert!(peak_rss_kb() > 0);
        assert!(current_rss_kb() > 0);
        assert_eq!(percentile(&[], 0.5), 0);
        let samples: Vec<Duration> = (1..=10).map(Duration::from_millis).collect();
        assert_eq!(percentile(&samples, 0.5), 6_000_000);
        assert_eq!(percentile(&samples, 1.0), 10_000_000);
        let machine = machine_json().render();
        assert!(machine.contains("\"os\""), "{machine}");
        assert!(!git_commit().is_empty());
    }
}
