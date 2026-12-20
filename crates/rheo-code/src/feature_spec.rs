//! The codegen unit: a document or prompt statement of one feature.
//!
//! A `FeatureSpec` is not a prose summary and not a function body. It is the
//! smallest citable requirement a generator may act on: a claim span, declared
//! inputs and outputs, a testable acceptance, and a status. A row without all
//! four is `Ambiguous` or `Missing`; it never becomes `Defined` by filling a
//! field with a guess.

use crate::proposal::Citation;
use rheo_reason::field::{Cell, Field};
use rheo_reason::field_views::FieldProjection;
use rheo_reason::local_frame::apply_learned_rewrites;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureStatus {
    Defined,
    Ambiguous,
    Missing,
}

impl FeatureStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Defined => "defined",
            Self::Ambiguous => "ambiguous",
            Self::Missing => "missing",
        }
    }
}

/// One feature requirement with its source span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureSpec {
    /// Stable from `(source, line, claim)`; a changed claim is a new row.
    pub id: String,
    pub claim: String,
    pub span: Citation,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub acceptance: Vec<String>,
    pub status: FeatureStatus,
    /// Why the row is not `Defined`; `None` for `Defined`.
    pub reason: Option<String>,
    /// Optional declared capability fields; absent means a gap, not a guess.
    pub storage: Option<String>,
    pub commands: Vec<String>,
    pub surface: Option<String>,
    /// Explicit presentation/style request; never inferred from the claim.
    pub graphics: Option<String>,
    /// Explicit level rows joined by `|` (`@` actor, `E` adversary, `#` wall).
    pub level: Option<String>,
    /// Prose definitions acting as form/config constraints.
    pub definitions: Vec<String>,
    /// Prose rules acting as form/config constraints.
    pub rules: Vec<String>,
    /// Explicit presentation asset manifest path.
    pub assets: Option<String>,
}

impl FeatureSpec {
    pub fn defined(
        source: &str,
        line: usize,
        claim: &str,
        inputs: Vec<String>,
        outputs: Vec<String>,
        acceptance: Vec<String>,
    ) -> Self {
        let claim = claim.trim().to_string();
        let id = feature_id(source, line, &claim);
        Self {
            id,
            claim: claim.clone(),
            span: Citation::new(source, line, claim),
            inputs,
            outputs,
            acceptance,
            status: FeatureStatus::Defined,
            reason: None,
            storage: None,
            commands: Vec::new(),
            surface: None,
            graphics: None,
            level: None,
            definitions: Vec::new(),
            rules: Vec::new(),
            assets: None,
        }
    }

    pub fn ambiguous(source: &str, line: usize, claim: &str, reason: &str) -> Self {
        let claim = claim.trim().to_string();
        let id = feature_id(source, line, &claim);
        Self {
            id,
            claim: claim.clone(),
            span: Citation::new(source, line, claim),
            inputs: Vec::new(),
            outputs: Vec::new(),
            acceptance: Vec::new(),
            status: FeatureStatus::Ambiguous,
            reason: Some(reason.to_string()),
            storage: None,
            commands: Vec::new(),
            surface: None,
            graphics: None,
            level: None,
            definitions: Vec::new(),
            rules: Vec::new(),
            assets: None,
        }
    }

    pub fn missing(source: &str, line: usize, reason: &str) -> Self {
        let id = feature_id(source, line, "");
        Self {
            id,
            claim: String::new(),
            span: Citation::new(source, line, ""),
            inputs: Vec::new(),
            outputs: Vec::new(),
            acceptance: Vec::new(),
            status: FeatureStatus::Missing,
            reason: Some(reason.to_string()),
            storage: None,
            commands: Vec::new(),
            surface: None,
            graphics: None,
            level: None,
            definitions: Vec::new(),
            rules: Vec::new(),
            assets: None,
        }
    }

    pub fn is_defined(&self) -> bool {
        self.status == FeatureStatus::Defined
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "claim": self.claim,
            "span": {
                "source": self.span.file.display().to_string(),
                "line": self.span.line,
                "sentence": self.span.sentence,
            },
            "inputs": self.inputs,
            "outputs": self.outputs,
            "acceptance": self.acceptance,
            "status": self.status.label(),
            "reason": self.reason,
            "storage": self.storage,
            "commands": self.commands,
            "surface": self.surface,
            "graphics": self.graphics,
            "level": self.level,
            "definitions": self.definitions,
            "rules": self.rules,
            "assets": self.assets,
        })
    }
}

fn feature_cell(path: Vec<String>, label: impl Into<String>) -> Cell {
    Cell::new(path, label).with_law("feature:view")
}

impl FieldProjection for FeatureSpec {
    fn project_into(&self, field: &mut Field) {
        let mut scalar = |name: &str, value: &str| {
            field.observe(feature_cell(
                vec!["feature".to_string(), name.to_string()],
                value,
            ));
        };
        scalar("id", &self.id);
        scalar("claim", &self.claim);
        scalar("status", self.status.label());
        scalar("span/source", &self.span.file.display().to_string());
        scalar("span/line", &self.span.line.to_string());
        scalar("span/sentence", &self.span.sentence);
        let optional = [
            ("reason", self.reason.as_deref()),
            ("storage", self.storage.as_deref()),
            ("surface", self.surface.as_deref()),
            ("graphics", self.graphics.as_deref()),
            ("level", self.level.as_deref()),
            ("assets", self.assets.as_deref()),
        ];
        for (name, value) in optional {
            if let Some(value) = value {
                scalar(name, value);
            }
        }
        let lists: [(&str, &[String]); 6] = [
            ("inputs", &self.inputs),
            ("outputs", &self.outputs),
            ("acceptance", &self.acceptance),
            ("commands", &self.commands),
            ("definitions", &self.definitions),
            ("rules", &self.rules),
        ];
        for (name, items) in lists {
            for (index, item) in items.iter().enumerate() {
                field.observe(feature_cell(
                    vec!["feature".to_string(), name.to_string(), index.to_string()],
                    item.clone(),
                ));
            }
        }
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut cells: BTreeMap<Vec<String>, &Cell> = BTreeMap::new();
        for (_, cell) in field.cells() {
            if cell.path.first().map(String::as_str) != Some("feature") {
                continue;
            }
            if let Some(existing) = cells.insert(cell.path.clone(), cell)
                && existing.label != cell.label
            {
                return Err(format!(
                    "feature projection: conflicting cells at `{:?}`",
                    cell.path
                ));
            }
        }
        let scalar = |name: &str| -> Option<&str> {
            cells
                .get(&vec!["feature".to_string(), name.to_string()])
                .map(|cell| cell.label.as_str())
        };
        let required = |name: &str| -> Result<&str, String> {
            scalar(name).ok_or_else(|| format!("feature projection: missing `{name}`"))
        };
        let status = match required("status")? {
            "defined" => FeatureStatus::Defined,
            "ambiguous" => FeatureStatus::Ambiguous,
            "missing" => FeatureStatus::Missing,
            other => return Err(format!("feature projection: unknown status `{other}`")),
        };
        let line = required("span/line")?
            .parse::<usize>()
            .map_err(|_| "feature projection: invalid span line".to_string())?;
        let list = |name: &str| -> Result<Vec<String>, String> {
            let mut items: BTreeMap<usize, String> = BTreeMap::new();
            for (path, cell) in &cells {
                if path.len() == 3 && path[0] == "feature" && path[1] == name {
                    let index = path[2]
                        .parse::<usize>()
                        .map_err(|_| format!("feature projection: invalid `{name}` index"))?;
                    items.insert(index, cell.label.clone());
                }
            }
            let mut out = Vec::new();
            for index in 0..items.len() {
                out.push(
                    items
                        .get(&index)
                        .cloned()
                        .ok_or_else(|| format!("feature projection: gap in `{name}`"))?,
                );
            }
            Ok(out)
        };
        let optional = |name: &str| scalar(name).map(str::to_string);
        Ok(FeatureSpec {
            id: required("id")?.to_string(),
            claim: required("claim")?.to_string(),
            span: Citation::new(required("span/source")?, line, required("span/sentence")?),
            inputs: list("inputs")?,
            outputs: list("outputs")?,
            acceptance: list("acceptance")?,
            status,
            reason: optional("reason"),
            storage: optional("storage"),
            commands: list("commands")?,
            surface: optional("surface"),
            graphics: optional("graphics"),
            level: optional("level"),
            definitions: list("definitions")?,
            rules: list("rules")?,
            assets: optional("assets"),
        })
    }
}

/// Parse explicit feature blocks from a document or prompt.
///
/// The accepted block is deliberately small:
///
/// ```text
/// Feature: score
/// Inputs: a pellet is eaten
/// Outputs: the score drops by one
/// Acceptance: eating a pellet changes the score
/// ```
///
/// Fields may also be separated by `;` on one line. Markdown heading prefixes
/// and list bullets are ignored. A document with no feature block is one
/// `Missing` row, not an empty success.
pub fn parse_document(source: &str, text: &str) -> Vec<FeatureSpec> {
    let mut rows = Vec::new();
    let mut current: Option<Builder> = None;
    let mut section: Option<&'static str> = None;
    let mut section_body_seen = false;
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = if field_count(raw) > 1 {
            raw.split(';').collect()
        } else {
            vec![raw]
        };
        let mut inline = false;
        for part in parts {
            if let Some(claim) = field(part, "feature:") {
                if let Some(builder) = current.take() {
                    rows.push(builder.finish(source));
                }
                current = Some(Builder {
                    line,
                    claim: claim.to_string(),
                    inputs: Vec::new(),
                    outputs: Vec::new(),
                    acceptance: Vec::new(),
                    storage: None,
                    commands: Vec::new(),
                    surface: None,
                    graphics: None,
                    level: None,
                    definitions: Vec::new(),
                    rules: Vec::new(),
                    assets: None,
                });
                section = None;
                section_body_seen = false;
                inline = true;
            } else if let Some(value) = field(part, "inputs:") {
                inline = true;
                if value.trim().is_empty() {
                    section = Some("inputs");
                    section_body_seen = false;
                } else if let Some(builder) = current.as_mut() {
                    builder.inputs.extend(split_items(value));
                }
            } else if let Some(value) = field(part, "outputs:") {
                inline = true;
                if value.trim().is_empty() {
                    section = Some("outputs");
                    section_body_seen = false;
                } else if let Some(builder) = current.as_mut() {
                    builder.outputs.extend(split_items(value));
                }
            } else if let Some(value) = field(part, "acceptance:") {
                inline = true;
                if value.trim().is_empty() {
                    section = Some("acceptance");
                    section_body_seen = false;
                } else if let Some(builder) = current.as_mut() {
                    builder.acceptance.extend(split_items(value));
                }
            } else if let Some(value) = field(part, "storage:") {
                inline = true;
                if value.trim().is_empty() {
                    section = Some("storage");
                    section_body_seen = false;
                } else if let Some(builder) = current.as_mut() {
                    builder.storage = Some(value.trim().to_string());
                }
            } else if let Some(value) = field(part, "commands:") {
                inline = true;
                if value.trim().is_empty() {
                    section = Some("commands");
                    section_body_seen = false;
                } else if let Some(builder) = current.as_mut() {
                    builder.commands.extend(split_commands(value));
                }
            } else if let Some(value) = field(part, "surface:") {
                inline = true;
                if value.trim().is_empty() {
                    section = Some("surface");
                    section_body_seen = false;
                } else if let Some(builder) = current.as_mut() {
                    builder.surface = Some(value.trim().to_string());
                }
            } else if let Some(value) = field(part, "graphics:") {
                inline = true;
                if value.trim().is_empty() {
                    section = Some("graphics");
                    section_body_seen = false;
                } else if let Some(builder) = current.as_mut() {
                    builder.graphics = Some(value.trim().to_string());
                }
            } else if let Some(value) = field(part, "assets:") {
                inline = true;
                if value.trim().is_empty() {
                    section = Some("assets");
                    section_body_seen = false;
                } else if let Some(builder) = current.as_mut() {
                    builder.assets = Some(value.trim().to_string());
                }
            } else if let Some(value) = field(part, "definition:") {
                inline = true;
                if let Some(builder) = current.as_mut() {
                    builder.definitions.push(value.trim().to_string());
                }
            } else if let Some(value) = field(part, "rule:") {
                inline = true;
                if let Some(builder) = current.as_mut() {
                    builder.rules.extend(split_rules(value));
                }
            } else if let Some(value) = field(part, "rules:") {
                inline = true;
                if let Some(builder) = current.as_mut() {
                    builder.rules.extend(split_rules(value));
                }
            } else if let Some(value) = field(part, "level:") {
                inline = true;
                if let Some(builder) = current.as_mut() {
                    builder.level = Some(value.trim().to_string());
                }
            }
        }
        if inline {
            continue;
        }
        // Markdown heading sections: `## Inputs` followed by prose lines, or
        // `## Feature` with the actionable claim below it.
        if let Some(label) = markdown_heading(raw) {
            let normalized = label.trim_end_matches(':').trim().to_ascii_lowercase();
            section = match normalized.as_str() {
                "feature" => {
                    if current.is_none() {
                        current = Some(Builder {
                            line,
                            claim: String::new(),
                            inputs: Vec::new(),
                            outputs: Vec::new(),
                            acceptance: Vec::new(),
                            storage: None,
                            commands: Vec::new(),
                            surface: None,
                            graphics: None,
                            level: None,
                            definitions: Vec::new(),
                            rules: Vec::new(),
                            assets: None,
                        });
                    }
                    Some("feature")
                }
                "inputs" => Some("inputs"),
                "outputs" => Some("outputs"),
                "acceptance" => Some("acceptance"),
                "storage" => Some("storage"),
                "commands" => Some("commands"),
                "surface" => Some("surface"),
                "graphics" => Some("graphics"),
                "level" => Some("level"),
                "definition" | "definitions" => Some("definition"),
                "rule" | "rules" => Some("rules"),
                "assets" => Some("assets"),
                _ => None,
            };
            section_body_seen = false;
            continue;
        }
        if let Some(builder) = current.as_mut()
            && let Some(kind) = section
        {
            match kind {
                "feature" => {
                    if builder.claim.is_empty()
                        || (!section_body_seen
                            && builder.inputs.is_empty()
                            && builder.outputs.is_empty()
                            && builder.acceptance.is_empty())
                    {
                        builder.claim = trimmed.to_string();
                    } else {
                        builder.claim.push(' ');
                        builder.claim.push_str(trimmed);
                    }
                    section_body_seen = true;
                }
                "inputs" => builder.inputs.extend(split_items(trimmed)),
                "outputs" => builder.outputs.extend(split_items(trimmed)),
                "acceptance" => builder.acceptance.extend(split_items(trimmed)),
                "storage" => builder.storage = Some(trimmed.to_string()),
                "commands" => builder.commands.extend(split_commands(trimmed)),
                "surface" => builder.surface = Some(trimmed.to_string()),
                "graphics" => builder.graphics = Some(trimmed.to_string()),
                "level" => builder.level = Some(trimmed.to_string()),
                "definition" => builder.definitions.push(trimmed.to_string()),
                "rules" => builder.rules.extend(split_rules(trimmed)),
                "assets" => builder.assets = Some(trimmed.to_string()),
                _ => {}
            }
        }
    }
    if let Some(builder) = current {
        rows.push(builder.finish(source));
    }
    if rows.is_empty() {
        rows.push(FeatureSpec::missing(
            source,
            1,
            "no explicit `Feature:` block",
        ));
    }
    rows
}

fn markdown_heading(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let body = trimmed[hashes..].trim();
    (!body.is_empty()).then_some(body)
}

/// Parse feature blocks after applying admitted learned rewrite laws from
/// `law_field`. Unmatched rules leave the source unchanged; the caller owns the
/// counterfactual admission check.
pub fn parse_document_with_learned(
    source: &str,
    text: &str,
    law_field: &Field,
) -> Vec<FeatureSpec> {
    let rewritten = apply_learned_rewrites(text, law_field).unwrap_or_else(|| text.to_string());
    parse_document(source, &rewritten)
}

/// Parse a prompt after applying admitted learned rewrite laws.
pub fn parse_prompt_with_learned(prompt: &str, law_field: &Field) -> FeatureSpec {
    let rewritten = apply_learned_rewrites(prompt, law_field).unwrap_or_else(|| prompt.to_string());
    parse_prompt(&rewritten)
}

/// Parse a prompt. A prompt without an explicit block is a claimed feature
/// with missing fields: it is `Ambiguous`, never silently defined.
pub fn parse_prompt(prompt: &str) -> FeatureSpec {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return FeatureSpec::missing("<prompt>", 1, "empty feature prompt");
    }
    let rows = parse_document("<prompt>", prompt);
    if rows.iter().any(|row| row.status != FeatureStatus::Missing) {
        return rows.into_iter().next().expect("non-empty");
    }
    let claim = prompt.lines().next().unwrap_or(prompt).trim().to_string();
    FeatureSpec::ambiguous(
        "<prompt>",
        1,
        &claim,
        "prompt does not state feature, inputs, outputs, and acceptance",
    )
}

fn feature_id(source: &str, line: usize, claim: &str) -> String {
    format!(
        "{:016x}",
        rheo_effect::document_hash(&format!("{source}:{line}:{claim}"))
    )
}

struct Builder {
    line: usize,
    claim: String,
    inputs: Vec<String>,
    outputs: Vec<String>,
    acceptance: Vec<String>,
    storage: Option<String>,
    commands: Vec<String>,
    surface: Option<String>,
    graphics: Option<String>,
    level: Option<String>,
    definitions: Vec<String>,
    rules: Vec<String>,
    assets: Option<String>,
}

impl Builder {
    fn finish(self, source: &str) -> FeatureSpec {
        if self.claim.trim().is_empty() {
            return FeatureSpec::missing(source, self.line, "the feature claim is empty");
        }
        let mut missing = Vec::new();
        if self.inputs.is_empty() {
            missing.push("inputs");
        }
        if self.outputs.is_empty() {
            missing.push("outputs");
        }
        if self.acceptance.is_empty() {
            missing.push("acceptance");
        }
        if !missing.is_empty() {
            let mut row = FeatureSpec::ambiguous(
                source,
                self.line,
                &self.claim,
                &format!("missing {}", missing.join(", ")),
            );
            // Keep the fields the document did state; an ambiguous row is a
            // review item, not a reason to throw away its evidence.
            row.inputs = self.inputs;
            row.outputs = self.outputs;
            row.acceptance = self.acceptance;
            row.storage = self.storage;
            row.commands = self.commands;
            row.surface = self.surface;
            row.graphics = self.graphics;
            row.level = self.level;
            row.definitions = self.definitions;
            row.rules = self.rules;
            row.assets = self.assets;
            return row;
        }
        let mut row = FeatureSpec::defined(
            source,
            self.line,
            &self.claim,
            self.inputs,
            self.outputs,
            self.acceptance,
        );
        row.storage = self.storage;
        row.commands = self.commands;
        row.surface = self.surface;
        row.graphics = self.graphics;
        row.level = self.level;
        row.definitions = self.definitions;
        row.rules = self.rules;
        row.assets = self.assets;
        row
    }
}

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let line = line.trim_start_matches(|ch: char| ch == '#' || ch.is_whitespace());
    let line = line.trim_start_matches(['-', '*']).trim_start();
    let lower = line.to_ascii_lowercase();
    if !lower.starts_with(key) {
        return None;
    }
    Some(line[key.len()..].trim())
}

fn field_count(line: &str) -> usize {
    let lower = line.to_ascii_lowercase();
    [
        "feature:",
        "inputs:",
        "outputs:",
        "acceptance:",
        "storage:",
        "commands:",
        "surface:",
        "graphics:",
        "level:",
    ]
    .iter()
    .filter(|key| lower.contains(*key))
    .count()
}

fn split_items(value: &str) -> Vec<String> {
    value
        .split(';')
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

fn split_rules(value: &str) -> Vec<String> {
    value
        .split([',', ';'])
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

fn split_commands(value: &str) -> Vec<String> {
    value
        .split([',', ';'])
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_heading_sections_define_a_feature() {
        let text = "# Feature: Product Helper\n\n## Feature\nAdd `product` to `src/lib.rs` returning the product of a slice.\n\n## Inputs\nA slice of integers.\n\n## Outputs\n`product(values: &[i64]) -> i64`.\n\n## Acceptance\n`product(&[2, 3, 4])` returns 24 and the crate suite passes.\n";
        let rows = parse_document("features.md", text);
        assert_eq!(rows.len(), 1, "{rows:?}");
        let row = &rows[0];
        assert_eq!(row.status, FeatureStatus::Defined, "{row:?}");
        assert!(row.claim.contains("`product`"), "{row:?}");
        assert_eq!(row.inputs, ["A slice of integers."]);
        assert_eq!(row.outputs, ["`product(values: &[i64]) -> i64`."]);
        assert!(row.acceptance[0].contains("returns 24"), "{row:?}");
    }

    #[test]
    fn a_graphics_field_is_parsed_as_explicit_presentation() {
        let rows = parse_document(
            "doc.md",
            "Feature: a 20x20 maze with ghosts\nInputs: arrows\nOutputs: a game\nAcceptance: it runs\nGraphics: vector-svg; adversary=ghost\n",
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, FeatureStatus::Defined);
        assert_eq!(
            rows[0].graphics.as_deref(),
            Some("vector-svg; adversary=ghost")
        );
    }

    #[test]
    fn a_level_field_is_parsed_as_explicit_layout() {
        let rows = parse_document(
            "doc.md",
            "Feature: a 6x4 maze with ghosts\nInputs: arrows\nOutputs: a game\nAcceptance: it runs\nLevel: ######|#@...#|#.#.E#|######\n",
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, FeatureStatus::Defined);
        assert_eq!(
            rows[0].level.as_deref(),
            Some("######|#@...#|#.#.E#|######")
        );
    }

    #[test]
    fn a_complete_block_is_defined_and_cited() {
        let text = "\
## Feature: score
Inputs: a pellet is eaten
Outputs: score drops by one
Acceptance: eating a pellet changes the score
";
        let rows = parse_document("docs/pacman.md", text);
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.status, FeatureStatus::Defined);
        assert_eq!(row.claim, "score");
        assert_eq!(row.span.file.display().to_string(), "docs/pacman.md");
        assert_eq!(row.span.line, 1);
        assert_eq!(row.inputs, ["a pellet is eaten"]);
        assert_eq!(row.outputs, ["score drops by one"]);
        assert_eq!(row.acceptance, ["eating a pellet changes the score"]);
        assert!(row.is_defined());
        assert!(row.reason.is_none());
    }

    #[test]
    fn a_block_missing_a_field_is_ambiguous_not_defined() {
        let text = "Feature: score\nInputs: pellet\nOutputs: points\n";
        let row = &parse_document("doc.md", text)[0];
        assert_eq!(row.status, FeatureStatus::Ambiguous);
        assert_eq!(row.reason.as_deref(), Some("missing acceptance"));
        assert_eq!(row.inputs, ["pellet"]);
        assert_eq!(row.outputs, ["points"]);
        assert!(!row.is_defined());
    }

    #[test]
    fn a_document_without_a_feature_is_missing() {
        let row = &parse_document("doc.md", "# A game\nIt has a score.\n")[0];
        assert_eq!(row.status, FeatureStatus::Missing);
        assert_eq!(row.claim, "");
        assert!(
            row.reason
                .as_deref()
                .is_some_and(|reason| reason.contains("Feature:"))
        );
    }

    #[test]
    fn multiple_blocks_keep_distinct_ids_and_lines() {
        let text = "Feature: score\nInputs: pellet\nOutputs: point\nAcceptance: score changes\n\nFeature: ghosts\nInputs: tick\nOutputs: ghost moves\nAcceptance: a ghost moves\n";
        let rows = parse_document("doc.md", text);
        assert_eq!(rows.len(), 2);
        assert_ne!(rows[0].id, rows[1].id);
        assert_eq!(rows[0].span.line, 1);
        assert_eq!(rows[1].span.line, 6);
        assert!(rows.iter().all(FeatureSpec::is_defined));
    }

    #[test]
    fn a_one_line_prompt_can_be_fully_defined() {
        let row = parse_prompt(
            "Feature: score; inputs: pellet; outputs: points; acceptance: the score changes",
        );
        assert_eq!(row.status, FeatureStatus::Defined);
        assert_eq!(row.span.file.display().to_string(), "<prompt>");
        assert_eq!(row.inputs, ["pellet"]);
        assert_eq!(row.outputs, ["points"]);
        assert_eq!(row.acceptance, ["the score changes"]);
    }

    #[test]
    fn an_unstructured_prompt_is_ambiguous() {
        let row = parse_prompt("add a score counter");
        assert_eq!(row.status, FeatureStatus::Ambiguous);
        assert_eq!(row.claim, "add a score counter");
        assert!(
            row.reason
                .as_deref()
                .is_some_and(|reason| reason.contains("does not state"))
        );
    }

    #[test]
    fn learned_label_rewrite_changes_feature_spec_and_generation_retracts() {
        use rheo_reason::field::Field;
        use rheo_reason::local_frame::LearnedRewrite;
        let source = "docs/feature.md";
        let text = "Requirement: a 20x20 maze with ghosts, pellets, score, and arrows\nInputs: a grid\nOutputs: a game\nAcceptance: the suite passes\n";
        let base = parse_document_with_learned(source, text, &Field::new());
        assert_eq!(base[0].status, FeatureStatus::Missing);
        let rule = LearnedRewrite::new(
            "learned:rewrite:requirement_label",
            &["requirement:"],
            "feature:",
            "requirement: -> feature:",
            rheo_reason::field::CellSpan::new(source, 1),
            "falsified if requirement is not a feature block",
        );
        let mut laws = Field::new();
        let projection = |field: &Field| {
            parse_document_with_learned(source, text, field)
                .iter()
                .map(|row| format!("{}:{}:{}", row.status.label(), row.claim, row.id))
                .collect::<Vec<_>>()
                .join("|")
        };
        let admission = laws.propose_law(rule.cell(), projection);
        assert!(admission.admitted && admission.receipt.causal);
        let rows = parse_document_with_learned(source, text, &laws);
        assert_eq!(rows[0].status, FeatureStatus::Defined);
        let generation = crate::generator::generate_feature(&rows[0]);
        assert!(generation.ready(), "{generation:?}");
        assert!(!generation.changes.is_empty());
        let unused = LearnedRewrite::new(
            "learned:rewrite:result_label",
            &["result:"],
            "outputs:",
            "result: -> outputs:",
            rheo_reason::field::CellSpan::new(source, 1),
            "unused label",
        );
        let before = laws.digest();
        let advisory = laws.propose_law(unused.cell(), projection);
        assert!(!advisory.admitted && !advisory.receipt.causal);
        assert_eq!(laws.digest(), before);
        assert!(laws.retract_law("learned:rewrite:requirement_label", "falsified") >= 1);
        let after = parse_document_with_learned(source, text, &laws);
        assert_eq!(after[0].status, FeatureStatus::Missing);
    }

    #[test]
    fn feature_spec_round_trips_through_field_and_refuses_after_retraction() {
        let feature = FeatureSpec {
            id: "feature-1".to_string(),
            claim: "a small key-value store".to_string(),
            span: Citation::new("docs/feature.md", 3, "a small key-value store"),
            inputs: vec!["key".to_string(), "value".to_string()],
            outputs: vec!["value".to_string()],
            acceptance: vec!["write then read returns the value".to_string()],
            status: FeatureStatus::Defined,
            reason: Some("explicit".to_string()),
            storage: Some("sqlite".to_string()),
            commands: vec!["write".to_string(), "read".to_string()],
            surface: Some("cli".to_string()),
            graphics: Some("ascii".to_string()),
            level: Some("@ actor".to_string()),
            definitions: vec!["key: a string".to_string()],
            rules: vec!["write stores the value".to_string()],
            assets: Some("assets/level.txt".to_string()),
        };
        let mut field = Field::new();
        feature.project_into(&mut field);
        let replayed =
            FeatureSpec::from_field(&Field::replay(field.events())).expect("feature replay");
        assert_eq!(replayed, feature);
        let claim_key = field
            .cells()
            .find(|(_, cell)| cell.path == ["feature", "claim"])
            .map(|(key, _)| key.clone())
            .expect("claim cell");
        let mut retracted = field;
        assert!(retracted.retract(&claim_key, "claim withdrawn"));
        assert!(FeatureSpec::from_field(&retracted).is_err());
    }

    #[test]
    fn the_id_is_stable_and_claim_sensitive() {
        let one = parse_document(
            "doc.md",
            "Feature: score\nInputs: p\nOutputs: q\nAcceptance: r\n",
        )[0]
        .id
        .clone();
        let same = parse_document(
            "doc.md",
            "Feature: score\nInputs: p\nOutputs: q\nAcceptance: r\n",
        )[0]
        .id
        .clone();
        let changed = parse_document(
            "doc.md",
            "Feature: points\nInputs: p\nOutputs: q\nAcceptance: r\n",
        )[0]
        .id
        .clone();
        assert_eq!(one, same);
        assert_ne!(one, changed);
    }
}
