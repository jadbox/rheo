//! E3: every JSON answer reports the verified model snapshot digest, and a
//! guide edit changes it on the receipt, not only in `model verify`.

use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn scratch(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("rheo-model-receipts-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("src");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"model_receipts\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(
        dir.join("src/lib.rs"),
        "/// Adds one.\npub fn add_one(x: i64) -> i64 {\n    x + 1\n}\n",
    )
    .expect("source");
    let fixture = rheo_host::test_support::writing_model_dir("model-receipts-fixture");
    let models = dir.join("models");
    fs::create_dir_all(&models).expect("models");
    for name in ["writing-guide.md", "domain-model.rheom"] {
        fs::copy(fixture.join(name), models.join(name)).expect("copy model");
    }
    let _ = fs::remove_dir_all(&fixture);
    dir
}

fn run(root: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root)
        .env_remove("RHEO_MODEL_DIR")
        .args(args)
        .output()
        .expect("rheo runs");
    assert!(
        output.status.success(),
        "rheo {args:?} failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("not json ({error}) for {args:?}: {stdout}"))
}

fn mcp_ask(root: &Path, question: &str) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .current_dir(root)
        .env_remove("RHEO_MODEL_DIR")
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut reader = BufReader::new(child.stdout.take().expect("stdout"));
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}})
    )
    .expect("initialize");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"ask","arguments":{
                "question": question,
                "root": root.to_string_lossy()
            }}
        })
    )
    .expect("ask");
    stdin.flush().expect("flush");
    let mut line = String::new();
    reader.read_line(&mut line).expect("initialize response");
    line.clear();
    reader.read_line(&mut line).expect("ask response");
    drop(stdin);
    let _ = child.wait();
    let response: Value = serde_json::from_str(line.trim()).expect("mcp json");
    response["result"]["structuredContent"].clone()
}

#[test]
fn cli_mcp_and_model_verify_share_the_model_snapshot_digest() {
    let root = scratch("cli");
    let verify = run(
        &root,
        &["model", "verify", "--model-dir", "models", "--json"],
    );
    let expected = verify["snapshot_digest"]
        .as_str()
        .unwrap_or_else(|| panic!("verify digest: {verify}"))
        .to_string();

    let summary = run(&root, &["summarize", "src/lib.rs", "--json"]);
    assert_eq!(summary["model_snapshot"], expected, "{summary}");

    let writing = run(
        &root,
        &[
            "ask",
            "--model-dir",
            "models",
            "--json",
            "what is Clifford math in 2 paragraphs",
        ],
    );
    assert_eq!(writing["model_snapshot"], expected, "{writing}");

    let mcp = mcp_ask(&root, &format!("core {}", root.display()));
    assert_eq!(mcp["model_snapshot"], expected, "{mcp}");

    let guide = root.join("models/writing-guide.md");
    let text = fs::read_to_string(&guide).expect("guide");
    fs::write(&guide, text.replace("paragraph_default", "paragraph_alt")).expect("edit guide");

    let changed_verify = run(
        &root,
        &["model", "verify", "--model-dir", "models", "--json"],
    );
    let changed = changed_verify["snapshot_digest"]
        .as_str()
        .unwrap_or_else(|| panic!("changed verify digest: {changed_verify}"));
    assert_ne!(changed, expected, "{changed_verify}");
    let changed_summary = run(&root, &["summarize", "src/lib.rs", "--json"]);
    assert_eq!(
        changed_summary["model_snapshot"], changed,
        "{changed_summary}"
    );
    assert_ne!(changed_summary["model_snapshot"], expected);
    let changed_writing = run(
        &root,
        &[
            "ask",
            "--model-dir",
            "models",
            "--json",
            "what is Clifford math in 2 paragraphs",
        ],
    );
    assert_eq!(
        changed_writing["model_snapshot"], changed,
        "{changed_writing}"
    );
    let changed_mcp = mcp_ask(&root, &format!("core {}", root.display()));
    assert_eq!(changed_mcp["model_snapshot"], changed, "{changed_mcp}");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn an_answer_without_local_models_omits_the_model_snapshot_and_succeeds() {
    let root = rheo_host::test_support::temp_crate(
        "model-receipts-absent",
        &[
            (
                "Cargo.toml",
                "[package]\nname = \"model_receipts_absent\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
            ),
            (
                "src/lib.rs",
                "/// Adds one.\npub fn add_one(x: i64) -> i64 {\n    x + 1\n}\n",
            ),
        ],
    );
    let summary = run(&root, &["summarize", "src/lib.rs", "--json"]);
    assert!(summary.get("model_snapshot").is_none(), "{summary}");
    assert_eq!(summary["status"], "ok", "{summary}");
    let _ = fs::remove_dir_all(&root);
}
