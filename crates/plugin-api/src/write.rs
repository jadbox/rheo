//! A typed file-write step. The step owns preview and execution; the host
//! lends the workspace root.

use crate::{Json, StepHost, StepKind, StepOutcome};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub struct WriteStep {
    pub title: String,
    pub path: PathBuf,
    pub content: String,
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
        for line in self.content.lines().take(24) {
            lines.push(format!("+ {line}"));
        }
        if self.content.lines().count() > 24 {
            lines.push(format!(
                "... {} more lines",
                self.content.lines().count() - 24
            ));
        }
        lines
    }

    fn json(&self) -> Json {
        Json::object(vec![
            ("kind", Json::string("write")),
            ("title", Json::string(&self.title)),
            ("path", Json::string(self.path.display().to_string())),
            ("content", Json::string(&self.content)),
            ("needs_verification", Json::bool(self.needs_verification)),
        ])
    }

    fn execute(&self, host: &mut dyn StepHost) -> Result<StepOutcome, String> {
        let root = host
            .root()
            .canonicalize()
            .map_err(|error| error.to_string())?;
        let relative = safe_relative(&self.path)?;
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
        assert!(safe_relative(Path::new("")).is_err());
    }
}
