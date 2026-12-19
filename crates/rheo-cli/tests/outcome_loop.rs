//! One movement ledger across answers, document edits, and code generation.
//! Every act records an `outcome` event with its witness and active forms; the
//! model movement report and ledger expose the same history.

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

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-outcome-loop-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn ledger_json(models: &Path) -> Value {
    let output = Command::new(binary())
        .args([
            "model",
            "ledger",
            "--model-dir",
            models.to_str().expect("model dir"),
            "--json",
        ])
        .output()
        .expect("model ledger");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("ledger json ({error}): {stdout}"))
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_code_edit_records_a_code_outcome_in_the_same_ledger() {
    let dir = scratch("code");
    let models = dir.join("models");
    fs::create_dir_all(&models).expect("models");
    fs::create_dir_all(dir.join("src")).expect("src");
    rheo_host::ledger::save(&models, &rheo_host::ledger::LearningLedger::default()).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"outcome_code_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let count = "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn count() {\n        assert_eq!(super::total(&[1, 2]), 2);\n    }\n}\n";
    let sum = "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sum() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n";
    fs::write(dir.join("src/lib.rs"), count).expect("lib");
    git(&dir, &["init", "-q"]);
    git(&dir, &["add", "."]);
    git(
        &dir,
        &[
            "-c",
            "user.email=fixture@example.com",
            "-c",
            "user.name=fixture",
            "commit",
            "-q",
            "-m",
            "base",
        ],
    );
    let after = dir.join("after.rs");
    fs::write(&after, sum).expect("after");
    let output = Command::new(binary())
        .args([
            "heal",
            "src/lib.rs",
            "--from",
            after.to_str().expect("after"),
            "--goal",
            "returns the sum of values",
            "--write",
            "--json",
        ])
        .current_dir(&dir)
        .env("RHEO_MODEL_DIR", &models)
        .output()
        .expect("heal code");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let ledger = ledger_json(&models);
    let outcomes = ledger["outcomes"].as_array().expect("outcomes");
    let code = outcomes
        .iter()
        .find(|outcome| outcome["act"] == "code")
        .unwrap_or_else(|| panic!("no code outcome: {ledger}"));
    assert_eq!(code["status"], "verified", "{ledger}");
    assert!(
        code["witness"]
            .as_str()
            .is_some_and(|witness| witness.starts_with("receipt:")),
        "{ledger}"
    );
    assert!(
        code["artifacts"]
            .as_array()
            .is_some_and(|artifacts| !artifacts.is_empty()),
        "{ledger}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn answer_document_and_generation_share_one_outcome_ledger() {
    let dir = scratch("all");
    let models = dir.join("models");
    let library = dir.join("library");
    fs::create_dir_all(&models).expect("models");
    fs::create_dir_all(&library).expect("library");
    rheo_host::ledger::save(&models, &rheo_host::ledger::LearningLedger::default()).unwrap();
    fs::write(
        library.join("clifford.md"),
        "Clifford algebra uses a rotor to perform a rotational transformation of a vector.\n",
    )
    .expect("clifford book");
    fs::write(
        library.join("rust_guide.md"),
        "Rust can implement the rotational transform from Clifford algebra with a rotor type.\n",
    )
    .expect("rust book");

    // 1. Complex answer: cited multi-book evidence emits one answer outcome.
    let answer = Command::new(binary())
        .args([
            "ask",
            "how to make a Clifford rotational transform in rust?",
            "--json",
        ])
        .current_dir(&dir)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("library-ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_MODEL_DIR", &models)
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("ask evidence");
    assert!(
        answer.status.success(),
        "{}{}",
        String::from_utf8_lossy(&answer.stdout),
        String::from_utf8_lossy(&answer.stderr)
    );

    // 2. Document edit: the structured write gate records a document outcome.
    let config = dir.join("config.json");
    fs::write(&config, "{\"a\":1}\n").expect("config");
    let edit = Command::new(binary())
        .args([
            "heal",
            config.to_str().expect("config path"),
            "--content",
            "{\"a\":1,\"b\":2}",
            "--write",
            "--json",
        ])
        .env("RHEO_MODEL_DIR", &models)
        .output()
        .expect("heal config");
    assert!(
        edit.status.success(),
        "{}{}",
        String::from_utf8_lossy(&edit.stdout),
        String::from_utf8_lossy(&edit.stderr)
    );

    // 3. Code generation: the generated tree writes through the one ChangePlan
    // gate and records a generate outcome with its receipt witness.
    let project = dir.join("project");
    fs::create_dir_all(&project).expect("project");
    let document = workspace_root().join("crates/rheo-code/tests/fixtures/pacman.md");
    let generate = Command::new(binary())
        .args([
            "generate",
            document.to_str().expect("document path"),
            "--root",
            project.to_str().expect("project path"),
            "--write",
            "--json",
        ])
        .env("RHEO_MODEL_DIR", &models)
        .env("RHEO_LIBRARY_DIR", &library)
        .env("RHEO_LEDGER_DIR", dir.join("library-ledger"))
        .env("RHEO_TEXT_DIR", dir.join("text"))
        .env("RHEO_READ_BIN", "/bin/true")
        .output()
        .expect("generate");
    assert!(
        generate.status.success(),
        "{}{}",
        String::from_utf8_lossy(&generate.stdout),
        String::from_utf8_lossy(&generate.stderr)
    );

    let ledger = ledger_json(&models);
    let outcomes = ledger["outcomes"].as_array().expect("outcomes");
    let acts: Vec<&str> = outcomes
        .iter()
        .filter_map(|outcome| outcome["act"].as_str())
        .collect();
    assert!(acts.contains(&"answer"), "{ledger}");
    assert!(acts.contains(&"document"), "{ledger}");
    assert!(acts.contains(&"generate"), "{ledger}");
    let answer_outcome = outcomes
        .iter()
        .find(|outcome| outcome["act"] == "answer")
        .expect("answer outcome");
    assert_eq!(answer_outcome["status"], "verified", "{ledger}");
    assert!(
        answer_outcome["witness"]
            .as_str()
            .is_some_and(|witness| witness.starts_with("envelope:")),
        "{ledger}"
    );
    assert!(
        answer_outcome["snapshot_digest"].as_str().is_some(),
        "{ledger}"
    );
    let document_outcome = outcomes
        .iter()
        .find(|outcome| outcome["act"] == "document")
        .expect("document outcome");
    assert_eq!(document_outcome["status"], "verified", "{ledger}");
    assert!(
        document_outcome["witness"]
            .as_str()
            .is_some_and(|witness| witness.starts_with("receipt:")),
        "{ledger}"
    );
    assert!(
        document_outcome["artifacts"]
            .as_array()
            .is_some_and(|artifacts| !artifacts.is_empty()),
        "{ledger}"
    );
    let generate_outcome = outcomes
        .iter()
        .find(|outcome| outcome["act"] == "generate")
        .expect("generate outcome");
    assert_eq!(generate_outcome["status"], "verified", "{ledger}");
    assert!(
        generate_outcome["active_forms"]
            .as_array()
            .is_some_and(|forms| !forms.is_empty()),
        "{ledger}"
    );
    assert_eq!(
        ledger["kinds"]["outcome"].as_u64(),
        Some(outcomes.len() as u64)
    );

    let movement = Command::new(binary())
        .args([
            "model",
            "movement",
            "--model-dir",
            models.to_str().expect("model dir"),
            "--json",
        ])
        .output()
        .expect("movement");
    assert!(movement.status.success(), "{movement:?}");
    let movement: Value = serde_json::from_slice(&movement.stdout).expect("movement json");
    assert_eq!(
        movement["outcomes"].as_u64(),
        Some(outcomes.len() as u64),
        "{movement}"
    );
    assert_eq!(
        movement["outcomes_by_act"]["answer"].as_u64(),
        Some(1),
        "{movement}"
    );
    assert_eq!(
        movement["outcomes_by_act"]["document"].as_u64(),
        Some(1),
        "{movement}"
    );
    assert_eq!(
        movement["outcomes_by_act"]["generate"].as_u64(),
        Some(1),
        "{movement}"
    );
    let _ = fs::remove_dir_all(&dir);
}
