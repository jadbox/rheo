//! Public facade tests for the shared operation registry.

use rheo_ops::kernel::{
    ToolSessions, call_tool, canonical_name, service_tool_definitions, service_tool_name,
    tool_definitions,
};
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
    for expected in ["read", "grep", "change", "ask", "review", "agent_task"] {
        assert!(names.contains(&expected), "missing {expected}");
    }
    let projected: Vec<&str> = service
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for expected in ["rheo_read", "rheo_grep", "rheo_change", "rheo-help"] {
        assert!(projected.contains(&expected), "missing {expected}");
    }
    for tool in &service {
        assert!(
            tool["inputSchema"]["properties"].get("root").is_none(),
            "service schema must not advertise an overridable root: {tool}"
        );
    }
    assert_eq!(service_tool_name("ask"), "rheo_ask");
    assert_eq!(canonical_name("rheo_read"), Some("read"));
    assert_eq!(canonical_name("write"), Some("change"));
    assert_eq!(canonical_name("rheo_nope"), None);
}

#[test]
fn call_tool_runs_help_through_the_shared_envelope() {
    let mut sessions = ToolSessions::default();
    let result =
        call_tool(&json!({"name": "help", "arguments": {}}), &mut sessions).expect("help result");
    assert_eq!(result["isError"], false);
    assert!(
        result["content"][0]["text"]
            .as_str()
            .is_some_and(|text| !text.is_empty())
    );
}
