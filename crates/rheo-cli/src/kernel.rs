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
pub fn service_tool_definitions() -> Vec<Value> {
    tool_definitions()
        .into_iter()
        .map(|mut tool| {
            if let Some(name) = tool.get("name").and_then(Value::as_str).map(str::to_string) {
                tool["name"] = json!(service_tool_name(&name));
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn registry_projects_shared_tools_for_the_service() {
        let canonical = tool_definitions();
        let service = service_tool_definitions();
        assert_eq!(canonical.len(), service.len());
        let names: Vec<&str> = canonical
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert!(names.contains(&"read"));
        assert!(names.contains(&"grep"));
        assert!(names.contains(&"change"));
        assert!(names.contains(&"ask"));
        let projected: Vec<&str> = service
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert!(projected.contains(&"rheo_read"));
        assert!(projected.contains(&"rheo_grep"));
        assert!(projected.contains(&"rheo_change"));
        assert!(projected.contains(&"rheo-help"));
        assert_eq!(service_tool_name("ask"), "rheo_ask");
        assert_eq!(canonical_name("rheo_read"), Some("read"));
        assert_eq!(canonical_name("write"), Some("change"));
        assert_eq!(canonical_name("rheo_nope"), None);
    }

    #[test]
    fn call_tool_runs_help_through_the_shared_envelope() {
        let mut sessions = SessionCache::default();
        let result = call_tool(&json!({"name": "help", "arguments": {}}), &mut sessions)
            .expect("help result");
        assert_eq!(result["isError"], false);
        assert!(
            result["content"][0]["text"]
                .as_str()
                .is_some_and(|text| !text.is_empty())
        );
    }
}
