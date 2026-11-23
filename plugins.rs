//! Static build-time plugin registration for `rheo-llm`.
//!
//! Included at build time by `src/bin/rheo-llm.rs`. Comment out a
//! `registry.register(...)` line and rebuild to disable a built-in plugin.

use crate::plugin_host::{AgentPlugin, CalcPlugin, CliRegistry, MathLpPlugin};

pub(crate) fn register(registry: &mut CliRegistry) {
    // Registration order is execution order: calc, then LP, then agent.
    registry.register(Box::new(CalcPlugin));
    registry.register(Box::new(MathLpPlugin));
    registry.register(Box::new(AgentPlugin));
}
