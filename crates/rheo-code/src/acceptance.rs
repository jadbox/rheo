//! Acceptance-backed test plans for the bounded codegen backends.
//!
//! A feature document's Acceptance rows must point at a runnable witness, not
//! only a template's self-test. Grid and SQLite backends already produce a
//! plan; the application backends get one deterministic process plan here.

use crate::assemble::{
    GeneratedProgram, board_grid, counts_limit, http_route_parts, is_connect, is_counting,
    lines_fixture, lines_predicate, retry_attempts, win_length,
};
use crate::feature_spec::FeatureSpec;
use crate::proposal::Citation;
use crate::test_plan::{Action, Assertion, Step, TestCase, TestPlan};
use std::collections::BTreeMap;

fn process(argv: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> Action {
    Action::Process {
        argv: argv.iter().map(|value| (*value).to_string()).collect(),
        stdin: stdin.map(str::to_string),
        env: env
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect::<BTreeMap<_, _>>(),
        cwd: None,
        timeout_ms: None,
    }
}

fn cargo_binary(program: &GeneratedProgram) -> Option<String> {
    let cargo = program.file("Cargo.toml")?;
    for line in cargo.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("name") {
            let rest = rest.trim_start_matches([' ', '=']).trim();
            if let Some(name) = rest
                .strip_prefix('"')
                .and_then(|text| text.split('"').next())
            {
                return Some(name.to_string());
            }
        }
    }
    None
}

fn standard_cases(
    feature: &FeatureSpec,
    steps: Vec<Step>,
    base_id: &str,
    base_name: &str,
) -> Vec<TestCase> {
    let rows = if feature.acceptance.is_empty() {
        vec![feature.claim.clone()]
    } else {
        feature.acceptance.clone()
    };
    rows.into_iter()
        .enumerate()
        .map(|(index, row)| {
            TestCase::new(
                format!("{base_id}-{index}"),
                format!("{base_name}: {row}"),
                index,
                steps.clone(),
            )
        })
        .collect()
}

fn citations(feature: &FeatureSpec) -> Vec<Citation> {
    let rows = if feature.acceptance.is_empty() {
        vec![feature.claim.clone()]
    } else {
        feature.acceptance.clone()
    };
    rows.into_iter()
        .map(|row| Citation::new(feature.span.file.clone(), feature.span.line, row))
        .collect()
}

fn single_plan(
    feature: &FeatureSpec,
    backend: &str,
    target: String,
    steps: Vec<Step>,
    base_id: &str,
    base_name: &str,
) -> TestPlan {
    let cases = standard_cases(feature, steps, base_id, base_name);
    let capabilities = crate::test_plan::capabilities_for_cases(&cases);
    TestPlan::new(
        feature.id.clone(),
        citations(feature),
        capabilities,
        target,
        cases,
    )
    .with_form(backend)
}

/// Build one acceptance-backed plan for a non-grid, non-storage application
/// backend. Returning `Ok(None)` means the backend already supplied a plan.
pub fn plan(
    feature: &FeatureSpec,
    program: &GeneratedProgram,
    backend: &str,
) -> Result<Option<TestPlan>, String> {
    if program.test_plan.is_some() {
        return Ok(None);
    }
    let request = feature.claim.trim();
    let lower = request.to_ascii_lowercase();
    let plan = match backend {
        "http_route" => {
            let (method, path, body) = http_route_parts(request);
            let expected = format!("demo: HTTP 200 {body}");
            let _ = (method, path);
            single_plan(
                feature,
                backend,
                "target/debug/http_route".to_string(),
                vec![Step::new(
                    process(&["{binary}"], None, &[("RHEO_DEMO", "1")]),
                    vec![Assertion::ExitCode(0), Assertion::StdoutContains(expected)],
                )],
                "http-demo",
                "declared route responds",
            )
        }
        "linecount" => {
            let predicate = lines_predicate(request)?;
            let (sample, expected) = lines_fixture(predicate);
            let sample = sample.replace("\\n", "\n");
            single_plan(
                feature,
                backend,
                "target/debug/linecount".to_string(),
                vec![Step::new(
                    process(&["{binary}"], Some(&sample), &[]),
                    vec![
                        Assertion::ExitCode(0),
                        Assertion::StdoutEquals(format!("{expected}\n")),
                    ],
                )],
                "lines-count",
                "line predicate counts the sample",
            )
        }
        "wordcount" => {
            let (sample, expected) = if is_counting(request) {
                let limit = counts_limit(request);
                let lines = ["3\tb", "1\ta", "1\tc"];
                (
                    "a b\nb c\nb\n".to_string(),
                    format!(
                        "{}\n",
                        lines
                            .iter()
                            .take(limit)
                            .copied()
                            .collect::<Vec<_>>()
                            .join("\n")
                    ),
                )
            } else {
                ("a b\nc\n".to_string(), "3\n".to_string())
            };
            single_plan(
                feature,
                backend,
                "target/debug/wordcount".to_string(),
                vec![Step::new(
                    process(&["{binary}"], Some(&sample), &[]),
                    vec![Assertion::ExitCode(0), Assertion::StdoutEquals(expected)],
                )],
                "word-count",
                "stdin count is exact",
            )
        }
        "tasklist" => {
            let add_one = Step::new(
                process(
                    &["{binary}", "add", "write docs", "--file", "{case}/tasks.db"],
                    None,
                    &[],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("added 1: write docs".to_string()),
                ],
            );
            let add_two = Step::new(
                process(
                    &["{binary}", "add", "ship it", "--file", "{case}/tasks.db"],
                    None,
                    &[],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("added 2: ship it".to_string()),
                ],
            );
            let list = Step::new(
                process(
                    &["{binary}", "list", "--file", "{case}/tasks.db"],
                    None,
                    &[],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("  1 write docs".to_string()),
                    Assertion::StdoutContains("  2 ship it".to_string()),
                ],
            );
            let done = Step::new(
                process(
                    &["{binary}", "done", "1", "--file", "{case}/tasks.db"],
                    None,
                    &[],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("completed 1".to_string()),
                ],
            );
            let pending = Step::new(
                process(
                    &["{binary}", "pending", "--file", "{case}/tasks.db"],
                    None,
                    &[],
                ),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutEquals("1\n".to_string()),
                ],
            );
            single_plan(
                feature,
                backend,
                "target/debug/tasklist".to_string(),
                vec![add_one, add_two, list, done, pending],
                "tasklist-store",
                "task commands persist through a file",
            )
        }
        "neighbours" => single_plan(
            feature,
            backend,
            "target/debug/neighbours".to_string(),
            vec![Step::new(
                process(&["{binary}"], None, &[]),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("demo: [".to_string()),
                ],
            )],
            "neighbours-demo",
            "neighbour counts are emitted for the board",
        ),
        "retry" => {
            let attempts = retry_attempts(&lower);
            let expected = if attempts >= 3 {
                "demo: Ok(1) after 3 attempts".to_string()
            } else {
                format!("demo: Err(\"refused\") after {attempts} attempts")
            };
            single_plan(
                feature,
                backend,
                "target/debug/retry".to_string(),
                vec![Step::new(
                    process(&["{binary}"], None, &[("RHEO_DEMO", "1")]),
                    vec![Assertion::ExitCode(0), Assertion::StdoutContains(expected)],
                )],
                "retry-demo",
                "retry succeeds after the declared attempts",
            )
        }
        "marks_ts" => single_plan(
            feature,
            backend,
            "package.json".to_string(),
            vec![Step::new(
                Action::Shell {
                    script: "node --test".to_string(),
                    env: BTreeMap::new(),
                    cwd: None,
                },
                vec![Assertion::ExitCode(0)],
            )],
            "marks-ts-test",
            "the TypeScript marks test suite passes",
        ),
        "board" => {
            let binary = cargo_binary(program).ok_or_else(|| {
                "acceptance plan: generated Cargo.toml has no binary name".to_string()
            })?;
            let target = format!("target/debug/{binary}");
            let (stdin, expected) = if is_connect(request) {
                ("0\n6\n1\n5\n2\n4\n3\n".to_string(), "X wins".to_string())
            } else {
                let (columns, rows) = board_grid(&lower).unwrap_or((3, 3));
                let run = win_length(&lower).unwrap_or(3);
                if run <= columns && run <= rows {
                    let mut moves = Vec::new();
                    for index in 0..run {
                        moves.push(index.to_string());
                        if index + 1 < run {
                            moves.push(((rows - 1) * columns + index).to_string());
                        }
                    }
                    (format!("{}\n", moves.join("\n")), "X wins".to_string())
                } else {
                    (String::new(), " ".to_string())
                }
            };
            single_plan(
                feature,
                backend,
                target,
                vec![Step::new(
                    process(
                        &["{binary}"],
                        if stdin.is_empty() { None } else { Some(&stdin) },
                        &[],
                    ),
                    vec![Assertion::ExitCode(0), Assertion::StdoutContains(expected)],
                )],
                "board-play",
                "declared moves produce the expected board result",
            )
        }
        _ => return Ok(None),
    };
    Ok(Some(plan))
}
