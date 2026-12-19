//! One bounded compound movement: typed steps, exact workspace transaction,
//! and one linked receipt/outcome chain.
//!
//! This module owns the legal grammar and the atomic workspace snapshot. The
//! CLI composition root executes each step through the existing act gates; no
//! second planner or answer path lives here.

use crate::learn::{canonical_json, short_digest};
use crate::session::content_digest;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const MOVEMENT_PLAN_SCHEMA: &str = "rheo-movement-plan/v1";
pub const MOVEMENT_RECEIPT_SCHEMA: &str = "rheo-movement/v1";
pub const MAX_MOVEMENT_STEPS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MovementStep {
    Answer {
        question: String,
    },
    Write {
        path: String,
        goal: Option<String>,
        content: String,
    },
    Generate {
        feature: String,
        into: String,
    },
    Fix {
        repro: String,
    },
    Verify {
        command: String,
    },
}

impl MovementStep {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Answer { .. } => "answer",
            Self::Write { .. } => "write",
            Self::Generate { .. } => "generate",
            Self::Fix { .. } => "fix",
            Self::Verify { .. } => "verify",
        }
    }

    pub fn description(&self) -> String {
        match self {
            Self::Answer { question } => format!("answer: {}", excerpt(question, 160)),
            Self::Write {
                path,
                goal,
                content,
            } => match goal {
                Some(goal) => format!(
                    "write {path} (goal: {}, {} bytes)",
                    excerpt(goal, 80),
                    content.len()
                ),
                None => format!("write {path} ({} bytes)", content.len()),
            },
            Self::Generate { feature, into } => {
                format!("generate: {} into {into}", excerpt(feature, 140))
            }
            Self::Fix { repro } => format!("fix: {}", excerpt(repro, 140)),
            Self::Verify { command } => format!("verify: {}", excerpt(command, 140)),
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Self::Answer { question } => json!({
                "kind": "answer",
                "question": question,
            }),
            Self::Write {
                path,
                goal,
                content,
            } => json!({
                "kind": "write",
                "path": path,
                "goal": goal,
                "content": content,
            }),
            Self::Generate { feature, into } => json!({
                "kind": "generate",
                "feature": feature,
                "into": into,
            }),
            Self::Fix { repro } => json!({
                "kind": "fix",
                "repro": repro,
            }),
            Self::Verify { command } => json!({
                "kind": "verify",
                "command": command,
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovementPlan {
    pub steps: Vec<MovementStep>,
}

impl MovementPlan {
    fn body_json(&self) -> Value {
        json!({
            "schema": MOVEMENT_PLAN_SCHEMA,
            "steps": self.steps.iter().map(MovementStep::to_json).collect::<Vec<_>>(),
        })
    }

    pub fn digest(&self) -> String {
        let canonical = canonical_json(&self.body_json());
        format!("movement_{}", short_digest(&canonical))
    }

    pub fn to_json(&self) -> Value {
        let mut value = self.body_json();
        if let Some(object) = value.as_object_mut() {
            object.insert("digest".to_string(), json!(self.digest()));
        }
        value
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovementStepReceipt {
    pub index: usize,
    pub kind: String,
    pub description: String,
    pub status: String,
    pub witness: String,
    pub snapshot_before: String,
    pub snapshot_after: String,
    pub changed_files: Vec<String>,
    #[serde(default)]
    pub outcome_event: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovementReceipt {
    pub schema: String,
    pub plan_digest: String,
    pub root: String,
    pub status: String,
    pub steps: Vec<MovementStepReceipt>,
    pub snapshot_before: String,
    pub snapshot_after: String,
    #[serde(default)]
    pub outcome_event: Option<String>,
    #[serde(default)]
    pub receipt: Option<String>,
    #[serde(default)]
    pub replayed: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

impl MovementReceipt {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({}))
    }
}

/// Split a movement prompt on top-level semicolons or newlines. Quoted step
/// payloads keep their separators and escapes.
pub fn split_steps(text: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in text.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote.is_some() {
            current.push(ch);
            escaped = true;
            continue;
        }
        if let Some(active) = quote {
            current.push(ch);
            if ch == active {
                quote = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            current.push(ch);
            continue;
        }
        if ch == ';' || ch == '\n' {
            let step = current.trim();
            if !step.is_empty() {
                out.push(step.to_string());
            }
            current.clear();
            continue;
        }
        current.push(ch);
    }
    if quote.is_some() {
        return Err("movement: unclosed quote in plan".to_string());
    }
    let step = current.trim();
    if !step.is_empty() {
        out.push(step.to_string());
    }
    if out.is_empty() {
        return Err("movement: empty plan".to_string());
    }
    if out.len() > MAX_MOVEMENT_STEPS {
        return Err(format!(
            "movement: {} steps exceed the bound of {MAX_MOVEMENT_STEPS}",
            out.len()
        ));
    }
    Ok(out)
}

/// Parse the bounded, explicit compound grammar. Any unknown or malformed
/// step refuses before execution.
pub fn parse_movement_plan(text: &str) -> Result<MovementPlan, String> {
    let clauses = split_steps(text)?;
    let mut steps = Vec::with_capacity(clauses.len());
    for (index, clause) in clauses.iter().enumerate() {
        steps.push(
            parse_step(clause).map_err(|error| format!("movement step {}: {error}", index + 1))?,
        );
    }
    Ok(MovementPlan { steps })
}

fn parse_step(clause: &str) -> Result<MovementStep, String> {
    let trimmed = clause.trim();
    let (keyword, rest) = take_word(trimmed);
    let rest = rest.trim();
    match keyword.to_ascii_lowercase().as_str() {
        "answer" | "ask" => {
            let question = whole_string_or_raw(rest)?;
            if question.is_empty() {
                return Err("answer requires a question".to_string());
            }
            Ok(MovementStep::Answer { question })
        }
        "write" => parse_write(rest),
        "generate" => parse_generate(rest),
        "fix" => {
            let repro = whole_string_or_raw(rest)?;
            if repro.is_empty() {
                return Err("fix requires a reproduction command".to_string());
            }
            Ok(MovementStep::Fix { repro })
        }
        "verify" => {
            let command = whole_string_or_raw(rest)?;
            if command.is_empty() {
                return Err("verify requires a command".to_string());
            }
            Ok(MovementStep::Verify { command })
        }
        other => Err(format!("unknown step `{other}`")),
    }
}

fn parse_write(mut rest: &str) -> Result<MovementStep, String> {
    let (path, remaining) = take_path(rest)?;
    if path.is_empty() {
        return Err("write requires a path".to_string());
    }
    validate_relative_path(&path, "write path")?;
    rest = remaining.trim();
    let mut goal = None;
    let (next, after_goal) = take_word(rest);
    if next.eq_ignore_ascii_case("goal") {
        let after = after_goal.trim_start();
        if !after.starts_with('"') && !after.starts_with('\'') {
            return Err("write goal must be quoted".to_string());
        }
        let (value, remainder) = parse_quoted(after)?;
        if value.trim().is_empty() {
            return Err("write goal cannot be empty".to_string());
        }
        goal = Some(value);
        rest = remainder.trim_start();
    }
    let (with, after_with) = take_word(rest);
    if !with.eq_ignore_ascii_case("with") {
        return Err("write syntax is `write <path> [goal \"...\"] with \"...\"`".to_string());
    }
    let after = after_with.trim_start();
    if !after.starts_with('"') && !after.starts_with('\'') {
        return Err("write content must be quoted".to_string());
    }
    let (content, remainder) = parse_quoted(after)?;
    if !remainder.trim().is_empty() {
        return Err("unexpected text after write content".to_string());
    }
    Ok(MovementStep::Write {
        path,
        goal,
        content,
    })
}

fn parse_generate(rest: &str) -> Result<MovementStep, String> {
    let (feature, into) = if rest.starts_with('"') || rest.starts_with('\'') {
        let (feature, remainder) = parse_quoted(rest)?;
        let (keyword, after) = take_word(remainder.trim_start());
        if !keyword.eq_ignore_ascii_case("into") {
            return Err("generate syntax is `generate <feature> into <dir>`".to_string());
        }
        (feature, after.trim().to_string())
    } else if let Some((before, after)) = rest.rsplit_once(" into ") {
        (before.trim().to_string(), after.trim().to_string())
    } else {
        return Err("generate syntax is `generate <feature> into <dir>`".to_string());
    };
    let into = whole_string_or_raw(&into)?;
    if feature.trim().is_empty() {
        return Err("generate requires a feature request".to_string());
    }
    if into.is_empty() {
        return Err("generate requires an output directory".to_string());
    }
    validate_relative_path(&into, "generate directory")?;
    Ok(MovementStep::Generate { feature, into })
}

fn take_word(input: &str) -> (&str, &str) {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return ("", "");
    }
    match trimmed.find(char::is_whitespace) {
        Some(at) => (&trimmed[..at], &trimmed[at..]),
        None => (trimmed, ""),
    }
}

fn take_path(input: &str) -> Result<(String, &str), String> {
    let trimmed = input.trim_start();
    if trimmed.starts_with('"') || trimmed.starts_with('\'') {
        return parse_quoted(trimmed);
    }
    let (path, rest) = take_word(trimmed);
    Ok((path.to_string(), rest))
}

fn whole_string_or_raw(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.starts_with('"') || trimmed.starts_with('\'') {
        let (value, remainder) = parse_quoted(trimmed)?;
        if !remainder.trim().is_empty() {
            return Err("unexpected text after quoted value".to_string());
        }
        return Ok(value);
    }
    Ok(trimmed.to_string())
}

/// Parse one quoted string with backslash escapes and return its value and
/// the remaining unparsed text.
pub fn parse_quoted(input: &str) -> Result<(String, &str), String> {
    let start = input.trim_start();
    let Some(quote) = start.chars().next().filter(|ch| *ch == '"' || *ch == '\'') else {
        return Err("expected a quoted string".to_string());
    };
    let mut value = String::new();
    let mut chars = start.char_indices().skip(1).peekable();
    while let Some((index, ch)) = chars.next() {
        if ch == '\\' {
            let Some((_, escaped)) = chars.next() else {
                return Err("unclosed escape in quoted string".to_string());
            };
            match escaped {
                'n' => value.push('\n'),
                'r' => value.push('\r'),
                't' => value.push('\t'),
                other => value.push(other),
            }
            continue;
        }
        if ch == quote {
            let end = index + ch.len_utf8();
            return Ok((value, &start[end..]));
        }
        value.push(ch);
    }
    Err("unclosed quote in step".to_string())
}

fn validate_relative_path(path: &str, label: &str) -> Result<(), String> {
    let path = Path::new(path);
    if path.as_os_str().is_empty() || path.is_absolute() {
        return Err(format!("{label} must be a relative path inside the root"));
    }
    for component in path.components() {
        if matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return Err(format!("{label} escapes the root"));
        }
    }
    Ok(())
}

fn excerpt(text: &str, limit: usize) -> String {
    let clean = text.trim().replace('\n', " ");
    if clean.chars().count() <= limit {
        return clean;
    }
    let mut out: String = clean.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Exact workspace transaction backup. Captures regular source/data files
/// (including `.rheo` receipts, excluding build/VCS/cache/undo directories)
/// and restores the byte image, removing files created during the failed
/// transaction. This is the outer transaction for compound movements only;
/// per-step receivers remain the existing ChangePlan/content gates.
pub struct WorkspaceTransaction {
    root: PathBuf,
    backup_dir: PathBuf,
    files: BTreeMap<PathBuf, String>,
}

impl WorkspaceTransaction {
    pub fn capture(root: &Path) -> Result<Self, String> {
        let root = root
            .canonicalize()
            .map_err(|error| format!("{}: {error}", root.display()))?;
        if !root.is_dir() {
            return Err(format!("{} is not a directory", root.display()));
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let id = format!("tx_{}_{}", std::process::id(), stamp);
        let backup_dir = root.join(".rheo/movement-tx").join(&id);
        fs::create_dir_all(&backup_dir)
            .map_err(|error| format!("{}: {error}", backup_dir.display()))?;
        let paths = workspace_paths(&root)?;
        let mut files = BTreeMap::new();
        for relative in paths {
            let bytes = fs::read(root.join(&relative))
                .map_err(|error| format!("{}: {error}", relative.display()))?;
            files.insert(relative.clone(), content_digest(&bytes));
            let backup = backup_dir.join("files").join(&relative);
            if let Some(parent) = backup.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("{}: {error}", parent.display()))?;
            }
            fs::write(&backup, &bytes).map_err(|error| format!("{}: {error}", backup.display()))?;
        }
        fs::write(
            backup_dir.join("manifest.json"),
            serde_json::to_string_pretty(&json!({
                "schema": "rheo-movement-tx/v1",
                "files": files,
            }))
            .unwrap_or_else(|_| "{}".to_string()),
        )
        .map_err(|error| format!("{}: {error}", backup_dir.display()))?;
        Ok(Self {
            root,
            backup_dir,
            files,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Current content hashes for per-step artifact attribution.
    pub fn snapshot_hashes(&self) -> Result<BTreeMap<PathBuf, String>, String> {
        workspace_hashes(&self.root)
    }

    /// Paths whose content or existence differs between two hash snapshots.
    pub fn changed_between(
        before: &BTreeMap<PathBuf, String>,
        after: &BTreeMap<PathBuf, String>,
    ) -> Vec<String> {
        let mut changed = Vec::new();
        for (path, hash) in after {
            if before.get(path) != Some(hash) {
                changed.push(path.display().to_string());
            }
        }
        for path in before.keys() {
            if !after.contains_key(path) {
                changed.push(path.display().to_string());
            }
        }
        changed.sort();
        changed.dedup();
        changed
    }

    /// Files whose content was created, changed, or deleted since capture.
    pub fn changed_files(&self) -> Result<Vec<String>, String> {
        let current = workspace_hashes(&self.root)?;
        Ok(Self::changed_between(&self.files, &current))
    }

    /// Restore the exact pre-capture workspace image and remove files created
    /// during the transaction. Symlinks are not followed or modified.
    pub fn restore(&self) -> Result<(), String> {
        let current = workspace_paths(&self.root)?;
        for relative in current {
            if !self.files.contains_key(&relative) {
                let full = self.root.join(&relative);
                if full.exists() {
                    fs::remove_file(&full)
                        .map_err(|error| format!("{}: {error}", full.display()))?;
                }
            }
        }
        for (relative, expected) in &self.files {
            let backup = self.backup_dir.join("files").join(relative);
            let bytes =
                fs::read(&backup).map_err(|error| format!("{}: {error}", backup.display()))?;
            if content_digest(&bytes) != *expected {
                return Err(format!(
                    "movement backup for `{}` is corrupt",
                    relative.display()
                ));
            }
            let full = self.root.join(relative);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("{}: {error}", parent.display()))?;
            }
            fs::write(&full, &bytes).map_err(|error| format!("{}: {error}", full.display()))?;
        }
        remove_empty_dirs(&self.root, &self.root)?;
        Ok(())
    }

    pub fn finish(self) -> Result<(), String> {
        let backup_dir = self.backup_dir.clone();
        fs::remove_dir_all(&backup_dir).or_else(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(format!("{}: {error}", backup_dir.display()))
            }
        })?;
        let parent = backup_dir
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        if parent.ends_with(".rheo/movement-tx") {
            let _ = fs::remove_dir(&parent);
        }
        let _ = fs::remove_dir(self.root.join(".rheo"));
        Ok(())
    }
}

fn workspace_hashes(root: &Path) -> Result<BTreeMap<PathBuf, String>, String> {
    let mut out = BTreeMap::new();
    for relative in workspace_paths(root)? {
        let bytes = fs::read(root.join(&relative))
            .map_err(|error| format!("{}: {error}", relative.display()))?;
        out.insert(relative, content_digest(&bytes));
    }
    Ok(out)
}

fn workspace_paths(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    walk_workspace(root, Path::new(""), &mut out)?;
    out.sort();
    Ok(out)
}

fn walk_workspace(root: &Path, relative: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let dir = root.join(relative);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("{}: {error}", dir.display())),
    };
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if file_type.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let child = relative.join(&name);
        if file_type.is_dir() {
            if matches!(
                name.as_str(),
                ".git"
                    | "target"
                    | "node_modules"
                    | ".venv"
                    | "dist"
                    | "build"
                    | ".next"
                    | ".cache"
            ) {
                continue;
            }
            if child == Path::new(".rheo/movement-tx")
                || child.starts_with(".rheo/movement-tx/")
                || child == Path::new(".rheo/cache")
                || child == Path::new(".rheo/undo")
            {
                continue;
            }
            walk_workspace(root, &child, out)?;
        } else if file_type.is_file() {
            out.push(child);
        }
    }
    Ok(())
}

fn remove_empty_dirs(root: &Path, dir: &Path) -> Result<(), String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("{}: {error}", dir.display())),
    };
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if file_type.is_symlink() || !file_type.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(
            name.as_str(),
            ".git" | "target" | "node_modules" | ".venv" | "dist" | "build" | ".next" | ".cache"
        ) {
            continue;
        }
        let relative = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
        if relative == Path::new(".rheo/movement-tx")
            || relative.starts_with(".rheo/movement-tx/")
            || relative == Path::new(".rheo/cache")
            || relative == Path::new(".rheo/undo")
        {
            continue;
        }
        remove_empty_dirs(root, &path)?;
        if path != root {
            let _ = fs::remove_dir(&path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo-movement-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn compound_grammar_covers_the_typed_steps_and_refuses_unknown_shapes() {
        let plan = parse_movement_plan(
            "answer \"what is ownership?\"; write docs/note.md goal \"keeps the claim\" with 'A note.\\nSecond line.'; generate \"a 20x20 maze with ghosts, pellets, score, arrows\" into game; fix \"cargo test --quiet\"; verify \"cargo test --quiet\"",
        )
        .expect("plan");
        assert_eq!(plan.steps.len(), 5);
        assert_eq!(plan.steps[0].kind(), "answer");
        assert_eq!(
            plan.steps[1],
            MovementStep::Write {
                path: "docs/note.md".to_string(),
                goal: Some("keeps the claim".to_string()),
                content: "A note.\nSecond line.".to_string(),
            }
        );
        assert_eq!(
            plan.steps[2],
            MovementStep::Generate {
                feature: "a 20x20 maze with ghosts, pellets, score, arrows".to_string(),
                into: "game".to_string(),
            }
        );
        assert_eq!(plan.steps[3].kind(), "fix");
        assert_eq!(plan.steps[4].kind(), "verify");
        assert!(parse_movement_plan("launch rocket").is_err());
        assert!(parse_movement_plan("").is_err());
        assert!(parse_movement_plan("write ../escape with \"x\"").is_err());
        assert!(parse_movement_plan("answer \"unclosed").is_err());
        let too_many = ["verify \"true\""; MAX_MOVEMENT_STEPS + 1].join("; ");
        assert!(
            parse_movement_plan(&too_many)
                .unwrap_err()
                .contains("bound")
        );
        assert_ne!(
            plan.digest(),
            parse_movement_plan("answer \"what is ownership?\"")
                .unwrap()
                .digest()
        );
    }

    #[test]
    fn quoted_step_payloads_keep_semicolons_and_newlines() {
        let plan = parse_movement_plan(
            "write a.json with '{\"a\":1;\"b\":2}'; verify \"grep -q ';' a.json\"",
        )
        .expect("quoted plan");
        assert_eq!(plan.steps.len(), 2);
        assert_eq!(
            plan.steps[0],
            MovementStep::Write {
                path: "a.json".to_string(),
                goal: None,
                content: "{\"a\":1;\"b\":2}".to_string(),
            }
        );
    }

    #[test]
    fn workspace_transaction_restores_modified_deleted_and_new_files_exactly() {
        let root = scratch("transaction");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/a.rs"), "old a\n").unwrap();
        fs::write(root.join("src/b.rs"), "old b\n").unwrap();
        fs::write(root.join("keep.txt"), "keep\n").unwrap();
        let tx = WorkspaceTransaction::capture(&root).expect("capture");
        assert!(tx.changed_files().unwrap().is_empty());
        fs::write(root.join("src/a.rs"), "new a\n").unwrap();
        fs::remove_file(root.join("src/b.rs")).unwrap();
        fs::write(root.join("src/new.rs"), "new file\n").unwrap();
        fs::write(root.join(".rheo/receipt.json"), "{\"applied\":true}").unwrap();
        let changed = tx.changed_files().unwrap();
        assert!(changed.contains(&"src/a.rs".to_string()), "{changed:?}");
        assert!(changed.contains(&"src/b.rs".to_string()), "{changed:?}");
        assert!(changed.contains(&"src/new.rs".to_string()), "{changed:?}");
        tx.restore().expect("restore");
        assert_eq!(
            fs::read_to_string(root.join("src/a.rs")).unwrap(),
            "old a\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("src/b.rs")).unwrap(),
            "old b\n"
        );
        assert_eq!(fs::read_to_string(root.join("keep.txt")).unwrap(), "keep\n");
        assert!(!root.join("src/new.rs").exists());
        assert!(!root.join(".rheo/receipt.json").exists());
        tx.finish().expect("finish");
        assert!(!root.join(".rheo/movement-tx").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
