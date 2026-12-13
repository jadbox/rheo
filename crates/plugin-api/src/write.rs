//! A typed file-write step. The step owns preview and execution; the host
//! lends the workspace root.

use crate::{Json, StepHost, StepKind, StepOutcome};
use std::path::{Component, Path, PathBuf};

/// What the destination held before the write.
///
/// `TooLarge` avoids loading a large file only to truncate its preview; the
/// preview then names the size instead of pretending the file was empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Previous {
    Text(String),
    TooLarge(u64),
}

#[derive(Debug, Clone)]
pub struct WriteStep {
    pub title: String,
    pub path: PathBuf,
    pub content: String,
    pub previous: Option<Previous>,
    pub needs_verification: bool,
}

impl StepKind for WriteStep {
    fn kind(&self) -> &'static str {
        "write"
    }

    fn needs_verification(&self) -> bool {
        self.needs_verification
    }

    fn preview(&self) -> Vec<String> {
        let mut lines = vec![self.title.clone(), format!("file: {}", self.path.display())];
        match &self.previous {
            Some(Previous::Text(old)) if old != &self.content => {
                lines.extend(render_diff(&self.path, old, &self.content));
            }
            Some(Previous::Text(_)) => lines.push("no changes".to_string()),
            Some(Previous::TooLarge(bytes)) => lines.push(format!(
                "existing file is {bytes} bytes; removal preview omitted"
            )),
            None => {
                let total = self.content.lines().count();
                for line in self.content.lines().take(MAX_SIDE) {
                    lines.push(format!("+ {line}"));
                }
                if total > MAX_SIDE {
                    lines.push(format!("... {} more lines", total - MAX_SIDE));
                }
            }
        }
        lines
    }

    fn json(&self) -> Json {
        Json::object(vec![
            ("kind", Json::string("write")),
            ("title", Json::string(&self.title)),
            ("path", Json::string(self.path.display().to_string())),
            ("content", Json::string(&self.content)),
            (
                "previous",
                match &self.previous {
                    Some(Previous::Text(text)) => Json::string(text),
                    _ => Json::Null,
                },
            ),
            ("needs_verification", Json::bool(self.needs_verification)),
        ])
    }

    fn execute(&self, host: &mut dyn StepHost) -> Result<StepOutcome, String> {
        let root = host
            .root()
            .canonicalize()
            .map_err(|error| error.to_string())?;
        let relative = relative_under(&root, &self.path)?;
        let target = root.join(&relative);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("{}: {error}", parent.display()))?;
        }
        let parent = target
            .parent()
            .ok_or_else(|| format!("{}: no parent", target.display()))?
            .canonicalize()
            .map_err(|error| format!("{}: {error}", target.display()))?;
        if !parent.starts_with(&root) {
            return Err("write path escapes the workspace root".to_string());
        }
        if target.exists() {
            let existing = target
                .canonicalize()
                .map_err(|error| format!("{}: {error}", target.display()))?;
            if !existing.starts_with(&root) {
                return Err("write path escapes the workspace root".to_string());
            }
        }
        std::fs::write(&target, &self.content)
            .map_err(|error| format!("{}: {error}", target.display()))?;
        Ok(StepOutcome {
            verified: true,
            edits: vec![(target, 1)],
            ..StepOutcome::default()
        })
    }
}

const CONTEXT: usize = 3;
const MAX_SIDE: usize = 20;

/// A unified diff in git's shape, without the repository: common prefix and
/// suffix, three context lines, removed then added. It is exact, not minimal:
/// a shared line inside the changed block appears on both sides.
fn render_diff(path: &Path, old: &str, new: &str) -> Vec<String> {
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    let mut prefix = 0;
    while prefix < old_lines.len()
        && prefix < new_lines.len()
        && old_lines[prefix] == new_lines[prefix]
    {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old_lines.len() - prefix
        && suffix < new_lines.len() - prefix
        && old_lines[old_lines.len() - 1 - suffix] == new_lines[new_lines.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let old_mid = &old_lines[prefix..old_lines.len() - suffix];
    let new_mid = &new_lines[prefix..new_lines.len() - suffix];
    let start = prefix.saturating_sub(CONTEXT);
    let old_end = (old_lines.len() - suffix + CONTEXT).min(old_lines.len());
    let new_end = (new_lines.len() - suffix + CONTEXT).min(new_lines.len());

    let mut out = vec![
        format!("--- a/{}", path.display()),
        format!("+++ b/{}", path.display()),
        format!(
            "@@ -{} +{} @@",
            hunk_side(start, old_end - start),
            hunk_side(start, new_end - start)
        ),
    ];
    for line in &old_lines[start..prefix] {
        out.push(format!(" {line}"));
    }
    push_side(&mut out, old_mid, '-', "removed");
    push_side(&mut out, new_mid, '+', "added");
    for line in &old_lines[old_lines.len() - suffix..old_end] {
        out.push(format!(" {line}"));
    }
    out
}

fn push_side(out: &mut Vec<String>, lines: &[&str], sign: char, noun: &str) {
    for line in lines.iter().take(MAX_SIDE) {
        out.push(format!("{sign} {line}"));
    }
    if lines.len() > MAX_SIDE {
        out.push(format!("... {} more {noun} lines", lines.len() - MAX_SIDE));
    }
}

fn hunk_side(start: usize, count: usize) -> String {
    if count == 0 {
        format!("{start},0")
    } else {
        format!("{},{}", start + 1, count)
    }
}

/// A plan may carry the absolute spelling the router produced (`--root` plus
/// the prompt's target). Inside the root it is the same write; outside it is
/// still an escape.
fn relative_under(root: &Path, path: &Path) -> Result<PathBuf, String> {
    if path.is_absolute() {
        let relative = path
            .strip_prefix(root)
            .map_err(|_| "write path must stay inside the workspace root".to_string())?;
        return safe_relative(relative);
    }
    safe_relative(path)
}

fn safe_relative(path: &Path) -> Result<PathBuf, String> {
    if path.is_absolute() {
        return Err("write path must be relative".to_string());
    }
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(value) => out.push(value),
            Component::CurDir => {}
            _ => return Err("write path must stay inside the workspace root".to_string()),
        }
    }
    if out.as_os_str().is_empty() {
        return Err("write path is empty".to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_cannot_escape() {
        assert!(safe_relative(Path::new("src/lib.rs")).is_ok());
        assert!(safe_relative(Path::new("../x")).is_err());
        assert!(safe_relative(Path::new("/x")).is_err());
        assert_eq!(
            relative_under(Path::new("/root"), Path::new("/root/src/lib.rs")).unwrap(),
            PathBuf::from("src/lib.rs")
        );
        assert!(relative_under(Path::new("/root"), Path::new("/etc/x")).is_err());
        assert!(safe_relative(Path::new("")).is_err());
    }

    fn step(previous: Option<Previous>, content: &str) -> WriteStep {
        WriteStep {
            title: "build t.html".to_string(),
            path: PathBuf::from("t.html"),
            content: content.to_string(),
            previous,
            needs_verification: false,
        }
    }

    #[test]
    fn preview_shows_removed_and_added_lines() {
        let step = step(
            Some(Previous::Text("<p>old</p>\n".to_string())),
            "<ul>\n  <li>cat</li>\n</ul>\n",
        );
        let preview = step.preview().join("\n");
        assert!(preview.contains("--- a/t.html"), "{preview}");
        assert!(preview.contains("- <p>old</p>"), "{preview}");
        assert!(preview.contains("+ <ul>"), "{preview}");
    }

    #[test]
    fn preview_keeps_common_context() {
        let step = step(Some(Previous::Text("a\nb\nc\n".to_string())), "a\nB\nc\n");
        let preview = step.preview();
        assert!(preview.iter().any(|line| line == " a"), "{preview:?}");
        assert!(preview.iter().any(|line| line == "- b"), "{preview:?}");
        assert!(preview.iter().any(|line| line == "+ B"), "{preview:?}");
        assert!(preview.iter().any(|line| line == " c"), "{preview:?}");
    }

    #[test]
    fn new_file_preview_is_additions_only() {
        let step = step(None, "<ul>\n</ul>\n");
        let preview = step.preview().join("\n");
        assert!(preview.contains("+ <ul>"), "{preview}");
        assert!(!preview.contains("--- a/"), "{preview}");
    }

    #[test]
    fn no_change_is_named() {
        let step = step(Some(Previous::Text("a\n".to_string())), "a\n");
        assert!(step.preview().iter().any(|line| line == "no changes"));
    }
}
