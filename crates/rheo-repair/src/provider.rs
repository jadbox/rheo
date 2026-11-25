//! Candidate providers for the repair search.

use crate::action::RepairAction;
use crate::cargo;
use plugin_api::SandboxPolicy;
use std::path::Path;

pub trait Provider {
    fn actions(&self, root: &Path) -> Result<Vec<RepairAction>, String>;
}

/// Compiler suggestions, the first provider.
pub struct CompilerProvider {
    pub command: String,
    pub sandbox: SandboxPolicy,
}

impl Provider for CompilerProvider {
    fn actions(&self, root: &Path) -> Result<Vec<RepairAction>, String> {
        cargo::suggestions(root, &self.command, self.sandbox)
    }
}

/// A provider over actions already observed in one state. Used by adapters
/// that cannot re-query cheaply.
pub struct StaticProvider {
    pub actions: Vec<RepairAction>,
}

impl Provider for StaticProvider {
    fn actions(&self, _root: &Path) -> Result<Vec<RepairAction>, String> {
        Ok(self.actions.clone())
    }
}
