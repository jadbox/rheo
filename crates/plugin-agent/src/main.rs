//! `rheo-agent`: a thin, sandboxed harness over the rheo-reason planner.
//!
//! The harness does not reason. It asks `rheo-reason` for a plan, shows the
//! cited steps, executes them in a sandbox after confirmation, and compares the
//! predicted effects with the observed state.

mod intent;

use rheo_math::lp::{self, Constraint, Model, Relation, Sense, Term, VariableSpec};
use rheo_math::spec::{ActivitySpec, Spec, SpecConstraint, SpecTerm, ValueSpec};
use rheo_reason::plan::{Catalog, Observation, Plan};
use rheo_reason::trace::{ObservedEffect, Trace, TraceStep};
use rheo_reason::{evaluate, parse_program};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

const CATALOG: &str = include_str!("../../../tests/gold/project-setup.rhl");

fn usage() {
    println!(
        "rheo-agent
Usage:
  rheo-agent plan <catalog.rhl> --goal <name> [--max-depth <n>]
  rheo-agent run  <catalog.rhl> --goal <name> --root <dir> --yes [--max-depth <n>]
  rheo-agent ask  \"<request>\" --root <dir> [--yes] [--max-depth <n>] [--trace <file>]
  rheo-agent learn <trace...> [--heldout <trace>] [--admit <base.rhl> --out <file> [--action <name>] [--name <project>] [--goal <name>]]
  rheo-agent solve <model.json> [--json]
  rheo-agent make <catalog.rhl> --goal <name> [--json]
  rheo-agent study <spec.json> [--text <doc>] [--json]

`solve` takes a declared LP/MILP model and returns a checked solution and a
certificate. `study` solves a unit-checked, source-attested declarative spec
(with intervals and optional `--text` measurement bindings). `make` builds the model from action costs, supplies, capacities,
and demands in the catalog. `run` and `ask` execute only with --yes, in the
given root directory.

The general prompt -> bash agent is the default `agent` plugin in `rheo`:
  rheo -p 'create a folder called test and ...'
This binary keeps the catalog, LP, learning, and study tools."
    );
}

fn catalog_from_source(source: &str, label: &str) -> Result<Catalog, String> {
    let program = parse_program(source).map_err(|error| format!("{label}: {error}"))?;
    let knowledge = evaluate(&program).map_err(|error| error.to_string())?;
    Catalog::from_knowledge(&knowledge).map_err(|error| error.to_string())
}

fn load_catalog(path: &str) -> Result<Catalog, String> {
    let input = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    catalog_from_source(&input, path)
}

/// Resolve a workspace-relative value. Absolute paths and `..` refuse: the
/// harness reasons only about the root it was given.
fn workspace_path(root: &Path, value: &str) -> Result<PathBuf, String> {
    let path = Path::new(value);
    if path.is_absolute() {
        return Err(format!(
            "path `{value}` is absolute; expected workspace-relative"
        ));
    }
    let mut relative = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => relative.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                return Err(format!("path `{value}` escapes the workspace"));
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(format!("path `{value}` escapes the workspace"));
            }
        }
    }
    Ok(root.join(relative))
}

fn host_home(name: &str, fallback: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(fallback)))
}

/// The one execution boundary: read-only host, writable workspace, private
/// devices and proc, no network, and a defined environment.
fn sandbox_command(root: &Path, cwd: &Path, command: &str) -> Command {
    let path =
        std::env::var_os("PATH").unwrap_or_else(|| OsString::from("/usr/local/bin:/usr/bin:/bin"));
    let mut sandbox = Command::new("timeout");
    sandbox
        .arg("120")
        .arg("bwrap")
        .arg("--die-with-parent")
        .arg("--ro-bind")
        .arg("/")
        .arg("/")
        .arg("--dev")
        .arg("/dev")
        .arg("--proc")
        .arg("/proc")
        .arg("--bind")
        .arg(root)
        .arg(root)
        .arg("--unshare-net")
        .arg("--clearenv")
        .arg("--setenv")
        .arg("PATH")
        .arg(path)
        .arg("--setenv")
        .arg("HOME")
        .arg(root)
        .arg("--setenv")
        .arg("LANG")
        .arg("C.UTF-8")
        .arg("--chdir")
        .arg(cwd);
    if let Some(cargo_home) = host_home("CARGO_HOME", ".cargo") {
        sandbox.arg("--setenv").arg("CARGO_HOME").arg(cargo_home);
    }
    if let Some(rustup_home) = host_home("RUSTUP_HOME", ".rustup") {
        sandbox.arg("--setenv").arg("RUSTUP_HOME").arg(rustup_home);
    }
    sandbox.arg("bash").arg("-c").arg(command);
    sandbox
}

fn observe(root: &Path, observed: &Observation, last_exit: Option<i32>) -> Result<bool, String> {
    match observed.kind.as_str() {
        "dir" => Ok(workspace_path(root, &observed.value)?.is_dir()),
        "file" => Ok(workspace_path(root, &observed.value)?.is_file()),
        "exit" => Ok(last_exit == observed.value.parse::<i32>().ok()),
        other => Err(format!("unknown observation kind `{other}`")),
    }
}

fn probe_initial(root: &Path, catalog: &Catalog) -> Result<BTreeSet<String>, String> {
    let mut initial = BTreeSet::new();
    for (condition, probe) in &catalog.probes {
        let seen = match probe.kind.as_str() {
            "path_absent" => !workspace_path(root, &probe.value)?.exists(),
            "dir" => workspace_path(root, &probe.value)?.is_dir(),
            "file" => workspace_path(root, &probe.value)?.is_file(),
            "cwd" => {
                workspace_path(root, &probe.value)?;
                probe.value == "."
            }
            "tool" => Command::new("bash")
                .arg("-c")
                .arg("command -v -- \"$1\"")
                .arg("bash")
                .arg(&probe.value)
                .output()
                .map_err(|error| format!("tool probe `{}`: {error}", probe.value))?
                .status
                .success(),
            other => return Err(format!("unknown probe kind `{other}`")),
        };
        println!(
            "   probe {condition} ({} {}): {}",
            probe.kind,
            probe.value,
            if seen { "yes" } else { "no" }
        );
        if seen {
            initial.insert(condition.clone());
        }
    }
    Ok(initial)
}

fn execute(
    root: &Path,
    catalog: &Catalog,
    plan: &Plan,
    goal: &str,
    name: &str,
    initial: &BTreeSet<String>,
) -> Result<(bool, Trace), String> {
    std::fs::create_dir_all(root).map_err(|error| format!("{}: {error}", root.display()))?;
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    let mut cwd = root.clone();
    let mut valid = true;
    let mut trace_steps = Vec::new();
    for (index, step) in plan.steps.iter().enumerate() {
        println!("{}. {}  [{}]", index + 1, step.command, step.span);
        let output = sandbox_command(&root, &cwd, &step.command)
            .output()
            .map_err(|error| format!("{}: {error}", step.command))?;
        let code = output.status.code().unwrap_or(1);
        let last_exit = Some(code);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !stdout.trim().is_empty() {
            println!("   stdout: {}", stdout.trim());
        }
        if !stderr.trim().is_empty() {
            println!("   stderr: {}", stderr.trim());
        }
        println!("   exit: {code}");
        if code != 0 {
            valid = false;
        }
        let mut effects = Vec::new();
        for condition in &step.creates {
            let Some(observed) = catalog.observations.get(condition) else {
                println!("   observe {condition}: no observation declared");
                valid = false;
                continue;
            };
            let seen = if observed.kind == "cwd" {
                let target = workspace_path(&root, &observed.value)?;
                match target.canonicalize() {
                    Ok(resolved) if resolved.starts_with(&root) && resolved.is_dir() => {
                        cwd = resolved;
                        true
                    }
                    _ => false,
                }
            } else {
                observe(&root, observed, last_exit)?
            };
            if observed.kind == "cwd" && seen {
                println!("   cwd: {}", cwd.display());
            }
            println!(
                "   observe {condition} ({} {}): {}",
                observed.kind,
                observed.value,
                if seen { "yes" } else { "no" }
            );
            if seen {
                effects.push(ObservedEffect {
                    condition: condition.clone(),
                    kind: observed.kind.clone(),
                    value: observed.value.clone(),
                });
            } else {
                valid = false;
            }
        }
        trace_steps.push(TraceStep {
            action: step.action.clone(),
            command: step.command.clone(),
            requires: step.requires.clone(),
            effects,
            span: step.span.clone(),
        });
        if !valid {
            break;
        }
    }
    Ok((
        valid,
        Trace {
            goal: goal.to_string(),
            name: name.to_string(),
            valid,
            initial: initial.iter().cloned().collect(),
            steps: trace_steps,
        },
    ))
}

fn learn_command(args: &[String]) -> Result<ExitCode, String> {
    let mut files = Vec::new();
    let mut heldout_path: Option<String> = None;
    let mut admit_base: Option<String> = None;
    let mut admit_out: Option<String> = None;
    let mut admit_action: Option<String> = None;
    let mut admit_goal: Option<String> = None;
    let mut admit_name: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo-agent learn <trace...> [--heldout <trace>] [--admit <base.rhl> --out <file> [--action <name>] [--name <project>] [--goal <name>]]"
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--heldout" => {
                heldout_path = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--heldout` requires a trace".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--admit" => {
                admit_base = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--admit` requires a base catalog".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--out" => {
                admit_out = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--out` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--action" => {
                admit_action = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--action` requires a name".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--name" => {
                admit_name = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--name` requires a project name".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--goal" => {
                admit_goal = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--goal` requires a goal name".to_string())?
                        .clone(),
                );
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                files.push(value.to_string());
                index += 1;
            }
        }
    }
    if files.is_empty() {
        return Err("`learn` requires at least one trace".to_string());
    }
    let admit_requested = admit_base.is_some()
        || admit_out.is_some()
        || admit_action.is_some()
        || admit_goal.is_some()
        || admit_name.is_some();
    if admit_requested && (admit_base.is_none() || admit_out.is_none()) {
        return Err("`--admit` and `--out` must be used together".to_string());
    }
    let mut traces = Vec::new();
    for file in &files {
        let input = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
        traces.push(Trace::parse(&input).map_err(|error| error.to_string())?);
    }
    let mut heldout = Vec::new();
    if let Some(path) = &heldout_path {
        let input = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        heldout.push(Trace::parse(&input).map_err(|error| error.to_string())?);
    }
    let report = rheo_reason::trace::learn_with_heldout(&traces, &heldout);
    for law in &report.laws {
        let effects = law
            .effects_template
            .iter()
            .map(|effect| format!("{}:{}", effect.kind, effect.value))
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "law {}: {} -> {}  support={} spans={}",
            law.action,
            law.command_template,
            effects,
            law.support,
            law.spans.iter().cloned().collect::<Vec<_>>().join(",")
        );
    }
    println!(
        "learn: laws={} heldout={}/{}",
        report.laws.len(),
        report.heldout_ok,
        report.heldout_total
    );
    if let (Some(base), Some(out)) = (admit_base, admit_out) {
        let action = admit_action.unwrap_or_else(|| {
            if report.laws.len() == 1 {
                report.laws[0].action.clone()
            } else {
                String::new()
            }
        });
        let law = report
            .laws
            .iter()
            .find(|law| law.action == action)
            .ok_or_else(|| "admit needs `--action` naming a learned law".to_string())?;
        let mut catalog =
            std::fs::read_to_string(&base).map_err(|error| format!("{base}: {error}"))?;
        if !catalog.ends_with('\n') {
            catalog.push('\n');
        }
        let base_catalog = load_catalog(&base)?;
        if base_catalog
            .actions
            .iter()
            .any(|existing| existing.name == law.action)
        {
            return Err(format!("action `{}` already exists in {base}", law.action));
        }
        let name = admit_name.unwrap_or_else(|| "hello_world".to_string());
        catalog.push_str(&law.catalog_facts(&name));
        let admitted = catalog_from_source(&catalog, &format!("{base} + {}", law.action))?;
        if let Some(goal) = &admit_goal {
            admitted
                .plan(goal, 6)
                .map_err(|error| format!("admitted catalog does not plan `{goal}`: {error}"))?;
        }
        std::fs::write(&out, catalog).map_err(|error| format!("{out}: {error}"))?;
        println!("admitted {} into {out}", law.action);
    }
    if report.laws.is_empty()
        || (report.heldout_total > 0 && report.heldout_ok != report.heldout_total)
    {
        Ok(ExitCode::from(1))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rheo-agent: {message}");
            ExitCode::from(3)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(mode) = args.first().map(String::as_str) else {
        usage();
        return Ok(ExitCode::SUCCESS);
    };
    if mode == "-h" || mode == "--help" {
        usage();
        return Ok(ExitCode::SUCCESS);
    }
    if mode == "learn" {
        return learn_command(&args[1..]);
    }
    if mode == "solve" {
        return solve_command(&args[1..]);
    }
    if mode == "make" {
        return make_command(&args[1..]);
    }
    if mode == "study" {
        return study_command(&args[1..]);
    }
    if mode != "plan" && mode != "run" && mode != "ask" {
        return Err(format!("unknown command `{mode}`"));
    }
    let mut path: Option<String> = None;
    let mut goal: Option<String> = None;
    let mut request: Option<String> = None;
    let mut root: Option<PathBuf> = None;
    let mut trace_path: Option<String> = None;
    let mut run_name: Option<String> = None;
    let mut confirmed = false;
    let mut max_depth = 6usize;
    let mut index = 1usize;
    while index < args.len() {
        match args[index].as_str() {
            "--goal" => {
                goal = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--goal` requires a name".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--root" => {
                root = Some(PathBuf::from(
                    args.get(index + 1)
                        .ok_or_else(|| "`--root` requires a path".to_string())?,
                ));
                index += 2;
            }
            "--max-depth" => {
                max_depth = args
                    .get(index + 1)
                    .ok_or_else(|| "`--max-depth` requires a number".to_string())?
                    .parse()
                    .map_err(|_| "`--max-depth` requires a number".to_string())?;
                index += 2;
            }
            "--name" => {
                run_name = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--name` requires a project name".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--trace" => {
                trace_path = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--trace` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--yes" => {
                confirmed = true;
                index += 1;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if mode == "ask" {
                    if request.is_some() {
                        return Err("expected one request".to_string());
                    }
                    request = Some(value.to_string());
                } else {
                    if path.is_some() {
                        return Err("expected one catalog file".to_string());
                    }
                    path = Some(value.to_string());
                }
                index += 1;
            }
        }
    }
    let (catalog, goal, name) = if mode == "ask" {
        let request = request.ok_or_else(|| "missing request".to_string())?;
        let request = intent::parse(&request).map_err(|error| match error {
            intent::IntentError::MissingName => {
                "I need a project name; try `called hello_world`.".to_string()
            }
            intent::IntentError::Unknown => "I do not have a law for that request.".to_string(),
            intent::IntentError::BadName(name) => {
                format!(
                    "invalid project name `{name}`; use lowercase letters, digits, `_`, or `-`."
                )
            }
        })?;
        let source = CATALOG.replace("hello_world", &request.name);
        let catalog = catalog_from_source(&source, "project-setup")?;
        (catalog, request.goal, request.name)
    } else {
        let path = path.ok_or_else(|| "missing catalog file".to_string())?;
        let goal = goal.ok_or_else(|| "missing `--goal`".to_string())?;
        (
            load_catalog(&path)?,
            goal,
            run_name.unwrap_or_else(|| "hello_world".to_string()),
        )
    };
    if mode == "plan" {
        let plan = catalog
            .plan(&goal, max_depth)
            .map_err(|error| error.to_string())?;
        print!("{}", plan.render());
        return Ok(ExitCode::SUCCESS);
    }
    let root = root.ok_or_else(|| "`run` requires `--root`".to_string())?;
    println!("sandbox: {}", root.display());
    let initial = probe_initial(&root, &catalog)?;
    let mut plan = catalog
        .plan_from(&goal, &initial, max_depth)
        .map_err(|error| error.to_string())?;
    print!("{}", plan.render());
    if !confirmed {
        println!("confirmation required; rerun with --yes");
        return Ok(ExitCode::from(1));
    }
    let (mut valid, mut trace) = execute(&root, &catalog, &plan, &goal, &name, &initial)?;
    if !valid {
        let revised = probe_initial(&root, &catalog)?;
        if let Ok(replan) = catalog.plan_from(&goal, &revised, max_depth)
            && replan.steps != plan.steps
        {
            println!("replanning from the observed state");
            print!("{}", replan.render());
            plan = replan;
            let (next_valid, next_trace) = execute(&root, &catalog, &plan, &goal, &name, &revised)?;
            valid = next_valid;
            trace = next_trace;
        }
    }
    if let Some(path) = &trace_path {
        std::fs::write(path, trace.render()).map_err(|error| format!("{path}: {error}"))?;
        println!("trace: {path}");
    }
    if valid {
        println!("plan valid: all predicted effects observed");
        Ok(ExitCode::SUCCESS)
    } else {
        println!("plan invalid: predicted effects were not observed");
        Ok(ExitCode::from(2))
    }
}

fn solve_command(args: &[String]) -> Result<ExitCode, String> {
    let mut path: Option<String> = None;
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown solve option `{value}`"));
            }
            value => {
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`solve` expects a JSON model".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let value: serde_json::Value =
        serde_json::from_str(&input).map_err(|error| format!("{path}: {error}"))?;
    let model = parse_model(&value)?;
    let solution = lp::solve(&model).map_err(|error| error.to_string())?;
    if json {
        let values: serde_json::Map<String, serde_json::Value> = model
            .variables
            .iter()
            .zip(&solution.values)
            .map(|(spec, value)| (spec.name.clone(), serde_json::json!(value)))
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "status": "optimal",
                "sense": match model.sense { Sense::Maximize => "max", Sense::Minimize => "min" },
                "objective": solution.objective,
                "values": values,
                "integer": solution.integer,
                "tolerance": solution.tolerance,
                "certificate": solution.certificate,
            })
        );
    } else {
        println!("status: optimal");
        println!("objective: {}", solution.objective);
        for (spec, value) in model.variables.iter().zip(&solution.values) {
            println!("  {} = {value}", spec.name);
        }
        println!("certificate: {}", solution.certificate);
    }
    Ok(ExitCode::SUCCESS)
}

struct MakePlan {
    goal: String,
    params: Vec<(String, String, f64)>,
    counts: Vec<(String, f64)>,
    cost: f64,
    balances: BTreeMap<String, f64>,
    certificate: String,
}

fn make_command(args: &[String]) -> Result<ExitCode, String> {
    let mut path: Option<String> = None;
    let mut goal: Option<String> = None;
    let mut params: Vec<(String, String, f64)> = Vec::new();
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--goal" => {
                goal = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--goal` requires a name".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--param" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--param` requires `action.resource=value`".to_string())?;
                let (key, value) = value
                    .split_once('=')
                    .ok_or_else(|| "`--param` requires `action.resource=value`".to_string())?;
                let (action, resource) = key
                    .split_once('.')
                    .ok_or_else(|| "`--param` requires `action.resource=value`".to_string())?;
                let value: f64 = value
                    .parse()
                    .map_err(|_| format!("`--param {key}` has no number"))?;
                if !value.is_finite() || value < 0.0 {
                    return Err(format!("`--param {key}` must be finite and non-negative"));
                }
                params.push((action.to_string(), resource.to_string(), value));
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown make option `{value}`"));
            }
            value => {
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`make` expects a catalog `.rhl`".to_string())?;
    let goal = goal.ok_or_else(|| "`make` requires `--goal <name>`".to_string())?;
    let mut catalog = load_catalog(&path)?;
    for (action, resource, value) in &params {
        let definition = catalog
            .actions
            .iter_mut()
            .find(|definition| &definition.name == action)
            .ok_or_else(|| format!("`--param` names unknown action `{action}`"))?;
        definition.consumes.insert(resource.clone(), *value);
    }
    let mut plan = make_plan(&catalog, &goal)?;
    plan.params = params;
    if json {
        let counts: serde_json::Map<String, serde_json::Value> = plan
            .counts
            .iter()
            .map(|(name, count)| (name.clone(), serde_json::json!(count)))
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "status": "optimal",
                "goal": plan.goal,
                "cost": plan.cost,
                "params": plan.params.iter().map(|(action, resource, value)| {
                    serde_json::json!({"action": action, "resource": resource, "value": value})
                }).collect::<Vec<_>>(),
                "counts": counts,
                "balances": plan.balances,
                "certificate": plan.certificate,
            })
        );
    } else {
        println!("goal: {}", plan.goal);
        println!("cost: {}", plan.cost);
        for (action, resource, value) in &plan.params {
            println!("param: {action}.{resource} = {value}");
        }
        println!("plan:");
        for (name, count) in &plan.counts {
            println!("  {name} x {count}");
        }
        println!("balances:");
        for (resource, balance) in &plan.balances {
            println!("  {resource}: {balance}");
        }
        println!("certificate: {}", plan.certificate);
    }
    Ok(ExitCode::SUCCESS)
}

fn make_plan(catalog: &Catalog, goal: &str) -> Result<MakePlan, String> {
    let demand = catalog
        .demands
        .get(goal)
        .ok_or_else(|| format!("unknown make goal `{goal}`"))?;
    if catalog.actions.is_empty() {
        return Err("catalog has no actions".to_string());
    }
    let variables: Vec<VariableSpec> = catalog
        .actions
        .iter()
        .map(|action| VariableSpec {
            name: action.name.clone(),
            min: 0.0,
            max: 1e9,
            integer: action.integer,
        })
        .collect();
    let objective: Vec<Term> = catalog
        .actions
        .iter()
        .enumerate()
        .map(|(at, action)| Term::new(at, action.cost))
        .collect();
    let resources: BTreeSet<&str> = catalog
        .supplies
        .keys()
        .chain(catalog.capacities.keys())
        .chain(demand.keys())
        .chain(
            catalog
                .actions
                .iter()
                .flat_map(|action| action.consumes.keys().chain(action.produces.keys())),
        )
        .map(String::as_str)
        .collect();
    let mut constraints = Vec::new();
    for resource in &resources {
        let resource = *resource;
        if let Some(supply) = catalog.supplies.get(resource) {
            let terms = flow_terms(&catalog.actions, resource, true);
            push_constraint(&mut constraints, terms, Relation::Le, *supply, resource)?;
        }
        if let Some(capacity) = catalog.capacities.get(resource) {
            let terms: Vec<Term> = catalog
                .actions
                .iter()
                .enumerate()
                .filter_map(|(at, action)| {
                    action
                        .consumes
                        .get(resource)
                        .filter(|amount| **amount != 0.0)
                        .map(|amount| Term::new(at, *amount))
                })
                .collect();
            push_constraint(&mut constraints, terms, Relation::Le, *capacity, resource)?;
        }
        if let Some(required) = demand.get(resource) {
            let terms = flow_terms(&catalog.actions, resource, false);
            push_constraint(&mut constraints, terms, Relation::Ge, *required, resource)?;
        }
    }
    let model = Model {
        sense: Sense::Minimize,
        variables,
        objective,
        constraints,
    };
    let solution = lp::solve(&model).map_err(|error| error.to_string())?;
    let counts: Vec<(String, f64)> = catalog
        .actions
        .iter()
        .zip(&solution.values)
        .filter(|(_, value)| **value > 0.0)
        .map(|(action, value)| (action.name.clone(), *value))
        .collect();
    let balances: BTreeMap<String, f64> = resources
        .iter()
        .map(|resource| {
            let balance = catalog
                .actions
                .iter()
                .zip(&solution.values)
                .map(|(action, value)| {
                    (action.produces.get(*resource).unwrap_or(&0.0)
                        - action.consumes.get(*resource).unwrap_or(&0.0))
                        * value
                })
                .sum();
            (resource.to_string(), balance)
        })
        .collect();
    for (resource, required) in demand {
        let balance = balances.get(resource).copied().unwrap_or(0.0);
        if balance + 1e-6 < *required {
            return Err(format!(
                "make plan does not meet `{resource}`: {balance} < {required}"
            ));
        }
    }
    Ok(MakePlan {
        goal: goal.to_string(),
        params: Vec::new(),
        counts,
        cost: solution.objective,
        balances,
        certificate: solution.certificate,
    })
}

fn flow_terms(
    actions: &[rheo_reason::plan::ActionDef],
    resource: &str,
    consume: bool,
) -> Vec<Term> {
    actions
        .iter()
        .enumerate()
        .filter_map(|(at, action)| {
            let consumed = action.consumes.get(resource).copied().unwrap_or(0.0);
            let produced = action.produces.get(resource).copied().unwrap_or(0.0);
            let coefficient = if consume {
                consumed - produced
            } else {
                produced - consumed
            };
            (coefficient != 0.0).then(|| Term::new(at, coefficient))
        })
        .collect()
}

fn push_constraint(
    constraints: &mut Vec<Constraint>,
    terms: Vec<Term>,
    relation: Relation,
    rhs: f64,
    resource: &str,
) -> Result<(), String> {
    if terms.is_empty() {
        let holds = match relation {
            Relation::Le => 0.0 <= rhs,
            Relation::Ge => 0.0 >= rhs,
            Relation::Eq => rhs == 0.0,
        };
        if holds {
            return Ok(());
        }
        return Err(format!("no action affects resource `{resource}`"));
    }
    constraints.push(Constraint {
        terms,
        relation,
        rhs,
    });
    Ok(())
}

fn parse_model(value: &serde_json::Value) -> Result<Model, String> {
    let sense = match value.get("sense").and_then(|sense| sense.as_str()) {
        Some("max" | "maximize") => Sense::Maximize,
        Some("min" | "minimize") => Sense::Minimize,
        _ => return Err("model `sense` must be `max` or `min`".to_string()),
    };
    let variables: Vec<VariableSpec> = value
        .get("variables")
        .and_then(|variables| variables.as_array())
        .ok_or_else(|| "model needs a `variables` array".to_string())?
        .iter()
        .map(|variable| {
            let name = variable
                .get("name")
                .and_then(|name| name.as_str())
                .ok_or_else(|| "variable needs a `name`".to_string())?;
            let min = variable
                .get("min")
                .and_then(|min| min.as_f64())
                .unwrap_or(0.0);
            let max = variable
                .get("max")
                .and_then(|max| max.as_f64())
                .unwrap_or(f64::INFINITY);
            let integer = variable
                .get("integer")
                .and_then(|integer| integer.as_bool())
                .unwrap_or(false);
            Ok(VariableSpec {
                name: name.to_string(),
                min,
                max,
                integer,
            })
        })
        .collect::<Result<_, String>>()?;
    let by_name: std::collections::BTreeMap<&str, usize> = variables
        .iter()
        .enumerate()
        .map(|(at, spec)| (spec.name.as_str(), at))
        .collect();
    let terms = |value: &serde_json::Value| -> Result<Vec<Term>, String> {
        value
            .as_array()
            .ok_or_else(|| "expected a term array".to_string())?
            .iter()
            .map(|term| {
                let name = term
                    .get("variable")
                    .and_then(|name| name.as_str())
                    .ok_or_else(|| "term needs a `variable`".to_string())?;
                let variable = *by_name
                    .get(name)
                    .ok_or_else(|| format!("unknown variable `{name}`"))?;
                let coefficient = term
                    .get("coefficient")
                    .and_then(|coefficient| coefficient.as_f64())
                    .ok_or_else(|| "term needs a numeric `coefficient`".to_string())?;
                Ok(Term::new(variable, coefficient))
            })
            .collect()
    };
    let objective = terms(
        value
            .get("objective")
            .ok_or_else(|| "model needs an `objective`".to_string())?,
    )?;
    let constraints = value
        .get("constraints")
        .and_then(|constraints| constraints.as_array())
        .ok_or_else(|| "model needs a `constraints` array".to_string())?
        .iter()
        .map(|constraint| {
            let relation = match constraint
                .get("relation")
                .and_then(|relation| relation.as_str())
            {
                Some("<=" | "le") => Relation::Le,
                Some(">=" | "ge") => Relation::Ge,
                Some("==" | "=" | "eq") => Relation::Eq,
                _ => return Err("constraint `relation` must be `<=`, `>=`, or `==`".to_string()),
            };
            let rhs = constraint
                .get("rhs")
                .and_then(|rhs| rhs.as_f64())
                .ok_or_else(|| "constraint needs a numeric `rhs`".to_string())?;
            Ok(Constraint {
                terms: terms(
                    constraint
                        .get("terms")
                        .ok_or_else(|| "constraint needs `terms`".to_string())?,
                )?,
                relation,
                rhs,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Model {
        sense,
        variables,
        objective,
        constraints,
    })
}

fn study_command(args: &[String]) -> Result<ExitCode, String> {
    let mut path: Option<String> = None;
    let mut text_path: Option<String> = None;
    let mut json = false;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--text" => {
                text_path = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--text` requires a document path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown study option `{value}`"));
            }
            value => {
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`study` expects a declarative spec JSON".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let value: serde_json::Value =
        serde_json::from_str(&input).map_err(|error| format!("{path}: {error}"))?;
    let document = match text_path {
        Some(doc_path) => Some(
            std::fs::read_to_string(&doc_path).map_err(|error| format!("{doc_path}: {error}"))?,
        ),
        None => None,
    };
    let spec = parse_spec(&value, document.as_deref())?;
    let solution = spec.solve().map_err(|error| error.to_string())?;
    if json {
        let values: serde_json::Map<String, serde_json::Value> = solution
            .values
            .iter()
            .map(|(name, val, _)| (name.clone(), serde_json::json!(val)))
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "status": "optimal",
                "sense": match solution.sense { Sense::Maximize => "max", Sense::Minimize => "min" },
                "objective_label": solution.objective_label,
                "objective_unit": solution.objective_unit,
                "objective": solution.objective,
                "values": values,
                "integer": solution.integer,
                "robust": solution.robust,
                "tolerance": solution.tolerance,
                "conversions": solution.conversions.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "sources": solution.sources,
                "certificate": solution.certificate,
            })
        );
    } else {
        println!("status: optimal");
        println!(
            "objective ({}): {}",
            solution.objective_label, solution.objective
        );
        for (name, val, _) in &solution.values {
            println!("  {name} = {val}");
        }
        for conv in &solution.conversions {
            println!("conversion: {conv}");
        }
        for src in &solution.sources {
            println!("source: {src}");
        }
        if solution.robust {
            println!("mode: robust");
        }
        println!("certificate: {}", solution.certificate);
    }
    Ok(ExitCode::SUCCESS)
}

/// Resolve a JSON value into `(ValueSpec, optional_unit, optional_source)`.
/// Supports exact numbers/strings, `{"lo": ..., "hi": ...}` intervals, and
/// `{"measure": "<question>"}` bindings grounded in `--text`.
fn parse_spec_value(
    value: &serde_json::Value,
    default_unit: Option<String>,
    default_source: Option<String>,
    document: Option<&str>,
) -> Result<(ValueSpec, Option<String>, Option<String>), String> {
    if let Some(num) = value.as_f64() {
        let exact = rheo_math::parse(&num.to_string()).map_err(|e| e.to_string())?;
        return Ok((ValueSpec::Exact(exact), default_unit, default_source));
    }
    if let Some(text) = value.as_str() {
        let exact = rheo_math::parse(text).map_err(|e| e.to_string())?;
        return Ok((ValueSpec::Exact(exact), default_unit, default_source));
    }
    if let Some(obj) = value.as_object() {
        if let Some(question) = obj.get("measure").and_then(|v| v.as_str()) {
            let doc = document
                .ok_or_else(|| format!("binding `{question}` requires `--text <document>`"))?;
            let reply = rheo_read::query::measurement_reply(question, Some(doc))
                .ok_or_else(|| format!("`{question}` is not a measurement question"))?;
            let Some((val_str, unit_str, page, sentence)) = reply.measured() else {
                return Err(format!(
                    "no attested measurement for `{question}` in the document"
                ));
            };
            let exact = rheo_math::parse(val_str).map_err(|e| e.to_string())?;
            return Ok((
                ValueSpec::Exact(exact),
                Some(unit_str.to_string()),
                Some(format!("p{page}: {sentence}")),
            ));
        }
        if let (Some(lo), Some(hi)) = (obj.get("lo"), obj.get("hi")) {
            let lo_exact = json_to_exact(lo)?;
            let hi_exact = json_to_exact(hi)?;
            let spec_val =
                ValueSpec::interval(lo_exact, hi_exact).map_err(|error| error.to_string())?;
            return Ok((spec_val, default_unit, default_source));
        }
    }
    Err(format!("unsupported spec value `{value}`"))
}

fn json_to_exact(value: &serde_json::Value) -> Result<rheo_math::Exact, String> {
    if let Some(n) = value.as_f64() {
        return rheo_math::parse(&n.to_string()).map_err(|e| e.to_string());
    }
    if let Some(s) = value.as_str() {
        return rheo_math::parse(s).map_err(|e| e.to_string());
    }
    Err(format!("expected number or rational string, got `{value}`"))
}

fn parse_spec(value: &serde_json::Value, document: Option<&str>) -> Result<Spec, String> {
    let sense = match value.get("sense").and_then(|s| s.as_str()) {
        Some("max" | "maximize") => Sense::Maximize,
        Some("min" | "minimize") => Sense::Minimize,
        _ => return Err("spec `sense` must be `max` or `min`".to_string()),
    };
    let objective_label = value
        .get("objective_label")
        .and_then(|s| s.as_str())
        .unwrap_or("objective")
        .to_string();
    let objective_unit = value
        .get("objective_unit")
        .and_then(|s| s.as_str())
        .map(str::to_string);
    let activities: Vec<ActivitySpec> = value
        .get("activities")
        .and_then(|a| a.as_array())
        .ok_or_else(|| "spec needs an `activities` array".to_string())?
        .iter()
        .map(|item| {
            let name = item
                .get("name")
                .and_then(|s| s.as_str())
                .ok_or_else(|| "activity needs a `name`".to_string())?
                .to_string();
            let min = item.get("min").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let max = item.get("max").and_then(|v| v.as_f64()).unwrap_or(1e9);
            let integer = item
                .get("integer")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let default_unit = item
                .get("objective_unit")
                .and_then(|s| s.as_str())
                .map(str::to_string)
                .or_else(|| objective_unit.clone());
            let default_source = item
                .get("source")
                .and_then(|s| s.as_str())
                .map(str::to_string);
            let obj_raw = item
                .get("objective")
                .ok_or_else(|| format!("activity `{name}` needs an `objective`"))?;
            let (objective, obj_unit, source) =
                parse_spec_value(obj_raw, default_unit, default_source, document)?;
            Ok(ActivitySpec {
                name,
                min,
                max,
                integer,
                objective,
                objective_unit: obj_unit,
                source,
            })
        })
        .collect::<Result<_, String>>()?;

    let constraints: Vec<SpecConstraint> = value
        .get("constraints")
        .and_then(|c| c.as_array())
        .ok_or_else(|| "spec needs a `constraints` array".to_string())?
        .iter()
        .enumerate()
        .map(|(at, item)| {
            let label = item
                .get("label")
                .and_then(|s| s.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| format!("c{}", at + 1));
            let relation = match item.get("relation").and_then(|s| s.as_str()) {
                Some("<=" | "le") => Relation::Le,
                Some(">=" | "ge") => Relation::Ge,
                Some("==" | "=" | "eq") => Relation::Eq,
                _ => return Err(format!("constraint `{label}` needs `<=`, `>=`, or `==`")),
            };
            let default_unit = item
                .get("unit")
                .and_then(|s| s.as_str())
                .map(str::to_string);
            let default_source = item
                .get("source")
                .and_then(|s| s.as_str())
                .map(str::to_string);
            let rhs_raw = item
                .get("rhs")
                .ok_or_else(|| format!("constraint `{label}` needs `rhs`"))?;
            let (rhs, rhs_unit, source) =
                parse_spec_value(rhs_raw, default_unit.clone(), default_source, document)?;
            let terms: Vec<SpecTerm> = item
                .get("terms")
                .and_then(|t| t.as_array())
                .ok_or_else(|| format!("constraint `{label}` needs `terms`"))?
                .iter()
                .map(|term| {
                    let activity = term
                        .get("activity")
                        .and_then(|s| s.as_str())
                        .ok_or_else(|| format!("term in `{label}` needs `activity`"))?
                        .to_string();
                    let term_unit = term
                        .get("unit")
                        .and_then(|s| s.as_str())
                        .map(str::to_string)
                        .or_else(|| default_unit.clone());
                    let term_source = term
                        .get("source")
                        .and_then(|s| s.as_str())
                        .map(str::to_string);
                    let coeff_raw = term.get("coefficient").ok_or_else(|| {
                        format!("term `{activity}` in `{label}` needs `coefficient`")
                    })?;
                    let (coefficient, unit, src) =
                        parse_spec_value(coeff_raw, term_unit, term_source, document)?;
                    Ok(SpecTerm {
                        activity,
                        coefficient,
                        unit,
                        source: src,
                    })
                })
                .collect::<Result<_, String>>()?;
            Ok(SpecConstraint {
                label,
                terms,
                relation,
                rhs,
                unit: rhs_unit,
                source,
            })
        })
        .collect::<Result<_, String>>()?;

    Ok(Spec {
        sense,
        objective_label,
        objective_unit,
        activities,
        constraints,
    })
}

#[cfg(test)]
mod solve_tests {
    use super::*;

    #[test]
    fn parses_and_solves_a_model() {
        let value: serde_json::Value = serde_json::from_str(
            r#"{
                "sense": "max",
                "variables": [
                    {"name": "x", "min": 0, "max": 10},
                    {"name": "y", "min": 0, "max": 10}
                ],
                "objective": [
                    {"variable": "x", "coefficient": 3},
                    {"variable": "y", "coefficient": 2}
                ],
                "constraints": [
                    {"terms": [{"variable":"x","coefficient":1},{"variable":"y","coefficient":1}], "relation": "<=", "rhs": 4}
                ]
            }"#,
        )
        .unwrap();
        let model = parse_model(&value).expect("model");
        let solution = lp::solve(&model).expect("optimal");
        assert!((solution.objective - 12.0).abs() < 1e-6);
    }
}
