//! Stateful repair search: observe, apply, re-observe. No static catalog.

use crate::action::RepairAction;
use crate::provider::Provider;
use plugin_api::{EditStep, SandboxPolicy, apply};
use rheo_reason::canonical::{GroundAtom, fnv1a64};
use rheo_reason::complex::Tier;
use rheo_reason::evidence::{Ledger, Observation, RulePack, RuleVerifier, Step, observation};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Plan {
    pub steps: Vec<RepairAction>,
    pub ledger: Ledger,
    pub attempts: Vec<Attempt>,
}

/// One real compiler/test trial of a repair candidate, in search order.
#[derive(Debug, Clone)]
pub struct Attempt {
    pub action: RepairAction,
    pub green: bool,
    pub digest: String,
}

pub struct Request<'a> {
    pub root: &'a Path,
    pub repro: &'a str,
    /// Optional stronger oracle, run once on a candidate green state.
    pub suite: Option<&'a str>,
    pub provider: &'a dyn Provider,
    pub sandbox: SandboxPolicy,
    /// Paths the search may not edit, relative to the root or absolute.
    pub frozen: &'a [PathBuf],
    pub max_depth: usize,
}

pub fn search(request: &Request<'_>) -> Result<Option<Plan>, String> {
    search_with_attempts(request).map(|(plan, _)| plan)
}

/// The same search plus every real compiler/test trial it observed, including
/// failed candidates that were restored. Callers use the attempts as one
/// movement's outcome evidence; the planner never guesses a verdict.
pub fn search_with_attempts(request: &Request<'_>) -> Result<(Option<Plan>, Vec<Attempt>), String> {
    let red = run(request)?;
    if red.status.success() {
        return Err("reproduction is already green".to_string());
    }
    // A frozen path is a constraint before the first step, not a post-hoc
    // filter: a planner that can only propose a frozen edit refuses by name.
    for action in request.provider.actions(request.root)? {
        if let Some(edit) = action
            .edits
            .iter()
            .find(|edit| frozen_match(&edit.path, request.root, request.frozen))
        {
            return Err(format!(
                "refused: candidate edits frozen path `{}`",
                edit.path.display()
            ));
        }
    }
    let mut steps = Vec::new();
    let mut attempts = Vec::new();
    let mut seen = HashSet::new();
    let mut initial = BTreeMap::new();
    let green = match visit(
        request,
        0,
        &mut steps,
        &mut attempts,
        &mut seen,
        &mut initial,
    ) {
        Ok(Some(green)) => green,
        Ok(None) => {
            restore_initial(&initial)?;
            return Ok((None, attempts));
        }
        Err(error) => {
            restore_initial(&initial)?;
            return Err(error);
        }
    };
    let green = match request.suite {
        Some(suite) => match run_command(request, suite) {
            Ok(output) if output.status.success() => output,
            Ok(output) => {
                if let Some(last) = attempts.last_mut() {
                    last.green = false;
                    last.digest = digest_output(&output);
                }
                restore_initial(&initial)?;
                return Ok((None, attempts));
            }
            Err(error) => {
                restore_initial(&initial)?;
                return Err(error);
            }
        },
        None => green,
    };
    let ledger = match ledger(request, &red, &green, &steps) {
        Ok(ledger) => ledger,
        Err(error) => {
            restore_initial(&initial)?;
            return Err(error);
        }
    };
    Ok((
        Some(Plan {
            steps,
            ledger,
            attempts: attempts.clone(),
        }),
        attempts,
    ))
}

/// One action only: this is the measured baseline.
pub fn greedy(request: &Request<'_>) -> Result<bool, String> {
    let actions = request.provider.actions(request.root)?;
    for action in actions {
        let originals = read_originals(request.root, &action);
        if apply(request.root, &step(&action)).is_err() {
            restore(request.root, &originals)?;
            continue;
        }
        let output = match run(request) {
            Ok(output) => output,
            Err(error) => {
                restore(request.root, &originals)?;
                return Err(error);
            }
        };
        if output.status.success() {
            if let Some(suite) = request.suite {
                match run_command(request, suite) {
                    Ok(output) if output.status.success() => return Ok(true),
                    Ok(_) => {}
                    Err(error) => {
                        restore(request.root, &originals)?;
                        return Err(error);
                    }
                }
            } else {
                return Ok(true);
            }
        }
        restore(request.root, &originals)?;
    }
    Ok(false)
}

fn visit(
    request: &Request<'_>,
    depth: usize,
    steps: &mut Vec<RepairAction>,
    attempts: &mut Vec<Attempt>,
    seen: &mut HashSet<String>,
    initial: &mut BTreeMap<PathBuf, Option<Vec<u8>>>,
) -> Result<Option<std::process::Output>, String> {
    let actions = request.provider.actions(request.root)?;
    for action in actions {
        if !seen.insert(action.id.clone()) {
            continue;
        }
        if action
            .edits
            .iter()
            .any(|edit| frozen_match(&edit.path, request.root, request.frozen))
        {
            continue;
        }
        for edit in &action.edits {
            let path = if edit.path.is_absolute() {
                edit.path.clone()
            } else {
                request.root.join(&edit.path)
            };
            initial
                .entry(path.clone())
                .or_insert_with(|| fs::read(&path).ok());
        }
        let originals = read_originals(request.root, &action);
        if apply(request.root, &step(&action)).is_err() {
            seen.remove(&action.id);
            restore(request.root, &originals)?;
            continue;
        }
        let output = match run(request) {
            Ok(output) => output,
            Err(error) => {
                seen.remove(&action.id);
                restore(request.root, &originals)?;
                return Err(error);
            }
        };
        let green = output.status.success();
        attempts.push(Attempt {
            action: action.clone(),
            green,
            digest: digest_output(&output),
        });
        if green {
            steps.push(action);
            return Ok(Some(output));
        }
        if depth + 1 < request.max_depth {
            steps.push(action.clone());
            if let Some(green) = visit(request, depth + 1, steps, attempts, seen, initial)? {
                return Ok(Some(green));
            }
            steps.pop();
        }
        seen.remove(&action.id);
        restore(request.root, &originals)?;
    }
    Ok(None)
}

fn frozen_match(path: &Path, root: &Path, frozen: &[PathBuf]) -> bool {
    let path = path.strip_prefix(root).unwrap_or(path);
    frozen.iter().any(|frozen| {
        let frozen = frozen.strip_prefix(root).unwrap_or(frozen);
        path == frozen || path.starts_with(frozen)
    })
}

fn step(action: &RepairAction) -> EditStep {
    EditStep {
        title: action.diagnostic.clone(),
        files: action.edits.clone(),
        basis: None,
    }
}

fn run(request: &Request<'_>) -> Result<std::process::Output, String> {
    run_command(request, request.repro)
}

fn run_command(request: &Request<'_>, command: &str) -> Result<std::process::Output, String> {
    plugin_bash::run_sandboxed(request.root, request.root, command, request.sandbox)
        .map_err(|error| format!("repro: {error}"))
}

fn read_originals(root: &Path, action: &RepairAction) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    action
        .edits
        .iter()
        .map(|edit| {
            let path = if edit.path.is_absolute() {
                edit.path.clone()
            } else {
                root.join(&edit.path)
            };
            (path.clone(), fs::read(path).ok())
        })
        .collect()
}

fn restore(_root: &Path, originals: &[(PathBuf, Option<Vec<u8>>)]) -> Result<(), String> {
    for (path, bytes) in originals {
        match bytes {
            Some(bytes) => {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|error| format!("{}: {error}", parent.display()))?;
                }
                fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
            }
            None => {
                if path.exists() {
                    fs::remove_file(path)
                        .map_err(|error| format!("{}: {error}", path.display()))?;
                }
            }
        }
    }
    Ok(())
}

fn restore_initial(initial: &BTreeMap<PathBuf, Option<Vec<u8>>>) -> Result<(), String> {
    let originals: Vec<(PathBuf, Option<Vec<u8>>)> = initial
        .iter()
        .map(|(path, bytes)| (path.clone(), bytes.clone()))
        .collect();
    restore(Path::new(""), &originals)
}

pub fn digest_output(output: &std::process::Output) -> String {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(&output.status.code().unwrap_or(-1).to_le_bytes());
    bytes.extend_from_slice(&output.stdout);
    bytes.push(0);
    bytes.extend_from_slice(&output.stderr);
    format!("{:016x}", fnv1a64(&bytes))
}

fn ledger(
    request: &Request<'_>,
    red: &std::process::Output,
    green: &std::process::Output,
    steps: &[RepairAction],
) -> Result<Ledger, String> {
    let mut observations = vec![
        Observation {
            id: "red".to_string(),
            scheme: "process".to_string(),
            subject: request.repro.to_string(),
            span: None,
            digest: Some(digest_output(red)),
            tier: Tier::Observed,
            payload: Some("failed".to_string()),
        },
        Observation {
            id: "green".to_string(),
            scheme: "process".to_string(),
            subject: request.repro.to_string(),
            span: None,
            digest: Some(digest_output(green)),
            tier: Tier::Observed,
            payload: Some("passed".to_string()),
        },
    ];
    for (index, path) in request.frozen.iter().enumerate() {
        let full = if path.is_absolute() {
            path.clone()
        } else {
            request.root.join(path)
        };
        let bytes =
            fs::read(&full).map_err(|error| format!("frozen `{}`: {error}", full.display()))?;
        observations.push(Observation {
            id: format!("frozen-{index}"),
            scheme: "frozen".to_string(),
            subject: path.display().to_string(),
            span: None,
            digest: Some(format!("{:016x}", fnv1a64(&bytes))),
            tier: Tier::Observed,
            payload: Some("frozen".to_string()),
        });
    }
    let mut proof = vec![Step {
        rule: "red_failed".to_string(),
        premises: Vec::new(),
        conclusion: GroundAtom::new("failed", vec![request.repro.to_string()]),
        observations: vec!["red".to_string()],
        payload: None,
        tier: Tier::Observed,
    }];
    for (index, action) in steps.iter().enumerate() {
        let id = format!("action-{index}");
        observations.push(Observation {
            id: id.clone(),
            scheme: "compiler".to_string(),
            subject: action.diagnostic.clone(),
            span: Some(action.span()),
            digest: Some(action.id.clone()),
            tier: Tier::Observed,
            payload: Some(action.source.clone()),
        });
        proof.push(Step {
            rule: "repair_step".to_string(),
            premises: vec![proof.len() - 1],
            conclusion: GroundAtom::new("applied", vec![action.id.clone()]),
            observations: vec![id],
            payload: None,
            tier: Tier::Inferred,
        });
    }
    proof.push(Step {
        rule: "green_passed".to_string(),
        premises: vec![proof.len() - 1],
        conclusion: GroundAtom::new("green", vec![request.repro.to_string()]),
        observations: {
            let mut ids = vec!["green".to_string()];
            ids.extend((0..request.frozen.len()).map(|index| format!("frozen-{index}")));
            ids
        },
        payload: None,
        tier: Tier::Observed,
    });
    let claim = proof.last().expect("green step").conclusion.clone();
    let ledger = Ledger {
        semantics: "repair-plan/v1".to_string(),
        claim,
        root: proof.len() - 1,
        steps: proof,
        observations,
    };
    pack()?.verify(&ledger)?;
    Ok(ledger)
}

pub fn pack() -> Result<RulePack, String> {
    let mut pack = RulePack::new("repair-plan/v1");
    pack.allow_scheme("process");
    pack.allow_scheme("compiler");
    pack.allow_scheme("frozen");
    pack.add(Red)?;
    pack.add(RepairStep)?;
    pack.add(Green)?;
    Ok(pack)
}

struct Red;

impl RuleVerifier for Red {
    fn rule(&self) -> &str {
        "red_failed"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        let observation = observation(ledger, &step.observations[0])?;
        if step.conclusion.pred != "failed"
            || observation.payload.as_deref() != Some("failed")
            || observation.digest.as_deref().unwrap_or("").is_empty()
        {
            return Err("red_failed needs a failed process with a digest".to_string());
        }
        Ok(())
    }
}

struct RepairStep;

impl RuleVerifier for RepairStep {
    fn rule(&self) -> &str {
        "repair_step"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        if step.conclusion.pred != "applied" {
            return Err("repair_step needs applied(action)".to_string());
        }
        let observation = observation(ledger, &step.observations[0])?;
        if observation.scheme != "compiler"
            || observation.subject.is_empty()
            || observation.digest.as_deref() != Some(step.conclusion.args[0].as_str())
        {
            return Err("repair_step needs a compiler observation matching the action".to_string());
        }
        Ok(())
    }
}

struct Green;

impl RuleVerifier for Green {
    fn rule(&self) -> &str {
        "green_passed"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        let observation = observation(ledger, &step.observations[0])?;
        if step.conclusion.pred != "green"
            || observation.payload.as_deref() != Some("passed")
            || observation.digest.as_deref().unwrap_or("").is_empty()
        {
            return Err("green_passed needs a passed process with a digest".to_string());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::StaticProvider;
    use plugin_api::{Position, Range, TextEdit, make_file_edit};

    #[test]
    fn pack_declares_the_repair_semantics_and_rules() {
        let pack = pack().expect("pack");
        let mut ledger = Ledger {
            semantics: "wrong".to_string(),
            claim: GroundAtom::new("claim", Vec::new()),
            root: 0,
            steps: Vec::new(),
            observations: Vec::new(),
        };
        assert!(pack.verify(&ledger).is_err());
        ledger.semantics = "repair-plan/v1".to_string();
        assert!(
            pack.verify(&ledger).is_err(),
            "an empty ledger cannot prove"
        );
    }

    #[test]
    fn a_green_reproduction_is_refused() {
        let dir = std::env::temp_dir().join(format!("rheo-repair-green-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let provider = StaticProvider {
            actions: Vec::new(),
        };
        let request = Request {
            root: &dir,
            repro: "true",
            suite: None,
            provider: &provider,
            sandbox: SandboxPolicy::None,
            frozen: &[],
            max_depth: 1,
        };
        let error = search(&request).expect_err("a green repro cannot be repaired");
        assert!(error.contains("already green"), "{error}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_returns_each_real_candidate_outcome_in_order() {
        let dir = std::env::temp_dir().join(format!("rheo-repair-attempts-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let flag = dir.join("flag.txt");
        fs::write(&flag, "bad").unwrap();
        let action = |id: &str, replacement: &str| {
            let edits = vec![make_file_edit(
                &flag,
                vec![TextEdit {
                    range: Range {
                        start: Position {
                            line: 0,
                            character: 0,
                        },
                        end: Position {
                            line: 0,
                            character: 3,
                        },
                    },
                    new_text: replacement.to_string(),
                }],
            )
            .unwrap()];
            RepairAction {
                id: id.to_string(),
                source: "test".to_string(),
                diagnostic: format!("set {replacement}"),
                file: flag.clone(),
                line: 0,
                insertion: false,
                edits,
                predicted_effect: None,
            }
        };
        let provider = StaticProvider {
            actions: vec![action("first", "worse"), action("second", "good")],
        };
        let request = Request {
            root: &dir,
            repro: "grep -qx good flag.txt",
            suite: None,
            provider: &provider,
            sandbox: SandboxPolicy::None,
            frozen: &[],
            max_depth: 1,
        };
        let (plan, attempts) = search_with_attempts(&request).expect("search");
        let plan = plan.expect("second candidate is green");
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].id, "second");
        assert_eq!(attempts.len(), 2);
        assert!(!attempts[0].green);
        assert!(attempts[1].green);
        assert!(!attempts[0].digest.is_empty());
        assert_eq!(fs::read_to_string(&flag).unwrap(), "good");
        let _ = fs::remove_dir_all(&dir);
    }
}
