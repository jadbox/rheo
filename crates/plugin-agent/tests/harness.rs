use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/gold/project-setup.rhl")
}

fn gold(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../tests/gold/{name}.rhl"))
}

fn sandbox(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("rheo-agent-test-{name}-{}", std::process::id()))
}

#[test]
fn plan_is_cited_and_run_is_validated() {
    let root = sandbox("run");
    let _ = std::fs::remove_dir_all(&root);
    let binary = env!("CARGO_BIN_EXE_rheo-agent");
    let output = Command::new(binary)
        .arg("run")
        .arg(fixture())
        .arg("--goal")
        .arg("run_rust_project")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .output()
        .expect("agent runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("cargo new hello_world  [rust:p12]"),
        "{stdout}"
    );
    assert!(stdout.contains("cd hello_world  [bash:p55]"), "{stdout}");
    assert!(stdout.contains("cargo run  [rust:p14]"), "{stdout}");
    assert!(
        stdout.contains("observe c_ran_hello (exit 0): yes"),
        "{stdout}"
    );
    assert!(
        stdout.contains("plan valid: all predicted effects observed"),
        "{stdout}"
    );
    assert!(root.join("hello_world/Cargo.toml").is_file());
    assert!(root.join("hello_world/src/main.rs").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn run_without_confirmation_does_not_execute() {
    let root = sandbox("confirm");
    let _ = std::fs::remove_dir_all(&root);
    let binary = env!("CARGO_BIN_EXE_rheo-agent");
    let output = Command::new(binary)
        .arg("run")
        .arg(fixture())
        .arg("--goal")
        .arg("init_rust_project")
        .arg("--root")
        .arg(&root)
        .output()
        .expect("agent runs");
    assert_eq!(output.status.code(), Some(1));
    assert!(!root.join("hello_world").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn ask_hello_world_requires_confirmation_then_runs_named_project() {
    let root = sandbox("ask");
    let _ = std::fs::remove_dir_all(&root);
    let binary = env!("CARGO_BIN_EXE_rheo-agent");
    let request =
        "write a bash command that initializes a new folder for a hello world Rust project";
    let pending = Command::new(binary)
        .arg("ask")
        .arg(request)
        .arg("--root")
        .arg(&root)
        .output()
        .expect("ask runs");
    assert_eq!(pending.status.code(), Some(1));
    assert!(!root.join("hello_world").exists());

    let run = Command::new(binary)
        .arg("ask")
        .arg("run a rust project called demo")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .output()
        .expect("ask run");
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert_eq!(run.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("cargo new demo  [rust:p12]"), "{stdout}");
    assert!(
        stdout.contains("plan valid: all predicted effects observed"),
        "{stdout}"
    );
    assert!(root.join("demo/Cargo.toml").is_file());
    assert!(root.join("demo/src/main.rs").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn traces_fold_into_a_law_and_predict_heldout() {
    let root = sandbox("learn");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("sandbox");
    let binary = env!("CARGO_BIN_EXE_rheo-agent");
    let mut traces = Vec::new();
    for name in ["demo", "alpha", "beta"] {
        let trace = root.join(format!("{name}.trace"));
        let output = Command::new(binary)
            .arg("ask")
            .arg(format!("run a rust project called {name}"))
            .arg("--root")
            .arg(&root)
            .arg("--yes")
            .arg("--trace")
            .arg(&trace)
            .output()
            .expect("agent ask");
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        assert!(trace.is_file());
        traces.push(trace);
    }
    let learn = Command::new(binary)
        .arg("learn")
        .arg(&traces[0])
        .arg(&traces[1])
        .arg("--heldout")
        .arg(&traces[2])
        .output()
        .expect("agent learn");
    let stdout = String::from_utf8_lossy(&learn.stdout);
    assert_eq!(learn.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("law cargo_new_hello: cargo new {name}"),
        "{stdout}"
    );
    assert!(stdout.contains("heldout=3/3"), "{stdout}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn learned_action_is_admitted_and_a_conflict_refuses() {
    let root = sandbox("python");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("sandbox");
    let binary = env!("CARGO_BIN_EXE_rheo-agent");
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/gold/python-seed.rhl");
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/gold/python-base.rhl");
    let mut traces = Vec::new();
    for name in ["one", "two", "held"] {
        let trace = root.join(format!("{name}.trace"));
        let output = Command::new(binary)
            .arg("run")
            .arg(&seed)
            .arg("--goal")
            .arg("init_python_venv")
            .arg("--root")
            .arg(root.join(name))
            .arg("--name")
            .arg(name)
            .arg("--yes")
            .arg("--trace")
            .arg(&trace)
            .output()
            .expect("seed run");
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        traces.push(trace);
    }
    let learned = root.join("python-learned.rhl");
    let learn = Command::new(binary)
        .arg("learn")
        .arg(&traces[0])
        .arg(&traces[1])
        .arg("--heldout")
        .arg(&traces[2])
        .arg("--admit")
        .arg(&base)
        .arg("--out")
        .arg(&learned)
        .arg("--action")
        .arg("venv_py")
        .arg("--name")
        .arg("py_demo")
        .arg("--goal")
        .arg("init_python_venv")
        .output()
        .expect("learn");
    let stdout = String::from_utf8_lossy(&learn.stdout);
    assert_eq!(learn.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("law venv_py: python3 -m venv .venv"),
        "{stdout}"
    );
    assert!(stdout.contains("heldout=1/1"), "{stdout}");
    assert!(stdout.contains("admitted venv_py"), "{stdout}");

    let run_root = root.join("learned");
    let run = Command::new(binary)
        .arg("run")
        .arg(&learned)
        .arg("--goal")
        .arg("init_python_venv")
        .arg("--root")
        .arg(&run_root)
        .arg("--yes")
        .output()
        .expect("learned run");
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert_eq!(run.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("observe c_venv_py (dir .venv): yes"),
        "{stdout}"
    );
    assert!(stdout.contains("plan valid"), "{stdout}");
    assert!(run_root.join(".venv").is_dir());

    let conflicting_base = root.join("conflicting-base.rhl");
    let conflicting_source = std::fs::read_to_string(&seed)
        .expect("python seed")
        .replace(".venv", ".venv2");
    std::fs::write(&conflicting_base, conflicting_source).expect("conflicting base");
    let refused_out = root.join("conflicting.rhl");
    let refused = Command::new(binary)
        .arg("learn")
        .arg(&traces[0])
        .arg(&traces[1])
        .arg("--heldout")
        .arg(&traces[2])
        .arg("--admit")
        .arg(&conflicting_base)
        .arg("--out")
        .arg(&refused_out)
        .arg("--action")
        .arg("venv_py")
        .arg("--name")
        .arg("py_demo")
        .arg("--goal")
        .arg("init_python_venv")
        .output()
        .expect("conflicting learn");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("already exists"), "{stderr}");
    assert!(!refused_out.exists());

    let readmitted_out = root.join("readmitted.rhl");
    let readmitted = Command::new(binary)
        .arg("learn")
        .arg(&traces[0])
        .arg(&traces[1])
        .arg("--heldout")
        .arg(&traces[2])
        .arg("--admit")
        .arg(&learned)
        .arg("--out")
        .arg(&readmitted_out)
        .arg("--action")
        .arg("venv_py")
        .arg("--name")
        .arg("py_demo")
        .arg("--goal")
        .arg("init_python_venv")
        .output()
        .expect("readmitted learn");
    let stderr = String::from_utf8_lossy(&readmitted.stderr);
    assert_eq!(readmitted.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("already exists"), "{stderr}");
    assert!(!readmitted_out.exists());

    let bad_goal_out = root.join("bad-goal.rhl");
    let bad_goal = Command::new(binary)
        .arg("learn")
        .arg(&traces[0])
        .arg(&traces[1])
        .arg("--heldout")
        .arg(&traces[2])
        .arg("--admit")
        .arg(&base)
        .arg("--out")
        .arg(&bad_goal_out)
        .arg("--action")
        .arg("venv_py")
        .arg("--name")
        .arg("py_demo")
        .arg("--goal")
        .arg("missing_goal")
        .output()
        .expect("bad goal learn");
    let stderr = String::from_utf8_lossy(&bad_goal.stderr);
    assert_eq!(bad_goal.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("does not plan `missing_goal`"), "{stderr}");
    assert!(!bad_goal_out.exists());

    let incomplete_out = root.join("incomplete.rhl");
    let incomplete = Command::new(binary)
        .arg("learn")
        .arg(&traces[0])
        .arg("--out")
        .arg(&incomplete_out)
        .output()
        .expect("incomplete learn");
    let stderr = String::from_utf8_lossy(&incomplete.stderr);
    assert_eq!(incomplete.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("must be used together"), "{stderr}");
    assert!(!incomplete_out.exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn html5_cookbook_law_is_admitted_and_plans_the_page() {
    let root = sandbox("html5");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("sandbox");
    let binary = env!("CARGO_BIN_EXE_rheo-agent");
    let seed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/gold/html5-video-seed.rhl");
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/gold/html5-video-base.rhl");
    let mut traces = Vec::new();
    for name in ["one", "two", "held"] {
        let trace = root.join(format!("{name}.trace"));
        let output = Command::new(binary)
            .arg("run")
            .arg(&seed)
            .arg("--goal")
            .arg("html5_video_page")
            .arg("--root")
            .arg(root.join(name))
            .arg("--name")
            .arg(name)
            .arg("--yes")
            .arg("--trace")
            .arg(&trace)
            .output()
            .expect("seed run");
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        traces.push(trace);
    }
    let learned = root.join("html5-learned.rhl");
    let learn = Command::new(binary)
        .arg("learn")
        .arg(&traces[0])
        .arg(&traces[1])
        .arg("--heldout")
        .arg(&traces[2])
        .arg("--admit")
        .arg(&base)
        .arg("--out")
        .arg(&learned)
        .arg("--action")
        .arg("write_video")
        .arg("--name")
        .arg("site")
        .arg("--goal")
        .arg("html5_video_page")
        .output()
        .expect("learn");
    let stdout = String::from_utf8_lossy(&learn.stdout);
    assert_eq!(learn.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("law write_video: printf"), "{stdout}");
    assert!(stdout.contains("heldout=4/4"), "{stdout}");
    assert!(stdout.contains("admitted write_video"), "{stdout}");

    let run_root = root.join("learned");
    let run = Command::new(binary)
        .arg("run")
        .arg(&learned)
        .arg("--goal")
        .arg("html5_video_page")
        .arg("--root")
        .arg(&run_root)
        .arg("--yes")
        .output()
        .expect("learned run");
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert_eq!(run.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("observe c_file_index (file site/index.html): yes"),
        "{stdout}"
    );
    assert!(
        stdout.contains("observe c_has_video (exit 0): yes"),
        "{stdout}"
    );
    assert!(stdout.contains("plan valid"), "{stdout}");
    let html = std::fs::read_to_string(run_root.join("site/index.html")).expect("page");
    assert!(html.contains("<video"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn occupied_root_plans_cargo_init_from_probes() {
    let root = sandbox("occupied");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("hello_world")).expect("existing project");
    let trace = root.join("occupied.trace");
    let binary = env!("CARGO_BIN_EXE_rheo-agent");
    let output = Command::new(binary)
        .arg("run")
        .arg(fixture())
        .arg("--goal")
        .arg("init_rust_project")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .arg("--trace")
        .arg(&trace)
        .output()
        .expect("occupied run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("probe c_dir_hello (dir hello_world): yes"),
        "{stdout}"
    );
    assert!(stdout.contains("cargo init  [rust:p12]"), "{stdout}");
    assert!(
        !stdout.contains("cargo new hello_world  [rust:p12]"),
        "{stdout}"
    );
    assert!(stdout.contains("plan valid"), "{stdout}");
    let trace = std::fs::read_to_string(trace).expect("trace");
    assert!(trace.contains("initial\t"), "{trace}");
    assert!(trace.contains("c_dir_hello"), "{trace}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_failed_command_replans_once_from_the_observed_state() {
    let root = sandbox("replan");
    let _ = std::fs::remove_dir_all(&root);
    let trace = root.join("replan.trace");
    let binary = env!("CARGO_BIN_EXE_rheo-agent");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/gold/replan.rhl");
    let output = Command::new(binary)
        .arg("run")
        .arg(&fixture)
        .arg("--goal")
        .arg("finish")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .arg("--trace")
        .arg(&trace)
        .output()
        .expect("replan run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("touch flag; exit 7"), "{stdout}");
    assert!(stdout.contains("exit: 7"), "{stdout}");
    assert_eq!(
        stdout.matches("replanning from the observed state").count(),
        1
    );
    assert!(
        stdout.contains("1. test -f flag && touch checked"),
        "{stdout}"
    );
    assert!(stdout.contains("plan valid"), "{stdout}");
    assert_eq!(stdout.matches("exit: 7").count(), 1, "{stdout}");
    let trace = std::fs::read_to_string(&trace).expect("trace");
    assert!(trace.contains("initial\tc_flag"), "{trace}");
    assert!(trace.contains("step\tcheck_flag"), "{trace}");
    assert!(!trace.contains("make_flag"), "{trace}");
    let _ = std::fs::remove_dir_all(&root);
}

const PROBE_CATALOG: &str = r#"
sort action.
sort condition.
sort goal.
sort command.
sort kind.
sort value.
pred action(action).
pred command(action, command).
pred requires(action, condition).
pred creates(action, condition).
pred deletes(action, condition).
pred initial(condition).
pred goal(goal, condition).
pred observe(condition, kind, value).
pred probe(condition, kind, value).
fact @src("test:probe") action(use_tool).
fact @src("test:probe") command(use_tool, "true").
fact @src("test:probe") requires(use_tool, c_tool_missing).
fact @src("test:probe") creates(use_tool, c_done).
fact @src("test:probe") observe(c_done, exit, "0").
fact @src("test:probe") goal(done, c_done).
"#;

fn probe_catalog(root: &Path, kind: &str, value: &str) -> PathBuf {
    std::fs::create_dir_all(root).expect("probe root");
    let path = root.join("catalog.rhl");
    std::fs::write(
        &path,
        format!(
            "{PROBE_CATALOG}fact @src(\"test:probe\") probe(c_tool_missing, {kind}, \"{value}\").\n"
        ),
    )
    .expect("probe catalog");
    path
}

#[test]
fn unknown_probe_kind_refuses() {
    let root = sandbox("probe-kind");
    let _ = std::fs::remove_dir_all(&root);
    let catalog = probe_catalog(&root, "nonsense", "x");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-agent"))
        .arg("run")
        .arg(&catalog)
        .arg("--goal")
        .arg("done")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .output()
        .expect("unknown probe run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("unknown probe kind `nonsense`"), "{stderr}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn missing_tool_probe_refuses_plan() {
    let root = sandbox("probe-tool");
    let _ = std::fs::remove_dir_all(&root);
    let catalog = probe_catalog(&root, "tool", "rheo-agent-absent-tool-xyz");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-agent"))
        .arg("run")
        .arg(&catalog)
        .arg("--goal")
        .arg("done")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .output()
        .expect("missing tool run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stdout}{stderr}");
    assert!(
        stdout.contains("probe c_tool_missing (tool rheo-agent-absent-tool-xyz): no"),
        "{stdout}"
    );
    assert!(
        stderr.contains("no plan within the search bound"),
        "{stderr}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn sandbox_blocks_writes_outside_the_root() {
    let root = sandbox("sandbox");
    let _ = std::fs::remove_dir_all(&root);
    let outside = Path::new("/tmp/rheo-agent-sandbox-escape");
    let _ = std::fs::remove_file(outside);
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-agent"))
        .arg("run")
        .arg(gold("sandbox-escape"))
        .arg("--goal")
        .arg("escape_goal")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .output()
        .expect("sandbox run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(2), "{stdout}");
    assert!(stdout.contains("exit: 1"), "{stdout}");
    assert!(stdout.contains("plan invalid"), "{stdout}");
    assert!(
        !outside.exists(),
        "host write escaped: {}",
        outside.display()
    );
    let _ = std::fs::remove_file(outside);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn quoted_cwd_is_an_observed_effect() {
    let root = sandbox("space-cwd");
    let _ = std::fs::remove_dir_all(&root);
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-agent"))
        .arg("run")
        .arg(gold("space-cwd"))
        .arg("--goal")
        .arg("space_goal")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .output()
        .expect("space cwd run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("cwd: "), "{stdout}");
    assert!(stdout.contains("my site"), "{stdout}");
    assert!(
        stdout.contains("observe c_cwd_site (cwd my site): yes"),
        "{stdout}"
    );
    assert!(stdout.contains("plan valid"), "{stdout}");
    assert!(root.join("my site").is_dir());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn cwd_effect_cannot_escape_the_workspace() {
    let root = sandbox("cwd-escape");
    let _ = std::fs::remove_dir_all(&root);
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-agent"))
        .arg("run")
        .arg(gold("cwd-escape"))
        .arg("--goal")
        .arg("cwd_escape")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .output()
        .expect("cwd escape run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("escapes the workspace"), "{stderr}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn absolute_observation_refuses() {
    let root = sandbox("absolute");
    let _ = std::fs::remove_dir_all(&root);
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-agent"))
        .arg("run")
        .arg(gold("absolute-observe"))
        .arg("--goal")
        .arg("absolute_goal")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .output()
        .expect("absolute observation run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stderr}");
    assert!(stderr.contains("is absolute"), "{stderr}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn tool_probe_does_not_run_shell_fragments() {
    let root = sandbox("probe-injection");
    let _ = std::fs::remove_dir_all(&root);
    let injection = Path::new("/tmp/rheo-agent-probe-injection");
    let _ = std::fs::remove_file(injection);
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-agent"))
        .arg("run")
        .arg(gold("tool-probe"))
        .arg("--goal")
        .arg("tool_goal")
        .arg("--root")
        .arg(&root)
        .arg("--yes")
        .output()
        .expect("tool probe run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stdout}{stderr}");
    assert!(
        stdout.contains("probe c_tool (tool cargo; touch /tmp/rheo-agent-probe-injection): no"),
        "{stdout}"
    );
    assert!(
        stderr.contains("no plan within the search bound"),
        "{stderr}"
    );
    assert!(
        !injection.exists(),
        "tool probe ran a shell fragment: {}",
        injection.display()
    );
    let _ = std::fs::remove_file(injection);
    let _ = std::fs::remove_dir_all(&root);
}
