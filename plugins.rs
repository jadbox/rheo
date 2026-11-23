//! Static build-time plugin registration for `rheo-llm`.
//!
//! Included at build time by `src/bin/rheo-llm.rs`. Comment out a
//! `registry.register(...)` line and rebuild to disable a built-in plugin.

use crate::plugin_host::{BashHelpPlugin, CliRegistry, MathLpPlugin};

pub(crate) fn register(registry: &mut CliRegistry) {
    registry.register(Box::new(MathLpPlugin));
    registry.register(Box::new(BashHelpPlugin));
}
