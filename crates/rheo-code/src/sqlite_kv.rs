//! Declared local SQLite key-value CLI family and its deterministic test plan.
//!
//! The backend links the system `libsqlite3` through one small FFI wrapper; no
//! generated crate needs a network fetch. The test plan is derived from the
//! declared `Storage:`/`Commands:` fields and cited `Acceptance:` rows.

use crate::assemble::{
    GeneratedProgram, append_replay, bind_with_learned, learned_application_header,
};
use crate::feature_spec::FeatureSpec;
use crate::proposal::Citation;
use crate::test_plan::{Action, Assertion, Step, TestCase, TestPlan};
use rheo_reason::learned::LearnedContext;
use rheo_reason::program_plan::{
    ComponentKind, PlanSurface, ProgramComponent, ProgramPlan, Realization, application_plan,
    apply_learned,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KvStorage {
    Sqlite,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum KvCommand {
    Write,
    Read,
    Delete,
    List,
}

impl KvCommand {
    fn parse(word: &str) -> Option<Self> {
        match word {
            "write" => Some(Self::Write),
            "read" => Some(Self::Read),
            "delete" => Some(Self::Delete),
            "list" => Some(Self::List),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Write => "write",
            Self::Read => "read",
            Self::Delete => "delete",
            Self::List => "list",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct KvCapability {
    storage: KvStorage,
    commands: Vec<KvCommand>,
}

fn capability(feature: &FeatureSpec) -> Result<KvCapability, String> {
    if !feature.is_defined() {
        return Err(format!("feature is {}", feature.status.label()));
    }
    let storage = feature
        .storage
        .as_deref()
        .ok_or("missing storage: sqlite")?;
    let storage = match storage.trim().to_ascii_lowercase().as_str() {
        "sqlite" => KvStorage::Sqlite,
        other => return Err(format!("unsupported storage: {other}")),
    };
    if let Some(surface) = &feature.surface
        && !surface.trim().eq_ignore_ascii_case("cli")
    {
        return Err(format!("unsupported surface: {surface}"));
    }
    let mut commands = Vec::new();
    for declaration in &feature.commands {
        let word = declaration
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let command =
            KvCommand::parse(&word).ok_or_else(|| format!("unsupported command: {declaration}"))?;
        if !commands.contains(&command) {
            commands.push(command);
        }
    }
    for required in [
        KvCommand::Write,
        KvCommand::Read,
        KvCommand::Delete,
        KvCommand::List,
    ] {
        if !commands.contains(&required) {
            return Err(format!("missing command: {}", required.label()));
        }
    }
    if !feature
        .inputs
        .iter()
        .any(|input| input.to_ascii_lowercase().contains("--db"))
    {
        return Err("missing input: --db PATH".to_string());
    }
    Ok(KvCapability { storage, commands })
}

pub fn matches(feature: &FeatureSpec) -> bool {
    feature
        .storage
        .as_deref()
        .is_some_and(|storage| storage.trim().eq_ignore_ascii_case("sqlite"))
}

pub fn plan_sqlite_kv(feature: &FeatureSpec) -> Result<ProgramPlan, String> {
    let _capability = capability(feature)?;
    let components = vec![
        ProgramComponent {
            kind: ComponentKind::Parse,
            obligation: "parse the declared key-value commands and --db path".to_string(),
            realization: Realization::Derived("command parse"),
            params: Vec::new(),
            support: Vec::new(),
        },
        ProgramComponent {
            kind: ComponentKind::Validate,
            obligation: "validate the storage schema and command surface".to_string(),
            realization: Realization::Derived("schema validation"),
            params: Vec::new(),
            support: Vec::new(),
        },
        ProgramComponent {
            kind: ComponentKind::Persist,
            obligation: "persist keys and values in SQLite".to_string(),
            realization: Realization::Template("sqlite_kv_db"),
            params: Vec::new(),
            support: Vec::new(),
        },
        ProgramComponent {
            kind: ComponentKind::Respond,
            obligation: "run key-value commands and print their results".to_string(),
            realization: Realization::Template("sqlite_kv_main"),
            params: Vec::new(),
            support: Vec::new(),
        },
    ];
    Ok(application_plan(
        "kv",
        PlanSurface::Storage {
            engine: "sqlite".to_string(),
        },
        components,
    ))
}

pub fn generate_and_plan(feature: &FeatureSpec) -> Result<(GeneratedProgram, TestPlan), String> {
    generate_and_plan_with_learned(feature, &LearnedContext::default())
}

pub fn generate_and_plan_with_learned(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Result<(GeneratedProgram, TestPlan), String> {
    let plan = apply_learned(plan_sqlite_kv(feature)?, learned)?;
    let test_plan = build_plan(feature)?;
    let bindings = BTreeMap::new();
    let (db, db_name) = bind_with_learned("sqlite_kv_db", &bindings, &plan.learned_templates)?;
    let (main, main_name) =
        bind_with_learned("sqlite_kv_main", &bindings, &plan.learned_templates)?;
    let header = learned_application_header(feature.claim.trim(), &plan);
    let main = append_replay(format!("{header}\n{main}"), &plan);
    let mut program = GeneratedProgram {
        files: vec![
            ("Cargo.toml".to_string(), CARGO.to_string()),
            ("src/db.rs".to_string(), db),
            ("src/main.rs".to_string(), main),
        ],
        derived: Vec::new(),
        templated: vec![
            db_name.unwrap_or_else(|| "sqlite_kv_db".to_string()),
            main_name.unwrap_or_else(|| "sqlite_kv_main".to_string()),
        ],
        test_plan: Some(test_plan.clone()),
        participation: plan.participation.clone(),
        active_information: plan.active_information().ok(),
        mirror_report: Some(plan.mirror_report()),
    };
    program.cite_movement();
    Ok((program, test_plan))
}

pub fn build_plan(feature: &FeatureSpec) -> Result<TestPlan, String> {
    let capability = capability(feature)?;
    let KvStorage::Sqlite = capability.storage;
    let mut acceptance = Vec::new();
    let mut cases = Vec::new();
    for (index, row) in feature.acceptance.iter().enumerate() {
        acceptance.push(Citation::new(
            feature.span.file.clone(),
            feature.span.line,
            row.clone(),
        ));
        let lower = row.to_ascii_lowercase();
        let case = if lower.contains("write")
            && lower.contains("read")
            && (lower.contains("return") || lower.contains("value"))
        {
            write_then_read_case(index)
        } else if lower.contains("delete")
            && lower.contains("read")
            && (lower.contains("refus")
                || lower.contains("non-zero")
                || lower.contains("nonzero")
                || lower.contains("exit"))
        {
            delete_then_read_case(index)
        } else if (lower.contains("row")
            || lower.contains("queried")
            || lower.contains("sqlite file"))
            && (lower.contains("present") || lower.contains("queried") || lower.contains("row"))
        {
            sqlite_row_case(index)
        } else {
            return Err(format!("no test planner template for acceptance `{row}`"));
        };
        cases.push(case);
    }
    if cases.is_empty() {
        return Err("no acceptance rows to plan".to_string());
    }
    if capability.commands.contains(&KvCommand::List) {
        let command_index = acceptance.len();
        acceptance.push(Citation::new(
            feature.span.file.clone(),
            feature.span.line,
            format!(
                "declared command surface: {}",
                capability
                    .commands
                    .iter()
                    .map(|command| command.label())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
        cases.push(list_case(command_index));
    }
    verify_command_surface(&capability, &cases)?;
    let required_capabilities = crate::test_plan::capabilities_for_cases(&cases);
    Ok(TestPlan::new(
        feature.id.clone(),
        acceptance,
        required_capabilities,
        "target/debug/kv",
        cases,
    ))
}

fn verify_command_surface(capability: &KvCapability, cases: &[TestCase]) -> Result<(), String> {
    let invoked: std::collections::BTreeSet<String> = cases
        .iter()
        .flat_map(|case| case.steps.iter())
        .flat_map(|step| match &step.action {
            Action::Process { argv, .. } => argv.clone(),
            _ => Vec::new(),
        })
        .collect();
    for command in &capability.commands {
        if !invoked.contains(command.label()) {
            return Err(format!(
                "test planner gap: declared command `{}` has no case",
                command.label()
            ));
        }
    }
    Ok(())
}

fn list_case(acceptance_index: usize) -> TestCase {
    TestCase::new(
        "list-prints-stored-rows",
        "list prints stored rows",
        acceptance_index,
        vec![
            Step::new(
                process(&[
                    "{binary}",
                    "--db",
                    "{case}/kv.sqlite",
                    "write",
                    "alpha",
                    "one",
                ]),
                vec![Assertion::ExitCode(0)],
            ),
            Step::new(
                process(&[
                    "{binary}",
                    "--db",
                    "{case}/kv.sqlite",
                    "write",
                    "beta",
                    "two",
                ]),
                vec![Assertion::ExitCode(0)],
            ),
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "list"]),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutContains("alpha=one".to_string()),
                    Assertion::StdoutContains("beta=two".to_string()),
                ],
            ),
        ],
    )
}

fn process(argv: &[&str]) -> Action {
    Action::Process {
        argv: argv.iter().map(|value| value.to_string()).collect(),
        stdin: None,
        env: BTreeMap::new(),
        cwd: None,
        timeout_ms: None,
    }
}

fn write_step() -> Step {
    Step::new(
        process(&[
            "{binary}",
            "--db",
            "{case}/kv.sqlite",
            "write",
            "greeting",
            "hello",
        ]),
        vec![
            Assertion::ExitCode(0),
            Assertion::StdoutContains("ok".to_string()),
            Assertion::FileExists("{case}/kv.sqlite".to_string()),
        ],
    )
}

fn write_then_read_case(acceptance_index: usize) -> TestCase {
    TestCase::new(
        "write-then-read",
        "write then read",
        acceptance_index,
        vec![
            write_step(),
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "read", "greeting"]),
                vec![
                    Assertion::ExitCode(0),
                    Assertion::StdoutEquals("hello\n".to_string()),
                ],
            ),
        ],
    )
}

fn delete_then_read_case(acceptance_index: usize) -> TestCase {
    TestCase::new(
        "delete-then-read-refuses",
        "delete then read refuses",
        acceptance_index,
        vec![
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "write", "k", "v"]),
                vec![Assertion::ExitCode(0)],
            ),
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "delete", "k"]),
                vec![Assertion::ExitCode(0)],
            ),
            Step::new(
                process(&["{binary}", "--db", "{case}/kv.sqlite", "read", "k"]),
                vec![
                    Assertion::ExitNonZero,
                    Assertion::StderrContains("not found".to_string()),
                ],
            ),
        ],
    )
}

fn sqlite_row_case(acceptance_index: usize) -> TestCase {
    TestCase::new(
        "sqlite-row-persisted",
        "sqlite row persisted",
        acceptance_index,
        vec![Step::new(
            process(&[
                "{binary}",
                "--db",
                "{case}/kv.sqlite",
                "write",
                "greeting",
                "hello",
            ]),
            vec![
                Assertion::ExitCode(0),
                Assertion::SqliteQuery {
                    db: "{case}/kv.sqlite".to_string(),
                    sql: "SELECT key, value FROM kv WHERE key = 'greeting'".to_string(),
                    rows: vec![vec!["greeting".to_string(), "hello".to_string()]],
                },
            ],
        )],
    )
}

const CARGO: &str = r#"[package]
name = "kv"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "kv"
path = "src/main.rs"

[workspace]
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature_spec::{FeatureStatus, parse_prompt};

    const PROMPT: &str = "\
Feature: local sqlite key-value cli; Inputs: --db PATH; write KEY VALUE; read KEY; delete KEY; list; Outputs: values on stdout; KV rows in a local sqlite file; Acceptance: write then read returns the written value in a new process; Acceptance: delete then read refuses with a non-zero exit; Acceptance: the written row is present when the sqlite file is queried directly; Storage: sqlite; Commands: write, read, delete, list; Surface: cli";

    #[test]
    fn declared_sqlite_feature_generates_a_plan_covering_every_command() {
        let feature = parse_prompt(PROMPT);
        assert_eq!(feature.status, FeatureStatus::Defined, "{feature:?}");
        assert_eq!(feature.storage.as_deref(), Some("sqlite"));
        let (program, plan) = generate_and_plan(&feature).expect("generate");
        assert!(
            program
                .file("src/db.rs")
                .is_some_and(|src| src.contains("sqlite3_open_v2"))
        );
        assert!(
            program
                .file("src/main.rs")
                .is_some_and(|src| src.contains("not found:"))
        );
        assert_eq!(plan.cases.len(), 4, "{plan:?}");
        assert!(plan.cases.iter().any(|case| case.id == "write-then-read"));
        assert!(
            plan.cases
                .iter()
                .any(|case| case.id == "delete-then-read-refuses")
        );
        assert!(
            plan.cases
                .iter()
                .any(|case| case.id == "sqlite-row-persisted")
        );
        assert!(
            plan.cases
                .iter()
                .any(|case| case.id == "list-prints-stored-rows")
        );
        assert!(plan.cases[0].steps.iter().any(|step| {
            step.expect
                .iter()
                .any(|assertion| matches!(assertion, Assertion::FileExists(_)))
        }));
        assert!(
            plan.cases[2].steps[0]
                .expect
                .iter()
                .any(|assertion| matches!(assertion, Assertion::SqliteQuery { .. }))
        );
        assert_eq!(plan.required_capabilities, ["file", "process", "sqlite"]);
    }

    #[test]
    fn missing_declarations_and_unknown_acceptance_refuse_by_name() {
        let mut feature = parse_prompt(PROMPT);
        feature.storage = None;
        assert!(
            build_plan(&feature)
                .expect_err("storage")
                .contains("missing storage")
        );
        let mut feature = parse_prompt(PROMPT);
        feature
            .commands
            .retain(|command| !command.contains("delete"));
        assert!(
            build_plan(&feature)
                .expect_err("command")
                .contains("missing command: delete")
        );
        let mut feature = parse_prompt(PROMPT);
        feature.acceptance.push("the moon is blue".to_string());
        assert!(
            build_plan(&feature)
                .expect_err("acceptance")
                .contains("no test planner template")
        );
        let mut feature = parse_prompt(PROMPT);
        feature.commands.push("explode".to_string());
        assert!(
            build_plan(&feature)
                .expect_err("command kind")
                .contains("unsupported command")
        );
    }
}
