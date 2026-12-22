//! Shared typed-operation library for Rheo's CLI, MCP, and service adapters.
//!
//! `rheo-ops` owns the `Operation` enum, tool registry, command handlers, and
//! in-process kernel. `rheo-cli` is a thin binary dispatcher; `rheo-serve`
//! binds `/mcp` directly to `rheo_ops::kernel`.

#[macro_use]
mod out;
mod common;
pub mod kernel;

mod agent;
mod api_reuse;
mod arch;
mod ask;
mod clarify_cmd;
mod cmd_help;
mod code_prompts;
mod complex_answer;
mod content_gate;
mod core;
mod crawl;
mod dead_cut;
mod demo;
mod diff;
mod diff_receipt;
mod docs;
mod doctor;
mod domain_answer;
mod edit_gate;
mod feature_review;
mod fix;
mod gate;
mod gc;
mod generate;
mod image;
mod insight;
mod json_out;
mod ledger_io;
mod library;
mod library_evidence;
mod logs;
mod mcp;
mod movement;
mod operations;
mod optimize;
mod pacman_demo;
mod plan;
mod plugin_host;
mod plugins;
mod policy;
mod project;
mod proposal;
mod receipt;
mod repair;
mod repair_ledger;
mod route;
mod sarif;
mod spec;
mod summary;
mod tool;
mod tool_exec;
mod train;
mod undo;
mod update_cmd;
mod vision_server;
mod worktree;
mod writing;

use std::process::ExitCode;

pub(crate) use common::{numeric_questions, workspace_root};

/// Thin CLI dispatch facade consumed by `crates/rheo-cli/src/main.rs`.
pub mod cli {
    use std::path::{Path, PathBuf};
    use std::process::ExitCode;

    pub use crate::doctor::{Probe, Report as DoctorReport, run as doctor_run};

    pub fn doctor_find_lexicon(root: &Path) -> bool {
        crate::doctor::find_lexicon(root)
    }
    pub fn doctor_fix_lexicon(root: &Path) -> Result<(), String> {
        crate::doctor::fix_lexicon(root)
    }
    pub fn doctor_on_path(tool: &str) -> bool {
        crate::doctor::on_path(tool)
    }
    pub fn agent_maybe_run_with_root(
        args: &[String],
        root: Option<&Path>,
    ) -> Result<Option<ExitCode>, String> {
        crate::agent::maybe_run_with_root(args, root)
    }
    pub fn absolutize_documents(args: &[String]) -> Vec<String> {
        crate::ask::absolutize_documents(args)
    }
    pub fn ask_command(args: &[String]) -> Result<ExitCode, String> {
        crate::ask::ask_command(args)
    }
    pub fn document_in_question(question: &str) -> Option<(PathBuf, String)> {
        crate::ask::document_in_question(question)
    }
    pub fn is_document_file(path: &Path) -> bool {
        crate::ask::is_document_file(path)
    }
    pub fn pre_resolve(args: &[String]) -> Result<Option<ExitCode>, String> {
        crate::ask::pre_resolve(args)
    }
    pub fn prompt_has_compaction_target(prompt: &str) -> bool {
        crate::ask::prompt_has_compaction_target(prompt)
    }
    pub fn clarify_command(args: &[String]) -> Result<ExitCode, String> {
        crate::clarify_cmd::clarify_command(args)
    }
    pub fn demo_command(args: &[String]) -> Result<ExitCode, String> {
        crate::demo::demo_command(args)
    }
    pub fn docs_questions(args: &[String]) -> Result<Option<ExitCode>, String> {
        crate::docs::questions(args)
    }
    pub fn gate_command(args: &[String]) -> Result<ExitCode, String> {
        crate::gate::gate_command(args)
    }
    pub fn gc_command(args: &[String]) -> Result<ExitCode, String> {
        crate::gc::gc_command(args)
    }
    pub fn generate_command(args: &[String]) -> Result<ExitCode, String> {
        crate::generate::command(args)
    }
    pub fn inspect_media_command(args: &[String]) -> Result<ExitCode, String> {
        crate::image::inspect_media_command(args)
    }
    pub fn read_command(args: &[String]) -> Result<ExitCode, String> {
        crate::insight::read_command(args)
    }
    pub fn grep_command(args: &[String]) -> Result<ExitCode, String> {
        crate::insight::grep_command(args)
    }
    pub fn add_command(args: &[String]) -> Result<ExitCode, String> {
        crate::library::add_command(args)
    }
    pub fn ls_command(args: &[String]) -> Result<ExitCode, String> {
        crate::library::ls_command(args)
    }
    pub fn rm_command(args: &[String]) -> Result<ExitCode, String> {
        crate::library::rm_command(args)
    }
    pub fn ledger_command(args: &[String]) -> Result<ExitCode, String> {
        crate::library::ledger_command(args)
    }
    pub fn logs_command(args: &[String]) -> Result<ExitCode, String> {
        crate::logs::logs_command(args)
    }
    pub fn mcp_command(args: &[String]) -> Result<ExitCode, String> {
        crate::mcp::command(args)
    }
    pub fn movement_command(args: &[String]) -> Result<ExitCode, String> {
        crate::movement::command(args)
    }
    pub fn canonical_cli_verb(word: &str) -> Option<&'static str> {
        crate::operations::canonical_cli_verb(word)
    }
    pub fn help_lines() -> Vec<String> {
        crate::operations::help_lines()
    }
    pub fn optimize_command(args: &[String]) -> Result<ExitCode, String> {
        crate::optimize::optimize_command(args)
    }
    pub fn pacman_demo_command(args: &[String]) -> Result<ExitCode, String> {
        crate::pacman_demo::demo_command(args)
    }
    pub fn heal_command(args: &[String]) -> Result<ExitCode, String> {
        crate::receipt::heal_command(args)
    }
    pub fn receipt_command(args: &[String]) -> Result<ExitCode, String> {
        crate::receipt::receipt_command(args)
    }
    pub fn missing_at_path(args: &[String]) -> Option<String> {
        crate::route::missing_at_path(args)
    }
    pub fn missing_bare_path(args: &[String]) -> Option<String> {
        crate::route::missing_bare_path(args)
    }
    pub fn strip_at_paths(args: &[String]) -> Vec<String> {
        crate::route::strip_at_paths(args)
    }
    pub fn summary_command(args: &[String]) -> Result<ExitCode, String> {
        crate::summary::summary_command(args)
    }
    pub fn tool_command(args: &[String]) -> Result<ExitCode, String> {
        crate::tool::command(args)
    }
    pub fn model_command(args: &[String]) -> Result<ExitCode, String> {
        crate::train::model_command(args)
    }
    pub fn train_command(args: &[String]) -> Result<ExitCode, String> {
        crate::train::train_command(args)
    }
    pub fn undo_command(args: &[String]) -> Result<ExitCode, String> {
        crate::undo::undo_command(args)
    }
    pub fn update_command(args: &[String]) -> Result<ExitCode, String> {
        crate::update_cmd::update_command(args)
    }
    pub fn vision_server_maybe_command(args: &[String]) -> Result<Option<ExitCode>, String> {
        crate::vision_server::maybe_command(args)
    }
}
