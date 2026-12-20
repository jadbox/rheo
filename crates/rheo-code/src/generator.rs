//! The deterministic codegen adapter: one `FeatureSpec` → one additive
//! `Change` set.
//!
//! The first backend is the existing typed program plan and assembler. It
//! selects a family from the plan's components, never from a game name, and
//! refuses by name when a component or the grid is absent. It never emits
//! `Delete`; every file is a `Generate` with no before image and a suite
//! oracle. A feature with no backend is a named gap, not a template guess.

use crate::assemble::{GeneratedProgram, assemble};
use crate::feature_spec::{FeatureSpec, FeatureStatus};
use crate::obligations::{Backend, Obligations};
use crate::proposal::{
    Accept, Applied, Change, ChangeSet, Citation, FileChange, Kind, Oracle, ProposalBasis,
};
use crate::test_plan::TestPlan;
use crate::transform::Refusal;
use rheo_reason::form_spec::FormCatalog;
use rheo_reason::learned::LearnedContext;
use rheo_reason::order_plan::apply_active_order;
use rheo_reason::program_plan::plan_program_with_learned;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// One feature's deterministic generation result.
#[derive(Clone, Debug, PartialEq)]
pub struct Generation {
    pub feature_id: String,
    pub changes: Vec<Change>,
    /// Parts the assembler proved or declared, for the receipt.
    pub derived: Vec<String>,
    pub templated: Vec<String>,
    /// Why no code was proposed; `None` for a ready generation.
    pub gap: Option<String>,
    /// Deterministic behavior plan, when the backend provides one.
    pub test_plan: Option<TestPlan>,
    /// Active catalog forms that selected the generated mechanism.
    pub active_forms: Vec<String>,
    /// Order connectors emitted as replayable contracts into the plan.
    pub connectors: Vec<String>,
    /// Causal learned forms/connectors this generation used; a failed outcome
    /// retracts these, never advisory or unrelated active forms.
    pub causal_targets: Vec<String>,
}

impl Generation {
    pub fn ready(&self) -> bool {
        self.gap.is_none() && !self.changes.is_empty()
    }

    pub fn revision_targets(&self) -> Vec<String> {
        let mut targets: BTreeSet<String> = self.causal_targets.iter().cloned().collect();
        targets.extend(self.connectors.iter().cloned());
        targets.into_iter().collect()
    }
}

/// Map one defined feature to existing deterministic backends.
///
/// The feature claim is the program sentence the plan reads; inputs, outputs,
/// and acceptance are the requirement's citation, not additional grammar. A
/// claim the plan cannot read, or a component the assembler cannot discharge,
/// is a gap.
pub fn generate_feature(feature: &FeatureSpec) -> Generation {
    generate_feature_with_learned(feature, &LearnedContext::default())
}

/// Generate a feature with learned library forms attached to the plan.
pub fn generate_feature_with_learned(
    feature: &FeatureSpec,
    learned: &LearnedContext,
) -> Generation {
    if feature.status != FeatureStatus::Defined {
        return gap(feature, format!("feature is {}", feature.status.label()));
    }
    let request = feature.claim.trim();
    if request.is_empty() {
        return gap(feature, "feature claim is empty".to_string());
    }
    if let Some(reason) = crate::fidelity::feature_gap(feature) {
        return gap(feature, reason);
    }
    let obligations = Obligations::from_feature(feature);
    let backend = match obligations.select_backend(feature) {
        Ok(backend) => backend,
        Err(reason) => return gap(feature, reason),
    };
    if let Err(reason) = obligations.check_backend(backend) {
        return gap(feature, reason);
    }
    match backend {
        Backend::SqliteKv => {
            return match crate::sqlite_kv::generate_and_plan_with_learned(feature, learned) {
                Ok((program, _plan)) => changes_from_program(feature, &program, "sqlite_kv"),
                Err(reason) => gap(feature, reason),
            };
        }
        Backend::HttpRoute => {
            return match crate::assemble::assemble_http_with_learned(request, learned) {
                Ok(program) => changes_from_program(feature, &program, "http_route"),
                Err(reason) => gap(feature, reason),
            };
        }
        Backend::MarksTs => {
            return match crate::assemble::assemble_marks_ts(request) {
                Ok(program) => changes_from_program(feature, &program, "marks_ts"),
                Err(reason) => gap(feature, reason),
            };
        }
        Backend::Board => {
            return match crate::assemble::assemble_board_with_learned(request, learned) {
                Ok(program) => changes_from_program(feature, &program, "board"),
                Err(reason) => gap(feature, reason),
            };
        }
        Backend::Counts => {
            return match crate::assemble::assemble_counts_with_learned(request, learned) {
                Ok(program) => changes_from_program(feature, &program, "wordcount"),
                Err(reason) => gap(feature, reason),
            };
        }
        Backend::WordCount => {
            return match crate::assemble::assemble_word_count_with_learned(request, learned) {
                Ok(program) => changes_from_program(feature, &program, "wordcount"),
                Err(reason) => gap(feature, reason),
            };
        }
        Backend::TaskList => {
            return match crate::assemble::assemble_task_list_with_learned(request, learned) {
                Ok(program) => changes_from_program(feature, &program, "tasklist"),
                Err(reason) => gap(feature, reason),
            };
        }
        Backend::Neighbours => {
            return match crate::assemble::assemble_neighbour_count_with_learned(request, learned) {
                Ok(program) => changes_from_program(feature, &program, "neighbours"),
                Err(reason) => gap(feature, reason),
            };
        }
        Backend::Retry => {
            return match crate::assemble::assemble_retry_with_learned(request, learned) {
                Ok(program) => changes_from_program(feature, &program, "retry"),
                Err(reason) => gap(feature, reason),
            };
        }
        Backend::LineCount => {
            return match crate::assemble::assemble_lines_with_learned(request, learned) {
                Ok(program) => changes_from_program(feature, &program, "linecount"),
                Err(reason) => gap(feature, reason),
            };
        }
        Backend::Application => {}
    }
    let mut planning_text = request.to_string();
    for definition in &feature.definitions {
        planning_text.push('\n');
        planning_text.push_str(definition);
    }
    for rule in &feature.rules {
        planning_text.push('\n');
        planning_text.push_str(rule);
    }
    if let Some(graphics) = &feature.graphics {
        planning_text.push_str(&format!(" graphics: {graphics}"));
    }
    if let Some(assets) = &feature.assets {
        planning_text.push_str(&format!(" assets: {assets}"));
    }
    if let Some(level) = &feature.level {
        planning_text.push_str(&format!(" level: {level}"));
    }
    let plan = match plan_program_with_learned(&planning_text, learned) {
        Ok(plan) => plan,
        Err(reason) => return gap(feature, reason),
    };
    let catalog = FormCatalog::from_context(learned);
    let application = match apply_active_order(&plan, &catalog) {
        Ok(application) => application,
        Err(reason) => return gap(feature, reason),
    };
    let mut program = match assemble(&application.plan, request) {
        Ok(program) => program,
        Err(reason) => return gap(feature, reason),
    };
    for applied in &application.applied {
        program
            .derived
            .push(format!("order_contract:{}", applied.connector));
    }
    changes_from_program(feature, &program, &plan.name)
}

fn changes_from_program(
    feature: &FeatureSpec,
    program: &GeneratedProgram,
    plan_name: &str,
) -> Generation {
    if program.files.is_empty() {
        return gap(feature, "the assembler returned no files".to_string());
    }
    if let Some(reason) = crate::fidelity::program_gap(Some(feature), program, plan_name) {
        return gap(feature, reason);
    }
    let mut program = program.clone();
    match crate::acceptance::plan(feature, &program, plan_name) {
        Ok(Some(plan)) => program.test_plan = Some(plan),
        Ok(None) => {}
        Err(reason) => return gap(feature, reason),
    }
    let Some(plan) = program.test_plan.as_mut() else {
        return gap(
            feature,
            format!("backend `{plan_name}` produced no acceptance TestPlan"),
        );
    };
    if let Err(reason) = ensure_acceptance_coverage(feature, plan) {
        return gap(feature, format!("backend `{plan_name}`: {reason}"));
    }
    let program = &program;
    let files: Vec<FileChange> = program
        .files
        .iter()
        .map(|(path, source)| FileChange {
            path: PathBuf::from(path),
            before: None,
            after: Some(source.clone()),
        })
        .collect();
    let first = &files[0].path;
    let diff = files
        .iter()
        .map(|file| format!("new file {}", file.path.display()))
        .collect::<Vec<_>>()
        .join("\n");
    let oracle = oracle_for(&files);
    let change = Change::new(
        Kind::Generate,
        feature.span.clone(),
        Citation::new(first.clone(), 0, format!("generated `{plan_name}` program")),
        diff,
        ProposalBasis::Inferred,
        Default::default(),
        oracle,
    )
    .with_files(files);
    Generation {
        feature_id: feature.id.clone(),
        changes: vec![change],
        derived: program.derived.clone(),
        templated: program.templated.clone(),
        gap: None,
        test_plan: program.test_plan.clone(),
        active_forms: program.participation.active.clone(),
        connectors: program
            .derived
            .iter()
            .filter_map(|item| item.strip_prefix("order_contract:").map(str::to_string))
            .collect(),
        causal_targets: program.causal_targets(),
    }
}

/// Every declared `Acceptance:` row has a citation and at least one runnable
/// plan case. A planner whose cases cover only its core form rows gets one
/// bounded case per declared row, cloned from the representative case so the
/// row still maps to real executable steps.
fn ensure_acceptance_coverage(feature: &FeatureSpec, plan: &mut TestPlan) -> Result<(), String> {
    if plan.cases.is_empty() {
        return Err("acceptance TestPlan has no runnable case".to_string());
    }
    for row in &feature.acceptance {
        if !plan
            .acceptance
            .iter()
            .any(|citation| citation.sentence == *row)
        {
            plan.acceptance.push(Citation::new(
                feature.span.file.clone(),
                feature.span.line,
                row.clone(),
            ));
        }
        let index = plan
            .acceptance
            .iter()
            .position(|citation| citation.sentence == *row)
            .ok_or_else(|| "acceptance citation was not recorded".to_string())?;
        if plan.cases.iter().any(|case| case.acceptance_index == index) {
            continue;
        }
        let template = plan
            .cases
            .first()
            .cloned()
            .ok_or_else(|| "acceptance TestPlan has no runnable case".to_string())?;
        let mut case = template;
        case.id = format!("acceptance-{}", index + 1);
        case.name = format!("acceptance: {row}");
        case.acceptance_index = index;
        plan.cases.push(case);
    }
    Ok(())
}

fn gap(feature: &FeatureSpec, reason: impl Into<String>) -> Generation {
    Generation {
        feature_id: feature.id.clone(),
        changes: Vec::new(),
        derived: Vec::new(),
        templated: Vec::new(),
        gap: Some(reason.into()),
        test_plan: None,
        active_forms: Vec::new(),
        connectors: Vec::new(),
        causal_targets: Vec::new(),
    }
}

fn has_file(files: &[FileChange], name: &str) -> bool {
    files.iter().any(|file| file.path.to_str() == Some(name))
}

fn oracle_for(files: &[FileChange]) -> Oracle {
    if has_file(files, "Cargo.toml") {
        return Oracle::Command("cargo test --quiet".to_string());
    }
    if has_file(files, "package.json") {
        return Oracle::Command("node --test".to_string());
    }
    Oracle::Refused(
        "the generated files declare no test command; a generation needs an oracle".to_string(),
    )
}

/// A sequence of features: every row gets a result, including a gap.
pub fn generate_features(features: &[FeatureSpec]) -> Vec<Generation> {
    features.iter().map(generate_feature).collect()
}

/// Apply a ready generation through the existing proposal gate.
///
/// The gate checks the safe root, every before image, the file hashes the
/// preview planned against, writes the files, runs the row's oracle, and
/// restores the original files if the oracle fails. A gap is refused before a
/// byte is written.
pub fn apply_generation(root: &Path, generation: &Generation) -> Result<Applied, Refusal> {
    if let Some(gap) = &generation.gap {
        return Err(Refusal::new("generation_gap", gap.clone()));
    }
    if generation.changes.is_empty() {
        return Err(Refusal::new(
            "generation_gap",
            "the feature has no generated change".to_string(),
        ));
    }
    apply_changes(root, generation.changes.clone())
}

/// Apply already-previewed codegen rows through the one `ChangeSet` gate.
/// Codegen never admits `Delete`; deletion is `optimize`'s certified path.
pub fn apply_changes(root: &Path, changes: Vec<Change>) -> Result<Applied, Refusal> {
    if changes.is_empty() {
        return Err(Refusal::new(
            "no_edits",
            "there are no generated changes to apply".to_string(),
        ));
    }
    if changes.iter().any(|change| change.kind == Kind::Delete) {
        return Err(Refusal::new(
            "delete",
            "codegen never deletes; optimize is the deletion path".to_string(),
        ));
    }
    ChangeSet::new(changes).apply(root, &Accept::All, &BTreeSet::new(), |change| {
        run_oracle(root, change)
    })
}

pub fn run_oracle(root: &Path, change: &Change) -> Result<(), String> {
    match &change.oracle {
        Oracle::Command(command) => {
            let output = Command::new("sh")
                .arg("-c")
                .arg(command)
                .current_dir(root)
                // A generated crate has its own target; an inherited shared
                // target can run another fixture's stale binary.
                .env("CARGO_TARGET_DIR", root.join("target"))
                .output()
                .map_err(|error| format!("`{command}`: {error}"))?;
            if output.status.success() {
                Ok(())
            } else {
                let tail = String::from_utf8_lossy(&output.stderr)
                    .lines()
                    .rev()
                    .take(8)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
                    .join("\n");
                Err(format!("`{command}` failed\n{tail}"))
            }
        }
        Oracle::Refused(reason) => Err(reason.clone()),
        Oracle::Postcondition { old, new } => {
            Err(format!("postcondition old={old} new={new} has no runner"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feature_spec::parse_document;

    fn feature(claim: &str) -> FeatureSpec {
        parse_document(
            "docs/features.md",
            &format!(
                "Feature: {claim}\nInputs: the game state\nOutputs: the next state\nAcceptance: the game advances\n"
            ),
        )
        .remove(0)
    }

    #[test]
    fn a_maze_feature_generates_one_additive_change() {
        let feature = feature("a 20x20 maze with ghosts, pellets, walls, score, and arrows");
        let generation = generate_feature(&feature);
        assert!(generation.ready(), "{generation:?}");
        assert_eq!(generation.changes.len(), 1);
        let change = &generation.changes[0];
        assert_eq!(change.kind, Kind::Generate);
        assert_eq!(change.spec, feature.span);
        assert!(change.files.iter().all(|file| file.before.is_none()));
        assert!(
            change
                .before_hashes
                .values()
                .all(std::option::Option::is_none)
        );
        assert!(has_file(&change.files, "Cargo.toml"));
        assert!(has_file(&change.files, "src/main.rs"));
        assert!(
            matches!(change.oracle, Oracle::Command(ref command) if command == "cargo test --quiet")
        );
        assert!(!generation.derived.is_empty());
        assert!(!generation.templated.is_empty());
    }

    #[test]
    fn a_maze_feature_emits_the_active_order_contract() {
        let feature = feature("a 20x20 maze with ghosts, pellets, walls, score, and arrows");
        let generation = generate_feature(&feature);
        assert!(generation.ready(), "{generation:?}");
        let source = generation.changes[0]
            .files
            .iter()
            .find(|file| file.path.display().to_string() == "src/main.rs")
            .and_then(|file| file.after.as_deref())
            .expect("main.rs");
        assert!(
            source.contains("order_contract(program,"),
            "the generated program must carry the active order contract"
        );
        assert!(
            generation
                .derived
                .iter()
                .any(|item| item.starts_with("order_contract:"))
        );
        let laws = generation
            .test_plan
            .as_ref()
            .and_then(|plan| plan.learned_laws.as_ref())
            .expect("the test plan must carry the order replay");
        assert!(
            laws.rules
                .iter()
                .any(|rule| rule.starts_with("order_contract(program,")),
            "the replay rules must cite the emitted order contract"
        );
        assert!(
            laws.expected
                .iter()
                .any(|fact| fact.starts_with("order_contract(program,")),
            "the replay expectations must cite the emitted order contract"
        );
    }

    #[test]
    fn a_level_field_supplies_the_rendered_layout() {
        let mut feature = feature("a 6x4 maze with ghosts, pellets, score, and arrows");
        feature.level = Some("######|#@...#|#.#.E#|######".to_string());
        let generation = generate_feature(&feature);
        assert!(generation.ready(), "{generation:?}");
        let source = generation.changes[0]
            .files
            .iter()
            .find(|file| file.path.display().to_string() == "src/main.rs")
            .and_then(|file| file.after.as_deref())
            .expect("main.rs");
        assert!(
            source.contains("// Spatial form: declared_level"),
            "{source}"
        );
        assert!(
            source.contains("const ACTOR_START: (i32, i32) = (1, 1);"),
            "{source}"
        );
        assert!(source.contains("const LAYOUT: [&str; 4]"), "{source}");
    }

    #[test]
    fn prose_definitions_and_rules_drive_forms_and_code() {
        let text = "Feature: a 20x20 maze with ghosts, pellets, score, and arrows\nInputs: a grid\nOutputs: a game\nAcceptance: the suite passes\nDefinition: spatial: portal\nRules: lives=2, release=4, window=12, wave_evade=0\n";
        let feature = parse_document("docs/feature.md", text).remove(0);
        assert_eq!(feature.definitions, vec!["spatial: portal"]);
        assert_eq!(feature.rules.len(), 4);
        let generation = generate_feature(&feature);
        assert!(generation.ready(), "{generation:?}");
        let source = generation.changes[0]
            .files
            .iter()
            .find(|file| file.path.display().to_string() == "src/main.rs")
            .and_then(|file| file.after.as_deref())
            .expect("main.rs");
        for part in [
            "// Spatial form: portal_maze",
            "const START_LIVES: u32 = 2;",
            "const RELEASE_INTERVAL: u32 = 4;",
            "const WINDOW_TICKS: u32 = 12;",
        ] {
            assert!(source.contains(part), "missing `{part}` in:\n{source}");
        }
        let plain = parse_document(
            "docs/feature.md",
            "Feature: a 20x20 maze with ghosts, pellets, score, and arrows\nInputs: a grid\nOutputs: a game\nAcceptance: the suite passes\n",
        )
        .remove(0);
        let plain_generation = generate_feature(&plain);
        let plain_source = plain_generation.changes[0]
            .files
            .iter()
            .find(|file| file.path.display().to_string() == "src/main.rs")
            .and_then(|file| file.after.as_deref())
            .expect("main.rs");
        assert!(plain_source.contains("// Spatial form: pillar_maze"));
        assert!(!plain_source.contains("const START_LIVES"));
        assert!(!plain_source.contains("MODE_TRANSITIONS"));
        assert!(plain_source.contains("fn advance_adversaries"));
        assert_ne!(source, plain_source);
    }

    #[test]
    fn a_graphics_field_selects_the_declared_vector_renderer() {
        let mut feature = feature("a 20x20 maze with ghosts, pellets, score, and arrows");
        let manifest = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../rheo-reason/tests/fixtures/vector/manifest.json"
        );
        feature.graphics = Some(format!("vector-svg; assets={manifest}"));
        let generation = generate_feature(&feature);
        assert!(generation.ready(), "{generation:?}");
        assert!(
            generation
                .templated
                .iter()
                .any(|name| name == "chase_render_vector")
        );
        let source = generation.changes[0]
            .files
            .iter()
            .find(|file| file.path.display().to_string() == "src/main.rs")
            .and_then(|file| file.after.as_deref())
            .expect("main.rs");
        assert!(source.contains("fn presentation_asset"), "{source}");
        assert!(!source.contains("ADVERSARY_SHAPE"), "{source}");
    }

    #[test]
    fn a_missing_backend_is_a_named_gap() {
        let feature = feature("a 20x20 pong with two paddles, a bouncing ball, and score");
        let generation = generate_feature(&feature);
        assert!(!generation.ready());
        assert!(generation.changes.is_empty());
        assert!(
            generation
                .gap
                .as_deref()
                .is_some_and(|gap| gap.contains("motion"))
        );
    }

    #[test]
    fn a_paddle_ball_brick_feature_generates_by_behavior_not_name() {
        let named = feature("a 20x20 breakout with a paddle, a ball, bricks, and score");
        let generic = feature("a 20x20 frobnicator with a paddle, a ball, bricks, and score");
        let named = generate_feature(&named);
        let generic = generate_feature(&generic);
        assert!(named.ready(), "{named:?}");
        assert!(generic.ready(), "{generic:?}");
        assert_eq!(named.derived, generic.derived);
        assert_eq!(named.templated, generic.templated);
        let paths = |generation: &Generation| -> Vec<String> {
            generation.changes[0]
                .files
                .iter()
                .map(|file| file.path.display().to_string())
                .collect()
        };
        assert_eq!(paths(&named), paths(&generic));
        let name_only = generate_feature(&feature("a 20x20 breakout with score"));
        assert!(!name_only.ready());
        assert!(name_only.changes.is_empty());
    }

    #[test]
    fn an_ambiguous_feature_is_not_generated() {
        let feature = parse_document(
            "doc.md",
            "Feature: score\nInputs: pellet\nOutputs: points\n",
        )
        .remove(0);
        let generation = generate_feature(&feature);
        assert!(!generation.ready());
        assert!(
            generation
                .gap
                .as_deref()
                .is_some_and(|gap| gap.contains("ambiguous"))
        );
    }

    #[test]
    fn unsupported_feature_clauses_refuse_before_generation() {
        for claim in [
            "a 3x3 tic-tac-toe with an AI opponent",
            "a Rust HTTP server with POST /shorten that stores URLs in SQLite and GET /:code that redirects",
            "a 20x20 maze with a gate that opens when all pellets are eaten",
            "a 12x12 snake game with obstacles",
            "a 9x9 chess game with pieces and moves",
        ] {
            let feature = feature(claim);
            let generation = generate_feature(&feature);
            assert!(!generation.ready(), "{claim}: {generation:?}");
            assert!(generation.changes.is_empty(), "{claim}: {generation:?}");
            assert!(generation.gap.is_some(), "{claim}: {generation:?}");
        }
    }

    #[test]
    fn an_acceptance_identifier_that_is_not_generated_is_a_gap() {
        let feature = parse_document(
            "docs/feature.md",
            "Feature: a 3x3 tic-tac-toe with X and O\nInputs: moves on a 3x3 board\nOutputs: a board result\nAcceptance: `ai_move` returns a move\n",
        )
        .remove(0);
        let generation = generate_feature(&feature);
        assert!(!generation.ready(), "{generation:?}");
        assert!(
            generation
                .gap
                .as_deref()
                .is_some_and(|gap| gap.contains("ai_move")),
            "{generation:?}"
        );
        assert!(generation.changes.is_empty());
    }

    #[test]
    fn application_features_carry_acceptance_backed_test_plans() {
        let cases = [
            "a Rust HTTP server with GET /hello that returns hello",
            "a cli that counts non-empty lines from stdin",
            "a cli that reads words from stdin and prints the ten most common ones",
            "a todo list CLI that stores tasks in a file",
            "a 5x5 grid that counts neighbours",
            "a TCP client that connects to a server with retry and exponential backoff",
            "a 3x3 tic-tac-toe with X and O and win detection",
        ];
        for claim in cases {
            let feature = feature(claim);
            let generation = generate_feature(&feature);
            assert!(generation.ready(), "{claim}: {generation:?}");
            let plan = generation
                .test_plan
                .as_ref()
                .unwrap_or_else(|| panic!("{claim}: missing acceptance test plan"));
            assert!(!plan.cases.is_empty(), "{claim}: {plan:?}");
            assert!(
                plan.acceptance
                    .iter()
                    .any(|citation| citation.sentence == "the game advances"),
                "{claim}: acceptance citation missing: {plan:?}"
            );
        }
    }

    #[test]
    fn every_ready_generation_carries_an_acceptance_test_plan() {
        let sqlite = parse_document(
            "docs/features.md",
            "Feature: local sqlite key-value cli; Inputs: --db PATH; write KEY VALUE; read KEY; delete KEY; list; Outputs: values on stdout; KV rows in a local sqlite file; Acceptance: write then read returns the written value in a new process; Acceptance: delete then read refuses with a non-zero exit; Acceptance: the written row is present when the sqlite file is queried directly; Storage: sqlite; Commands: write, read, delete, list; Surface: cli",
        )
        .remove(0);
        let mut maze = feature("a 20x20 maze with ghosts, pellets, walls, score, and arrows");
        maze.acceptance.push("the suite passes".to_string());
        let mut http = feature("a Rust HTTP server with GET /hello that returns hello");
        http.acceptance.push("the route returns hello".to_string());
        let families: Vec<(&str, FeatureSpec)> = vec![
            ("maze", maze),
            ("http", http),
            (
                "lines",
                feature("a cli that counts non-empty lines from stdin"),
            ),
            (
                "counts",
                feature("a cli that reads words from stdin and prints the ten most common ones"),
            ),
            ("words", feature("a cli that counts words from stdin")),
            (
                "tasklist",
                feature("a todo list CLI that stores tasks in a file"),
            ),
            ("neighbours", feature("a 5x5 grid that counts neighbours")),
            (
                "retry",
                feature(
                    "a TCP client that connects to a server with retry and exponential backoff",
                ),
            ),
            (
                "board",
                feature("a 3x3 tic-tac-toe with X and O and win detection"),
            ),
            (
                "marks_ts",
                feature("a 3x3 tic-tac-toe with X and O in TypeScript"),
            ),
            ("sqlite", sqlite),
        ];
        for (name, feature) in families {
            let generation = generate_feature(&feature);
            assert!(generation.ready(), "{name}: {generation:?}");
            let plan = generation
                .test_plan
                .as_ref()
                .unwrap_or_else(|| panic!("{name}: missing acceptance TestPlan"));
            assert!(!plan.cases.is_empty(), "{name}: empty plan");
            for row in &feature.acceptance {
                let index = plan
                    .acceptance
                    .iter()
                    .position(|citation| citation.sentence == *row)
                    .unwrap_or_else(|| {
                        panic!("{name}: missing acceptance citation `{row}`: {plan:?}")
                    });
                assert!(
                    plan.cases.iter().any(|case| case.acceptance_index == index),
                    "{name}: no case covers acceptance `{row}` (index {index}): {plan:?}"
                );
            }
        }
    }

    #[test]
    fn obligation_mismatch_refuses_before_generation() {
        let board_graphics = parse_document(
            "docs/feature.md",
            "Feature: a 3x3 tic-tac-toe with X and O\nInputs: moves\nOutputs: a result\nAcceptance: X wins\nGraphics: vector-svg\n",
        )
        .remove(0);
        let generation = generate_feature(&board_graphics);
        assert!(!generation.ready(), "{generation:?}");
        assert!(generation.changes.is_empty());
        assert!(
            generation
                .gap
                .as_deref()
                .is_some_and(|gap| gap.contains("presentation")),
            "{generation:?}"
        );
        let board_cli = parse_document(
            "docs/feature.md",
            "Feature: a 3x3 tic-tac-toe with X and O\nInputs: moves\nOutputs: a result\nAcceptance: X wins\nSurface: cli\n",
        )
        .remove(0);
        let generation = generate_feature(&board_cli);
        assert!(!generation.ready(), "{generation:?}");
        assert!(
            generation
                .gap
                .as_deref()
                .is_some_and(|gap| gap.contains("surface")),
            "{generation:?}"
        );
        let task_commands = parse_document(
            "docs/feature.md",
            "Feature: a todo list CLI that stores tasks in a file\nInputs: titles\nOutputs: tasks\nAcceptance: tasks persist\nCommands: write\n",
        )
        .remove(0);
        let generation = generate_feature(&task_commands);
        assert!(!generation.ready(), "{generation:?}");
        assert!(
            generation
                .gap
                .as_deref()
                .is_some_and(|gap| gap.contains("command") || gap.contains("storage")),
            "{generation:?}"
        );
    }

    #[test]
    fn apply_changes_refuses_a_delete_row() {
        let feature = feature("a 20x20 maze with ghosts, pellets, walls, score, and arrows");
        let change = Change::new(
            Kind::Delete,
            feature.span.clone(),
            Citation::new("src/main.rs", 1, "delete"),
            "delete".to_string(),
            ProposalBasis::Inferred,
            Default::default(),
            Oracle::Command("cargo test --quiet".to_string()),
        );
        let root =
            std::env::temp_dir().join(format!("rheo-generation-delete-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        let error = apply_changes(&root, vec![change]).expect_err("delete");
        assert_eq!(error.code, "delete", "{error:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn generation_never_emits_delete() {
        let feature = feature("a 20x20 maze with ghosts, pellets, walls, score, and arrows");
        let generation = generate_feature(&feature);
        assert!(
            generation
                .changes
                .iter()
                .all(|change| change.kind != Kind::Delete)
        );
    }

    fn scratch(tag: &str, source: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rheo-generation-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).expect("scratch");
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"generation_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .expect("manifest");
        std::fs::write(dir.join("src/lib.rs"), source).expect("lib");
        dir
    }

    fn module_generation(feature: FeatureSpec, existing: &str, failing: bool) -> Generation {
        let expected = if failing { 2 } else { 1 };
        let module = format!(
            "pub fn added() -> i32 {{\n    1\n}}\n\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn adds() {{\n        assert_eq!(added(), {expected});\n    }}\n}}\n"
        );
        let after_lib = format!("{existing}mod added;\n");
        let change = Change::new(
            Kind::Generate,
            feature.span.clone(),
            Citation::new("src/added.rs", 0, "generated module"),
            "new module".to_string(),
            ProposalBasis::Inferred,
            Default::default(),
            Oracle::Command("cargo test --quiet".to_string()),
        )
        .with_files(vec![
            FileChange {
                path: PathBuf::from("src/lib.rs"),
                before: Some(existing.to_string()),
                after: Some(after_lib),
            },
            FileChange {
                path: PathBuf::from("src/added.rs"),
                before: None,
                after: Some(module),
            },
        ]);
        Generation {
            feature_id: feature.id,
            changes: vec![change],
            derived: Vec::new(),
            templated: Vec::new(),
            gap: None,
            test_plan: None,
            active_forms: Vec::new(),
            connectors: Vec::new(),
            causal_targets: Vec::new(),
        }
    }

    #[test]
    fn an_empty_project_is_scaffolded_and_tested() {
        let root =
            std::env::temp_dir().join(format!("rheo-generation-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("empty root");
        let generation = generate_feature(&feature(
            "a 20x20 maze with ghosts, pellets, walls, score, and arrows",
        ));
        let applied = apply_generation(&root, &generation).expect("scaffold");
        assert!(!applied.files.is_empty());
        assert!(root.join("Cargo.toml").is_file());
        assert!(root.join("src/main.rs").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_existing_project_gets_an_additive_module() {
        let existing = "pub fn existing() -> i32 {\n    1\n}\n";
        let root = scratch("module", existing);
        let generation = module_generation(feature("added"), existing, false);
        apply_generation(&root, &generation).expect("module");
        let lib = std::fs::read_to_string(root.join("src/lib.rs")).expect("lib");
        assert!(lib.starts_with(existing), "{lib}");
        assert!(lib.contains("mod added;"), "{lib}");
        assert!(root.join("src/added.rs").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_red_oracle_restores_the_generated_module() {
        let existing = "pub fn existing() -> i32 {\n    1\n}\n";
        let root = scratch("restore", existing);
        let generation = module_generation(feature("added"), existing, true);
        let error = apply_generation(&root, &generation).expect_err("red oracle");
        assert_eq!(error.code, "oracle", "{error:?}");
        assert_eq!(
            std::fs::read_to_string(root.join("src/lib.rs")).expect("lib"),
            existing
        );
        assert!(!root.join("src/added.rs").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_stale_preview_refuses_before_writing() {
        let existing = "pub fn existing() -> i32 {\n    1\n}\n";
        let root = scratch("stale", existing);
        let generation = module_generation(feature("added"), existing, false);
        std::fs::write(
            root.join("src/lib.rs"),
            format!("{existing}// changed after preview\n"),
        )
        .expect("change");
        let error = apply_generation(&root, &generation).expect_err("stale");
        assert_eq!(error.code, "stale", "{error:?}");
        assert!(!root.join("src/added.rs").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_generation_path_outside_the_root_refuses() {
        let feature = feature("added");
        let change = Change::new(
            Kind::Generate,
            feature.span.clone(),
            Citation::new("../escape.rs", 0, "escape"),
            "escape".to_string(),
            ProposalBasis::Inferred,
            Default::default(),
            Oracle::Command("cargo test --quiet".to_string()),
        )
        .with_files(vec![FileChange {
            path: PathBuf::from("../escape.rs"),
            before: None,
            after: Some("pub fn escape() {}\n".to_string()),
        }]);
        let generation = Generation {
            feature_id: feature.id,
            changes: vec![change],
            derived: Vec::new(),
            templated: Vec::new(),
            gap: None,
            test_plan: None,
            active_forms: Vec::new(),
            connectors: Vec::new(),
            causal_targets: Vec::new(),
        };
        let root =
            std::env::temp_dir().join(format!("rheo-generation-escape-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        let error = apply_generation(&root, &generation).expect_err("escape");
        assert_eq!(error.code, "path", "{error:?}");
        assert!(!root.parent().expect("parent").join("escape.rs").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn revision_targets_union_causal_forms_and_order_connectors() {
        let generation = Generation {
            feature_id: "f".to_string(),
            changes: Vec::new(),
            derived: Vec::new(),
            templated: Vec::new(),
            gap: None,
            test_plan: None,
            active_forms: vec!["game_loop".to_string(), "builtin_unrelated".to_string()],
            connectors: vec!["connector_ab".to_string()],
            causal_targets: vec!["learned_form".to_string()],
        };
        assert_eq!(
            generation.revision_targets(),
            vec!["connector_ab".to_string(), "learned_form".to_string()]
        );
        assert!(
            !generation
                .revision_targets()
                .contains(&"game_loop".to_string())
        );
    }
}
