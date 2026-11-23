//! Static build-time plugin host for the `rheo-llm` CLI.
//!
//! Plugins register in `plugins.rs` at the repository root via
//! `plugins::register(&mut registry)`. Hooks cover prompt ingest (`normalize`),
//! pre-ledger resolution (`math-lp`), post-unknown fallback (`bash-help`), and
//! post-response refinement.

use crate::cmd_help;

pub(crate) struct FallbackContext<'a> {
    pub(crate) question: &'a str,
    #[allow(dead_code)]
    pub(crate) suggest: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct FallbackOutput {
    pub(crate) source: String,
    pub(crate) lines: Vec<(String, String)>,
}

pub(crate) trait CliPlugin: Send + Sync {
    fn name(&self) -> &'static str;

    fn normalize(&self, _question: &str) -> Option<String> {
        None
    }

    fn resolve_fallback(&self, _ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
        None
    }

    fn lookup_command_flags(
        &self,
        _cmd: &str,
        _modifier: &str,
    ) -> Option<(String, Vec<(String, String)>)> {
        None
    }
}

#[derive(Default)]
pub(crate) struct CliRegistry {
    plugins: Vec<Box<dyn CliPlugin>>,
}

impl CliRegistry {
    pub(crate) fn load() -> Self {
        let mut reg = Self {
            plugins: Vec::new(),
        };
        crate::plugins::register(&mut reg);
        reg
    }

    pub(crate) fn register(&mut self, plugin: Box<dyn CliPlugin>) {
        if !self.has(plugin.name()) {
            self.plugins.push(plugin);
        }
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.plugins.iter().any(|p| p.name() == name)
    }

    pub(crate) fn names(&self) -> Vec<&'static str> {
        self.plugins.iter().map(|p| p.name()).collect()
    }

    pub(crate) fn normalize(&self, question: &str) -> String {
        let mut out = question.to_string();
        for plugin in &self.plugins {
            if let Some(next) = plugin.normalize(&out) {
                out = next;
            }
        }
        out
    }

    pub(crate) fn resolve_fallback(&self, ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
        for plugin in &self.plugins {
            if let Some(out) = plugin.resolve_fallback(ctx) {
                return Some(out);
            }
        }
        None
    }

    pub(crate) fn lookup_command_flags(
        &self,
        cmd: &str,
        modifier: &str,
    ) -> Option<(String, Vec<(String, String)>)> {
        for plugin in &self.plugins {
            if let Some(found) = plugin.lookup_command_flags(cmd, modifier) {
                return Some(found);
            }
        }
        None
    }
}

/// Exact arithmetic, unit conversion, and Soyster robust LP (`rheo-read::plugin::MathLpPlugin`).
pub(crate) struct MathLpPlugin;

impl CliPlugin for MathLpPlugin {
    fn name(&self) -> &'static str {
        "math-lp"
    }
}

/// Read-only Linux `--help` / `man` fallback for `ask`, `--suggest`, and `--agent`.
pub(crate) struct BashHelpPlugin;

impl CliPlugin for BashHelpPlugin {
    fn name(&self) -> &'static str {
        "bash-help"
    }

    fn resolve_fallback(&self, ctx: &FallbackContext<'_>) -> Option<FallbackOutput> {
        let cmd = cmd_help::detect_command(ctx.question)?;
        let help = cmd_help::fetch(&cmd)?;
        let matches = cmd_help::match_options(&help, ctx.question);
        if matches.is_empty() {
            return None;
        }
        let lines = matches
            .into_iter()
            .take(3)
            .map(|(flag, quote)| (format!("{cmd} {flag}"), quote))
            .collect();
        Some(FallbackOutput {
            source: help.source,
            lines,
        })
    }

    fn lookup_command_flags(
        &self,
        cmd: &str,
        modifier: &str,
    ) -> Option<(String, Vec<(String, String)>)> {
        let help = cmd_help::fetch(cmd)?;
        let matched = cmd_help::match_options(&help, modifier);
        Some((help.source, matched))
    }
}
