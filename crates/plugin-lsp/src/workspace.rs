//! One batchable LSP workspace view shared by compaction and codegen/heal.
//!
//! The session is opened once; document symbols, references, workspace
//! symbol search, and hover reuse it. A missing server is a named state, not
//! a silent empty result.

use crate::client::{Budget, Hover, Session, Symbol};
use crate::profile::LanguageProfile;
use plugin_api::Position;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct WorkspaceIndex {
    root: PathBuf,
    profile: LanguageProfile,
    session: Option<Session>,
    error: Option<String>,
}

impl WorkspaceIndex {
    pub fn open(root: &Path, profile: LanguageProfile, budget: Option<Duration>) -> Self {
        let opened = match budget {
            Some(limit) => Session::open_with_budget(root, profile, Budget::from_limit(limit)),
            None => Session::open_with(root, profile),
        };
        match opened {
            Ok(session) => Self {
                root: root.to_path_buf(),
                profile,
                session: Some(session),
                error: None,
            },
            Err(error) => Self {
                root: root.to_path_buf(),
                profile,
                session: None,
                error: Some(error),
            },
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn profile(&self) -> LanguageProfile {
        self.profile
    }

    pub fn available(&self) -> bool {
        self.session.is_some()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn document_symbols(&mut self, file: &Path) -> Result<Vec<Symbol>, String> {
        match &mut self.session {
            Some(session) => session.document_symbols(file),
            None => Err(self
                .error
                .clone()
                .unwrap_or_else(|| "LSP session is unavailable".to_string())),
        }
    }

    pub fn workspace_symbols(&mut self, query: &str) -> Result<Vec<Symbol>, String> {
        match &mut self.session {
            Some(session) => session.workspace_symbols(query),
            None => Err(self
                .error
                .clone()
                .unwrap_or_else(|| "LSP session is unavailable".to_string())),
        }
    }

    pub fn references(
        &mut self,
        file: &Path,
        line: u32,
        character: u32,
    ) -> Result<Vec<(PathBuf, u32, u32)>, String> {
        match &mut self.session {
            Some(session) => session.references(file, Position { line, character }),
            None => Err(self
                .error
                .clone()
                .unwrap_or_else(|| "LSP session is unavailable".to_string())),
        }
    }

    pub fn hover(
        &mut self,
        file: &Path,
        line: u32,
        character: u32,
    ) -> Result<Option<Hover>, String> {
        match &mut self.session {
            Some(session) => session.hover(file, Position { line, character }),
            None => Err(self
                .error
                .clone()
                .unwrap_or_else(|| "LSP session is unavailable".to_string())),
        }
    }

    pub fn rename(
        &mut self,
        file: &Path,
        line: u32,
        character: u32,
        new_name: &str,
    ) -> Result<Vec<plugin_api::FileEdit>, String> {
        match &mut self.session {
            Some(session) => session.rename(file, Position { line, character }, new_name),
            None => Err(self
                .error
                .clone()
                .unwrap_or_else(|| "LSP session is unavailable".to_string())),
        }
    }

    pub fn enrich(&mut self, symbol: &mut Symbol) {
        if let Some(session) = &mut self.session {
            session.enrich(symbol);
        }
    }

    pub fn shutdown(mut self) {
        if let Some(session) = self.session.take() {
            session.shutdown();
        }
    }
}
