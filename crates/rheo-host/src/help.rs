//! Cited command help shared by the CLI fallback and the service tool.

/// The build identity followed by the project README, used by MCP `rheo-help`.
///
/// The git hash is embedded at build time by `build.rs`; the README follows
/// unchanged so an agent can discover every tool and workflow recipe.
pub fn readme_text() -> String {
    let hash = option_env!("RHEO_GIT_HASH").unwrap_or("unknown");
    format!(
        "git {hash}\nrheo {}\n\n{}",
        env!("CARGO_PKG_VERSION"),
        include_str!("../../../README.md")
    )
}

/// Compact MCP operating guide. The full README is available on request via
/// `rheo-help {full: true}`; this default is short enough to call first.
pub fn mcp_guide() -> String {
    let hash = option_env!("RHEO_GIT_HASH").unwrap_or("unknown");
    format!(
        "git {hash}\nrheo {}\n\n# Rheo — the Language Derivation Engine (LDE)\n\nStart with the task, not the catalog:\n- `read <path>` — requested content plus code outline, function contract/coverage, document headings, hashes, and next calls.\n- `grep <pattern> [path]` — matches grouped by enclosing function or section with per-file insight and next reads.\n- `review <path> mode=audit|explain|check|report [function]` — typed read-only code review.\n- `ask <question> [source] [session]` — cited document/library/code answers or a named Unknown.\n- `summarize <path>` — quick labelled contract/mechanism or document digest.\n\nWriting is gated and preview-first with one tool, `change`:\n1. `change` with `content`/`path`, `old_string`/`new_string` (incremental), or unified patch; on a dirty tree pass `snapshot_files` (labelled `dirty-snapshot`). `target` (optimize) or `document`/`prompt` (generate); preview is `write:false` (the default), apply is `write:true`. `edit` is only the immediate-apply alias.\n2. Inspect `report` (`oracle` command/cwd/staging, `diff_summary`, `warnings`, `impact`, `tips`, `next`); preview does not return `expect_hashes` — apply with the same arguments and `write:true`.\n3. Pass `expect_hashes` and `apply` arguments unchanged when applying a returned `follow_up` hint; stale hashes refuse.\n4. Use `verify`, `gate`, and `undo` for receipt/project checks and recovery.\n\nOther tools: `move` compound transactions, `optimize` folds/dead cuts, `generate_code` Feature-spec apps, `inspect_media` advisory images/clips.\nRules: read/grep before editing; preview before writing; every claim cites spans; missing evidence is Unknown or a named refusal. Do not use Rheo for arithmetic or general knowledge.\n\nCall `rheo-help` with `{{\"full\":true}}` for the complete README.",
        env!("CARGO_PKG_VERSION")
    )
}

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
