//! Cited command help shared by the CLI fallback and the service tool.

/// The build identity followed by the project README, used by MCP `help`.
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
/// `help {full: true}`; this default is short enough to call first.
pub fn mcp_guide() -> String {
    let hash = option_env!("RHEO_GIT_HASH").unwrap_or("unknown");
    format!(
        "git {hash}\nrheo {}\n\n# Rheo — the Language Derivation Engine (LDE)\n\nUse `read`, `grep`, and `change` instead of shell `cat`/`rg`/`python` edits; reserve shell for builds and tests.\n\nStart with:\n- `read <path>` — content + outline, contracts, hashes, document headings, next calls; focused `function` reads include a cross-file change-impact panel (source/test/doc mentions, identifier scan). Supports `reads:[...]` (up to 32 multi-file/section items, merged `expect_hashes`), `sections:[...]` (multiple slices of one `path`), and `meta_only:true` hash/outline probes. Large range slices (>128 KB) skip whole-file checks; `.wgsl` reads include scoped static footgun checks.\n- `grep <pattern> [path]` — matches grouped under one header per enclosing function/section with compact impact for matched symbols. Fixed-string by default (set `regex:true` for `a|b`); supports `patterns:[...]` (one path), `greps:[...]` (up to 16 items sharing file reads), and `max_total_matches` (default 32, max 300).\n- `review <path> mode=audit|explain|check|report [function]` — typed read-only code review (WGSL includes static footgun heuristics).\n- `ask <question> [source] [session]` — cited prose/library/document answers or a named Unknown; also solves single task items (`replace \"old\" with \"new\" in file`, `compare a and b`, `check file`), inspects learned 1-shot rules (`what rules have you learned?`), and processes `tasks.md` queues (`source: tasks.md`, `solve next open task` / `solve all open tasks`; verified recoveries auto-distill into session-private rules with `self_heal` on repeat refusals).\n\nWriting is preview-first:\n1. `change`: symbol+hash addressed (`symbol` + `content`, or `symbol` scoped `old_string`+`new_string`; module/test symbols use `tests::name`/`mod::name`; guard with `expect_hashes`), whole file/patch (`content`+`path`, `create:true` guards overwrite), incremental (`old_string`+`new_string`+`path` with compact diff and escape-line diagnostics), or one atomic multi-file `edits:[...]` transaction (reports all failing edits across files, including same-file misses); `write:false` previews with a `change_impact` panel, `write:true` applies through the tracked gate. Follow-up hints are ranked with `rank`/`priority` and executable `apply` args for actionable items (coverage/impact summarized compactly per symbol); derived Rust suites prioritize covering test filters. Top-level/doc edits are content witnesses (green suite; no red-before required). A new file needs no snapshot; a dirty target is auto-snapshotted, and dirty-tree refusals suggest ready-to-paste `snapshot_files`. `.sh`/`.bash` are syntax-gated with `bash -n`. Prefer it over shell/Python file writes. Code edits default `red_before` optional: a green suite writes with a labelled weak-oracle warning; set `red_before:required` to demand a covering assert-red test (compile-red is for new surfaces only). `expect_hashes` refuses stale hints; `suggest` adds follow-up hints.\n2. `optimize` previews/applies fold rewrites, dead cuts, or prose condensation (WGSL includes static footguns under `fold:`); `generate_code` previews/applies additive code from a Feature `document` or `prompt`.\n3. Check the compact `--- rheo report ---` block (or `report`): oracle command/cwd/staging, diff, warnings, tips, next. Preview returns no `expect_hashes`; apply with the same arguments and `write:true`, and pass `follow_up` hint `apply` arguments unchanged.\n4. `gate` witnesses a diff/patch or applied plan (`plan`), or verifies a persisted `receipt`; `undo` restores the latest plan; `rheo gc` prunes stale staging worktrees and old `.rheo` backups (MCP startup and writes also prune automatically); `inspect_image` assesses one image, 2-3 independent image `paths`, or a single-strip grid (`panels` 1/2x1/1x2/3x1/1x3 + `roles`, max 3 panels per call, never mixed grids like 2x2; each image/panel gets its own labelled description, never a cross-image comparison), and `inspect_video` assesses one short clip.\n\nCompatibility names `edit`, `summarize`, `move`, `verify`, and raw `rheo-help` are accepted but not advertised. OpenCode prefixes these names with `rheo_`.\nRules: read/grep before editing; preview before writing; every claim cites spans; missing evidence is Unknown or a named refusal. Do not use Rheo for arithmetic or general knowledge.\n\nCall `help` with `{{\"full\":true}}` for the complete README.",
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
