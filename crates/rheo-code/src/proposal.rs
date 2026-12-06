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
        }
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
