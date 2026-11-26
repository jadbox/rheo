//! End-to-end CLI tests for promoted prose operations:
//! `prose-rename`, `modality-check`, and `policy-check`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rheo-llm"))
}

#[test]
fn policy_check_passes_on_workspace_and_flags_missing_member() {
    let output = Command::new(bin())
        .args([
            "policy-check",
            "--policy",
            root().join("AGENTS.md").to_str().unwrap(),
            "--manifest",
            root().join("Cargo.toml").to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("run policy-check");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid json");
    assert_eq!(parsed["ok"], true);
    assert!(parsed["total_members"].as_u64().unwrap() >= 10);

    // Falsifier: manifest missing a default-member exits 1.
    let dir = std::env::temp_dir().join(format!("rheo-cli-policy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let manifest = dir.join("Cargo.toml");
    fs::write(
        &manifest,
        "[workspace]\nmembers = [\".\", \"crates/missing\"]\ndefault-members = [\".\"]\n",
    )
    .unwrap();
    let bad = Command::new(bin())
        .args([
            "policy-check",
            "--policy",
            root().join("AGENTS.md").to_str().unwrap(),
            "--manifest",
            manifest.to_str().unwrap(),
        ])
        .output()
        .expect("run policy-check falsifier");
    assert_eq!(bad.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&bad.stdout).contains("crates/missing"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn modality_check_passes_on_whitepaper_and_flags_violations() {
    let output = Command::new(bin())
        .args([
            "modality-check",
            "--spec",
            root().join("docs/whitepaper.md").to_str().unwrap(),
            "--root",
            root().to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("run modality-check");
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid json");
    assert!(parsed["total_modals"].as_u64().unwrap() >= 20);
    assert_eq!(parsed["mapped"].as_array().unwrap().len(), 7);
    assert!(parsed["refused"].as_array().unwrap().len() >= 13);
    assert_eq!(parsed["violations"].as_array().unwrap().len(), 0);
}

#[test]
fn prose_rename_is_sound_and_non_vacuous_on_claims() {
    let wordnet = root().join("training/lexicons/wordnet-3.1/dict");
    if !wordnet.is_dir() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("rheo-cli-rename-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let doc = dir.join("doc.txt");
    fs::write(
        &doc,
        "=== page 1 ===\nA declaration is a binding of a name.\nKeywords must not be used as names.\n",
    )
    .unwrap();
    let output = Command::new(bin())
        .args([
            "prose-rename",
            "--text",
            doc.to_str().unwrap(),
            "--substitute",
            "declaration=statement",
            "--wordnet",
            wordnet.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("run prose-rename");
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid json");
    assert_eq!(parsed["sound"], true);
    assert_eq!(parsed["vacuous"].as_array().unwrap().len(), 0);
    assert!(parsed["claims"]["before"].as_u64().unwrap() >= 2);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ask_routes_code_targets_without_library_fallback_and_protects_intent_words() {
    // 1. `--root crates/plugin-calc` routes to CodeWorkspace (Phase 2) and never touches the PDF library.
    let ws = Command::new(bin())
        .args([
            "ask",
            "--root",
            root().join("crates/plugin-calc").to_str().unwrap(),
            "compact dead code and simplify this crate",
            "--lsp",
            "none",
            "--json",
        ])
        .output()
        .expect("run ask --root");
    assert!(
        ws.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&ws.stdout),
        String::from_utf8_lossy(&ws.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&ws.stdout).expect("json");
    assert_eq!(parsed["status"], "ok");
    assert_eq!(parsed["kind"], "code_compact");
    assert_eq!(parsed["mode"], "workspace");
    assert_eq!(parsed["target_kind"], "code_workspace");
    assert_eq!(parsed["intent"], "Compact");

    // 2. Source file routes to CodeFile (Phase 2) and never runs English prose extraction.
    let file = Command::new(bin())
        .args([
            "ask",
            root().join("crates/rheo-read/src/ops.rs").to_str().unwrap(),
            "what dead code can be compacted here?",
            "--json",
        ])
        .output()
        .expect("run ask code file");
    assert!(
        file.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&file.stdout),
        String::from_utf8_lossy(&file.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&file.stdout).expect("json");
    assert_eq!(parsed["status"], "ok");
    assert_eq!(parsed["kind"], "code_compact");
    assert_eq!(parsed["mode"], "file");
    assert_eq!(parsed["target_kind"], "code_file");
    assert_eq!(parsed["intent"], "Compact");

    // 3. `prose` in a compaction prompt is never autocorrected to `prove`.
    let dir = std::env::temp_dir().join(format!("rheo-cli-phase0-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let doc = dir.join("sample.md");
    fs::write(
        &doc,
        "Page one.\n<!-- page break -->\nThe system proves nothing.\n",
    )
    .unwrap();
    let prose = Command::new(bin())
        .args([
            "ask",
            doc.to_str().unwrap(),
            "compact this prose to its essential claims",
        ])
        .output()
        .expect("run ask prose");
    let stderr = String::from_utf8_lossy(&prose.stderr);
    let stdout = String::from_utf8_lossy(&prose.stdout);
    assert!(
        !stderr.contains("autocorrect: `prose`"),
        "prose was autocorrected: {stderr}"
    );
    assert!(
        !stdout.contains("claims need a `.rhl` ledger"),
        "prose compact hit .rhl claims guard: {stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}
