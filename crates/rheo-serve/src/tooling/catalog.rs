//! The declared-tool catalog. One exact name selects one spec; the origin says
//! who declared it and the capability says which policy its calls must pass.
//!
//! The catalog is the `tools[]` view of the request, not a second registry:
//! `tools/list` keeps its native definitions and this catalog only answers
//! `tools/call`.

use crate::{
    TOOL_BUILD, TOOL_CHECK, TOOL_HELP, TOOL_JOIN, TOOL_LIST, TOOL_PLAN, TOOL_QUERY, TOOL_READ,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A resource method is not a tool, even when a client spells it in
/// `tools/call`.
pub const RESOURCES_LIST: &str = "resources/list";

const NATIVE: [&str; 8] = [
    TOOL_QUERY, TOOL_CHECK, TOOL_READ, TOOL_LIST, TOOL_PLAN, TOOL_HELP, TOOL_BUILD, TOOL_JOIN,
];

/// Who declared the tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A client `tools[]` row.
    Client,
    /// A future MCP server registration (9.2).
    Mcp,
    /// One of the engine's own names.
    Native,
}

/// What the call must be allowed to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    /// A network fetch; the URL guard runs before the call.
    WebFetch,
    /// A native engine tool.
    Native,
    /// A declared tool with no first-slice policy.
    Other,
}

/// One declared function.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub schema: Value,
    pub origin: Origin,
    pub capability: Capability,
}

impl ToolSpec {
    /// True when a result from this tool is external provenance.
    pub fn external(&self) -> bool {
        self.capability == Capability::WebFetch
    }
}

/// The exact-name catalog.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    entries: BTreeMap<String, ToolSpec>,
}

impl Catalog {
    /// Parse `tools[].function.{name, parameters|inputSchema}`. A duplicate name
    /// or a resource method refuses by name.
    pub fn parse(tools: Option<&Value>) -> Result<Self, String> {
        let mut catalog = Self::default();
        let Some(array) = tools.and_then(Value::as_array) else {
            return Ok(catalog);
        };
        for tool in array {
            let function = tool.get("function").unwrap_or(tool);
            let name = function
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "tool_declaration: a tool has no name".to_string())?;
            if is_resource_method(name) {
                return Err(format!("resource_not_callable: `{name}` is not a tool"));
            }
            let description = function
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let schema = function
                .get("parameters")
                .or_else(|| function.get("inputSchema"))
                .cloned()
                .unwrap_or_else(|| json!({"type": "object", "properties": {}}));
            let origin = origin_of(name);
            let capability = capability_of(name, origin);
            let spec = ToolSpec {
                name: name.to_string(),
                description,
                schema,
                origin,
                capability,
            };
            if catalog.entries.insert(name.to_string(), spec).is_some() {
                return Err(format!("tool_duplicate: `{name}` is declared twice"));
            }
        }
        Ok(catalog)
    }

    /// Exact-name lookup. Unknown and resource names refuse by name.
    pub fn get(&self, name: &str) -> Result<&ToolSpec, String> {
        if is_resource_method(name) {
            return Err(format!("resource_not_callable: `{name}` is not a tool"));
        }
        self.entries
            .get(name)
            .ok_or_else(|| format!("tool_undeclared: `{name}` is not declared"))
    }

    /// The declared names, for the research heuristic. Exact-name selection
    /// still goes through `get`.
    pub fn names(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    /// Resolve a native base to the declared alias, if any. The legacy server
    /// prefix (`rheo_<base>`) is accepted; a foreign name is not.
    pub fn native_alias(&self, base: &str) -> Option<&str> {
        self.entries
            .values()
            .find(|spec| {
                spec.origin == Origin::Native
                    && (spec.name == base
                        || spec
                            .name
                            .strip_suffix(&format!("_{base}"))
                            .is_some_and(|prefix| prefix == "rheo"))
            })
            .map(|spec| spec.name.as_str())
    }
}

fn is_resource_method(name: &str) -> bool {
    name == RESOURCES_LIST || name.starts_with("resources/")
}

fn native_name(name: &str) -> bool {
    NATIVE.contains(&name)
}

fn origin_of(name: &str) -> Origin {
    if native_name(name)
        || NATIVE.iter().any(|base| {
            name.strip_suffix(&format!("_{base}"))
                .is_some_and(|prefix| prefix == "rheo")
        })
    {
        Origin::Native
    } else {
        Origin::Client
    }
}

fn capability_of(name: &str, origin: Origin) -> Capability {
    if name == "webfetch" {
        Capability::WebFetch
    } else if origin == Origin::Native {
        Capability::Native
    } else {
        Capability::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(rows: Value) -> Result<Catalog, String> {
        Catalog::parse(Some(&rows))
    }

    #[test]
    fn a_declared_webfetch_is_exact_and_external() {
        let catalog = parse(json!([{
            "type": "function",
            "function": {
                "name": "webfetch",
                "description": "fetch a url",
                "parameters": {"type": "object", "properties": {"url": {"type": "string"}}, "required": ["url"]}
            }
        }]))
        .expect("catalog");
        let spec = catalog.get("webfetch").expect("exact name");
        assert_eq!(spec.origin, Origin::Client);
        assert_eq!(spec.capability, Capability::WebFetch);
        assert!(spec.external());
        assert!(catalog.get("web_fetch").is_err());
    }

    #[test]
    fn a_duplicate_or_unknown_name_refuses() {
        let duplicate = parse(json!([
            {"type":"function","function":{"name":"webfetch","parameters":{}}},
            {"type":"function","function":{"name":"webfetch","parameters":{}}}
        ]));
        assert!(duplicate.unwrap_err().contains("tool_duplicate"));
        let catalog = parse(json!([])).expect("empty");
        assert!(
            catalog
                .get("webfetch")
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

    #[test]
    fn a_foreign_name_is_not_a_native_suffix_match() {
        let catalog = parse(json!([
            {"type":"function","function":{"name":"webfetch","parameters":{}}}
        ]))
        .expect("catalog");
        assert!(catalog.native_alias(TOOL_QUERY).is_none());
        let legacy = parse(json!([
            {"type":"function","function":{"name":"rheo_rheo_query","parameters":{}}}
        ]))
        .expect("legacy catalog");
        assert_eq!(legacy.native_alias(TOOL_QUERY), Some("rheo_rheo_query"));
    }
}
