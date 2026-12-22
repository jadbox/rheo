//! Static build-time plugin registration for `rheo`.
//!
//! Included at build time by `src/main.rs`. Comment out a
//! `registry.register(...)` line and rebuild to disable a built-in plugin.

use crate::plugin_host::{
    AgentPlugin, BuildPlugin, CalcPlugin, CliRegistry, LinalgPlugin, LspPlugin, MathLpPlugin,
};
use crate::repair::CargoVerifier;
use personality_plugin::PersonalityPlugin;
use plugin_formalities::FormalitiesPlugin;
use rheo_probability::plugin::ProbabilityPlugin;
use world_plugin::WorldPlugin;

pub(crate) fn register(registry: &mut CliRegistry) {
    // Capabilities are registered separately. Name order follows first
    // registration: probability, calc, math-lp, linalg, lsp, agent. Action precedence
    // is lsp then agent; the fallback and help capabilities are the agent's.
    // A profile, clock, dice, or probability question is answered before any
    // document ledger.
    registry.register_normalize(Box::new(FormalitiesPlugin));
    registry.register_pre(Box::new(PersonalityPlugin));
    registry.register_pre(Box::new(WorldPlugin));
    registry.register_pre(Box::new(ProbabilityPlugin));
    registry.register_pre(Box::new(CalcPlugin));
    registry.register_pre(Box::new(MathLpPlugin));
    registry.register_pre(Box::new(LinalgPlugin));
    registry.register_action(Box::new(LspPlugin::auto()));
    registry.register_action(Box::new(BuildPlugin));
    registry.register_fallback(Box::new(AgentPlugin));
    registry.register_help(Box::new(AgentPlugin));
    registry.register_action(Box::new(AgentPlugin));
    // Verification is a service capability; it is not in the visible order.
    registry.register_verifier(Box::new(CargoVerifier));
}
