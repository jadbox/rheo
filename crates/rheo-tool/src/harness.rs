//! The agent harness's own tool rows: the tools a client (OpenCode, or the
//! refactored `rheo` CLI) exposes. The service receives them in `tools[]`; the
//! CLI declares them locally. One table, so a plan is the same on both.

use crate::catalog::Catalog;
use serde_json::{Value, json};

/// The harness tool rows, in declaration order.
pub fn tools() -> Value {
    json!([
        row(
            "read",
            "Read a file or list a directory.",
            json!({
                "type": "object",
                "properties": {"filePath": {"type": "string"}},
                "required": ["filePath"]
            })
        ),
        row(
            "write",
            "Write a whole file.",
            json!({
                "type": "object",
                "properties": {"filePath": {"type": "string"}, "content": {"type": "string"}},
                "required": ["filePath", "content"]
            })
        ),
        row(
            "edit",
            "Replace one exact string in a file.",
            json!({
                "type": "object",
                "properties": {
                    "filePath": {"type": "string"},
                    "oldString": {"type": "string"},
                    "newString": {"type": "string"}
                },
                "required": ["filePath", "oldString", "newString"]
            })
        ),
        row(
            "glob",
            "Find paths by glob.",
            json!({
                "type": "object",
                "properties": {"pattern": {"type": "string"}},
                "required": ["pattern"]
            })
        ),
        row(
            "grep",
            "Search file contents.",
            json!({
                "type": "object",
                "properties": {"pattern": {"type": "string"}},
                "required": ["pattern"]
            })
        ),
        row(
            "bash",
            "Run a shell command.",
            json!({
                "type": "object",
                "properties": {"command": {"type": "string"}},
                "required": ["command"]
            })
        ),
        row(
            "webfetch",
            "Fetch a public URL.",
            json!({
                "type": "object",
                "properties": {"url": {"type": "string"}},
                "required": ["url"]
            })
        ),
        row(
            "websearch",
            "Search the web.",
            json!({
                "type": "object",
                "properties": {"query": {"type": "string"}},
                "required": ["query"]
            })
        ),
        row(
            "download",
            "Write fetched bytes under the root after a binary-safe check.",
            json!({
                "type": "object",
                "properties": {
                    "url": {"type": "string"},
                    "filePath": {"type": "string"},
                    "content": {"type": "string"}
                },
                "required": ["url", "filePath", "content"]
            })
        )
    ])
}

/// The catalog over the harness rows. None of these are engine-native names.
pub fn catalog() -> Result<Catalog, String> {
    Catalog::parse(Some(&tools()), &[])
}

fn row(name: &str, description: &str, parameters: Value) -> Value {
    json!({
        "type": "function",
        "function": {
            "name": name,
            "description": description,
            "parameters": parameters
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Capability;

    #[test]
    fn the_harness_catalog_has_the_local_and_lookup_tools() {
        let catalog = catalog().expect("catalog");
        assert_eq!(catalog.names().len(), 9);
        assert!(catalog.get("webfetch").expect("fetch").external());
        assert!(catalog.get("websearch").expect("search").external());
        assert!(catalog.get("read").is_ok());
        assert!(catalog.get("bash").is_ok());
    }

    /// 9.1: every OpenCode tool schema is accepted by its exact name, with the
    /// declared capability; an undeclared name and a resource method refuse.
    #[test]
    fn the_full_opencode_tool_set_is_accepted_without_mangling() {
        let catalog = catalog().expect("catalog");
        let expected = [
            ("read", Capability::FileRead),
            ("write", Capability::FileWrite),
            ("edit", Capability::FileWrite),
            ("glob", Capability::Glob),
            ("grep", Capability::Grep),
            ("bash", Capability::Shell),
            ("webfetch", Capability::WebFetch),
            ("websearch", Capability::WebSearch),
            ("download", Capability::Download),
        ];
        assert_eq!(catalog.names().len(), expected.len());
        for (name, capability) in expected {
            let spec = catalog
                .get(name)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            assert_eq!(spec.name, name, "the name is not mangled");
            assert_eq!(spec.capability, capability, "{name}");
        }
        assert!(
            catalog
                .get("web_fetch")
                .unwrap_err()
                .contains("tool_undeclared")
        );
        assert!(
            catalog
                .get("resources/list")
                .unwrap_err()
                .contains("resource_not_callable")
        );
    }
}
