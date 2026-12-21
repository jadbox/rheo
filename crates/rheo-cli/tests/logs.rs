//! `rheo logs tail`: today's trace log, substring filter, and follow mode.

use serde_json::Value;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn run(args: &[&str], envs: &[(&str, &Path)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rheo"));
    command.args(args);
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("rheo runs")
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-logs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn daily_log(dir: &Path) -> PathBuf {
    let files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("trace-") && name.ends_with(".jsonl"))
        })
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    files[0].clone()
}

#[test]
fn cli_trace_logs_full_args_and_output_sample_and_logs_tail_filters() {
    let trace = scratch("cli");
    std::fs::write(trace.join("trace-2000-01-01.jsonl"), "{}\n").unwrap();
    std::fs::create_dir_all(trace.join("raw")).unwrap();
    std::fs::write(trace.join("raw/raw-2000-01-01-old.txt"), "old").unwrap();
    let version = run(&["version"], &[("RHEO_TRACE_LOG", &trace)]);
    assert!(version.status.success());
    let stdout = String::from_utf8_lossy(&version.stdout);
    assert!(stdout.contains("rheo"), "{stdout}");
    assert!(!trace.join("trace-2000-01-01.jsonl").exists());
    assert!(!trace.join("raw/raw-2000-01-01-old.txt").exists());
    let path = daily_log(&trace);
    let rows: Vec<Value> = std::fs::read_to_string(&path)
        .unwrap()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let row = rows
        .iter()
        .find(|row| row["surface"] == "cli" && row["method"] == "version")
        .unwrap_or_else(|| panic!("missing cli trace: {rows:?}"));
    assert_eq!(row["params"], serde_json::json!(["version"]));
    assert!(
        row["output_sample"]
            .as_str()
            .is_some_and(|s| s.contains("rheo"))
    );
    assert!(
        row["output_sample"]
            .as_str()
            .is_some_and(|s| s.chars().count() <= 144)
    );
    let raw_file = row["raw_answer_file"].as_str().expect("raw answer file");
    let raw = std::fs::read_to_string(raw_file).expect("raw answer text");
    assert!(raw.contains("rheo"), "{raw}");
    assert_eq!(
        raw.chars().count() as u64,
        row["output_chars"].as_u64().expect("output chars")
    );

    let tailed = run(&["logs", "tail", "version"], &[("RHEO_TRACE_LOG", &trace)]);
    assert!(tailed.status.success());
    let text = String::from_utf8_lossy(&tailed.stdout);
    assert!(text.contains("\"method\":\"version\""), "{text}");
    assert!(!text.contains("initialize"), "{text}");
    let missing = run(
        &["logs", "tail", "no-such-token"],
        &[("RHEO_TRACE_LOG", &trace)],
    );
    assert!(missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stdout).trim().is_empty());
    let _ = std::fs::remove_dir_all(&trace);
}

#[test]
fn logs_tail_follows_appended_events() {
    let trace = scratch("follow");
    let version = run(&["version"], &[("RHEO_TRACE_LOG", &trace)]);
    assert!(version.status.success());
    let path = daily_log(&trace);
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["logs", "tail", "follow-probe", "-f"])
        .env("RHEO_TRACE_LOG", &trace)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn logs tail -f");
    std::thread::sleep(std::time::Duration::from_millis(250));
    let mut file = OpenOptions::new().append(true).open(&path).unwrap();
    writeln!(file, "{{\"method\":\"follow-probe\",\"surface\":\"cli\"}}").unwrap();
    file.flush().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(400));
    let _ = child.kill();
    let output = child.wait_with_output().expect("follow output");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("follow-probe"), "{text}");
    let _ = std::fs::remove_dir_all(&trace);
}
