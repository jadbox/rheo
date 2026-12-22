//! Shared typed-operation library for Rheo's CLI, MCP, and service adapters.
//!
//! The CLI binary owns argument vectors and stdout capture; the service owns
//! HTTP and sessions. Both bind to the same `Operation` enum, registry, and
//! in-process executor in this crate.

// The CLI binary compiles these same module files as its own crate; helpers
// used only by the binary's dispatch remain dead in the library projection.
#![allow(dead_code)]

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
