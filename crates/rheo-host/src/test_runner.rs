//! The one deterministic test-plan runner: process/http/display drivers and
//! text/file/sqlite/frame/ocr observers behind the typed plan IR.

use crate::ocr::{self, OcrOptions};
use rheo_code::test_plan::{
    Action, Assertion, CaseResult, CaseStatus, FileObservation, FrameCheck, FrameObservation,
    HttpObservation, InputEvent, LawReplayReport, MatchOutcome, Observation, OcrObservation, Probe,
    ProcessObservation, SqliteObservation, StepResult, TestPlan, TestReport, ToolVersion,
    json_pointer, match_assertion, observation_json,
};
use rheo_reason::learned::derive_facts;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

const IO_LIMIT: usize = 256 * 1024;
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(1);

pub struct TestRunner {
    root: PathBuf,
    ocr_script: PathBuf,
    keep_artifacts: bool,
}

impl TestRunner {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let root = std::fs::canonicalize(&root).unwrap_or(root);
        Self {
            root,
            ocr_script: ocr::default_script(),
            keep_artifacts: std::env::var_os("RHEO_KEEP_TEST_ARTIFACTS").is_some(),
        }
    }

    pub fn with_ocr_script(mut self, script: impl Into<PathBuf>) -> Self {
        self.ocr_script = script.into();
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn probe(&self, plan: &TestPlan) -> Result<Vec<ToolVersion>, String> {
        let mut tools = BTreeMap::new();
        for capability in &plan.required_capabilities {
            match capability.as_str() {
                "process" | "file" => {}
                "shell" => {
                    let version = probe_program("bash", &["--version"]).map_err(|_| {
                        "capability_unavailable: bash is required by `shell`".to_string()
                    })?;
                    tools.insert(
                        "bash".to_string(),
                        ToolVersion {
                            name: "bash".to_string(),
                            version,
                        },
                    );
                }
                "sqlite" => {
                    let version = probe_program("sqlite3", &["--version"]).map_err(|_| {
                        "capability_unavailable: sqlite3 is required by `sqlite`".to_string()
                    })?;
                    tools.insert(
                        "sqlite3".to_string(),
                        ToolVersion {
                            name: "sqlite3".to_string(),
                            version,
                        },
                    );
                }
                "http" => {
                    let version = probe_program("curl", &["--version"]).map_err(|_| {
                        "capability_unavailable: curl is required by `http`".to_string()
                    })?;
                    tools.insert(
                        "curl".to_string(),
                        ToolVersion {
                            name: "curl".to_string(),
                            version,
                        },
                    );
                }
                "ocr" => {
                    if !self.ocr_script.is_file() {
                        return Err(format!(
                            "capability_unavailable: OCR helper not found at {}",
                            self.ocr_script.display()
                        ));
                    }
                    let version = probe_program("tesseract", &["--version"]).map_err(|_| {
                        "capability_unavailable: tesseract is required by `ocr`".to_string()
                    })?;
                    let langs = Command::new("tesseract")
                        .args(["--list-langs"])
                        .output()
                        .map_err(|_| "capability_unavailable: tesseract".to_string())?;
                    let listed = String::from_utf8_lossy(&langs.stdout).into_owned();
                    let mut required = vec!["eng".to_string()];
                    for case in &plan.cases {
                        for step in &case.steps {
                            for assertion in &step.expect {
                                if let Assertion::OcrText {
                                    lang: Some(lang), ..
                                } = assertion
                                {
                                    required.push(lang.clone());
                                }
                            }
                        }
                    }
                    for lang in required {
                        if !listed.lines().any(|line| line.trim() == lang) {
                            return Err(format!(
                                "capability_unavailable: tesseract language `{lang}` is missing"
                            ));
                        }
                    }
                    tools.insert(
                        "tesseract".to_string(),
                        ToolVersion {
                            name: "tesseract".to_string(),
                            version,
                        },
                    );
                }
                "display" => {
                    for (program, args) in [
                        ("Xvfb", &["-help"][..]),
                        ("xdotool", &["--version"][..]),
                        ("import", &["-version"][..]),
                        ("convert", &["-version"][..]),
                    ] {
                        let version = probe_program(program, args).map_err(|_| {
                            format!("capability_unavailable: {program} is required by `display`")
                        })?;
                        tools.insert(
                            program.to_ascii_lowercase(),
                            ToolVersion {
                                name: program.to_ascii_lowercase(),
                                version,
                            },
                        );
                    }
                }
                other => {
                    return Err(format!(
                        "capability_unavailable: unknown capability `{other}`"
                    ));
                }
            }
        }
        Ok(tools.into_values().collect())
    }

    pub fn run(&self, plan: &TestPlan) -> Result<TestReport, String> {
        let tools = self.probe(plan)?;
        let binary = self.prepare_binary(plan)?;
        let plan_id = plan.id();
        let mut cases = Vec::new();
        for case in &plan.cases {
            cases.push(self.run_case(plan, &plan_id, case, &binary)?);
        }
        let law_replay = plan.learned_laws.as_ref().map(|laws| {
            let all_matched = cases.iter().all(|case| case.status == CaseStatus::Matched);
            let mut facts = laws.facts.clone();
            for case in &cases {
                facts.push(format!("executed(program,{})", case.id));
                if case.status == CaseStatus::Matched {
                    facts.push(format!("passed(program,{})", case.id));
                }
            }
            if all_matched {
                facts.push("has_true_premises(program)".to_string());
                facts.push("has_runtime_witness(program)".to_string());
            }
            let closure = derive_facts(&laws.rules, &facts);
            let base: BTreeSet<String> = laws.facts.iter().cloned().collect();
            let derived: Vec<String> = closure
                .iter()
                .filter(|fact| !base.contains(*fact))
                .cloned()
                .collect();
            let matched = laws
                .expected
                .iter()
                .all(|expected| closure.contains(expected));
            LawReplayReport {
                derived,
                expected: laws.expected.clone(),
                matched,
            }
        });
        Ok(TestReport {
            plan_id,
            feature_id: plan.feature_id.clone(),
            target: plan.target.clone(),
            tools,
            cases,
            law_replay,
        })
    }

    pub fn write_report(&self, report: &TestReport) -> Result<PathBuf, String> {
        let dir = self.root.join(".rheo").join("reports");
        fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let path = dir.join(format!("{}.json", report.plan_id));
        let text =
            serde_json::to_string_pretty(&report.to_json()).map_err(|error| error.to_string())?;
        fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(path)
    }

    fn prepare_binary(&self, plan: &TestPlan) -> Result<PathBuf, String> {
        let target = self.root.join(&plan.target);
        if self.root.join("Cargo.toml").is_file() {
            let output = Command::new("cargo")
                .args(["build", "--quiet"])
                .current_dir(&self.root)
                .env("CARGO_TARGET_DIR", self.root.join("target"))
                .output()
                .map_err(|error| format!("portable build failed: {error}"))?;
            if !output.status.success() {
                let tail = String::from_utf8_lossy(&output.stderr)
                    .lines()
                    .rev()
                    .take(12)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n");
                return Err(format!("build_failed: cargo build failed\n{tail}"));
            }
        }
        if !target.is_file() {
            return Err(format!(
                "build_failed: target binary not found: {}",
                target.display()
            ));
        }
        Ok(target)
    }

    fn run_case(
        &self,
        plan: &TestPlan,
        plan_id: &str,
        case: &rheo_code::test_plan::TestCase,
        binary: &Path,
    ) -> Result<CaseResult, String> {
        let stamp = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let safe_case: String = case
            .id
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                    ch
                } else {
                    '_'
                }
            })
            .collect();
        let dir = std::env::temp_dir().join(format!(
            "rheo-test-{}-{}-{}-{}",
            std::process::id(),
            &plan_id[..plan_id.len().min(8)],
            safe_case,
            stamp
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let port = free_port()?;
        let mut vars = BTreeMap::new();
        vars.insert("case".to_string(), dir.display().to_string());
        vars.insert("root".to_string(), self.root.display().to_string());
        vars.insert("binary".to_string(), binary.display().to_string());
        vars.insert("port".to_string(), port.to_string());
        vars.insert("base_url".to_string(), format!("http://127.0.0.1:{port}"));
        let needs_display = case
            .steps
            .iter()
            .any(|step| matches!(step.action, Action::Input { .. } | Action::Capture { .. }));
        let mut context = CaseContext {
            dir: dir.clone(),
            vars,
            services: BTreeMap::new(),
            captures: BTreeMap::new(),
            prev_capture: None,
            last_capture: None,
            ocr_cache: BTreeMap::new(),
            display: None,
        };
        if needs_display {
            match start_display(&dir) {
                Ok((display, child)) => {
                    context
                        .vars
                        .insert("display".to_string(), format!(":{display}"));
                    context.display = Some(DisplaySession { display, child });
                }
                Err(error) => {
                    let result = CaseResult {
                        id: case.id.clone(),
                        name: case.name.clone(),
                        acceptance_index: case.acceptance_index,
                        status: CaseStatus::Refused,
                        steps: vec![StepResult {
                            action: "display".to_string(),
                            observation: json!({"error": error}),
                            assertions: Vec::new(),
                        }],
                    };
                    if !self.keep_artifacts {
                        let _ = fs::remove_dir_all(&dir);
                    }
                    return Ok(result);
                }
            }
        }

        let mut status = CaseStatus::Matched;
        let mut steps = Vec::new();
        'steps: for step in &case.steps {
            let observation = match self.perform(plan, &step.action, &mut context) {
                Ok(obs) => obs,
                Err(error) => {
                    status = CaseStatus::Refused;
                    steps.push(StepResult {
                        action: step.action.label(),
                        observation: json!({"error": error}),
                        assertions: Vec::new(),
                    });
                    break 'steps;
                }
            };
            let mut assertion_results = Vec::new();
            for assertion in &step.expect {
                let observed = self.observe_assertion(assertion, &observation, &mut context);
                let outcome = match_assertion(assertion, &observed);
                if matches!(outcome, MatchOutcome::Mismatch { .. }) {
                    status = CaseStatus::Failed;
                } else if matches!(outcome, MatchOutcome::Refused(_))
                    && status == CaseStatus::Matched
                {
                    status = CaseStatus::Refused;
                }
                assertion_results.push(rheo_code::test_plan::AssertionResult {
                    expected: assertion.expected_label(),
                    outcome,
                });
            }
            steps.push(StepResult {
                action: step.action.label(),
                observation: observation_json(&observation),
                assertions: assertion_results,
            });
            if status != CaseStatus::Matched {
                break;
            }
            // Service teardown is an action; a case can also leave a service
            // running only until the implicit cleanup below.
        }
        for service in context.services.values_mut() {
            terminate(&mut service.child);
        }
        if let Some(display) = context.display.as_mut() {
            terminate(&mut display.child);
        }
        if !self.keep_artifacts {
            let _ = fs::remove_dir_all(&dir);
        }
        Ok(CaseResult {
            id: case.id.clone(),
            name: case.name.clone(),
            acceptance_index: case.acceptance_index,
            status,
            steps,
        })
    }

    fn perform(
        &self,
        plan: &TestPlan,
        action: &Action,
        ctx: &mut CaseContext,
    ) -> Result<Observation, String> {
        match action {
            Action::Process {
                argv,
                stdin,
                env,
                cwd,
                timeout_ms,
            } => {
                if argv.is_empty() {
                    return Err("process action has empty argv".to_string());
                }
                let argv: Vec<String> = argv
                    .iter()
                    .map(|value| substitute(value, &ctx.vars))
                    .collect();
                let mut command = Command::new(&argv[0]);
                command.args(&argv[1..]);
                command.current_dir(resolve_cwd(cwd.as_deref(), ctx)?);
                apply_env(&mut command, env, ctx);
                if stdin.is_some() {
                    command.stdin(Stdio::piped());
                } else {
                    command.stdin(Stdio::null());
                }
                command.stdout(Stdio::piped()).stderr(Stdio::piped());
                command.process_group(0);
                let mut child = match command.spawn() {
                    Ok(child) => child,
                    Err(error) => {
                        return Ok(Observation::Process(ProcessObservation {
                            exit_code: None,
                            stdout: String::new(),
                            stderr: String::new(),
                            timed_out: false,
                            spawn_error: Some(format!("{}: {error}", argv[0])),
                        }));
                    }
                };
                if let Some(stdin) = stdin
                    && let Some(mut pipe) = child.stdin.take()
                {
                    let data = substitute(stdin, &ctx.vars);
                    let _ = pipe.write_all(data.as_bytes());
                }
                let timeout = Duration::from_millis(timeout_ms.unwrap_or(plan.timeout_ms).max(1));
                Ok(Observation::Process(run_child(child, timeout)?))
            }
            Action::Shell { script, env, cwd } => {
                let mut command = Command::new("bash");
                command.arg("-c").arg(substitute(script, &ctx.vars));
                command.current_dir(resolve_cwd(cwd.as_deref(), ctx)?);
                apply_env(&mut command, env, ctx);
                command
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped());
                command.process_group(0);
                let child = command.spawn().map_err(|error| format!("bash: {error}"))?;
                Ok(Observation::Process(run_child(
                    child,
                    Duration::from_millis(plan.timeout_ms.max(1)),
                )?))
            }
            Action::StartService {
                id,
                command,
                env,
                ready,
            } => {
                if command.is_empty() {
                    return Err("start_service has empty command".to_string());
                }
                let argv: Vec<String> = command
                    .iter()
                    .map(|value| substitute(value, &ctx.vars))
                    .collect();
                let log_path = ctx.dir.join(format!("service-{id}.log"));
                let log = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&log_path)
                    .map_err(|error| format!("{}: {error}", log_path.display()))?;
                let mut cmd = Command::new(&argv[0]);
                cmd.args(&argv[1..]);
                cmd.current_dir(&ctx.dir);
                apply_env(&mut cmd, env, ctx);
                cmd.stdin(Stdio::null());
                cmd.stdout(Stdio::from(
                    log.try_clone().map_err(|error| error.to_string())?,
                ));
                cmd.stderr(Stdio::from(log));
                cmd.process_group(0);
                let child = cmd
                    .spawn()
                    .map_err(|error| format!("{}: {error}", argv[0]))?;
                ctx.services.insert(id.clone(), Service { child });
                if let Some(probe) = ready {
                    let deadline =
                        Instant::now() + Duration::from_millis(plan.timeout_ms.clamp(1, 15_000));
                    loop {
                        if let Some(service) = ctx.services.get_mut(id)
                            && let Ok(Some(status)) = service.child.try_wait()
                        {
                            let log = fs::read_to_string(&log_path).unwrap_or_default();
                            return Err(format!(
                                "service `{id}` exited ({status}) before ready:\n{}",
                                tail(&log)
                            ));
                        }
                        if probe_ready(probe, &ctx.vars).unwrap_or(false) {
                            break;
                        }
                        if Instant::now() >= deadline {
                            if let Some(mut service) = ctx.services.remove(id) {
                                terminate(&mut service.child);
                            }
                            return Err(format!("timeout waiting for service `{id}` readiness"));
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
                Ok(Observation::None)
            }
            Action::StopService { id } => {
                if let Some(mut service) = ctx.services.remove(id) {
                    terminate(&mut service.child);
                    Ok(Observation::None)
                } else {
                    Err(format!("stop_service: unknown service `{id}`"))
                }
            }
            Action::Wait { probe, timeout_ms } => {
                let deadline = Instant::now() + Duration::from_millis((*timeout_ms).max(1));
                loop {
                    if probe_ready(probe, &ctx.vars).unwrap_or(false) {
                        return Ok(Observation::None);
                    }
                    if Instant::now() >= deadline {
                        return Err(format!("timeout waiting for {probe:?}"));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            Action::Http {
                method,
                url,
                headers,
                body,
                timeout_ms,
            } => {
                let url = substitute(url, &ctx.vars);
                let method = if method.trim().is_empty() {
                    "GET"
                } else {
                    method.as_str()
                };
                let headers: Vec<(String, String)> = headers
                    .iter()
                    .map(|(key, value)| (key.clone(), substitute(value, &ctx.vars)))
                    .collect();
                let body = body.as_ref().map(|value| substitute(value, &ctx.vars));
                let timeout = timeout_ms.unwrap_or(plan.timeout_ms).max(1);
                Ok(Observation::Http(http_request(
                    method,
                    &url,
                    &headers,
                    body.as_deref(),
                    timeout,
                    &ctx.dir,
                )?))
            }
            Action::Input { events, target } => {
                let display = ctx
                    .display
                    .as_ref()
                    .ok_or("input action requires a display")?
                    .display;
                if let Some(target) = target {
                    let target = substitute(target, &ctx.vars);
                    let _ = Command::new("xdotool")
                        .args(["search", "--name", &target, "windowfocus"])
                        .env("DISPLAY", format!(":{display}"))
                        .status();
                }
                for event in events {
                    send_input(display, event)?;
                    std::thread::sleep(Duration::from_millis(60));
                }
                Ok(Observation::None)
            }
            Action::Capture { name, region } => {
                let display = ctx
                    .display
                    .as_ref()
                    .ok_or("capture action requires a display")?
                    .display;
                let path = ctx.dir.join(format!("capture-{name}.png"));
                let output = Command::new("import")
                    .args(["-display", &format!(":{display}"), "-window", "root"])
                    .arg(&path)
                    .output()
                    .map_err(|error| format!("import: {error}"))?;
                if !output.status.success() {
                    return Err(format!(
                        "import failed: {}",
                        String::from_utf8_lossy(&output.stderr).trim()
                    ));
                }
                if region.is_some() {
                    // Region is applied when observed, keeping the raw capture intact.
                }
                let previous = ctx.last_capture.take();
                if previous.is_some() {
                    ctx.prev_capture = previous;
                }
                ctx.last_capture = Some(name.clone());
                ctx.captures.insert(name.clone(), path);
                Ok(Observation::None)
            }
        }
    }

    fn observe_assertion(
        &self,
        assertion: &Assertion,
        action_observation: &Observation,
        ctx: &mut CaseContext,
    ) -> Observation {
        match assertion {
            Assertion::FileExists(path) | Assertion::FileNonEmpty(path) => {
                let path = substitute(path, &ctx.vars);
                let full = if Path::new(&path).is_absolute() {
                    PathBuf::from(&path)
                } else {
                    ctx.dir.join(&path)
                };
                Observation::File(file_observation(&full))
            }
            Assertion::SqliteQuery { db, sql, .. } => {
                let db = substitute(db, &ctx.vars);
                let full = if Path::new(&db).is_absolute() {
                    PathBuf::from(&db)
                } else {
                    ctx.dir.join(&db)
                };
                let sql = substitute(sql, &ctx.vars);
                Observation::Sqlite(sqlite_query(&full, &sql))
            }
            Assertion::OcrText {
                capture,
                region,
                lang,
                psm,
                ..
            } => {
                let Some(path) = ctx.captures.get(capture).cloned() else {
                    return Observation::Ocr(OcrObservation {
                        engine: "tesseract".to_string(),
                        lang: lang.clone().unwrap_or_else(|| "eng".to_string()),
                        psm: psm.unwrap_or(11),
                        raw_text: String::new(),
                        normalized_text: String::new(),
                        noise_lines: Vec::new(),
                        error: Some(format!("capture `{capture}` not found")),
                    });
                };
                let options = OcrOptions {
                    lang: lang.clone().unwrap_or_else(|| "eng".to_string()),
                    psm: psm.unwrap_or(11),
                };
                let key = format!(
                    "{}|{:?}|{}|{}",
                    path.display(),
                    region,
                    options.lang,
                    options.psm
                );
                if let Some(cached) = ctx.ocr_cache.get(&key) {
                    return Observation::Ocr(cached.clone());
                }
                let source = if let Some(region) = region {
                    match crop_capture(&path, *region, &ctx.dir) {
                        Ok(cropped) => cropped,
                        Err(error) => {
                            return Observation::Ocr(OcrObservation {
                                engine: "tesseract".to_string(),
                                lang: options.lang,
                                psm: options.psm,
                                raw_text: String::new(),
                                normalized_text: String::new(),
                                noise_lines: Vec::new(),
                                error: Some(error),
                            });
                        }
                    }
                } else {
                    path
                };
                let observation = match ocr::read_image_with(&self.ocr_script, &source, &options) {
                    Ok(obs) => obs,
                    Err(error) => OcrObservation {
                        engine: "tesseract".to_string(),
                        lang: options.lang.clone(),
                        psm: options.psm,
                        raw_text: String::new(),
                        normalized_text: String::new(),
                        noise_lines: Vec::new(),
                        error: Some(error),
                    },
                };
                ctx.ocr_cache.insert(key, observation.clone());
                Observation::Ocr(observation)
            }
            Assertion::FrameRegion {
                capture,
                region,
                check,
            } => {
                let Some(path) = ctx.captures.get(capture).cloned() else {
                    return Observation::Frame(FrameObservation {
                        digest: String::new(),
                        mean: None,
                        changed_pixels: None,
                        error: Some(format!("capture `{capture}` not found")),
                    });
                };
                let previous = ctx
                    .prev_capture
                    .as_ref()
                    .and_then(|name| ctx.captures.get(name))
                    .cloned();
                match frame_observation(&path, Some(*region), check, previous.as_deref(), &ctx.dir)
                {
                    Ok(obs) => Observation::Frame(obs),
                    Err(error) => Observation::Frame(FrameObservation {
                        digest: String::new(),
                        mean: None,
                        changed_pixels: None,
                        error: Some(error),
                    }),
                }
            }
            _ => action_observation.clone(),
        }
    }
}

struct CaseContext {
    dir: PathBuf,
    vars: BTreeMap<String, String>,
    services: BTreeMap<String, Service>,
    captures: BTreeMap<String, PathBuf>,
    prev_capture: Option<String>,
    last_capture: Option<String>,
    ocr_cache: BTreeMap<String, OcrObservation>,
    display: Option<DisplaySession>,
}

struct Service {
    child: Child,
}

struct DisplaySession {
    display: u32,
    child: Child,
}

fn substitute(text: &str, vars: &BTreeMap<String, String>) -> String {
    let mut output = text.to_string();
    for (key, value) in vars {
        output = output.replace(&format!("{{{key}}}"), value);
    }
    output
}

fn resolve_cwd(cwd: Option<&str>, ctx: &CaseContext) -> Result<PathBuf, String> {
    match cwd {
        Some(cwd) => {
            let path = substitute(cwd, &ctx.vars);
            let path = if Path::new(&path).is_absolute() {
                PathBuf::from(path)
            } else {
                ctx.dir.join(path)
            };
            if !path.is_dir() {
                return Err(format!("cwd is not a directory: {}", path.display()));
            }
            Ok(path)
        }
        None => Ok(ctx.dir.clone()),
    }
}

fn apply_env(command: &mut Command, env: &BTreeMap<String, String>, ctx: &CaseContext) {
    for (key, value) in env {
        command.env(key, substitute(value, &ctx.vars));
    }
    // A test plan asserts the declared terminal frame, so host color
    // preferences must not rewrite it. An explicit plan env still wins.
    if !env.contains_key("NO_COLOR") {
        command.env_remove("NO_COLOR");
    }
    command.env("RHEO_TEST_CASE_DIR", &ctx.dir);
    if let Some(binary) = ctx.vars.get("binary") {
        command.env("RHEO_TEST_BINARY", binary);
    }
    if let Some(display) = ctx.vars.get("display") {
        command.env("DISPLAY", display);
    }
}

fn probe_program(program: &str, args: &[&str]) -> Result<String, ()> {
    let output = Command::new(program).args(args).output().map_err(|_| ())?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let line = stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(program);
    if output.status.success() || !line.is_empty() {
        Ok(line.chars().take(120).collect())
    } else {
        Err(())
    }
}

fn free_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|error| error.to_string())?;
    listener
        .local_addr()
        .map(|addr| addr.port())
        .map_err(|error| error.to_string())
}

fn start_display(dir: &Path) -> Result<(u32, Child), String> {
    for number in 90u32..220 {
        if Path::new(&format!("/tmp/.X11-unix/X{number}")).exists() {
            continue;
        }
        let child = Command::new("Xvfb")
            .args([
                &format!(":{number}"),
                "-screen",
                "0",
                "640x360x24",
                "-nolisten",
                "tcp",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map_err(|error| format!("Xvfb: {error}"))?;
        let socket = PathBuf::from(format!("/tmp/.X11-unix/X{number}"));
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if socket.exists() {
                return Ok((number, child));
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        let mut child = child;
        terminate(&mut child);
    }
    let _ = dir;
    Err("no free Xvfb display found".to_string())
}

fn send_input(display: u32, event: &InputEvent) -> Result<(), String> {
    let env = format!(":{display}");
    let status = match event {
        InputEvent::KeyDown(key) => Command::new("xdotool")
            .args(["keydown", "--clearmodifiers", key])
            .env("DISPLAY", &env)
            .status(),
        InputEvent::KeyUp(key) => Command::new("xdotool")
            .args(["keyup", "--clearmodifiers", key])
            .env("DISPLAY", &env)
            .status(),
        InputEvent::KeyPress(key) => Command::new("xdotool")
            .args(["key", "--clearmodifiers", key])
            .env("DISPLAY", &env)
            .status(),
        InputEvent::MouseMove { x, y } => Command::new("xdotool")
            .args(["mousemove", &x.to_string(), &y.to_string()])
            .env("DISPLAY", &env)
            .status(),
        InputEvent::MouseClick { button } => Command::new("xdotool")
            .args(["click", button])
            .env("DISPLAY", &env)
            .status(),
    }
    .map_err(|error| format!("xdotool: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("xdotool failed: {event:?}"))
    }
}

fn run_child(mut child: Child, timeout: Duration) -> Result<ProcessObservation, String> {
    let stdout = child
        .stdout
        .take()
        .map(|pipe| std::thread::spawn(move || read_captured(pipe)));
    let stderr = child
        .stderr
        .take()
        .map(|pipe| std::thread::spawn(move || read_captured(pipe)));
    let start = Instant::now();
    let mut timed_out = false;
    let exit_code = loop {
        match child.try_wait().map_err(|error| error.to_string())? {
            Some(status) => break status.code(),
            None if start.elapsed() >= timeout => {
                terminate(&mut child);
                timed_out = true;
                break child.wait().ok().and_then(|status| status.code());
            }
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    };
    let stdout = stdout
        .and_then(|handle| handle.join().ok())
        .map(|captured| captured.text)
        .unwrap_or_default();
    let stderr = stderr
        .and_then(|handle| handle.join().ok())
        .map(|captured| captured.text)
        .unwrap_or_default();
    Ok(ProcessObservation {
        exit_code,
        stdout,
        stderr,
        timed_out,
        spawn_error: None,
    })
}

struct Captured {
    text: String,
}

fn read_captured<R: Read>(mut reader: R) -> Captured {
    let mut kept = Vec::new();
    let mut total = 0usize;
    let mut buffer = [0u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                total += count;
                if kept.len() < IO_LIMIT {
                    let room = IO_LIMIT - kept.len();
                    kept.extend_from_slice(&buffer[..count.min(room)]);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    let mut text = String::from_utf8_lossy(&kept).into_owned();
    if total > kept.len() {
        text.push_str("\n[truncated]");
    }
    Captured { text }
}

fn terminate(child: &mut Child) {
    let pid = child.id() as i32;
    unsafe {
        libc::kill(-pid, libc::SIGTERM);
    }
    let deadline = Instant::now() + Duration::from_millis(500);
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
    let _ = child.wait();
}

fn probe_ready(probe: &Probe, vars: &BTreeMap<String, String>) -> Result<bool, String> {
    match probe {
        Probe::FileExists { path } => {
            let path = substitute(path, vars);
            Ok(Path::new(&path).is_file())
        }
        Probe::TcpOpen { host, port } => {
            let address = format!("{host}:{port}");
            let Ok(mut addrs) = std::net::ToSocketAddrs::to_socket_addrs(&address) else {
                return Ok(false);
            };
            let Some(addr) = addrs.next() else {
                return Ok(false);
            };
            Ok(TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok())
        }
        Probe::WindowAppears { name } => {
            let Ok(status) = Command::new("xdotool")
                .args(["search", "--name", name])
                .env(
                    "DISPLAY",
                    vars.get("display").map(String::as_str).unwrap_or(""),
                )
                .status()
            else {
                return Ok(false);
            };
            Ok(status.success())
        }
        Probe::HttpReady { method, url } => {
            let url = substitute(url, vars);
            let output = Command::new("curl")
                .args([
                    "-sS",
                    "-o",
                    "/dev/null",
                    "-w",
                    "%{http_code}",
                    "--max-time",
                    "1",
                    "-X",
                    method,
                ])
                .arg(&url)
                .output();
            Ok(output
                .ok()
                .filter(|output| output.status.success())
                .and_then(|output| {
                    String::from_utf8_lossy(&output.stdout)
                        .trim()
                        .parse::<u16>()
                        .ok()
                })
                .is_some_and(|code| code != 0))
        }
    }
}

fn http_request(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: Option<&str>,
    timeout: u64,
    dir: &Path,
) -> Result<HttpObservation, String> {
    let stamp = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let header_path = dir.join(format!("http-{stamp}.headers"));
    let body_path = dir.join(format!("http-{stamp}.body"));
    let request_path = dir.join(format!("http-{stamp}.request"));
    let mut command = Command::new("curl");
    command.args([
        "-sS",
        "--max-time",
        &timeout.to_string(),
        "-X",
        method,
        "-D",
        &header_path.display().to_string(),
        "-o",
        &body_path.display().to_string(),
        "-w",
        "%{http_code}",
    ]);
    for (name, value) in headers {
        command.arg("-H").arg(format!("{name}: {value}"));
    }
    if let Some(body) = body {
        fs::write(&request_path, body)
            .map_err(|error| format!("{}: {error}", request_path.display()))?;
        command
            .arg("--data-binary")
            .arg(format!("@{}", request_path.display()));
    }
    command.arg(url);
    let output = command.output().map_err(|error| format!("curl: {error}"))?;
    let status = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<u16>()
        .unwrap_or(0);
    let mut response_headers = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(&header_path) {
        for line in text.lines() {
            if let Some((name, value)) = line.split_once(':') {
                let name = name.trim().to_ascii_lowercase();
                if !name.is_empty() && !name.starts_with("http/") {
                    response_headers.insert(name, value.trim().to_string());
                }
            }
        }
    }
    let body = fs::read_to_string(&body_path)
        .unwrap_or_else(|_| String::from_utf8_lossy(&output.stderr).into_owned());
    Ok(HttpObservation {
        status,
        headers: response_headers,
        body,
    })
}

fn file_observation(path: &Path) -> FileObservation {
    let Ok(metadata) = fs::metadata(path) else {
        return FileObservation {
            exists: false,
            non_empty: false,
            content: None,
        };
    };
    let exists = metadata.is_file();
    let non_empty = exists && metadata.len() > 0;
    let content = if exists && metadata.len() <= IO_LIMIT as u64 {
        fs::read_to_string(path).ok()
    } else {
        None
    };
    FileObservation {
        exists,
        non_empty,
        content,
    }
}

fn sqlite_query(db: &Path, sql: &str) -> SqliteObservation {
    let output = Command::new("sqlite3")
        .arg("--json")
        .arg(db)
        .arg(sql)
        .output();
    let output = match output {
        Ok(output) => output,
        Err(error) => {
            return SqliteObservation {
                rows: Vec::new(),
                error: Some(format!("sqlite3: {error}")),
            };
        }
    };
    if !output.status.success() {
        return SqliteObservation {
            rows: Vec::new(),
            error: Some(String::from_utf8_lossy(&output.stderr).trim().to_string()),
        };
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return SqliteObservation {
            rows: Vec::new(),
            error: None,
        };
    }
    let value: Value = match serde_json::from_str(trimmed) {
        Ok(value) => value,
        Err(error) => {
            return SqliteObservation {
                rows: Vec::new(),
                error: Some(format!("sqlite3 JSON: {error}")),
            };
        }
    };
    let rows = value
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| {
                    row.as_object()
                        .map(|object| {
                            object
                                .values()
                                .map(|value| match value {
                                    Value::String(text) => text.clone(),
                                    other => other.to_string(),
                                })
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default();
    SqliteObservation { rows, error: None }
}

fn crop_capture(
    path: &Path,
    region: rheo_code::test_plan::Rect,
    dir: &Path,
) -> Result<PathBuf, String> {
    let stamp = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let target = dir.join(format!("crop-{stamp}.png"));
    let geometry = format!(
        "{}x{}+{}+{}",
        region.width, region.height, region.x, region.y
    );
    let output = Command::new("convert")
        .arg(path)
        .args(["-crop", &geometry, "+repage"])
        .arg(&target)
        .output()
        .map_err(|error| format!("convert: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "convert crop failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(target)
}

fn frame_rgb(
    path: &Path,
    region: Option<rheo_code::test_plan::Rect>,
    dir: &Path,
) -> Result<(Vec<u8>, u32, u32), String> {
    let source = if let Some(region) = region {
        crop_capture(path, region, dir)?
    } else {
        path.to_path_buf()
    };
    let dimensions = Command::new("identify")
        .args(["-format", "%w %h"])
        .arg(&source)
        .output()
        .map_err(|error| format!("identify: {error}"))?;
    if !dimensions.status.success() {
        return Err(format!(
            "identify failed: {}",
            String::from_utf8_lossy(&dimensions.stderr).trim()
        ));
    }
    let dims = String::from_utf8_lossy(&dimensions.stdout);
    let mut parts = dims.split_whitespace();
    let width: u32 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or("identify width")?;
    let height: u32 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or("identify height")?;
    let raw = Command::new("convert")
        .arg(&source)
        .args(["-depth", "8", "rgb:-"])
        .output()
        .map_err(|error| format!("convert: {error}"))?;
    if !raw.status.success() {
        return Err(format!(
            "convert failed: {}",
            String::from_utf8_lossy(&raw.stderr).trim()
        ));
    }
    Ok((raw.stdout, width, height))
}

fn frame_digest(bytes: &[u8]) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn frame_observation(
    path: &Path,
    region: Option<rheo_code::test_plan::Rect>,
    check: &FrameCheck,
    previous: Option<&Path>,
    dir: &Path,
) -> Result<FrameObservation, String> {
    let (bytes, _, _) = frame_rgb(path, region, dir)?;
    let digest = frame_digest(&bytes);
    let mean = if bytes.is_empty() {
        None
    } else {
        Some(bytes.iter().map(|byte| *byte as f64).sum::<f64>() / bytes.len() as f64)
    };
    let changed_pixels = if matches!(check, FrameCheck::ChangedPixels { .. }) {
        let Some(previous) = previous else {
            return Ok(FrameObservation {
                digest,
                mean,
                changed_pixels: Some(0),
                error: None,
            });
        };
        let (prior, _, _) = frame_rgb(previous, region, dir)?;
        let threshold = match check {
            FrameCheck::ChangedPixels { threshold, .. } => *threshold,
            _ => 1,
        };
        let pixels = bytes.len().min(prior.len()) / 3;
        let mut changed = 0u64;
        for index in 0..pixels {
            let at = index * 3;
            let delta = (bytes[at] as i32 - prior[at] as i32).abs()
                + (bytes[at + 1] as i32 - prior[at + 1] as i32).abs()
                + (bytes[at + 2] as i32 - prior[at + 2] as i32).abs();
            if delta >= threshold as i32 * 3 {
                changed += 1;
            }
        }
        Some(changed)
    } else {
        None
    };
    Ok(FrameObservation {
        digest,
        mean,
        changed_pixels,
        error: None,
    })
}

fn tail(text: &str) -> String {
    text.chars()
        .rev()
        .take(1200)
        .collect::<String>()
        .chars()
        .rev()
        .collect()
}

pub struct TestLoopResult {
    pub report: TestReport,
    pub iterations: u32,
    pub report_path: PathBuf,
}

/// Run a test plan, allowing at most `max_iterations` bounded codegen passes.
/// On a failed pass, `revise` may rewrite generated code and return `true` to
/// re-run; the loop never exceeds three passes.
pub fn run_test_loop<F>(
    runner: &TestRunner,
    plan: &TestPlan,
    max_iterations: u32,
    mut revise: F,
) -> Result<TestLoopResult, String>
where
    F: FnMut(&TestReport) -> Result<bool, String>,
{
    let limit = max_iterations.clamp(1, 3);
    for iteration in 1..=limit {
        let report = runner.run(plan)?;
        let report_path = runner.write_report(&report)?;
        if report.status() == CaseStatus::Matched || iteration == limit {
            return Ok(TestLoopResult {
                report,
                iterations: iteration,
                report_path,
            });
        }
        if !revise(&report)? {
            return Ok(TestLoopResult {
                report,
                iterations: iteration,
                report_path,
            });
        }
    }
    unreachable!("the bounded loop always returns by the final iteration")
}

pub fn render_plan_json(plan: &TestPlan) -> Value {
    match plan.to_json() {
        value if json_pointer(&value.to_string(), "$").is_some() => value,
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_code::proposal::Citation;
    use rheo_code::test_plan::{LearnedLawPlan, Step, TestCase, TestPlan};

    fn script_plan(dir: &Path, script: &str) -> TestPlan {
        let tool = dir.join("bin").join("tool");
        fs::create_dir_all(tool.parent().unwrap()).expect("bin");
        fs::write(&tool, format!("#!/usr/bin/env bash\n{script}\n")).expect("script");
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).expect("chmod");
        TestPlan::new(
            "test",
            vec![Citation::new("doc.md", 1, "prints hello")],
            vec!["process".to_string()],
            "bin/tool",
            vec![TestCase::new(
                "hello",
                "prints hello",
                0,
                vec![Step::new(
                    Action::Process {
                        argv: vec!["{binary}".to_string()],
                        stdin: None,
                        env: BTreeMap::new(),
                        cwd: None,
                        timeout_ms: None,
                    },
                    vec![
                        Assertion::ExitCode(0),
                        Assertion::StdoutContains("hello".to_string()),
                    ],
                )],
            )],
        )
    }

    #[test]
    fn process_plan_matches_and_mismatch_reports_observed() {
        let dir = std::env::temp_dir().join(format!("rheo-test-runner-{}-ok", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let runner = TestRunner::new(&dir);
        let plan = script_plan(&dir, "echo hello");
        let report = runner.run(&plan).expect("run");
        assert_eq!(
            report.status(),
            CaseStatus::Matched,
            "{}",
            report.render_text()
        );
        assert!(report.render_text().contains("1 matched"));
        let bad = script_plan(&dir, "echo goodbye; exit 2");
        let report = runner.run(&bad).expect("run bad");
        assert_eq!(report.status(), CaseStatus::Failed);
        let text = report.render_text();
        assert!(text.contains("expected: exit code 0"), "{text}");
        assert!(
            text.contains("goodbye") || text.contains("exit Some(2)"),
            "{text}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn learned_laws_replay_over_runtime_case_facts() {
        let dir = std::env::temp_dir().join(format!(
            "rheo-test-runner-{}-law-replay",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let runner = TestRunner::new(&dir);
        let laws = LearnedLawPlan {
            rules: vec![
                "valid(?a) :- has_valid_form(?a).".to_string(),
                "sound(?a) :- valid(?a), has_true_premises(?a).".to_string(),
            ],
            facts: vec!["has_valid_form(program)".to_string()],
            expected: vec!["valid(program)".to_string(), "sound(program)".to_string()],
        };
        let plan = script_plan(&dir, "echo hello").with_learned_laws(laws.clone());
        let report = runner.run(&plan).expect("run");
        let replay = report.law_replay.as_ref().expect("law replay");
        assert!(replay.matched, "{replay:?}");
        assert!(
            replay.derived.contains(&"sound(program)".to_string()),
            "{replay:?}"
        );
        assert!(
            report.render_text().contains("law replay: matched"),
            "{}",
            report.render_text()
        );

        let bad = script_plan(&dir, "echo goodbye; exit 2").with_learned_laws(laws);
        let report = runner.run(&bad).expect("run bad");
        assert_eq!(report.status(), CaseStatus::Failed);
        let replay = report.law_replay.as_ref().expect("law replay");
        assert!(!replay.matched, "{replay:?}");
        assert!(!replay.derived.contains(&"sound(program)".to_string()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_capability_tool_refuses_before_running() {
        let dir =
            std::env::temp_dir().join(format!("rheo-test-runner-{}-probe", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let runner = TestRunner::new(&dir);
        let mut plan = script_plan(&dir, "echo hello");
        plan.required_capabilities
            .push("does-not-exist".to_string());
        let error = runner.run(&plan).expect_err("refuse");
        assert!(error.contains("capability_unavailable"), "{error}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn http_service_plan_runs_through_curl_and_json_observers() {
        if probe_program("python3", &["--version"]).is_err()
            || probe_program("curl", &["--version"]).is_err()
        {
            eprintln!("skip: python3 or curl unavailable");
            return;
        }
        let dir =
            std::env::temp_dir().join(format!("rheo-test-runner-{}-http", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let mut plan = script_plan(&dir, "echo unused");
        plan.required_capabilities = vec!["process".to_string(), "http".to_string()];
        plan.cases = vec![TestCase::new(
            "post-then-get",
            "post then get item",
            0,
            vec![
                Step::new(
                    Action::StartService {
                        id: "kv-http".to_string(),
                        command: vec!["python3".to_string(), "{root}/server.py".to_string()],
                        env: BTreeMap::from([("PORT".to_string(), "{port}".to_string())]),
                        ready: Some(Probe::HttpReady {
                            method: "GET".to_string(),
                            url: "{base_url}/health".to_string(),
                        }),
                    },
                    vec![],
                ),
                Step::new(
                    Action::Http {
                        method: "POST".to_string(),
                        url: "{base_url}/items".to_string(),
                        headers: BTreeMap::from([(
                            "Content-Type".to_string(),
                            "application/json".to_string(),
                        )]),
                        body: Some(r#"{"id":"a","value":"hello"}"#.to_string()),
                        timeout_ms: Some(5_000),
                    },
                    vec![
                        Assertion::HttpStatus(201),
                        Assertion::HttpJsonPointer {
                            pointer: "$.value".to_string(),
                            equals: json!("hello"),
                        },
                    ],
                ),
                Step::new(
                    Action::Http {
                        method: "GET".to_string(),
                        url: "{base_url}/items/a".to_string(),
                        headers: BTreeMap::new(),
                        body: None,
                        timeout_ms: Some(5_000),
                    },
                    vec![
                        Assertion::HttpStatus(200),
                        Assertion::HttpHeaderContains {
                            name: "content-type".to_string(),
                            value: "json".to_string(),
                        },
                        Assertion::HttpJsonPointer {
                            pointer: "$.value".to_string(),
                            equals: json!("hello"),
                        },
                    ],
                ),
                Step::new(
                    Action::StopService {
                        id: "kv-http".to_string(),
                    },
                    vec![],
                ),
            ],
        )];
        fs::write(
            dir.join("server.py"),
            r#"import http.server, json, os
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args): pass
    def send_json(self, status, body):
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
    def do_GET(self):
        if self.path == "/health": self.send_json(200, {"ok": True})
        elif self.path == "/items/a": self.send_json(200, {"value": "hello"})
        else: self.send_json(404, {})
    def do_POST(self):
        n = int(self.headers.get("Content-Length", "0"))
        item = json.loads(self.rfile.read(n) or b"{}")
        self.send_json(201, {"id": item.get("id"), "value": item.get("value")})
port = int(os.environ["PORT"])
http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
"#,
        )
        .expect("server");
        let runner = TestRunner::new(&dir);
        let report = runner.run(&plan).expect("run http plan");
        assert_eq!(
            report.status(),
            CaseStatus::Matched,
            "{}",
            report.render_text()
        );
        assert!(
            report.render_text().contains("1 matched"),
            "{}",
            report.render_text()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn display_capture_ocr_matches_hud_and_kills_changed_text() {
        if probe_program("Xvfb", &["-help"]).is_err()
            || probe_program("xdotool", &["--version"]).is_err()
            || probe_program("import", &["-version"]).is_err()
            || probe_program("convert", &["-version"]).is_err()
            || probe_program("tesseract", &["--version"]).is_err()
        {
            eprintln!("skip: Xvfb/xdotool/import/convert/tesseract/xmessage unavailable");
            return;
        }
        let dir =
            std::env::temp_dir().join(format!("rheo-test-runner-{}-display", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let hud = dir.join("hud.png");
        let made = Command::new("convert")
            .args([
                "-size",
                "400x120",
                "xc:black",
                "-fill",
                "white",
                "-pointsize",
                "48",
                "-gravity",
                "center",
                "-annotate",
                "0",
                "SCORE 42",
            ])
            .arg(&hud)
            .output()
            .expect("convert hud");
        assert!(
            made.status.success(),
            "convert hud: {}",
            String::from_utf8_lossy(&made.stderr)
        );
        let make_plan = |expected: &str| {
            let mut plan = script_plan(&dir, "echo unused");
            plan.required_capabilities = vec![
                "process".to_string(),
                "display".to_string(),
                "ocr".to_string(),
            ];
            plan.cases = vec![TestCase::new(
                "hud-ocr",
                "hud ocr",
                0,
                vec![
                    Step::new(
                        Action::StartService {
                            id: "hud".to_string(),
                            command: vec![
                                "display".to_string(),
                                "-geometry".to_string(),
                                "400x120+120+120".to_string(),
                                "{root}/hud.png".to_string(),
                            ],
                            env: BTreeMap::new(),
                            ready: Some(Probe::WindowAppears {
                                name: "hud".to_string(),
                            }),
                        },
                        vec![],
                    ),
                    Step::new(
                        Action::Input {
                            events: vec![InputEvent::KeyPress("Right".to_string())],
                            target: Some("hud".to_string()),
                        },
                        vec![],
                    ),
                    Step::new(
                        Action::Capture {
                            name: "hud".to_string(),
                            region: None,
                        },
                        vec![Assertion::OcrText {
                            capture: "hud".to_string(),
                            region: None,
                            lang: Some("eng".to_string()),
                            psm: Some(11),
                            check: rheo_code::test_plan::OcrCheck::ContainsNormalized(
                                expected.to_string(),
                            ),
                        }],
                    ),
                    Step::new(
                        Action::StopService {
                            id: "hud".to_string(),
                        },
                        vec![],
                    ),
                ],
            )];
            plan
        };
        let runner = TestRunner::new(&dir);
        let report = runner.run(&make_plan("SCORE 42")).expect("run display");
        assert_eq!(
            report.status(),
            CaseStatus::Matched,
            "{}",
            report.render_text()
        );
        let report = runner.run(&make_plan("SCORE 99")).expect("run mutant");
        assert_eq!(
            report.status(),
            CaseStatus::Failed,
            "{}",
            report.render_text()
        );
        assert!(
            report.render_text().contains("SCORE 99"),
            "{}",
            report.render_text()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bounded_loop_revises_code_and_stops_at_three_passes() {
        let dir =
            std::env::temp_dir().join(format!("rheo-test-runner-{}-loop", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let runner = TestRunner::new(&dir);
        let plan = script_plan(&dir, "echo wrong; exit 1");
        let mut passes = 0;
        let result = run_test_loop(&runner, &plan, 10, |_report| {
            passes += 1;
            let tool = dir.join("bin").join("tool");
            fs::write(&tool, "#!/usr/bin/env bash\necho hello\n").expect("revise");
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).expect("chmod");
            Ok(true)
        })
        .expect("loop");
        assert_eq!(result.iterations, 2, "{}", result.report.render_text());
        assert_eq!(result.report.status(), CaseStatus::Matched);
        assert_eq!(passes, 1);

        let plan = script_plan(&dir, "echo wrong; exit 1");
        let mut revisions = 0;
        let result = run_test_loop(&runner, &plan, 99, |_report| {
            revisions += 1;
            Ok(true)
        })
        .expect("bounded loop");
        assert_eq!(result.iterations, 3);
        assert_eq!(result.report.status(), CaseStatus::Failed);
        assert_eq!(
            revisions, 2,
            "revision only runs between passes, never after pass three"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
