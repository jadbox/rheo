//! One operator-configured stdio server. The name is the MCP namespace
//! (`server__tool`); the command is operator-owned, never client-supplied.

use std::time::Duration;

/// A bounded default; a hung server must not hang the request.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub timeout: Duration,
}

impl ServerConfig {
    pub fn new(name: impl Into<String>, command: impl Into<String>) -> Result<Self, String> {
        let name = name.into();
        validate_name(&name)?;
        Ok(Self {
            name,
            command: command.into(),
            args: Vec::new(),
            timeout: DEFAULT_TIMEOUT,
        })
    }

    pub fn with_args(mut self, args: Vec<String>) -> Self {
        self.args = args;
        self
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

/// A namespace is lowercase letters, digits, and `_`, and it must not contain
/// `__`: that is the separator between a server and its tool.
pub fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("mcp_bad_server_name: a server needs a name".to_string());
    }
    if name.contains("__") {
        return Err(format!(
            "mcp_bad_server_name: `{name}` contains the `__` separator"
        ));
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
    {
        return Err(format!(
            "mcp_bad_server_name: `{name}` is not lowercase letters, digits, or `_`"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_one_namespace() {
        assert!(ServerConfig::new("files", "server").is_ok());
        for name in ["", "Files", "a__b", "a-b", "a b"] {
            assert!(ServerConfig::new(name, "server").is_err(), "{name}");
        }
    }
}
