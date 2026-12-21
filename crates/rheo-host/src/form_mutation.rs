//! Rule-level mutation witnesses for the composed gameplay forms.
//!
//! A mutation is a planted fault in one rule's generated code. Running the
//! test plan against it must fail (`killed`); if the plan still matches, the
//! scenario does not witness that rule (`survived`). Each outcome records the
//! expected assertion and the observed mismatch.

use crate::test_runner::TestRunner;
use rheo_code::test_plan::{CaseStatus, MatchOutcome, TestPlan};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleMutation {
    pub rule: String,
    pub killed: bool,
    pub expected: Option<String>,
    pub observed: String,
    pub source_digest: String,
}

/// Deterministic per-rule mutations over generated gameplay source. Each is
/// applied only when its named rule function exists.
pub fn rule_mutants(source: &str) -> Vec<(String, String)> {
    let specs: [(&str, &str, &str, &str); 6] = [
        (
            "release_schedule",
            "release_adversaries",
            ".released[index] = true;",
            ".released[index] = false;",
        ),
        (
            "timed_window",
            "open_window",
            "game.mode_window = WINDOW_TICKS;",
            "game.mode_window = 0;",
        ),
        (
            "mode_contact",
            "on_mode_contact",
            "if mode == MODE_EVADE {",
            "if mode == 255 {",
        ),
        (
            "harm_contact",
            "on_harm_contact",
            "if lose_life(game) {",
            "if false {",
        ),
        ("portal_wrap", "move_actor", "x = game.width - 1;", "x = 0;"),
        (
            "exhaustion_goal",
            "goal_met",
            "game.collectibles.is_empty() && game.sparse.is_empty()",
            "false",
        ),
    ];
    let mut out = Vec::new();
    for (rule, function, old, new) in specs {
        if let Some(mutated) = replace_in_function(source, function, old, new) {
            out.push((rule.to_string(), mutated));
        }
    }
    out
}

fn replace_in_function(source: &str, function: &str, old: &str, new: &str) -> Option<String> {
    let needle = format!("fn {function}(");
    let start = source.find(&needle)?;
    let brace = start + source[start..].find('{')?;
    let mut depth = 0usize;
    let mut end = None;
    for (offset, ch) in source[brace..].chars().enumerate() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(brace + offset + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end?;
    let block = &source[start..end];
    let relative = block.find(old)?;
    let at = start + relative;
    let mut mutated = source.to_string();
    mutated.replace_range(at..at + old.len(), new);
    Some(mutated)
}

/// Run each rule mutation against the plan in `root` (which must already hold
/// the generated crate), restoring the source after every run.
pub fn run_rule_mutants(
    root: &Path,
    plan: &TestPlan,
    source: &str,
) -> Result<Vec<RuleMutation>, String> {
    let path = root.join("src/main.rs");
    let runner = TestRunner::new(root);
    let mut results = Vec::new();
    for (rule, mutated) in rule_mutants(source) {
        fs::write(&path, &mutated).map_err(|error| format!("write mutant {rule}: {error}"))?;
        let result = match runner.run(plan) {
            Ok(report) => {
                if report.status() == CaseStatus::Matched {
                    RuleMutation {
                        rule: rule.clone(),
                        killed: false,
                        expected: None,
                        observed: "all plan cases matched".to_string(),
                        source_digest: format!(
                            "{:016x}",
                            rheo_reason::canonical::fnv1a64(mutated.as_bytes())
                        ),
                    }
                } else {
                    let (expected, observed) = first_mismatch(&report)
                        .unwrap_or_else(|| (None, format!("outcome {}", report.status().label())));
                    RuleMutation {
                        rule: rule.clone(),
                        killed: true,
                        expected,
                        observed,
                        source_digest: format!(
                            "{:016x}",
                            rheo_reason::canonical::fnv1a64(mutated.as_bytes())
                        ),
                    }
                }
            }
            Err(reason) => RuleMutation {
                rule: rule.clone(),
                killed: true,
                expected: None,
                observed: reason,
                source_digest: format!(
                    "{:016x}",
                    rheo_reason::canonical::fnv1a64(mutated.as_bytes())
                ),
            },
        };
        results.push(result);
    }
    fs::write(&path, source).map_err(|error| format!("restore source: {error}"))?;
    Ok(results)
}

fn first_mismatch(report: &rheo_code::test_plan::TestReport) -> Option<(Option<String>, String)> {
    for case in &report.cases {
        for step in &case.steps {
            for assertion in &step.assertions {
                match &assertion.outcome {
                    MatchOutcome::Mismatch { expected, observed } => {
                        return Some((
                            Some(assertion.expected.clone()),
                            format!("mismatch: observed `{observed}` expected `{expected}`"),
                        ));
                    }
                    MatchOutcome::Refused(reason) => {
                        return Some((
                            Some(assertion.expected.clone()),
                            format!("refused: {reason}"),
                        ));
                    }
                    MatchOutcome::Matched => {}
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_code::assemble::assemble;
    use rheo_reason::program_plan::plan_program;

    #[test]
    fn every_gameplay_rule_mutant_is_killed_by_the_plan() {
        let request = "a 28x31 maze with power pellets, ghosts, lives, release waves, score, arrows and tunnels";
        let plan = plan_program(request).expect("plan");
        let program = assemble(&plan, request).expect("assemble");
        let test_plan = program.test_plan.clone().expect("test plan");
        let source = program.file("src/main.rs").expect("main").to_string();
        let root = std::env::temp_dir().join(format!(
            "rheo-rule-mutants-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or(0)
        ));
        let _ = fs::remove_dir_all(&root);
        for (path, body) in &program.files {
            let target = root.join(path);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::write(target, body).unwrap();
        }
        let results = run_rule_mutants(&root, &test_plan, &source).expect("mutants");
        let _ = fs::remove_dir_all(&root);
        for rule in [
            "release_schedule",
            "timed_window",
            "mode_contact",
            "harm_contact",
            "portal_wrap",
            "exhaustion_goal",
        ] {
            let result = results
                .iter()
                .find(|item| item.rule == rule)
                .unwrap_or_else(|| panic!("missing rule mutant {rule}: {results:?}"));
            assert!(result.killed, "mutant survived: {result:?}");
            assert!(
                result.observed.contains("mismatch")
                    || result.observed.contains("refused")
                    || !result.observed.is_empty(),
                "missing observed detail: {result:?}"
            );
        }
    }
}
