//! `rheo mcp serve` — Rheo as a local MCP server.
//!
//! The server is a thin stdio transport over the shipped `rheo` CLI. Every
//! tool is prefixed `rheo_`, so a call is visibly Rheo's, and the read-only
//! tools stay read-only. `rheo_heal_write` is the one mutation and says so.

use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, ExitCode};

pub(crate) fn command(args: &[String]) -> Result<ExitCode, String> {
    match args {
        [] => serve_stdio(),
        [arg] if arg == "serve" => serve_stdio(),
        [arg] if arg == "--help" || arg == "-h" => {
            println!("rheo mcp serve — the stdio MCP server (tools are rheo_*)");
            Ok(ExitCode::SUCCESS)
        }
        [other] => Err(format!("mcp: unknown argument `{other}`; use `rheo mcp serve`")),
        _ => Err("mcp: use `rheo mcp serve`".to_string()),
    }
}

fn serve_stdio() -> Result<ExitCode, String> {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(&line) {
            Ok(request) => request,
            Err(error) => {
                let _ = writeln!(
                    stdout,
                    "{}",
                    json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":error.to_string()}})
                );
                let _ = stdout.flush();
                continue;
            }
        };
        let method = request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if method.starts_with("notifications/") {
            continue;
        }
        let id = request.get("id").cloned();
        let response = match method {
            "initialize" => Ok(json!({
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "rheo", "version": "0.1.0"}
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools()})),
            "tools/call" => call(&request["params"]),
            other => Err(format!("unknown method `{other}`")),
        };
        if let Some(id) = id {
            let message = match response {
                Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
                Err(error) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {"code": -32601, "message": error}
                }),
            };
            let _ = writeln!(stdout, "{message}");
            let _ = stdout.flush();
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn root_property() -> Value {
    json!({"type": "string", "description": "Workspace root; defaults to the server's current directory."})
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required
        }
    })
}

fn tools() -> Value {
    json!([
        tool(
            "rheo_report",
            "Read a project report: bodies, operations, duplicates, contracts, surface.",
            json!({"path": {"type": "string", "description": "File or directory to report."}, "root": root_property()}),
            &["path"]
        ),
        tool(
            "rheo_audit",
            "Read-only audit of a file or directory: dead code, duplicates, contract findings.",
            json!({"path": {"type": "string"}, "root": root_property()}),
            &["path"]
        ),
        tool(
            "rheo_explain",
            "Explain a function from its body and contract.",
            json!({"file": {"type": "string"}, "function": {"type": "string"}, "root": root_property()}),
            &["file", "function"]
        ),
        tool(
            "rheo_check",
            "Re-read a function's body exactly; a round-trip check, not a goal comparison.",
            json!({"file": {"type": "string"}, "function": {"type": "string"}, "root": root_property()}),
            &["file", "function"]
        ),
        tool(
            "rheo_contract",
            "Assess a function's doc contract against its body; read-only.",
            json!({"file": {"type": "string"}, "function": {"type": "string"}, "root": root_property()}),
            &["file", "function"]
        ),
        tool(
            "rheo_assess",
            "Compare a stated goal with a function's body; read-only.",
            json!({"file": {"type": "string"}, "function": {"type": "string"}, "goal": {"type": "string"}, "root": root_property()}),
            &["file", "function", "goal"]
        ),
        tool(
            "rheo_prose",
            "Compare a stated goal with a document's claims; read-only.",
            json!({"file": {"type": "string"}, "goal": {"type": "string"}, "root": root_property()}),
            &["file", "goal"]
        ),
        tool(
            "rheo_heal_preview",
            "Preview the healed body for a goal mismatch; writes nothing.",
            json!({"file": {"type": "string"}, "function": {"type": "string"}, "goal": {"type": "string"}, "root": root_property()}),
            &["file", "function", "goal"]
        ),
        tool(
            "rheo_heal_write",
            "Apply the healed body, run the crate suite, and restore on red. This mutates the file.",
            json!({"file": {"type": "string"}, "function": {"type": "string"}, "goal": {"type": "string"}, "root": root_property()}),
            &["file", "function", "goal"]
        ),
        tool(
            "rheo_demo",
            "Run the six acts over a pinned repo with a demo.json; prints one ledger.",
            json!({"dir": {"type": "string"}}),
            &["dir"]
        ),
        tool(
            "rheo_receipt",
            "Verify a persisted repair or heal receipt.",
            json!({"ledger": {"type": "string"}}),
            &["ledger"]
        ),
        tool(
            "rheo_simplify",
            "Preview the local simplifier's diff; writes nothing.",
            json!({"file": {"type": "string"}, "root": root_property()}),
            &["file"]
        )
    ])
}

fn call(params: &Value) -> Result<Value, String> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or("missing tool name")?;
    let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
    let text = |key: &str| arguments.get(key).and_then(Value::as_str);
    let root = text("root");
    let file = text("file");
    let function = text("function");
    let goal = text("goal");
    let target = || match (file, function) {
        (Some(file), Some(function)) => Ok(format!("{file}:{function}")),
        _ => Err("file and function are required".to_string()),
    };
    let cli = match name {
        "rheo_report" => vec![
            "ask".to_string(),
            "-p".to_string(),
            format!("report {}", text("path").ok_or("path is required")?),
        ],
        "rheo_audit" => vec![
            "ask".to_string(),
            format!("audit {}", text("path").ok_or("path is required")?),
        ],
        "rheo_explain" => vec![
            "ask".to_string(),
            format!(
                "explain {} in {}",
                function.ok_or("function is required")?,
                file.ok_or("file is required")?
            ),
        ],
        "rheo_check" => vec!["ask".to_string(), format!("check {}", target()?)],
        "rheo_contract" => vec!["receipt".to_string(), "--assess".to_string(), target()?],
        "rheo_assess" => vec![
            "receipt".to_string(),
            "--assess".to_string(),
            target()?,
            "--goal".to_string(),
            goal.ok_or("goal is required")?.to_string(),
        ],
        "rheo_prose" => vec![
            "receipt".to_string(),
            "--assess".to_string(),
            file.ok_or("file is required")?.to_string(),
            "--prose".to_string(),
            "--goal".to_string(),
            goal.ok_or("goal is required")?.to_string(),
        ],
        "rheo_heal_preview" => vec![
            "heal".to_string(),
            target()?,
            "--goal".to_string(),
            goal.ok_or("goal is required")?.to_string(),
        ],
        "rheo_heal_write" => vec![
            "heal".to_string(),
            target()?,
            "--goal".to_string(),
            goal.ok_or("goal is required")?.to_string(),
            "--write".to_string(),
        ],
        "rheo_demo" => vec![
            "demo".to_string(),
            text("dir").ok_or("dir is required")?.to_string(),
        ],
        "rheo_receipt" => vec![
            "receipt".to_string(),
            "--ledger".to_string(),
            text("ledger").ok_or("ledger is required")?.to_string(),
        ],
        "rheo_simplify" => vec![
            "ask".to_string(),
            format!("simplify {}", file.ok_or("file is required")?),
        ],
        other => return Err(format!("unknown tool `{other}`")),
    };
    let bin = std::env::var_os("RHEO_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(rheo_bin);
    let mut command = Command::new(&bin);
    command.args(&cli);
    if let Some(root) = root {
        command.current_dir(root);
    }
    let output = command
        .output()
        .map_err(|error| format!("rheo: {}: {error}", bin.display()))?;
    let mut content = String::from_utf8_lossy(&output.stdout).to_string();
    content.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok(json!({
        "content": [{"type": "text", "text": content}],
        "isError": !output.status.success()
    }))
}

fn rheo_bin() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("rheo"))
}
