//! Task 8: `rheo generate <document|prompt>` previews cited codegen rows and
//! writes only through the `ChangeSet` gate. Ambiguous prompts clarify; no
//! input refuses; existing targets are never overwritten.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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

fn pacman_document() -> PathBuf {
    workspace_root().join("crates/rheo-code/tests/fixtures/pacman.md")
}

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rheo-generate-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("scratch root");
    root
}

fn run(root: &Path, args: &[&str]) -> std::process::Output {
    Command::new(binary())
        .args(args)
        .arg("--root")
        .arg(root)
        .output()
        .expect("rheo generate")
}

fn json(output: &std::process::Output) -> Value {
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("not json ({error}): {stdout}"))
}

#[test]
fn generate_previews_the_pacman_document_without_writing() {
    let root = scratch("preview");
    let document = pacman_document();
    let output = run(
        &root,
        &[
            "generate",
            document.to_str().expect("document path"),
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = json(&output);
    assert_eq!(value["status"], "preview", "{value}");
    assert_eq!(value["counts"]["features"], 8, "{value}");
    assert_eq!(value["counts"]["defined"], 8, "{value}");
    assert_eq!(
        value["changes"].as_array().expect("changes").len(),
        1,
        "{value}"
    );
    let change = &value["changes"][0];
    assert_eq!(change["kind"], "generate", "{value}");
    assert!(
        change["spec"]["file"]
            .as_str()
            .is_some_and(|file| file.ends_with("pacman.md")),
        "{value}"
    );
    assert_eq!(change["spec"]["line"], 7, "{value}");
    assert_eq!(
        change["spec"]["sentence"], "a 20x20 maze with ghosts, pellets, walls, score, and arrows",
        "{value}"
    );
    assert_eq!(change["oracle_command"], "cargo test --quiet", "{value}");
    assert!(
        change["oracle"]
            .as_str()
            .is_some_and(|oracle| oracle.contains("cargo test --quiet"))
    );
    assert!(value["receipt"].is_null(), "{value}");
    let files = change["files"].as_array().expect("files");
    assert!(files.iter().any(|file| file == "Cargo.toml"), "{value}");
    assert!(files.iter().any(|file| file == "src/main.rs"), "{value}");
    assert_eq!(
        fs::read_dir(&root).expect("root").count(),
        0,
        "preview wrote files"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn generate_write_applies_through_the_gate_and_then_reports_no_changes() {
    let root = scratch("write");
    let document = pacman_document();
    let document = document.to_str().expect("document path");
    let output = run(&root, &["generate", document, "--write", "--json"]);
    assert!(
        output.status.success(),
        "stderr: {}\nstdout: {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let value = json(&output);
    assert_eq!(value["status"], "written", "{value}");
    assert_eq!(value["counts"]["implemented"], 8, "{value}");
    assert_eq!(
        value["receipt"]["applied"]
            .as_array()
            .expect("applied")
            .len(),
        1,
        "{value}"
    );
    assert!(
        value["receipt"]["files"]
            .as_array()
            .expect("files")
            .iter()
            .any(|file| file == "src/main.rs"),
        "{value}"
    );
    assert!(
        value["receipt"]["oracle"]
            .as_array()
            .expect("oracle")
            .iter()
            .any(|line| {
                line.as_str().is_some_and(|line| {
                    line.contains("passed") && line.contains("cargo test --quiet")
                })
            }),
        "{value}"
    );
    assert!(root.join("Cargo.toml").is_file());
    let source = fs::read_to_string(root.join("src/main.rs")).expect("main.rs");
    assert!(source.contains("fn walls("), "{source}");
    assert!(source.contains("mod contract {"), "{source}");
    assert!(source.contains("mod learned_law_replay {"), "{source}");
    assert_eq!(source.matches("#[test]").count(), 7);

    let again = run(&root, &["generate", document, "--json"]);
    assert!(again.status.success());
    let value = json(&again);
    assert_eq!(value["status"], "no_changes", "{value}");
    assert!(
        value["changes"].as_array().expect("changes").is_empty(),
        "{value}"
    );
    assert!(value["receipt"].is_null(), "{value}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn generate_clarifies_an_ambiguous_prompt_and_refuses_no_input() {
    let root = scratch("clarify");
    let output = run(
        &root,
        &["generate", "--prompt", "build me a game", "--json"],
    );
    assert!(!output.status.success(), "ambiguous prompt must clarify");
    let value = json(&output);
    assert_eq!(value["status"], "clarify", "{value}");
    assert!(
        value["clarify"]
            .as_str()
            .is_some_and(|text| !text.is_empty()),
        "{value}"
    );
    assert!(
        value["changes"].as_array().expect("changes").is_empty(),
        "{value}"
    );
    assert!(value["receipt"].is_null(), "{value}");
    assert_eq!(fs::read_dir(&root).expect("root").count(), 0);

    let missing = Command::new(binary())
        .args(["generate", "--root"])
        .arg(&root)
        .output()
        .expect("rheo generate");
    assert!(!missing.status.success(), "no input must refuse");
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(stderr.contains("needs a document"), "{stderr}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn generate_explicit_prompt_previews_and_existing_targets_refuse_overwrite() {
    let root = scratch("prompt");
    let prompt = "Feature: a 20x20 maze with ghosts, pellets, walls, score, and arrows; Inputs: arrows; Outputs: a maze game; Acceptance: `maze` runs and the suite passes";
    let output = Command::new(binary())
        .args(["generate", prompt, "--root"])
        .arg(&root)
        .arg("--json")
        .output()
        .expect("rheo generate");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = json(&output);
    assert_eq!(value["status"], "preview", "{value}");
    assert_eq!(
        value["changes"].as_array().expect("changes").len(),
        1,
        "{value}"
    );
    assert_eq!(value["changes"][0]["kind"], "generate", "{value}");
    assert_eq!(fs::read_dir(&root).expect("root").count(), 0);
    let _ = fs::remove_dir_all(&root);

    let existing = scratch("conflict");
    let manifest =
        "[package]\nname = \"existing\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n";
    fs::write(existing.join("Cargo.toml"), manifest).expect("manifest");
    fs::create_dir_all(existing.join("src")).expect("src");
    fs::write(
        existing.join("src/lib.rs"),
        "pub fn kept() -> i32 {\n    1\n}\n",
    )
    .expect("lib");
    let output = Command::new(binary())
        .args(["generate", prompt, "--write", "--root"])
        .arg(&existing)
        .arg("--json")
        .output()
        .expect("rheo generate");
    assert!(!output.status.success(), "existing target must refuse");
    let value = json(&output);
    assert_eq!(value["status"], "refused", "{value}");
    assert!(
        value["refusals"]
            .as_array()
            .expect("refusals")
            .iter()
            .any(|reason| reason
                .as_str()
                .is_some_and(|reason| reason.contains("already exists"))),
        "{value}"
    );
    assert_eq!(
        fs::read_to_string(existing.join("Cargo.toml")).expect("manifest"),
        manifest
    );
    assert!(!existing.join("src/main.rs").exists());
    assert_eq!(
        fs::read_to_string(existing.join("src/lib.rs")).expect("lib"),
        "pub fn kept() -> i32 {\n    1\n}\n"
    );
    let _ = fs::remove_dir_all(&existing);
}

#[test]
fn generate_refuses_unsupported_feature_claims_without_writing() {
    let root = scratch("fidelity");
    fs::create_dir_all(root.join("docs")).expect("docs");
    let cases = [
        (
            "url.md",
            "Feature: a Rust HTTP server with POST /shorten that stores URLs in SQLite and GET /:code that redirects\nInputs: long URL JSON body\nOutputs: short code and 302 redirect\nAcceptance: `route_response` handles POST then GET returns the original URL\n",
            "unsupported",
        ),
        (
            "ai.md",
            "Feature: a 3x3 tic-tac-toe with an AI opponent\nInputs: moves on a 3x3 board\nOutputs: a board result\nAcceptance: `ai_move` returns a move\n",
            "unsupported",
        ),
        (
            "anchor.md",
            "Feature: a 3x3 tic-tac-toe with X and O\nInputs: moves on a 3x3 board\nOutputs: a board result\nAcceptance: `ai_move` returns a move\n",
            "ai_move",
        ),
    ];
    for (name, text, needle) in cases {
        let document = root.join("docs").join(name);
        fs::write(&document, text).expect("document");
        let out = root.join("out").join(name);
        let output = Command::new(binary())
            .args(["generate", document.to_str().expect("document"), "--root"])
            .arg(&out)
            .args(["--write", "--json"])
            .output()
            .expect("rheo generate");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{name}: {stdout}{stderr}");
        let value = json(&output);
        assert_eq!(value["status"], "refused", "{name}: {value}");
        assert!(
            value["refusals"]
                .as_array()
                .expect("refusals")
                .iter()
                .any(|reason| reason
                    .as_str()
                    .is_some_and(|reason| reason.contains(needle))),
            "{name}: {value}"
        );
        assert!(value["receipt"].is_null(), "{name}: {value}");
        assert!(!out.exists(), "{name}: refused generation wrote files");
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn generate_writes_application_feature_with_acceptance_test_plan() {
    let root = scratch("acceptance-http");
    let document = root.join("http.md");
    fs::write(
        &document,
        "Feature: a Rust HTTP server with GET /hello that returns hello\nInputs: GET /hello\nOutputs: hello response\nAcceptance: the route returns hello\n",
    )
    .expect("document");
    let out = root.join("out");
    let output = Command::new(binary())
        .args(["generate", document.to_str().expect("document"), "--root"])
        .arg(&out)
        .args(["--write", "--json"])
        .env("RHEO_MODEL_DIR", root.join("empty-models"))
        .env("RHEO_LIBRARY_DIR", root.join("empty-library"))
        .env("RHEO_LEDGER_DIR", root.join("ledger"))
        .env("RHEO_TEXT_DIR", root.join("text"))
        .output()
        .expect("rheo generate");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    let value = json(&output);
    assert_eq!(value["status"], "written", "{value}");
    assert!(
        !value["test_plan"]["cases"]
            .as_array()
            .expect("test plan cases")
            .is_empty(),
        "{value}"
    );
    assert_eq!(value["test_report"]["outcome"], "matched", "{value}");
    assert!(
        value["test_plan"]["acceptance"]
            .as_array()
            .expect("acceptance citations")
            .iter()
            .any(|row| row["sentence"] == "the route returns hello"),
        "{value}"
    );
    assert!(
        value["test_report_path"]
            .as_str()
            .is_some_and(|path| Path::new(path).is_file())
    );
    assert!(out.join("src/main.rs").is_file());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn generate_gap_looks_up_missing_concepts_in_the_global_library() {
    let scratch = scratch("library-hint");
    let library = scratch.join("library");
    let project = scratch.join("project");
    fs::create_dir_all(&library).expect("library");
    fs::create_dir_all(&project).expect("project");
    fs::write(
        library.join("concepts.md"),
        "A bouncing ball reflects its velocity at an edge by flipping the horizontal or vertical direction when it reaches the boundary.\n",
    )
    .expect("concept");
    fs::write(
        library.join("motion.md"),
        "Bouncing ball motion and reflection: velocity flips at an edge boundary.\n",
    )
    .expect("motion concept");
    let prompt = "Feature: a 20x20 pong with two paddles, a bouncing ball, and score; Inputs: arrows; Outputs: a bouncing ball and score; Acceptance: the ball reflects velocity at an edge";
    let output = Command::new(binary())
        .args(["generate", "--prompt", prompt, "--root"])
        .arg(&project)
        .arg("--json")
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", scratch.join("ledger"))
        .env("RHEO_TEXT_DIR", scratch.join("text"))
        .output()
        .expect("rheo generate");
    assert!(
        !output.status.success(),
        "pong still refuses without a motion law"
    );
    let value = json(&output);
    assert_eq!(value["status"], "refused", "{value}");
    let feature = &value["features"][0];
    assert_eq!(feature["generation"]["library_checked"], true, "{value}");
    let hints = feature["generation"]["library"]
        .as_array()
        .expect("library hints");
    assert!(hints.len() >= 2, "{value}");
    let documents: Vec<&str> = hints
        .iter()
        .filter_map(|hint| hint["document"].as_str())
        .collect();
    assert!(documents.contains(&"concepts.md"), "{value}");
    assert!(documents.contains(&"motion.md"), "{value}");
    assert!(
        hints.iter().any(|hint| hint["quote"]
            .as_str()
            .is_some_and(|quote| quote.contains("reflects its velocity at an edge"))),
        "{value}"
    );
    assert!(hints.iter().all(|hint| hint["page"] == 1), "{value}");
    assert_eq!(
        fs::read_dir(&project).expect("project").count(),
        0,
        "library lookup must not write code"
    );
    let _ = fs::remove_dir_all(&scratch);
}

#[test]
fn generate_refuses_a_missing_document_and_no_input() {
    let root = scratch("missing");
    let output = run(&root, &["generate", "missing.md"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("missing.md"), "{stderr}");
    let output = run(&root, &["generate"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("needs a document"), "{stderr}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn generate_sqlite_cli_writes_a_test_report_and_replays_from_receipt() {
    let root = scratch("sqlite-kv");
    let prompt = "Feature: local sqlite key-value cli; Inputs: --db PATH; write KEY VALUE; read KEY; delete KEY; list; Outputs: values on stdout; KV rows in a local sqlite file; Acceptance: write then read returns the written value in a new process; Acceptance: delete then read refuses with a non-zero exit; Acceptance: the written row is present when the sqlite file is queried directly; Storage: sqlite; Commands: write, read, delete, list; Surface: cli";
    let output = Command::new(binary())
        .args(["generate", "--prompt", prompt, "--root"])
        .arg(&root)
        .args(["--write", "--json"])
        .output()
        .expect("rheo generate");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "stderr: {stderr}");
    let value = json(&output);
    assert_eq!(value["status"], "written", "{value}");
    assert_eq!(
        value["test_plan"]["cases"].as_array().expect("cases").len(),
        4,
        "{value}"
    );
    assert_eq!(value["test_report"]["outcome"], "matched", "{value}");
    assert_eq!(value["test_report"]["summary"]["matched"], 4, "{value}");
    let report_path = value["test_report_path"].as_str().expect("report path");
    assert!(Path::new(report_path).is_file(), "{report_path}");
    assert!(root.join("src/db.rs").is_file());
    assert!(root.join("src/main.rs").is_file());
    let receipt = value["receipt"]["receipt"].as_str().expect("receipt path");
    let verified = Command::new(binary())
        .args(["receipt", "--verify", receipt, "--replay", "--json"])
        .output()
        .expect("receipt verify");
    let text = String::from_utf8_lossy(&verified.stdout).into_owned()
        + &String::from_utf8_lossy(&verified.stderr);
    assert!(verified.status.success(), "{text}");
    assert!(text.contains("\"status\": \"verified\""), "{text}");
    let _ = fs::remove_dir_all(&root);
}
