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

    /// Parse the operator spelling `NAME=COMMAND ARGS...`. The command line is
    /// split with shell quoting (single, double, and backslash) but is never
    /// handed to a shell.
    pub fn parse_spec(spec: &str) -> Result<Self, String> {
        let (name, line) = spec
            .split_once('=')
            .ok_or_else(|| format!("mcp_config: `{spec}` is not NAME=COMMAND"))?;
        let mut argv = split_command(line).map_err(|error| format!("mcp_config: {error}"))?;
        if argv.is_empty() {
            return Err(format!("mcp_config: `{name}` has no command"));
        }
        let command = argv.remove(0);
        Ok(Self::new(name, command)?.with_args(argv))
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

/// Split one command line. Quotes group; a backslash escapes outside single
/// quotes. No expansion, no shell.
fn split_command(line: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match quote {
            Some('\'') => {
                if ch == '\'' {
                    quote = None;
                } else {
                    word.push(ch);
                }
            }
            Some(_) => {
                if ch == '"' {
                    quote = None;
                } else if ch == '\\' {
                    if let Some(next) = chars.next() {
                        word.push(next);
                    }
                } else {
                    word.push(ch);
                }
            }
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    started = true;
                }
                '\\' => {
                    if let Some(next) = chars.next() {
                        word.push(next);
                        started = true;
                    }
                }
                ch if ch.is_whitespace() => {
                    if started {
                        words.push(std::mem::take(&mut word));
                        started = false;
                    }
                }
                _ => {
                    word.push(ch);
                    started = true;
                }
            },
        }
    }
    if quote.is_some() {
        return Err("unterminated quote".to_string());
    }
    if started {
        words.push(word);
    }
    Ok(words)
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

    #[test]
    fn a_spec_is_an_argv_without_a_shell() {
        let config = ServerConfig::parse_spec("files=npx -y '@scope/server mcp'").expect("spec");
        assert_eq!(config.name, "files");
        assert_eq!(config.command, "npx");
        assert_eq!(config.args, ["-y", "@scope/server mcp"]);
        assert!(ServerConfig::parse_spec("files=npx 'unterminated").is_err());
        assert!(ServerConfig::parse_spec("files").is_err());
        assert!(ServerConfig::parse_spec("=npx").is_err());
    }
}
