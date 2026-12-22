//! Shared write-gate machinery: one changed-unit/anchor model, one checked
//! row shape, and one plan-backed file commit for every content gate.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// One verified or advisory check row shared by code and document writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GateCheck {
    pub name: String,
    pub status: String,
    pub detail: String,
    pub span: Option<String>,
}

impl GateCheck {
    pub(crate) fn new(
        name: impl Into<String>,
        status: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            status: status.into(),
            detail: detail.into(),
            span: None,
        }
    }

    pub(crate) fn with_span(mut self, span: impl Into<String>) -> Self {
        self.span = Some(span.into());
        self
    }

    pub(crate) fn to_json(&self) -> Value {
        let mut object = Map::new();
        object.insert("name".to_string(), json!(self.name));
        object.insert("status".to_string(), json!(self.status));
        object.insert("detail".to_string(), json!(self.detail));
        if let Some(span) = &self.span {
            object.insert("span".to_string(), json!(span));
        }
        Value::Object(object)
    }
}

/// One changed unit: a code function, a Markdown section, or a prose claim.
/// The key is the same hash-guarded anchor `expect_hashes` accepts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChangedUnit {
    pub kind: &'static str,
    pub file: String,
    pub name: String,
    pub line_start: usize,
    pub line_end: usize,
    pub before_hash: Option<String>,
    pub after_hash: Option<String>,
}

impl ChangedUnit {
    pub(crate) fn key(&self) -> String {
        match self.kind {
            "function" | "path" | "claim" => format!("{}:{}", self.file, self.name),
            "section" => format!("{}#{}", self.file, self.name),
            _ => format!("{}:{}", self.file, self.name),
        }
    }

    pub(crate) fn to_json(&self) -> Value {
        json!({
            "kind": self.kind,
            "file": self.file,
            "name": self.name,
            "key": self.key(),
            "line_start": self.line_start,
            "line_end": self.line_end,
            "before_hash": self.before_hash,
            "after_hash": self.after_hash,
        })
    }
}

pub(crate) fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

pub(crate) fn hash_text(text: &str) -> String {
    rheo_host::session::content_digest(text.as_bytes())
}

/// The changed function units for one source pair.
pub(crate) fn function_units(
    language: rheo_code::code_reader::Language,
    file: &str,
    before: &str,
    after: &str,
) -> Vec<ChangedUnit> {
    let mut units = Vec::new();
    for name in rheo_code::code_reader::changed_functions(language, before, after) {
        let before_source = rheo_code::code_reader::function_source(language, before, &name);
        let after_source = rheo_code::code_reader::function_source(language, after, &name);
        let (line_start, line_end) =
            rheo_code::code_reader::function_line_range(language, after, &name)
                .or_else(|| rheo_code::code_reader::function_line_range(language, before, &name))
                .unwrap_or((1, 1));
        units.push(ChangedUnit {
            kind: "function",
            file: file.to_string(),
            name,
            line_start,
            line_end,
            before_hash: before_source.map(hash_text),
            after_hash: after_source.map(hash_text),
        });
    }
    units
}

#[derive(Clone, Debug)]
pub(crate) struct MarkdownSection {
    pub anchor: String,
    pub line_start: usize,
    pub line_end: usize,
    pub text: String,
}

fn heading_anchor(title: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in title.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !out.is_empty() && !dash {
            out.push('-');
            dash = true;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "section".to_string()
    } else {
        out
    }
}

/// Markdown headings and their line ranges. Fenced code is not scanned.
pub(crate) fn markdown_sections(text: &str) -> Vec<MarkdownSection> {
    let lines: Vec<&str> = text.lines().collect();
    let mut starts: Vec<(usize, String)> = Vec::new();
    let mut in_fence = false;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
        if hashes == 0 || hashes > 6 {
            continue;
        }
        let rest = &trimmed[hashes..];
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let title = rest.trim().trim_end_matches('#').trim().to_string();
        if !title.is_empty() {
            starts.push((index, heading_anchor(&title)));
        }
    }
    let mut sections = Vec::new();
    let preamble_end = starts.first().map_or(lines.len(), |(start, _)| *start);
    let preamble: String = lines[..preamble_end].join("\n");
    if !preamble.trim().is_empty() {
        sections.push(MarkdownSection {
            anchor: "preamble".to_string(),
            line_start: 1,
            line_end: preamble_end.max(1),
            text: preamble,
        });
    }
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (position, (start, base)) in starts.iter().enumerate() {
        let end = starts
            .get(position + 1)
            .map_or(lines.len(), |(next, _)| *next);
        let count = counts.entry(base.clone()).or_default();
        *count += 1;
        let anchor = if *count == 1 {
            base.clone()
        } else {
            format!("{base}-{}", *count)
        };
        sections.push(MarkdownSection {
            anchor,
            line_start: start + 1,
            line_end: end.max(start + 1),
            text: lines[*start..end].join("\n"),
        });
    }
    sections
}

/// Section and claim units changed between two prose documents.
pub(crate) fn prose_units(
    file: &str,
    before: &str,
    after: &str,
    before_claims: &[(String, usize)],
    after_claims: &[(String, usize)],
) -> Vec<ChangedUnit> {
    let before_sections = markdown_sections(before);
    let after_sections = markdown_sections(after);
    let mut units = Vec::new();
    let before_by_anchor: std::collections::BTreeMap<&str, &MarkdownSection> = before_sections
        .iter()
        .map(|section| (section.anchor.as_str(), section))
        .collect();
    for section in &after_sections {
        let before_hash = before_by_anchor
            .get(section.anchor.as_str())
            .map(|prior| hash_text(&prior.text));
        let after_hash = hash_text(&section.text);
        if before_hash.as_deref() != Some(after_hash.as_str()) {
            units.push(ChangedUnit {
                kind: "section",
                file: file.to_string(),
                name: section.anchor.clone(),
                line_start: section.line_start,
                line_end: section.line_end,
                before_hash,
                after_hash: Some(after_hash),
            });
        }
    }
    let after_anchors: std::collections::BTreeSet<&str> = after_sections
        .iter()
        .map(|section| section.anchor.as_str())
        .collect();
    for section in &before_sections {
        if !after_anchors.contains(section.anchor.as_str()) {
            units.push(ChangedUnit {
                kind: "section",
                file: file.to_string(),
                name: section.anchor.clone(),
                line_start: section.line_start,
                line_end: section.line_end,
                before_hash: Some(hash_text(&section.text)),
                after_hash: None,
            });
        }
    }
    let before_claims: std::collections::BTreeSet<&str> = before_claims
        .iter()
        .map(|(text, _)| text.as_str())
        .collect();
    for (claim, line) in after_claims {
        if !before_claims.contains(claim.as_str()) {
            units.push(ChangedUnit {
                kind: "claim",
                file: file.to_string(),
                name: format!("claim@{line}"),
                line_start: *line,
                line_end: *line,
                before_hash: None,
                after_hash: Some(hash_text(claim)),
            });
        }
    }
    units
}

fn structured_value(text: &str, format: &str, path: &str) -> Option<Value> {
    let value = match format {
        "json" => serde_json::from_str::<Value>(text).ok()?,
        _ => {
            let yaml = serde_yml::from_str::<serde_yml::Value>(text).ok()?;
            serde_json::to_value(yaml).ok()?
        }
    };
    let rest = path.strip_prefix("$.")?;
    let mut current = &value;
    for part in rest.split('.') {
        current = current.get(part)?;
    }
    Some(current.clone())
}

fn structured_format(file: &str) -> &'static str {
    match Path::new(file)
        .extension()
        .and_then(|extension| extension.to_str())
    {
        Some("json") => "json",
        _ => "yaml",
    }
}

/// JSON/YAML shape rows as hash-guarded path units. A row is
/// `$.field: added|removed|length N -> M|type a -> b`.
pub(crate) fn structured_units(
    file: &str,
    before: &str,
    after: &str,
    format: &str,
    shape: &[String],
) -> Vec<ChangedUnit> {
    let mut units = Vec::new();
    for row in shape {
        let Some((path, change)) = row.split_once(": ") else {
            continue;
        };
        let before_value = structured_value(before, format, path);
        let after_value = structured_value(after, format, path);
        let hash = |value: Option<&Value>| {
            value.map(|value| hash_text(&serde_json::to_string(value).unwrap_or_default()))
        };
        units.push(ChangedUnit {
            kind: "path",
            file: file.to_string(),
            name: path.to_string(),
            line_start: 0,
            line_end: 0,
            before_hash: hash(before_value.as_ref()),
            after_hash: hash(after_value.as_ref()),
        });
        let _ = change;
    }
    units
}

/// Resolve the current digest for one hash-guarded key:
/// `path`, `path:function`, `path#section`, or `path:claim@line`.
pub(crate) fn key_hash(root: &Path, key: &str) -> Result<String, String> {
    let (path_text, unit) = if let Some((file, anchor)) = key.rsplit_once('#') {
        (file, Some((UnitKind::Section, anchor.to_string())))
    } else if let Some((file, name)) = key.split_once(':') {
        let is_structured = matches!(
            Path::new(file).extension().and_then(|ext| ext.to_str()),
            Some("json" | "yaml" | "yml")
        );
        if name.starts_with("claim@") {
            (file, Some((UnitKind::Claim, name.to_string())))
        } else if name.starts_with("$.") {
            (file, Some((UnitKind::Path, name.to_string())))
        } else if is_structured {
            (file, Some((UnitKind::Path, format!("$.{name}"))))
        } else {
            (file, Some((UnitKind::Function, name.to_string())))
        }
    } else {
        (key, None)
    };
    let path = if Path::new(path_text).is_absolute() {
        PathBuf::from(path_text)
    } else {
        root.join(path_text)
    };
    if !path.is_file() {
        return Err(format!("stale_hint: `{key}` does not name a file or body"));
    }
    let text = fs::read_to_string(&path)
        .map_err(|error| format!("stale_hint: {}: {error}", path.display()))?;
    let Some((kind, name)) = unit else {
        return Ok(hash_text(&text));
    };
    match kind {
        UnitKind::Function => {
            let function = if let Some(adapter) = rheo_code::code_reader::adapter_for(&path)
                && let Some(language) = adapter.language
                && let Some(slice) = rheo_code::code_reader::function_source(language, &text, &name)
            {
                slice
            } else {
                rheo_reason::code_source::function_slice(&text, &name)
                    .ok_or_else(|| format!("stale_hint: `{key}` is not a body"))?
            };
            Ok(hash_text(function))
        }
        UnitKind::Section => markdown_sections(&text)
            .into_iter()
            .find(|section| section.anchor == name)
            .map(|section| hash_text(&section.text))
            .ok_or_else(|| format!("stale_hint: `{key}` is not a section")),
        UnitKind::Claim => {
            let line: usize = name
                .strip_prefix("claim@")
                .and_then(|line| line.parse().ok())
                .ok_or_else(|| format!("stale_hint: `{key}` is not a claim"))?;
            let claim = text
                .lines()
                .nth(line.saturating_sub(1))
                .map(str::trim)
                .ok_or_else(|| format!("stale_hint: `{key}` is not a claim"))?;
            Ok(hash_text(claim))
        }
        UnitKind::Path => {
            let format = structured_format(path_text);
            let value = structured_value(&text, format, &name)
                .ok_or_else(|| format!("stale_hint: `{key}` is not a path"))?;
            Ok(hash_text(
                &serde_json::to_string(&value).unwrap_or_default(),
            ))
        }
    }
}

#[derive(Clone, Copy)]
enum UnitKind {
    Function,
    Section,
    Claim,
    Path,
}

/// One committed file write with its backup and receipt.
pub(crate) struct AppliedWrite {
    pub applied: crate::plan::PlanApplied,
    pub backup: PathBuf,
    pub restore: String,
    pub receipt: String,
}

/// Write one file through the shared ChangePlan transaction and record the
/// common receipt fields. `fields` carries gate-specific values only.
pub(crate) fn commit_file(
    root: &Path,
    relative: &Path,
    file: &str,
    before: Option<&str>,
    content: &str,
    plan_note: &str,
    mut fields: Map<String, Value>,
) -> Result<AppliedWrite, String> {
    let applied =
        crate::plan::apply_file_at_postcondition(root, relative, before, content, plan_note)
            .map_err(|refusal| format!("{}: {}", refusal.code, refusal.detail))?;
    let backup = applied.backup.clone();
    let restore = format!("rheo undo --root {}", root.display());
    let written = fs::read_to_string(root.join(relative))
        .map_err(|error| format!("heal: {file}: {error}"))?;
    fields
        .entry("before".to_string())
        .or_insert_with(|| json!(crate::content_gate::digest(before.unwrap_or(""))));
    fields
        .entry("after".to_string())
        .or_insert_with(|| json!(crate::content_gate::digest(&written)));
    insert_plan_fields(&mut fields, root, &applied, &backup);
    let receipt = crate::receipt::write_heal_receipt(root, Value::Object(fields))?;
    Ok(AppliedWrite {
        applied,
        backup,
        restore,
        receipt,
    })
}

/// Record the common ChangePlan fields onto an already-applied transaction.
pub(crate) fn finish_write_receipt(
    root: &Path,
    applied: &crate::plan::PlanApplied,
    backup: &Path,
    mut fields: Map<String, Value>,
) -> Result<String, String> {
    insert_plan_fields(&mut fields, root, applied, backup);
    crate::receipt::write_heal_receipt(root, Value::Object(fields))
}

fn insert_plan_fields(
    fields: &mut Map<String, Value>,
    root: &Path,
    applied: &crate::plan::PlanApplied,
    backup: &Path,
) {
    fields
        .entry("root".to_string())
        .or_insert_with(|| json!(root.display().to_string()));
    fields.insert("backup".to_string(), json!(backup.display().to_string()));
    fields.insert("plan_id".to_string(), json!(applied.plan_id));
    fields.insert("plan_hash".to_string(), json!(applied.plan_hash));
    fields.insert(
        "snapshot_before".to_string(),
        json!(applied.snapshot_before),
    );
    fields.insert("snapshot_after".to_string(), json!(applied.snapshot_after));
    fields.insert(
        "policy_digest".to_string(),
        json!(crate::policy::digest(root)),
    );
    fields.insert(
        "plan_receipt".to_string(),
        json!(applied.receipt.display().to_string()),
    );
    fields.insert(
        "witness".to_string(),
        json!(
            applied
                .witness
                .as_ref()
                .map(rheo_host::witness::Witness::to_json)
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_and_claim_keys_hash_and_guard() {
        let dir = std::env::temp_dir().join(format!("rheo-edit-gate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("doc.md");
        fs::write(&file, "# Install\nRun it.\n\n# Notes\nThe door is open.\n").unwrap();
        let sections = markdown_sections("# Install\nRun it.\n\n# Notes\nThe door is open.\n");
        let anchors: Vec<&str> = sections
            .iter()
            .map(|section| section.anchor.as_str())
            .collect();
        assert_eq!(anchors, vec!["install", "notes"]);
        let section_hash = key_hash(&dir, "doc.md#install").expect("section hash");
        assert_eq!(section_hash, hash_text(&sections[0].text));
        let claim_hash = key_hash(&dir, "doc.md:claim@5").expect("claim hash");
        assert_eq!(claim_hash, hash_text("The door is open."));
        assert!(
            key_hash(&dir, "doc.md#missing")
                .expect_err("missing section")
                .contains("not a section")
        );
        let units = prose_units(
            "doc.md",
            "Old claim.\n",
            "New claim.\n",
            &[("Old claim.".to_string(), 1)],
            &[("New claim.".to_string(), 1)],
        );
        assert!(
            units.iter().any(|unit| {
                unit.kind == "claim"
                    && unit.key() == "doc.md:claim@1"
                    && unit.after_hash == Some(hash_text("New claim."))
            }),
            "{units:?}"
        );
        let code_file = dir.join("lib.rs");
        fs::write(
            &code_file,
            "pub fn top() {}\n\nmod tests {\n    #[test]\n    fn checks() {}\n}\n",
        )
        .unwrap();
        let qualified = key_hash(&dir, "lib.rs:tests::checks").expect("qualified function hash");
        assert_eq!(qualified, hash_text("fn checks() {}"));
        let json_file = dir.join("config.json");
        fs::write(&json_file, "{\"stream\":{\"toroidal_period_m\":48}}\n").unwrap();
        let path_hash =
            key_hash(&dir, "config.json:$.stream.toroidal_period_m").expect("path hash");
        assert_eq!(path_hash, hash_text("48"));
        let units = structured_units(
            "config.json",
            "{}",
            "{\"stream\":{\"toroidal_period_m\":48}}",
            "json",
            &["$.stream.toroidal_period_m: added".to_string()],
        );
        assert_eq!(units[0].kind, "path");
        assert_eq!(units[0].key(), "config.json:$.stream.toroidal_period_m");
        assert!(units[0].after_hash.is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
