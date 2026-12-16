//! `rheo-read`: offline candidate reader CLI.
//!
//! The implementation lives in `rheo_read::cli` so the `rheo` CLI embeds the
//! same reader for the OpenAI service fallback.

use std::process::ExitCode;

fn main() -> ExitCode {
    rheo_read::cli::main_entry()
}
