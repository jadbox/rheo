//! V23 user-testing regressions for MCP change/optimize/review behavior.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn git_crate(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-v23-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::create_dir_all(dir.join("docs")).expect("docs");
    std::fs::create_dir_all(dir.join("scripts")).expect("scripts");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"v23_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    std::fs::write(
        dir.join("src/lib.rs"),
        "/// Returns the sum of values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\npub fn duplicate_total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n",
    )
    .expect("lib");
    std::fs::write(
        dir.join("docs/guide.md"),
        "# Guide\n\n## Setup\n\nThe cache is bounded by configuration.\n",
    )
    .expect("guide");
    std::fs::write(
        dir.join("docs/settings.json"),
        "{\n  \"cache\": true,\n  \"retries\": 3\n}\n",
    )
    .expect("settings");
    std::fs::write(
        dir.join("scripts/deploy.sh"),
        "#!/usr/bin/env bash\nset -euo pipefail\necho \"deploying demo\"\n",
    )
    .expect("script");
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .expect("git")
    };
    assert!(git(&["init", "-q"]).status.success());
    assert!(git(&["add", "."]).status.success());
    assert!(
        git(&[
            "-c",
            "user.email=fixture@example.com",
            "-c",
            "user.name=fixture",
            "commit",
            "-q",
            "-m",
            "base",
        ])
        .status
        .success()
    );
    dir
}

fn call_mcp(root: &Path, requests: Vec<(&str, Value)>) -> HashMap<u64, Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for (index, (name, arguments)) in requests.into_iter().enumerate() {
        let id = index as u64 + 1;
        let mut arguments = arguments;
        arguments["root"] = json!(root.display().to_string());
        let request = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments},
        });
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str::<Value>(line).expect("json response"))
        .map(|response| {
            (
                response["id"].as_u64().expect("id"),
                response["result"].clone(),
            )
        })
        .collect()
}

fn text(result: &Value) -> String {
    result["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[test]
fn v23_mcp_fixes_escape_preview_and_structured_root() {
    let dir = git_crate("mcp");
    let outside = dir
        .parent()
        .unwrap()
        .join(format!("rheo-v23-outside-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&outside);
    let requests = vec![
        (
            "change",
            json!({
                "path": outside.to_string_lossy(),
                "content": "escaped\n",
                "write": true
            }),
        ),
        (
            "change",
            json!({
                "path": "scripts/deploy.sh",
                "old_string": "echo \"deploying demo\"",
                "new_string": "echo \"deploying demo v2\"",
                "write": false
            }),
        ),
        (
            "change",
            json!({
                "path": "docs/settings.json",
                "old_string": "\"retries\": 3",
                "new_string": "\"retries\": 5",
                "write": true
            }),
        ),
        (
            "optimize",
            json!({
                "target": "src/lib.rs",
                "write": false
            }),
        ),
        (
            "review",
            json!({
                "path": "src/lib.rs",
                "mode": "check"
            }),
        ),
        (
            "review",
            json!({
                "path": "docs/guide.md",
                "mode": "explain"
            }),
        ),
        (
            "ask",
            json!({
                "question": "read src/lib.rs"
            }),
        ),
    ];
    let responses = call_mcp(&dir, requests);
    let escape = &responses[&1];
    assert_eq!(escape["isError"], true, "{escape}");
    assert!(
        text(escape).contains("path_escape") || text(escape).contains("escapes workspace root"),
        "{}",
        text(escape)
    );
    assert!(
        !outside.exists(),
        "a refused edit must not write outside root"
    );

    let preview = &responses[&2];
    assert_eq!(preview["isError"], false, "{preview}");
    let preview_text = text(preview);
    assert!(
        preview_text.contains("--- a/scripts/deploy.sh"),
        "{preview_text}"
    );
    assert!(
        preview_text.contains("+echo \"deploying demo v2\""),
        "{preview_text}"
    );
    assert!(preview_text.contains("+1/-1"), "{preview_text}");

    let structured = &responses[&3];
    assert_eq!(structured["isError"], false, "{structured}");
    assert!(
        std::fs::read_to_string(dir.join("docs/settings.json"))
            .unwrap()
            .contains("\"retries\": 5")
    );
    let receipt = structured["structuredContent"]["report"]["receipt"]["plan_receipt"]
        .as_str()
        .expect("plan receipt");
    assert!(
        receipt.starts_with(&dir.join(".rheo").display().to_string()),
        "{receipt}"
    );
    assert!(
        !dir.join("docs/.rheo").exists(),
        "backup stays at workspace root"
    );

    let optimize = &responses[&4];
    assert_eq!(optimize["isError"], false, "{optimize}");
    let optimize_text = text(optimize);
    assert!(
        optimize_text.contains("proposed") && !optimize_text.contains("missing_knowledge"),
        "{optimize_text}"
    );

    let review = &responses[&5];
    assert_eq!(review["isError"], false, "{review}");
    let review_text = text(review);
    assert!(
        review_text.contains("exact") && !review_text.contains("exists:"),
        "{review_text}"
    );
    let prose_review = &responses[&6];
    assert_eq!(prose_review["isError"], false, "{prose_review}");
    let prose_text = text(prose_review);
    assert!(
        prose_text.contains("prose") && !prose_text.contains("no attested event kind"),
        "{prose_text}"
    );
    let ask_read = &responses[&7];
    assert_eq!(ask_read["isError"], false, "{ask_read}");
    let ask_read_text = text(ask_read);
    assert!(
        ask_read_text.contains("pub fn total") && !ask_read_text.contains("code focus:"),
        "{ask_read_text}"
    );
    let _ = std::fs::remove_file(&outside);
    let _ = std::fs::remove_dir_all(&dir);
}
