//! One declarative oracle runner and replayable witness for every gate.

use crate::session::{ProjectSession, content_digest};
use rheo_reason::adapter::fnv_str;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BaselinePolicy {
    Strict,
    NewFailuresOnly,
}

impl BaselinePolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::NewFailuresOnly => "new-failures-only",
        }
    }

    fn from_label(label: &str) -> Result<Self, String> {
        match label {
            "strict" => Ok(Self::Strict),
            "new-failures-only" => Ok(Self::NewFailuresOnly),
            other => Err(format!("unknown baseline policy `{other}`")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedRequirement {
    NotRequired,
    MustFail,
}

impl RedRequirement {
    fn label(self) -> &'static str {
        match self {
            Self::NotRequired => "not-required",
            Self::MustFail => "must-fail",
        }
    }

    fn from_label(label: &str) -> Result<Self, String> {
        match label {
            "not-required" => Ok(Self::NotRequired),
            "must-fail" => Ok(Self::MustFail),
            other => Err(format!("unknown red requirement `{other}`")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OracleKind {
    Command {
        argv: Vec<String>,
        env: BTreeMap<String, String>,
        cwd: Option<String>,
    },
    Shell {
        command: String,
        env: BTreeMap<String, String>,
        cwd: Option<String>,
    },
    Postcondition {
        path: String,
        expected_hash: String,
    },
    Postconditions {
        expected: BTreeMap<String, String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OracleSpec {
    pub id: String,
    pub kind: OracleKind,
    pub scope: String,
    pub paths: Vec<String>,
    pub baseline: BaselinePolicy,
    pub red: RedRequirement,
    pub timeout_ms: Option<u64>,
}

impl OracleSpec {
    pub fn command(
        id: impl Into<String>,
        scope: impl Into<String>,
        argv: Vec<String>,
        paths: Vec<String>,
        baseline: BaselinePolicy,
        red: RedRequirement,
    ) -> Self {
        Self {
            id: id.into(),
            kind: OracleKind::Command {
                argv,
                env: BTreeMap::new(),
                cwd: None,
            },
            scope: scope.into(),
            paths,
            baseline,
            red,
            timeout_ms: Some(600_000),
        }
    }

    pub fn shell(
        id: impl Into<String>,
        scope: impl Into<String>,
        command: impl Into<String>,
        paths: Vec<String>,
        baseline: BaselinePolicy,
        red: RedRequirement,
    ) -> Self {
        Self {
            id: id.into(),
            kind: OracleKind::Shell {
                command: command.into(),
                env: BTreeMap::new(),
                cwd: None,
            },
            scope: scope.into(),
            paths,
            baseline,
            red,
            timeout_ms: Some(600_000),
        }
    }

    pub fn postcondition(path: impl Into<String>, expected_hash: impl Into<String>) -> Self {
        let path = path.into();
        Self {
            id: format!("postcondition:{path}"),
            kind: OracleKind::Postcondition {
                path: path.clone(),
                expected_hash: expected_hash.into(),
            },
            scope: "file".to_string(),
            paths: vec![path],
            baseline: BaselinePolicy::Strict,
            red: RedRequirement::NotRequired,
            timeout_ms: None,
        }
    }

    pub fn postconditions(expected: BTreeMap<String, String>) -> Self {
        Self {
            id: "postconditions".to_string(),
            scope: "files".to_string(),
            paths: expected.keys().cloned().collect(),
            baseline: BaselinePolicy::Strict,
            red: RedRequirement::NotRequired,
            timeout_ms: None,
            kind: OracleKind::Postconditions { expected },
        }
    }

    pub fn with_cwd(mut self, cwd: impl Into<String>) -> Self {
        match &mut self.kind {
            OracleKind::Command { cwd: slot, .. } | OracleKind::Shell { cwd: slot, .. } => {
                *slot = Some(cwd.into());
            }
            OracleKind::Postcondition { .. } | OracleKind::Postconditions { .. } => {}
        }
        self
    }

    pub fn with_env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        match &mut self.kind {
            OracleKind::Command { env, .. } | OracleKind::Shell { env, .. } => {
                env.insert(key.into(), value.into());
            }
            OracleKind::Postcondition { .. } | OracleKind::Postconditions { .. } => {}
        }
        self
    }

    pub fn with_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.timeout_ms = Some(timeout_ms);
        self
    }

    pub fn digest(&self) -> String {
        format!("{:016x}", fnv_str(&self.canonical_key()))
    }

    fn canonical_key(&self) -> String {
        let kind = match &self.kind {
            OracleKind::Command { argv, env, cwd } => {
                let env = env
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect::<Vec<_>>()
                    .join(";");
                format!("command:{argv:?}:{env}:{cwd:?}")
            }
            OracleKind::Shell { command, env, cwd } => {
                let env = env
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect::<Vec<_>>()
                    .join(";");
                format!("shell:{command}:{env}:{cwd:?}")
            }
            OracleKind::Postcondition {
                path,
                expected_hash,
            } => format!("postcondition:{path}:{expected_hash}"),
            OracleKind::Postconditions { expected } => {
                let rows = expected
                    .iter()
                    .map(|(path, hash)| format!("{path}={hash}"))
                    .collect::<Vec<_>>()
                    .join(",");
                format!("postconditions:{rows}")
            }
        };
        format!(
            "{}|{}|{}|{:?}|{}|{}|{:?}|{:?}",
            self.id,
            kind,
            self.scope,
            self.paths,
            self.baseline.label(),
            self.red.label(),
            self.timeout_ms,
            self.red
        )
    }

    pub fn to_json(&self) -> Value {
        let (kind, command, argv, env, cwd, path, expected_hash, expected_map) = match &self.kind {
            OracleKind::Command { argv, env, cwd } => (
                "command",
                None,
                Some(argv.clone()),
                Some(
                    env.iter()
                        .map(|(key, value)| (key.clone(), json!(value)))
                        .collect::<serde_json::Map<String, Value>>(),
                ),
                cwd.clone(),
                None,
                None,
                None,
            ),
            OracleKind::Shell { command, env, cwd } => (
                "shell",
                Some(command.clone()),
                None,
                Some(
                    env.iter()
                        .map(|(key, value)| (key.clone(), json!(value)))
                        .collect::<serde_json::Map<String, Value>>(),
                ),
                cwd.clone(),
                None,
                None,
                None,
            ),
            OracleKind::Postcondition {
                path,
                expected_hash,
            } => (
                "postcondition",
                None,
                None,
                None,
                None,
                Some(path.clone()),
                Some(expected_hash.clone()),
                None,
            ),
            OracleKind::Postconditions { expected } => (
                "postconditions",
                None,
                None,
                None,
                None,
                None,
                None,
                Some(
                    expected
                        .iter()
                        .map(|(path, hash)| (path.clone(), json!(hash)))
                        .collect::<serde_json::Map<String, Value>>(),
                ),
            ),
        };
        json!({
            "id": self.id,
            "kind": kind,
            "command": command,
            "argv": argv,
            "env": env,
            "cwd": cwd,
            "path": path,
            "expected_hash": expected_hash,
            "expected": expected_map,
            "scope": self.scope,
            "paths": self.paths,
            "baseline": self.baseline.label(),
            "red": self.red.label(),
            "timeout_ms": self.timeout_ms,
        })
    }

    pub fn from_json(value: &Value) -> Result<Self, String> {
        let id = value
            .get("id")
            .and_then(Value::as_str)
            .ok_or("oracle spec: missing id")?
            .to_string();
        let scope = value
            .get("scope")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let paths = value
            .get("paths")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let baseline = BaselinePolicy::from_label(
            value
                .get("baseline")
                .and_then(Value::as_str)
                .unwrap_or("strict"),
        )?;
        let red = RedRequirement::from_label(
            value
                .get("red")
                .and_then(Value::as_str)
                .unwrap_or("not-required"),
        )?;
        let timeout_ms = value.get("timeout_ms").and_then(Value::as_u64);
        let cwd = value.get("cwd").and_then(Value::as_str).map(str::to_string);
        let kind = match value.get("kind").and_then(Value::as_str).unwrap_or("") {
            "command" => {
                let argv = value
                    .get("argv")
                    .and_then(Value::as_array)
                    .ok_or("oracle spec: missing argv")?
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect();
                let env = value
                    .get("env")
                    .and_then(Value::as_object)
                    .map(|map| {
                        map.iter()
                            .filter_map(|(key, value)| {
                                value.as_str().map(|value| (key.clone(), value.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                OracleKind::Command { argv, env, cwd }
            }
            "shell" => {
                let env = value
                    .get("env")
                    .and_then(Value::as_object)
                    .map(|map| {
                        map.iter()
                            .filter_map(|(key, value)| {
                                value.as_str().map(|value| (key.clone(), value.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                OracleKind::Shell {
                    command: value
                        .get("command")
                        .and_then(Value::as_str)
                        .ok_or("oracle spec: missing command")?
                        .to_string(),
                    env,
                    cwd,
                }
            }
            "postcondition" => OracleKind::Postcondition {
                path: value
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or("oracle spec: missing path")?
                    .to_string(),
                expected_hash: value
                    .get("expected_hash")
                    .and_then(Value::as_str)
                    .ok_or("oracle spec: missing expected_hash")?
                    .to_string(),
            },
            "postconditions" => {
                let map = value
                    .get("expected")
                    .and_then(Value::as_object)
                    .ok_or("oracle spec: missing expected map")?;
                let expected = map
                    .iter()
                    .filter_map(|(path, hash)| {
                        hash.as_str().map(|hash| (path.clone(), hash.to_string()))
                    })
                    .collect();
                OracleKind::Postconditions { expected }
            }
            other => return Err(format!("oracle spec: unknown kind `{other}`")),
        };
        Ok(Self {
            id,
            kind,
            scope,
            paths,
            baseline,
            red,
            timeout_ms,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WitnessOutcome {
    Passed,
    Failed,
}

impl WitnessOutcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }

    fn from_label(label: &str) -> Result<Self, String> {
        match label {
            "passed" => Ok(Self::Passed),
            "failed" => Ok(Self::Failed),
            other => Err(format!("unknown witness outcome `{other}`")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RedBefore {
    NotRequired,
    Confirmed,
    NotFailed,
}

impl RedBefore {
    pub fn label(self) -> &'static str {
        match self {
            Self::NotRequired => "not-required",
            Self::Confirmed => "confirmed",
            Self::NotFailed => "not-failed",
        }
    }

    fn from_label(label: &str) -> Result<Self, String> {
        match label {
            "not-required" => Ok(Self::NotRequired),
            "confirmed" => Ok(Self::Confirmed),
            "not-failed" => Ok(Self::NotFailed),
            other => Err(format!("unknown red-before state `{other}`")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Witness {
    pub spec: OracleSpec,
    pub spec_digest: String,
    pub snapshot_before: String,
    pub snapshot_after: String,
    pub scope: String,
    pub baseline: BaselinePolicy,
    pub baseline_failures: Vec<String>,
    /// Failing test names observed in the after run (all of them, before the
    /// baseline policy filters new failures).
    pub after_failures: Vec<String>,
    pub paths: Vec<String>,
    pub before_digests: BTreeMap<String, String>,
    pub after_digests: BTreeMap<String, String>,
    pub red_before: RedBefore,
    /// A red-before failure caused by compilation (a new surface), not a
    /// runtime assertion on the reverted production.
    pub red_compile: bool,
    pub red_stderr_tail: String,
    pub before_timed_out: bool,
    pub after_timed_out: bool,
    /// Total wall time of the executed oracle command(s), in milliseconds.
    pub elapsed_ms: u64,
    pub outcome: WitnessOutcome,
    pub exit_code: Option<i32>,
    pub stdout_digest: String,
    pub stderr_digest: String,
    pub stdout_tail: String,
    pub stderr_tail: String,
    pub summary: String,
}

impl Witness {
    pub fn passed(&self) -> bool {
        self.outcome == WitnessOutcome::Passed
    }

    /// Whether either oracle run hit its timeout. The detail stays in JSON;
    /// gates ask this one question instead of branching on two flags.
    pub fn timed_out(&self) -> bool {
        self.before_timed_out || self.after_timed_out
    }

    pub fn to_json(&self) -> Value {
        json!({
            "spec": self.spec.to_json(),
            "spec_digest": self.spec_digest,
            "snapshot_before": self.snapshot_before,
            "snapshot_after": self.snapshot_after,
            "scope": self.scope,
            "baseline": self.baseline.label(),
            "baseline_failures": self.baseline_failures,
            "after_failures": self.after_failures,
            "paths": self.paths,
            "before_digests": self.before_digests,
            "after_digests": self.after_digests,
            "red_before": self.red_before.label(),
            "red_compile": self.red_compile,
            "red_stderr_tail": self.red_stderr_tail,
            "before_timed_out": self.before_timed_out,
            "after_timed_out": self.after_timed_out,
            "elapsed_ms": self.elapsed_ms,
            "outcome": self.outcome.label(),
            "exit_code": self.exit_code,
            "stdout_digest": self.stdout_digest,
            "stderr_digest": self.stderr_digest,
            "stdout_tail": self.stdout_tail,
            "stderr_tail": self.stderr_tail,
            "summary": self.summary,
        })
    }

    pub fn from_json(value: &Value) -> Result<Self, String> {
        let spec = OracleSpec::from_json(value.get("spec").ok_or("witness: missing spec")?)?;
        let digest_map = |key: &str| -> Result<BTreeMap<String, String>, String> {
            let map = value
                .get(key)
                .and_then(Value::as_object)
                .ok_or_else(|| format!("witness: missing {key}"))?;
            Ok(map
                .iter()
                .filter_map(|(key, value)| {
                    value.as_str().map(|value| (key.clone(), value.to_string()))
                })
                .collect())
        };
        let baseline_failures = value
            .get("baseline_failures")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let after_failures = value
            .get("after_failures")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let paths = value
            .get("paths")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        Ok(Self {
            spec_digest: value
                .get("spec_digest")
                .and_then(Value::as_str)
                .ok_or("witness: missing spec_digest")?
                .to_string(),
            snapshot_before: value
                .get("snapshot_before")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            snapshot_after: value
                .get("snapshot_after")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            scope: value
                .get("scope")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            baseline: BaselinePolicy::from_label(
                value
                    .get("baseline")
                    .and_then(Value::as_str)
                    .unwrap_or("strict"),
            )?,
            baseline_failures,
            after_failures,
            paths,
            before_digests: digest_map("before_digests")?,
            after_digests: digest_map("after_digests")?,
            red_before: RedBefore::from_label(
                value
                    .get("red_before")
                    .and_then(Value::as_str)
                    .unwrap_or("not-required"),
            )?,
            red_compile: value
                .get("red_compile")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            red_stderr_tail: value
                .get("red_stderr_tail")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            before_timed_out: value
                .get("before_timed_out")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            after_timed_out: value
                .get("after_timed_out")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            elapsed_ms: value
                .get("elapsed_ms")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            outcome: WitnessOutcome::from_label(
                value
                    .get("outcome")
                    .and_then(Value::as_str)
                    .unwrap_or("failed"),
            )?,
            exit_code: value
                .get("exit_code")
                .and_then(Value::as_i64)
                .map(|code| code as i32),
            stdout_digest: value
                .get("stdout_digest")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            stderr_digest: value
                .get("stderr_digest")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            stdout_tail: value
                .get("stdout_tail")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            stderr_tail: value
                .get("stderr_tail")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            summary: value
                .get("summary")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            spec,
        })
    }
}

struct Executed {
    exit_code: Option<i32>,
    stdout: String,
    stderr: String,
    timed_out: bool,
}

fn bounded(command: &mut Command, timeout_ms: Option<u64>) -> Result<Executed, String> {
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut attempts = 0usize;
    let mut child = loop {
        match command.spawn() {
            Ok(child) => break child,
            // A just-written executable script can briefly report ETXTBSY
            // while the writer's handle closes; retry a bounded number of
            // times instead of failing the witness on a scheduling race.
            Err(error) if error.raw_os_error() == Some(26) && attempts < 50 => {
                attempts += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(format!("oracle spawn: {error}")),
        }
    };
    let mut stdout_pipe = child.stdout.take().ok_or("oracle stdout pipe")?;
    let mut stderr_pipe = child.stderr.take().ok_or("oracle stderr pipe")?;
    let out_thread = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut bytes);
        bytes
    });
    let err_thread = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut bytes);
        bytes
    });
    let deadline = timeout_ms.map(|ms| Instant::now() + Duration::from_millis(ms));
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if deadline.is_some_and(|deadline| Instant::now() >= deadline) {
                    timed_out = true;
                    // Kill the whole process group: a timeout on `sh -c`
                    // must also cancel its children, or the pipes stay open.
                    let pid = child.id() as i32;
                    unsafe {
                        libc::kill(-pid, libc::SIGKILL);
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(error) => return Err(format!("oracle wait: {error}")),
        }
    };
    let stdout = out_thread.join().unwrap_or_default();
    let stderr = err_thread.join().unwrap_or_default();
    Ok(Executed {
        exit_code: status.and_then(|status| status.code()),
        stdout: String::from_utf8_lossy(&stdout).to_string(),
        stderr: String::from_utf8_lossy(&stderr).to_string(),
        timed_out,
    })
}

fn failing_names(stdout: &str, stderr: &str) -> Vec<String> {
    let mut names = std::collections::BTreeSet::new();
    for text in [stdout, stderr] {
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("test ")
                && let Some(name) = rest.strip_suffix(" ... FAILED")
            {
                names.insert(name.trim().to_string());
                continue;
            }
            if let Some(rest) = line.strip_prefix("---- ")
                && let Some(name) = rest.strip_suffix(" stdout ----")
            {
                names.insert(name.trim().to_string());
                continue;
            }
            // Node TAP (`node --test --test-reporter=tap`) and the bare
            // function harness share `not ok N - name`.
            if let Some(rest) = line.strip_prefix("not ok ")
                && let Some((_, name)) = rest.split_once(" - ")
            {
                names.insert(name.trim().to_string());
                continue;
            }
            // Python unittest: `FAIL: test_name (...)` / `ERROR: ...`.
            if let Some(rest) = line
                .strip_prefix("FAIL: ")
                .or_else(|| line.strip_prefix("ERROR: "))
            {
                let name = rest
                    .split(|ch: char| ch.is_whitespace() || ch == '(')
                    .next()
                    .unwrap_or("")
                    .trim();
                if !name.is_empty() {
                    names.insert(name.to_string());
                }
            }
        }
    }
    names.into_iter().collect()
}

fn root_relative(root: &Path, cwd: Option<&str>) -> PathBuf {
    match cwd {
        Some(cwd) if Path::new(cwd).is_absolute() => PathBuf::from(cwd),
        Some(cwd) => root.join(cwd),
        None => root.to_path_buf(),
    }
}

fn execute(session: &ProjectSession, spec: &OracleSpec) -> Result<Executed, String> {
    match &spec.kind {
        OracleKind::Command { argv, env, cwd } => {
            let (program, args) = argv.split_first().ok_or("oracle command has no argv")?;
            let mut command = Command::new(program);
            command
                .args(args)
                .current_dir(root_relative(session.root(), cwd.as_deref()));
            for (key, value) in env {
                command.env(key, value);
            }
            bounded(&mut command, spec.timeout_ms)
        }
        OracleKind::Shell { command, env, cwd } => {
            let mut process = Command::new("sh");
            process
                .arg("-c")
                .arg(command)
                .current_dir(root_relative(session.root(), cwd.as_deref()));
            for (key, value) in env {
                process.env(key, value);
            }
            bounded(&mut process, spec.timeout_ms)
        }
        OracleKind::Postcondition {
            path,
            expected_hash,
        } => {
            let full = session.root().join(path);
            let (exit_code, stdout, stderr) = match std::fs::read(&full) {
                Ok(bytes) => {
                    let actual = content_digest(&bytes);
                    if &actual == expected_hash {
                        (
                            Some(0),
                            format!("postcondition matched {path}"),
                            String::new(),
                        )
                    } else {
                        (
                            Some(1),
                            format!("postcondition mismatch {path}: {actual} != {expected_hash}"),
                            String::new(),
                        )
                    }
                }
                Err(error) => (
                    Some(1),
                    format!("postcondition read {path}: {error}"),
                    String::new(),
                ),
            };
            Ok(Executed {
                exit_code,
                stdout,
                stderr,
                timed_out: false,
            })
        }
        OracleKind::Postconditions { expected } => {
            let mut lines = Vec::new();
            let mut ok = true;
            for (path, expected_hash) in expected {
                let full = session.root().join(path);
                match std::fs::read(&full) {
                    Ok(bytes) => {
                        if expected_hash == "-" {
                            ok = false;
                            lines.push(format!("mismatch {path}: expected absent"));
                        } else {
                            let actual = content_digest(&bytes);
                            if &actual != expected_hash {
                                ok = false;
                                lines.push(format!("mismatch {path}: {actual} != {expected_hash}"));
                            } else {
                                lines.push(format!("matched {path}"));
                            }
                        }
                    }
                    Err(error)
                        if error.kind() == std::io::ErrorKind::NotFound && expected_hash == "-" =>
                    {
                        lines.push(format!("matched {path}: absent"));
                    }
                    Err(error) => {
                        ok = false;
                        lines.push(format!("read {path}: {error}"));
                    }
                }
            }
            Ok(Executed {
                exit_code: Some(if ok { 0 } else { 1 }),
                stdout: lines.join("\n"),
                stderr: String::new(),
                timed_out: false,
            })
        }
    }
}

fn digest_map(
    session: &ProjectSession,
    paths: &[String],
) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for path in paths {
        let full = session.root().join(path);
        let digest = match std::fs::read(&full) {
            Ok(bytes) => content_digest(&bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => "-".to_string(),
            Err(error) => return Err(format!("{}: {error}", full.display())),
        };
        map.insert(path.clone(), digest);
    }
    Ok(map)
}

fn command_failed(
    executed: &Executed,
    baseline: BaselinePolicy,
    baseline_failures: &[String],
) -> (bool, Vec<String>) {
    if executed.timed_out {
        return (true, Vec::new());
    }
    let failures = failing_names(&executed.stdout, &executed.stderr);
    match baseline {
        BaselinePolicy::Strict => (
            executed.exit_code != Some(0) || !failures.is_empty(),
            failures,
        ),
        BaselinePolicy::NewFailuresOnly => {
            let new_failures: Vec<String> = failures
                .iter()
                .filter(|name| !baseline_failures.contains(name))
                .cloned()
                .collect();
            let failed =
                !new_failures.is_empty() || (executed.exit_code != Some(0) && failures.is_empty());
            (failed, new_failures)
        }
    }
}

fn tail(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(lines);
    all[start..].join("\n")
}

/// A compile failure is a distinct red-before kind: the new tests could not
/// build against the reverted production (a new surface), rather than failing
/// at runtime on the old body.
pub fn is_compile_failure(stdout: &str, stderr: &str) -> bool {
    let combined = format!("{stdout}\n{stderr}");
    combined.contains("could not compile")
        || combined.contains("error[E")
        || combined.contains("error: aborting due to")
}

/// Run the oracle against the current state and capture baseline failures.
pub fn capture_baseline(
    session: &ProjectSession,
    spec: &OracleSpec,
) -> Result<Vec<String>, String> {
    if matches!(
        spec.kind,
        OracleKind::Postcondition { .. } | OracleKind::Postconditions { .. }
    ) {
        return Ok(Vec::new());
    }
    let executed = execute(session, spec)?;
    Ok(failing_names(&executed.stdout, &executed.stderr))
}

/// Captured before-state facts for a witness run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeforeProbe {
    pub snapshot_before: String,
    pub before_digests: BTreeMap<String, String>,
    pub baseline_failures: Vec<String>,
    pub red_before: RedBefore,
    pub red_compile: bool,
    pub red_stderr_tail: String,
    pub red_timed_out: bool,
    pub elapsed_ms: u64,
}

/// Capture baseline/red-before facts before a mutation is written.
pub fn probe_before(
    before: &ProjectSession,
    spec: &OracleSpec,
    baseline_failures: Option<&[String]>,
) -> Result<BeforeProbe, String> {
    let before_digests = digest_map(before, &spec.paths)?;
    let needs_before = spec.red == RedRequirement::MustFail
        || (spec.baseline == BaselinePolicy::NewFailuresOnly && baseline_failures.is_none());
    let mut baseline_vec = baseline_failures
        .map(<[String]>::to_vec)
        .unwrap_or_default();
    let mut red_before = RedBefore::NotRequired;
    let mut red_compile = false;
    let mut red_stderr_tail = String::new();
    let mut red_timed_out = false;
    let mut elapsed_ms = 0u64;
    if needs_before {
        let started = Instant::now();
        let before_run = execute(before, spec)?;
        elapsed_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
        let failures = failing_names(&before_run.stdout, &before_run.stderr);
        if baseline_failures.is_none() {
            baseline_vec = failures.clone();
        }
        if spec.red == RedRequirement::MustFail {
            red_timed_out = before_run.timed_out;
            let failed =
                before_run.timed_out || before_run.exit_code != Some(0) || !failures.is_empty();
            red_before = if failed {
                RedBefore::Confirmed
            } else {
                RedBefore::NotFailed
            };
            red_compile = failed && is_compile_failure(&before_run.stdout, &before_run.stderr);
            red_stderr_tail = tail(
                if before_run.stderr.trim().is_empty() {
                    &before_run.stdout
                } else {
                    &before_run.stderr
                },
                20,
            );
        }
    }
    Ok(BeforeProbe {
        snapshot_before: before.snapshot_id().to_string(),
        before_digests,
        baseline_failures: baseline_vec,
        red_before,
        red_compile,
        red_stderr_tail,
        red_timed_out,
        elapsed_ms,
    })
}

/// Evaluate the oracle on `after` and finish the witness using `probe`.
pub fn finish_witness(
    _before: &ProjectSession,
    after: &ProjectSession,
    spec: &OracleSpec,
    probe: BeforeProbe,
) -> Result<Witness, String> {
    let after_digests = digest_map(after, &spec.paths)?;
    let started = Instant::now();
    let executed = execute(after, spec)?;
    let after_elapsed_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
    let elapsed_ms = probe.elapsed_ms.saturating_add(after_elapsed_ms);
    let observed_failures = failing_names(&executed.stdout, &executed.stderr);
    let (failed, failures) = command_failed(&executed, spec.baseline, &probe.baseline_failures);
    let mut outcome = if failed {
        WitnessOutcome::Failed
    } else {
        WitnessOutcome::Passed
    };
    let mut summary = if executed.timed_out {
        "timeout".to_string()
    } else if failed {
        if !failures.is_empty() {
            if spec.baseline == BaselinePolicy::NewFailuresOnly {
                format!("new failing tests: {}", failures.join(", "))
            } else {
                format!("failing tests: {}", failures.join(", "))
            }
        } else if let Some(code) = executed.exit_code {
            format!("failed (exit {code})")
        } else {
            "failed".to_string()
        }
    } else {
        "passed".to_string()
    };
    if spec.red == RedRequirement::MustFail && probe.red_before == RedBefore::NotFailed {
        outcome = WitnessOutcome::Failed;
        summary = "red-before was green; the change has no witness".to_string();
    }
    Ok(Witness {
        spec: spec.clone(),
        spec_digest: spec.digest(),
        snapshot_before: probe.snapshot_before,
        snapshot_after: after.snapshot_id().to_string(),
        scope: spec.scope.clone(),
        baseline: spec.baseline,
        baseline_failures: probe.baseline_failures,
        after_failures: if executed.timed_out {
            Vec::new()
        } else {
            observed_failures
        },
        paths: spec.paths.clone(),
        before_digests: probe.before_digests,
        after_digests,
        red_before: probe.red_before,
        red_compile: probe.red_compile,
        red_stderr_tail: probe.red_stderr_tail,
        before_timed_out: probe.red_timed_out,
        after_timed_out: executed.timed_out,
        elapsed_ms,
        outcome,
        exit_code: executed.exit_code,
        stdout_digest: content_digest(executed.stdout.as_bytes()),
        stderr_digest: content_digest(executed.stderr.as_bytes()),
        stdout_tail: tail(&executed.stdout, 40),
        stderr_tail: tail(&executed.stderr, 40),
        summary,
    })
}

/// Run one witness pair against already-captured before/after states. For a
/// mutation, capture `probe_before` first, apply the change, then call this.
pub fn run_witness_pair(
    before: &ProjectSession,
    after: &ProjectSession,
    spec: &OracleSpec,
    baseline_failures: Option<&[String]>,
) -> Result<Witness, String> {
    let probe = probe_before(before, spec, baseline_failures)?;
    finish_witness(before, after, spec, probe)
}

/// Run one witness against a single session state.
pub fn run_witness(
    session: &ProjectSession,
    spec: &OracleSpec,
    baseline_failures: &[String],
) -> Result<Witness, String> {
    let probe = probe_before(session, spec, Some(baseline_failures))?;
    finish_witness(session, session, spec, probe)
}

/// Replay a witness against the current tree: spec digest, outcome, and
/// after-images must still agree with a freshly executed oracle.
pub fn replay_witness(session: &ProjectSession, witness: &Witness) -> Result<Witness, String> {
    if witness.spec.digest() != witness.spec_digest {
        return Err("witness: spec digest mismatch".to_string());
    }
    let current = digest_map(session, &witness.paths)?;
    if current != witness.after_digests {
        return Err("witness: after-images changed since the witness".to_string());
    }
    let probe = BeforeProbe {
        snapshot_before: session.snapshot_id().to_string(),
        before_digests: current,
        baseline_failures: witness.baseline_failures.clone(),
        red_before: witness.red_before,
        red_compile: witness.red_compile,
        red_stderr_tail: witness.red_stderr_tail.clone(),
        red_timed_out: witness.before_timed_out,
        elapsed_ms: 0,
    };
    let replayed = finish_witness(session, session, &witness.spec, probe)?;
    if replayed.outcome != witness.outcome {
        return Err(format!(
            "witness: replay outcome {} != recorded {}",
            replayed.outcome.label(),
            witness.outcome.label()
        ));
    }
    if replayed.after_digests != witness.after_digests {
        return Err("witness: replay after-images differ".to_string());
    }
    if replayed.spec_digest != witness.spec_digest {
        return Err("witness: replay spec digest differs".to_string());
    }
    Ok(replayed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo-witness-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_strict_command_witness_and_json_round_trip() {
        let root = scratch("strict");
        let file = root.join("a.txt");
        std::fs::write(&file, "ok\n").unwrap();
        let session = ProjectSession::open(&root).unwrap();
        let spec = OracleSpec::command(
            "check",
            "file",
            vec![
                "sh".to_string(),
                "-c".to_string(),
                "test -f a.txt".to_string(),
            ],
            vec!["a.txt".to_string()],
            BaselinePolicy::Strict,
            RedRequirement::NotRequired,
        );
        let witness = run_witness(&session, &spec, &[]).unwrap();
        assert!(witness.passed(), "{witness:?}");
        assert_eq!(witness.red_before, RedBefore::NotRequired);
        let json = witness.to_json();
        let parsed = Witness::from_json(&json).unwrap();
        assert_eq!(parsed, witness);
        replay_witness(&session, &parsed).unwrap();
        std::fs::write(&file, "changed\n").unwrap();
        assert!(replay_witness(&session, &parsed).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn new_failures_only_tolerates_baseline_and_refuses_a_new_failure() {
        let root = scratch("baseline");
        std::fs::create_dir_all(root.join("bin")).unwrap();
        let script = root.join("bin/oracle.sh");
        std::fs::write(
            &script,
            "#!/bin/sh\nprintf 'test old ... FAILED\\n'\nif [ -f trigger ]; then printf 'test new ... FAILED\\n'; fi\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let session = ProjectSession::open(&root).unwrap();
        let spec = OracleSpec::command(
            "suite",
            "crate",
            vec!["./bin/oracle.sh".to_string()],
            vec![],
            BaselinePolicy::NewFailuresOnly,
            RedRequirement::NotRequired,
        );
        let baseline = capture_baseline(&session, &spec).unwrap();
        let witness = run_witness(&session, &spec, &baseline).unwrap();
        assert!(witness.passed(), "{witness:?}");
        std::fs::write(root.join("trigger"), "1").unwrap();
        let after = ProjectSession::open(&root).unwrap();
        let failed = run_witness_pair(&session, &after, &spec, Some(&baseline)).unwrap();
        assert!(!failed.passed(), "{failed:?}");
        assert!(failed.summary.contains("new"), "{failed:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn red_before_requires_the_before_state_to_fail() {
        let root = scratch("red");
        let file = root.join("value.txt");
        std::fs::write(&file, "0\n").unwrap();
        let before = ProjectSession::open(&root).unwrap();
        let spec = OracleSpec::shell(
            "test-value",
            "crate",
            "grep -q '^1$' value.txt",
            vec!["value.txt".to_string()],
            BaselinePolicy::Strict,
            RedRequirement::MustFail,
        );
        let probe = probe_before(&before, &spec, Some(&[])).unwrap();
        std::fs::write(&file, "1\n").unwrap();
        let after = ProjectSession::open(&root).unwrap();
        let witness = finish_witness(&before, &after, &spec, probe).unwrap();
        assert!(witness.passed(), "{witness:?}");
        assert_eq!(witness.red_before, RedBefore::Confirmed);
        // A green before-state has no witness.
        let green_before = ProjectSession::open(&root).unwrap();
        let probe = probe_before(&green_before, &spec, Some(&[])).unwrap();
        let witness = finish_witness(&green_before, &after, &spec, probe).unwrap();
        assert!(!witness.passed(), "{witness:?}");
        assert_eq!(witness.red_before, RedBefore::NotFailed);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_shell_witness_passes_env_and_classifies_compile_red() {
        let root = scratch("shell-env");
        let file = root.join("value.txt");
        std::fs::write(&file, "0\n").unwrap();
        let before = ProjectSession::open(&root).unwrap();
        let spec = OracleSpec::shell(
            "env-compile-red",
            "file",
            "if [ \"$RHEO_PROBE\" = 42 ] && grep -q '^1$' value.txt; then exit 0; else echo 'error[E0425]: probe' >&2; exit 1; fi",
            vec!["value.txt".to_string()],
            BaselinePolicy::Strict,
            RedRequirement::MustFail,
        )
        .with_env("RHEO_PROBE", "42");
        let probe = probe_before(&before, &spec, Some(&[])).unwrap();
        assert_eq!(probe.red_before, RedBefore::Confirmed);
        assert!(probe.red_compile, "{probe:?}");
        assert!(probe.red_stderr_tail.contains("E0425"));
        std::fs::write(&file, "1\n").unwrap();
        let after = ProjectSession::open(&root).unwrap();
        let witness = finish_witness(&before, &after, &spec, probe).unwrap();
        assert!(witness.passed(), "{witness:?}");
        assert!(witness.red_compile);
        let parsed = Witness::from_json(&witness.to_json()).unwrap();
        assert_eq!(parsed, witness);
        // Replay a red-required witness against the green after-state.
        replay_witness(&after, &witness).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_postcondition_witness_pins_the_after_hash() {
        let root = scratch("post");
        let file = root.join("a.txt");
        std::fs::write(&file, "new").unwrap();
        let session = ProjectSession::open(&root).unwrap();
        let spec = OracleSpec::postcondition("a.txt", content_digest(b"new"));
        let witness = run_witness(&session, &spec, &[]).unwrap();
        assert!(witness.passed(), "{witness:?}");
        let bad = OracleSpec::postcondition("a.txt", content_digest(b"other"));
        let witness = run_witness(&session, &bad, &[]).unwrap();
        assert!(!witness.passed(), "{witness:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
