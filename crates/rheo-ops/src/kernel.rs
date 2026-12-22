//! Public facade over the typed operation kernel and its tool registry.
//!
//! CLI, stdio MCP, and the HTTP service bind tool names and JSON arguments
//! here; schemas, aliases, in-process execution, and result envelopes stay in
//! one registry.

use crate::mcp::SessionCache;
use serde_json::{Value, json};
use std::fmt;
use std::path::{Component, Path, PathBuf};

pub use crate::mcp::SessionCache as ToolSessions;

/// Typed error returned by the operation kernel so transports map argument,
/// policy/refusal, and internal failures consistently.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KernelError {
    InvalidArgs(String),
    Refused(String),
    Internal(String),
}

impl KernelError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::InvalidArgs(_) => "invalid_args",
            Self::Refused(_) => "refused",
            Self::Internal(_) => "internal",
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::InvalidArgs(message) | Self::Refused(message) | Self::Internal(message) => {
                message
            }
        }
    }

    pub fn jsonrpc_code(&self) -> i32 {
        match self {
            Self::InvalidArgs(_) => -32602,
            Self::Refused(_) => -32001,
            Self::Internal(_) => -32603,
        }
    }
}

impl fmt::Display for KernelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl std::error::Error for KernelError {}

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
pub fn call_tool(params: &Value, sessions: &mut SessionCache) -> Result<Value, KernelError> {
    crate::mcp::call_with_options(params, sessions, None)
}

/// Execute one `tools/call` params object strictly confined to `root`.
/// Overrides any client-supplied `root` and refuses path arguments (including
/// absolute paths, `..` escapes, and symlinks) pointing outside `root`.
pub fn call_tool_confined(
    params: &Value,
    root: &Path,
    sessions: &mut SessionCache,
) -> Result<Value, KernelError> {
    let canonical_root = root
        .canonicalize()
        .map_err(|error| KernelError::Internal(format!("workspace root: {error}")))?;
    let mut forced = params.clone();
    if !forced.is_object() {
        return Err(KernelError::InvalidArgs(
            "params must be an object".to_string(),
        ));
    }
    let arguments = forced
        .as_object_mut()
        .expect("object")
        .entry("arguments".to_string())
        .or_insert_with(|| json!({}));
    if let Some(object) = arguments.as_object_mut() {
        object.insert(
            "root".to_string(),
            json!(canonical_root.display().to_string()),
        );
    }
    enforce_argument_confinement(&canonical_root, arguments)?;
    crate::mcp::call_with_options(&forced, sessions, Some(&canonical_root))
}

fn ensure_path_in_root(root: &Path, raw: &str) -> Result<(), KernelError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "-" {
        return Ok(());
    }
    let candidate = Path::new(trimmed);
    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        root.join(candidate)
    };
    let mut normalized = PathBuf::new();
    for component in joined.components() {
        match component {
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Normal(part) => normalized.push(part),
        }
    }
    if !normalized.starts_with(root) {
        return Err(KernelError::Refused(format!(
            "path escapes workspace root `{}`: {raw}",
            root.display()
        )));
    }
    // Check the deepest existing ancestor after symlink resolution so symlinks
    // pointing outside the workspace cannot bypass lexical normalization.
    let mut check = normalized.as_path();
    while !check.exists() {
        match check.parent() {
            Some(parent) if parent != check => check = parent,
            _ => break,
        }
    }
    if check.exists()
        && let Ok(resolved) = check.canonicalize()
        && !resolved.starts_with(root)
    {
        return Err(KernelError::Refused(format!(
            "path escapes workspace root `{}` via symlink: {raw}",
            root.display()
        )));
    }
    Ok(())
}

fn extract_target_path(target: &str) -> &str {
    let trimmed = target.trim();
    if let Some((_, rest)) = trimmed.split_once(" in ")
        && !rest.trim().is_empty()
    {
        return rest.trim();
    }
    if let Some((path, _)) = trimmed.split_once(':')
        && !path.trim().is_empty()
    {
        return path.trim();
    }
    trimmed
}

fn enforce_argument_confinement(root: &Path, arguments: &Value) -> Result<(), KernelError> {
    let Some(object) = arguments.as_object() else {
        return Ok(());
    };
    for key in ["path", "source", "document", "plan", "receipt", "diff"] {
        if let Some(value) = object.get(key).and_then(Value::as_str) {
            ensure_path_in_root(root, value)?;
        }
    }
    if let Some(target) = object.get("target").and_then(Value::as_str) {
        ensure_path_in_root(root, extract_target_path(target))?;
    }
    if let Some(symbol) = object.get("symbol").and_then(Value::as_str)
        && let Some((path, _)) = symbol.split_once("::")
        && (path.contains('/') || path.contains('.') || Path::new(path).is_absolute())
    {
        ensure_path_in_root(root, path)?;
    }
    for array_key in ["paths", "snapshot_files", "snapshotFiles"] {
        if let Some(items) = object.get(array_key).and_then(Value::as_array) {
            for item in items {
                if let Some(value) = item.as_str() {
                    ensure_path_in_root(root, value)?;
                }
            }
        }
    }
    for batch_key in ["reads", "greps", "edits"] {
        if let Some(items) = object.get(batch_key).and_then(Value::as_array) {
            for item in items {
                if let Some(value) = item.get("path").and_then(Value::as_str) {
                    ensure_path_in_root(root, value)?;
                }
            }
        }
    }
    Ok(())
}
