//! G1–G4: non-game application plans, generic stage demand, causal receipts,
//! and obligation-driven refusals.

use rheo_code::assemble::{
    GeneratedProgram, assemble, assemble_board_with_learned, assemble_counts,
    assemble_counts_from_plan, assemble_http, assemble_http_with_learned, assemble_lines,
    assemble_marks_ts, assemble_neighbour_count, assemble_neighbour_count_with_learned,
    assemble_retry, assemble_retry_with_learned, assemble_task_list, assemble_word_count,
    learned_code_receipt, plan_board_request, plan_counts, plan_http, plan_lines, plan_retry,
};
use rheo_code::feature_spec::parse_prompt;
use rheo_code::generator::generate_feature_with_learned;
use rheo_reason::canonical::fnv1a64;
use rheo_reason::kinetic::{GuardedExample, induce_guarded};
use rheo_reason::learned::{LearnedContext, LearnedForm, LearnedKinetic, LearnedSpatial};
use rheo_reason::program_plan::{PlanSurface, apply_learned, plan_program};
use rheo_reason::spatial::{Axis, Lattice, SpatialAtom, SpatialComposition};
use rheo_reason::template::{LearnedTemplate, LearnedTemplateAtom, TemplateBinding};

fn learned_template(
    name: &str,
    replaces: &str,
    atom: &str,
    bindings: &[(&str, &str)],
) -> LearnedTemplate {
    LearnedTemplate {
        name: name.to_string(),
        replaces: Some(replaces.to_string()),
        params: Vec::new(),
        atoms: vec![LearnedTemplateAtom {
            template: atom.to_string(),
            bindings: bindings
                .iter()
                .map(|(key, value)| {
                    (
                        (*key).to_string(),
                        TemplateBinding::Const((*value).to_string()),
                    )
                })
                .collect(),
        }],
        sources: vec!["digest:test".to_string()],
        provenance: vec!["digest:test#1".to_string()],
    }
}

fn learned_form(
    scheme: &str,
    name: &str,
    constraints: &[&str],
    phases: &[&str],
    tokens: &[&str],
) -> LearnedForm {
    LearnedForm {
        scheme: scheme.to_string(),
        name: name.to_string(),
        constraints: constraints.iter().map(|item| (*item).to_string()).collect(),
        slots: vec!["state".to_string(), "input".to_string()],
        phases: phases.iter().map(|item| (*item).to_string()).collect(),
        tokens: tokens.iter().map(|item| (*item).to_string()).collect(),
        expression: String::new(),
        sources: vec!["library:books/cli.pdf".to_string()],
        provenance: vec!["library:books/cli.pdf:1".to_string()],
    }
}

fn sqlite_feature() -> rheo_code::feature_spec::FeatureSpec {
    parse_prompt(
        "Feature: local sqlite key-value cli; Inputs: --db PATH; write KEY VALUE; read KEY; delete KEY; list; Outputs: values on stdout; KV rows in a local sqlite file; Acceptance: write then read returns the written value in a new process; Acceptance: delete then read refuses with a non-zero exit; Acceptance: the written row is present when the sqlite file is queried directly; Storage: sqlite; Commands: write, read, delete, list; Surface: cli",
    )
}

#[test]
fn non_game_backends_route_through_program_plans() {
    let board = plan_board_request("a 7x6 connect four with gravity and win detection")
        .expect("board plan");
    assert!(matches!(
        board.surface,
        PlanSurface::Board {
            columns: 7,
            rows: 6,
            run: 4,
            gravity: true,
            ..
        }
    ));
    assert!(!board.components.is_empty());

    let lines = plan_lines("a cli that counts non-empty lines from stdin").expect("lines plan");
    assert!(matches!(lines.surface, PlanSurface::Cli(_)));

    let counts =
        plan_counts("a cli that reads words from stdin and prints the ten most common ones")
            .expect("counts plan");
    assert!(matches!(
        counts.surface,
        PlanSurface::Cli(rheo_reason::program_plan::CliSurface::Counts { limit: 10 })
    ));

    let http =
        plan_http("a Rust HTTP server with GET /hello that returns hello").expect("http plan");
    assert!(matches!(http.surface, PlanSurface::Http { .. }));

    let feature = sqlite_feature();
    let storage = rheo_code::sqlite_kv::plan_sqlite_kv(&feature).expect("storage plan");
    assert!(matches!(storage.surface, PlanSurface::Storage { .. }));

    let retry = plan_retry(
        "a program that connects to a TCP server and retries five times with doubling delay",
    )
    .expect("retry plan");
    assert!(matches!(
        retry.surface,
        PlanSurface::Cli(rheo_reason::program_plan::CliSurface::Retry { attempts: 5 })
    ));
}

#[test]
fn learned_templates_change_non_game_code_and_record_causal_witnesses() {
    let request = "a cli that reads words from stdin and prints the ten most common ones";
    let baseline_plan = plan_counts(request).expect("baseline plan");
    let baseline = assemble_counts(request).expect("baseline program");

    let template = learned_template(
        "counts_three",
        "counts_main",
        "counts_main",
        &[("limit", "3")],
    );
    let operation = learned_form("operation", "read_input", &[], &[], &["bind"]);
    let context = LearnedContext {
        model_id: Some("test_model".to_string()),
        templates: vec![template],
        forms: vec![operation],
        ..Default::default()
    };
    let plan = apply_learned(baseline_plan, &context).expect("learned plan");
    assert!(
        plan.learned_templates
            .iter()
            .any(|template| template.name == "counts_three")
    );
    let template_contribution = plan
        .learned
        .iter()
        .find(|item| item.scheme == "template")
        .expect("template contribution");
    let witness = template_contribution
        .witness
        .as_ref()
        .expect("causal template witness");
    assert_eq!(witness.scope, "template");
    assert_ne!(witness.before, witness.after);
    assert!(template_contribution.is_causal());

    let commentary = plan
        .learned
        .iter()
        .find(|item| item.scheme == "operation")
        .expect("operation commentary");
    assert!(!commentary.is_causal());
    assert_eq!(commentary.causal_label(), "commentary");

    let learned = assemble_counts_from_plan(request, &plan).expect("learned program");
    assert!(learned.templated.iter().any(|name| name == "counts_three"));
    assert!(
        learned
            .file("src/main.rs")
            .unwrap()
            .contains("Learned template `counts_three`")
    );
    let baseline_source = baseline.file("src/main.rs").unwrap();
    let learned_source = learned.file("src/main.rs").unwrap();
    let receipt = learned_code_receipt(&plan, learned_source);
    assert_ne!(
        receipt.code_digest,
        format!("{:016x}", fnv1a64(baseline_source.as_bytes()))
    );
    assert!(
        receipt
            .causal
            .iter()
            .any(|item| item.contains("counts_three"))
    );
    assert!(
        receipt
            .commentary
            .iter()
            .any(|item| item.starts_with("operation/"))
    );

    // HTTP and board templates also replace through the same plan mechanism.
    let http_context = LearnedContext {
        model_id: Some("test_model".to_string()),
        templates: vec![learned_template(
            "http_learned",
            "http_main",
            "http_main",
            &[("method", "GET"), ("path", "/learned"), ("body", "learned")],
        )],
        ..Default::default()
    };
    let http = assemble_http_with_learned(
        "a Rust HTTP server with GET /hello that returns hello",
        &http_context,
    )
    .expect("learned http");
    assert!(http.templated.iter().any(|name| name == "http_learned"));
    assert!(http.file("src/main.rs").unwrap().contains("http_learned"));

    let board_context = LearnedContext {
        model_id: Some("test_model".to_string()),
        templates: vec![learned_template(
            "marks_learned",
            "marks_main",
            "marks_main",
            &[("cells", "9")],
        )],
        ..Default::default()
    };
    let board = assemble_board_with_learned(
        "a 3x3 tic tac toe with X and O and win detection",
        &board_context,
    )
    .expect("learned board");
    assert!(board.templated.iter().any(|name| name == "marks_learned"));
    assert!(board.file("src/main.rs").unwrap().contains("marks_learned"));

    let storage_context = LearnedContext {
        model_id: Some("test_model".to_string()),
        templates: vec![learned_template(
            "storage_learned",
            "sqlite_kv_main",
            "sqlite_kv_main",
            &[],
        )],
        ..Default::default()
    };
    let storage_plan = apply_learned(
        rheo_code::sqlite_kv::plan_sqlite_kv(&sqlite_feature()).expect("storage plan"),
        &storage_context,
    )
    .expect("learned storage plan");
    let storage_template = storage_plan
        .learned
        .iter()
        .find(|item| item.scheme == "template")
        .expect("storage template contribution");
    assert!(storage_template.is_causal());
    let (storage, _) =
        rheo_code::sqlite_kv::generate_and_plan_with_learned(&sqlite_feature(), &storage_context)
            .expect("learned storage");
    assert!(
        storage
            .templated
            .iter()
            .any(|name| name == "storage_learned")
    );
    assert!(
        storage
            .file("src/main.rs")
            .unwrap()
            .contains("storage_learned")
    );

    let counts_feature = parse_prompt(
        "Feature: a cli that reads words from stdin and prints the ten most common ones; Inputs: stdin; Outputs: counts; Acceptance: counts words",
    );
    let generated = generate_feature_with_learned(&counts_feature, &context);
    assert!(generated.ready(), "{generated:?}");
    assert!(
        generated
            .changes
            .iter()
            .flat_map(|change| change.files.iter())
            .any(|file| file
                .after
                .as_deref()
                .is_some_and(|source| source.contains("counts_three")))
    );

    let http_feature = parse_prompt(
        "Feature: a Rust HTTP server with GET /hello that returns hello; Inputs: GET /hello; Outputs: hello; Acceptance: route returns hello",
    );
    let generated_http = generate_feature_with_learned(&http_feature, &http_context);
    assert!(generated_http.ready(), "{generated_http:?}");
    assert!(
        generated_http
            .changes
            .iter()
            .flat_map(|change| change.files.iter())
            .any(|file| file
                .after
                .as_deref()
                .is_some_and(|source| source.contains("http_learned")))
    );

    let retry_context = LearnedContext {
        model_id: Some("test_model".to_string()),
        forms: vec![learned_form(
            "operation",
            "retry_operation",
            &[],
            &[],
            &["retry"],
        )],
        ..Default::default()
    };
    let retry = assemble_retry_with_learned(
        "a program that connects to a TCP server and retries five times with doubling delay",
        &retry_context,
    )
    .expect("learned retry");
    assert!(
        retry
            .file("src/main.rs")
            .unwrap()
            .contains("operations(retry)")
    );
}

#[test]
fn generic_construction_forms_match_capability_partial_orders() {
    let context = LearnedContext {
        model_id: Some("stage_model".to_string()),
        forms: vec![
            learned_form(
                "construction",
                "cli_pipeline",
                &["phases_sequential"],
                &["parse", "validate", "persist", "respond"],
                &[],
            ),
            learned_form(
                "construction",
                "stream_pipeline",
                &["phases_sequential"],
                &["ingest", "resolve", "respond"],
                &[],
            ),
        ],
        ..Default::default()
    };
    let storage_plan = apply_learned(
        rheo_code::sqlite_kv::plan_sqlite_kv(&sqlite_feature()).expect("storage plan"),
        &context,
    )
    .expect("storage learned");
    assert!(
        storage_plan
            .learned
            .iter()
            .any(|item| item.scheme == "construction" && item.form == "cli_pipeline")
    );

    let counts_plan = apply_learned(
        plan_counts("a cli that reads words from stdin and prints the ten most common ones")
            .expect("counts plan"),
        &context,
    )
    .expect("counts learned");
    assert!(
        counts_plan
            .learned
            .iter()
            .any(|item| item.scheme == "construction" && item.form == "stream_pipeline")
    );

    let board_context = LearnedContext {
        model_id: Some("stage_model".to_string()),
        forms: vec![learned_form(
            "construction",
            "cli_pipeline",
            &["phases_sequential"],
            &["parse", "validate", "persist", "respond"],
            &[],
        )],
        ..Default::default()
    };
    let board = apply_learned(
        plan_board_request("a 7x6 connect four with gravity and win detection").expect("board"),
        &board_context,
    );
    assert!(board.is_err(), "a persist pipeline must not match a board");
}

#[test]
fn learned_structure_has_layout_and_test_witnesses() {
    let composition = SpatialComposition {
        name: "learned_arena",
        atoms: vec![
            SpatialAtom::ClosedBoundary,
            SpatialAtom::WallLattice(Lattice {
                block_w: 1,
                block_h: 2,
                pitch_x: 5,
                pitch_y: 4,
                offset_x: 2,
                offset_y: 3,
            }),
            SpatialAtom::MirrorAxis(Axis::Vertical),
            SpatialAtom::ConnectedFree,
            SpatialAtom::StartAnchors,
        ],
    };
    let guarded = induce_guarded(
        &[GuardedExample::new(
            "adversary",
            "pursue",
            "special",
            &[("window", "open")],
            "evade",
        )],
        &[],
    )
    .expect("guarded");
    let context = LearnedContext {
        model_id: Some("structure_model".to_string()),
        spatial: vec![LearnedSpatial {
            name: "learned_arena".to_string(),
            composition,
            sources: vec!["structural:test".to_string()],
            provenance: vec!["structural:test#spatial".to_string()],
        }],
        kinetic: vec![LearnedKinetic {
            name: "guarded_modes_test".to_string(),
            kinetic: guarded,
            sources: vec!["structural:test".to_string()],
            provenance: vec!["structural:test#kinetic".to_string()],
        }],
        forms: vec![learned_form("law", "valid", &[], &[], &["valid"])],
        ..Default::default()
    };
    let mut law = context.forms[0].clone();
    law.expression = "valid(?a) :- has_valid_form(?a).".to_string();
    let context = LearnedContext {
        forms: vec![law],
        ..context
    };
    let plan = rheo_reason::program_plan::plan_program_with_learned(
        "a 28x31 maze with power pellets, ghosts, lives, release waves, score, arrows and tunnels",
        &context,
    )
    .expect("learned plan");
    assert!(
        plan.learned
            .iter()
            .any(|item| item.scheme == "spatial" && item.causal_label().starts_with("layout:"))
    );
    assert!(
        plan.learned
            .iter()
            .any(|item| item.scheme == "kinetic" && item.causal_label().starts_with("kinetic:"))
    );
    assert!(
        plan.learned
            .iter()
            .any(|item| item.scheme == "law" && item.causal_label().starts_with("test:"))
    );
}

#[test]
fn walled_movement_without_pickups_builds_and_missing_concepts_refuse_by_name() {
    let plan = plan_program("a 12x12 maze where a player moves with arrow keys and avoids walls")
        .expect("move plan");
    assert!(plan.components.iter().any(|component| {
        matches!(
            component.realization,
            rheo_reason::program_plan::Realization::Template("move_loop")
        )
    }));
    let program = assemble(&plan, "move maze").expect("assemble move surface");
    let source = program.file("src/main.rs").expect("source");
    assert!(
        source.contains("fn move_actor(game: &mut Game)"),
        "{source}"
    );
    assert!(source.contains("MOVE "), "{source}");
    assert!(!source.contains("advance_adversaries"), "{source}");

    for (request, needle) in [
        (
            "a 12x12 maze where enemies follow a path and collect coins",
            "path-following agent law",
        ),
        (
            "a 10x10 grid where a player moves with arrow keys and fires projectiles",
            "projectile law",
        ),
        (
            "a 10x10 grid where a player moves with arrow keys and places towers",
            "resource-placement law",
        ),
    ] {
        let plan = plan_program(request).expect("missing plan");
        let error = assemble(&plan, request).expect_err("missing concept");
        assert!(error.contains(needle), "{request}: {error}");
    }
    let error =
        plan_program("a 12x12 tower defense game with enemies following a path, coins, and waves")
            .expect_err("unsupported domain");
    assert!(
        error.contains("unsupported domain noun: `tower defense`"),
        "{error}"
    );
}

#[test]
fn emitted_program_carries_active_information_graph_and_limited_mirror() {
    let request = "a 20x20 maze with ghosts, pellets, score, arrows";
    let plan = plan_program(request).expect("plan");
    let program = assemble(&plan, request).expect("assemble");
    assert!(!program.participation.active.is_empty());
    assert!(!program.participation.latent.is_empty());
    let graph = program
        .active_information
        .as_ref()
        .expect("active information graph");
    graph.verify().expect("active information contract");
    assert!(!graph.artifacts.is_empty());
    for artifact in &graph.artifacts {
        assert!(
            graph
                .premises
                .iter()
                .any(|premise| premise.id == artifact.premise),
            "artifact {} cites missing premise",
            artifact.id
        );
        assert!(
            artifact
                .witness
                .as_deref()
                .is_some_and(|witness| !witness.is_empty())
        );
    }
    assert!(
        graph
            .premises
            .iter()
            .filter(|premise| premise.causal)
            .all(|premise| graph.edges.iter().any(|(from, to)| {
                from == &premise.id && graph.artifacts.iter().any(|artifact| &artifact.id == to)
            }))
    );

    let mirror = program.mirror_report.as_ref().expect("mirror report");
    assert!(!mirror.omissions.is_empty());
    assert!(!mirror.revision_triggers.is_empty());
    assert!(
        mirror
            .omissions
            .iter()
            .any(|omission| omission.contains("surface `grid` omits"))
    );

    let source = program.file("src/main.rs").expect("main source");
    assert!(source.contains("//! Active information:"), "{source}");
    assert!(source.contains("//! - artifact"), "{source}");
    assert!(source.contains("//! - premise"), "{source}");
    assert!(source.contains("//! Limited mirror:"), "{source}");

    // The generated part digest changes when a causal premise is removed,
    // and a stale receipt refuses verification.
    let mut stripped = graph.clone();
    let removed = stripped
        .premises
        .iter()
        .find(|premise| premise.causal)
        .map(|premise| premise.id.clone())
        .expect("causal premise");
    let before = stripped.digest();
    let before_artifacts = stripped.artifact_digest();
    assert!(stripped.remove_premise(&removed));
    assert_ne!(before, stripped.digest());
    // The emitted artifact digest alone is not the receipt: with the premise
    // gone, the artifact now cites nothing and verification refuses.
    assert_eq!(before_artifacts, stripped.artifact_digest());
    assert!(stripped.verify().is_err());
}

fn assert_surface_receipt(label: &str, program: &GeneratedProgram) {
    let graph = program
        .active_information
        .as_ref()
        .unwrap_or_else(|| panic!("{label}: missing active information graph"));
    graph
        .verify()
        .unwrap_or_else(|error| panic!("{label}: active graph: {error}"));
    assert!(
        !graph.artifacts.is_empty(),
        "{label}: no emitted artifact citation"
    );
    let mirror = program
        .mirror_report
        .as_ref()
        .unwrap_or_else(|| panic!("{label}: missing mirror report"));
    assert!(
        !mirror.omissions.is_empty(),
        "{label}: mirror omitted nothing"
    );
    let code_files: Vec<&(String, String)> = program
        .files
        .iter()
        .filter(|(path, _)| path.ends_with(".rs") || path.ends_with(".ts"))
        .collect();
    assert!(!code_files.is_empty(), "{label}: no code files");
    for (path, source) in &code_files {
        assert!(
            source.contains("Movement premise:") || source.contains("Active information:"),
            "{label}: {path} lacks premise citation:\n{source}"
        );
    }
    for (path, source) in &code_files {
        if path.contains("test") {
            assert!(
                source.contains("Movement premise:"),
                "{label}: test {path} lacks premise citation:\n{source}"
            );
        }
    }
}

#[test]
fn every_surface_assembler_carries_premise_and_mirror_receipts() {
    let cases: Vec<(&str, GeneratedProgram)> = vec![
        (
            "grid",
            assemble(
                &plan_program("a 20x20 maze with ghosts, pellets, score, arrows").expect("grid"),
                "maze",
            )
            .expect("grid program"),
        ),
        (
            "lines",
            assemble_lines("a cli that counts lines from stdin").expect("lines"),
        ),
        (
            "task_list",
            assemble_task_list("a task list cli").expect("tasks"),
        ),
        (
            "word_count",
            assemble_word_count("a cli that counts words from stdin").expect("words"),
        ),
        (
            "counts",
            assemble_counts("a cli that reads words from stdin and prints the ten most common ones")
                .expect("counts"),
        ),
        (
            "board",
            assemble_board_with_learned(
                "a 3x3 tic tac toe with X and O and win detection",
                &LearnedContext::default(),
            )
            .expect("board"),
        ),
        (
            "marks_ts",
            assemble_marks_ts("a 3x3 tic tac toe with X and O in typescript").expect("ts"),
        ),
        (
            "neighbour",
            assemble_neighbour_count("a 5x5 grid that counts neighbours").expect("neighbour"),
        ),
        (
            "http",
            assemble_http("a Rust HTTP server with GET /hello that returns hello").expect("http"),
        ),
        (
            "retry",
            assemble_retry(
                "a program that connects to a TCP server and retries five times with doubling delay",
            )
            .expect("retry"),
        ),
        (
            "storage",
            rheo_code::sqlite_kv::generate_and_plan(&sqlite_feature())
                .expect("storage")
                .0,
        ),
        (
            "construction",
            rheo_code::construction::generate_game_loop(
                &rheo_code::construction::ConstructionPlan {
                    shape_id: "game_loop".to_string(),
                    name: "game_loop".to_string(),
                    slots: std::collections::BTreeMap::new(),
                    constraints: vec![
                        "input_before_logic".to_string(),
                        "logic_before_render".to_string(),
                    ],
                    roles: vec![
                        "state".to_string(),
                        "input".to_string(),
                        "rules".to_string(),
                        "render".to_string(),
                        "running".to_string(),
                    ],
                    surface: "rust:manual_loop".to_string(),
                },
                "game loop",
            )
            .expect("construction"),
        ),
    ];
    for (label, program) in &cases {
        assert_surface_receipt(label, program);
    }
}

#[test]
fn learned_role_laws_do_not_break_template_free_application_plans() {
    let context = LearnedContext {
        model_id: Some("model_law".to_string()),
        forms: vec![LearnedForm {
            expression:
                "provides_role(?x, ?role) :- has_effect(?x, ?effect), effect_role(?effect, ?role)."
                    .to_string(),
            ..learned_form(
                "law",
                "provides_role",
                &[],
                &[],
                &["provides", "role", "has", "effect", "effect", "role"],
            )
        }],
        ..Default::default()
    };
    let retry = assemble_retry_with_learned(
        "a program that connects to a TCP server and retries five times with doubling delay",
        &context,
    )
    .expect("retry with learned context");
    assert!(retry.file("src/main.rs").unwrap().contains("fn retry"));
    let neighbours =
        assemble_neighbour_count_with_learned("a 5x5 grid that counts neighbours", &context)
            .expect("neighbours with learned context");
    assert!(
        neighbours
            .file("src/main.rs")
            .unwrap()
            .contains("fn neighbours")
    );
}
