//! Static build-time plugin registration for `rheo-llm`.
//!
//! Included at build time by `src/bin/rheo-llm.rs`. Comment out a
//! `registry.register(...)` line and rebuild to disable a built-in plugin.

use crate::plugin_host::{
    AgentPlugin, BuildPlugin, CalcPlugin, CliRegistry, LspPlugin, MathLpPlugin,
};
use crate::repair::CargoVerifier;

pub(crate) fn register(registry: &mut CliRegistry) {
    // Capabilities are registered separately. Name order follows first
    // registration: calc, math-lp, lsp, agent. Action precedence is lsp then
    // agent; the fallback and help capabilities are the agent's.
    registry.register_pre(Box::new(CalcPlugin));
    registry.register_pre(Box::new(MathLpPlugin));
    registry.register_action(Box::new(LspPlugin::rust()));
    registry.register_action(Box::new(BuildPlugin));
    registry.register_fallback(Box::new(AgentPlugin));
    registry.register_help(Box::new(AgentPlugin));
    registry.register_action(Box::new(AgentPlugin));
    // Verification is a service capability; it is not in the visible order.
    registry.register_verifier(Box::new(CargoVerifier));
}
