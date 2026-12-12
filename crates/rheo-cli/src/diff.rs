//! A unified diff, parsed for the receipt: which paths changed, how many
//! hunks, and how many lines were added and removed.
//!
//! The patch is applied by `git apply`, which validates the context. This
//! parser is the receipt's view, not a second applier: a malformed patch is
//! refused before a worktree is created, and a path outside the root is a
//! refusal.

use std::path::Path;

/// One file's header and hunk totals. `old` is `None` for a new file; `new` is
/// `None` for a deletion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PatchFile {
    pub old: Option<String>,
    pub new: Option<String>,
    pub hunks: usize,
    pub added: usize,
    pub removed: usize,
    /// The new-side line numbers of the added lines. A finding is the patch's
    /// only when it lands on one of them (or in a function that contains one).
    pub added_lines: Vec<usize>,
}

impl PatchFile {
    /// The path the receipt reports: the new side, else the old side.
    pub fn path(&self) -> &str {
        self.new
            .as_deref()
            .or(self.old.as_deref())
            .unwrap_or("")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Patch {
    pub files: Vec<PatchFile>,
}

impl Patch {
    pub fn added(&self) -> usize {
        self.files.iter().map(|file| file.added).sum()
    }

    pub fn removed(&self) -> usize {
        self.files.iter().map(|file| file.removed).sum()
    }

    pub fn hunks(&self) -> usize {
        self.files.iter().map(|file| file.hunks).sum()
    }

    /// The changed paths in patch order, deduplicated.
    pub fn paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = Vec::new();
        for file in &self.files {
            let path = file.path();
            if !path.is_empty() && !paths.iter().any(|seen| seen == path) {
                paths.push(path.to_string());
            }
        }
        paths
    }
}

/// Parse a unified diff. Accepts the `git diff` form and a plain `diff -u`
/// form. A line that is not part of a file header, a hunk header, or a hunk
/// body is ignored (`index`, `new file mode`, `\ No newline ...`).
pub(crate) fn parse(text: &str) -> Result<Patch, String> {
    let mut patch = Patch::default();
    let mut current: Option<PatchFile> = None;
    let mut in_hunk = false;
    let mut new_line = 0usize;
    let mut old: Option<String> = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("--- ") {
            old = header_path(rest);
            in_hunk = false;
            continue;
        }
        if let Some(rest) = line.strip_prefix("+++ ") {
            let new = header_path(rest);
            in_hunk = false;
            let old_path = old.take();
            if old_path.is_none() && new.is_none() {
                return Err("a file header has no path".to_string());
            }
            if let Some(file) = current.take() {
                patch.files.push(file);
            }
            current = Some(PatchFile {
                old: old_path,
                new,
                hunks: 0,
                added: 0,
                removed: 0,
                added_lines: Vec::new(),
            });
            continue;
        }
        if line.starts_with("@@ ") {
            let Some(file) = current.as_mut() else {
                return Err("a hunk appears before a file header".to_string());
            };
            file.hunks += 1;
            new_line = hunk_new_start(line).unwrap_or(1);
            in_hunk = true;
            continue;
        }
        if line.starts_with("diff --git ") {
            in_hunk = false;
            continue;
        }
        if !in_hunk {
            continue;
        }
        let Some(file) = current.as_mut() else {
            continue;
        };
        match line.as_bytes().first() {
            Some(b'+') => {
                file.added += 1;
                file.added_lines.push(new_line);
                new_line += 1;
            }
            Some(b'-') => file.removed += 1,
            _ => new_line += 1,
        }
    }
    if let Some(file) = current.take() {
        patch.files.push(file);
    }
    if patch.files.is_empty() {
        return Err("the patch names no file (no `---`/`+++` header)".to_string());
    }
    for file in &patch.files {
        let path = file.path();
        if path.is_empty() {
            return Err("a file header has no path".to_string());
        }
        if Path::new(path).is_absolute()
            || Path::new(path)
                .components()
                .any(|component| matches!(component, std::path::Component::ParentDir))
        {
            return Err(format!("`{path}` is not a path under the root"));
        }
    }
    Ok(patch)
}

/// The new-side start line of a `@@ -l,c +l,c @@` header.
fn hunk_new_start(line: &str) -> Option<usize> {
    let plus = line.split_whitespace().find(|part| part.starts_with('+'))?;
    plus[1..].split(',').next()?.parse().ok()
}

/// The path in a `---`/`+++` header: strip the `a/`/`b/` prefix, a tab
/// timestamp, and surrounding quotes. `/dev/null` is an absent side.
fn header_path(text: &str) -> Option<String> {
    let mut text = text.trim();
    if let Some((path, _)) = text.split_once('\t') {
        text = path.trim();
    }
    let unquoted;
    if text.starts_with('"') && text.ends_with('"') && text.len() >= 2 {
        unquoted = text[1..text.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\");
        text = &unquoted;
    }
    if text == "/dev/null" {
        return None;
    }
    let path = text
        .strip_prefix("a/")
        .or_else(|| text.strip_prefix("b/"))
        .unwrap_or(text);
    Some(path.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_file_change_counts_its_hunk_and_lines() {
        let patch = parse(
            "diff --git a/src/lib.rs b/src/lib.rs\n\
             --- a/src/lib.rs\n\
             +++ b/src/lib.rs\n\
             @@ -1,2 +1,2 @@\n\
             -old\n\
             +new\n\
              stay\n",
        )
        .expect("parse");
        assert_eq!(patch.files.len(), 1);
        assert_eq!(patch.files[0].path(), "src/lib.rs");
        assert_eq!(patch.files[0].hunks, 1);
        assert_eq!(patch.files[0].added_lines, vec![1]);
        assert_eq!(patch.added(), 1);
        assert_eq!(patch.removed(), 1);
    }

    #[test]
    fn a_multi_file_patch_keeps_each_path() {
        let patch = parse(
            "--- a/README.md\n\
             +++ b/README.md\n\
             @@ -1 +1 @@\n\
             -old\n\
             +new\n\
             --- a/src/lib.rs\n\
             +++ b/src/lib.rs\n\
             @@ -2,2 +2,3 @@\n\
              keep\n\
             +added\n\
             \n",
        )
        .expect("parse");
        assert_eq!(patch.paths(), vec!["README.md", "src/lib.rs"]);
        assert_eq!(patch.files[1].hunks, 1);
        assert_eq!(patch.files[0].added_lines, vec![1]);
        assert_eq!(patch.files[1].added_lines, vec![3]);
        assert_eq!(patch.added(), 2);
        assert_eq!(patch.removed(), 1);
    }

    #[test]
    fn a_new_file_has_no_old_side_and_a_delete_has_no_new_side() {
        let add = parse("--- /dev/null\n+++ b/src/new.rs\n@@ -0,0 +1 @@\n+fn new() {}\n")
            .expect("add");
        assert_eq!(add.files[0].old, None);
        assert_eq!(add.files[0].new.as_deref(), Some("src/new.rs"));
        let delete = parse("--- a/src/old.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-fn old() {}\n")
            .expect("delete");
        assert_eq!(delete.files[0].old.as_deref(), Some("src/old.rs"));
        assert_eq!(delete.files[0].new, None);
    }

    #[test]
    fn a_path_outside_the_root_is_refused() {
        let error = parse("--- a/../secret\n+++ b/../secret\n@@ -1 +1 @@\n-a\n+b\n")
            .expect_err("escape");
        assert!(error.contains("not a path under the root"), "{error}");
    }

    #[test]
    fn a_patch_with_no_file_header_is_refused() {
        let error = parse("@@ -1 +1 @@\n-a\n+b\n").expect_err("no header");
        assert!(error.contains("before a file header"), "{error}");
    }
}
