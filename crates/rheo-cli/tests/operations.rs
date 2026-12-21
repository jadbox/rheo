//! CLI and MCP call one operation registry; previews share plan hashes and
//! MCP results carry structured content.

use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn pacman_document() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .join("crates/rheo-code/tests/fixtures/pacman.md")
}

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rheo-operations-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("root");
    root
}

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git")
}

const BEFORE: &str = "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn count() {\n        assert_eq!(super::total(&[1, 2]), 2);\n    }\n}\n";
const AFTER: &str = "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sum() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n";

#[test]
fn cli_and_mcp_generate_preview_share_the_plan_hash_and_structured_content() {
    let root = scratch("parity");
    let document = pacman_document();
    let cli = Command::new(binary())
        .args([
            "generate",
            document.to_str().unwrap(),
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("cli preview");
    let cli_value: Value =
        serde_json::from_str(String::from_utf8_lossy(&cli.stdout).trim()).expect("cli json");
    assert!(cli.status.success(), "{cli_value}");

    let mut child = Command::new(binary())
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"generate_code",
                "arguments":{
                    "document":document.to_string_lossy(),
                    "root":root.to_string_lossy()
                }
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{
                "name":"rheo_generate_code",
                "arguments":{
                    "document":document.to_string_lossy(),
                    "root":root.to_string_lossy()
                }
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":4,
            "method":"tools/call",
            "params":{
                "name":"change",
                "arguments":{
                    "document":document.to_string_lossy(),
                    "root":root.to_string_lossy()
                }
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("mcp output");
    let responses: Vec<Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let tools = responses
        .iter()
        .find(|response| response["id"] == 1)
        .expect("tools")["result"]["tools"]
        .as_array()
        .expect("tools array")
        .clone();
    assert!(tools.iter().any(|tool| tool["name"] == "undo"), "{tools:?}");
    assert!(
        tools.iter().any(|tool| tool["name"] == "generate_code"),
        "{tools:?}"
    );
    let call = responses
        .iter()
        .find(|response| response["id"] == 2)
        .expect("call");
    assert_eq!(call["result"]["isError"], false, "{call:?}");
    let text_value = &call["result"]["structuredContent"];
    assert_eq!(text_value["status"], "preview", "{text_value}");
    assert_eq!(
        text_value["plan_hash"], cli_value["plan_hash"],
        "CLI and MCP previews must share one plan hash"
    );
    assert!(
        call["result"]["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.contains("status: preview")),
        "{call:?}"
    );
    assert_eq!(
        call["result"]["structuredContent"]["status"], "preview",
        "{call:?}"
    );
    assert_eq!(
        call["result"]["structuredContent"]["plan_hash"], cli_value["plan_hash"],
        "{call:?}"
    );
    let alias = responses
        .iter()
        .find(|response| response["id"] == 3)
        .expect("alias");
    assert_eq!(alias["result"]["isError"], false, "{alias:?}");
    assert_eq!(
        alias["result"]["structuredContent"]["plan_hash"],
        cli_value["plan_hash"]
    );
    assert_eq!(fs::read_dir(&root).expect("root").count(), 0);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn write_follow_up_is_change_anchored_and_apply_hashes_refuse_stale_hints() {
    let root = scratch("hint-anchor");
    fs::create_dir_all(root.join("src")).expect("src");
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"hint_anchor_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let file = root.join("src/lib.rs");
    let before = "/// Returns the sum of values.\npub fn old(values: &[i64]) -> i64 {\n    let mut total = 0;\n    for value in values {\n        total += *value;\n    }\n    total\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn old_sums() {\n        assert_eq!(super::old(&[1, 2]), 3);\n    }\n}\n";
    let after = "/// Returns the sum of values.\npub fn old(values: &[i64]) -> i64 {\n    let mut total = 0;\n    for value in values {\n        total += *value;\n    }\n    total\n}\n\n/// Returns the sum of values.\npub fn new(values: &[i64]) -> i64 {\n    let mut total = 0;\n    for value in values {\n        total += *value;\n    }\n    total\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn old_sums() {\n        assert_eq!(super::old(&[1, 2]), 3);\n    }\n\n    #[test]\n    fn new_sums() {\n        assert_eq!(super::new(&[3, 4]), 7);\n    }\n}\n";
    fs::write(&file, before).expect("before");
    assert!(git(&root, &["init", "-q"]).status.success());
    assert!(git(&root, &["add", "."]).status.success());
    assert!(
        git(
            &root,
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
        )
        .status
        .success()
    );
    let call = |id: u32, name: &str, arguments: Value| -> Value {
        let mut child = Command::new(binary())
            .args(["mcp", "serve"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        let request = json!({
            "jsonrpc":"2.0",
            "id":id,
            "method":"tools/call",
            "params":{"name":name,"arguments":arguments}
        });
        writeln!(stdin, "{request}").expect("write");
        drop(stdin);
        let output = child.wait_with_output().expect("mcp output");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str(line).expect("json response"))
            .find(|response: &Value| response["id"] == id)
            .expect("response")
    };
    let write = call(
        1,
        "change",
        json!({
            "path":"src/lib.rs",
            "content":after,
            "intent":"add duplicate helper",
            "write":true,
            "root":root.to_string_lossy()
        }),
    );
    assert_eq!(write["result"]["isError"], false, "{write:?}");
    let follow = &write["result"]["structuredContent"]["follow_up"];
    assert_eq!(follow["applied"], false, "{follow:?}");
    assert_eq!(follow["status"], "suggestions", "{follow:?}");
    let hints = follow["hints"].as_array().expect("hints");
    let duplicate = hints
        .iter()
        .find(|hint| hint["kind"] == "duplicate")
        .unwrap_or_else(|| panic!("missing anchored duplicate hint: {hints:?}"));
    let members = duplicate["members"].as_array().expect("members");
    assert!(
        members
            .iter()
            .any(|m| m.as_str().is_some_and(|m| m.ends_with(":new"))),
        "{duplicate}"
    );
    assert!(
        members
            .iter()
            .any(|m| m.as_str().is_some_and(|m| m.ends_with(":old"))),
        "{duplicate}"
    );
    let rewrite = hints
        .iter()
        .find(|hint| hint["kind"] == "rewrite" && hint["function"] == "new")
        .unwrap_or_else(|| panic!("missing rewritten new hint: {hints:?}"));
    assert!(
        !hints
            .iter()
            .any(|hint| hint["kind"] == "rewrite" && hint["function"] == "old"),
        "untouched function leaked into rewrite hints: {hints:?}"
    );
    assert_eq!(
        rewrite["apply"]["tool"], "optimize",
        "rewrite hint must be applyable: {rewrite}"
    );
    let apply_args = rewrite["apply"]["arguments"].clone();
    assert!(
        apply_args["expect_hashes"]
            .as_object()
            .is_some_and(|hashes| hashes.contains_key("src/lib.rs:new")),
        "{apply_args}"
    );
    // Changing the hinted function must refuse the apply before any write.
    fs::write(
        &file,
        after.replace("let mut total = 0;", "let mut total = 2;"),
    )
    .expect("tamper");
    let stale = call(2, "change", apply_args.clone());
    assert_eq!(stale["result"]["isError"], true, "{stale:?}");
    let text = stale["result"]["content"][0]["text"].as_str().unwrap_or("");
    assert!(text.contains("stale_hint"), "{text}");
    assert!(
        fs::read_to_string(&file)
            .expect("file")
            .contains("let mut total = 2;"),
        "a stale hint must not write"
    );
    // Restore the intended after-image, commit it, and apply the hint through
    // the same `change` tool; only the anchored function is rewritten.
    fs::write(&file, after).expect("restore after");
    assert!(git(&root, &["add", "src/lib.rs"]).status.success());
    assert!(
        git(
            &root,
            &[
                "-c",
                "user.email=fixture@example.com",
                "-c",
                "user.name=fixture",
                "commit",
                "-q",
                "-m",
                "after",
            ],
        )
        .status
        .success()
    );
    let applied = call(3, "change", apply_args);
    assert_eq!(applied["result"]["isError"], false, "{applied:?}");
    let final_source = fs::read_to_string(&file).expect("final source");
    let old_slice = rheo_reason::code_source::function_slice(&final_source, "old").expect("old");
    let new_slice = rheo_reason::code_source::function_slice(&final_source, "new").expect("new");
    assert!(old_slice.contains("let mut total = 0;"), "{old_slice}");
    assert!(
        new_slice.contains("values.iter().copied().sum()"),
        "{new_slice}"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn change_previews_an_edit_and_writes_with_an_actual_undo_backup() {
    let root = scratch("change-edit");
    fs::create_dir_all(root.join("src")).expect("src");
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"change_preview_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let file = root.join("src/lib.rs");
    fs::write(&file, BEFORE).expect("before");
    assert!(git(&root, &["init", "-q"]).status.success());
    assert!(git(&root, &["add", "."]).status.success());
    assert!(
        git(
            &root,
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
        )
        .status
        .success()
    );
    let call = |id: u32, arguments: Value| -> Value {
        let mut child = Command::new(binary())
            .args(["mcp", "serve"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        let request = json!({
            "jsonrpc":"2.0",
            "id":id,
            "method":"tools/call",
            "params":{"name":"change","arguments":arguments}
        });
        writeln!(stdin, "{request}").expect("write");
        drop(stdin);
        let output = child.wait_with_output().expect("mcp output");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str(line).expect("json response"))
            .find(|response: &Value| response["id"] == id)
            .expect("response")
    };
    let preview = call(
        1,
        json!({
            "path":"src/lib.rs",
            "content":AFTER,
            "intent":"replace count with sum",
            "root":root.to_string_lossy()
        }),
    );
    assert_eq!(preview["result"]["isError"], false, "{preview:?}");
    let preview_text = preview["result"]["content"][0]["text"]
        .as_str()
        .expect("preview text");
    assert!(preview_text.contains("status: preview"), "{preview_text}");
    assert!(
        preview_text.contains("intent: replace count with sum"),
        "{preview_text}"
    );
    assert!(
        preview_text.contains("--- a/src/lib.rs:total"),
        "{preview_text}"
    );
    assert!(
        preview_text.contains("--- rheo report ---"),
        "{preview_text}"
    );
    assert!(preview_text.contains("oracle: kind="), "{preview_text}");
    assert!(preview_text.contains("diff: +"), "{preview_text}");
    assert_eq!(fs::read_to_string(&file).expect("before"), BEFORE);

    let write = call(
        2,
        json!({
            "path":"src/lib.rs",
            "content":AFTER,
            "intent":"replace count with sum",
            "write":true,
            "root":root.to_string_lossy()
        }),
    );
    assert_eq!(write["result"]["isError"], false, "{write:?}");
    let write_text = write["result"]["content"][0]["text"]
        .as_str()
        .expect("write text");
    assert!(write_text.contains("status: written"), "{write_text}");
    assert!(
        write_text.contains("intent: replace count with sum"),
        "{write_text}"
    );
    assert!(write_text.contains("test: cargo test"), "{write_text}");
    assert!(
        write_text.contains("restore: rheo undo --root"),
        "{write_text}"
    );
    assert!(write_text.contains("plan receipt:"), "{write_text}");
    assert!(
        write_text.contains("follow-up (read-only, not applied):"),
        "{write_text}"
    );
    assert!(write_text.contains("--- rheo report ---"), "{write_text}");
    assert!(
        write_text.contains("oracle: kind=code outcome=passed"),
        "{write_text}"
    );
    assert!(write_text.contains("cwd:"), "{write_text}");
    assert!(write_text.contains("diff: +"), "{write_text}");
    assert_eq!(
        write["result"]["structuredContent"]["follow_up"]["applied"], false,
        "{write:?}"
    );
    assert_eq!(
        write["result"]["structuredContent"]["intent"], "replace count with sum",
        "{write:?}"
    );
    let report = &write["result"]["structuredContent"]["report"];
    assert_eq!(report["oracle"]["kind"], "code", "{report:?}");
    assert_eq!(report["oracle"]["test_source"], "derived", "{report:?}");
    assert_eq!(report["oracle"]["red_before"], "confirmed", "{report:?}");
    assert!(report["receipt"]["plan_id"].is_string(), "{report:?}");
    assert!(
        report["next"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["action"] == "undo")),
        "{report:?}"
    );
    let backup = write_text
        .lines()
        .find_map(|line| line.strip_prefix("backup: "))
        .expect("backup line");
    assert!(
        Path::new(backup).is_dir(),
        "backup should be the actual undo directory: {backup}"
    );
    assert!(backup.contains(".rheo/undo/"), "{backup}");
    let receipt = write_text
        .lines()
        .find_map(|line| line.strip_prefix("receipt: "))
        .expect("receipt line");
    let receipt: Value =
        serde_json::from_str(&fs::read_to_string(receipt).expect("receipt")).expect("json");
    assert_eq!(receipt["intent"], "replace count with sum", "{receipt}");
    assert_eq!(fs::read_to_string(&file).expect("after"), AFTER);
    let _ = fs::remove_dir_all(&root);
}
