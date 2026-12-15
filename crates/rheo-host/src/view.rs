//! One immutable derivation view over a `ProjectSession` snapshot.
//!
//! Every projection (texts, pages, tested coverage, contracts, doc drift, LSP
//! facts) is derived from the same content-pinned snapshot. A cached
//! projection verifies the tree is still current before it is returned; a
//! changed root refuses with `stale_snapshot` rather than mixing snapshot
//! citations with current bytes.

use crate::docdrift::{self, DriftReport};
use crate::session::{DocumentPage, ProjectSession};
use plugin_lsp::{Hover, Symbol, TestedReport};
use rheo_read::contracts::ContractReport;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct WorkspaceView {
    session: ProjectSession,
    drift: Mutex<Option<Result<DriftReport, String>>>,
    drift_builds: AtomicUsize,
}

impl std::fmt::Debug for WorkspaceView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WorkspaceView")
            .field("session", &self.session)
            .field("drift_builds", &self.drift_builds.load(Ordering::Relaxed))
            .finish()
    }
}

impl WorkspaceView {
    pub fn open(root: &Path) -> Result<Self, String> {
        Ok(Self {
            session: ProjectSession::open(root)?,
            drift: Mutex::new(None),
            drift_builds: AtomicUsize::new(0),
        })
    }

    pub fn session(&self) -> &ProjectSession {
        &self.session
    }

    pub fn root(&self) -> &Path {
        self.session.root()
    }

    pub fn snapshot_id(&self) -> &str {
        self.session.snapshot_id()
    }

    pub fn policy_digest(&self) -> &str {
        self.session.policy_digest()
    }

    pub fn frozen(&self) -> &std::collections::BTreeSet<PathBuf> {
        self.session.frozen()
    }

    pub fn test_command(&self) -> Option<&str> {
        self.session.test_command()
    }

    pub fn write_default(&self) -> Option<bool> {
        self.session.write_default()
    }

    pub fn strict(&self) -> bool {
        self.session.strict()
    }

    pub fn ensure_current(&self) -> Result<(), String> {
        self.session.ensure_current()
    }

    pub fn read(&self, path: &Path) -> Result<Option<String>, String> {
        self.session.read(path)
    }

    pub fn exists(&self, path: &Path) -> Result<bool, String> {
        self.session.exists(path)
    }

    pub fn source_files(&self, extension: &str) -> Vec<PathBuf> {
        self.session.source_files(extension)
    }

    pub fn document_pages(&self, path: &Path) -> Result<Vec<DocumentPage>, String> {
        self.session.document_pages(path)
    }

    /// Snapshot-validated `(path, text)` pairs for one extension.
    pub fn source_texts(&self, extension: &str) -> Result<Vec<(PathBuf, String)>, String> {
        let mut out = Vec::new();
        for file in self.session.source_files(extension) {
            let Some(text) = self.session.read(&file)? else {
                continue;
            };
            out.push((file, text));
        }
        Ok(out)
    }

    pub fn rust_sources(&self) -> Result<Vec<(PathBuf, String)>, String> {
        self.source_texts("rs")
    }

    pub fn tested_report(&self) -> Result<TestedReport, String> {
        self.ensure_current()?;
        self.session.tested_report()
    }

    pub fn contract_report(
        &self,
        pack: Option<&rheo_reason::domain_pack::DomainPack>,
        guide: Option<&str>,
    ) -> Result<ContractReport, String> {
        self.ensure_current()?;
        self.session.contract_report(pack, guide)
    }

    /// Cached doc-drift report over the snapshot's Rust sources.
    pub fn drift_report(&self) -> Result<DriftReport, String> {
        if let Ok(cache) = self.drift.lock()
            && let Some(report) = cache.as_ref()
        {
            self.ensure_current()?;
            return report.clone();
        }
        self.ensure_current()?;
        self.drift_builds.fetch_add(1, Ordering::Relaxed);
        let report = self
            .rust_sources()
            .map(docdrift::report_sources);
        if let Ok(mut cache) = self.drift.lock() {
            *cache = Some(report.clone());
        }
        report
    }

    /// Number of doc-drift scans built by this view.
    pub fn drift_builds(&self) -> usize {
        self.drift_builds.load(Ordering::Relaxed)
    }

    /// Re-pin the view after a committed plan.
    pub fn refresh(&mut self) -> Result<(), String> {
        self.session.refresh()?;
        if let Ok(mut cache) = self.drift.lock() {
            *cache = None;
        }
        Ok(())
    }

    /// Re-pin only when the tree or policy changed.
    pub fn refresh_if_stale(&mut self) -> Result<bool, String> {
        let changed = self.session.refresh_if_stale()?;
        if changed && let Ok(mut cache) = self.drift.lock() {
            *cache = None;
        }
        Ok(changed)
    }

    pub fn lsp_session_opens(&self) -> usize {
        self.session.lsp_session_opens()
    }

    pub fn document_symbols(&self, file: &Path) -> Result<Vec<Symbol>, String> {
        self.session.document_symbols(file)
    }

    pub fn workspace_symbols(&self, query: &str) -> Result<Vec<Symbol>, String> {
        self.session.workspace_symbols(query)
    }

    pub fn references(
        &self,
        file: &Path,
        line: u32,
        character: u32,
    ) -> Result<Vec<(PathBuf, u32, u32)>, String> {
        self.session.references(file, line, character)
    }

    pub fn hover(
        &self,
        file: &Path,
        line: u32,
        character: u32,
    ) -> Result<Option<Hover>, String> {
        self.session.hover(file, line, character)
    }

    pub fn rename(
        &self,
        file: &Path,
        line: u32,
        character: u32,
        new_name: &str,
    ) -> Result<Vec<plugin_lsp::FileEdit>, String> {
        self.session.rename(file, line, character, new_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rheo-workspace-view-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"view_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        dir
    }

    #[test]
    fn a_view_caches_drift_and_refuses_after_an_external_edit() {
        let root = scratch("drift");
        let file = root.join("src/lib.rs");
        std::fs::write(
            &file,
            "/// `check` returns `\"missing\"` when `!flag`; otherwise `\"\"`.\npub fn check(flag: bool) -> &'static str {\n    if !flag { \"undeclared\" } else { \"\" }\n}\n",
        )
        .unwrap();
        let view = WorkspaceView::open(&root).expect("view");
        let first = view.drift_report().expect("drift");
        assert_eq!(view.drift_builds(), 1);
        let second = view.drift_report().expect("cached drift");
        assert_eq!(first.findings.len(), second.findings.len());
        assert_eq!(view.drift_builds(), 1);
        assert!(view.tested_report().is_ok());
        assert!(view.contract_report(None, None).is_ok());

        std::fs::write(
            &file,
            "/// `check` returns `\"missing\"` when `!flag`; otherwise `\"\"`.\npub fn check(flag: bool) -> &'static str {\n    if !flag { \"missing\" } else { \"\" }\n}\n",
        )
        .unwrap();
        assert!(view.drift_report().unwrap_err().contains("stale_snapshot"));
        assert!(view.tested_report().is_err());
        assert!(view.contract_report(None, None).is_err());

        let fresh = WorkspaceView::open(&root).expect("fresh view");
        assert_eq!(fresh.drift_report().expect("fresh drift").findings.len(), 0);
        assert_ne!(fresh.snapshot_id(), view.snapshot_id());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_view_refreshes_and_clears_its_cache() {
        let root = scratch("refresh");
        let file = root.join("src/lib.rs");
        std::fs::write(
            &file,
            "/// `check` returns `\"missing\"` when `!flag`; otherwise `\"\"`.\npub fn check(flag: bool) -> &'static str {\n    if !flag { \"undeclared\" } else { \"\" }\n}\n",
        )
        .unwrap();
        let mut view = WorkspaceView::open(&root).expect("view");
        view.drift_report().expect("drift");
        assert_eq!(view.drift_builds(), 1);
        std::fs::write(
            &file,
            "/// `check` returns `\"missing\"` when `!flag`; otherwise `\"\"`.\npub fn check(flag: bool) -> &'static str {\n    if !flag { \"missing\" } else { \"\" }\n}\n",
        )
        .unwrap();
        assert!(view.refresh_if_stale().unwrap());
        assert_eq!(view.drift_report().expect("refreshed").findings.len(), 0);
        assert_eq!(view.drift_builds(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }
}
