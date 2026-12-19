//! Compound movement: one typed plan, one exact transaction, one linked
//! outcome chain, replay/stale refusal, and all-or-nothing rollback.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-move-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn seed_models(root: &Path) -> PathBuf {
    let models = PathBuf::from(format!("{}.models", root.display()));
    let _ = fs::remove_dir_all(&models);
    fs::create_dir_all(&models).expect("models");
    rheo_host::ledger::save(&models, &rheo_host::ledger::LearningLedger::default())
        .expect("ledger");
    models
}

fn run(root: &Path, models: &Path, plan: &str, json: bool) -> Output {
    let library = root.join("library");
    let _ = fs::create_dir_all(&library);
    let mut command = Command::new(binary());
    command
        .args(["move", "--root"])
        .arg(root)
        .env("RHEO_MODEL_DIR", models)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", root.join("library-ledger"))
        .env("RHEO_TEXT_DIR", root.join("text"))
        .env("RHEO_READ_BIN", "/bin/true");
    if json {
        command.arg("--json");
    }
    command.arg(plan);
    command.output().expect("rheo move")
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

#[test]
fn compound_answer_write_generate_verify_is_one_transaction_and_one_outcome_chain() {
    let root = scratch("chain");
    let models = seed_models(&root);
    fs::write(root.join("config.json"), "{\"a\":1}\n").expect("config");
    fs::copy(
        workspace_root().join("crates/rheo-code/tests/fixtures/pacman.md"),
        root.join("feature.md"),
    )
    .expect("feature doc");
    let plan = r#"answer "What is 2 + 2?"; write config.json with "{\"a\":2}"; generate feature.md into game; verify "test -f game/src/main.rs""#;
    let output = run(&root, &models, plan, true);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let receipt = json(&output);
    assert_eq!(receipt["status"], "verified", "{receipt}");
    assert_eq!(receipt["replayed"], false, "{receipt}");
    let steps = receipt["steps"].as_array().expect("steps");
    assert_eq!(steps.len(), 4, "{receipt}");
    let kinds: Vec<&str> = steps
        .iter()
        .filter_map(|step| step["kind"].as_str())
        .collect();
    assert_eq!(kinds, vec!["answer", "write", "generate", "verify"]);
    assert!(
        steps
            .iter()
            .all(|step| step["status"] == "verified" && step["outcome_event"].is_string()),
        "{receipt}"
    );
    assert!(
        steps[1]["changed_files"]
            .as_array()
            .is_some_and(|files| files.iter().any(|file| file == "config.json")),
        "{receipt}"
    );
    assert!(
        steps[2]["changed_files"]
            .as_array()
            .is_some_and(|files| files.iter().any(|file| file == "game/src/main.rs")),
        "{receipt}"
    );
    assert_eq!(
        fs::read_to_string(root.join("config.json")).unwrap(),
        "{\"a\":2}"
    );
    assert!(root.join("game/src/main.rs").is_file());
    let receipt_path = root.join(receipt["receipt"].as_str().expect("receipt path"));
    assert!(receipt_path.is_file(), "{}", receipt_path.display());
    assert_eq!(
        serde_json::from_str::<Value>(&fs::read_to_string(&receipt_path).unwrap()).unwrap()["status"],
        "verified"
    );
    assert!(receipt["outcome_event"].is_string(), "{receipt}");

    let ledger = rheo_host::ledger::load(&models).unwrap().unwrap();
    let outcomes = ledger.outcomes();
    assert_eq!(outcomes.len(), 5, "{outcomes:?}");
    let acts: Vec<&str> = outcomes
        .iter()
        .map(|outcome| outcome.act.as_str())
        .collect();
    for needed in ["answer", "document", "generate", "code", "movement"] {
        assert!(acts.contains(&needed), "{acts:?}");
    }
    let composite = outcomes
        .iter()
        .find(|outcome| outcome.act == "movement")
        .expect("composite outcome");
    assert_eq!(composite.status, "verified");
    assert_eq!(
        composite.plan_digest.as_deref(),
        Some(receipt["plan_digest"].as_str().unwrap())
    );
    assert_eq!(composite.steps.len(), 4, "{composite:?}");
    let events_before = ledger.events.len();

    let replay = run(&root, &models, plan, true);
    let replay_stdout = String::from_utf8_lossy(&replay.stdout);
    let replay_stderr = String::from_utf8_lossy(&replay.stderr);
    assert_eq!(
        replay.status.code(),
        Some(0),
        "{replay_stdout}{replay_stderr}"
    );
    let replay = json(&replay);
    assert_eq!(replay["status"], "verified", "{replay}");
    assert_eq!(replay["replayed"], true, "{replay}");
    let ledger_after = rheo_host::ledger::load(&models).unwrap().unwrap();
    assert_eq!(
        ledger_after.events.len(),
        events_before,
        "replay must append no event"
    );

    fs::write(root.join("config.json"), "{\"a\":9}\n").expect("external edit");
    let stale = run(&root, &models, plan, true);
    let stale_stdout = String::from_utf8_lossy(&stale.stdout);
    let stale_stderr = String::from_utf8_lossy(&stale.stderr);
    assert_eq!(stale.status.code(), Some(1), "{stale_stdout}{stale_stderr}");
    let stale = json(&stale);
    assert_eq!(stale["status"], "refused", "{stale}");
    assert!(
        stale["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("stale_plan")),
        "{stale}"
    );
    assert_eq!(
        fs::read_to_string(root.join("config.json")).unwrap(),
        "{\"a\":9}\n"
    );
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&models);
}

#[test]
fn a_late_failure_restores_every_earlier_mutation_and_records_restored_outcomes() {
    let root = scratch("rollback");
    let models = seed_models(&root);
    fs::write(root.join("config.json"), "{\"a\":1}\n").expect("config");
    let plan =
        r#"write config.json with "{\"a\":2}"; write config.json with "{\"a\":3}"; verify "false""#;
    let output = run(&root, &models, plan, true);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    let receipt = json(&output);
    assert_eq!(receipt["status"], "restored", "{receipt}");
    assert_eq!(
        receipt["snapshot_before"], receipt["snapshot_after"],
        "rollback restores the exact source snapshot: {receipt}"
    );
    let steps = receipt["steps"].as_array().expect("steps");
    assert_eq!(steps[0]["status"], "restored", "{receipt}");
    assert_eq!(steps[1]["status"], "restored", "{receipt}");
    assert_eq!(steps[2]["status"], "refused", "{receipt}");
    assert_eq!(
        fs::read_to_string(root.join("config.json")).unwrap(),
        "{\"a\":1}\n"
    );
    assert!(
        !root.join(".rheo/movements").exists(),
        "a restored transaction does not publish an applied receipt"
    );
    let ledger = rheo_host::ledger::load(&models).unwrap().unwrap();
    let outcomes = ledger.outcomes();
    assert!(
        outcomes
            .iter()
            .any(|outcome| outcome.act == "movement" && outcome.status == "restored"),
        "{outcomes:?}"
    );
    assert!(
        outcomes
            .iter()
            .filter(|outcome| outcome.act == "document")
            .all(|outcome| outcome.status == "restored"),
        "{outcomes:?}"
    );
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&models);
}

#[test]
fn fix_step_repairs_the_reproduction_and_verifies_the_tree() {
    if !Command::new("gopls")
        .arg("version")
        .output()
        .is_ok_and(|output| output.status.success())
    {
        eprintln!("skip: gopls unavailable");
        return;
    }
    let root = scratch("fix");
    let models = seed_models(&root);
    fs::write(
        root.join("go.mod"),
        "module example.com/movefix\n\ngo 1.20\n",
    )
    .expect("go.mod");
    fs::write(
        root.join("main.go"),
        "package main\n\nimport \"net/http\"\n\nfunc handler(w http.ResponseWriter, r *http.Request) {\n\tfmt.Println(\"hello\")\n\tw.Write([]byte(\"ok\"))\n}\n\nfunc main() {\n\thttp.HandleFunc(\"/\", handler)\n\thttp.ListenAndServe(\":0\", nil)\n}\n",
    )
    .expect("main.go");
    let output = run(
        &root,
        &models,
        r#"fix "go build ./..."; verify "go build ./...""#,
        true,
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let receipt = json(&output);
    assert_eq!(receipt["status"], "verified", "{receipt}");
    assert_eq!(receipt["steps"][0]["kind"], "fix", "{receipt}");
    assert_eq!(receipt["steps"][0]["status"], "verified", "{receipt}");
    assert_eq!(receipt["steps"][1]["kind"], "verify", "{receipt}");
    assert!(
        fs::read_to_string(root.join("main.go"))
            .expect("main.go")
            .contains("\"fmt\""),
        "the fix edit is in the tree"
    );
    let ledger = rheo_host::ledger::load(&models).unwrap().unwrap();
    let outcomes = ledger.outcomes();
    assert!(
        outcomes
            .iter()
            .any(|outcome| outcome.act == "fix" && outcome.status == "verified"),
        "{outcomes:?}"
    );
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&models);
}

#[test]
fn generate_step_accepts_a_bare_feature_sentence_into_a_new_directory() {
    let root = scratch("generate-feature");
    let models = seed_models(&root);
    let plan = r#"generate "a 20x20 maze with ghosts, pellets, walls, score, and arrows" into game; verify "test -f game/src/main.rs""#;
    let output = run(&root, &models, plan, true);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    let receipt = json(&output);
    assert_eq!(receipt["status"], "verified", "{receipt}");
    assert_eq!(receipt["steps"][0]["kind"], "generate", "{receipt}");
    assert!(
        root.join("game/src/main.rs").is_file(),
        "bare feature sentence generates into the target directory"
    );
    assert!(
        receipt["steps"][0]["changed_files"]
            .as_array()
            .is_some_and(|files| files.iter().any(|file| file == "game/src/main.rs")),
        "{receipt}"
    );
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&models);
}

#[test]
fn sequential_prose_writes_roll_back_exactly_on_a_late_failure() {
    let root = scratch("prose-rollback");
    let models = seed_models(&root);
    fs::write(root.join("notes.txt"), "base\n").expect("notes");
    let plan =
        r#"write notes.txt with "changed\n"; write nested/new.txt with "new\n"; verify "false""#;
    let output = run(&root, &models, plan, true);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    let receipt = json(&output);
    assert_eq!(receipt["status"], "restored", "{receipt}");
    assert_eq!(
        receipt["steps"][0]["status"], "restored",
        "first write restored: {receipt}"
    );
    assert_eq!(
        receipt["steps"][1]["status"], "restored",
        "second write restored: {receipt}"
    );
    assert_eq!(
        fs::read_to_string(root.join("notes.txt")).unwrap(),
        "base\n"
    );
    assert!(!root.join("nested/new.txt").exists());
    assert!(!root.join("nested").exists());
    assert!(!root.join(".rheo").exists());
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&models);
}

#[test]
fn an_unparsed_clause_refuses_before_any_write_or_receipt() {
    let root = scratch("refuse");
    let models = seed_models(&root);
    fs::write(root.join("config.json"), "{\"a\":1}\n").expect("config");
    let plan = r#"write config.json with "{\"a\":2}"; launch rocket"#;
    let output = run(&root, &models, plan, true);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{stdout}{stderr}");
    assert!(stderr.contains("unknown step"), "{stderr}");
    assert_eq!(
        fs::read_to_string(root.join("config.json")).unwrap(),
        "{\"a\":1}\n"
    );
    assert!(!root.join(".rheo/movements").exists());
    assert!(
        rheo_host::ledger::load(&models)
            .unwrap()
            .unwrap()
            .outcomes()
            .is_empty()
    );
    let _ = fs::remove_dir_all(&root);
    let _ = fs::remove_dir_all(&models);
}
