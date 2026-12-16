//! Code edits: text ranges, previews, and atomic in-root application.

use crate::json::Json;
use crate::text::{FileEdit, TextEdit, apply_edits, text_at};
use crate::{Basis, Plan, StepHost, StepKind, StepOutcome, compact_quote};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct EditStep {
    pub title: String,
    pub files: Vec<FileEdit>,
    pub basis: Option<Basis>,
}

#[derive(Debug, Clone)]
pub struct Applied {
    pub files: Vec<(PathBuf, usize)>,
    pub edits: usize,
}

pub fn apply(root: &Path, step: &EditStep) -> Result<Applied, String> {
    apply_many(root, &[step])
}

/// Apply several edit steps planned against the same snapshot. Edits are merged
/// per file and applied once, so ranges from separate clauses stay consistent.
pub fn apply_many(root: &Path, steps: &[&EditStep]) -> Result<Applied, String> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    let mut by_file: BTreeMap<PathBuf, Vec<TextEdit>> = BTreeMap::new();
    for step in steps {
        for file in &step.files {
            if file.edits.is_empty() {
                continue;
            }
            let candidate = if file.path.is_absolute() {
                file.path.clone()
            } else {
                root.join(&file.path)
            };
            let path = candidate
                .canonicalize()
                .map_err(|error| format!("{}: {error}", candidate.display()))?;
            if !path.starts_with(&root) {
                return Err(format!(
                    "edit path `{}` escapes the workspace root",
                    path.display()
                ));
            }
            by_file.entry(path).or_default().extend(file.edits.clone());
        }
    }
    let mut updates: Vec<(PathBuf, String, usize)> = Vec::new();
    for (path, edits) in by_file {
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let updated = apply_edits(&text, &edits)?;
        updates.push((path, updated, edits.len()));
    }
    if updates.is_empty() {
        return Err("no edits to apply".to_string());
    }

    // Stage every file first, then rename into place.
    let mut staged = Vec::new();
    for (path, text, _) in &updates {
        match stage_atomic(path, text) {
            Ok(temp) => staged.push((temp, path.clone())),
            Err(error) => {
                for (temp, _) in &staged {
                    let _ = std::fs::remove_file(temp);
                }
                return Err(error);
            }
        }
    }
    let mut files = Vec::new();
    let mut edits = 0usize;
    for (index, (temp, path)) in staged.iter().enumerate() {
        if let Err(error) = std::fs::rename(temp, path) {
            for (temp, _) in staged.iter().skip(index) {
                let _ = std::fs::remove_file(temp);
            }
            return Err(format!("{}: {error}", path.display()));
        }
    }
    for (path, _, count) in updates {
        files.push((path, count));
        edits += count;
    }
    Ok(Applied { files, edits })
}

/// Build a previewable file edit from arbitrary text edits.
pub fn make_file_edit(path: &Path, edits: Vec<TextEdit>) -> Result<FileEdit, String> {
    let text =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut previews = Vec::with_capacity(edits.len());
    for edit in &edits {
        let old =
            text_at(&text, &edit.range).map_err(|error| format!("{}: {error}", path.display()))?;
        previews.push((
            edit.range.start.line + 1,
            old.to_string(),
            edit.new_text.clone(),
        ));
    }
    Ok(FileEdit {
        path: path.to_path_buf(),
        edits,
        previews,
    })
}

fn stage_atomic(path: &Path, text: &str) -> Result<PathBuf, String> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{} has no file name", path.display()))?;
    let temp = path.with_file_name(format!(".{name}.{}.rheo.tmp", std::process::id()));
    std::fs::write(&temp, text).map_err(|error| format!("{}: {error}", temp.display()))?;
    if let Ok(metadata) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&temp, metadata.permissions());
    }
    Ok(temp)
}

impl StepKind for EditStep {
    fn kind(&self) -> &'static str {
        "edit"
    }

    fn needs_verification(&self) -> bool {
        true
    }

    fn preview(&self) -> Vec<String> {
        let mut lines = vec![self.title.clone()];
        for file in &self.files {
            let name = file
                .path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_else(|| file.path.display().to_string());
            lines.push(format!("file: {name}"));
            for (line, old, new) in file.previews.iter().take(8) {
                lines.extend(preview_text(*line, '-', old));
                lines.extend(preview_text(*line, '+', new));
            }
            if file.previews.len() > 8 {
                lines.push(format!("... {} more edits", file.previews.len() - 8));
            }
        }
        if let Some((source, quote)) = &self.basis {
            lines.push(format!("basis: {source} — {}", compact_quote(quote)));
        }
        lines
    }

    fn json(&self) -> Json {
        let files: Vec<Json> = self
            .files
            .iter()
            .map(|file| {
                let edits: Vec<Json> = file
                    .edits
                    .iter()
                    .zip(file.previews.iter())
                    .map(|(edit, (line, old, new))| {
                        Json::object(vec![
                            ("line", Json::number(*line)),
                            ("old", Json::string(old)),
                            ("new", Json::string(new)),
                            (
                                "start",
                                Json::object(vec![
                                    ("line", Json::number(edit.range.start.line)),
                                    ("character", Json::number(edit.range.start.character)),
                                ]),
                            ),
                            (
                                "end",
                                Json::object(vec![
                                    ("line", Json::number(edit.range.end.line)),
                                    ("character", Json::number(edit.range.end.character)),
                                ]),
                            ),
                        ])
                    })
                    .collect();
                Json::object(vec![
                    ("path", Json::string(file.path.display().to_string())),
                    ("edits", Json::array(edits)),
                ])
            })
            .collect();
        Json::object(vec![
            ("kind", Json::string("edit")),
            ("title", Json::string(&self.title)),
            ("files", Json::array(files)),
            ("basis", basis_json(self.basis.as_ref())),
        ])
    }

    fn execute(&self, host: &mut dyn StepHost) -> Result<StepOutcome, String> {
        let applied = apply(host.root(), self)?;
        Ok(StepOutcome {
            verified: true,
            edits: applied.files,
            ..StepOutcome::default()
        })
    }

    fn as_edit(&self) -> Option<&EditStep> {
        Some(self)
    }
}

/// A batch of edits planned from one snapshot, applied together.
#[derive(Debug, Clone)]
pub struct BatchEdit {
    pub steps: Vec<EditStep>,
}

impl StepKind for BatchEdit {
    fn kind(&self) -> &'static str {
        "edit"
    }

    fn needs_verification(&self) -> bool {
        true
    }

    fn preview(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for step in &self.steps {
            lines.push(step.title.clone());
            for line in step.preview().into_iter().skip(1) {
                lines.push(format!("  {line}"));
            }
        }
        lines
    }

    fn json(&self) -> Json {
        let mut files = Vec::new();
        for step in &self.steps {
            if let Json::Object(fields) = step.json()
                && let Some((_, Json::Array(step_files))) =
                    fields.into_iter().find(|(key, _)| key == "files")
            {
                files.extend(step_files);
            }
        }
        Json::object(vec![
            ("kind", Json::string("edit")),
            ("title", Json::string(format!("{} edits", self.steps.len()))),
            ("files", Json::array(files)),
            ("basis", Json::Null),
        ])
    }

    fn execute(&self, host: &mut dyn StepHost) -> Result<StepOutcome, String> {
        let refs: Vec<&EditStep> = self.steps.iter().collect();
        let applied = apply_many(host.root(), &refs)?;
        Ok(StepOutcome {
            verified: true,
            edits: applied.files,
            ..StepOutcome::default()
        })
    }

    fn as_edit(&self) -> Option<&EditStep> {
        None
    }

    fn edit_steps(&self) -> Vec<&EditStep> {
        self.steps.iter().collect()
    }
}

/// Merge all edits in a plan into one batch at the first edit position. The
/// driver refuses edits after a shell step, so every edit in a plan shares the
/// pre-execution snapshot.
pub fn coalesce(plan: Plan) -> Plan {
    let mut edits: Vec<EditStep> = Vec::new();
    let mut rest = Vec::new();
    let mut insert_at = None;
    for step in plan {
        if let Some(edit) = step.as_edit() {
            insert_at.get_or_insert(rest.len());
            edits.push(edit.clone());
        } else {
            rest.push(step);
        }
    }
    if edits.is_empty() {
        return rest;
    }
    let batch: Box<dyn StepKind> = if edits.len() == 1 {
        Box::new(edits.remove(0))
    } else {
        Box::new(BatchEdit { steps: edits })
    };
    let index = insert_at.unwrap_or(rest.len()).min(rest.len());
    rest.insert(index, batch);
    rest
}

fn preview_text(line: u32, sign: char, text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut text_lines = text.lines();
    match text_lines.next() {
        Some(first) => {
            lines.push(format!("{line}: {sign} {}", truncate(first)));
            let mut shown = 0usize;
            let mut remaining = 0usize;
            for text_line in text_lines {
                if shown < 12 {
                    lines.push(format!("   {sign} {}", truncate(text_line)));
                    shown += 1;
                } else {
                    remaining += 1;
                }
            }
            if remaining > 0 {
                lines.push(format!("   … {remaining} more lines"));
            }
        }
        None => lines.push(format!("{line}: {sign}")),
    }
    lines
}

fn truncate(text: &str) -> String {
    if text.chars().count() <= 100 {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(99).collect();
        out.push('…');
        out
    }
}

pub fn basis_json(basis: Option<&Basis>) -> Json {
    match basis {
        Some((source, quote)) => Json::object(vec![
            ("source", Json::string(source)),
            ("quote", Json::string(quote)),
        ]),
        None => Json::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{Position, Range};
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmpagent")
            .join(format!("plugin-api-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn applies_and_previews_edits() {
        let root = scratch("apply");
        let file = root.join("lib.rs");
        std::fs::write(&file, "pub fn add() {}\n").expect("write");
        let edit = EditStep {
            title: "rename".to_string(),
            files: vec![
                make_file_edit(
                    &file,
                    vec![TextEdit {
                        range: Range {
                            start: Position {
                                line: 0,
                                character: 7,
                            },
                            end: Position {
                                line: 0,
                                character: 10,
                            },
                        },
                        new_text: "sum".to_string(),
                    }],
                )
                .expect("preview"),
            ],
            basis: None,
        };
        let applied = apply(&root, &edit).expect("apply");
        assert_eq!(applied.edits, 1);
        assert_eq!(
            std::fs::read_to_string(&file).expect("read"),
            "pub fn sum() {}\n"
        );
        assert!(edit.preview().iter().any(|line| line.contains("- add")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn coalesces_edits_across_reports() {
        let root = scratch("coalesce");
        let file = root.join("lib.rs");
        std::fs::write(&file, "pub fn add() {}\npub fn sub() {}\n").expect("write");
        let make = |line: u32, old: &str, new: &str| EditStep {
            title: format!("edit {old}"),
            files: vec![
                make_file_edit(
                    &file,
                    vec![TextEdit {
                        range: Range {
                            start: Position { line, character: 7 },
                            end: Position {
                                line,
                                character: 7 + old.len() as u32,
                            },
                        },
                        new_text: new.to_string(),
                    }],
                )
                .expect("preview"),
            ],
            basis: None,
        };
        #[derive(Debug)]
        struct Observe;
        impl StepKind for Observe {
            fn kind(&self) -> &'static str {
                "report"
            }
            fn is_read_only(&self) -> bool {
                true
            }
            fn preview(&self) -> Vec<String> {
                vec!["observe".to_string()]
            }
            fn json(&self) -> Json {
                Json::Null
            }
            fn execute(&self, _host: &mut dyn StepHost) -> Result<StepOutcome, String> {
                Ok(StepOutcome::ok())
            }
        }
        let plan: Plan = vec![
            Box::new(make(0, "add", "sum")),
            Box::new(Observe),
            Box::new(make(1, "sub", "diff")),
        ];
        let plan = coalesce(plan);
        assert_eq!(plan.len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }
}
