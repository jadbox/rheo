//! Public facade over the typed operation kernel and its tool registry.
//!
//! CLI, stdio MCP, and the HTTP service bind tool names and JSON arguments
//! here; schemas, aliases, in-process execution, and result envelopes stay in
//! one registry.

use crate::mcp::SessionCache;
use serde_json::{Value, json};

pub use crate::mcp::SessionCache as ToolSessions;

/// The canonical prefix-neutral MCP tool registry.
pub fn tool_definitions() -> Vec<Value> {
    crate::operations::tools()
        .iter()
        .map(crate::operations::tool_json)
        .collect()
}

/// One service tool name for a canonical operation: `help` stays the legacy
/// hyphen spelling, every other operation gains the `rheo_` prefix.
pub fn service_tool_name(name: &str) -> String {
    if name == "help" {
        "rheo-help".to_string()
    } else {
        format!("rheo_{name}")
    }
}

/// The shared registry projected onto the service `/mcp` naming convention.
/// The service owns its root, so the client-overridable `root` property is
/// removed from every projected schema.
pub fn service_tool_definitions() -> Vec<Value> {
    tool_definitions()
        .into_iter()
        .map(|mut tool| {
            if let Some(name) = tool.get("name").and_then(Value::as_str).map(str::to_string) {
                tool["name"] = json!(service_tool_name(&name));
            }
            if let Some(schema) = tool.get_mut("inputSchema") {
                if let Some(properties) =
                    schema.get_mut("properties").and_then(Value::as_object_mut)
                {
                    properties.remove("root");
                }
                if let Some(required) = schema.get_mut("required").and_then(Value::as_array_mut) {
                    required.retain(|value| value.as_str() != Some("root"));
                }
            }
            tool
        })
        .collect()
}

/// Canonical operation name for a tool alias; `None` means unknown.
pub fn canonical_name(name: &str) -> Option<&'static str> {
    crate::operations::canonical_name(name)
}

/// Execute one `tools/call` params object through the one MCP result envelope.
pub fn call_tool(params: &Value, sessions: &mut SessionCache) -> Result<Value, String> {
    crate::mcp::call(params, sessions)
}
