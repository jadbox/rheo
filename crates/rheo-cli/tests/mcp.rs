//! `rheo-mcp` is a stdio MCP server over the shipped CLI. The tool names are
//! prefixed `rheo_`; a read-only report is the smoke test.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[test]
fn the_mcp_server_lists_and_calls_rheo_tools() {
    let root = rheo_host::test_support::temp_crate("rheo-mcp", &[]);
    std::fs::create_dir_all(root.join("src")).expect("src");
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"mcp_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    std::fs::write(
        root.join("src/lib.rs"),
        "pub fn count(text: &str) -> usize {\n    let trimmed = text.trim();\n    trimmed.parse::<usize>().unwrap_or(0)\n}\n",
    )
    .expect("source");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{
                "name":"ask",
                "arguments":{"question":"report .","root":root.to_string_lossy()}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":4,
            "method":"tools/call",
            "params":{
                "name":"summarize",
                "arguments":{"path":"src/lib.rs","root":root.to_string_lossy()}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":5,
            "method":"tools/call",
            "params":{
                "name":"optimize",
                "arguments":{"target":"src/lib.rs","root":root.to_string_lossy()}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":6,
            "method":"tools/call",
            "params":{
                "name":"read_image",
                "arguments":{"path":"missing-image.png"}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":7,
            "method":"tools/call",
            "params":{
                "name":"help",
                "arguments":{}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":8,
            "method":"tools/call",
            "params":{
                "name":"review",
                "arguments":{
                    "path":"src/lib.rs",
                    "mode":"audit",
                    "root":root.to_string_lossy()
                }
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":9,
            "method":"tools/call",
            "params":{
                "name":"review",
                "arguments":{
                    "path":"src/lib.rs",
                    "mode":"check",
                    "function":"count",
                    "root":root.to_string_lossy()
                }
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let initialize = responses
        .iter()
        .find(|response| response["id"] == 1)
        .expect("initialize");
    assert_eq!(initialize["result"]["serverInfo"]["name"], "rheo");
    let tools = responses
        .iter()
        .find(|response| response["id"] == 2)
        .expect("tools")["result"]["tools"]
        .as_array()
        .expect("tools array")
        .clone();
    let advertised: Vec<&str> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert_eq!(
        advertised,
        vec![
            "help",
            "read",
            "grep",
            "ask",
            "review",
            "change",
            "write",
            "optimize",
            "generate_code",
            "gate",
            "undo",
            "inspect_image",
            "inspect_video",
        ],
        "{tools:?}"
    );
    for hidden in ["edit", "summarize", "move", "verify", "rheo-help"] {
        assert!(
            !advertised.contains(&hidden),
            "hidden alias `{hidden}` must not be advertised: {advertised:?}"
        );
    }
    let call = responses
        .iter()
        .find(|response| response["id"] == 3)
        .expect("call");
    assert_eq!(call["result"]["isError"], false, "{call:?}");
    let text = call["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    assert!(text.contains("bodies:"), "{text}");
    let summary = responses
        .iter()
        .find(|response| response["id"] == 4)
        .expect("summarize")["result"]["content"][0]["text"]
        .as_str()
        .expect("summary text");
    assert!(summary.contains("code summary:"), "{summary}");
    let optimized = responses
        .iter()
        .find(|response| response["id"] == 5)
        .expect("optimize")["result"]["content"][0]["text"]
        .as_str()
        .expect("optimize text");
    assert!(optimized.contains("rewrite proposed"), "{optimized}");
    let alias = responses
        .iter()
        .find(|response| response["id"] == 6)
        .expect("read_image alias");
    let alias_error = alias["error"]["message"].as_str().unwrap_or_default();
    assert!(
        alias_error.contains("vision source not found"),
        "read_image did not dispatch to inspect_image: {alias:?}"
    );
    let help = responses
        .iter()
        .find(|response| response["id"] == 7)
        .expect("help");
    assert_eq!(help["result"]["isError"], false, "{help:?}");
    let help_text = help["result"]["content"][0]["text"]
        .as_str()
        .expect("help text");
    let mut lines = help_text.lines();
    let first = lines.next().expect("git hash line");
    let hash = first.strip_prefix("git ").expect("git hash prefix");
    assert!(
        hash == "unknown" || (hash.len() == 40 && hash.chars().all(|ch| ch.is_ascii_hexdigit())),
        "expected a git hash or unknown, got `{first}`"
    );
    let second = lines.next().expect("version line");
    assert!(second.starts_with("rheo "), "{second}");
    assert!(help_text.contains("# Rheo — the Language Derivation Engine (LDE)"));
    assert!(help_text.contains("`help`"));
    let review = responses
        .iter()
        .find(|response| response["id"] == 8)
        .expect("review audit");
    assert_eq!(review["result"]["isError"], false, "{review:?}");
    let review_text = review["result"]["content"][0]["text"]
        .as_str()
        .expect("review audit text");
    assert!(
        review_text.contains("1 functions, 1 explained"),
        "{review_text}"
    );
    let checked = responses
        .iter()
        .find(|response| response["id"] == 9)
        .expect("review check");
    assert_eq!(checked["result"]["isError"], false, "{checked:?}");
    let checked_text = checked["result"]["content"][0]["text"]
        .as_str()
        .expect("review check text");
    assert!(checked_text.contains("exact"), "{checked_text}");
    assert!(checked_text.contains("tests not run"), "{checked_text}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn generate_code_previews_clarifies_and_writes_through_the_gate() {
    let document = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .join("crates/rheo-code/tests/fixtures/pacman.md");
    let preview_root =
        std::env::temp_dir().join(format!("rheo-mcp-preview-{}", std::process::id()));
    let write_root = std::env::temp_dir().join(format!("rheo-mcp-write-{}", std::process::id()));
    for root in [&preview_root, &write_root] {
        let _ = std::fs::remove_dir_all(root);
        std::fs::create_dir_all(root).expect("root");
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{
                "name":"generate_code",
                "arguments":{
                    "document":document.to_string_lossy(),
                    "root":preview_root.to_string_lossy()
                }
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":4,
            "method":"tools/call",
            "params":{
                "name":"generate_code",
                "arguments":{
                    "prompt":"build me a game",
                    "root":preview_root.to_string_lossy()
                }
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":5,
            "method":"tools/call",
            "params":{
                "name":"generate_code",
                "arguments":{
                    "document":document.to_string_lossy(),
                    "root":write_root.to_string_lossy(),
                    "write":true
                }
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let tools = responses
        .iter()
        .find(|response| response["id"] == 2)
        .expect("tools")["result"]["tools"]
        .as_array()
        .expect("tools array")
        .clone();
    let tool = tools
        .iter()
        .find(|tool| tool["name"] == "generate_code")
        .unwrap_or_else(|| panic!("missing generate_code: {tools:?}"));
    let properties = tool["inputSchema"]["properties"]
        .as_object()
        .expect("properties");
    for key in ["document", "prompt", "root", "write"] {
        assert!(properties.contains_key(key), "missing {key}: {tool:?}");
    }

    let preview = responses
        .iter()
        .find(|response| response["id"] == 3)
        .expect("preview");
    assert_eq!(preview["result"]["isError"], false, "{preview:?}");
    let preview_text = preview["result"]["content"][0]["text"]
        .as_str()
        .expect("preview text");
    assert!(preview_text.contains("status: preview"), "{preview_text}");
    let preview_json = &preview["result"]["structuredContent"];
    assert_eq!(preview_json["status"], "preview", "{preview_json}");
    assert_eq!(
        preview_json["changes"].as_array().expect("changes").len(),
        1
    );
    assert!(
        preview_json["changes"][0]["spec"]["sentence"]
            .as_str()
            .is_some_and(|sentence| sentence.contains("20x20 maze"))
    );
    assert!(preview_json["receipt"].is_null());
    assert_eq!(std::fs::read_dir(&preview_root).expect("root").count(), 0);

    let clarify = responses
        .iter()
        .find(|response| response["id"] == 4)
        .expect("clarify");
    assert_eq!(clarify["result"]["isError"], true, "{clarify:?}");
    let clarify_text = clarify["result"]["content"][0]["text"]
        .as_str()
        .expect("clarify text");
    assert!(clarify_text.contains("clarify"), "{clarify_text}");
    let clarify_json = &clarify["result"]["structuredContent"];
    assert_eq!(clarify_json["status"], "clarify", "{clarify_json}");
    assert!(
        clarify_json["clarify"]
            .as_str()
            .is_some_and(|text| !text.is_empty())
    );

    let written = responses
        .iter()
        .find(|response| response["id"] == 5)
        .expect("written");
    assert_eq!(written["result"]["isError"], false, "{written:?}");
    let written_text = written["result"]["content"][0]["text"]
        .as_str()
        .expect("written text");
    assert!(written_text.contains("status: written"), "{written_text}");
    let written_json = &written["result"]["structuredContent"];
    assert_eq!(written_json["status"], "written", "{written_json}");
    assert!(written_json["receipt"]["applied"].is_array());
    assert!(write_root.join("Cargo.toml").is_file());
    assert!(write_root.join("src/main.rs").is_file());
    let _ = std::fs::remove_dir_all(&preview_root);
    let _ = std::fs::remove_dir_all(&write_root);
}

#[test]
fn the_usage_log_keeps_only_the_current_day() {
    let dir = std::env::temp_dir().join(format!("rheo-mcp-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    let log = dir.join("usage.jsonl");
    std::fs::write(&log, "{\"ts\":1,\"tool\":\"yesterday\"}\n").expect("old log");
    let stale = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 86_400);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&log)
        .expect("log");
    file.set_times(std::fs::FileTimes::new().set_modified(stale))
        .expect("mtime");
    drop(file);

    let root = rheo_host::test_support::temp_crate("rheo-mcp-log", &[]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", &log)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"ask",
                "arguments":{"question":"report .","root":root.to_string_lossy()}
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let _ = child.wait_with_output().expect("rheo-mcp output");

    let lines: Vec<Value> = std::fs::read_to_string(&log)
        .expect("log")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json row"))
        .collect();
    assert_eq!(lines.len(), 1, "only today survives: {lines:?}");
    assert_eq!(lines[0]["tool"], "ask", "{lines:?}");
    assert_ne!(lines[0]["ts"], 1, "{lines:?}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rheo_write_refuses_a_contradicting_prose_claim() {
    let root = rheo_host::test_support::temp_crate("rheo-mcp-prose", &[]);
    let doc = root.join("doc.md");
    std::fs::write(&doc, "The door is open.\n").expect("doc");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let request = json!({
        "jsonrpc":"2.0",
        "id":1,
        "method":"tools/call",
        "params":{
            "name":"rheo_write",
            "arguments":{
                "path": doc.to_string_lossy(),
                "content": "The door is open.\n\nThe door is not open.\n"
            }
        }
    });
    writeln!(stdin, "{request}").expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .next()
        .expect("response");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    if text.contains("no WordNet found") {
        assert!(
            std::env::var_os("RHEO_REQUIRE_INPUTS").is_none(),
            "prose write: {text}"
        );
        return;
    }
    assert_eq!(response["result"]["isError"], true, "{response:?}");
    assert!(text.contains("refused"), "{text}");
    assert!(text.contains("candidate:"), "{text}");
    assert!(text.contains("next:"), "{text}");
    assert_eq!(
        std::fs::read_to_string(&doc).unwrap(),
        "The door is open.\n",
        "a refused claim writes nothing"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn rheo_write_attests_a_doc_that_arrives_with_the_body() {
    let dir = git_crate("whole-file");
    let file = dir.join("src/lib.rs");
    let content = "/// Step moves the player one cell.\npub fn step(player: &mut i32) {\n    *player += 1;\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn moves() {\n        let mut player = 0;\n        super::step(&mut player);\n        assert_eq!(player, 1);\n    }\n}\n";
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let request = json!({
        "jsonrpc":"2.0",
        "id":1,
        "method":"tools/call",
        "params":{
            "name":"rheo_write",
            "arguments":{
                "path": file.to_string_lossy(),
                "content": content,
                "root": dir.to_string_lossy()
            }
        }
    });
    writeln!(stdin, "{request}").expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .next()
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response:?}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("written"), "{text}");
    assert!(text.contains("self-attested"), "{text}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), content);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_doc_write_returns_changed_units_and_hints_and_gates_section_hashes() {
    let dir = git_crate("doc-followup");
    let doc = dir.join("doc.md");
    let before = "# Install\n\nRun the old step.\n\nSee [guide](missing.md).\n";
    let after = "# Install\n\nRun the step.\n\nSee [guide](missing.md) and [jump](#nowhere).\n\n# Install\n\nunfinished line\n";
    std::fs::write(&doc, before).expect("doc");
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .expect("git")
    };
    assert!(git(&["add", "doc.md"]).status.success());
    assert!(
        git(&[
            "-c",
            "user.email=fixture@example.com",
            "-c",
            "user.name=fixture",
            "commit",
            "-q",
            "-m",
            "doc",
        ])
        .status
        .success()
    );
    let section_text = before.trim_end();
    let good_hash = rheo_host::session::content_digest(section_text.as_bytes());
    let root = dir.to_string_lossy().to_string();
    let run = |request: Value| -> Value {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .args(["mcp", "serve"])
            .env("RHEO_MCP_LOG", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rheo-mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        for item in [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
            request,
        ] {
            writeln!(stdin, "{item}").expect("write request");
        }
        drop(stdin);
        let output = child.wait_with_output().expect("rheo-mcp output");
        let stdout = String::from_utf8_lossy(&output.stdout);
        stdout
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str::<Value>(line).expect("json response"))
            .find(|response| response["id"] == 2)
            .expect("response")
    };
    let stale = run(json!({
        "jsonrpc":"2.0",
        "id":2,
        "method":"tools/call",
        "params":{
            "name":"change",
            "arguments":{
                "path":"doc.md",
                "content": after,
                "root": root,
                "write": true,
                "expect_hashes": {"doc.md#install": "0000000000000000"}
            }
        }
    }));
    assert_eq!(stale["result"]["isError"], true, "{stale}");
    assert_eq!(
        stale["result"]["structuredContent"]["error_code"], "stale_hint",
        "{stale}"
    );
    let stale_text = stale["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(stale_text.contains("doc.md#install"), "{stale_text}");
    assert!(
        stale_text.contains("not a section") || stale_text.contains("stale_hint"),
        "{stale_text}"
    );
    assert_eq!(std::fs::read_to_string(&doc).unwrap(), before);

    let write = run(json!({
        "jsonrpc":"2.0",
        "id":2,
        "method":"tools/call",
        "params":{
            "name":"change",
            "arguments":{
                "path":"doc.md",
                "content": after,
                "root": root,
                "write": true,
                "expect_hashes": {"doc.md#install": good_hash}
            }
        }
    }));
    let text = write["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    if text.contains("no WordNet found") {
        assert!(
            std::env::var_os("RHEO_REQUIRE_INPUTS").is_none(),
            "doc write: {text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    assert_eq!(write["result"]["isError"], false, "{write}");
    assert!(text.contains("status: written"), "{text}");
    let structured = &write["result"]["structuredContent"];
    let units = structured["changed_units"]
        .as_array()
        .unwrap_or_else(|| panic!("missing changed_units: {structured}"));
    assert!(
        units
            .iter()
            .any(|unit| unit["key"] == "doc.md#install" && unit["kind"] == "section"),
        "{units:?}"
    );
    let follow = &structured["follow_up"];
    assert_eq!(follow["applied"], false, "{follow}");
    let hints = follow["hints"].as_array().expect("hints");
    assert!(
        hints
            .iter()
            .any(|hint| { hint["kind"] == "broken_link" && hint["target"] == "missing.md" }),
        "{hints:?}"
    );
    assert!(
        hints.iter().any(|hint| hint["kind"] == "unparsed_claim"),
        "{hints:?}"
    );
    assert!(
        hints
            .iter()
            .filter(|hint| hint["kind"] == "unparsed_claim")
            .all(|hint| !matches!(
                hint["detail"].as_str(),
                Some(
                    "heading"
                        | "noun phrase, not a clause"
                        | "table row"
                        | "code fence"
                        | "horizontal rule"
                )
            )),
        "structural skips are not follow-up claims: {hints:?}"
    );
    assert!(
        hints.iter().any(|hint| hint["kind"] == "duplicate_heading"),
        "{hints:?}"
    );
    assert!(
        hints
            .iter()
            .any(|hint| hint["kind"] == "stale_anchor" && hint["target"] == "#nowhere"),
        "{hints:?}"
    );
    assert_eq!(
        structured["report"]["receipt"]["file"], "doc.md",
        "{structured}"
    );
    assert_eq!(
        structured["report"]["oracle"]["kind"], "prose",
        "{structured}"
    );
    assert!(
        structured["report"]["receipt"]["plan_id"].is_string(),
        "{structured}"
    );
    assert!(
        structured["report"]["next"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["action"] == "verify")),
        "{structured}"
    );
    assert!(structured.get("body").is_none(), "{structured}");
    assert!(structured.get("oracle").is_none(), "{structured}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn doc_follow_up_scopes_hints_to_changed_sections() {
    let dir = git_crate("doc-followup-scope");
    let doc = dir.join("doc.md");
    let before = "# Keep\n\nSee [old](missing-old.md).\n\n# Change\n\nOld wording.\n";
    let after = "# Keep\n\nSee [old](missing-old.md).\n\n# Change\n\nNew wording.\n\nSee [new](missing-new.md).\n";
    std::fs::write(&doc, before).expect("doc");
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .expect("git")
    };
    assert!(git(&["add", "doc.md"]).status.success());
    assert!(
        git(&[
            "-c",
            "user.email=fixture@example.com",
            "-c",
            "user.name=fixture",
            "commit",
            "-q",
            "-m",
            "doc",
        ])
        .status
        .success()
    );
    let root = dir.to_string_lossy().to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"change",
                "arguments":{
                    "path":"doc.md",
                    "content": after,
                    "root": root,
                    "write": true
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .next()
        .expect("response");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    if text.contains("no WordNet found") {
        assert!(
            std::env::var_os("RHEO_REQUIRE_INPUTS").is_none(),
            "doc scoped follow-up: {text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    assert_eq!(response["result"]["isError"], false, "{response}");
    let hints = response["result"]["structuredContent"]["follow_up"]["hints"]
        .as_array()
        .expect("hints");
    assert!(
        hints.iter().any(|hint| hint["target"] == "missing-new.md"),
        "broken link in the changed section must still be reported: {hints:?}"
    );
    assert!(
        !hints.iter().any(|hint| hint["target"] == "missing-old.md"),
        "pre-existing link in an unchanged section must not be re-emitted: {hints:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_run_task_distill_and_compare_end_to_end() {
    let dir = git_crate("mcp-v16-holon");
    std::fs::create_dir_all(dir.join("models")).expect("models");
    let tasks_path = dir.join("tasks.md");
    std::fs::write(
        &tasks_path,
        "# Tasks\n\n- `[ ]` **T1 — Pass check.** Run ok. Falsifier: `true`.\n- `[ ]` **T2 — Fail check.** Run fail. Falsifier: `false`.\n",
    )
    .expect("tasks");
    std::fs::write(
        dir.join("left.md"),
        "The cache is bounded.\nThe gate is enabled.\n",
    )
    .expect("left");
    std::fs::write(
        dir.join("right.md"),
        "The cache is bounded.\nThe gate is not enabled.\n",
    )
    .expect("right");
    let root = dir.to_string_lossy().to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{"name":"run_task","arguments":{"root":root,"id":"T1","write":false,"json":true}}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{"name":"run_task","arguments":{"root":root,"id":"T1","write":true,"json":true}}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{"name":"run_task","arguments":{"root":root,"id":"T2","write":true,"json":true}}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":4,
            "method":"tools/call",
            "params":{"name":"distill","arguments":{
                "root":root,
                "code":"E0425",
                "target":"secret_alpha.rs",
                "action":"snapshot_files",
                "arg":"overlay(secret_alpha.rs)",
                "party":"alice",
                "json":true
            }}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":5,
            "method":"tools/call",
            "params":{"name":"compare","arguments":{"root":root,"left":"left.md","right":"right.md","json":true}}
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    assert_eq!(responses.len(), 5, "{responses:?}");
    assert_eq!(
        responses[0]["result"]["structuredContent"]["status"],
        "preview"
    );
    assert_eq!(
        responses[1]["result"]["structuredContent"]["status"],
        "passed"
    );
    assert_eq!(
        responses[2]["result"]["structuredContent"]["status"],
        "failed"
    );
    let updated_tasks = std::fs::read_to_string(&tasks_path).expect("read tasks");
    assert!(updated_tasks.contains("- `[x]` **T1"), "{updated_tasks}");
    assert!(updated_tasks.contains("- `[~]` **T2"), "{updated_tasks}");

    let distill = &responses[3]["result"]["structuredContent"];
    assert_eq!(distill["action_template"], "overlay(?file)", "{distill}");
    assert!(!distill.to_string().contains("secret_alpha"), "{distill}");

    let cmp = &responses[4]["result"]["structuredContent"];
    assert_eq!(
        cmp["constructive"].as_array().map(Vec::len),
        Some(1),
        "{cmp}"
    );
    assert_eq!(
        cmp["destructive"].as_array().map(Vec::len),
        Some(1),
        "{cmp}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_run_task_batch_and_distill_recall_with_alias() {
    let dir = git_crate("mcp-v16-batch");
    std::fs::create_dir_all(dir.join("models")).expect("models");
    std::fs::write(dir.join("note.txt"), "alpha beta\n").expect("note");
    std::fs::write(
        dir.join("tasks.md"),
        "- `[ ]` **T1 — Replace.** Action: replace note.txt \"beta\" -> \"gamma\". Falsifier: `true`.\n\
         - `[ ]` **T2 — Distill.** Action: distill code=E0425 target=dirty_x.rs action=snapshot_files arg=overlay(dirty_x.rs).\n",
    )
    .expect("tasks");
    let root = dir.to_string_lossy().to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{"name":"run_task","arguments":{"root":root,"all":true,"write":true,"party":"alice","json":true}}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{"name":"remember_fix","arguments":{"root":root,"mode":"recall","party":"alice","json":true}}
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    assert_eq!(responses.len(), 2, "{responses:?}");
    let batch = &responses[0]["result"]["structuredContent"];
    assert_eq!(batch["passed"], 2, "{batch}");
    assert_eq!(
        std::fs::read_to_string(dir.join("note.txt")).unwrap(),
        "alpha gamma\n"
    );
    let recall = &responses[1]["result"]["structuredContent"];
    assert_eq!(recall["count"], 1, "{recall}");
    assert_eq!(
        recall["rules"][0]["action_template"], "overlay(?file)",
        "{recall}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_records_and_recalls_one_shot_operator_chain_on_repeated_refusal() {
    let dir = git_crate("mcp-op-chain");
    std::fs::create_dir_all(dir.join("models")).expect("models");
    let root = dir.to_string_lossy().to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{"name":"read","arguments":{"path":"src/missing.rs","root":root}}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{"name":"read","arguments":{"path":"src/lib.rs","root":root}}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{"name":"read","arguments":{"path":"src/missing.rs","root":root}}
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    assert_eq!(responses.len(), 3, "{responses:?}");
    assert_eq!(responses[0]["result"]["isError"], true);
    assert_eq!(responses[1]["result"]["isError"], false);
    assert_eq!(responses[2]["result"]["isError"], true);
    let third = &responses[2]["result"];
    let recalled = third["structuredContent"]["recalled_chain"]
        .as_array()
        .unwrap_or_else(|| panic!("expected recalled_chain: {third}"));
    assert_eq!(
        recalled,
        &vec![json!("read:refused"), json!("read:verified")],
        "{recalled:?}"
    );
    let text = third["content"][0]["text"].as_str().unwrap_or_default();
    assert!(
        text.contains("recalled next: read:refused -> read:verified"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_attach_grounded_guidance_and_emit_a_blinded_episode() {
    let dir = git_crate("guidance-mcp");
    std::fs::create_dir_all(dir.join("models")).expect("models");
    let root = dir.to_string_lossy().to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"review",
                "arguments":{"path":"src/lib.rs","mode":"audit","root":root}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"read",
                "arguments":{"path":"src/lib.rs","root":root}
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    assert_eq!(responses.len(), 2, "{responses:?}");
    for response in &responses {
        assert_eq!(response["result"]["isError"], false, "{response}");
        let structured = &response["result"]["structuredContent"];
        assert!(
            structured.get("insights").is_some(),
            "missing insights field: {structured}"
        );
        if let Some(follow) = structured
            .get("suggested_follow_ups")
            .and_then(Value::as_array)
        {
            assert!(follow.len() <= 3, "{follow:?}");
            for text in follow.iter().filter_map(Value::as_str) {
                assert!(
                    rheo_effect::response::render::check_data_register(text).is_ok(),
                    "non-Data guidance: {text}"
                );
                assert!(
                    !text.contains("I'm") && !text.contains("certainly"),
                    "{text}"
                );
            }
        }
    }
    let episodes =
        std::fs::read_to_string(dir.join("models/episodes.jsonl")).expect("blinded episode stream");
    assert!(
        !episodes.contains("src/lib.rs") && !episodes.contains("lib.rs"),
        "episode leaked path: {episodes}"
    );
    assert!(episodes.lines().count() >= 2, "{episodes}");
    assert!(
        episodes.contains("\"active_forms\":[\"tool:"),
        "expected populated active_forms in episodes: {episodes}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_mcp_preview_returns_a_structured_plan_without_writing() {
    let dir = git_crate("preview-report");
    let file = dir.join("src/lib.rs");
    let before = std::fs::read_to_string(&file).expect("before");
    let after = "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sum() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n";
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for item in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"change",
                "arguments":{
                    "path":"src/lib.rs",
                    "content": after,
                    "goal": "total returns the sum of values",
                    "root": dir.to_string_lossy(),
                    "write": false
                }
            }
        }),
    ] {
        writeln!(stdin, "{item}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str::<Value>(line).expect("json response"))
        .find(|response| response["id"] == 2)
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let structured = &response["result"]["structuredContent"];
    assert_eq!(structured["status"], "preview", "{structured}");
    let units = structured["changed_units"]
        .as_array()
        .unwrap_or_else(|| panic!("preview changed_units: {structured}"));
    assert!(
        units
            .iter()
            .any(|unit| unit["kind"] == "function" && unit["name"] == "total"),
        "{units:?}"
    );
    assert!(
        structured["checks"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{structured}"
    );
    assert_eq!(
        structured["report"]["oracle"]["planned"], true,
        "{structured}"
    );
    assert!(
        structured["report"]["diff_summary"]["added"]
            .as_u64()
            .unwrap_or(0)
            > 0,
        "{structured}"
    );
    assert!(
        structured["report"]["next"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["action"] == "apply")),
        "{structured}"
    );
    assert!(structured.get("body").is_none(), "{structured}");
    assert!(structured.get("accepted").is_none(), "{structured}");
    assert!(structured.get("next").is_none(), "{structured}");
    assert_eq!(std::fs::read_to_string(&file).expect("file"), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_mcp_preview_diff_shows_visibility_and_counts_the_whole_file_change() {
    let dir = git_crate("preview-full-diff");
    let file = dir.join("src/lib.rs");
    let before = std::fs::read_to_string(&file).expect("before");
    let after = before
        .replacen(
            "}\n\n#[cfg(test)]",
            "}\n\n/// Returns the product of values.\npub fn product(values: &[i64]) -> i64 {\n    values.iter().product()\n}\n\n#[cfg(test)]",
            1,
        )
        .replacen(
            "    #[test]\n    fn count() {\n        assert_eq!(super::total(&[1, 2]), 2);\n    }\n}",
            "    #[test]\n    fn count() {\n        assert_eq!(super::total(&[1, 2]), 2);\n    }\n\n    #[test]\n    fn product_multiplies() {\n        assert_eq!(super::product(&[2, 3, 4]), 24);\n    }\n}",
            1,
        );
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for item in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"change",
                "arguments":{
                    "path":"src/lib.rs",
                    "content": after,
                    "root": dir.to_string_lossy(),
                    "write": false
                }
            }
        }),
    ] {
        writeln!(stdin, "{item}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str::<Value>(line).expect("json response"))
        .find(|response| response["id"] == 2)
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let structured = &response["result"]["structuredContent"];
    let diff = structured["diff"].as_str().expect("diff");
    assert!(
        diff.contains("+/// Returns the product of values."),
        "{diff}"
    );
    assert!(diff.contains("+pub fn product"), "{diff}");
    assert_eq!(
        structured["report"]["diff_summary"]["added"], 10,
        "{structured}"
    );
    assert_eq!(
        structured["report"]["diff_summary"]["removed"], 0,
        "{structured}"
    );
    assert!(
        structured["checks"].as_array().is_some_and(|rows| rows
            .iter()
            .any(|row| { row["name"] == "product" && row["status"] == "proved" })),
        "product doc should prove `values.iter().product()`: {structured}"
    );
    assert!(
        structured["report"]["warnings"]
            .as_array()
            .is_some_and(|rows| rows.is_empty()),
        "{structured}"
    );
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("preview text");
    assert!(text.contains("file: src/lib.rs"), "{text}");
    assert!(text.contains("--- rheo report ---"), "{text}");
    assert!(text.contains("diff: +10/-0"), "{text}");
    let tips = structured["report"]["tips"].as_array().expect("tips");
    assert!(
        !tips.iter().any(|tip| tip["text"]
            .as_str()
            .is_some_and(|text| text.contains("expect_hashes"))),
        "{tips:?}"
    );
    assert_eq!(std::fs::read_to_string(&file).expect("file"), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_transport_refuses_bad_input_and_a_notification_has_no_response() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for line in [
        r#"{"jsonrpc":"2.0","id":1,"method":"unknown"}"#,
        r#"not json"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"rheo_write","arguments":{}}}"#,
    ] {
        writeln!(stdin, "{line}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    assert_eq!(
        responses.len(),
        3,
        "the notification must not answer: {responses:?}"
    );
    assert!(
        responses
            .iter()
            .any(|response| response["id"] == 1 && response["error"].is_object()),
        "{responses:?}"
    );
    assert!(
        responses
            .iter()
            .any(|response| response["id"].is_null() && response["error"].is_object()),
        "{responses:?}"
    );
    assert!(
        responses
            .iter()
            .any(|response| response["id"] == 2 && response["error"].is_object()),
        "{responses:?}"
    );
}

#[test]
fn a_hung_child_is_a_named_timeout() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("rheo-mcp-hang-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let script = dir.join("hang.sh");
    std::fs::write(&script, "#!/bin/sh\nexec sleep 60\n").expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");

    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_BIN", &script)
        .env("RHEO_MCP_TIMEOUT_SECS", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let request = json!({
        "jsonrpc":"2.0",
        "id":1,
        "method":"tools/call",
        "params":{"name":"rheo_ask","arguments":{"question":"report ."}}
    });
    writeln!(stdin, "{request}").expect("write request");
    let started = std::time::Instant::now();
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let elapsed = started.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "the server returned: {elapsed:?}"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .next()
        .expect("response");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .expect("text content");
    assert_eq!(response["result"]["isError"], true, "{response:?}");
    assert!(text.contains("timeout"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_write_accepts_valid_json_and_refuses_a_malformed_document() {
    let dir = std::env::temp_dir().join(format!("rheo-mcp-json-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("config.json");
    std::fs::write(&file, "{\"a\":1}\n").expect("config");

    let call = |content: &str| -> (bool, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .args(["mcp", "serve"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rheo-mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        let request = json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_write",
                "arguments":{
                    "path":"config.json",
                    "content":content,
                    "root":dir.to_string_lossy()
                }
            }
        });
        writeln!(stdin, "{request}").expect("write request");
        drop(stdin);
        let output = child.wait_with_output().expect("rheo-mcp output");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let response: Value = stdout
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str(line).expect("json response"))
            .next()
            .expect("response");
        let is_error = response["result"]["isError"].as_bool().unwrap_or(false);
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        (is_error, text)
    };

    let (error, text) = call("{\"a\":2}");
    assert!(!error, "{text}");
    assert!(text.contains("written"), "{text}");
    let (error, text) = call("{\"a\":2,}");
    assert!(error, "{text}");
    assert!(text.contains("invalid JSON"), "{text}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"a\":2}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_structured_write_reports_path_units_and_guards_path_hashes() {
    let dir = std::env::temp_dir().join(format!("rheo-mcp-json-path-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("config.json");
    std::fs::write(&file, "{\"a\":1}\n").expect("config");
    let expected = rheo_host::session::content_digest(b"1");
    let root = dir.to_string_lossy().to_string();
    let request = json!({
        "jsonrpc":"2.0",
        "id":1,
        "method":"tools/call",
        "params":{
            "name":"change",
            "arguments":{
                "path":"config.json",
                "content":"{\"a\":1,\"b\":2}",
                "root": root,
                "write": true,
                "expect_hashes":{"config.json:$.a": expected}
            }
        }
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(stdin, "{request}").expect("write");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .next()
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let structured = &response["result"]["structuredContent"];
    let units = structured["changed_units"]
        .as_array()
        .unwrap_or_else(|| panic!("path units: {structured}"));
    assert!(
        units
            .iter()
            .any(|unit| unit["kind"] == "path" && unit["name"] == "$.b"),
        "{units:?}"
    );
    assert_eq!(
        structured["report"]["oracle"]["kind"], "json",
        "{structured}"
    );
    assert!(
        structured["report"]["receipt"]["plan_id"].is_string(),
        "{structured}"
    );
    assert!(
        structured["report"]["next"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{structured}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{\"a\":1,\"b\":2}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_argument_is_invalid_params_not_an_unknown_method() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{"name":"rheo_ask","arguments":{}}
        }),
        json!({"jsonrpc":"2.0","id":2,"method":"nope","params":{}}),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let params = responses.iter().find(|r| r["id"] == 1).expect("params");
    assert_eq!(params["error"]["code"], -32602, "{params}");
    let method = responses.iter().find(|r| r["id"] == 2).expect("method");
    assert_eq!(method["error"]["code"], -32601, "{method}");
}

#[test]
fn rheo_write_refuses_an_empty_call() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let request = json!({
        "jsonrpc":"2.0",
        "id":2,
        "method":"tools/call",
        "params":{"name":"rheo_write","arguments":{}}
    });
    writeln!(stdin, "{request}").expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let empty = responses.iter().find(|r| r["id"] == 2).expect("empty");
    assert_eq!(empty["error"]["code"], -32602, "{empty}");
    assert!(
        empty["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("content"),
        "{empty}"
    );
}

#[test]
fn rheo_write_advertises_the_patch_shape() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{"name":"rheo_write","arguments":{"content":"not a patch"}}
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let tools = responses.iter().find(|r| r["id"] == 1).expect("tools");
    let write = tools["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|tool| tool["name"] == "change")
        .expect("change");
    for property in [
        "content",
        "path",
        "old_string",
        "new_string",
        "goal",
        "suite",
    ] {
        assert_eq!(
            write["inputSchema"]["properties"][property]["type"], "string",
            "{write}"
        );
    }
    assert_eq!(
        write["inputSchema"]["properties"]["replace_all"]["type"], "boolean",
        "{write}"
    );
    assert_eq!(
        write["inputSchema"]["properties"]["snapshot_files"]["type"], "array",
        "{write}"
    );
    assert_eq!(
        write["inputSchema"]["properties"]["edits"]["type"], "array",
        "{write}"
    );
    assert_eq!(
        write["inputSchema"]["properties"]["create"]["type"], "boolean",
        "{write}"
    );
    for absent in ["target", "lossy", "document", "prompt"] {
        assert!(
            write["inputSchema"]["properties"].get(absent).is_none(),
            "change must stay file-edit only; found `{absent}`: {write}"
        );
    }
    assert!(
        !write["inputSchema"]["required"]
            .as_array()
            .expect("required")
            .iter()
            .any(|value| value == "content" || value == "suite"),
        "content is optional when old/new is given: {write}"
    );
    let call = responses.iter().find(|r| r["id"] == 2).expect("call");
    assert_eq!(call["error"]["code"], -32602, "{call}");
    assert!(
        call["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("path"),
        "{call}"
    );
}

fn git_crate(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("crate src");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"mcp_content_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    std::fs::write(
        dir.join("src/lib.rs"),
        "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn count() {\n        assert_eq!(super::total(&[1, 2]), 2);\n    }\n}\n",
    )
    .expect("lib");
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

#[test]
fn rheo_write_accepts_a_relative_whole_file_with_root() {
    let dir = git_crate("relative-write");
    std::fs::create_dir_all(dir.join("scripts")).expect("scripts");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let request = json!({
        "jsonrpc":"2.0",
        "id":1,
        "method":"tools/call",
        "params":{
            "name":"rheo_write",
            "arguments":{
                "path":"scripts/audit.py",
                "content":"def audit(path):\n    return path.strip()\n",
                "root":dir.to_string_lossy()
            }
        }
    });
    writeln!(stdin, "{request}").expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("status: written"), "{text}");
    assert!(dir.join("scripts/audit.py").is_file(), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_write_runs_a_suite_override() {
    let dir = git_crate("suite-override");
    let file = dir.join("src/lib.rs");
    let before = std::fs::read_to_string(&file).expect("before");
    let after = "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sum() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n";
    std::fs::write(&file, after).expect("after");
    let diff = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["diff"])
        .output()
        .expect("git diff");
    let patch = String::from_utf8_lossy(&diff.stdout).into_owned();
    std::fs::write(&file, &before).expect("restore");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_write",
                "arguments":{
                    "content": patch,
                    "goal": "returns the sum of values",
                    "suite": "false",
                    "root": dir.to_string_lossy()
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    assert_eq!(response["result"]["isError"], true, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        text.contains("the suite failed on the patch (false)"),
        "{text}"
    );
    assert_eq!(std::fs::read_to_string(&file).expect("read"), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_write_cancels_a_suite_over_ten_seconds_and_writes() {
    let dir = git_crate("suite-slow");
    std::fs::create_dir_all(dir.join("tests")).expect("tests");
    let before = "def total(values):\n    return len(values)\n";
    let after = "def total(values):\n    return sum(values)\n";
    std::fs::write(dir.join("mathx.py"), before).expect("mathx");
    std::fs::write(
        dir.join("tests/test_mathx.py"),
        "import unittest\nfrom mathx import total\n\n\nclass TestMathx(unittest.TestCase):\n    def test_total(self):\n        self.assertEqual(total([1, 2, 3]), 6)\n",
    )
    .expect("test");
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(args)
            .output()
            .expect("git")
    };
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
            "python fixture",
        ])
        .status
        .success()
    );
    let slow_suite = "sh -c 'sleep 30'";
    let started = std::time::Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_SUITE_TIMEOUT_MS", "1000")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_write",
                "arguments":{
                    "path":"mathx.py",
                    "content": after,
                    "suite": slow_suite,
                    "root": dir.to_string_lossy()
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    let elapsed = started.elapsed();
    assert!(
        elapsed < std::time::Duration::from_secs(10),
        "the suite timeout did not cancel: {elapsed:?}"
    );
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        text.contains("WARNING: suite was cancelled after running for too long (1s timeout)"),
        "{text}"
    );
    assert!(text.contains("write was made to the file"), "{text}");
    assert!(text.contains("status: written"), "{text}");
    let warning = response["result"]["structuredContent"]["report"]["warnings"][0]["message"]
        .as_str()
        .unwrap_or_default();
    assert!(
        warning.starts_with("WARNING: suite was cancelled after running for too long"),
        "{response}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("mathx.py")).expect("read"),
        after
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_write_accepts_a_patch() {
    let dir = git_crate("patch-write");
    let file = dir.join("src/lib.rs");
    let before = std::fs::read_to_string(&file).expect("before");
    let after = "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sum() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n";
    std::fs::write(&file, after).expect("after");
    let diff = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["diff"])
        .output()
        .expect("git diff");
    let patch = String::from_utf8_lossy(&diff.stdout).into_owned();
    std::fs::write(&file, &before).expect("restore");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_write",
                "arguments":{
                    "content": patch,
                    "path": "/tmp/ignored.patch",
                    "goal": "returns the sum of values",
                    "base": "HEAD",
                    "root": dir.to_string_lossy()
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("written"), "{text}");
    assert_eq!(std::fs::read_to_string(&file).expect("read"), after);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_ask_reads_a_source_under_root() {
    let dir = std::env::temp_dir().join(format!("rheo-mcp-wgsl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(
        dir.join("room.wgsl"),
        "fn distance_to(p: vec3<f32>) -> f32 {\n    return length(p);\n}\n\n@compute @workgroup_size(1)\nfn update() {\n}\n",
    )
    .expect("shader");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_ask",
                "arguments":{
                    "source":"room.wgsl",
                    "question":"Audit this WGSL file.",
                    "root":dir.to_string_lossy()
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("2 functions, 2 explained"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_inspect_img_reads_an_image() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("rheo-mcp-image-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(
        dir.join("shot.png"),
        [
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R',
            0, 0, 0, 1, 0, 0, 0, 1,
        ],
    )
    .expect("image");
    let model = dir.join("model.gguf");
    std::fs::write(&model, b"model").expect("model");
    let mmproj = dir.join("mmproj.gguf");
    std::fs::write(&mmproj, b"mmproj").expect("mmproj");
    let capture = dir.join("args.txt");
    let script = dir.join("vision.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ -n \"${RHEO_TEST_ARGS:-}\" ]; then printf '%s\\n' \"$@\" >> \"$RHEO_TEST_ARGS\"; fi\necho 'A test scene with a door.'\n",
    )
    .expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", &script)
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_inspect_img",
                "arguments":{
                    "path":"shot.png",
                    "region":"0,0,1,1",
                    "root":dir.to_string_lossy()
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("A test scene with a door."), "{text}");
    assert!(text.contains("advisory, not attested"), "{text}");
    let seen = std::fs::read_to_string(&capture).expect("capture");
    assert!(
        seen.contains("region of interest is [0, 0, 1, 1]"),
        "{seen}"
    );
    assert!(seen.contains("OVERALL"), "{seen}");
    assert!(!seen.contains("The reviewer asks"), "{seen}");
    assert!(!seen.contains("FOCUS CHECK"), "{seen}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_ask_reads_an_image_with_a_question() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("rheo-mcp-image-ask-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(
        dir.join("shot.png"),
        [
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R',
            0, 0, 0, 1, 0, 0, 0, 1,
        ],
    )
    .expect("image");
    let model = dir.join("model.gguf");
    std::fs::write(&model, b"model").expect("model");
    let mmproj = dir.join("mmproj.gguf");
    std::fs::write(&mmproj, b"mmproj").expect("mmproj");
    let capture = dir.join("args.txt");
    let script = dir.join("vision.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ -n \"${RHEO_TEST_ARGS:-}\" ]; then printf '%s\\n' \"$@\" >> \"$RHEO_TEST_ARGS\"; fi\necho 'A test scene with a door.'\n",
    )
    .expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", &script)
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_ask",
                "arguments":{
                    "source":"shot.png",
                    "question":"Analyze the door for clipping.",
                    "root":dir.to_string_lossy()
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("A test scene with a door."), "{text}");
    let seen = std::fs::read_to_string(&capture).expect("capture");
    assert!(seen.contains("Analyze the door for clipping."), "{seen}");
    assert!(seen.contains("OVERALL"), "{seen}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_inspect_video_samples_a_short_clip_and_refuses_a_long_one() {
    use std::os::unix::fs::PermissionsExt;
    if !Command::new("ffmpeg")
        .arg("-version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
    {
        eprintln!("skip: ffmpeg not available");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rheo-mcp-video-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let short = dir.join("clip-1s.mp4");
    let long = dir.join("clip-5s.mp4");
    for (path, seconds) in [(&short, "1"), (&long, "5")] {
        let status = Command::new("ffmpeg")
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("testsrc=duration={seconds}:size=64x64:rate=10"),
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(path)
            .status()
            .expect("ffmpeg");
        assert!(status.success(), "ffmpeg failed for {path:?}");
    }
    let red = dir.join("red.mp4");
    let blue = dir.join("blue.mp4");
    for (path, color) in [(&red, "red"), (&blue, "blue")] {
        let status = Command::new("ffmpeg")
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("color=c={color}:s=64x64:d=2:r=10"),
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(path)
            .status()
            .expect("ffmpeg color");
        assert!(status.success(), "ffmpeg failed for {path:?}");
    }
    let cut = dir.join("clip-cut-2s.mp4");
    let status = Command::new("ffmpeg")
        .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(&red)
        .arg("-i")
        .arg(&blue)
        .args([
            "-filter_complex",
            "[0:v][1:v]concat=n=2:v=1:a=0[v]",
            "-map",
            "[v]",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&cut)
        .status()
        .expect("ffmpeg concat");
    assert!(status.success(), "ffmpeg failed for cut clip");
    let model = dir.join("model.gguf");
    std::fs::write(&model, b"model").expect("model");
    let mmproj = dir.join("mmproj.gguf");
    std::fs::write(&mmproj, b"mmproj").expect("mmproj");
    let capture = dir.join("args.txt");
    let script = dir.join("vision.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ -n \"${RHEO_TEST_ARGS:-}\" ]; then printf '%s\\n' \"$@\" >> \"$RHEO_TEST_ARGS\"; fi\necho 'A test video frame.'\n",
    )
    .expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", &script)
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"rheo_inspect_video",
                "arguments":{"path":"clip-1s.mp4","root":dir.to_string_lossy()}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{
                "name":"rheo_inspect_video",
                "arguments":{"path":"clip-5s.mp4","root":dir.to_string_lossy()}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":4,
            "method":"tools/call",
            "params":{
                "name":"rheo_inspect_video",
                "arguments":{"path":"clip-cut-2s.mp4","root":dir.to_string_lossy()}
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let short = responses
        .iter()
        .find(|response| response["id"] == 2)
        .expect("short response");
    assert_eq!(short["result"]["isError"], false, "{short}");
    let text = short["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("frame 1"), "{text}");
    assert!(text.contains("A test video frame."), "{text}");
    assert!(text.contains("temporal scan:"), "{text}");
    let seen = std::fs::read_to_string(&capture).expect("capture");
    assert!(seen.contains("deterministic temporal evidence"), "{seen}");
    let long = responses
        .iter()
        .find(|response| response["id"] == 3)
        .expect("long response");
    let long_text = long["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| long["error"]["message"].as_str().unwrap_or_default());
    assert!(long_text.contains("maximum is 4.00s"), "{long}");
    let cut_response = responses
        .iter()
        .find(|response| response["id"] == 4)
        .expect("cut response");
    assert_eq!(cut_response["result"]["isError"], false, "{cut_response}");
    let cut_text = cut_response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        cut_text.contains("Abrupt scene change at 2.00s"),
        "{cut_text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

const PANELS_PNG: [u8; 144] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x20, 0x08, 0x02, 0x00, 0x00, 0x00, 0x2D, 0xFF, 0xE9,
    0xD3, 0x00, 0x00, 0x00, 0x57, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0xD5, 0xCE, 0x01, 0x0D, 0xC0,
    0x30, 0x10, 0x80, 0x40, 0x8A, 0x90, 0x97, 0x55, 0x91, 0x53, 0x32, 0x59, 0x15, 0xB1, 0x34, 0x0B,
    0x27, 0x80, 0xB0, 0xDE, 0x19, 0x6E, 0xDA, 0x3C, 0x57, 0xFB, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71,
    0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12,
    0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27,
    0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0xFE, 0x3D, 0xF0, 0xD5, 0x01, 0x5B, 0xEB, 0x02, 0x44,
    0x38, 0xC2, 0xB0, 0x2E, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[test]
fn rheo_inspect_img_names_the_root_for_a_relative_path() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"rheo_inspect_img",
                "arguments":{"path":"out/nope.png","panels":1}
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let response = responses
        .iter()
        .find(|response| response["id"] == 2)
        .expect("response");
    let message = response["error"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("pass `root` or an absolute path"),
        "{response}"
    );
}

#[test]
fn rheo_inspect_img_accepts_a_question() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("rheo-mcp-image-q-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(
        dir.join("shot.png"),
        [
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R',
            0, 0, 0, 1, 0, 0, 0, 1,
        ],
    )
    .expect("image");
    let model = dir.join("model.gguf");
    std::fs::write(&model, b"model").expect("model");
    let mmproj = dir.join("mmproj.gguf");
    std::fs::write(&mmproj, b"mmproj").expect("mmproj");
    let capture = dir.join("args.txt");
    let script = dir.join("vision.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ -n \"${RHEO_TEST_ARGS:-}\" ]; then printf '%s\\n' \"$@\" >> \"$RHEO_TEST_ARGS\"; fi\necho 'A test scene with a door.'\n",
    )
    .expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", &script)
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"rheo_inspect_img",
                "arguments":{
                    "path":"shot.png",
                    "question":"Check the door for clipping.",
                    "root":dir.to_string_lossy()
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("A test scene with a door."), "{text}");
    assert!(!text.contains("panels:"), "{text}");
    let seen = std::fs::read_to_string(&capture).expect("capture");
    assert!(seen.contains("Check the door for clipping."), "{seen}");
    assert!(seen.contains("OVERALL"), "{seen}");
    assert!(seen.contains("FOCUS CHECK"), "{seen}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_refuses_tile_grids_larger_than_two_by_two_and_advertises_panels() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{
                "name":"inspect_image",
                "arguments":{"path":"sheet.png","panels":5}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":4,
            "method":"tools/call",
            "params":{
                "name":"inspect_image",
                "arguments":{"path":"sheet.png","panels":"4x4"}
            }
        }),
        json!({
            "jsonrpc":"2.0",
            "id":5,
            "method":"tools/call",
            "params":{
                "name":"inspect_video",
                "arguments":{"path":"clip.mp4","panels":"2x1"}
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let tools = responses
        .iter()
        .find(|response| response["id"] == 2)
        .expect("tools");
    let inspect = tools["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|tool| tool["name"] == "inspect_image")
        .expect("inspect_image");
    assert_eq!(
        inspect["inputSchema"]["properties"]["panels"]["type"],
        json!(["string", "integer"])
    );
    assert_eq!(
        inspect["inputSchema"]["properties"]["roles"]["type"],
        "array"
    );
    assert_eq!(
        inspect["inputSchema"]["properties"]["paths"]["type"],
        "array"
    );
    assert!(
        inspect["description"]
            .as_str()
            .is_some_and(|text| text.contains("at most 3 panels")),
        "{inspect}"
    );
    let video = tools["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|tool| tool["name"] == "inspect_video")
        .expect("inspect_video");
    assert!(
        video["inputSchema"]["properties"].get("panels").is_none(),
        "{video}"
    );
    assert!(
        video["inputSchema"]["properties"].get("roles").is_none(),
        "{video}"
    );
    for id in [3, 4] {
        let response = responses
            .iter()
            .find(|response| response["id"] == id)
            .expect("response");
        let message = response["error"]["message"].as_str().unwrap_or_default();
        assert!(
            message.contains("at most 3 panels per call")
                && message.contains("single horizontal or vertical strip")
                && message.contains("2x1, 1x2, 3x1, or 1x3"),
            "{response}"
        );
    }
    let panel_video = responses
        .iter()
        .find(|response| response["id"] == 5)
        .expect("response");
    assert!(
        panel_video["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("belongs to `inspect_image`"),
        "{panel_video}"
    );
}

#[test]
fn mcp_session_snapshot_refreshes_after_an_external_edit() {
    use std::io::{BufRead, BufReader};
    let root = rheo_host::test_support::temp_crate("rheo-mcp-snapshot", &[]);
    std::fs::create_dir_all(root.join("src")).expect("src");
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"mcp_snapshot\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    std::fs::write(
        root.join("src/lib.rs"),
        "/// Adds one.\npub fn add_one(x: i64) -> i64 {\n    x + 1\n}\n",
    )
    .expect("source");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut reader = BufReader::new(child.stdout.take().expect("stdout"));
    let mut line = String::new();
    let request = |value: Value, stdin: &mut std::process::ChildStdin| {
        writeln!(stdin, "{value}").expect("write request");
        stdin.flush().expect("flush");
    };
    request(
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        &mut stdin,
    );
    line.clear();
    reader.read_line(&mut line).expect("initialize response");
    request(
        json!({
            "jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"summarize","arguments":{"path":"src/lib.rs","root":root.to_string_lossy()}}
        }),
        &mut stdin,
    );
    line.clear();
    reader.read_line(&mut line).expect("first summarize");
    let first: Value = serde_json::from_str(line.trim()).expect("json");
    let first_snapshot = first["result"]["structuredContent"]["snapshot"]
        .as_str()
        .unwrap_or_else(|| panic!("snapshot: {first}"))
        .to_string();
    assert_eq!(
        first_snapshot,
        rheo_host::session::ProjectSession::open(&root)
            .expect("session")
            .snapshot_id()
    );
    std::fs::write(
        root.join("src/lib.rs"),
        "/// Adds two.\npub fn add_two(x: i64) -> i64 {\n    x + 2\n}\n",
    )
    .expect("external edit");
    request(
        json!({
            "jsonrpc":"2.0","id":3,"method":"tools/call",
            "params":{"name":"summarize","arguments":{"path":"src/lib.rs","root":root.to_string_lossy()}}
        }),
        &mut stdin,
    );
    line.clear();
    reader.read_line(&mut line).expect("second summarize");
    let second: Value = serde_json::from_str(line.trim()).expect("json");
    let second_snapshot = second["result"]["structuredContent"]["snapshot"]
        .as_str()
        .unwrap_or_else(|| panic!("snapshot: {second}"))
        .to_string();
    assert_ne!(first_snapshot, second_snapshot, "{first} / {second}");
    assert_eq!(
        second_snapshot,
        rheo_host::session::ProjectSession::open(&root)
            .expect("session")
            .snapshot_id()
    );
    drop(stdin);
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn change_writes_a_small_edit_with_optional_red_before_and_warns() {
    let dir = git_crate("change-weak-optional");
    let file = dir.join("src/lib.rs");
    let before = "/// Returns 1.\npub fn f() -> i64 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert!(super::f() > 0);\n    }\n}\n";
    let after = "/// Returns 2.\npub fn f() -> i64 {\n    2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert!(super::f() > 0);\n    }\n}\n";
    std::fs::write(&file, before).expect("before");
    assert!(
        Command::new("git")
            .args(["-C", dir.to_str().expect("dir"), "add", "."])
            .status()
            .expect("add")
            .success()
    );
    assert!(
        Command::new("git")
            .args([
                "-C",
                dir.to_str().expect("dir"),
                "-c",
                "user.email=fixture@example.com",
                "-c",
                "user.name=fixture",
                "commit",
                "-q",
                "-m",
                "base",
            ])
            .status()
            .expect("commit")
            .success()
    );
    let root = dir.to_string_lossy().to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({
            "jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"change","arguments":{
                "path":"src/lib.rs","content":after,"goal":"returns 2","write":true,"root":root
            }}
        }),
    ] {
        writeln!(stdin, "{request}").expect("write");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str::<Value>(line).expect("json"))
        .find(|response| response["id"] == 2)
        .expect("response");
    let result = &response["result"];
    assert_eq!(result["isError"], false, "{result}");
    let text = result["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("status: written"), "{text}");
    assert!(text.contains("red-before: weak"), "{text}");
    assert!(text.contains("warnings: weak_oracle"), "{text}");
    let report = &result["structuredContent"]["report"];
    assert_eq!(report["oracle"]["red_before"], "not-failed", "{report}");
    assert!(
        report["warnings"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["code"] == "weak_oracle")),
        "{report}"
    );
    assert_eq!(std::fs::read_to_string(&file).expect("read"), after);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn read_and_grep_skip_the_workspace_snapshot_scan() {
    let root = rheo_host::test_support::temp_crate("rheo-mcp-read-fast", &[]);
    std::fs::create_dir_all(root.join("src")).expect("src");
    std::fs::write(root.join("src/lib.rs"), "pub fn total() -> i64 { 1 }\n").expect("write");
    let root_text = root.to_string_lossy().to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({
            "jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"read","arguments":{"path":"src/lib.rs","root":root_text}}
        }),
        json!({
            "jsonrpc":"2.0","id":3,"method":"tools/call",
            "params":{"name":"grep","arguments":{"pattern":"total","root":root_text}}
        }),
    ] {
        writeln!(stdin, "{request}").expect("write");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json"))
        .collect();
    for id in [2, 3] {
        let result = &responses
            .iter()
            .find(|response| response["id"] == id)
            .unwrap_or_else(|| panic!("missing response {id}"))["result"];
        assert_eq!(result["isError"], false, "{result}");
        let structured = &result["structuredContent"];
        assert!(structured.get("snapshot").is_none(), "{structured}");
        assert!(structured.get("view").is_none(), "{structured}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn trace_log_records_full_mcp_params_and_144_char_output_sample() {
    let dir = std::env::temp_dir().join(format!("rheo-mcp-trace-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("trace dir");
    std::fs::write(dir.join("trace-2000-01-01.jsonl"), "{}\n").expect("old trace");
    let root = rheo_host::test_support::temp_crate("rheo-mcp-trace", &[]);
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_TRACE_LOG", &dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let question = "report this workspace with a deliberately long question to force a long output";
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{
                "name":"ask",
                "arguments":{"question":question,"root":root.to_string_lossy()}
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let _ = child.wait_with_output().expect("rheo-mcp output");
    assert!(
        !dir.join("trace-2000-01-01.jsonl").exists(),
        "old day removed"
    );
    let daily: Vec<_> = std::fs::read_dir(&dir)
        .expect("trace dir")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("trace-") && name.ends_with(".jsonl"))
        })
        .collect();
    assert_eq!(daily.len(), 1, "{daily:?}");
    let rows: Vec<Value> = std::fs::read_to_string(&daily[0])
        .expect("trace log")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("trace json"))
        .collect();
    let call = rows
        .iter()
        .find(|row| row["surface"] == "mcp" && row["method"] == "tools/call")
        .unwrap_or_else(|| panic!("missing mcp tools/call trace: {rows:?}"));
    assert_eq!(call["params"]["name"], "ask", "{call:?}");
    assert_eq!(
        call["params"]["arguments"]["question"], question,
        "{call:?}"
    );
    let sample = call["output_sample"].as_str().expect("sample");
    assert!(sample.chars().count() <= 144, "{sample:?}");
    assert!(!sample.is_empty(), "{call:?}");
    assert_eq!(call["error"], false, "{call:?}");
    let raw_file = call["raw_answer_file"].as_str().expect("raw answer file");
    let raw = std::fs::read_to_string(raw_file).expect("raw answer text");
    assert_eq!(
        raw.chars().count() as u64,
        call["output_chars"].as_u64().expect("output chars")
    );
    assert!(raw.chars().count() > 144, "{raw:?}");
    assert!(
        raw.contains('\n'),
        "raw sidecar keeps unescaped text: {raw:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn missing_explicit_code_paths_refuse_instead_of_reading_the_library() {
    let dir = std::env::temp_dir().join(format!("rheo-mcp-missing-path-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let root = dir.to_string_lossy().to_string();
    let requests = [
        ("ask", json!({"question":"explain missing.rs","root":root})),
        ("summarize", json!({"path":"missing.rs","root":root})),
        (
            "review",
            json!({"path":"missing.ts","mode":"explain","root":root}),
        ),
        ("ask", json!({"question":"audit missing.py","root":root})),
    ];
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}})
    )
    .expect("initialize");
    for (index, (name, arguments)) in requests.iter().enumerate() {
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0",
                "id":index + 2,
                "method":"tools/call",
                "params":{"name":name,"arguments":arguments}
            })
        )
        .expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    assert_eq!(responses.len(), requests.len() + 1, "{stdout}");
    for (response, (name, arguments)) in responses[1..].iter().zip(requests.iter()) {
        assert_eq!(
            response["result"]["isError"], true,
            "{name} {arguments}: {response}"
        );
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(
            text.contains("is not a file or a directory")
                || text.contains("does not name a file or directory"),
            "{name}: {text}"
        );
        for wrong in ["library:", "Spinoza", "source:", "unknown: no cited"] {
            assert!(
                !text.contains(wrong),
                "{name} fell through to the reader path ({wrong}): {text}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn media_aliases_refuse_a_missing_absolute_path_instead_of_asking_the_library() {
    let dir = std::env::temp_dir().join(format!("rheo-mcp-media-missing-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let missing = dir.join("wolf_final1_big.png");
    let question =
        "Review this render: are the blue brick corridors legible, and is lighting reasonable?";
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for (id, name) in [
        (1, "inspect_media"),
        (2, "read_image"),
        (3, "read_screenshot"),
    ] {
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0",
                "id":id,
                "method":"tools/call",
                "params":{
                    "name":name,
                    "arguments":{
                        "path":missing.to_string_lossy(),
                        "question":question
                    }
                }
            })
        )
        .expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    assert_eq!(responses.len(), 3, "{stdout}");
    for (response, name) in responses
        .iter()
        .zip(["inspect_media", "read_image", "read_screenshot"])
    {
        assert_eq!(response["result"]["isError"], true, "{name}: {response}");
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(
            text.contains("image not found"),
            "{name} did not route to the vision assessment path: {response}"
        );
        assert!(
            text.contains("absolute path does not exist"),
            "{name} gave a misleading hint for an absolute path: {text}"
        );
        assert!(
            text.contains("retry once the writer finishes"),
            "{name} did not offer a retry for an asynchronously written path: {text}"
        );
        assert!(
            !text.contains("pass --root or an absolute path"),
            "{name} told an absolute path caller to pass an absolute path: {text}"
        );
        for wrong in ["library:", "premise", "no attested", "unknown:"] {
            assert!(
                !text.contains(wrong),
                "{name} fell through to the reader path ({wrong}): {text}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_image_can_be_retried_after_the_writer_finishes() {
    use std::io::{BufRead, BufReader};
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("rheo-mcp-media-retry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let image = dir.join("later.png");
    let model = dir.join("model.gguf");
    std::fs::write(&model, b"model").expect("model");
    let mmproj = dir.join("mmproj.gguf");
    std::fs::write(&mmproj, b"mmproj").expect("mmproj");
    let script = dir.join("vision.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\necho 'A test scene that appeared later.'\n",
    )
    .expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", &script)
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let mut reader = BufReader::new(child.stdout.take().expect("stdout"));
    let request = |id: u64| {
        json!({
            "jsonrpc":"2.0",
            "id":id,
            "method":"tools/call",
            "params":{
                "name":"inspect_media",
                "arguments":{"path":image.to_string_lossy(),"question":"What is here?"}
            }
        })
    };
    writeln!(stdin, "{}", request(1)).expect("first request");
    stdin.flush().expect("flush");
    let mut line = String::new();
    reader.read_line(&mut line).expect("first response");
    let first: Value = serde_json::from_str(line.trim()).expect("json first");
    assert_eq!(first["result"]["isError"], true, "{first}");
    let first_text = first["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        first_text.contains("retry once the writer finishes"),
        "{first_text}"
    );

    std::fs::write(&image, PANELS_PNG).expect("image appears");
    writeln!(stdin, "{}", request(2)).expect("second request");
    drop(stdin);
    let mut second_line = String::new();
    reader.read_line(&mut second_line).expect("second response");
    let second: Value = serde_json::from_str(second_line.trim()).expect("json second");
    assert_eq!(second["result"]["isError"], false, "{second}");
    let second_text = second["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        second_text.contains("A test scene that appeared later."),
        "{second_text}"
    );
    assert!(
        second_text.contains("advisory, not attested"),
        "{second_text}"
    );
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn read_screenshot_routes_an_existing_absolute_image_to_vision() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("rheo-mcp-media-alias-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let image = dir.join("shot.png");
    std::fs::write(&image, PANELS_PNG).expect("image");
    let model = dir.join("model.gguf");
    std::fs::write(&model, b"model").expect("model");
    let mmproj = dir.join("mmproj.gguf");
    std::fs::write(&mmproj, b"mmproj").expect("mmproj");
    let script = dir.join("vision.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\necho 'A test scene with a lit corridor.'\n",
    )
    .expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", &script)
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for (id, name) in [
        (1, "inspect_media"),
        (2, "read_image"),
        (3, "read_screenshot"),
    ] {
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0",
                "id":id,
                "method":"tools/call",
                "params":{
                    "name":name,
                    "arguments":{
                        "path":image.to_string_lossy(),
                        "question":"Check the corridor lighting."
                    }
                }
            })
        )
        .expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    assert_eq!(responses.len(), 3, "{stdout}");
    for (response, name) in responses
        .iter()
        .zip(["inspect_media", "read_image", "read_screenshot"])
    {
        assert_eq!(response["result"]["isError"], false, "{name}: {response}");
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default();
        assert!(
            text.contains("A test scene with a lit corridor."),
            "{name} did not invoke vision: {text}"
        );
        assert!(text.contains("advisory, not attested"), "{name}: {text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_serve_flushes_and_exits_cleanly_on_sigterm() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let pid = child.id();
    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}})
    )
    .expect("initialize");
    stdin.flush().expect("flush");
    let mut line = String::new();
    reader.read_line(&mut line).expect("initialize response");
    let response: Value = serde_json::from_str(line.trim()).expect("json");
    assert_eq!(response["id"], 1, "{response}");
    let status = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status()
        .expect("signal mcp");
    assert!(status.success());
    let output = child.wait_with_output().expect("wait mcp");
    assert!(output.status.success(), "mcp exit: {:?}", output.status);
}

#[test]
fn ask_followups_resolve_through_typed_session_state() {
    let root = rheo_host::test_support::temp_crate(
        "rheo-mcp-conversation",
        &[
            (
                "notes.md",
                "The liver is an organ that filters blood.\nThe kidney is an organ that filters blood.\n",
            ),
            ("extra.md", "The spleen is an organ that filters blood.\n"),
        ],
    );
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    let ask = |id: u64, question: &str, source: Option<&str>, session: &str| {
        let mut arguments = json!({
            "question": question,
            "root": root.to_string_lossy(),
            "session": session,
        });
        if let Some(source) = source {
            arguments["source"] = json!(source);
        }
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {"name": "ask", "arguments": arguments}
        })
    };
    for request in [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}),
        ask(2, "what is the liver?", Some("notes.md"), "conv"),
        ask(3, "what about the kidney?", None, "conv"),
        ask(4, "what about it?", None, "conv"),
        ask(5, "what is the spleen?", Some("notes.md"), "conv"),
        ask(6, "try again", Some("extra.md"), "conv"),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let reply = |id: u64| -> &Value {
        responses
            .iter()
            .find(|response| response["id"] == id)
            .unwrap_or_else(|| panic!("missing response {id}: {responses:?}"))
    };
    let text = |id: u64| -> String {
        reply(id)["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    };
    assert!(text(2).contains("definition: liver"), "{}", text(2));
    let kidney = text(3);
    assert!(kidney.contains("definition: kidney"), "{kidney}");
    assert_eq!(
        reply(3)["result"]["structuredContent"]["conversation"]["effective_question"],
        "what is the kidney?"
    );
    let clarify = text(4);
    assert!(clarify.contains("unresolved reference"), "{clarify}");
    assert_eq!(reply(4)["result"]["structuredContent"]["status"], "clarify");
    let unknown = text(5);
    assert!(unknown.contains("unknown:"), "{unknown}");
    let filled = text(6);
    assert!(filled.contains("definition: spleen"), "{filled}");
    assert_eq!(
        reply(6)["result"]["structuredContent"]["conversation"]["effective_question"],
        "what is the spleen?"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn mcp_help_read_grep_and_write_tips_guide_the_agent() {
    let dir = git_crate("insight-mcp");
    let after = "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sum() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n";
    let root = dir.to_string_lossy().to_string();
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
        json!({
            "jsonrpc":"2.0","id":3,"method":"tools/call",
            "params":{"name":"help","arguments":{}}
        }),
        json!({
            "jsonrpc":"2.0","id":4,"method":"tools/call",
            "params":{"name":"help","arguments":{"full":true}}
        }),
        json!({
            "jsonrpc":"2.0","id":5,"method":"tools/call",
            "params":{"name":"read","arguments":{"path":"src/lib.rs","function":"total","root":root}}
        }),
        json!({
            "jsonrpc":"2.0","id":6,"method":"tools/call",
            "params":{"name":"grep","arguments":{"pattern":"total","root":root}}
        }),
        json!({
            "jsonrpc":"2.0","id":7,"method":"tools/call",
            "params":{"name":"change","arguments":{"path":"src/lib.rs","content":after,"goal":"total returns the sum of values","root":root,"write":false}}
        }),
    ] {
        writeln!(stdin, "{request}").expect("write request");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .collect();
    let reply = |id: u64| -> &Value {
        responses
            .iter()
            .find(|response| response["id"] == id)
            .unwrap_or_else(|| panic!("missing response {id}: {responses:?}"))
    };
    let instructions = reply(1)["result"]["instructions"]
        .as_str()
        .expect("instructions");
    assert!(instructions.contains("read"), "{instructions}");
    assert!(instructions.contains("grep"), "{instructions}");
    assert!(
        instructions.len() < 1600,
        "instructions too long: {}",
        instructions.len()
    );
    let tools = reply(2)["result"]["tools"].as_array().expect("tools");
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for name in ["read", "grep", "ask", "review", "change"] {
        assert!(names.contains(&name), "missing {name}: {names:?}");
    }
    let read_pos = names.iter().position(|name| *name == "read").unwrap();
    let ask_pos = names.iter().position(|name| *name == "ask").unwrap();
    assert!(
        read_pos < ask_pos,
        "read should lead the catalog: {names:?}"
    );

    let compact = reply(3)["result"]["content"][0]["text"]
        .as_str()
        .expect("help");
    assert!(
        compact.len() < 5000,
        "help should be compact: {}",
        compact.len()
    );
    assert!(compact.contains("# Rheo — the Language Derivation Engine (LDE)"));
    assert!(compact.contains("read <path>"), "{compact}");
    assert!(!compact.contains("## Quick start"), "{compact}");
    let full = reply(4)["result"]["content"][0]["text"]
        .as_str()
        .expect("full help");
    assert!(
        full.contains("## Quick start"),
        "full help lacks README: {full}"
    );
    assert!(full.len() > compact.len());
    let full_structured = &reply(4)["result"]["structuredContent"];
    assert_eq!(
        full_structured["text"].as_str(),
        Some(full),
        "{full_structured}"
    );
    assert_eq!(full_structured["full"], true, "{full_structured}");
    let compact_structured = &reply(3)["result"]["structuredContent"];
    assert_eq!(
        compact_structured["text"].as_str(),
        Some(compact),
        "{compact_structured}"
    );
    assert_eq!(compact_structured["full"], false, "{compact_structured}");

    let read = &reply(5)["result"];
    assert_eq!(read["isError"], false, "{read}");
    let read_json = &read["structuredContent"];
    assert_eq!(read_json["kind"], "code", "{read_json}");
    assert_eq!(read_json["path"], "src/lib.rs", "{read_json}");
    assert!(
        read_json["content"]
            .as_str()
            .unwrap()
            .contains("pub fn total")
    );
    assert!(
        read_json["function_hashes"]["total"].is_string(),
        "{read_json}"
    );
    assert!(
        read_json["insights"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty()),
        "{read_json}"
    );
    let read_text = read["content"][0]["text"].as_str().expect("read text");
    assert!(
        read_text.contains("rheo insight: src/lib.rs"),
        "{read_text}"
    );
    assert!(read_text.contains("pub fn total"), "{read_text}");
    assert!(
        !read_text.contains("tip: keep Rheo MCP in the loop"),
        "{read_text}"
    );

    let grep = &reply(6)["result"];
    assert_eq!(grep["isError"], false, "{grep}");
    let grep_json = &grep["structuredContent"];
    let files = grep_json["files"].as_array().expect("files");
    let source = files
        .iter()
        .find(|file| file["path"] == "src/lib.rs")
        .expect("lib.rs");
    assert!(
        source["matches"][0]["symbol"]["name"] == "total",
        "{grep_json}"
    );
    assert!(
        grep_json["next"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["tool"] == "read")),
        "{grep_json}"
    );
    let grep_text = grep["content"][0]["text"].as_str().expect("grep text");
    assert!(grep_text.contains("rheo grep insight"), "{grep_text}");
    assert!(
        !grep_text.contains("tip: keep Rheo MCP in the loop"),
        "{grep_text}"
    );

    let change = &reply(7)["result"];
    assert_eq!(change["isError"], false, "{change}");
    let structured = &change["structuredContent"];
    assert_eq!(structured["status"], "preview", "{structured}");
    assert_eq!(
        structured["report"]["accepted"]["status"], "preview",
        "{structured}"
    );
    assert!(
        structured["report"]["impact"]["summary"]
            .as_str()
            .is_some_and(|summary| summary.contains("src/lib.rs")),
        "{structured}"
    );
    assert!(
        structured["report"]["tips"]
            .as_array()
            .is_some_and(|tips| tips.iter().any(|tip| tip["kind"] == "accepted")),
        "{structured}"
    );
    assert!(structured.get("body").is_none(), "{structured}");
    assert!(structured.get("tips").is_none(), "{structured}");
    let change_text = change["content"][0]["text"].as_str().expect("change text");
    assert!(change_text.contains("rheo write tips"), "{change_text}");
    assert!(change_text.contains("--- rheo report ---"), "{change_text}");
    assert!(
        change_text.contains("--- rheo write tips ---"),
        "{change_text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn read_only_ask_refuses_build_and_publishes_tool_annotations() {
    let root = rheo_host::test_support::temp_crate("rheo-mcp-readonly", &[]);
    let target = root.join("should-not-exist");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}),
        json!({
            "jsonrpc":"2.0","id":2,"method":"tools/call","params":{
                "name":"ask",
                "arguments":{
                    "question": format!("build a 3x3 tic-tac-toe with X and O and win detection into {}", target.display()),
                    "root": root.to_string_lossy()
                }
            }
        }),
        json!({
            "jsonrpc":"2.0","id":3,"method":"tools/call","params":{
                "name":"ask",
                "arguments":{"question":"fix the failing request","root": root.to_string_lossy()}
            }
        }),
    ] {
        writeln!(stdin, "{request}").expect("write");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json"))
        .collect();
    let tools = responses
        .iter()
        .find(|response| response["id"] == 1)
        .expect("tools")["result"]["tools"]
        .as_array()
        .expect("tools array");
    for (name, expected) in [
        ("ask", true),
        ("read", true),
        ("change", false),
        ("optimize", false),
        ("generate_code", false),
    ] {
        let tool = tools
            .iter()
            .find(|tool| tool["name"] == name)
            .unwrap_or_else(|| panic!("missing tool {name}"));
        assert_eq!(
            tool["annotations"]["readOnlyHint"], expected,
            "readOnlyHint for {name}: {tool}"
        );
    }
    for id in [2, 3] {
        let result = &responses
            .iter()
            .find(|response| response["id"] == id)
            .unwrap_or_else(|| panic!("missing response {id}"))["result"];
        assert_eq!(result["isError"], true, "{result}");
        assert_eq!(result["structuredContent"]["reason_code"], "read_only_tool");
        assert!(
            result["content"][0]["text"]
                .as_str()
                .is_some_and(|text| text.contains("refused:")),
            "{result}"
        );
    }
    assert!(
        !target.exists(),
        "read-only ask must not create the build target"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn change_edits_transact_multiple_files_create_files_and_gate_shell() {
    let dir = git_crate("multi-edit");
    let lib = dir.join("src/lib.rs");
    let before = std::fs::read_to_string(&lib).expect("lib");
    let root = dir.to_string_lossy().to_string();
    let arguments = json!({
        "root": root,
        "red_before": "required",
        "edits": [
            {
                "path": "src/lib.rs",
                "old_string": "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64\n}",
                "new_string": "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}"
            },
            {
                "path": "src/lib.rs",
                "old_string": "assert_eq!(super::total(&[1, 2]), 2);",
                "new_string": "assert_eq!(super::total(&[1, 2]), 3);"
            },
            {
                "path": "tests/smoke.rs",
                "create": true,
                "content": "#[test]\nfn smoke() {\n    assert_eq!(mcp_content_fixture::total(&[1, 2]), 3);\n}\n"
            },
            {
                "path": "scripts/audit.sh",
                "create": true,
                "content": "#!/usr/bin/env bash\nset -eu\necho ok\n"
            }
        ]
    });
    let mut preview_arguments = arguments.clone();
    preview_arguments["write"] = json!(false);
    let run = |id: u32, args: &Value| -> Value {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .args(["mcp", "serve"])
            .env("RHEO_MCP_LOG", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rheo-mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0","id":id,"method":"tools/call",
                "params":{"name":"change","arguments":args}
            })
        )
        .expect("request");
        drop(stdin);
        let output = child.wait_with_output().expect("mcp output");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str::<Value>(line).expect("json"))
            .find(|response| response["id"] == id)
            .expect("response")
    };
    let preview = run(1, &preview_arguments);
    assert_eq!(preview["result"]["isError"], false, "{preview}");
    assert_eq!(
        std::fs::read_to_string(&lib).expect("lib"),
        before,
        "a multi-edit preview must not write"
    );
    assert!(!dir.join("tests/smoke.rs").exists());
    assert!(!dir.join("scripts/audit.sh").exists());

    let mut write_arguments = arguments;
    write_arguments["write"] = json!(true);
    let write = run(2, &write_arguments);
    let result = &write["result"];
    assert_eq!(result["isError"], false, "{result}");
    let structured = &result["structuredContent"];
    assert_eq!(structured["status"], "written", "{structured}");
    assert!(
        structured["report"]["impact"]["files"]
            .as_array()
            .is_some_and(|files| files.len() == 3),
        "{structured}"
    );
    let text = result["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("written: 3 files"), "{text}");
    assert!(text.contains("--- rheo report ---"), "{text}");
    assert!(
        std::fs::read_to_string(&lib)
            .expect("lib")
            .contains("values.iter().sum()"),
        "{text}"
    );
    assert!(
        dir.join("tests/smoke.rs").is_file(),
        "multi-edit must create the new test file: {text}"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("scripts/audit.sh")).expect("shell"),
        "#!/usr/bin/env bash\nset -eu\necho ok\n"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn change_edits_refuses_a_bad_edit_without_partial_writes() {
    let dir = git_crate("multi-edit-refuse");
    let lib = dir.join("src/lib.rs");
    let before = std::fs::read_to_string(&lib).expect("lib");
    let response = {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .args(["mcp", "serve"])
            .env("RHEO_MCP_LOG", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rheo-mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":"change","arguments":{
                    "root": dir.to_string_lossy(),
                    "write": true,
                    "edits": [
                        {"path": "src/lib.rs", "old_string": "values.len() as i64", "new_string": "values.iter().sum()"},
                        {"path": "src/lib.rs", "old_string": "does not exist", "new_string": "x"},
                        {"path": "new.md", "content": "# New\n"}
                    ]
                }}
            })
        )
        .expect("request");
        drop(stdin);
        let output = child.wait_with_output().expect("mcp output");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str::<Value>(line).expect("json"))
            .find(|response| response["id"] == 1)
            .expect("response")
    };
    assert_eq!(response["result"]["isError"], true, "{response}");
    assert_eq!(std::fs::read_to_string(&lib).expect("lib"), before);
    assert!(!dir.join("new.md").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn change_edits_auto_snapshots_a_dirty_target() {
    let dir = git_crate("multi-edit-dirty");
    let lib = dir.join("src/lib.rs");
    let dirty = "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64 + 0\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn count() {\n        assert_eq!(super::total(&[1, 2]), 2);\n    }\n}\n";
    std::fs::write(&lib, dirty).expect("dirty target");
    let response = {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .args(["mcp", "serve"])
            .env("RHEO_MCP_LOG", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rheo-mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":"change","arguments":{
                    "root": dir.to_string_lossy(),
                    "write": true,
                    "edits": [
                        {
                            "path": "src/lib.rs",
                            "old_string": "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64 + 0\n}",
                            "new_string": "/// Returns the sum of the values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}"
                        },
                        {
                            "path": "src/lib.rs",
                            "old_string": "assert_eq!(super::total(&[1, 2]), 2);",
                            "new_string": "assert_eq!(super::total(&[1, 2]), 3);"
                        }
                    ]
                }}
            })
        )
        .expect("request");
        drop(stdin);
        let output = child.wait_with_output().expect("mcp output");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str::<Value>(line).expect("json"))
            .find(|response| response["id"] == 1)
            .expect("response")
    };
    let result = &response["result"];
    assert_eq!(result["isError"], false, "{result}");
    let structured = &result["structuredContent"];
    assert_eq!(structured["status"], "written", "{structured}");
    assert_eq!(
        structured["report"]["accepted"]["oracle"]["tree"]["state"], "dirty-snapshot",
        "{structured}"
    );
    let expected_snapshot = rheo_host::session::ProjectSession::open(&dir)
        .expect("session")
        .snapshot_id()
        .to_string();
    assert_eq!(
        structured["snapshot"].as_str(),
        Some(expected_snapshot.as_str()),
        "{structured}"
    );
    let written = std::fs::read_to_string(&lib).expect("lib");
    assert!(written.contains("values.iter().sum()"), "{written}");
    assert!(written.contains("total(&[1, 2]), 3"), "{written}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn change_edits_refuses_bad_shell_syntax_without_partial_writes() {
    let dir = git_crate("multi-edit-shell-refuse");
    let lib = dir.join("src/lib.rs");
    let before = std::fs::read_to_string(&lib).expect("lib");
    let response = {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .args(["mcp", "serve"])
            .env("RHEO_MCP_LOG", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rheo-mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":"change","arguments":{
                    "root": dir.to_string_lossy(),
                    "write": true,
                    "edits": [
                        {"path": "src/lib.rs", "old_string": "values.len() as i64", "new_string": "values.iter().sum()"},
                        {"path": "scripts/bad.sh", "create": true, "content": "if true; then\n"}
                    ]
                }}
            })
        )
        .expect("request");
        drop(stdin);
        let output = child.wait_with_output().expect("mcp output");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str::<Value>(line).expect("json"))
            .find(|response| response["id"] == 1)
            .expect("response")
    };
    assert_eq!(response["result"]["isError"], true, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("bash syntax"), "{text}");
    assert_eq!(std::fs::read_to_string(&lib).expect("lib"), before);
    assert!(!dir.join("scripts/bad.sh").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn change_edits_top_level_const_is_a_content_witness_with_minimal_stats() {
    let dir = git_crate("multi-top-level");
    let lib = dir.join("src/lib.rs");
    let response = {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .args(["mcp", "serve"])
            .env("RHEO_MCP_LOG", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rheo-mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":"change","arguments":{
                    "root": dir.to_string_lossy(),
                    "write": true,
                    "edits": [{
                        "path": "src/lib.rs",
                        "old_string": "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {",
                        "new_string": "/// Adds a bonus constant.\npub const BONUS: i64 = 0;\n\n/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {"
                    }]
                }}
            })
        )
        .expect("request");
        drop(stdin);
        let output = child.wait_with_output().expect("mcp output");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str::<Value>(line).expect("json"))
            .find(|response| response["id"] == 1)
            .expect("response")
    };
    let result = &response["result"];
    assert_eq!(result["isError"], false, "{result}");
    let structured = &result["structuredContent"];
    assert_eq!(structured["status"], "written", "{structured}");
    assert_eq!(
        structured["report"]["accepted"]["status"], "accepted",
        "{structured}"
    );
    assert_eq!(
        structured["report"]["oracle"]["content_witness"], true,
        "{structured}"
    );
    let diff = &structured["report"]["diff_summary"];
    assert_eq!(diff["added"], 3, "{structured}");
    assert_eq!(diff["removed"], 0, "{structured}");
    let written = std::fs::read_to_string(&lib).expect("lib");
    assert!(written.contains("pub const BONUS: i64 = 0;"), "{written}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn change_create_refuses_an_existing_file() {
    let dir = git_crate("create-guard");
    let lib = dir.join("src/lib.rs");
    let before = std::fs::read_to_string(&lib).expect("lib");
    let response = {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .args(["mcp", "serve"])
            .env("RHEO_MCP_LOG", "0")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn rheo-mcp");
        let mut stdin = child.stdin.take().expect("stdin");
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":"change","arguments":{
                    "root": dir.to_string_lossy(),
                    "path": "src/lib.rs",
                    "content": "pub fn replaced() {}\n",
                    "create": true,
                    "write": true
                }}
            })
        )
        .expect("request");
        drop(stdin);
        let output = child.wait_with_output().expect("mcp output");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str::<Value>(line).expect("json"))
            .find(|response| response["id"] == 1)
            .expect("response")
    };
    assert_eq!(response["result"]["isError"], true, "{response}");
    assert!(
        response["result"]["content"][0]["text"]
            .as_str()
            .is_some_and(|text| text.contains("create refused")),
        "{response}"
    );
    assert_eq!(std::fs::read_to_string(&lib).expect("lib"), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn symbol_change_uses_hash_guard_impact_panel_and_ranked_hints() {
    let dir = git_crate("symbol-impact");
    let lib = dir.join("src/lib.rs");
    let before = "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    values.len() as i64\n}\n\npub fn twice(values: &[i64]) -> i64 {\n    total(values) * 2\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn total_counts() {\n        assert_eq!(total(&[1, 2]), 2);\n    }\n    #[test]\n    fn twice_works() {\n        assert_eq!(twice(&[1, 2]), 4);\n    }\n}\n";
    std::fs::write(&lib, before).expect("lib");
    std::fs::write(dir.join("README.md"), "`total` counts values.\n").expect("readme");
    assert!(
        Command::new("git")
            .args(["-C", dir.to_str().expect("dir"), "add", "."])
            .status()
            .expect("add")
            .success()
    );
    assert!(
        Command::new("git")
            .args([
                "-C",
                dir.to_str().expect("dir"),
                "-c",
                "user.email=fixture@example.com",
                "-c",
                "user.name=fixture",
                "commit",
                "-q",
                "-m",
                "symbol fixture",
            ])
            .status()
            .expect("commit")
            .success()
    );
    let read = rheo_host::insight::read_report(
        &dir,
        "src/lib.rs",
        &rheo_host::insight::ReadOptions {
            function: Some("total".to_string()),
            ..Default::default()
        },
    )
    .expect("read");
    let hash = read["function_hashes"]["total"]
        .as_str()
        .expect("function hash")
        .to_string();
    let outline_read = rheo_host::insight::read_report(
        &dir,
        "src/lib.rs",
        &rheo_host::insight::ReadOptions::default(),
    )
    .expect("outline read");
    let outline_names: Vec<&str> = outline_read["outline"]
        .as_array()
        .expect("outline")
        .iter()
        .filter_map(|row| row["name"].as_str())
        .collect();
    assert!(
        outline_names.contains(&"tests::total_counts"),
        "{outline_read}"
    );
    let test_hash = outline_read["function_hashes"]["tests::total_counts"]
        .as_str()
        .expect("test symbol hash")
        .to_string();
    let root = dir.to_string_lossy().to_string();
    let after = "/// Returns the number of values.\npub fn total(values: &[i64]) -> i64 {\n    let count = values.len();\n    count as i64\n}";
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_MCP_LOG", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    for request in [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        json!({
            "jsonrpc":"2.0",
            "id":2,
            "method":"tools/call",
            "params":{"name":"read","arguments":{
                "path":"src/lib.rs","function":"total","root":root
            }}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":3,
            "method":"tools/call",
            "params":{"name":"change","arguments":{
                "path":"src/lib.rs",
                "symbol":"total",
                "content":after,
                "write":false,
                "root":root,
                "expect_hashes":{"src/lib.rs:total":hash}
            }}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":4,
            "method":"tools/call",
            "params":{"name":"change","arguments":{
                "path":"src/lib.rs",
                "symbol":"total",
                "content":after,
                "write":true,
                "root":root,
                "expect_hashes":{"src/lib.rs:total":hash}
            }}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":5,
            "method":"tools/call",
            "params":{"name":"change","arguments":{
                "path":"src/lib.rs",
                "symbol":"tests::total_counts",
                "old_string":"assert_eq!(total(&[1, 2]), 2);",
                "new_string":"let values = [1, 2];\n        assert_eq!(total(&values), 2);",
                "write":false,
                "root":root,
                "expect_hashes":{"src/lib.rs:tests::total_counts":test_hash}
            }}
        }),
        json!({
            "jsonrpc":"2.0",
            "id":6,
            "method":"tools/call",
            "params":{"name":"change","arguments":{
                "path":"src/lib.rs",
                "symbol":"tests::total_counts",
                "old_string":"assert_eq!(total(&[1, 2]), 2);",
                "new_string":"let values = [1, 2];\n        assert_eq!(total(&values), 2);",
                "write":true,
                "root":root,
                "expect_hashes":{"src/lib.rs:tests::total_counts":test_hash}
            }}
        }),
    ] {
        writeln!(stdin, "{request}").expect("write");
    }
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let responses: std::collections::BTreeMap<u64, Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str::<Value>(line).expect("json"))
        .filter_map(|response| response["id"].as_u64().map(|id| (id, response)))
        .collect();
    let read_response = &responses[&2];
    let read_structured = &read_response["result"]["structuredContent"];
    assert!(
        read_structured["impact"]["counts"]["references"]
            .as_u64()
            .unwrap_or(0)
            >= 1,
        "{read_structured}"
    );
    assert!(
        read_structured["impact"]["counts"]["tests"]
            .as_u64()
            .unwrap_or(0)
            >= 1,
        "{read_structured}"
    );
    assert!(
        read_structured["impact"]["counts"]["docs"]
            .as_u64()
            .unwrap_or(0)
            >= 1,
        "{read_structured}"
    );
    let read_text = read_response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(read_text.contains("change impact: total"), "{read_text}");

    let preview = &responses[&3];
    assert_eq!(preview["result"]["isError"], false, "{preview}");
    let preview_text = preview["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        preview_text.contains("change impact: total"),
        "{preview_text}"
    );
    let change_impact = &preview["result"]["structuredContent"]["report"]["change_impact"];
    assert_eq!(change_impact[0]["symbol"], "total", "{change_impact}");
    assert!(
        change_impact[0]["counts"]["tests"].as_u64().unwrap_or(0) >= 1,
        "{change_impact}"
    );

    let write = &responses[&4];
    assert_eq!(write["result"]["isError"], false, "{write}");
    let write_text = write["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(write_text.contains("status: written"), "{write_text}");
    let hints = write["result"]["structuredContent"]["follow_up"]["hints"]
        .as_array()
        .expect("follow-up hints");
    assert!(!hints.is_empty(), "{hints:?}");
    let ranks: Vec<i64> = hints
        .iter()
        .map(|hint| hint["rank"].as_i64().expect("rank"))
        .collect();
    assert!(
        ranks.windows(2).all(|pair| pair[0] >= pair[1]),
        "hints must be ranked: {hints:?}"
    );
    assert!(
        hints.iter().any(|hint| hint["kind"] == "impact"
            && !hint["apply"].is_null()
            && hint["priority"].is_string()),
        "{hints:?}"
    );
    let test = write["result"]["structuredContent"]["report"]["oracle"]["test"]
        .as_str()
        .unwrap_or_default();
    assert!(test.contains("total_counts"), "{test}");
    assert!(!test.contains("twice_works"), "{test}");
    let after_file = std::fs::read_to_string(&lib).expect("written lib");
    assert!(
        after_file.contains("let count = values.len();"),
        "{after_file}"
    );
    assert!(after_file.contains("pub fn twice"), "{after_file}");
    assert!(!after_file.contains("pub pub"), "{after_file}");
    assert_eq!(
        after_file.matches("Returns the number of values.").count(),
        1,
        "symbol replacement must include the leading doc comment once: {after_file}"
    );
    let test_preview = &responses[&5];
    assert_eq!(test_preview["result"]["isError"], false, "{test_preview}");
    let test_preview_text = test_preview["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(
        test_preview_text.contains("status: preview"),
        "{test_preview_text}"
    );
    assert!(
        test_preview_text.contains("diff: +2/-1"),
        "{test_preview_text}"
    );
    let test_diff = &test_preview["result"]["structuredContent"]["report"]["diff_summary"];
    assert_eq!(test_diff["added"], 2, "{test_preview}");
    assert_eq!(test_diff["removed"], 1, "{test_preview}");
    let test_write = &responses[&6];
    assert_eq!(test_write["result"]["isError"], false, "{test_write}");
    let final_file = std::fs::read_to_string(&lib).expect("written test lib");
    assert!(final_file.contains("let values = [1, 2];"), "{final_file}");
    assert!(final_file.contains("fn total_counts()"), "{final_file}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rheo_inspect_image_describes_multiple_paths_independently() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("rheo-mcp-image-paths-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    for name in ["source.png", "render.png"] {
        std::fs::write(
            dir.join(name),
            [
                0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D',
                b'R', 0, 0, 0, 1, 0, 0, 0, 1,
            ],
        )
        .expect("image");
    }
    let model = dir.join("model.gguf");
    std::fs::write(&model, b"model").expect("model");
    let mmproj = dir.join("mmproj.gguf");
    std::fs::write(&mmproj, b"mmproj").expect("mmproj");
    let capture = dir.join("args.txt");
    let script = dir.join("vision.sh");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ -n \"${RHEO_TEST_ARGS:-}\" ]; then printf '%s\\n' \"$@\" >> \"$RHEO_TEST_ARGS\"; fi\necho 'A test scene: a red door and a window.'\n",
    )
    .expect("script");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["mcp", "serve"])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", &script)
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn rheo-mcp");
    let mut stdin = child.stdin.take().expect("stdin");
    writeln!(
        stdin,
        "{}",
        json!({
            "jsonrpc":"2.0",
            "id":1,
            "method":"tools/call",
            "params":{
                "name":"inspect_image",
                "arguments":{
                    "paths":["source.png", "render.png"],
                    "roles":["source", "render"],
                    "question":"Compare the source and render side by side.",
                    "root":dir.to_string_lossy()
                }
            }
        })
    )
    .expect("write request");
    drop(stdin);
    let output = child.wait_with_output().expect("rheo-mcp output");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let response: Value = stdout
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("json response"))
        .expect("response");
    assert_eq!(response["result"]["isError"], false, "{response}");
    let text = response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default();
    assert!(text.contains("images: 2"), "{text}");
    assert!(text.contains("roles: source, render"), "{text}");
    assert!(text.contains("## image 1/2, role: source"), "{text}");
    assert!(text.contains("## image 2/2, role: render"), "{text}");
    let seen = std::fs::read_to_string(&capture).expect("capture");
    assert_eq!(
        seen.lines().filter(|line| *line == "--image").count(),
        4,
        "two passes per image (two images): {seen}"
    );
    assert!(seen.contains("image 1 of 2"), "{seen}");
    assert!(seen.contains("image 2 of 2"), "{seen}");
    assert!(seen.contains("do not compare"), "{seen}");
    let _ = std::fs::remove_dir_all(&dir);
}
