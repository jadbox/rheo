//! The declared-tool catalog. One exact name selects one spec; the origin says
//! who declared it and the capability says which policy its calls must pass.
//!
//! The caller supplies its own native names, so the service and the CLI share
//! this law over different tool sets. A foreign name is never suffix-matched to
//! a native tool.

use serde_json::{Value, json};
use std::collections::BTreeMap;

/// A resource method is not a tool, even when a client spells it in
/// `tools/call`.
pub const RESOURCES_LIST: &str = "resources/list";

/// The known capability of a declared name. A name outside this table is
/// [`Capability::Other`]; the table is data, not a per-tool branch.
const CAPABILITIES: &[(&str, Capability)] = &[
    ("webfetch", Capability::WebFetch),
    ("websearch", Capability::WebSearch),
    ("read", Capability::FileRead),
    ("write", Capability::FileWrite),
    ("edit", Capability::FileWrite),
    ("glob", Capability::Glob),
    ("grep", Capability::Grep),
    ("bash", Capability::Shell),
    ("download", Capability::Download),
];

/// Who declared the tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// A client `tools[]` row.
    Client,
    /// An operator-configured MCP server.
    Mcp,
    /// One of the caller's own names.
    Native,
}

impl Origin {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Client => "client",
            Self::Mcp => "mcp",
            Self::Native => "native",
        }
    }
}

/// What the call must be allowed to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    /// A network fetch; the URL guard runs before the call.
    WebFetch,
    /// A network search; the query is the only slot.
    WebSearch,
    /// A local file read.
    FileRead,
    /// A local file write; the certificate path owns prose, the adapter owns code.
    FileWrite,
    /// A path glob under the root.
    Glob,
    /// A content search under the root.
    Grep,
    /// A shell command; the harness owns execution.
    Shell,
    /// A validated external byte download, written under the root.
    Download,
    /// A native engine tool.
    Native,
    /// A declared tool with no first-slice policy.
    Other,
}

impl Capability {
    pub fn label(&self) -> &'static str {
        match self {
            Self::WebFetch => "web_fetch",
            Self::WebSearch => "web_search",
            Self::FileRead => "file_read",
            Self::FileWrite => "file_write",
            Self::Glob => "glob",
            Self::Grep => "grep",
            Self::Shell => "shell",
            Self::Download => "download",
            Self::Native => "native",
            Self::Other => "other",
        }
    }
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
    /// Returns `true` when `matches!( self.capability, Capability::WebFetch | Capability::WebSearch )`.
    pub fn external(&self) -> bool {
        matches!(
            self.capability,
            Capability::WebFetch | Capability::WebSearch
        )
    }
}

/// One call to a declared tool: the exact name and the argument object.
/// The plan's step and the service's completion both name this type.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCall {
    pub name: String,
    pub arguments: Value,
}

impl ToolCall {
    pub fn new(name: impl Into<String>, arguments: Value) -> Self {
        Self {
            name: name.into(),
            arguments,
        }
    }
}

/// The exact-name catalog.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    entries: BTreeMap<String, ToolSpec>,
}

impl Catalog {
    /// Parse `tools[].function.{name, parameters|inputSchema}` against the
    /// caller's native names. A duplicate name or a resource method refuses.
    pub fn parse(tools: Option<&Value>, native: &[&str]) -> Result<Self, String> {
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
            let origin = origin_of(name, native);
            let spec = ToolSpec {
                name: name.to_string(),
                description,
                schema,
                origin,
                capability: capability_of(name, origin),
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

    /// Record a discovered spec. A duplicate name refuses; the caller decides
    /// whether that is a declaration error or a namespace collision.
    pub fn insert(&mut self, spec: ToolSpec) -> Result<(), String> {
        if self.entries.contains_key(&spec.name) {
            return Err(format!("tool_duplicate: `{}` is declared twice", spec.name));
        }
        self.entries.insert(spec.name.clone(), spec);
        Ok(())
    }

    /// Merge another catalog. A name declared by both sources refuses; there
    /// is no last-wins shadowing.
    pub fn extend(&mut self, other: &Catalog) -> Result<(), String> {
        for spec in other.entries.values() {
            if self.entries.contains_key(&spec.name) {
                return Err(format!(
                    "tool_duplicate: `{}` is declared by two sources",
                    spec.name
                ));
            }
            self.entries.insert(spec.name.clone(), spec.clone());
        }
        Ok(())
    }

    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// Every declared spec, in name order.
    pub fn specs(&self) -> impl Iterator<Item = &ToolSpec> {
        self.entries.values()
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
            .find(|spec| spec.origin == Origin::Native && matches_native(&spec.name, base))
            .map(|spec| spec.name.as_str())
    }

    /// The declared tools with a capability, for deterministic selection.
    pub fn implementers(&self, capability: Capability) -> Vec<&ToolSpec> {
        self.entries
            .values()
            .filter(|spec| spec.capability == capability)
            .collect()
    }
}

fn is_resource_method(name: &str) -> bool {
    name == RESOURCES_LIST || name.starts_with("resources/")
}

fn origin_of(name: &str, native: &[&str]) -> Origin {
    if native.iter().any(|base| matches_native(name, base)) {
        Origin::Native
    } else {
        Origin::Client
    }
}

/// A native name, or the legacy `rheo_` prefix the server once added.
fn matches_native(name: &str, base: &str) -> bool {
    name == base || name.strip_prefix("rheo_") == Some(base)
}

fn capability_of(name: &str, origin: Origin) -> Capability {
    if let Some((_, capability)) = CAPABILITIES.iter().find(|(known, _)| *known == name) {
        *capability
    } else if origin == Origin::Native {
        Capability::Native
    } else {
        Capability::Other
    }
}

/// The capability a declared name carries, before its origin is known.
pub fn capability(name: &str) -> Capability {
    CAPABILITIES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, capability)| *capability)
        .unwrap_or(Capability::Other)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NATIVE: [&str; 8] = [
        "rheo_query",
        "rheo_check",
        "rheo_read_resource",
        "rheo_list_resources",
        "rheo_plan",
        "rheo_help",
        "rheo_build",
        "rheo_join",
    ];

    fn parse(rows: Value) -> Result<Catalog, String> {
        Catalog::parse(Some(&rows), &NATIVE)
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
        assert_eq!(catalog.implementers(Capability::WebFetch).len(), 1);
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
        assert!(catalog.native_alias("rheo_query").is_none());
        let legacy = parse(json!([
            {"type":"function","function":{"name":"rheo_rheo_query","parameters":{}}}
        ]))
        .expect("legacy catalog");
        assert_eq!(legacy.native_alias("rheo_query"), Some("rheo_rheo_query"));
    }

    #[test]
    fn the_same_law_parses_a_different_native_set() {
        // The 9.5 CLI seam: another surface declares another native set.
        let cli = Catalog::parse(
            Some(&json!([
                {"type":"function","function":{"name":"read","parameters":{}}},
                {"type":"function","function":{"name":"bash","parameters":{}}}
            ])),
            &["read", "bash"],
        )
        .expect("cli catalog");
        assert_eq!(cli.get("read").expect("read").origin, Origin::Native);
        // The capability table names the policy, whatever the origin.
        assert_eq!(
            cli.get("read").expect("read").capability,
            Capability::FileRead
        );
        assert_eq!(cli.get("bash").expect("bash").capability, Capability::Shell);
        assert!(cli.native_alias("query").is_none());
    }
}
