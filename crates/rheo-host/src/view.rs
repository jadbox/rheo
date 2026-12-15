//! One immutable derivation view over a `ProjectSession` snapshot.
//!
//! Every projection (texts, pages, tested coverage, contracts, doc drift, LSP
//! facts) is derived from the same content-pinned snapshot. A cached
//! projection verifies the tree is still current before it is returned; a
//! changed root refuses with `stale_snapshot` rather than mixing snapshot
//! citations with current bytes.

use crate::docdrift::{self, DriftReport};
use crate::session::{DocumentPage, ProjectSession};
use crate::surface::{self, CapabilityClaim, CliSurface, RouteSurface, ScopedSurface};
use plugin_lsp::Hover;
use plugin_lsp::Symbol;
use plugin_lsp::TestedReport;
use plugin_lsp::dead_code::DeadCodeLedger;
use rheo_census::BodyFact;
use rheo_read::contracts::ContractReport;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct WorkspaceView {
    session: ProjectSession,
    members: Mutex<Option<Vec<PathBuf>>>,
    census: Mutex<Option<Result<Vec<BodyFact>, String>>>,
    census_builds: AtomicUsize,
    drift: Mutex<Option<Result<DriftReport, String>>>,
    drift_builds: AtomicUsize,
    dead_code: Mutex<Option<DeadCodeLedger>>,
    dead_code_builds: AtomicUsize,
    surface: Mutex<Option<CliSurface>>,
    routes: Mutex<Option<RouteSurface>>,
    scoped: Mutex<Option<ScopedSurface>>,
    claims: Mutex<Option<Vec<CapabilityClaim>>>,
}

impl std::fmt::Debug for WorkspaceView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WorkspaceView")
            .field("session", &self.session)
            .field("census_builds", &self.census_builds.load(Ordering::Relaxed))
            .field("drift_builds", &self.drift_builds.load(Ordering::Relaxed))
            .field(
                "dead_code_builds",
                &self.dead_code_builds.load(Ordering::Relaxed),
            )
            .finish()
    }
}

impl WorkspaceView {
    pub fn open(root: &Path) -> Result<Self, String> {
        Ok(Self {
            session: ProjectSession::open(root)?,
            members: Mutex::new(None),
            census: Mutex::new(None),
            census_builds: AtomicUsize::new(0),
            drift: Mutex::new(None),
            drift_builds: AtomicUsize::new(0),
            dead_code: Mutex::new(None),
            dead_code_builds: AtomicUsize::new(0),
            surface: Mutex::new(None),
            routes: Mutex::new(None),
            scoped: Mutex::new(None),
            claims: Mutex::new(None),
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

    /// Project member roots from the snapshot's manifests (Cargo workspace,
    /// package workspaces, or flat monorepo directories).
    pub fn members(&self) -> Vec<PathBuf> {
        if let Ok(cache) = self.members.lock()
            && let Some(members) = cache.as_ref()
        {
            return members
                .iter()
                .map(|member| self.root().join(member))
                .collect();
        }
        let relative = self.members_relative();
        let result = relative
            .iter()
            .map(|member| self.root().join(member))
            .collect::<Vec<_>>();
        if let Ok(mut cache) = self.members.lock() {
            *cache = Some(relative);
        }
        result
    }

    fn members_relative(&self) -> Vec<PathBuf> {
        if let Ok(Some(text)) = self.session.read(Path::new("Cargo.toml"))
            && let Some(list) = members_list(&text)
        {
            let mut out = Vec::new();
            for member in list {
                if member.contains('*') {
                    let prefix = member.trim_end_matches('*').trim_end_matches('/');
                    out.extend(self.manifest_dirs(Path::new(prefix)));
                } else {
                    let relative = PathBuf::from(&member);
                    if self.session.has_snapshot_dir(&relative) {
                        out.push(relative);
                    }
                }
            }
            if !out.is_empty() {
                out.sort();
                out.dedup();
                return out;
            }
            return vec![PathBuf::new()];
        }
        if let Ok(Some(text)) = self.session.read(Path::new("package.json")) {
            let mut out = Vec::new();
            for member in json_array(&text, "workspaces") {
                if member.contains('*') {
                    let prefix = member.trim_end_matches('*').trim_end_matches('/');
                    out.extend(self.manifest_dirs(Path::new(prefix)));
                } else {
                    let relative = PathBuf::from(&member);
                    if self.session.has_snapshot_dir(&relative) {
                        out.push(relative);
                    }
                }
            }
            if !out.is_empty() {
                out.sort();
                out.dedup();
                return out;
            }
            return vec![PathBuf::new()];
        }
        for name in ["crates", "packages", "apps", "modules"] {
            let dirs = self.manifest_dirs(Path::new(name));
            if !dirs.is_empty() {
                return dirs;
            }
        }
        vec![PathBuf::new()]
    }

    fn manifest_dirs(&self, prefix: &Path) -> Vec<PathBuf> {
        let manifests = [
            "Cargo.toml",
            "package.json",
            "pyproject.toml",
            "go.mod",
            "setup.py",
            "Makefile",
        ];
        let mut dirs = BTreeSet::new();
        for relative in self.session.snapshot_relative_files() {
            let Ok(child) = relative.strip_prefix(prefix) else {
                continue;
            };
            let mut parts = child.components();
            let Some(first) = parts.next() else {
                continue;
            };
            let Some(manifest) = parts.next() else {
                continue;
            };
            if parts.next().is_some() {
                continue;
            }
            let name = manifest.as_os_str().to_string_lossy();
            if manifests.iter().any(|known| *known == name) {
                dirs.insert(prefix.join(first.as_os_str()));
            }
        }
        dirs.into_iter().collect()
    }

    fn source_texts_under(
        &self,
        extensions: &[&str],
        prefix: &Path,
    ) -> Result<Vec<(PathBuf, String)>, String> {
        let mut out = Vec::new();
        for path in self.session.snapshot_files() {
            let relative = path.strip_prefix(self.root()).unwrap_or(&path);
            if !prefix.as_os_str().is_empty() && !relative.starts_with(prefix) {
                continue;
            }
            let extension = relative
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or("");
            if !extensions.contains(&extension) {
                continue;
            }
            if relative.to_string_lossy().ends_with(".d.ts") {
                continue;
            }
            if extension == "go"
                && (relative.to_string_lossy().ends_with("_test.go")
                    || relative
                        .components()
                        .any(|part| part.as_os_str() == "testdata"))
            {
                continue;
            }
            if let Some(text) = self.session.read(&path)? {
                out.push((path, text));
            }
        }
        Ok(out)
    }

    /// Cached operation census over the snapshot: Rust, TypeScript/JS, and Go
    /// bodies in the same reader order as the project crawl.
    pub fn census(&self) -> Result<Vec<BodyFact>, String> {
        if let Ok(cache) = self.census.lock()
            && let Some(facts) = cache.as_ref()
        {
            self.ensure_current()?;
            return facts.clone();
        }
        self.ensure_current()?;
        self.census_builds.fetch_add(1, Ordering::Relaxed);
        let mut facts = Vec::new();
        for member in self.members_relative() {
            let src = member.join("src");
            let root = if self.session.has_snapshot_dir(&src) {
                src
            } else {
                member
            };
            facts.extend(self.census_under(&root)?);
        }
        if facts.is_empty() {
            facts = self.census_under(Path::new(""))?;
        }
        if let Ok(mut cache) = self.census.lock() {
            *cache = Some(Ok(facts.clone()));
        }
        Ok(facts)
    }

    pub fn census_builds(&self) -> usize {
        self.census_builds.load(Ordering::Relaxed)
    }

    fn census_under(&self, prefix: &Path) -> Result<Vec<BodyFact>, String> {
        let mut facts = Vec::new();
        for (file, text) in self.source_texts_under(&["rs"], prefix)? {
            facts.extend(rheo_rust::census::bodies_in_source(&file, &text));
        }
        for (file, text) in self.source_texts_under(&["ts", "js"], prefix)? {
            for function in rheo_ts::census::function_bodies_in_source(&file, &text) {
                let (class, key) = match function.body.operation() {
                    Ok(name) => (
                        rheo_census::Class::Operation(name),
                        Some(function.body.key()),
                    ),
                    Err(reason) => (rheo_census::Class::NonOperation(reason), None),
                };
                facts.push(BodyFact {
                    file: function.file,
                    name: function.name,
                    class,
                    key,
                    ret: None,
                    owner: None,
                    trait_impl: false,
                    touches_private: false,
                    cascade: None,
                    chars: 0,
                    kinds: Vec::new(),
                    core: Some(function.body.lower()),
                    site: None,
                    guards: Default::default(),
                    fusion: None,
                    fusion_guards: Default::default(),
                    source_lines: 0,
                    callees: Vec::new(),
                    effects: Default::default(),
                });
            }
        }
        for (file, text) in self.source_texts_under(&["go"], prefix)? {
            let operations: BTreeMap<String, rheo_reason::adapter::Body> =
                rheo_go::core_ast::bodies(&text).into_iter().collect();
            for line in text.lines() {
                let Some(name) = go_function_name(line) else {
                    continue;
                };
                let (class, key, core) = if let Some(body) = operations.get(&name) {
                    (
                        rheo_census::Class::Operation(body.operation().unwrap_or("go operation")),
                        Some(body.key()),
                        Some(body.lower()),
                    )
                } else {
                    (rheo_census::Class::NonOperation("go body"), None, None)
                };
                facts.push(BodyFact {
                    file: file.clone(),
                    name,
                    class,
                    key,
                    ret: None,
                    owner: None,
                    trait_impl: false,
                    touches_private: false,
                    cascade: None,
                    chars: 0,
                    kinds: Vec::new(),
                    core,
                    site: None,
                    guards: Default::default(),
                    fusion: None,
                    fusion_guards: Default::default(),
                    source_lines: 0,
                    callees: Vec::new(),
                    effects: Default::default(),
                });
            }
        }
        Ok(facts)
    }

    /// Cached dead-code ledger for the snapshot. The LSP workspace is guarded
    /// by the session snapshot and one ledger is built per view.
    pub fn dead_code(&self) -> Result<DeadCodeLedger, String> {
        self.ensure_current()?;
        if let Ok(cache) = self.dead_code.lock()
            && let Some(ledger) = cache.as_ref()
        {
            return Ok(ledger.clone());
        }
        self.dead_code_builds.fetch_add(1, Ordering::Relaxed);
        let sources = self.rust_sources()?;
        let ledger =
            plugin_lsp::dead_code::analyze_dead_code_from_sources(self.root(), true, None, sources);
        if let Ok(mut cache) = self.dead_code.lock() {
            *cache = Some(ledger.clone());
        }
        Ok(ledger)
    }

    pub fn dead_code_builds(&self) -> usize {
        self.dead_code_builds.load(Ordering::Relaxed)
    }

    fn guide_texts(&self) -> Result<Vec<(PathBuf, String)>, String> {
        let mut out = Vec::new();
        for relative in ["README.md", "docs/whitepaper.md"] {
            let relative = Path::new(relative);
            if self.session.has_snapshot_file(relative)
                && let Some(text) = self.session.read(relative)?
            {
                out.push((self.root().join(relative), text));
            }
        }
        Ok(out)
    }

    fn surface_rust_texts(&self) -> Result<Vec<(PathBuf, String)>, String> {
        let crates_under = self.session.has_snapshot_dir(Path::new("crates"));
        let mut out = Vec::new();
        for (path, text) in self.rust_sources()? {
            let relative = path.strip_prefix(self.root()).unwrap_or(&path);
            if crates_under && !relative.starts_with("crates") {
                continue;
            }
            out.push((path, text));
        }
        Ok(out)
    }

    fn surface_go_texts(&self) -> Result<Vec<(PathBuf, String)>, String> {
        let crates_under = self.session.has_snapshot_dir(Path::new("crates"));
        let mut out = Vec::new();
        for (path, text) in self.source_texts("go")? {
            let relative = path.strip_prefix(self.root()).unwrap_or(&path);
            if crates_under && !relative.starts_with("crates") {
                continue;
            }
            if relative.to_string_lossy().ends_with("_test.go")
                || relative
                    .components()
                    .any(|part| part.as_os_str() == "testdata")
            {
                continue;
            }
            out.push((path, text));
        }
        Ok(out)
    }

    fn surface_ts_texts(&self) -> Result<Vec<(PathBuf, String)>, String> {
        let crates_under = self.session.has_snapshot_dir(Path::new("crates"));
        let mut out = Vec::new();
        for extension in ["ts", "tsx", "js", "mjs", "cjs"] {
            for (path, text) in self.source_texts(extension)? {
                let relative = path.strip_prefix(self.root()).unwrap_or(&path);
                if crates_under && !relative.starts_with("crates") {
                    continue;
                }
                if relative.to_string_lossy().ends_with(".d.ts") {
                    continue;
                }
                out.push((path, text));
            }
        }
        Ok(out)
    }

    pub fn surface(&self) -> Result<CliSurface, String> {
        self.ensure_current()?;
        if let Ok(cache) = self.surface.lock()
            && let Some(value) = cache.as_ref()
        {
            return Ok(value.clone());
        }
        let guides = self.guide_texts()?;
        let rust = self.surface_rust_texts()?;
        let go = self.surface_go_texts()?;
        let value = surface::surface_sources(&guides, &rust, &go);
        if let Ok(mut cache) = self.surface.lock() {
            *cache = Some(value.clone());
        }
        Ok(value)
    }

    pub fn routes(&self) -> Result<RouteSurface, String> {
        self.ensure_current()?;
        if let Ok(cache) = self.routes.lock()
            && let Some(value) = cache.as_ref()
        {
            return Ok(value.clone());
        }
        let guides = self.guide_texts()?;
        let ts = self.surface_ts_texts()?;
        let value = surface::routes_sources(self.root(), &guides, &ts);
        if let Ok(mut cache) = self.routes.lock() {
            *cache = Some(value.clone());
        }
        Ok(value)
    }

    pub fn scoped_surface(&self) -> Result<ScopedSurface, String> {
        self.ensure_current()?;
        if let Ok(cache) = self.scoped.lock()
            && let Some(value) = cache.as_ref()
        {
            return Ok(value.clone());
        }
        let guides = self.guide_texts()?;
        let rust = self.surface_rust_texts()?;
        let value = surface::scoped_surface_sources(&guides, &rust);
        if let Ok(mut cache) = self.scoped.lock() {
            *cache = Some(value.clone());
        }
        Ok(value)
    }

    pub fn capability_claims(&self) -> Result<Vec<CapabilityClaim>, String> {
        self.ensure_current()?;
        if let Ok(cache) = self.claims.lock()
            && let Some(value) = cache.as_ref()
        {
            return Ok(value.clone());
        }
        let guides = self.guide_texts()?;
        let rust = self.surface_rust_texts()?;
        let files: BTreeSet<PathBuf> = self.session.snapshot_relative_files().into_iter().collect();
        let value =
            surface::capability_claims_sources_in(self.root(), &guides, &rust, Some(&files));
        if let Ok(mut cache) = self.claims.lock() {
            *cache = Some(value.clone());
        }
        Ok(value)
    }

    /// The cheap lexical test inventory shown before a write (public and
    /// untested Rust functions over the snapshot texts).
    pub fn lexical_test_surface(&self) -> Result<(usize, usize), String> {
        self.ensure_current()?;
        let mut test_text = String::new();
        let mut sources = Vec::new();
        for (path, text) in self.rust_sources()? {
            let relative = path.strip_prefix(self.root()).unwrap_or(&path);
            if relative
                .components()
                .any(|component| component.as_os_str() == "tests")
            {
                test_text.push_str(&text);
            } else {
                sources.push(text);
            }
        }
        let mut public = 0usize;
        let mut untested = 0usize;
        for text in sources {
            let own_tests = &text[text.find("#[cfg(test)]").unwrap_or(text.len())..];
            for name in rheo_code::code_reader::function_names(
                rheo_code::code_reader::Language::Rust,
                &text,
            ) {
                let is_public = rheo_reason::adapter::function_slice(&text, &name)
                    .and_then(|slice| text.find(slice))
                    .map(|at| {
                        let line_start = text[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
                        text[line_start..at].contains("pub ")
                    })
                    .unwrap_or(false);
                if !is_public {
                    continue;
                }
                public += 1;
                let call = format!("{name}(");
                if !test_text.contains(&call) && !own_tests.contains(&call) {
                    untested += 1;
                }
            }
        }
        Ok((public, untested))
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
        let report = self.rust_sources().map(docdrift::report_sources);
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
        self.clear_caches();
        Ok(())
    }

    /// Re-pin only when the tree or policy changed.
    pub fn refresh_if_stale(&mut self) -> Result<bool, String> {
        let changed = self.session.refresh_if_stale()?;
        if changed {
            self.clear_caches();
        }
        Ok(changed)
    }

    fn clear_caches(&self) {
        if let Ok(mut cache) = self.members.lock() {
            *cache = None;
        }
        if let Ok(mut cache) = self.census.lock() {
            *cache = None;
        }
        if let Ok(mut cache) = self.drift.lock() {
            *cache = None;
        }
        if let Ok(mut cache) = self.dead_code.lock() {
            *cache = None;
        }
        if let Ok(mut cache) = self.surface.lock() {
            *cache = None;
        }
        if let Ok(mut cache) = self.routes.lock() {
            *cache = None;
        }
        if let Ok(mut cache) = self.scoped.lock() {
            *cache = None;
        }
        if let Ok(mut cache) = self.claims.lock() {
            *cache = None;
        }
    }

    pub fn lsp_session_opens(&self) -> usize {
        self.session.lsp_session_opens()
    }

    /// Snapshot identity plus derivation build counters for the falsifier:
    /// one view should derive each cached projection at most once.
    pub fn cache_stats(&self) -> serde_json::Value {
        serde_json::json!({
            "snapshot": self.snapshot_id(),
            "policy_digest": self.policy_digest(),
            "census_builds": self.census_builds(),
            "drift_builds": self.drift_builds(),
            "dead_code_builds": self.dead_code_builds(),
            "lsp_session_opens": self.lsp_session_opens(),
        })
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

    pub fn hover(&self, file: &Path, line: u32, character: u32) -> Result<Option<Hover>, String> {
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

fn members_list(text: &str) -> Option<Vec<String>> {
    let workspace = text.find("[workspace]")?;
    let key = workspace + text[workspace..].find("members")?;
    let open = key + text[key..].find('[')?;
    let close = open + text[open..].find(']')?;
    Some(
        text[open + 1..close]
            .split(',')
            .map(|part| part.trim().trim_matches('"').trim().to_string())
            .filter(|part| !part.is_empty())
            .collect(),
    )
}

fn json_array(text: &str, key: &str) -> Vec<String> {
    let Some(at) = text.find(&format!("\"{key}\"")) else {
        return Vec::new();
    };
    let Some(open) = text[at..].find('[') else {
        return Vec::new();
    };
    let open = at + open;
    let Some(close) = text[open..].find(']') else {
        return Vec::new();
    };
    text[open + 1..close]
        .split(',')
        .map(|part| part.trim().trim_matches('"').trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

fn go_function_name(line: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix("func ")?;
    let rest = rest.trim_start();
    let rest = if rest.starts_with('(') {
        let close = rest.find(')')?;
        rest[close + 1..].trim_start()
    } else {
        rest
    };
    let name = rest
        .split(|ch: char| ch == '(' || ch == '[' || ch.is_whitespace())
        .next()
        .unwrap_or("");
    if name.is_empty()
        || !name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
    {
        return None;
    }
    Some(name.to_string())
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
    fn a_view_caches_the_workspace_census_and_members() {
        let root = scratch("census");
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"view_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(root.join("src/lib.rs"), "pub fn one() -> i64 {\n    1\n}\n").unwrap();
        let mut view = WorkspaceView::open(&root).expect("view");
        let facts = view.census().expect("census");
        assert!(facts.iter().any(|fact| fact.name == "one"), "{facts:?}");
        assert_eq!(view.census_builds(), 1);
        assert_eq!(view.census().expect("cached").len(), facts.len());
        assert_eq!(view.census_builds(), 1);
        assert_eq!(view.members().len(), 1);
        std::fs::write(
            root.join("src/lib.rs"),
            "pub fn one() -> i64 {\n    1\n}\npub fn two() -> i64 {\n    2\n}\n",
        )
        .unwrap();
        assert!(view.census().unwrap_err().contains("stale_snapshot"));
        assert!(view.refresh_if_stale().unwrap());
        let refreshed = view.census().expect("refreshed");
        assert!(
            refreshed.iter().any(|fact| fact.name == "two"),
            "{refreshed:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_workspace_view_reads_members_and_census_from_the_snapshot() {
        let root = scratch("workspace");
        std::fs::create_dir_all(root.join("crates/a/src")).unwrap();
        std::fs::create_dir_all(root.join("crates/b/src")).unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"2\"\n",
        )
        .unwrap();
        for (name, file) in [("a", "alpha"), ("b", "beta")] {
            std::fs::write(
                root.join(format!("crates/{name}/Cargo.toml")),
                format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
            )
            .unwrap();
            std::fs::write(
                root.join(format!("crates/{name}/src/lib.rs")),
                format!("pub fn {file}() -> i64 {{\n    1\n}}\n"),
            )
            .unwrap();
        }
        let view = WorkspaceView::open(&root).expect("view");
        assert_eq!(view.members().len(), 2);
        let facts = view.census().expect("census");
        assert!(facts.iter().any(|fact| fact.name == "alpha"), "{facts:?}");
        assert!(facts.iter().any(|fact| fact.name == "beta"), "{facts:?}");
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
