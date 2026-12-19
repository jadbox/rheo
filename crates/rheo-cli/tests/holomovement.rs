//! End-to-end user flow for the holomovement polish checklist (P1–P8).

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn run(args: &[&str], envs: &[(&str, &Path)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rheo"));
    command.args(args);
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("rheo runs")
}

fn json(output: &Output) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.trim()).unwrap_or_else(|error| {
        panic!(
            "not json ({error}): {stdout} / {}",
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rheo-holomovement-cli-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

const SEED: &str = "AlgebraicStructure requires a carrier that is a vector space.\nAlgebraicStructure requires a quadratic form.\n";
const CLIFFORD: &str = "Clifford algebra is an algebraic structure.\nClifford algebra has a carrier that is a vector space.\nClifford algebra has a quadratic form.\nRule: structured(?x) :- kind(?x, algebraic_structure), has_component(?x, ?c).\nproduct(v, v) = q(v)\n";

#[test]
fn holomovement_end_to_end_user_flow() {
    let root = scratch("e2e");
    let sources = root.join("sources");
    let models = root.join("models");
    let library = root.join("library");
    let ledger_dir = root.join("ledger");
    let text = root.join("text");
    fs::create_dir_all(&sources).unwrap();
    fs::create_dir_all(&models).unwrap();
    fs::create_dir_all(&library).unwrap();
    fs::write(sources.join("seed.md"), SEED).unwrap();
    fs::write(sources.join("clifford.md"), CLIFFORD).unwrap();
    fs::write(
        models.join("writing-guide.md"),
        "# Writing Shapes\nlicense: CC-BY-4.0\n\n```rheo-form paragraph\nslots: claim: claim required, evidence: span* required\norder: claim -> evidence\ngrounding: claim => finding; span => source-span\nrenderer: paragraph_default\n```\n",
    )
    .unwrap();
    fs::write(
        models.join("structural-model.rheom"),
        serde_json::to_string_pretty(&serde_json::json!({
            "model_id": "structural_e2e",
            "kinetic": [{
                "name": "guarded_modes",
                "positives": [
                    {"role":"adversary","state":"pursue","event":"special","features":{"window":"open"},"next":"evade"},
                    {"role":"adversary","state":"evade","event":"contact","features":{"window":"open"},"next":"return"},
                    {"role":"adversary","state":"evade","event":"contact","features":{"window":"closed"},"next":"pursue"}
                ],
                "negatives": [],
                "sources": ["structural:code"],
                "provenance": ["structural:code#1"]
            }],
            "templates": [{
                "name": "nonempty_line_filter",
                "replaces": "lines_main",
                "params": [],
                "atoms": [{"template": "lines_main", "bindings": {"predicate": {"const": "!line.trim().is_empty()"}}}],
                "sources": ["structural:code"],
                "provenance": ["structural:code#2"]
            }]
        }))
        .unwrap(),
    )
    .unwrap();
    let envs = [
        ("RHEO_MODEL_DIR", models.as_path()),
        ("RHEO_LIBRARY_DIR", library.as_path()),
        ("RHEO_LEDGER_DIR", ledger_dir.as_path()),
        ("RHEO_TEXT_DIR", text.as_path()),
    ];

    let shape_trained = run(
        &[
            "train",
            sources.to_str().unwrap(),
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert!(
        shape_trained.status.success(),
        "{}{}",
        String::from_utf8_lossy(&shape_trained.stdout),
        String::from_utf8_lossy(&shape_trained.stderr)
    );
    let trained = run(
        &[
            "train",
            "domains",
            "--root",
            sources.to_str().unwrap(),
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert!(
        trained.status.success(),
        "{}{}",
        String::from_utf8_lossy(&trained.stdout),
        String::from_utf8_lossy(&trained.stderr)
    );

    // P1: training automatically projects every layer and distinction into the
    // one ledger; a second training run stays verifiable.
    let ledger_after_train = json(&run(
        &[
            "model",
            "ledger",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ));
    let kinds = ledger_after_train["kinds"].as_object().expect("kinds");
    assert!(
        kinds.get("projection").and_then(Value::as_u64).unwrap_or(0) >= 4,
        "{ledger_after_train}"
    );
    assert!(
        kinds
            .get("distinction")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            > 0,
        "{ledger_after_train}"
    );
    let projected_layers: Vec<&str> = ledger_after_train["event_log"]
        .as_array()
        .expect("event log")
        .iter()
        .filter_map(|record| {
            (record["event"]["kind"] == "projection")
                .then(|| record["event"]["model"].as_str())
                .flatten()
        })
        .collect();
    for needed in [
        "form-catalog",
        "order-lattice",
        "higher-orders",
        "form-guide",
        "structural-model",
        "domain-insights",
    ] {
        assert!(
            projected_layers.contains(&needed),
            "missing {needed}: {projected_layers:?}"
        );
    }
    let second_train = run(
        &[
            "train",
            "domains",
            "--root",
            sources.to_str().unwrap(),
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert!(
        second_train.status.success(),
        "{}{}",
        String::from_utf8_lossy(&second_train.stdout),
        String::from_utf8_lossy(&second_train.stderr)
    );
    let verified = json(&run(
        &[
            "model",
            "verify",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ));
    assert!(
        verified["holomovement_digest"]
            .as_str()
            .is_some_and(|d| d.starts_with("holon_")),
        "{verified}"
    );

    // P7 + reconstruction: the movement report publishes clear denominators,
    // and the ledger alone reconstructs the same report after layer files go.
    let before_movement = json(&run(
        &[
            "model",
            "movement",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ));
    assert_eq!(
        before_movement["denominators"]["domains_declared"], 1,
        "{before_movement}"
    );
    assert_eq!(
        before_movement["denominators"]["domains_active"], 1,
        "{before_movement}"
    );
    let declared_laws = before_movement["denominators"]["laws_declared"]
        .as_u64()
        .unwrap();
    assert_eq!(
        before_movement["denominators"]["laws_active"], declared_laws,
        "{before_movement}"
    );
    assert_eq!(
        before_movement["domain_insights"], declared_laws,
        "{before_movement}"
    );
    assert!(declared_laws >= 2, "{before_movement}");
    assert!(
        before_movement["denominator_notes"]["domain_insights"]
            .as_str()
            .is_some_and(|note| note.contains("active") && note.contains("declared")),
        "{before_movement}"
    );
    assert!(
        before_movement["order_digest"]
            .as_str()
            .is_some_and(|digest| digest.starts_with("order_")),
        "{before_movement}"
    );
    assert!(
        before_movement["first_order_connectors"]
            .as_u64()
            .is_some_and(|count| count > 0),
        "{before_movement}"
    );
    assert!(
        before_movement["higher_order_digest"]
            .as_str()
            .is_some_and(|digest| digest.starts_with("higher_")),
        "{before_movement}"
    );
    assert!(before_movement["order_height"].as_u64().is_some());
    assert!(before_movement["higher_orders"].as_u64().is_some());
    assert!(before_movement["higher_order_max_level"].as_u64().is_some());

    let backup = root.join("models-backup");
    fs::create_dir_all(&backup).unwrap();
    let layer_files = [
        "shape-model.rheom",
        "domain-model.rheom",
        "structural-model.rheom",
        "writing-guide.md",
    ];
    for file in layer_files {
        fs::rename(models.join(file), backup.join(file)).unwrap();
    }
    let reconstructed = json(&run(
        &[
            "model",
            "movement",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ));
    assert_eq!(
        reconstructed["movement_digest"], before_movement["movement_digest"],
        "{reconstructed}"
    );
    assert_eq!(
        reconstructed["holomovement_digest"], before_movement["holomovement_digest"],
        "{reconstructed}"
    );
    assert_eq!(
        reconstructed["denominators"]["forms"], before_movement["denominators"]["forms"],
        "{reconstructed}"
    );
    for file in layer_files {
        fs::rename(backup.join(file), models.join(file)).unwrap();
    }

    // P2 + P4: plan JSON exposes full mirror and records one query event.
    let plan = json(&run(
        &[
            "ask",
            "--json",
            "plan a 20x20 maze with ghosts, pellets, score, arrows",
        ],
        &envs,
    ));
    assert_eq!(plan["status"], "ok", "{plan}");
    assert!(
        !plan["plan"]["components"].as_array().unwrap().is_empty(),
        "{plan}"
    );
    assert!(
        plan["participation"]["active"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "{plan}"
    );
    assert!(
        plan["active_information"]["artifacts"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "{plan}"
    );
    assert!(
        plan["mirror_report"]["omissions"]
            .as_array()
            .is_some_and(|o| !o.is_empty()),
        "{plan}"
    );
    assert!(
        plan["mirror_report"]["revision_triggers"]
            .as_array()
            .is_some_and(|t| !t.is_empty()),
        "{plan}"
    );
    let ledger_plan = json(&run(
        &[
            "model",
            "ledger",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ));
    assert!(
        ledger_plan["queries"]
            .as_array()
            .is_some_and(|queries| queries.iter().any(|query| {
                query["query_key"]
                    .as_str()
                    .is_some_and(|key| key.contains("20x20 maze"))
                    && query["active"]
                        .as_array()
                        .is_some_and(|active| !active.is_empty())
            })),
        "{ledger_plan}"
    );
    let plan_query_count = ledger_plan["queries"].as_array().unwrap().len();
    let replayed_plan = run(
        &[
            "ask",
            "--json",
            "plan a 20x20 maze with ghosts, pellets, score, arrows",
        ],
        &envs,
    );
    assert!(replayed_plan.status.success());
    let ledger_plan_replay = json(&run(
        &[
            "model",
            "ledger",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ));
    assert_eq!(
        ledger_plan_replay["queries"].as_array().unwrap().len(),
        plan_query_count,
        "plan replay must append no second query event"
    );

    // P2 + P4: build JSON is one clean document with complete mirror receipt.
    let built_dir = root.join("built-cli");
    let build_prompt = format!(
        "build a cli that counts non-empty lines into {}",
        built_dir.display()
    );
    let build_envs: Vec<(&str, &Path)> = envs.to_vec();
    let built = run(&["ask", "--json", &build_prompt], &build_envs);
    assert!(
        built.status.success(),
        "{}{}",
        String::from_utf8_lossy(&built.stdout),
        String::from_utf8_lossy(&built.stderr)
    );
    let built_json = json(&built);
    assert_eq!(built_json["status"], "ok", "{built_json}");
    assert_eq!(
        built_json["built"],
        built_dir.display().to_string(),
        "{built_json}"
    );
    assert!(
        built_json["mirror_report"]["omissions"]
            .as_array()
            .is_some_and(|o| !o.is_empty()),
        "{built_json}"
    );
    assert!(
        built_json["mirror_report"]["revision_triggers"]
            .as_array()
            .is_some_and(|t| !t.is_empty()),
        "{built_json}"
    );
    assert!(
        built_json["active_information"]["artifacts"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "{built_json}"
    );
    assert!(built_dir.join("tests/run.rs").exists());
    let built_test = fs::read_to_string(built_dir.join("tests/run.rs")).unwrap();
    assert!(built_test.contains("Movement premise:"), "{built_test}");

    // P3: refusal keeps next concise and puts full latent evidence in participation.
    let refusal = run(&["ask", "--json", "--model-only", "what is absent?"], &envs);
    assert!(!refusal.status.success());
    let refusal_json = json(&refusal);
    assert_eq!(refusal_json["status"], "refused", "{refusal_json}");
    let next = refusal_json["next"].as_array().expect("next");
    assert_eq!(next.len(), 1, "{refusal_json}");
    assert!(
        next.iter().all(|step| step
            .as_str()
            .is_some_and(|text| !text.starts_with("activate "))),
        "{refusal_json}"
    );
    assert!(
        refusal_json["participation"]["latent"]
            .as_array()
            .is_some_and(|latent| !latent.is_empty()),
        "{refusal_json}"
    );
    assert!(
        refusal_json["participation"]["event_id"].is_string(),
        "{refusal_json}"
    );
    assert_eq!(
        refusal_json["participation"]["refusal"], "model_unmatched",
        "{refusal_json}"
    );

    // P5: simple enfold verb preserves span, relations, scope, passage and
    // records a distinction; unfold returns the same key.
    let distinction_before = json(&run(
        &[
            "model",
            "ledger",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ))["kinds"]["distinction"]
        .as_u64()
        .unwrap();
    let enfolded = run(
        &[
            "model",
            "enfold",
            "game_loop",
            "--source",
            "book.pdf",
            "--span",
            "p.4",
            "--kind",
            "prose",
            "--text",
            "The loop renders every turn.",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert!(
        enfolded.status.success(),
        "{}{}",
        String::from_utf8_lossy(&enfolded.stdout),
        String::from_utf8_lossy(&enfolded.stderr)
    );
    let enfold_json = json(&enfolded);
    assert!(
        enfold_json["key"]
            .as_str()
            .is_some_and(|key| key.starts_with("form_")),
        "{enfold_json}"
    );
    assert!(
        enfold_json["provenance"]["sources"]
            .as_array()
            .is_some_and(|s| s.iter().any(|v| v == "prose:book.pdf")),
        "{enfold_json}"
    );
    assert!(
        enfold_json["provenance"]["locators"]
            .as_array()
            .is_some_and(|l| l.iter().any(|v| v == "book.pdf#p.4")),
        "{enfold_json}"
    );
    assert!(
        enfold_json["relations"]
            .as_array()
            .is_some_and(|fields| fields.iter().any(|field| field["id"] == "maze")),
        "{enfold_json}"
    );
    assert!(
        !enfold_json["scope"]["falsifier"]
            .as_str()
            .unwrap_or("")
            .is_empty(),
        "{enfold_json}"
    );
    assert!(
        enfold_json["receipt"]["counterexamples"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item
                .as_str()
                .is_some_and(|text| text.contains("The loop renders every turn.")))),
        "{enfold_json}"
    );
    assert!(enfold_json["event_id"].is_string(), "{enfold_json}");
    let distinction_after = json(&run(
        &[
            "model",
            "ledger",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ))["kinds"]["distinction"]
        .as_u64()
        .unwrap();
    assert_eq!(distinction_after, distinction_before + 1);
    let missing_span = run(
        &[
            "model",
            "enfold",
            "game_loop",
            "--source",
            "book.pdf",
            "--text",
            "x",
            "--model-dir",
            models.to_str().unwrap(),
        ],
        &[],
    );
    assert!(!missing_span.status.success());
    assert!(
        String::from_utf8_lossy(&missing_span.stderr).contains("--span"),
        "{}",
        String::from_utf8_lossy(&missing_span.stderr)
    );

    let unfolded = run(
        &[
            "model",
            "unfold",
            "game_loop",
            "--surface",
            "plan",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert!(unfolded.status.success());
    let unfold_json = json(&unfolded);
    assert_eq!(unfold_json["key"], enfold_json["key"], "{unfold_json}");
    assert_eq!(
        unfold_json["re_enfolded_key"], unfold_json["key"],
        "{unfold_json}"
    );

    // P7: retracting a domain changes active denominators while declared
    // counts stay published.
    let domain_model: Value =
        serde_json::from_str(&fs::read_to_string(models.join("domain-model.rheom")).unwrap())
            .unwrap();
    let domain_id = domain_model["domains"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let retracted = run(
        &[
            "model",
            "retract",
            &domain_id,
            "--reason",
            "counterexample",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert!(
        retracted.status.success(),
        "{}{}",
        String::from_utf8_lossy(&retracted.stdout),
        String::from_utf8_lossy(&retracted.stderr)
    );
    let after_retract = json(&run(
        &[
            "model",
            "movement",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ));
    assert_eq!(
        after_retract["denominators"]["domains_declared"], 1,
        "{after_retract}"
    );
    assert_eq!(
        after_retract["denominators"]["domains_active"], 0,
        "{after_retract}"
    );
    assert_eq!(
        after_retract["denominators"]["laws_declared"], declared_laws,
        "{after_retract}"
    );
    assert_eq!(
        after_retract["denominators"]["laws_active"], 0,
        "{after_retract}"
    );
    assert_eq!(after_retract["domain_insights"], 0, "{after_retract}");
    assert!(
        after_retract["retractions"].as_u64().unwrap() >= 1,
        "{after_retract}"
    );

    // P5: feedback verb retracts a catalog form and dependents, updates the
    // snapshot, and replays idempotently; unknown targets refuse by name.
    let forms_before = after_retract["denominators"]["forms"].as_u64().unwrap();
    let feedback = run(
        &[
            "model",
            "feedback",
            "game_loop",
            "--outcome",
            "failed_test",
            "--witness",
            "test:maze_contract",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    assert!(
        feedback.status.success(),
        "{}{}",
        String::from_utf8_lossy(&feedback.stdout),
        String::from_utf8_lossy(&feedback.stderr)
    );
    let feedback_json = json(&feedback);
    let removed: Vec<&str> = feedback_json["removed"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(removed.contains(&"game_loop"), "{feedback_json}");
    assert!(removed.contains(&"maze"), "{feedback_json}");
    assert!(removed.contains(&"collect"), "{feedback_json}");
    assert_eq!(feedback_json["replayed"], false, "{feedback_json}");
    let after_feedback = json(&run(
        &[
            "model",
            "movement",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ));
    assert!(
        after_feedback["denominators"]["forms"].as_u64().unwrap() < forms_before,
        "{after_feedback}"
    );
    let plan_after_feedback = json(&run(
        &[
            "ask",
            "--json",
            "plan a 20x20 maze with ghosts, pellets, score, arrows",
        ],
        &envs,
    ));
    let active_after: Vec<&str> = plan_after_feedback["participation"]["active"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        !active_after.contains(&"game_loop") && !active_after.contains(&"maze"),
        "feedback retraction must update the plan receipt: {plan_after_feedback}"
    );
    let unfold_after_feedback = run(
        &[
            "model",
            "unfold",
            "game_loop",
            "--surface",
            "plan",
            "--model-dir",
            models.to_str().unwrap(),
        ],
        &[],
    );
    assert!(!unfold_after_feedback.status.success());
    let replay = run(
        &[
            "model",
            "feedback",
            "game_loop",
            "--outcome",
            "failed_test",
            "--witness",
            "test:maze_contract",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    );
    let replay_json = json(&replay);
    assert_eq!(replay_json["replayed"], true, "{replay_json}");
    assert_eq!(
        replay_json["removed"], feedback_json["removed"],
        "{replay_json}"
    );
    let ledger_final = json(&run(
        &[
            "model",
            "ledger",
            "--model-dir",
            models.to_str().unwrap(),
            "--json",
        ],
        &[],
    ));
    assert_eq!(
        ledger_final["feedback"].as_array().unwrap().len(),
        1,
        "{ledger_final}"
    );
    let unknown = run(
        &[
            "model",
            "feedback",
            "no_such_form",
            "--outcome",
            "failed_test",
            "--witness",
            "test:none",
            "--model-dir",
            models.to_str().unwrap(),
        ],
        &[],
    );
    assert!(!unknown.status.success());
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("unknown form target"),
        "{}",
        String::from_utf8_lossy(&unknown.stderr)
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn model_connect_reports_found_refusal_and_text() {
    let root = scratch("connect");
    let models = root.join("models");
    fs::create_dir_all(&models).unwrap();
    let model_dir = models.to_str().unwrap();

    let found = run(
        &[
            "model",
            "connect",
            "maze",
            "collect",
            "--model-dir",
            model_dir,
            "--json",
        ],
        &[],
    );
    assert!(
        found.status.success(),
        "{}{}",
        String::from_utf8_lossy(&found.stdout),
        String::from_utf8_lossy(&found.stderr)
    );
    let parsed = json(&found);
    assert_eq!(parsed["schema"], "rheo-connect-report/v1");
    assert_eq!(parsed["status"], "found");
    assert_eq!(parsed["connector"]["tier"], "inferred");
    assert_eq!(parsed["connector"]["members"].as_array().unwrap().len(), 2);
    assert_eq!(
        parsed["connector"]["uncovered"].as_array().unwrap().len(),
        0
    );
    assert_eq!(parsed["active_information"]["causal"], false);
    assert_eq!(parsed["order_height"], 1);
    assert_eq!(parsed["connector"]["body"]["variant"], "core");
    assert_eq!(
        parsed["connector"]["scope_conflicts"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    let causal = run(
        &[
            "model",
            "connect",
            "game_loop",
            "maze",
            "--plan",
            "a 12x12 maze where a player moves with arrow keys and avoids walls",
            "--model-dir",
            model_dir,
            "--json",
        ],
        &[],
    );
    assert!(
        causal.status.success(),
        "{}{}",
        String::from_utf8_lossy(&causal.stdout),
        String::from_utf8_lossy(&causal.stderr)
    );
    let parsed = json(&causal);
    assert_eq!(parsed["status"], "found");
    assert_eq!(parsed["active_information"]["causal"], true);
    assert_eq!(parsed["active_information"]["status"], "causal");
    assert!(
        parsed["active_information"]["changed_artifacts"]
            .as_array()
            .is_some_and(|artifacts| !artifacts.is_empty())
    );

    let answer = run(
        &[
            "model",
            "connect",
            "game_loop",
            "maze",
            "--answer",
            "maze board transition spawn collision role score render running",
            "--model-dir",
            model_dir,
            "--json",
        ],
        &[],
    );
    assert!(
        answer.status.success(),
        "{}{}",
        String::from_utf8_lossy(&answer.stdout),
        String::from_utf8_lossy(&answer.stderr)
    );
    let parsed = json(&answer);
    assert_eq!(parsed["consumer"], "answer");
    assert_eq!(parsed["active_information"]["causal"], true);
    assert_eq!(parsed["active_information"]["status"], "causal");
    assert!(
        parsed["active_information"]["changed_artifacts"]
            .as_array()
            .is_some_and(|artifacts| artifacts.iter().any(|artifact| artifact
                .as_str()
                .is_some_and(|text| text.contains("answer_envelope"))))
    );

    let tested = run(
        &[
            "model",
            "connect",
            "game_loop",
            "maze",
            "--test",
            "a 12x12 maze where a player moves with arrow keys and avoids walls",
            "--model-dir",
            model_dir,
            "--json",
        ],
        &[],
    );
    assert!(
        tested.status.success(),
        "{}{}",
        String::from_utf8_lossy(&tested.stdout),
        String::from_utf8_lossy(&tested.stderr)
    );
    let parsed = json(&tested);
    assert_eq!(parsed["consumer"], "test");
    assert_eq!(parsed["active_information"]["causal"], true);
    assert_eq!(parsed["active_information"]["status"], "causal");
    assert!(
        parsed["active_information"]["changed_artifacts"]
            .as_array()
            .is_some_and(|artifacts| artifacts.iter().any(|artifact| artifact
                .as_str()
                .is_some_and(|text| text.contains("test_report"))))
    );

    let refused = run(
        &[
            "model",
            "connect",
            "game_loop",
            "terminal_render",
            "--model-dir",
            model_dir,
            "--json",
        ],
        &[],
    );
    assert!(refused.status.success());
    let parsed = json(&refused);
    assert_eq!(parsed["status"], "refused");
    assert_eq!(parsed["refusal"]["kind"], "no_common_form");

    let unknown = run(
        &[
            "model",
            "connect",
            "maze",
            "no_such_form",
            "--model-dir",
            model_dir,
        ],
        &[],
    );
    assert!(!unknown.status.success());
    assert!(
        String::from_utf8_lossy(&unknown.stderr).contains("not found"),
        "{}",
        String::from_utf8_lossy(&unknown.stderr)
    );

    let text = run(
        &[
            "model",
            "connect",
            "maze",
            "collect",
            "--model-dir",
            model_dir,
        ],
        &[],
    );
    assert!(text.status.success());
    let stdout = String::from_utf8_lossy(&text.stdout);
    assert!(
        stdout.contains("order ") && stdout.contains("connector "),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ask_answers_cross_ir_questions_with_citations_and_refusals() {
    let root = scratch("ask-cross");
    let models = root.join("models");
    let library = root.join("library");
    let ledger_dir = root.join("ledger");
    let text = root.join("text");
    for dir in [&models, &library, &ledger_dir, &text] {
        fs::create_dir_all(dir).unwrap();
    }
    let body = root.join("body.rs");
    fs::write(
        &body,
        "pub fn t(n: i32) -> f64 {\n    if n > 0 { 2.5 } else { 1.5 }\n}\n",
    )
    .unwrap();
    let envs = [
        ("RHEO_MODEL_DIR", models.as_path()),
        ("RHEO_LIBRARY_DIR", library.as_path()),
        ("RHEO_LEDGER_DIR", ledger_dir.as_path()),
        ("RHEO_TEXT_DIR", text.as_path()),
    ];
    let body_text = body.display().to_string();
    let question =
        "does `t` returns `2.5` when `n > 0`; otherwise `1.5`. share a form with this body?";
    let cited = run(&["ask", &body_text, question], &envs);
    assert!(
        cited.status.success(),
        "{}{}",
        String::from_utf8_lossy(&cited.stdout),
        String::from_utf8_lossy(&cited.stderr)
    );
    let stdout = String::from_utf8_lossy(&cited.stdout);
    assert!(stdout.contains("answer (cross-IR form)"), "{stdout}");
    assert!(stdout.contains("body.rs:t"), "{stdout}");
    assert!(stdout.contains("line 1"), "{stdout}");
    assert!(stdout.contains("`t` returns"), "{stdout}");
    assert!(stdout.contains("common atoms:"), "{stdout}");

    let as_json = run(&["ask", &body_text, question, "--json"], &envs);
    assert!(as_json.status.success());
    let parsed = json(&as_json);
    assert_eq!(parsed["reason_code"], "order_answered", "{parsed}");

    let unparsed = run(
        &[
            "ask",
            &body_text,
            "does the quick brown fox share a form with this body?",
            "--json",
        ],
        &envs,
    );
    assert!(!unparsed.status.success());
    assert_eq!(json(&unparsed)["reason_code"], "unparsed_prose_claim");

    let missing = run(
        &[
            "ask",
            "does `t` returns `2.5` when `n > 0`; otherwise `1.5`. share a form with this body?",
            "--json",
        ],
        &envs,
    );
    assert!(!missing.status.success());
    assert_eq!(json(&missing)["reason_code"], "missing_code_body");

    let unknown_function = run(
        &[
            "ask",
            &format!("{body_text}:missing"),
            "does `t` returns `2.5` when `n > 0`; otherwise `1.5`. share a form with this body?",
            "--json",
        ],
        &envs,
    );
    assert!(!unknown_function.status.success());
    assert_eq!(json(&unknown_function)["reason_code"], "unknown_function");

    let unknown_file = run(
        &[
            "ask",
            &format!(
                "does `t` returns `2.5` when `n > 0`; otherwise `1.5`. share a form with {}?",
                root.join("missing.rs").display()
            ),
            "--json",
        ],
        &envs,
    );
    assert!(!unknown_file.status.success());
    assert_eq!(json(&unknown_file)["reason_code"], "unknown_code_body");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn ask_answers_order_questions_without_form_ids() {
    let root = scratch("ask-order");
    let models = root.join("models");
    let library = root.join("library");
    let ledger_dir = root.join("ledger");
    let text = root.join("text");
    for dir in [&models, &library, &ledger_dir, &text] {
        fs::create_dir_all(dir).unwrap();
    }
    let envs = [
        ("RHEO_MODEL_DIR", models.as_path()),
        ("RHEO_LIBRARY_DIR", library.as_path()),
        ("RHEO_LEDGER_DIR", ledger_dir.as_path()),
        ("RHEO_TEXT_DIR", text.as_path()),
    ];

    let cited = run(&["ask", "what do maze and collect have in common?"], &envs);
    assert!(
        cited.status.success(),
        "{}{}",
        String::from_utf8_lossy(&cited.stdout),
        String::from_utf8_lossy(&cited.stderr)
    );
    let stdout = String::from_utf8_lossy(&cited.stdout);
    assert!(stdout.contains("answer (common form)"), "{stdout}");
    assert!(stdout.contains("connector "), "{stdout}");
    assert!(stdout.contains("parent maze"), "{stdout}");
    assert!(stdout.contains("parent collect"), "{stdout}");

    let relation = run(&["ask", "how are game loop and collect related?"], &envs);
    assert!(relation.status.success());
    let stdout = String::from_utf8_lossy(&relation.stdout);
    assert!(stdout.contains("answer (relation)"), "{stdout}");

    let as_json = run(
        &["ask", "what do maze and collect have in common?", "--json"],
        &envs,
    );
    assert!(
        as_json.status.success(),
        "{}{}",
        String::from_utf8_lossy(&as_json.stdout),
        String::from_utf8_lossy(&as_json.stderr)
    );
    let parsed = json(&as_json);
    assert_eq!(parsed["reason_code"], "order_answered", "{parsed}");

    let unknown = run(&["ask", "what connects maze and no_such_form?"], &envs);
    assert!(!unknown.status.success());
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&unknown.stdout),
        String::from_utf8_lossy(&unknown.stderr)
    );
    assert!(output.contains("no_such_form"), "{output}");
    assert!(output.contains("known forms include"), "{output}");
    let _ = fs::remove_dir_all(&root);
}
