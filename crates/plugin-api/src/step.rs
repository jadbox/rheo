//! Open plan steps. A step owns its preview, JSON projection, and execution;
//! the host provides the sandbox and workspace services through `StepHost`.

use crate::{Json, SandboxPolicy};
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct CommandOutput {
    pub exit: i32,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, Default)]
pub struct CheckReport {
    pub label: String,
    pub ok: bool,
}

#[derive(Debug, Clone, Default)]
pub struct StepOutcome {
    pub exit: i32,
    pub stdout: String,
    pub stderr: String,
    pub checks: Vec<CheckReport>,
    pub verified: bool,
    /// `(path, edit count)` for code edits applied by this step.
    pub edits: Vec<(PathBuf, usize)>,
}

impl StepOutcome {
    pub fn ok() -> Self {
        Self {
            verified: true,
            ..Self::default()
        }
    }
}

/// Services the host lends to a step. The host owns the sandbox, the working
/// directory, and the workspace root; steps never spawn processes directly.
pub trait StepHost {
    fn root(&self) -> &Path;
    fn cwd(&self) -> &Path;
    fn sandbox(&self) -> SandboxPolicy;
    fn set_cwd(&mut self, cwd: PathBuf);
    fn run_command(&mut self, command: &str) -> Result<CommandOutput, String>;
    fn read_file(&self, path: &Path) -> Result<String, String>;
    fn path_exists(&self, path: &Path) -> bool;
    fn is_dir(&self, path: &Path) -> bool;
}

/// A plan step. New step kinds implement this trait; the driver iterates them
/// without matching on a closed enum.
pub trait StepKind: Send + Sync + fmt::Debug {
    fn kind(&self) -> &'static str;
    fn is_read_only(&self) -> bool {
        false
    }
    fn needs_verification(&self) -> bool {
        false
    }
    /// The shell command, when this step is one. Used to recognize an explicit
    /// `cargo check` that failed before the automatic gate.
    fn command(&self) -> Option<&str> {
        None
    }
    fn preview(&self) -> Vec<String>;
    fn json(&self) -> Json;
    fn execute(&self, host: &mut dyn StepHost) -> Result<StepOutcome, String>;
    /// A code edit, when this step is one. The composer coalesces consecutive
    /// edits from the same snapshot into a batch.
    fn as_edit(&self) -> Option<&crate::EditStep> {
        None
    }

    /// The edit steps this step carries: one for `EditStep`, all of them for
    /// `BatchEdit`, empty otherwise.
    fn edit_steps(&self) -> Vec<&crate::EditStep> {
        self.as_edit().into_iter().collect()
    }
}

pub type Plan = Vec<Box<dyn StepKind>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ok_is_verified_and_otherwise_empty() {
        let outcome = StepOutcome::ok();
        assert!(outcome.verified);
        assert_eq!(outcome.exit, 0);
        assert!(outcome.checks.is_empty());
        assert!(outcome.edits.is_empty());
    }
}
