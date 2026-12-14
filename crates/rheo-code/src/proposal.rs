//! The Phase 10 proposal IR: one flat `Change` row, a git-style changelog, and
//! the preview-first accept grammar.
//!
//! A row is a proposal, not a write. It carries both citations, the unified
//! diff, the basis, the content hashes it was planned against, and its oracle.
//! `certify` refuses a stale/absent file, a refused oracle, and any acceptance
//! without an explicit directive. The write itself is 10.4's applier.

use crate::transform::Refusal;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// What the proposal does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Delete,
    Update,
    Generate,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Delete => "delete",
            Self::Update => "update",
            Self::Generate => "generate",
        }
    }
}

/// One side of the proof: the spec sentence and the code site it judges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    pub file: PathBuf,
    pub line: usize,
    pub sentence: String,
}

impl Citation {
    pub fn new(file: impl Into<PathBuf>, line: usize, sentence: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            line,
            sentence: sentence.into(),
        }
    }
}

/// How the proposal is to be checked before it is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Oracle {
    /// A verification command (a covering test or a differential).
    Command(String),
    /// A postcondition over the transformed text.
    Postcondition { old: usize, new: usize },
    /// No oracle exists: the proposal is refused, not guessed.
    Refused(String),
}

impl Oracle {
    pub fn label(&self) -> String {
        match self {
            Self::Command(command) => format!("command `{command}`"),
            Self::Postcondition { old, new } => format!("postcondition old={old} new={new}"),
            Self::Refused(reason) => format!("refused: {reason}"),
        }
    }
}

/// The proposal's evidence class, never the source tier of an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProposalBasis {
    Observed,
    Inferred,
    Declared,
}

impl ProposalBasis {
    pub fn label(self) -> &'static str {
        match self {
            Self::Observed => "observed",
            Self::Inferred => "inferred",
            Self::Declared => "declared",
        }
    }
}

/// One file in a proposal: the expected content and the intended content.
/// `None` is an absent file (a generation has no `before`; a deletion has no
/// `after`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: PathBuf,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// The result of applying selected proposals.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied {
    pub changes: Vec<String>,
    pub files: Vec<PathBuf>,
}

/// One flat change proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Deterministic from `(kind, spec, code)`; stable across a preview rerun.
    pub id: String,
    pub kind: Kind,
    pub spec: Citation,
    pub code: Citation,
    pub diff: String,
    pub basis: ProposalBasis,
    /// Every touched file and the content hash the plan read. `None` means the
    /// file must not exist (a generation).
    pub before_hashes: BTreeMap<PathBuf, Option<u64>>,
    pub oracle: Oracle,
    /// The edits the applier writes; a row without one is a preview/review.
    pub files: Vec<FileChange>,
}

impl Change {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        kind: Kind,
        spec: Citation,
        code: Citation,
        diff: impl Into<String>,
        basis: ProposalBasis,
        before_hashes: BTreeMap<PathBuf, Option<u64>>,
        oracle: Oracle,
    ) -> Self {
        let id = change_id(kind, &spec, &code);
        Self {
            id,
            kind,
            spec,
            code,
            diff: diff.into(),
            basis,
            before_hashes,
            oracle,
            files: Vec::new(),
        }
    }

    /// Attach the edited files and pin the content hashes they were planned
    /// against. A `Generate` file has no `before`; a `Delete` file has no
    /// `after`.
    pub fn with_files(mut self, files: Vec<FileChange>) -> Self {
        self.before_hashes = files
            .iter()
            .map(|file| {
                (
                    file.path.clone(),
                    file.before
                        .as_deref()
                        .map(rheo_effect::document_hash),
                )
            })
            .collect();
        self.files = files;
        self
    }
}

/// The deterministic identity: a change of kind or either citation is a new
/// proposal; a rerun with the same citations is the same id.
pub fn change_id(kind: Kind, spec: &Citation, code: &Citation) -> String {
    let key = format!(
        "{}|{}:{}|{}|{}:{}",
        kind.label(),
        spec.file.display(),
        spec.line,
        spec.sentence,
        code.file.display(),
        code.line
    );
    format!("{:016x}", rheo_effect::document_hash(&key))
}

/// The explicit accept grammar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accept {
    /// Read-only: no proposal is applied.
    Preview,
    /// 1-based ordinals from the rendered changelog.
    One(Vec<usize>),
    All,
}

impl Accept {
    /// `accept 3`, `accept 1,3`, `accept all`, `and save`/`and overwrite`, or
    /// `--yes`. A bare request is a preview.
    pub fn parse(prompt: &str, args: &[String]) -> Self {
        let lower = prompt.to_ascii_lowercase();
        if lower.contains("accept all") {
            return Self::All;
        }
        if let Some(rest) = lower.split_once("accept ").map(|(_, rest)| rest) {
            let ordinals: Vec<usize> = rest
                .split(|ch: char| !ch.is_ascii_digit())
                .filter_map(|part| part.parse().ok())
                .collect();
            if !ordinals.is_empty() {
                return Self::One(ordinals);
            }
        }
        if args
            .iter()
            .any(|arg| arg == "--yes" || arg == "-y" || arg == "--write")
            || lower.contains("and save")
            || lower.contains("and overwrite")
            || lower.contains("and write")
        {
            return Self::All;
        }
        Self::Preview
    }
}

/// The proposal list: rendered as a git-style changelog, selected by the
/// accept grammar, and certified before any write.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangeSet {
    pub changes: Vec<Change>,
}

impl ChangeSet {
    pub fn new(changes: Vec<Change>) -> Self {
        Self { changes }
    }

    /// A git-style changelog: one numbered row per proposal, both citations,
    /// the basis, the oracle, and the unified diff.
    pub fn render(&self) -> String {
        if self.changes.is_empty() {
            return "no changes\n".to_string();
        }
        let mut out = String::new();
        for (index, change) in self.changes.iter().enumerate() {
            out.push_str(&format!(
                "change {}: {} {}\n  spec: {}:{} \"{}\"\n  code: {}:{}\n  basis: {}\n  oracle: {}\n  diff:\n{}\n",
                index + 1,
                change.kind.label(),
                change.id,
                change.spec.file.display(),
                change.spec.line,
                change.spec.sentence,
                change.code.file.display(),
                change.code.line,
                change.basis.label(),
                change.oracle.label(),
                indent(&change.diff),
            ));
        }
        out
    }

    /// The selected rows; an out-of-range ordinal refuses.
    pub fn select<'a>(&'a self, accept: &Accept) -> Result<Vec<&'a Change>, Refusal> {
        match accept {
            Accept::Preview => Ok(Vec::new()),
            Accept::All => Ok(self.changes.iter().collect()),
            Accept::One(ordinals) => {
                let mut selected = Vec::new();
                for ordinal in ordinals {
                    let change = self.changes.get(ordinal.saturating_sub(1)).ok_or_else(|| {
                        Refusal::new(
                            "accept",
                            format!(
                                "change {ordinal} does not exist; the changelog has {}",
                                self.changes.len()
                            ),
                        )
                    })?;
                    if !selected.contains(&change) {
                        selected.push(change);
                    }
                }
                Ok(selected)
            }
        }
    }

    /// Certify the selected rows: no preview write, every file hash matches
    /// the plan, a refused oracle refuses, and the caller's checker must pass.
    /// Nothing is written; the applier is a later task.
    pub fn certify<'a, F>(
        &'a self,
        root: &Path,
        accept: &Accept,
        check: F,
    ) -> Result<Vec<&'a Change>, Refusal>
    where
        F: Fn(&Change) -> Result<(), String>,
    {
        if matches!(accept, Accept::Preview) {
            return Err(Refusal::new(
                "no_accept",
                "the changelog is a preview; say `accept 3`, `accept all`, `and save`, or use `--yes`",
            ));
        }
        let selected = self.select(accept)?;
        for change in &selected {
            for (path, expected) in &change.before_hashes {
                let full = root.join(path);
                match expected {
                    Some(hash) => {
                        let text = std::fs::read_to_string(&full).map_err(|error| {
                            Refusal::new("read", format!("{}: {error}", full.display()))
                        })?;
                        if rheo_effect::document_hash(&text) != *hash {
                            return Err(Refusal::new(
                                "stale",
                                format!("{} changed after the preview", path.display()),
                            ));
                        }
                    }
                    None => {
                        if full.exists() {
                            return Err(Refusal::new(
                                "exists",
                                format!("{} exists; a generation must not overwrite it", path.display()),
                            ));
                        }
                    }
                }
            }
            if let Oracle::Refused(reason) = &change.oracle {
                return Err(Refusal::new("oracle", reason.clone()));
            }
            check(change).map_err(|reason| Refusal::new("oracle", reason))?;
        }
        Ok(selected)
    }

    /// Apply the selected proposals, one logical change at a time. A preview,
    /// a missing edit, a frozen path, a stale hash, an existing generation
    /// target, a refused oracle, or a failed oracle refuses by name. Every
    /// write is restored on failure; an unselected row is never touched.
    pub fn apply<F>(
        &self,
        root: &Path,
        accept: &Accept,
        frozen: &std::collections::BTreeSet<PathBuf>,
        oracle: F,
    ) -> Result<Applied, Refusal>
    where
        F: Fn(&Change) -> Result<(), String>,
    {
        if matches!(accept, Accept::Preview) {
            return Err(Refusal::new(
                "no_accept",
                "the changelog is a preview; say `accept 3`, `accept all`, `and save`, or use `--yes`",
            ));
        }
        let selected = self.select(accept)?;
        let mut applied = Applied::default();
        for change in selected {
            if let Oracle::Refused(reason) = &change.oracle {
                return Err(Refusal::new("oracle", reason.clone()));
            }
            if change.files.is_empty() {
                return Err(Refusal::new(
                    "no_edits",
                    format!("{} has no file edit; it is a review, not a write", change.id),
                ));
            }
            let mut originals: Vec<(PathBuf, Option<String>)> = Vec::new();
            let mut touched: Vec<PathBuf> = Vec::new();
            for file in &change.files {
                if frozen.contains(&file.path) {
                    restore(&originals)?;
                    return Err(Refusal::new(
                        "frozen",
                        format!("{} is frozen", file.path.display()),
                    ));
                }
                let path = match safe_path(root, &file.path) {
                    Ok(path) => path,
                    Err(refusal) => {
                        restore(&originals)?;
                        return Err(refusal);
                    }
                };
                let current = std::fs::read_to_string(&path).ok();
                let matches = match (&file.before, &current) {
                    (Some(before), Some(current)) => before == current,
                    (None, None) => true,
                    _ => false,
                };
                if !matches {
                    restore(&originals)?;
                    return Err(if file.before.is_none() {
                        Refusal::new(
                            "exists",
                            format!("{} exists; a generation must not overwrite it", path.display()),
                        )
                    } else {
                        Refusal::new(
                            "stale",
                            format!("{} changed after the preview", path.display()),
                        )
                    });
                }
                originals.push((path.clone(), current));
                let written = match &file.after {
                    Some(after) => {
                        // A generated file may name a new module directory.
                        // The safe root is still the parent chain the applier
                        // creates; an update's parent already exists.
                        if let Some(parent) = path.parent()
                            && let Err(error) = std::fs::create_dir_all(parent)
                        {
                            restore(&originals)?;
                            return Err(Refusal::new(
                                "write",
                                format!("{}: {error}", parent.display()),
                            ));
                        }
                        std::fs::write(&path, after).map_err(|error| {
                            Refusal::new("write", format!("{}: {error}", path.display()))
                        })
                    }
                    None => std::fs::remove_file(&path)
                        .map_err(|error| Refusal::new("remove", format!("{}: {error}", path.display()))),
                };
                if let Err(refusal) = written {
                    restore(&originals)?;
                    return Err(refusal);
                }
                touched.push(file.path.clone());
            }
            match oracle(change) {
                Ok(()) => {
                    applied.changes.push(change.id.clone());
                    applied.files.extend(touched);
                }
                Err(reason) => {
                    restore(&originals)?;
                    return Err(Refusal::new(
                        "oracle",
                        format!("{reason}; reverted {}", change.id),
                    ));
                }
            }
        }
        Ok(applied)
    }
}

/// A relative path under the root. An absolute path or a `..` component is a
/// refusal, never a write outside the project.
fn safe_path(root: &Path, path: &Path) -> Result<PathBuf, Refusal> {
    if path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        return Err(Refusal::new(
            "path",
            format!("{} is not a path under the root", path.display()),
        ));
    }
    Ok(root.join(path))
}

fn restore(originals: &[(PathBuf, Option<String>)]) -> Result<(), Refusal> {
    for (path, content) in originals.iter().rev() {
        match content {
            Some(content) => std::fs::write(path, content)
                .map_err(|error| Refusal::new("revert", format!("{}: {error}", path.display())))?,
            None => {
                let _ = std::fs::remove_file(path);
            }
        }
    }
    Ok(())
}

fn indent(diff: &str) -> String {
    diff.lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn citation(file: &str, line: usize) -> Citation {
        Citation::new(file, line, format!("sentence {line}"))
    }

    fn change(kind: Kind, spec: usize, code: usize) -> Change {
        Change::new(
            kind,
            citation("docs/whitepaper.md", spec),
            citation("src/lib.rs", code),
            "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-old\n+new\n".to_string(),
            ProposalBasis::Observed,
            BTreeMap::from([(PathBuf::from("src/lib.rs"), Some(7))]),
            Oracle::Command("cargo test".to_string()),
        )
    }

    #[test]
    fn a_change_id_is_deterministic_and_kind_sensitive() {
        assert_eq!(change(Kind::Update, 1, 2).id, change(Kind::Update, 1, 2).id);
        assert_ne!(change(Kind::Update, 1, 2).id, change(Kind::Delete, 1, 2).id);
        assert_ne!(change(Kind::Update, 1, 2).id, change(Kind::Update, 2, 2).id);
    }

    #[test]
    fn preview_selects_nothing_and_certify_refuses() {
        let set = ChangeSet::new(vec![change(Kind::Update, 1, 2)]);
        let accept = Accept::parse("suggest improvements", &[]);
        assert_eq!(accept, Accept::Preview);
        assert!(set.select(&accept).expect("select").is_empty());
        let error = set
            .certify(Path::new("."), &accept, |_| Ok(()))
            .unwrap_err();
        assert_eq!(error.code, "no_accept");
    }

    #[test]
    fn accept_three_selects_only_the_third() {
        let set = ChangeSet::new(vec![
            change(Kind::Update, 1, 2),
            change(Kind::Delete, 3, 4),
            change(Kind::Generate, 5, 6),
        ]);
        let accept = Accept::parse("accept 3", &[]);
        assert_eq!(accept, Accept::One(vec![3]));
        let selected = set.select(&accept).expect("select");
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].kind, Kind::Generate);
        let error = set
            .select(&Accept::One(vec![4]))
            .expect_err("out of range");
        assert_eq!(error.code, "accept");
    }

    #[test]
    fn accept_all_and_and_save_accept_every_change() {
        let set = ChangeSet::new(vec![
            change(Kind::Update, 1, 2),
            change(Kind::Delete, 3, 4),
        ]);
        assert_eq!(Accept::parse("accept all", &[]), Accept::All);
        assert_eq!(Accept::parse("do it and save", &[]), Accept::All);
        assert_eq!(
            Accept::parse("do it", &["--yes".to_string()]),
            Accept::All
        );
        assert_eq!(set.select(&Accept::All).expect("select").len(), 2);
    }

    #[test]
    fn a_stale_hash_a_present_generation_and_a_refused_oracle_refuse() {
        let root = std::env::temp_dir().join(format!(
            "rheo-proposal-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).expect("src");
        std::fs::write(root.join("src/lib.rs"), "changed\n").expect("file");

        let mut stale = change(Kind::Update, 1, 2);
        stale.before_hashes = BTreeMap::from([(PathBuf::from("src/lib.rs"), Some(0))]);
        let set = ChangeSet::new(vec![stale]);
        assert_eq!(
            set.certify(&root, &Accept::All, |_| Ok(())).unwrap_err().code,
            "stale"
        );

        let mut generate = change(Kind::Generate, 1, 2);
        generate.before_hashes = BTreeMap::from([(PathBuf::from("src/lib.rs"), None)]);
        let set = ChangeSet::new(vec![generate]);
        assert_eq!(
            set.certify(&root, &Accept::All, |_| Ok(())).unwrap_err().code,
            "exists"
        );

        let mut refused = change(Kind::Update, 1, 2);
        refused.before_hashes = BTreeMap::from([(PathBuf::from("src/lib.rs"), Some(
            rheo_effect::document_hash("changed\n"),
        ))]);
        refused.oracle = Oracle::Refused("no covering test".to_string());
        let set = ChangeSet::new(vec![refused]);
        assert_eq!(
            set.certify(&root, &Accept::All, |_| Ok(())).unwrap_err().code,
            "oracle"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_changelog_is_a_git_style_list_with_both_citations() {
        let set = ChangeSet::new(vec![change(Kind::Update, 1, 2)]);
        let rendered = set.render();
        assert!(rendered.contains("change 1: update"), "{rendered}");
        assert!(rendered.contains("spec: docs/whitepaper.md:1"), "{rendered}");
        assert!(rendered.contains("code: src/lib.rs:2"), "{rendered}");
        assert!(rendered.contains("diff:"), "{rendered}");
        assert!(rendered.contains("--- a/src/lib.rs"), "{rendered}");
        assert_eq!(ChangeSet::default().render(), "no changes\n");
    }
}

#[cfg(test)]
mod apply_tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::fs;

    fn root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rheo-apply-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("root");
        dir
    }

    fn plan(
        kind: Kind,
        path: &str,
        before: Option<&str>,
        after: Option<&str>,
    ) -> Change {
        Change::new(
            kind,
            Citation::new("docs/whitepaper.md", 1, "law"),
            Citation::new(path, 1, "code"),
            "",
            ProposalBasis::Observed,
            BTreeMap::new(),
            Oracle::Command("test".to_string()),
        )
        .with_files(vec![FileChange {
            path: PathBuf::from(path),
            before: before.map(str::to_string),
            after: after.map(str::to_string),
        }])
    }

    #[test]
    fn apply_writes_and_keeps_on_success() {
        let root = root("success");
        fs::write(root.join("a.txt"), "old").unwrap();
        let set = ChangeSet::new(vec![plan(
            Kind::Update,
            "a.txt",
            Some("old"),
            Some("new"),
        )]);
        let applied = set
            .apply(&root, &Accept::All, &BTreeSet::new(), |_| Ok(()))
            .expect("apply");
        assert_eq!(applied.changes.len(), 1);
        assert_eq!(applied.files, vec![PathBuf::from("a.txt")]);
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "new");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_oracle_restores_the_original() {
        let root = root("revert");
        fs::write(root.join("a.txt"), "old").unwrap();
        let set = ChangeSet::new(vec![plan(
            Kind::Update,
            "a.txt",
            Some("old"),
            Some("new"),
        )]);
        let error = set
            .apply(&root, &Accept::All, &BTreeSet::new(), |_| {
                Err("the covering test failed".to_string())
            })
            .unwrap_err();
        assert_eq!(error.code, "oracle");
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "old");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn accept_three_writes_only_the_third() {
        let root = root("third");
        for name in ["a.txt", "b.txt", "c.txt"] {
            fs::write(root.join(name), "old").unwrap();
        }
        let set = ChangeSet::new(vec![
            plan(Kind::Update, "a.txt", Some("old"), Some("new")),
            plan(Kind::Update, "b.txt", Some("old"), Some("new")),
            plan(Kind::Update, "c.txt", Some("old"), Some("new")),
        ]);
        let applied = set
            .apply(
                &root,
                &Accept::One(vec![3]),
                &BTreeSet::new(),
                |_| Ok(()),
            )
            .expect("apply");
        assert_eq!(applied.changes.len(), 1);
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "old");
        assert_eq!(fs::read_to_string(root.join("b.txt")).unwrap(), "old");
        assert_eq!(fs::read_to_string(root.join("c.txt")).unwrap(), "new");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn preview_a_refused_oracle_and_no_edits_refuse_without_writing() {
        let root = root("refuse");
        fs::write(root.join("a.txt"), "old").unwrap();
        let set = ChangeSet::new(vec![plan(
            Kind::Update,
            "a.txt",
            Some("old"),
            Some("new"),
        )]);
        assert_eq!(
            set.apply(&root, &Accept::Preview, &BTreeSet::new(), |_| Ok(()))
                .unwrap_err()
                .code,
            "no_accept"
        );
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "old");

        let mut refused = plan(Kind::Update, "a.txt", Some("old"), Some("new"));
        refused.oracle = Oracle::Refused("no covering test".to_string());
        let set = ChangeSet::new(vec![refused]);
        assert_eq!(
            set.apply(&root, &Accept::All, &BTreeSet::new(), |_| Ok(()))
                .unwrap_err()
                .code,
            "oracle"
        );
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "old");

        let no_edits = Change::new(
            Kind::Generate,
            Citation::new("docs/whitepaper.md", 1, "law"),
            Citation::new("a.txt", 1, "code"),
            "",
            ProposalBasis::Observed,
            BTreeMap::new(),
            Oracle::Command("test".to_string()),
        );
        let set = ChangeSet::new(vec![no_edits]);
        assert_eq!(
            set.apply(&root, &Accept::All, &BTreeSet::new(), |_| Ok(()))
                .unwrap_err()
                .code,
            "no_edits"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn stale_existing_and_frozen_refuse_before_a_write() {
        let root = root("guards");
        fs::write(root.join("a.txt"), "changed").unwrap();
        let set = ChangeSet::new(vec![plan(
            Kind::Update,
            "a.txt",
            Some("old"),
            Some("new"),
        )]);
        assert_eq!(
            set.apply(&root, &Accept::All, &BTreeSet::new(), |_| Ok(()))
                .unwrap_err()
                .code,
            "stale"
        );

        let set = ChangeSet::new(vec![plan(
            Kind::Generate,
            "a.txt",
            None,
            Some("new"),
        )]);
        assert_eq!(
            set.apply(&root, &Accept::All, &BTreeSet::new(), |_| Ok(()))
                .unwrap_err()
                .code,
            "exists"
        );

        let frozen = BTreeSet::from([PathBuf::from("a.txt")]);
        let set = ChangeSet::new(vec![plan(
            Kind::Update,
            "a.txt",
            Some("changed"),
            Some("new"),
        )]);
        assert_eq!(
            set.apply(&root, &Accept::All, &frozen, |_| Ok(()))
                .unwrap_err()
                .code,
            "frozen"
        );
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "changed");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_generation_creates_a_file_and_a_delete_removes_it() {
        let root = root("create");
        let set = ChangeSet::new(vec![plan(
            Kind::Generate,
            "new.txt",
            None,
            Some("new"),
        )]);
        set.apply(&root, &Accept::All, &BTreeSet::new(), |_| Ok(()))
            .expect("generate");
        assert_eq!(fs::read_to_string(root.join("new.txt")).unwrap(), "new");
        let set = ChangeSet::new(vec![plan(
            Kind::Delete,
            "new.txt",
            Some("new"),
            None,
        )]);
        set.apply(&root, &Accept::All, &BTreeSet::new(), |_| Ok(()))
            .expect("delete");
        assert!(!root.join("new.txt").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
