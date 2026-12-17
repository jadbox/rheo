//! Application plugin composition for the reader. The reader core owns the
//! registry and `Reply`; this crate registers concrete capabilities.

pub mod plugins;

pub use plugins::{FormalityPlugin, MathLpPlugin, default_registry, install};

/// Install the application plugins and run the embedded reader CLI.
pub fn cli_main_entry() -> std::process::ExitCode {
    install();
    rheo_read::cli::main_entry()
}
