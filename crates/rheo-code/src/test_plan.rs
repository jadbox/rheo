//! Codegen test plans and the pure observation matcher.
//!
//! A plan is deterministic data: cited acceptance rows, typed actions,
//! observations, and assertions. Process execution lives in `rheo-host`; this
//! module only builds plans, compares observations, and renders the report.

use crate::proposal::Citation;
use rheo_reason::field::{Cell, Field};
use rheo_reason::field_views::FieldProjection;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LearnedLawPlan {
    pub rules: Vec<String>,
    pub facts: Vec<String>,
    pub expected: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LawReplayReport {
    pub derived: Vec<String>,
    pub expected: Vec<String>,
    pub matched: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TestPlan {
    pub feature_id: String,
    /// Core form (for example `game_loop` or `maze`) that selected the plan.
    pub form: Option<String>,
    pub acceptance: Vec<Citation>,
    pub required_capabilities: Vec<String>,
    pub target: String,
    pub cases: Vec<TestCase>,
    pub timeout_ms: u64,
    /// Learned Horn laws replayed over plan facts and runtime observations.
    pub learned_laws: Option<LearnedLawPlan>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TestCase {
    pub id: String,
    pub name: String,
    pub acceptance_index: usize,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub action: Action,
    pub expect: Vec<Assertion>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Process {
        argv: Vec<String>,
        stdin: Option<String>,
        env: BTreeMap<String, String>,
        cwd: Option<String>,
        timeout_ms: Option<u64>,
    },
    Shell {
        script: String,
        env: BTreeMap<String, String>,
        cwd: Option<String>,
    },
    StartService {
        id: String,
        command: Vec<String>,
        env: BTreeMap<String, String>,
        ready: Option<Probe>,
    },
    StopService {
        id: String,
    },
    Wait {
        probe: Probe,
        timeout_ms: u64,
    },
    Http {
        method: String,
        url: String,
        headers: BTreeMap<String, String>,
        body: Option<String>,
        timeout_ms: Option<u64>,
    },
    Input {
        events: Vec<InputEvent>,
        target: Option<String>,
    },
    Capture {
        name: String,
        region: Option<Rect>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probe {
    HttpReady { method: String, url: String },
    TcpOpen { host: String, port: u16 },
    FileExists { path: String },
    WindowAppears { name: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputEvent {
    KeyDown(String),
    KeyUp(String),
    KeyPress(String),
    MouseMove { x: i32, y: i32 },
    MouseClick { button: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OcrCheck {
    ContainsNormalized(String),
    EqualsNormalized(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameCheck {
    Digest(String),
    MeanColorRange {
        min: u8,
        max: u8,
    },
    ChangedPixels {
        min: Option<u64>,
        max: Option<u64>,
        threshold: u8,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Assertion {
    ExitCode(i32),
    ExitNonZero,
    StdoutContains(String),
    StdoutEquals(String),
    StdoutJsonPointer {
        pointer: String,
        equals: Value,
    },
    StderrContains(String),
    FileExists(String),
    FileNonEmpty(String),
    SqliteQuery {
        db: String,
        sql: String,
        rows: Vec<Vec<String>>,
    },
    HttpStatus(u16),
    HttpHeaderContains {
        name: String,
        value: String,
    },
    HttpJsonPointer {
        pointer: String,
        equals: Value,
    },
    HttpBodyContains(String),
    OcrText {
        capture: String,
        region: Option<Rect>,
        lang: Option<String>,
        psm: Option<u8>,
        check: OcrCheck,
    },
    FrameRegion {
        capture: String,
        region: Rect,
        check: FrameCheck,
    },
}

impl TestPlan {
    pub fn new(
        feature_id: impl Into<String>,
        acceptance: Vec<Citation>,
        required_capabilities: Vec<String>,
        target: impl Into<String>,
        cases: Vec<TestCase>,
    ) -> Self {
        Self {
            feature_id: feature_id.into(),
            form: None,
            acceptance,
            required_capabilities,
            target: target.into(),
            cases,
            timeout_ms: 120_000,
            learned_laws: None,
        }
    }

    pub fn with_form(mut self, form: impl Into<String>) -> Self {
        self.form = Some(form.into());
        self
    }

    pub fn with_learned_laws(mut self, laws: LearnedLawPlan) -> Self {
        self.learned_laws = Some(laws);
        self
    }

    pub fn to_json(&self) -> Value {
        let mut value = json!({
            "schema": "test-plan/v1",
            "feature_id": self.feature_id,
            "form": self.form,
            "acceptance": self.acceptance.iter().map(citation_json).collect::<Vec<_>>(),
            "required_capabilities": self.required_capabilities,
            "target": self.target,
            "timeout_ms": self.timeout_ms,
            "cases": self.cases.iter().map(TestCase::to_json).collect::<Vec<_>>(),
        });
        if let Some(laws) = &self.learned_laws {
            value["learned_laws"] = json!({
                "rules": laws.rules,
                "facts": laws.facts,
                "expected": laws.expected,
            });
        }
        value
    }

    pub fn id(&self) -> String {
        format!(
            "{:016x}",
            rheo_effect::document_hash(&self.to_json().to_string())
        )
    }
}

impl TestCase {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        acceptance_index: usize,
        steps: Vec<Step>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            acceptance_index,
            steps,
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "acceptance_index": self.acceptance_index,
            "steps": self.steps.iter().map(Step::to_json).collect::<Vec<_>>(),
        })
    }
}

impl Step {
    pub fn new(action: Action, expect: Vec<Assertion>) -> Self {
        Self { action, expect }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "action": action_json(&self.action),
            "expect": self.expect.iter().map(Assertion::to_json).collect::<Vec<_>>(),
        })
    }
}

impl Assertion {
    pub fn to_json(&self) -> Value {
        match self {
            Self::ExitCode(code) => json!({"kind": "exit_code", "code": code}),
            Self::ExitNonZero => json!({"kind": "exit_nonzero"}),
            Self::StdoutContains(text) => json!({"kind": "stdout_contains", "text": text}),
            Self::StdoutEquals(text) => json!({"kind": "stdout_equals", "text": text}),
            Self::StdoutJsonPointer { pointer, equals } => {
                json!({"kind": "stdout_json_pointer", "pointer": pointer, "equals": equals})
            }
            Self::StderrContains(text) => json!({"kind": "stderr_contains", "text": text}),
            Self::FileExists(path) => json!({"kind": "file_exists", "path": path}),
            Self::FileNonEmpty(path) => json!({"kind": "file_nonempty", "path": path}),
            Self::SqliteQuery { db, sql, rows } => {
                json!({"kind": "sqlite_query", "db": db, "sql": sql, "rows": rows})
            }
            Self::HttpStatus(status) => json!({"kind": "http_status", "status": status}),
            Self::HttpHeaderContains { name, value } => {
                json!({"kind": "http_header_contains", "name": name, "value": value})
            }
            Self::HttpJsonPointer { pointer, equals } => {
                json!({"kind": "http_json_pointer", "pointer": pointer, "equals": equals})
            }
            Self::HttpBodyContains(text) => json!({"kind": "http_body_contains", "text": text}),
            Self::OcrText {
                capture,
                region,
                lang,
                psm,
                check,
            } => json!({
                "kind": "ocr_text",
                "capture": capture,
                "region": region.as_ref().map(|rect| rect_json(*rect)),
                "lang": lang,
                "psm": psm,
                "check": match check {
                    OcrCheck::ContainsNormalized(text) => json!({"kind": "contains_normalized", "text": text}),
                    OcrCheck::EqualsNormalized(text) => json!({"kind": "equals_normalized", "text": text}),
                }
            }),
            Self::FrameRegion {
                capture,
                region,
                check,
            } => json!({
                "kind": "frame_region",
                "capture": capture,
                "region": rect_json(*region),
                "check": match check {
                    FrameCheck::Digest(value) => json!({"kind": "digest", "value": value}),
                    FrameCheck::MeanColorRange { min, max } => json!({"kind": "mean_color_range", "min": min, "max": max}),
                    FrameCheck::ChangedPixels { min, max, threshold } => json!({"kind": "changed_pixels", "min": min, "max": max, "threshold": threshold}),
                }
            }),
        }
    }

    pub fn expected_label(&self) -> String {
        match self {
            Self::ExitCode(code) => format!("exit code {code}"),
            Self::ExitNonZero => "non-zero exit".to_string(),
            Self::StdoutContains(text) => format!("stdout contains {text:?}"),
            Self::StdoutEquals(text) => format!("stdout equals {text:?}"),
            Self::StdoutJsonPointer { pointer, equals } => {
                format!("stdout JSON {pointer} == {equals}")
            }
            Self::StderrContains(text) => format!("stderr contains {text:?}"),
            Self::FileExists(path) => format!("file exists {path}"),
            Self::FileNonEmpty(path) => format!("file non-empty {path}"),
            Self::SqliteQuery { db, sql, rows } => {
                format!("sqlite {db} `{sql}` rows {rows:?}")
            }
            Self::HttpStatus(status) => format!("HTTP status {status}"),
            Self::HttpHeaderContains { name, value } => {
                format!("HTTP header {name} contains {value:?}")
            }
            Self::HttpJsonPointer { pointer, equals } => {
                format!("HTTP JSON {pointer} == {equals}")
            }
            Self::HttpBodyContains(text) => format!("HTTP body contains {text:?}"),
            Self::OcrText { capture, check, .. } => match check {
                OcrCheck::ContainsNormalized(text) => {
                    format!("OCR {capture} contains normalized {text:?}")
                }
                OcrCheck::EqualsNormalized(text) => {
                    format!("OCR {capture} equals normalized {text:?}")
                }
            },
            Self::FrameRegion { capture, check, .. } => {
                format!("frame {capture} {check:?}")
            }
        }
    }
}

impl Action {
    pub fn label(&self) -> String {
        match self {
            Self::Process { argv, .. } => format!("process {}", argv.join(" ")),
            Self::Shell { script, .. } => format!("shell {script}"),
            Self::StartService { id, command, .. } => {
                format!("start service {id}: {}", command.join(" "))
            }
            Self::StopService { id } => format!("stop service {id}"),
            Self::Wait { probe, .. } => format!("wait {probe:?}"),
            Self::Http { method, url, .. } => format!("http {method} {url}"),
            Self::Input { events, .. } => format!("input {events:?}"),
            Self::Capture { name, .. } => format!("capture {name}"),
        }
    }

    pub fn to_json(&self) -> Value {
        action_json(self)
    }
}

fn action_json(action: &Action) -> Value {
    match action {
        Action::Process {
            argv,
            stdin,
            env,
            cwd,
            timeout_ms,
        } => json!({
            "kind": "process",
            "argv": argv,
            "stdin": stdin,
            "env": env,
            "cwd": cwd,
            "timeout_ms": timeout_ms,
        }),
        Action::Shell { script, env, cwd } => {
            json!({"kind": "shell", "script": script, "env": env, "cwd": cwd})
        }
        Action::StartService {
            id,
            command,
            env,
            ready,
        } => {
            json!({"kind": "start_service", "id": id, "command": command, "env": env, "ready": ready.as_ref().map(probe_json)})
        }
        Action::StopService { id } => json!({"kind": "stop_service", "id": id}),
        Action::Wait { probe, timeout_ms } => {
            json!({"kind": "wait", "probe": probe_json(probe), "timeout_ms": timeout_ms})
        }
        Action::Http {
            method,
            url,
            headers,
            body,
            timeout_ms,
        } => json!({
            "kind": "http",
            "method": method,
            "url": url,
            "headers": headers,
            "body": body,
            "timeout_ms": timeout_ms,
        }),
        Action::Input { events, target } => {
            json!({"kind": "input", "events": events.iter().map(input_json).collect::<Vec<_>>(), "target": target})
        }
        Action::Capture { name, region } => {
            json!({"kind": "capture", "name": name, "region": region.as_ref().map(|rect| rect_json(*rect))})
        }
    }
}

fn input_json(event: &InputEvent) -> Value {
    match event {
        InputEvent::KeyDown(key) => json!({"kind": "key_down", "key": key}),
        InputEvent::KeyUp(key) => json!({"kind": "key_up", "key": key}),
        InputEvent::KeyPress(key) => json!({"kind": "key_press", "key": key}),
        InputEvent::MouseMove { x, y } => json!({"kind": "mouse_move", "x": x, "y": y}),
        InputEvent::MouseClick { button } => json!({"kind": "mouse_click", "button": button}),
    }
}

fn probe_json(probe: &Probe) -> Value {
    match probe {
        Probe::HttpReady { method, url } => {
            json!({"kind": "http_ready", "method": method, "url": url})
        }
        Probe::TcpOpen { host, port } => json!({"kind": "tcp_open", "host": host, "port": port}),
        Probe::FileExists { path } => json!({"kind": "file_exists", "path": path}),
        Probe::WindowAppears { name } => json!({"kind": "window_appears", "name": name}),
    }
}

fn rect_json(rect: Rect) -> Value {
    json!({"x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height})
}

fn citation_json(citation: &Citation) -> Value {
    json!({
        "file": citation.file.display().to_string(),
        "line": citation.line,
        "sentence": citation.sentence,
    })
}

impl FieldProjection for TestPlan {
    fn project_into(&self, field: &mut Field) {
        field.observe(
            Cell::new(
                vec!["test_plan".to_string(), "plan".to_string()],
                self.to_json().to_string(),
            )
            .with_law("test_plan:view")
            .with_contact(false),
        );
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let cell = field
            .cells()
            .find(|(_, cell)| {
                cell.path.len() == 2 && cell.path[0] == "test_plan" && cell.path[1] == "plan"
            })
            .map(|(_, cell)| cell)
            .ok_or_else(|| "test plan projection: missing plan cell".to_string())?;
        let value: Value = serde_json::from_str(&cell.label)
            .map_err(|error| format!("test plan projection: invalid JSON: {error}"))?;
        plan_from_json(&value)
    }
}

pub fn plan_from_json(value: &Value) -> Result<TestPlan, String> {
    let feature_id = str_field(value, "feature_id")?.to_string();
    let acceptance = value
        .get("acceptance")
        .and_then(Value::as_array)
        .ok_or("test plan: missing acceptance")?
        .iter()
        .map(|row| {
            Ok(Citation::new(
                str_field(row, "file")?,
                row.get("line").and_then(Value::as_u64).unwrap_or(0) as usize,
                str_field(row, "sentence")?,
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let required_capabilities = strings(value.get("required_capabilities"))?;
    let target = str_field(value, "target")?.to_string();
    let timeout_ms = value
        .get("timeout_ms")
        .and_then(Value::as_u64)
        .unwrap_or(120_000);
    let cases = value
        .get("cases")
        .and_then(Value::as_array)
        .ok_or("test plan: missing cases")?
        .iter()
        .map(case_from_json)
        .collect::<Result<Vec<_>, String>>()?;
    let learned_laws = match value.get("learned_laws") {
        Some(laws) => Some(LearnedLawPlan {
            rules: strings(laws.get("rules"))?,
            facts: strings(laws.get("facts"))?,
            expected: strings(laws.get("expected"))?,
        }),
        None => None,
    };
    Ok(TestPlan {
        feature_id,
        form: value
            .get("form")
            .and_then(Value::as_str)
            .map(str::to_string),
        acceptance,
        required_capabilities,
        target,
        cases,
        timeout_ms,
        learned_laws,
    })
}

fn case_from_json(value: &Value) -> Result<TestCase, String> {
    let steps = value
        .get("steps")
        .and_then(Value::as_array)
        .ok_or("test plan case: missing steps")?
        .iter()
        .map(step_from_json)
        .collect::<Result<Vec<_>, String>>()?;
    Ok(TestCase {
        id: str_field(value, "id")?.to_string(),
        name: str_field(value, "name")?.to_string(),
        acceptance_index: value
            .get("acceptance_index")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize,
        steps,
    })
}

fn step_from_json(value: &Value) -> Result<Step, String> {
    let action = action_from_json(value.get("action").ok_or("test step: missing action")?)?;
    let expect = value
        .get("expect")
        .and_then(Value::as_array)
        .ok_or("test step: missing expect")?
        .iter()
        .map(assertion_from_json)
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Step { action, expect })
}

fn action_from_json(value: &Value) -> Result<Action, String> {
    let kind = str_field(value, "kind")?;
    match kind {
        "process" => Ok(Action::Process {
            argv: strings(value.get("argv"))?,
            stdin: value
                .get("stdin")
                .and_then(Value::as_str)
                .map(str::to_string),
            env: env_map(value.get("env"))?,
            cwd: value.get("cwd").and_then(Value::as_str).map(str::to_string),
            timeout_ms: value.get("timeout_ms").and_then(Value::as_u64),
        }),
        "shell" => Ok(Action::Shell {
            script: str_field(value, "script")?.to_string(),
            env: env_map(value.get("env"))?,
            cwd: value.get("cwd").and_then(Value::as_str).map(str::to_string),
        }),
        "start_service" => Ok(Action::StartService {
            id: str_field(value, "id")?.to_string(),
            command: strings(value.get("command"))?,
            env: env_map(value.get("env"))?,
            ready: value
                .get("ready")
                .filter(|v| !v.is_null())
                .map(probe_from_json)
                .transpose()?,
        }),
        "stop_service" => Ok(Action::StopService {
            id: str_field(value, "id")?.to_string(),
        }),
        "wait" => Ok(Action::Wait {
            probe: probe_from_json(value.get("probe").ok_or("action wait: missing probe")?)?,
            timeout_ms: value
                .get("timeout_ms")
                .and_then(Value::as_u64)
                .unwrap_or(10_000),
        }),
        "http" => Ok(Action::Http {
            method: str_field(value, "method")?.to_string(),
            url: str_field(value, "url")?.to_string(),
            headers: env_map(value.get("headers"))?,
            body: value
                .get("body")
                .and_then(Value::as_str)
                .map(str::to_string),
            timeout_ms: value.get("timeout_ms").and_then(Value::as_u64),
        }),
        "input" => Ok(Action::Input {
            events: value
                .get("events")
                .and_then(Value::as_array)
                .ok_or("action input: missing events")?
                .iter()
                .map(input_from_json)
                .collect::<Result<Vec<_>, String>>()?,
            target: value
                .get("target")
                .and_then(Value::as_str)
                .map(str::to_string),
        }),
        "capture" => Ok(Action::Capture {
            name: str_field(value, "name")?.to_string(),
            region: value
                .get("region")
                .filter(|v| !v.is_null())
                .map(rect_from_json)
                .transpose()?,
        }),
        other => Err(format!("test plan action: unknown kind `{other}`")),
    }
}

fn input_from_json(value: &Value) -> Result<InputEvent, String> {
    match str_field(value, "kind")? {
        "key_down" => Ok(InputEvent::KeyDown(str_field(value, "key")?.to_string())),
        "key_up" => Ok(InputEvent::KeyUp(str_field(value, "key")?.to_string())),
        "key_press" => Ok(InputEvent::KeyPress(str_field(value, "key")?.to_string())),
        "mouse_move" => Ok(InputEvent::MouseMove {
            x: value.get("x").and_then(Value::as_i64).unwrap_or(0) as i32,
            y: value.get("y").and_then(Value::as_i64).unwrap_or(0) as i32,
        }),
        "mouse_click" => Ok(InputEvent::MouseClick {
            button: str_field(value, "button")?.to_string(),
        }),
        other => Err(format!("test plan input: unknown kind `{other}`")),
    }
}

fn assertion_from_json(value: &Value) -> Result<Assertion, String> {
    let kind = str_field(value, "kind")?;
    let text = |key: &str| -> Result<String, String> { str_field(value, key).map(str::to_string) };
    match kind {
        "exit_code" => Ok(Assertion::ExitCode(
            value.get("code").and_then(Value::as_i64).unwrap_or(0) as i32,
        )),
        "exit_nonzero" => Ok(Assertion::ExitNonZero),
        "stdout_contains" => Ok(Assertion::StdoutContains(text("text")?)),
        "stdout_equals" => Ok(Assertion::StdoutEquals(text("text")?)),
        "stdout_json_pointer" => Ok(Assertion::StdoutJsonPointer {
            pointer: text("pointer")?,
            equals: value.get("equals").cloned().unwrap_or(Value::Null),
        }),
        "stderr_contains" => Ok(Assertion::StderrContains(text("text")?)),
        "file_exists" => Ok(Assertion::FileExists(text("path")?)),
        "file_nonempty" => Ok(Assertion::FileNonEmpty(text("path")?)),
        "sqlite_query" => Ok(Assertion::SqliteQuery {
            db: text("db")?,
            sql: text("sql")?,
            rows: value
                .get("rows")
                .and_then(Value::as_array)
                .ok_or("assertion sqlite_query: missing rows")?
                .iter()
                .map(|row| strings(Some(row)))
                .collect::<Result<Vec<_>, String>>()?,
        }),
        "http_status" => Ok(Assertion::HttpStatus(
            value.get("status").and_then(Value::as_u64).unwrap_or(0) as u16,
        )),
        "http_header_contains" => Ok(Assertion::HttpHeaderContains {
            name: text("name")?,
            value: text("value")?,
        }),
        "http_json_pointer" => Ok(Assertion::HttpJsonPointer {
            pointer: text("pointer")?,
            equals: value.get("equals").cloned().unwrap_or(Value::Null),
        }),
        "http_body_contains" => Ok(Assertion::HttpBodyContains(text("text")?)),
        "ocr_text" => {
            let check = value
                .get("check")
                .ok_or("assertion ocr_text: missing check")?;
            let check_kind = str_field(check, "kind")?;
            let check_text = str_field(check, "text")?.to_string();
            let check = match check_kind {
                "contains_normalized" => OcrCheck::ContainsNormalized(check_text),
                "equals_normalized" => OcrCheck::EqualsNormalized(check_text),
                other => return Err(format!("assertion ocr_text: unknown check `{other}`")),
            };
            Ok(Assertion::OcrText {
                capture: text("capture")?,
                region: value
                    .get("region")
                    .filter(|v| !v.is_null())
                    .map(rect_from_json)
                    .transpose()?,
                lang: value
                    .get("lang")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                psm: value.get("psm").and_then(Value::as_u64).map(|n| n as u8),
                check,
            })
        }
        "frame_region" => {
            let region =
                rect_from_json(value.get("region").ok_or("frame_region: missing region")?)?;
            let check = value.get("check").ok_or("frame_region: missing check")?;
            let check = match str_field(check, "kind")? {
                "digest" => FrameCheck::Digest(str_field(check, "value")?.to_string()),
                "mean_color_range" => FrameCheck::MeanColorRange {
                    min: check.get("min").and_then(Value::as_u64).unwrap_or(0) as u8,
                    max: check.get("max").and_then(Value::as_u64).unwrap_or(255) as u8,
                },
                "changed_pixels" => FrameCheck::ChangedPixels {
                    min: check.get("min").and_then(Value::as_u64),
                    max: check.get("max").and_then(Value::as_u64),
                    threshold: check.get("threshold").and_then(Value::as_u64).unwrap_or(0) as u8,
                },
                other => return Err(format!("frame_region: unknown check `{other}`")),
            };
            Ok(Assertion::FrameRegion {
                capture: text("capture")?,
                region,
                check,
            })
        }
        other => Err(format!("test plan assertion: unknown kind `{other}`")),
    }
}

fn probe_from_json(value: &Value) -> Result<Probe, String> {
    match str_field(value, "kind")? {
        "http_ready" => Ok(Probe::HttpReady {
            method: str_field(value, "method")?.to_string(),
            url: str_field(value, "url")?.to_string(),
        }),
        "tcp_open" => Ok(Probe::TcpOpen {
            host: str_field(value, "host")?.to_string(),
            port: value.get("port").and_then(Value::as_u64).unwrap_or(0) as u16,
        }),
        "file_exists" => Ok(Probe::FileExists {
            path: str_field(value, "path")?.to_string(),
        }),
        "window_appears" => Ok(Probe::WindowAppears {
            name: str_field(value, "name")?.to_string(),
        }),
        other => Err(format!("test plan probe: unknown kind `{other}`")),
    }
}

fn rect_from_json(value: &Value) -> Result<Rect, String> {
    Ok(Rect {
        x: value
            .get("x")
            .and_then(Value::as_u64)
            .ok_or("rect: missing x")? as u32,
        y: value
            .get("y")
            .and_then(Value::as_u64)
            .ok_or("rect: missing y")? as u32,
        width: value
            .get("width")
            .and_then(Value::as_u64)
            .ok_or("rect: missing width")? as u32,
        height: value
            .get("height")
            .and_then(Value::as_u64)
            .ok_or("rect: missing height")? as u32,
    })
}

fn str_field<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("test plan: missing string field `{key}`"))
}

fn strings(value: Option<&Value>) -> Result<Vec<String>, String> {
    value
        .and_then(Value::as_array)
        .ok_or("test plan: missing string array")?
        .iter()
        .map(|row| {
            row.as_str()
                .map(str::to_string)
                .ok_or_else(|| "test plan: non-string array item".to_string())
        })
        .collect()
}

fn env_map(value: Option<&Value>) -> Result<BTreeMap<String, String>, String> {
    let Some(value) = value else {
        return Ok(BTreeMap::new());
    };
    let object = value.as_object().ok_or("test plan: expected object map")?;
    Ok(object
        .iter()
        .map(|(key, value)| (key.clone(), value.as_str().unwrap_or("").to_string()))
        .collect())
}

/// Derive the capability set from the plan's actual operations, so tool
/// probes and refusals cannot drift from the steps that run.
pub fn capabilities_for_cases(cases: &[TestCase]) -> Vec<String> {
    let mut needed = std::collections::BTreeSet::new();
    for case in cases {
        for step in &case.steps {
            match &step.action {
                Action::Process { .. } => {
                    needed.insert("process");
                }
                Action::Shell { .. } => {
                    needed.insert("shell");
                }
                Action::StartService { ready, .. } => {
                    needed.insert("process");
                    if matches!(ready, Some(Probe::HttpReady { .. })) {
                        needed.insert("http");
                    }
                }
                Action::StopService { .. }
                | Action::Wait {
                    probe: Probe::FileExists { .. },
                    ..
                } => {}
                Action::Wait {
                    probe: Probe::HttpReady { .. },
                    ..
                } => {
                    needed.insert("http");
                }
                Action::Wait { .. } => {}
                Action::Http { .. } => {
                    needed.insert("http");
                }
                Action::Input { .. } | Action::Capture { .. } => {
                    needed.insert("display");
                }
            }
            for assertion in &step.expect {
                match assertion {
                    Assertion::FileExists(_) | Assertion::FileNonEmpty(_) => {
                        needed.insert("file");
                    }
                    Assertion::SqliteQuery { .. } => {
                        needed.insert("sqlite");
                    }
                    Assertion::OcrText { .. } => {
                        needed.insert("ocr");
                    }
                    Assertion::FrameRegion { .. } => {
                        needed.insert("display");
                    }
                    Assertion::HttpStatus(_)
                    | Assertion::HttpHeaderContains { .. }
                    | Assertion::HttpJsonPointer { .. }
                    | Assertion::HttpBodyContains(_) => {
                        needed.insert("http");
                    }
                    _ => {}
                }
            }
        }
    }
    needed.into_iter().map(str::to_string).collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessObservation {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub spawn_error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HttpObservation {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileObservation {
    pub exists: bool,
    pub non_empty: bool,
    pub content: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqliteObservation {
    pub rows: Vec<Vec<String>>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcrObservation {
    pub engine: String,
    pub lang: String,
    pub psm: u8,
    pub raw_text: String,
    pub normalized_text: String,
    pub noise_lines: Vec<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameObservation {
    pub digest: String,
    pub mean: Option<f64>,
    pub changed_pixels: Option<u64>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Observation {
    Process(ProcessObservation),
    Http(HttpObservation),
    File(FileObservation),
    Sqlite(SqliteObservation),
    Ocr(OcrObservation),
    Frame(FrameObservation),
    None,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MatchOutcome {
    Matched,
    Mismatch { expected: String, observed: String },
    Refused(String),
}

impl MatchOutcome {
    pub fn matched(&self) -> bool {
        matches!(self, Self::Matched)
    }

    pub fn refused(&self) -> bool {
        matches!(self, Self::Refused(_))
    }

    pub fn to_json(&self, expected: &str) -> Value {
        match self {
            Self::Matched => json!({"expected": expected, "outcome": "matched"}),
            Self::Mismatch { expected, observed } => {
                json!({"expected": expected, "outcome": "mismatch", "observed": observed})
            }
            Self::Refused(reason) => {
                json!({"expected": expected, "outcome": "refused", "reason": reason})
            }
        }
    }
}

pub fn match_assertion(assertion: &Assertion, observation: &Observation) -> MatchOutcome {
    let expected = assertion.expected_label();
    match assertion {
        Assertion::ExitCode(code) => match observation {
            Observation::Process(obs) if obs.spawn_error.is_some() => {
                MatchOutcome::Refused(obs.spawn_error.clone().unwrap_or_default())
            }
            Observation::Process(obs) if obs.timed_out => MatchOutcome::Mismatch {
                expected,
                observed: "timed out".to_string(),
            },
            Observation::Process(obs) if obs.exit_code == Some(*code) => MatchOutcome::Matched,
            Observation::Process(obs) => MatchOutcome::Mismatch {
                expected,
                observed: format!("exit {:?}", obs.exit_code),
            },
            _ => refusal("exit code on non-process observation"),
        },
        Assertion::ExitNonZero => match observation {
            Observation::Process(obs) if obs.spawn_error.is_some() => {
                MatchOutcome::Refused(obs.spawn_error.clone().unwrap_or_default())
            }
            Observation::Process(obs) if obs.timed_out => MatchOutcome::Mismatch {
                expected,
                observed: "timed out".to_string(),
            },
            Observation::Process(obs) if obs.exit_code.is_some_and(|code| code != 0) => {
                MatchOutcome::Matched
            }
            Observation::Process(obs) => MatchOutcome::Mismatch {
                expected,
                observed: format!("exit {:?}", obs.exit_code),
            },
            _ => refusal("non-zero exit on non-process observation"),
        },
        Assertion::StdoutContains(text) | Assertion::StderrContains(text) => {
            let Observation::Process(obs) = observation else {
                return refusal("text assertion on non-process observation");
            };
            let (haystack, field) = match assertion {
                Assertion::StdoutContains(_) => (&obs.stdout, "stdout"),
                _ => (&obs.stderr, "stderr"),
            };
            if haystack.contains(text) {
                MatchOutcome::Matched
            } else {
                MatchOutcome::Mismatch {
                    expected,
                    observed: format!("{field} {:?}", tail(haystack)),
                }
            }
        }
        Assertion::StdoutEquals(text) => match observation {
            Observation::Process(obs) if obs.stdout == *text => MatchOutcome::Matched,
            Observation::Process(obs) => MatchOutcome::Mismatch {
                expected,
                observed: format!("stdout {:?}", tail(&obs.stdout)),
            },
            _ => refusal("stdout assertion on non-process observation"),
        },
        Assertion::StdoutJsonPointer { pointer, equals } => match observation {
            Observation::Process(obs) => match json_pointer(&obs.stdout, pointer) {
                Some(value) if value == *equals => MatchOutcome::Matched,
                Some(value) => MatchOutcome::Mismatch {
                    expected,
                    observed: format!("{value}"),
                },
                None => MatchOutcome::Mismatch {
                    expected,
                    observed: format!(
                        "stdout is not JSON or lacks {pointer}: {:?}",
                        tail(&obs.stdout)
                    ),
                },
            },
            _ => refusal("JSON assertion on non-process observation"),
        },
        Assertion::FileExists(path) | Assertion::FileNonEmpty(path) => match observation {
            Observation::File(obs) => {
                let matched = match assertion {
                    Assertion::FileExists(_) => obs.exists,
                    _ => obs.exists && obs.non_empty,
                };
                if matched {
                    MatchOutcome::Matched
                } else {
                    MatchOutcome::Mismatch {
                        expected,
                        observed: format!(
                            "{path}: exists={} non_empty={}",
                            obs.exists, obs.non_empty
                        ),
                    }
                }
            }
            _ => refusal("file assertion on non-file observation"),
        },
        Assertion::SqliteQuery { rows, .. } => match observation {
            Observation::Sqlite(obs) => {
                if let Some(error) = &obs.error {
                    MatchOutcome::Refused(error.clone())
                } else if obs.rows == *rows {
                    MatchOutcome::Matched
                } else {
                    MatchOutcome::Mismatch {
                        expected,
                        observed: format!("rows {:?}", obs.rows),
                    }
                }
            }
            _ => refusal("sqlite assertion on non-sqlite observation"),
        },
        Assertion::HttpStatus(status) => match observation {
            Observation::Http(obs) if obs.status == *status => MatchOutcome::Matched,
            Observation::Http(obs) => MatchOutcome::Mismatch {
                expected,
                observed: format!("HTTP {}", obs.status),
            },
            _ => refusal("HTTP assertion on non-HTTP observation"),
        },
        Assertion::HttpHeaderContains { name, value } => match observation {
            Observation::Http(obs) => {
                let found = obs
                    .headers
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(name))
                    .map(|(_, found)| found.contains(value))
                    .unwrap_or(false);
                if found {
                    MatchOutcome::Matched
                } else {
                    MatchOutcome::Mismatch {
                        expected,
                        observed: format!("headers {:?}", obs.headers),
                    }
                }
            }
            _ => refusal("HTTP header assertion on non-HTTP observation"),
        },
        Assertion::HttpJsonPointer { pointer, equals } => match observation {
            Observation::Http(obs) => match json_pointer(&obs.body, pointer) {
                Some(value) if value == *equals => MatchOutcome::Matched,
                Some(value) => MatchOutcome::Mismatch {
                    expected,
                    observed: format!("{value}"),
                },
                None => MatchOutcome::Mismatch {
                    expected,
                    observed: format!("body is not JSON or lacks {pointer}: {:?}", tail(&obs.body)),
                },
            },
            _ => refusal("HTTP JSON assertion on non-HTTP observation"),
        },
        Assertion::HttpBodyContains(text) => match observation {
            Observation::Http(obs) if obs.body.contains(text) => MatchOutcome::Matched,
            Observation::Http(obs) => MatchOutcome::Mismatch {
                expected,
                observed: format!("body {:?}", tail(&obs.body)),
            },
            _ => refusal("HTTP body assertion on non-HTTP observation"),
        },
        Assertion::OcrText { check, .. } => match observation {
            Observation::Ocr(obs) => {
                if let Some(error) = &obs.error {
                    MatchOutcome::Refused(error.clone())
                } else {
                    let text = obs.normalized_text.as_str();
                    let matched = match check {
                        OcrCheck::ContainsNormalized(expected_text) => {
                            text.contains(&normalize_whitespace(expected_text))
                        }
                        OcrCheck::EqualsNormalized(expected_text) => {
                            text == normalize_whitespace(expected_text)
                        }
                    };
                    if matched {
                        MatchOutcome::Matched
                    } else {
                        MatchOutcome::Mismatch {
                            expected,
                            observed: format!(
                                "ocr normalized {:?} raw {:?} noise {:?}",
                                tail(text),
                                tail(&obs.raw_text),
                                obs.noise_lines
                            ),
                        }
                    }
                }
            }
            _ => refusal("OCR assertion on non-OCR observation"),
        },
        Assertion::FrameRegion { check, .. } => match observation {
            Observation::Frame(obs) => {
                if let Some(error) = &obs.error {
                    MatchOutcome::Refused(error.clone())
                } else {
                    let matched = match check {
                        FrameCheck::Digest(value) => obs.digest == *value,
                        FrameCheck::MeanColorRange { min, max } => obs
                            .mean
                            .is_some_and(|mean| mean >= *min as f64 && mean <= *max as f64),
                        FrameCheck::ChangedPixels { min, max, .. } => {
                            let changed = obs.changed_pixels.unwrap_or(0);
                            min.is_none_or(|min| changed >= min)
                                && max.is_none_or(|max| changed <= max)
                        }
                    };
                    if matched {
                        MatchOutcome::Matched
                    } else {
                        MatchOutcome::Mismatch {
                            expected,
                            observed: format!(
                                "frame digest {} mean {:?} changed {:?}",
                                obs.digest, obs.mean, obs.changed_pixels
                            ),
                        }
                    }
                }
            }
            _ => refusal("frame assertion on non-frame observation"),
        },
    }
}

fn refusal(reason: &str) -> MatchOutcome {
    MatchOutcome::Refused(reason.to_string())
}

fn tail(text: &str) -> String {
    let mut out: String = text
        .chars()
        .rev()
        .take(240)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    if out.len() < text.len() {
        out = format!("…{out}");
    }
    out
}

pub fn normalize_ocr_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\u{00ad}' | '\u{200b}' | '\u{feff}' => {}
            '\u{00a0}' | '\u{2007}' | '\u{202f}' => out.push(' '),
            '\u{fb01}' => out.push_str("fi"),
            '\u{fb02}' => out.push_str("fl"),
            '\u{fb00}' => out.push_str("ff"),
            '\u{fb03}' => out.push_str("ffi"),
            '\u{fb04}' => out.push_str("ffl"),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201c}' | '\u{201d}' => out.push('"'),
            other => out.push(other),
        }
    }
    normalize_whitespace(&out)
}

pub fn normalize_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn json_pointer(text: &str, pointer: &str) -> Option<Value> {
    let root: Value = serde_json::from_str(text.trim()).ok()?;
    let pointer = pointer.strip_prefix('$').unwrap_or(pointer);
    if pointer.is_empty() {
        return Some(root);
    }
    let mut current = &root;
    let mut rest = pointer;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('.') {
            let end = after.find(['.', '[']).unwrap_or(after.len());
            let key = &after[..end];
            current = current.get(key)?;
            rest = &after[end..];
        } else {
            let after = rest.strip_prefix('[')?;
            let end = after.find(']')?;
            let index: usize = after[..end].parse().ok()?;
            current = current.get(index)?;
            rest = &after[end + 1..];
        }
    }
    Some(current.clone())
}

#[derive(Clone, Debug, PartialEq)]
pub struct AssertionResult {
    pub expected: String,
    pub outcome: MatchOutcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseStatus {
    Matched,
    Failed,
    Refused,
}

impl CaseStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Matched => "matched",
            Self::Failed => "failed",
            Self::Refused => "refused",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StepResult {
    pub action: String,
    pub observation: Value,
    pub assertions: Vec<AssertionResult>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CaseResult {
    pub id: String,
    pub name: String,
    pub acceptance_index: usize,
    pub status: CaseStatus,
    pub steps: Vec<StepResult>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolVersion {
    pub name: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TestReport {
    pub plan_id: String,
    pub feature_id: String,
    pub target: String,
    pub tools: Vec<ToolVersion>,
    pub cases: Vec<CaseResult>,
    /// Runtime replay of learned Horn laws over plan + observation facts.
    pub law_replay: Option<LawReplayReport>,
}

impl TestReport {
    pub fn status(&self) -> CaseStatus {
        if self
            .cases
            .iter()
            .any(|case| case.status == CaseStatus::Failed)
            || self
                .law_replay
                .as_ref()
                .is_some_and(|replay| !replay.matched)
        {
            CaseStatus::Failed
        } else if self
            .cases
            .iter()
            .any(|case| case.status == CaseStatus::Refused)
        {
            CaseStatus::Refused
        } else {
            CaseStatus::Matched
        }
    }

    pub fn counts(&self) -> (usize, usize, usize) {
        let matched = self
            .cases
            .iter()
            .filter(|case| case.status == CaseStatus::Matched)
            .count();
        let failed = self
            .cases
            .iter()
            .filter(|case| case.status == CaseStatus::Failed)
            .count();
        let refused = self
            .cases
            .iter()
            .filter(|case| case.status == CaseStatus::Refused)
            .count();
        (matched, failed, refused)
    }

    pub fn to_json(&self) -> Value {
        let (matched, failed, refused) = self.counts();
        let mut value = json!({
            "schema": "test-report/v1",
            "plan_id": self.plan_id,
            "feature_id": self.feature_id,
            "target": self.target,
            "tools": self.tools.iter().map(|tool| json!({"name": tool.name, "version": tool.version})).collect::<Vec<_>>(),
            "cases": self.cases.iter().map(CaseResult::to_json).collect::<Vec<_>>(),
            "summary": {"matched": matched, "failed": failed, "refused": refused},
            "outcome": self.status().label(),
            "digest": self.stable_digest(),
        });
        if let Some(replay) = &self.law_replay {
            value["law_replay"] = json!({
                "derived": replay.derived,
                "expected": replay.expected,
                "matched": replay.matched,
            });
        }
        value
    }

    pub fn stable_digest(&self) -> String {
        let mut stable = json!({
            "plan_id": self.plan_id,
            "feature_id": self.feature_id,
            "cases": self.cases.iter().map(|case| json!({
                "id": case.id,
                "status": case.status.label(),
                "steps": case.steps.iter().map(|step| json!({
                    "action": step.action,
                    "observation": step.observation,
                    "assertions": step.assertions.iter().map(|item| item.outcome.to_json(&item.expected)).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "outcome": self.status().label(),
        });
        if let Some(replay) = &self.law_replay {
            stable["law_replay"] = json!({
                "derived": replay.derived,
                "expected": replay.expected,
                "matched": replay.matched,
            });
        }
        format!("{:016x}", rheo_effect::document_hash(&stable.to_string()))
    }

    pub fn render_text(&self) -> String {
        let (matched, failed, refused) = self.counts();
        let mut out = String::new();
        out.push_str(&format!("test plan: {} cases\n", self.cases.len()));
        out.push_str(&format!("target: {}\n", self.target));
        if !self.tools.is_empty() {
            out.push_str(&format!(
                "tools: {}\n",
                self.tools
                    .iter()
                    .map(|tool| format!("{} {}", tool.name, tool.version))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        for case in &self.cases {
            out.push_str(&format!(
                "case {}: {}\n",
                case.name,
                case.status.label().to_uppercase()
            ));
            for step in &case.steps {
                out.push_str(&format!("  action: {}\n", step.action));
                if let Some(error) = step.observation.get("error").and_then(Value::as_str) {
                    out.push_str(&format!("    refused: {error}\n"));
                } else if let Some(summary) = observation_summary(&step.observation) {
                    out.push_str(&format!("    observed: {summary}\n"));
                }
                for assertion in &step.assertions {
                    match &assertion.outcome {
                        MatchOutcome::Matched => {
                            out.push_str(&format!(
                                "    expected: {}\n    observed: matched\n",
                                assertion.expected
                            ));
                        }
                        MatchOutcome::Mismatch { observed, .. } => {
                            out.push_str(&format!(
                                "    expected: {}\n    observed: {observed}\n",
                                assertion.expected
                            ));
                        }
                        MatchOutcome::Refused(reason) => {
                            out.push_str(&format!(
                                "    expected: {}\n    refused: {reason}\n",
                                assertion.expected
                            ));
                        }
                    }
                }
            }
        }
        if let Some(replay) = &self.law_replay {
            out.push_str(&format!(
                "law replay: {} (derived: {})\n",
                if replay.matched {
                    "matched"
                } else {
                    "MISMATCH"
                },
                replay.derived.join(", ")
            ));
        }
        out.push_str(&format!(
            "summary: {matched} matched; {failed} failed; {refused} refused\n"
        ));
        out
    }
}

fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
        } else if !ch.is_control() || ch == '\n' || ch == '\t' {
            out.push(ch);
        }
    }
    out
}

fn compact_tail(text: &str, max: usize) -> String {
    let clean = strip_ansi(text);
    let normalized = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.chars().count() <= max {
        return normalized;
    }
    let tail: String = normalized
        .chars()
        .rev()
        .take(max)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("...{tail}")
}

fn observation_summary(observation: &Value) -> Option<String> {
    let kind = observation.get("kind").and_then(Value::as_str)?;
    let summary = match kind {
        "process" => {
            let exit = observation.get("exit_code").cloned().unwrap_or(Value::Null);
            let stdout = observation
                .get("stdout")
                .and_then(Value::as_str)
                .unwrap_or("");
            let stderr = observation
                .get("stderr")
                .and_then(Value::as_str)
                .unwrap_or("");
            let mut summary = format!(
                "exit {exit}; stdout {:?}; stderr {:?}",
                compact_tail(stdout, 180),
                compact_tail(stderr, 120)
            );
            if observation.get("timed_out").and_then(Value::as_bool) == Some(true) {
                summary.push_str("; timed out");
            }
            summary
        }
        "http" => format!(
            "HTTP {} body {:?}",
            observation
                .get("status")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            compact_tail(
                observation
                    .get("body")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
                160
            )
        ),
        "file" => format!(
            "exists={} non_empty={}",
            observation
                .get("exists")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            observation
                .get("non_empty")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        ),
        "sqlite" => format!(
            "rows {:?}",
            observation.get("rows").cloned().unwrap_or(Value::Null)
        ),
        "ocr" => format!(
            "normalized {:?} raw {:?} noise {:?}",
            observation
                .get("normalized_text")
                .and_then(Value::as_str)
                .unwrap_or(""),
            compact_tail(
                observation
                    .get("raw_text")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
                120
            ),
            observation
                .get("noise_lines")
                .cloned()
                .unwrap_or(Value::Null)
        ),
        "frame" => format!(
            "digest {} mean {:?} changed {:?}",
            observation
                .get("digest")
                .and_then(Value::as_str)
                .unwrap_or(""),
            observation.get("mean").cloned().unwrap_or(Value::Null),
            observation
                .get("changed_pixels")
                .cloned()
                .unwrap_or(Value::Null)
        ),
        _ => return None,
    };
    Some(summary)
}

impl CaseResult {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "acceptance_index": self.acceptance_index,
            "status": self.status.label(),
            "steps": self.steps.iter().map(|step| json!({
                "action": step.action,
                "observation": step.observation,
                "assertions": step.assertions.iter().map(|item| item.outcome.to_json(&item.expected)).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    }
}

pub fn observation_json(observation: &Observation) -> Value {
    match observation {
        Observation::Process(obs) => json!({
            "kind": "process",
            "exit_code": obs.exit_code,
            "stdout": obs.stdout,
            "stderr": obs.stderr,
            "timed_out": obs.timed_out,
            "spawn_error": obs.spawn_error,
        }),
        Observation::Http(obs) => json!({
            "kind": "http",
            "status": obs.status,
            "headers": obs.headers,
            "body": obs.body,
        }),
        Observation::File(obs) => json!({
            "kind": "file",
            "exists": obs.exists,
            "non_empty": obs.non_empty,
            "content": obs.content,
        }),
        Observation::Sqlite(obs) => json!({
            "kind": "sqlite",
            "rows": obs.rows,
            "error": obs.error,
        }),
        Observation::Ocr(obs) => json!({
            "kind": "ocr",
            "engine": obs.engine,
            "lang": obs.lang,
            "psm": obs.psm,
            "raw_text": obs.raw_text,
            "normalized_text": obs.normalized_text,
            "noise_lines": obs.noise_lines,
            "error": obs.error,
        }),
        Observation::Frame(obs) => json!({
            "kind": "frame",
            "digest": obs.digest,
            "mean": obs.mean,
            "changed_pixels": obs.changed_pixels,
            "error": obs.error,
        }),
        Observation::None => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(stdout: &str, exit: i32) -> Observation {
        Observation::Process(ProcessObservation {
            exit_code: Some(exit),
            stdout: stdout.to_string(),
            stderr: String::new(),
            timed_out: false,
            spawn_error: None,
        })
    }

    #[test]
    fn matcher_is_total_and_reports_mismatch_or_refusal() {
        let obs = process("hello\n", 0);
        assert_eq!(
            match_assertion(&Assertion::ExitCode(0), &obs),
            MatchOutcome::Matched
        );
        assert_eq!(
            match_assertion(&Assertion::ExitCode(1), &obs),
            MatchOutcome::Mismatch {
                expected: "exit code 1".to_string(),
                observed: "exit Some(0)".to_string()
            }
        );
        assert!(matches!(
            match_assertion(
                &Assertion::StdoutJsonPointer {
                    pointer: "$.ok".into(),
                    equals: json!(true)
                },
                &obs
            ),
            MatchOutcome::Mismatch { .. }
        ));
        assert!(
            match_assertion(
                &Assertion::SqliteQuery {
                    db: "x".into(),
                    sql: "select 1".into(),
                    rows: vec![]
                },
                &obs
            )
            .refused()
        );
    }

    #[test]
    fn json_pointer_and_ocr_normalization_work() {
        let obs = Observation::Http(HttpObservation {
            status: 200,
            headers: BTreeMap::from([("content-type".to_string(), "application/json".to_string())]),
            body: r#"{"item":{"value":"hello"},"rows":[{"x":1}]}"#.to_string(),
        });
        assert!(
            match_assertion(
                &Assertion::HttpJsonPointer {
                    pointer: "$.item.value".into(),
                    equals: json!("hello")
                },
                &obs
            )
            .matched()
        );
        assert!(
            match_assertion(
                &Assertion::HttpJsonPointer {
                    pointer: "$.rows[0].x".into(),
                    equals: json!(1)
                },
                &obs
            )
            .matched()
        );
        assert_eq!(normalize_whitespace(" SCORE \n 1 "), "SCORE 1");
    }

    #[test]
    fn report_digest_is_stable_and_independent_of_target_strings() {
        let plan = TestPlan::new(
            "f",
            vec![Citation::new("doc.md", 1, "write then read")],
            vec!["process".to_string()],
            "target/debug/kv",
            vec![TestCase::new(
                "write-read",
                "write then read",
                0,
                vec![Step::new(
                    Action::Process {
                        argv: vec!["kv".into(), "read".into(), "a".into()],
                        stdin: None,
                        env: BTreeMap::new(),
                        cwd: None,
                        timeout_ms: None,
                    },
                    vec![Assertion::StdoutEquals("hello\n".into())],
                )],
            )],
        );
        let id = plan.id();
        assert_eq!(id.len(), 16);
        let report = TestReport {
            plan_id: id,
            feature_id: "f".into(),
            target: "target/debug/kv".into(),
            tools: vec![ToolVersion {
                name: "kv".into(),
                version: "0".into(),
            }],
            cases: vec![CaseResult {
                id: "write-read".into(),
                name: "write then read".into(),
                acceptance_index: 0,
                status: CaseStatus::Matched,
                steps: vec![StepResult {
                    action: "process kv read a".into(),
                    observation: json!({"stdout": "hello\n"}),
                    assertions: vec![AssertionResult {
                        expected: "stdout equals \"hello\\n\"".into(),
                        outcome: MatchOutcome::Matched,
                    }],
                }],
            }],
            law_replay: None,
        };
        let mut other = report.clone();
        other.target = "/tmp/other/target/debug/kv".into();
        assert_eq!(report.stable_digest(), other.stable_digest());
        other.cases[0].steps[0].observation = json!({"stdout": "different\n"});
        assert_ne!(report.stable_digest(), other.stable_digest());
        assert!(report.render_text().contains("1 matched"));
    }

    #[test]
    fn plan_json_round_trips_and_keeps_identity() {
        let plan = TestPlan::new(
            "f",
            vec![Citation::new("doc.md", 1, "write")],
            vec!["process".to_string()],
            "target/debug/kv",
            vec![TestCase::new(
                "c",
                "case",
                0,
                vec![Step::new(
                    Action::Process {
                        argv: vec!["{binary}".into(), "write".into(), "a".into()],
                        stdin: Some("x".into()),
                        env: BTreeMap::from([("K".into(), "V".into())]),
                        cwd: None,
                        timeout_ms: Some(1000),
                    },
                    vec![
                        Assertion::ExitCode(0),
                        Assertion::StdoutContains("ok".into()),
                        Assertion::SqliteQuery {
                            db: "{case}/kv.sqlite".into(),
                            sql: "select 1".into(),
                            rows: vec![vec!["1".into()]],
                        },
                    ],
                )],
            )],
        );
        let json = plan.to_json();
        let parsed = plan_from_json(&json).expect("parse");
        assert_eq!(parsed.id(), plan.id());
        assert_eq!(
            parsed.cases[0].steps[0].action,
            plan.cases[0].steps[0].action
        );
        assert_eq!(
            parsed.cases[0].steps[0].expect,
            plan.cases[0].steps[0].expect
        );
    }

    #[test]
    fn test_plan_round_trips_through_field_and_refuses_after_retraction() {
        use rheo_reason::field::Field;
        use rheo_reason::field_views::FieldProjection;
        let plan = TestPlan::new(
            "feature-1",
            vec![Citation::new("docs/feature.md", 1, "the suite passes")],
            vec!["process".to_string()],
            "target/debug/demo",
            vec![TestCase::new(
                "case",
                "runs",
                0,
                vec![Step::new(
                    Action::Process {
                        argv: vec!["{binary}".into()],
                        stdin: None,
                        env: BTreeMap::new(),
                        cwd: None,
                        timeout_ms: Some(1000),
                    },
                    vec![Assertion::ExitCode(0)],
                )],
            )],
        )
        .with_form("application");
        let mut field = Field::new();
        plan.project_into(&mut field);
        let replayed =
            TestPlan::from_field(&Field::replay(field.events())).expect("test plan replay");
        assert_eq!(replayed, plan);
        let key = field
            .cells()
            .next()
            .map(|(key, _)| key.clone())
            .expect("plan cell");
        let mut retracted = field;
        assert!(retracted.retract(&key, "plan retracted"));
        assert!(TestPlan::from_field(&retracted).is_err());
    }
}
