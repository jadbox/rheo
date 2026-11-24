//! Cited command help shared by the CLI fallback and the service tool.

use crate::{Host, cmd_help};

#[derive(Debug, Clone)]
pub struct HelpReport {
    pub command: String,
    pub source: String,
    pub matches: Vec<(String, String)>,
}

impl Host {
    /// Look up a command's own help. An empty modifier lists the attested
    /// options/subcommands; a non-empty modifier returns only the matches that
    /// explain it.
    pub fn help(&self, command: &str, modifier: &str) -> Result<HelpReport, String> {
        let doc = cmd_help::fetch(command).ok_or_else(|| format!("no help for `{command}`"))?;
        if modifier.trim().is_empty() {
            let mut matches = Vec::new();
            for option in doc.options.iter().take(40) {
                let flag = match (&option.long, &option.value_hint) {
                    (Some(long), Some(hint)) => format!("{long}={hint}"),
                    (Some(long), None) => long.clone(),
                    (None, _) => option.short.clone().unwrap_or_default(),
                };
                if !flag.is_empty() {
                    matches.push((flag, option.text.clone()));
                }
            }
            for (name, line) in doc.subcommands.iter().take(40) {
                matches.push((name.clone(), line.clone()));
            }
            return Ok(HelpReport {
                command: command.to_string(),
                source: doc.source,
                matches,
            });
        }
        match cmd_help::lookup_command_flags(command, modifier) {
            Some((source, matches)) => Ok(HelpReport {
                command: command.to_string(),
                source,
                matches,
            }),
            None => Ok(HelpReport {
                command: command.to_string(),
                source: doc.source,
                matches: Vec::new(),
            }),
        }
    }
}
