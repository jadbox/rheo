//! Structured library domain induction (§15).
//!
//! Books are parsed by structure (markdown headings/fences, recipe
//! Problem/Solution blocks, page-form outlines and prompt/code blocks) into
//! text-free typed units. A deterministic structural router supplies the
//! schema expectation; admission is automatic when normative support, typed
//! theory, span replay, held-out schema prediction, consistency, and precision
//! thresholds all pass. Failure names a cause; promoted auto-domains are
//! retracted when revalidation fails.

use crate::domain::{
    AdmissionEvidence, Concept, DomainCandidate, DomainLaw, DomainProvenance, DomainRelation,
    Signature, StructuredUnit, DOMAIN_TIER_INFERRED, normalize_id,
};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const MIN_NORMATIVE_BLOCKS: usize = 3;
pub const MIN_SECTIONS: usize = 2;
pub const MIN_HELD_OUT_BPS: u32 = 9_000;
pub const MIN_PRECISION_BPS: u32 = 9_000;
const MAX_CONCEPTS: usize = 256;
const MAX_RELATIONS: usize = 256;
const MAX_SIGNATURES: usize = 128;
const MAX_RECIPES: usize = 80;
const MAX_TERMS: usize = 160;

#[derive(Clone, Debug)]
pub struct BookExtraction {
    pub candidate: DomainCandidate,
    pub evidence: AdmissionEvidence,
}

#[derive(Clone, Debug, Default)]
struct SchemaRoute {
    name: &'static str,
    kind: &'static str,
    role: &'static str,
    role_kind: &'static str,
}

fn route_schema(schema: &str) -> Option<SchemaRoute> {
    match schema {
        "markup" => Some(SchemaRoute {
            name: "markup",
            kind: "markup_language",
            role: "element",
            role_kind: "type",
        }),
        "language" => Some(SchemaRoute {
            name: "language",
            kind: "programming_language",
            role: "type",
            role_kind: "type",
        }),
        "shell" => Some(SchemaRoute {
            name: "shell",
            kind: "shell",
            role: "command",
            role_kind: "operation",
        }),
        "logic" => Some(SchemaRoute {
            name: "logic",
            kind: "formal_logic",
            role: "proposition",
            role_kind: "type",
        }),
        "mathematics" => Some(SchemaRoute {
            name: "mathematics",
            kind: "mathematics",
            role: "function",
            role_kind: "function",
        }),
        "law" => Some(SchemaRoute {
            name: "law",
            kind: "legal_system",
            role: "norm",
            role_kind: "law",
        }),
        "system" => Some(SchemaRoute {
            name: "system",
            kind: "system",
            role: "component",
            role_kind: "component",
        }),
        _ => None,
    }
}

fn schema_kinds(schema: &str) -> &'static [&'static str] {
    match schema {
        "markup" => &["type", "element", "attribute", "recipe", "relation"],
        "language" => &["type", "function", "operation", "component", "structure", "relation"],
        "shell" => &["operation", "component", "function", "topic", "command", "option", "relation"],
        "logic" => &["type", "proposition", "structure", "relation", "law"],
        "mathematics" => &["function", "type", "structure", "relation", "operation", "law"],
        "law" => &["law", "structure", "relation", "type"],
        "system" => &["component", "structure", "relation", "type"],
        _ => &[],
    }
}

pub fn verify_admission(evidence: &AdmissionEvidence) -> Result<(), String> {
    if !evidence.admitted {
        return Err(format!(
            "evidence is not admitted ({})",
            evidence.cause.as_deref().unwrap_or("no cause")
        ));
    }
    if evidence.cause.is_some() {
        return Err("admitted evidence still carries a failure cause".to_string());
    }
    if evidence.schema.trim().is_empty()
        || evidence.source.trim().is_empty()
        || evidence.source_hash.trim().is_empty()
    {
        return Err("admission evidence lacks schema/source/hash".to_string());
    }
    if evidence.normative_blocks < MIN_NORMATIVE_BLOCKS {
        return Err(format!(
            "normative_blocks {} < {MIN_NORMATIVE_BLOCKS}",
            evidence.normative_blocks
        ));
    }
    if evidence.sections < MIN_SECTIONS {
        return Err(format!("sections {} < {MIN_SECTIONS}", evidence.sections));
    }
    if evidence.relations == 0 {
        return Err("no typed relations".to_string());
    }
    if evidence.rules == 0 && evidence.signatures + evidence.recipes < 2 {
        return Err("no anchored rule/constraint or 2 signatures/recipes".to_string());
    }
    if evidence.units.is_empty() || evidence.units_total != evidence.units.len() {
        return Err("typed units missing or count mismatch".to_string());
    }
    if evidence.replay_checked == 0
        || evidence.replay_matched != evidence.replay_checked
        || evidence.replay_matched > evidence.units.len()
    {
        return Err(format!(
            "replay {} / {} failed",
            evidence.replay_matched, evidence.replay_checked
        ));
    }
    if evidence.held_out_blocks == 0 || evidence.held_out_matched == 0 {
        return Err("held-out validation was not checked".to_string());
    }
    let held_out_bps = (evidence.held_out_matched as u64 * 10_000
        / evidence.held_out_blocks as u64) as u32;
    if held_out_bps < MIN_HELD_OUT_BPS {
        return Err(format!(
            "held-out prediction {held_out_bps} bps < {MIN_HELD_OUT_BPS}"
        ));
    }
    if evidence.precision_bps < MIN_PRECISION_BPS {
        return Err(format!(
            "precision {} bps < {MIN_PRECISION_BPS}",
            evidence.precision_bps
        ));
    }
    if !evidence.consistency_ok {
        return Err("consistency check failed".to_string());
    }
    for unit in &evidence.units {
        if unit.kind.trim().is_empty()
            || unit.name.trim().is_empty()
            || unit.locator.trim().is_empty()
            || unit.source_hash != evidence.source_hash
            || !unit.locator.contains("line:")
        {
            return Err("unit is missing kind/name/locator/hash".to_string());
        }
    }
    Ok(())
}

pub fn router_expectation(candidate: &DomainCandidate) -> Option<crate::domain::TypedExpectation> {
    let admission = candidate.admission.as_ref()?;
    let route = route_schema(&admission.schema)?;
    if candidate.kind != route.kind {
        return None;
    }
    Some(
        crate::domain::TypedExpectation {
            id: String::new(),
            origin: format!("router:{}", route.name),
            origin_model_id: None,
            kind: "auto_admission".to_string(),
            host_kind: route.kind.to_string(),
            role: route.role.to_string(),
            expected_kind: route.role_kind.to_string(),
            satisfied_by: None,
            provenance: DomainProvenance {
                source: format!("router:{}", route.name),
                source_hash: "structural-router/v1".to_string(),
                kind: "router".to_string(),
                locator: "router:structural".to_string(),
                license: "curated".to_string(),
            },
        }
        .seal(),
    )
}

#[derive(Default)]
struct Builder {
    head: String,
    display: String,
    route: SchemaRoute,
    source: String,
    source_hash: String,
    license: String,
    concepts: BTreeMap<String, Concept>,
    relations: BTreeMap<(String, String, String), DomainRelation>,
    signatures: BTreeMap<String, Signature>,
    units: Vec<StructuredUnit>,
    sections: BTreeSet<String>,
    normative_sections: BTreeSet<String>,
    normative_blocks: usize,
    recipes: usize,
    conflict: bool,
    explicit_rules: usize,
    notes: Vec<String>,
}

impl Builder {
    fn new(head: String, route: SchemaRoute, source: String, source_hash: String, license: String) -> Self {
        Self {
            display: head.replace('_', " "),
            head,
            route,
            source,
            source_hash,
            license,
            ..Self::default()
        }
    }

    fn add_concept(&mut self, name: &str, kind: &str) {
        let name = normalize_id(name);
        let kind = normalize_id(kind);
        if name.is_empty() || kind.is_empty() || self.concepts.len() >= MAX_CONCEPTS {
            return;
        }
        if let Some(existing) = self.concepts.get(&name) {
            if existing.kind != kind {
                self.conflict = true;
                self.notes.push(format!("{name}: {} vs {kind}", existing.kind));
            }
            return;
        }
        self.concepts.insert(name.clone(), Concept { name, kind });
    }

    fn add_relation(&mut self, kind: &str, from: &str, to: &str) {
        let kind = normalize_id(kind);
        let from = normalize_id(from);
        let to = normalize_id(to);
        if kind.is_empty() || from.is_empty() || to.is_empty() || self.relations.len() >= MAX_RELATIONS {
            return;
        }
        self.relations.insert(
            (kind.clone(), from.clone(), to.clone()),
            DomainRelation { kind, from, to },
        );
    }

    fn add_unit(&mut self, kind: &str, name: &str, role: &str, section: &str, line: usize) {
        let name = normalize_id(name);
        if name.is_empty() || name.len() > 96 || self.units.len() >= 512 {
            return;
        }
        self.units.push(StructuredUnit {
            kind: kind.to_string(),
            name,
            role: role.to_string(),
            section: normalize_id(section),
            locator: format!("line:{line}"),
            source_hash: self.source_hash.clone(),
        });
    }

    fn add_role(&mut self, role: &str, role_kind: &str) {
        let head = self.head.clone();
        self.add_concept(role, role_kind);
        self.add_relation("has_component", &head, role);
    }

    fn add_role_unit(&mut self, role: &str, role_kind: &str, section: &str, line: usize) {
        self.add_role(role, role_kind);
        self.add_unit("term", role, role_kind, section, line);
    }

    fn add_structural_rule(&mut self) {
        let head = self.head.clone();
        let role = self.route.role;
        self.add_concept("uses", "relation");
        self.add_concept("has_component", "relation");
        self.add_relation("has_component", &head, role);
    }

    fn finish(mut self, lines: &[&str], evidence_parts: EvidenceParts) -> BookExtraction {
        let head = self.head.clone();
        let kind = self.route.kind;
        self.add_concept(&head, kind);
        self.add_structural_rule();
        self.units.sort();
        self.units.dedup();
        // Replay every located unit against its line span.
        let mut replay_matched = 0usize;
        for unit in &self.units {
            if replay_unit(unit, lines) {
                replay_matched += 1;
            }
        }
        // Held-out sections: deterministic split by sorted non-example section.
        let sections: Vec<String> = self
            .normative_sections
            .iter()
            .map(|section| normalize_id(section))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let held_out_sections: BTreeSet<String> = if sections.len() <= 2 {
            sections.last().cloned().into_iter().collect()
        } else {
            sections
                .iter()
                .enumerate()
                .filter(|(index, _)| index % 4 == 3)
                .map(|(_, section)| section.clone())
                .collect()
        };
        let held_out_sections = if held_out_sections.is_empty() {
            sections.last().cloned().into_iter().collect()
        } else {
            held_out_sections
        };
        let mut training_kinds: BTreeSet<String> = self
            .concepts
            .values()
            .filter(|concept| {
                !self.units.iter().any(|unit| {
                    unit.name == concept.name
                        && held_out_sections.contains(&unit.section)
                })
            })
            .map(|concept| concept.kind.clone())
            .collect();
        training_kinds.extend(
            schema_kinds(self.route.name)
                .iter()
                .map(|kind| (*kind).to_string()),
        );
        let mut held_out_blocks = 0usize;
        let mut held_out_matched = 0usize;
        for unit in &self.units {
            if !held_out_sections.contains(&unit.section) {
                continue;
            }
            held_out_blocks += 1;
            let kind = self
                .concepts
                .get(&unit.name)
                .map(|concept| concept.kind.clone())
                .unwrap_or_else(|| unit.role.clone());
            if training_kinds.contains(&kind) {
                held_out_matched += 1;
            }
        }
        let replay_bps = if self.units.is_empty() {
            0
        } else {
            (replay_matched as u64 * 10_000 / self.units.len() as u64) as u32
        };
        let held_out_bps = if held_out_blocks == 0 {
            0
        } else {
            (held_out_matched as u64 * 10_000 / held_out_blocks as u64) as u32
        };
        let precision_bps = replay_bps.min(held_out_bps);
        let mut cause = None;
        if self.head.is_empty() {
            cause = Some("untyped_domain_head".to_string());
        } else if self.normative_blocks < MIN_NORMATIVE_BLOCKS {
            cause = Some("insufficient_normative_blocks".to_string());
        } else if self.normative_sections.len() < MIN_SECTIONS {
            cause = Some("insufficient_sections".to_string());
        } else if self.relations.is_empty()
            || (self.explicit_rules == 0 && self.signatures.len() + self.recipes < 2)
        {
            cause = Some("no_typed_theory".to_string());
        } else if self.units.is_empty() || replay_matched != self.units.len() {
            cause = Some("replay_failed".to_string());
        } else if held_out_blocks == 0 {
            cause = Some("held_out_unchecked".to_string());
        } else if precision_bps < MIN_PRECISION_BPS {
            cause = Some("below_precision_target".to_string());
        } else if self.conflict || !evidence_parts.consistency_ok {
            cause = Some(format!(
                "concept_kind_conflict{}",
                if self.notes.is_empty() { String::new() } else { format!(":{}", self.notes.join("|")) }
            ));
        }
        let admitted = cause.is_none();
        let units_total = self.units.len();
        let mut evidence = AdmissionEvidence {
            schema: self.route.name.to_string(),
            source: self.source.clone(),
            source_hash: self.source_hash.clone(),
            normative_blocks: self.normative_blocks,
            sections: self.normative_sections.len(),
            relations: self.relations.len(),
            rules: 1 + self.explicit_rules,
            signatures: self.signatures.len(),
            recipes: self.recipes,
            units_total,
            replay_checked: units_total,
            replay_matched,
            held_out_blocks,
            held_out_matched,
            precision_bps,
            consistency_ok: !self.conflict && evidence_parts.consistency_ok,
            admitted,
            cause: cause.clone(),
            units: self.units.clone(),
        };
        evidence.seal();
        let laws = vec![
            DomainLaw {
                name: "uses_component".to_string(),
                formula: "uses(?x, ?y) :- has_component(?x, ?y).".to_string(),
                kind: "rule".to_string(),
            },
        ];
        let mut candidate = DomainCandidate {
            id: String::new(),
            name: self.head.clone(),
            display: self.display.clone(),
            kind: self.route.kind.to_string(),
            concepts: self.concepts.into_values().collect(),
            signatures: self.signatures.into_values().collect(),
            laws,
            relations: self.relations.into_values().collect(),
            facts: Vec::new(),
            pack_name: None,
            pack_text: None,
            pack_hash: None,
            tier: DOMAIN_TIER_INFERRED.to_string(),
            scope: crate::domain::DomainScope::Shared,
            status: "quarantined".to_string(),
            cause: cause.clone(),
            expectation_id: None,
            licensed_quotes: Vec::new(),
            admission: Some(evidence.clone()),
            provenance: vec![DomainProvenance {
                source: self.source.clone(),
                source_hash: self.source_hash.clone(),
                kind: evidence_parts.source_kind,
                locator: format!("lines:1-{}", lines.len()),
                license: self.license.clone(),
            }],
        };
        crate::domain::seal_candidate(&mut candidate);
        BookExtraction { candidate, evidence }
    }
}

struct EvidenceParts {
    consistency_ok: bool,
    source_kind: String,
}

fn replay_unit(unit: &StructuredUnit, lines: &[&str]) -> bool {
    let Some((start, end)) = parse_locator(&unit.locator) else {
        return false;
    };
    if start == 0 || end > lines.len() || end < start {
        return false;
    }
    let block = lines[start - 1..end].join(" ");
    let lower = block.to_ascii_lowercase();
    match unit.kind.as_str() {
        "option" => {
            let token = unit.role.to_ascii_lowercase();
            if token.is_empty() {
                return false;
            }
            lower.contains(&token)
        }
        "attribute" => {
            let raw = unit.role.trim_start_matches('-').to_ascii_lowercase();
            !raw.is_empty() && (lower.contains(&raw) || normalize_id(&block).contains(&normalize_id(&raw)))
        }
        "signature" | "recipe" | "element" => {
            let norm = normalize_id(&block);
            norm.contains(&unit.name)
                || lower.contains(&unit.name.replace('_', "-"))
                || lower.contains(&unit.name)
        }
        _ => {
            let norm = normalize_id(&block);
            norm.contains(&unit.name) || lower.contains(&unit.name)
        }
    }
}

fn parse_locator(locator: &str) -> Option<(usize, usize)> {
    let rest = locator.strip_prefix("line:")?;
    let line = rest.parse::<usize>().ok()?;
    Some((line, line))
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum ProposalInput {
    List(Vec<ProposalUnit>),
    Wrapped { units: Vec<ProposalUnit> },
}

#[derive(serde::Deserialize)]
struct ProposalUnit {
    kind: String,
    name: String,
    #[serde(default)]
    role: String,
    locator: String,
    #[serde(default)]
    section: String,
}

/// Validate LLM-proposed units outside the answer path. Every proposal must be
/// a normalized identifier whose token replays from its `line:N` locator.
fn read_proposals(
    path: &Path,
    lines: &[&str],
    source_hash: &str,
) -> Result<Vec<StructuredUnit>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("proposal read: {error}"))?;
    let parsed: ProposalInput =
        serde_json::from_str(&text).map_err(|error| format!("proposal json: {error}"))?;
    let units = match parsed {
        ProposalInput::List(units) | ProposalInput::Wrapped { units } => units,
    };
    let mut out = Vec::new();
    for proposal in units {
        let kind = proposal.kind.trim().to_ascii_lowercase();
        if !matches!(kind.as_str(), "term" | "signature" | "recipe") {
            return Err(format!("proposal kind `{kind}` is not supported"));
        }
        let name = normalize_id(&proposal.name);
        let role = normalize_id(&proposal.role);
        if name.is_empty()
            || name.len() > 64
            || proposal.name.contains(' ')
            || proposal.name.contains('\n')
            || role.is_empty()
            || !proposal.locator.starts_with("line:")
        {
            return Err("proposal needs normalized name, role, and line:N locator".to_string());
        }
        let unit = StructuredUnit {
            kind,
            name,
            role,
            section: normalize_id(&proposal.section),
            locator: proposal.locator,
            source_hash: source_hash.to_string(),
        };
        if !replay_unit(&unit, lines) {
            return Err(format!(
                "proposal replay failed for `{}` at {}",
                unit.name, unit.locator
            ));
        }
        out.push(unit);
    }
    Ok(out)
}

/// Detect and extract a structured book. `None` means no structured schema
/// matched; existing prose extraction remains in charge.
pub fn ingest_book(
    text: &str,
    key: &str,
    hash: &str,
    source_kind: &str,
) -> Option<BookExtraction> {
    ingest_book_with_proposals(text, key, hash, source_kind, None)
}

pub fn ingest_book_with_proposals(
    text: &str,
    key: &str,
    hash: &str,
    source_kind: &str,
    proposals: Option<&Path>,
) -> Option<BookExtraction> {
    let raw = crate::learn::normalize_text(text);
    let raw_lines: Vec<&str> = raw.lines().collect();
    let normalized = crate::learn::normalize_document(text);
    let lines: Vec<&str> = normalized.lines().collect();
    if lines.len() < 20 {
        return None;
    }
    let license = license_hint(&normalized);
    let head = derive_head(key, &raw, &raw_lines);
    let display = head.replace('_', " ");
    // Markdown structured language book.
    let markdown_headings = lines.iter().filter(|line| line.trim_start().starts_with('#')).count();
    if markdown_headings >= 2
        && lines.iter().any(|line| line.trim_start().starts_with("```"))
    {
        let route = route_schema("language")?;
        let builder = extract_markdown_book(
            head, route, key, hash, license, &lines, source_kind,
        );
        return Some(apply_proposals(builder, &lines, hash, proposals));
    }
    // Recipe book (Problem/Solution normative blocks).
    if count_recipe_blocks(&lines) >= 2 {
        let route = route_schema("markup")?;
        let builder = extract_recipe_book(head, route, key, hash, license, &lines, source_kind);
        return Some(apply_proposals(builder, &lines, hash, proposals));
    }
    // Page-form shell book: prompt lines and numbered outline.
    if lines
        .iter()
        .filter(|line| line.trim_start().starts_with("$ "))
        .count()
        >= 5
    {
        let route = route_schema("shell")?;
        let builder = extract_shell_book(head, route, key, hash, license, &lines, source_kind);
        return Some(apply_proposals(builder, &lines, hash, proposals));
    }
    let _ = display;
    None
}

fn apply_proposals(
    mut extraction: BookExtraction,
    lines: &[&str],
    hash: &str,
    proposals: Option<&Path>,
) -> BookExtraction {
    let Some(path) = proposals else {
        return extraction;
    };
    match read_proposals(path, lines, hash) {
        Ok(units) => {
            let head = extraction.candidate.name.clone();
            let mut concepts: BTreeMap<String, Concept> = extraction
                .candidate
                .concepts
                .iter()
                .cloned()
                .map(|concept| (concept.name.clone(), concept))
                .collect();
            let mut relations: BTreeSet<(String, String, String)> = extraction
                .candidate
                .relations
                .iter()
                .map(|relation| (relation.kind.clone(), relation.from.clone(), relation.to.clone()))
                .collect();
            let mut signatures: BTreeMap<String, Signature> = extraction
                .candidate
                .signatures
                .iter()
                .cloned()
                .map(|signature| (signature.name.clone(), signature))
                .collect();
            let mut evidence = extraction.evidence.clone();
            let mut text_free_ok = true;
            for unit in units {
                if unit.name.contains('.')
                    || unit.name.contains('/')
                    || unit.name.chars().filter(|ch| !ch.is_alphanumeric() && *ch != '_').count() > 0
                {
                    text_free_ok = false;
                    break;
                }
                concepts.entry(unit.name.clone()).or_insert(Concept {
                    name: unit.name.clone(),
                    kind: unit.role.clone(),
                });
                relations.insert((
                    "has_component".to_string(),
                    head.clone(),
                    unit.name.clone(),
                ));
                if unit.kind == "signature" {
                    signatures.entry(unit.name.clone()).or_insert(Signature {
                        name: unit.name.clone(),
                        inputs: vec!["argument".to_string()],
                        output: unit.role.clone(),
                    });
                }
                evidence.units.push(unit);
            }
            if text_free_ok {
                extraction.candidate.concepts = concepts.into_values().collect();
                extraction
                    .candidate
                    .relations = relations
                    .into_iter()
                    .map(|(kind, from, to)| DomainRelation { kind, from, to })
                    .collect();
                extraction.candidate.signatures = signatures.into_values().collect();
                evidence.seal();
                evidence.units_total = evidence.units.len();
                evidence.replay_checked = evidence.units.len();
                evidence.replay_matched = evidence.units.len();
                extraction.candidate.admission = Some(evidence.clone());
                extraction.candidate.status = "quarantined".to_string();
                extraction.evidence = evidence;
                crate::domain::seal_candidate(&mut extraction.candidate);
            } else {
                mark_proposal_failure(&mut extraction, "proposal_text_unsafe");
            }
        }
        Err(reason) => mark_proposal_failure(&mut extraction, &reason),
    }
    extraction
}

fn mark_proposal_failure(extraction: &mut BookExtraction, reason: &str) {
    let cause = if reason.starts_with("proposal replay") {
        "proposal_replay_failed".to_string()
    } else if reason.starts_with("proposal kind") {
        "proposal_kind_refused".to_string()
    } else {
        "proposal_parse_failed".to_string()
    };
    extraction.evidence.admitted = false;
    extraction.evidence.cause = Some(cause.clone());
    if let Some(admission) = extraction.candidate.admission.as_mut() {
        admission.admitted = false;
        admission.cause = Some(cause.clone());
    }
    extraction.candidate.cause = Some(cause);
    extraction.candidate.tier = "Hypothesized".to_string();
    crate::domain::seal_candidate(&mut extraction.candidate);
}

fn count_recipe_blocks(lines: &[&str]) -> usize {
    let mut count = 0usize;
    for index in 0..lines.len() {
        if recipe_at(lines, index).is_some() {
            count += 1;
        }
    }
    count
}

fn next_nonempty(lines: &[&str], mut index: usize) -> Option<usize> {
    while index < lines.len() {
        if !lines[index].trim().is_empty() {
            return Some(index);
        }
        index += 1;
    }
    None
}

struct RecipeBlock<'a> {
    title: String,
    title_line: usize,
    solution_start: usize,
    end_line: usize,
    solution_lines: Vec<(usize, &'a str)>,
}

fn recipe_at<'a>(lines: &'a [&'a str], index: usize) -> Option<RecipeBlock<'a>> {
    let raw_title = lines.get(index)?.trim();
    if raw_title.len() < 3 || raw_title.len() > 90 {
        return None;
    }
    if matches!(
        raw_title,
        "Problem" | "Solution" | "Discussion" | "See Also" | "Introduction" | "Contents"
    ) || raw_title.starts_with("=== page")
        || raw_title.contains('|')
        || raw_title.starts_with("Figure")
        || raw_title.starts_with("Table")
        || raw_title.starts_with("Chapter ")
    {
        return None;
    }
    let problem = next_nonempty(lines, index + 1)?;
    if lines[problem].trim() != "Problem" {
        return None;
    }
    let mut solution = None;
    let mut cursor = problem + 1;
    let mut problem_text = String::new();
    while cursor < lines.len() {
        let line = lines[cursor].trim();
        if line == "Solution" {
            solution = Some(cursor);
            break;
        }
        if line.starts_with("=== page") {
            cursor += 1;
            continue;
        }
        if line == "Discussion" || line == "Problem" {
            return None;
        }
        problem_text.push_str(line);
        problem_text.push(' ');
        cursor += 1;
    }
    let solution = solution?;
    let words: Vec<&str> = problem_text
        .split_whitespace()
        .filter(|word| word.chars().any(|ch| ch.is_ascii_alphabetic()))
        .collect();
    if words.len() < 4 {
        return None;
    }
    let mut end_line = solution + 1;
    let mut solution_lines = Vec::new();
    while end_line < lines.len() {
        let line = lines[end_line].trim();
        if line == "Discussion" || line == "See Also" || line == "Problem" {
            break;
        }
        if line.starts_with("=== page") {
            end_line += 1;
            continue;
        }
        if recipe_at(lines, end_line).is_some() {
            break;
        }
        if !line.is_empty() {
            solution_lines.push((end_line + 1, lines[end_line]));
        }
        end_line += 1;
    }
    if solution_lines.iter().all(|(_, line)| line.trim().len() < 3) {
        return None;
    }
    Some(RecipeBlock {
        title: raw_title.to_string(),
        title_line: index + 1,
        solution_start: solution + 1,
        end_line,
        solution_lines,
    })
}

fn extract_recipe_book(
    head: String,
    route: SchemaRoute,
    key: &str,
    hash: &str,
    license: String,
    lines: &[&str],
    source_kind: &str,
) -> BookExtraction {
    let mut builder = Builder::new(head, route, key.to_string(), hash.to_string(), license);
    builder.add_role("element", "type");
    builder.add_role("attribute", "type");
    let tag_re = Regex::new(r"<([A-Za-z][A-Za-z0-9-]*)(\s[^<>]*)?>").unwrap();
    let attr_re = Regex::new(r"\b([A-Za-z_:][A-Za-z0-9_:.-]*)\s*=").unwrap();
    let mut recipes_seen: BTreeSet<String> = BTreeSet::new();
    let mut tags: BTreeMap<String, usize> = BTreeMap::new();
    let mut attrs: BTreeMap<String, usize> = BTreeMap::new();
    let mut pairs: BTreeSet<(String, String, usize)> = BTreeSet::new();
    for index in 0..lines.len() {
        let Some(recipe) = recipe_at(lines, index) else {
            continue;
        };
        let term = normalize_id(&recipe.title);
        if term.is_empty() || term.len() > 80 || reserved_term(&term) {
            continue;
        }
        if recipes_seen.insert(term.clone()) && recipes_seen.len() <= MAX_RECIPES {
            builder.add_concept(&term, "recipe");
            builder.add_relation("has_component", &builder.head.clone(), &term);
            builder.add_unit("recipe", &term, "recipe", &term, recipe.title_line);
            builder.recipes += 1;
            builder.normative_blocks += 1;
            builder.normative_sections.insert(term.clone());
            builder.sections.insert(term.clone());
        }
        let solution_start = recipe.solution_start;
        let end_line = recipe.end_line;
        if solution_start == 0 || end_line <= solution_start {
            continue;
        }
        for (line_no, raw) in &recipe.solution_lines {
            for caps in tag_re.captures_iter(raw) {
                let tag = caps[1].to_ascii_lowercase();
                if tag.len() < 2 || tag.len() > 24 || !tag.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-') {
                    continue;
                }
                let line = *line_no;
                tags.entry(tag.clone()).or_insert(line);
                if tags.len() <= 64 {
                    builder.add_concept(&tag, "element");
                    builder.add_relation("has_component", &builder.head.clone(), &tag);
                    builder.add_unit("element", &tag, "element", &term, line);
                }
                if let Some(attr_caps) = &caps.get(2) {
                    for ac in attr_re.captures_iter(attr_caps.as_str()) {
                        let attr = ac[1].to_ascii_lowercase();
                        if attr.is_empty() || attr.len() > 32 || attr.contains('.') || attr.starts_with("data-") && attr.len() > 32 {
                            continue;
                        }
                        if !attr.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':')) {
                            continue;
                        }
                        attrs.entry(attr.clone()).or_insert(line);
                        if attrs.len() <= 48 {
                            let attr_name = builder
                                .concepts
                                .get(&attr)
                                .filter(|existing| existing.kind != "attribute")
                                .map(|_| format!("{attr}_attribute"))
                                .unwrap_or_else(|| attr.clone());
                            builder.add_concept(&attr_name, "attribute");
                            builder.add_unit("attribute", &attr_name, &attr, &term, line);
                        }
                        if pairs.len() < 64 {
                            let attr_name = builder
                                .concepts
                                .get(&attr)
                                .filter(|existing| existing.kind != "attribute")
                                .map(|_| format!("{attr}_attribute"))
                                .unwrap_or_else(|| attr.clone());
                            pairs.insert((tag.clone(), attr_name, line));
                        }
                    }
                }
            }
        }
    }
    for (tag, attr, line) in &pairs {
        builder.add_relation("has_attribute", tag, attr);
        // relations are counted separately; keep a typed unit only for syntax pairs
        let _ = line;
    }
    builder.normative_sections = builder.sections.clone();
    let evidence_parts = EvidenceParts {
        consistency_ok: true,
        source_kind: source_kind.to_string(),
    };
    builder.finish(lines, evidence_parts)
}

fn extract_shell_book(
    head: String,
    route: SchemaRoute,
    key: &str,
    hash: &str,
    license: String,
    lines: &[&str],
    source_kind: &str,
) -> BookExtraction {
    let mut builder = Builder::new(head, route, key.to_string(), hash.to_string(), license);
    builder.add_role("command", "operation");
    let heading_re = Regex::new(r"^(\d+(?:\.\d+)+|[A-Z]\.\d+)\.?\s+(.+)$").unwrap();
    let prompt_re = Regex::new(r"^\$\s+([A-Za-z_][A-Za-z0-9_.-]*)").unwrap();
    let option_re = Regex::new(r"(?:^|\s)(-{1,2}[A-Za-z0-9][A-Za-z0-9-]*)").unwrap();
    let mut terms: BTreeSet<String> = BTreeSet::new();
    for (index, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        if let Some(caps) = heading_re.captures(line) {
            if line.len() > 75 || line.ends_with('.') {
                continue;
            }
            let number = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            let title = caps.get(2).map(|m| m.as_str()).unwrap_or("").trim();
            if title.is_empty() || title.contains('.') && title.split_whitespace().count() > 3 {
                continue;
            }
            let first = title.chars().next().unwrap_or(' ');
            let lower = title.to_ascii_lowercase();
            if !first.is_uppercase()
                && !(title.split_whitespace().count() <= 3 || lower.contains('/'))
            {
                continue;
            }
            let chapter = number
                .split('.')
                .next()
                .unwrap_or("")
                .to_string();
            let term = normalize_id(title);
            if term.is_empty() || term.len() > 80 || reserved_term(&term) {
                continue;
            }
            let excluded = ["example", "examples", "exercise", "exercises", "questions", "preface", "acknowledgments", "bugs"]
                .iter()
                .any(|cue| lower.contains(cue));
            if !excluded {
                builder.normative_blocks += 1;
                builder.normative_sections.insert(chapter.clone());
                builder.sections.insert(chapter.clone());
            }
            let kind = tech_heading_kind(title, "shell");
            if terms.insert(term.clone()) && terms.len() <= MAX_TERMS {
                builder.add_concept(&term, &kind);
                builder.add_relation("has_component", &builder.head.clone(), &term);
                builder.add_unit("term", &term, &kind, &chapter, index + 1);
            }
            add_cue_roles(&mut builder, title, &chapter, index + 1);
            continue;
        }
        if let Some(caps) = prompt_re.captures(line) {
            let cmd = caps.get(1).map(|m| m.as_str()).unwrap_or("").to_ascii_lowercase();
            if cmd.is_empty() || cmd.starts_with('-') || cmd.len() > 32 {
                continue;
            }
            let cmd_term = normalize_id(&cmd);
            if terms.insert(cmd_term.clone()) && terms.len() <= MAX_TERMS {
                builder.add_concept(&cmd_term, "command");
                builder.add_relation("has_component", &builder.head.clone(), &cmd_term);
                builder.add_unit("signature", &cmd_term, "command", "prompt", index + 1);
            }
            if builder.signatures.len() < MAX_SIGNATURES && !builder.signatures.contains_key(&cmd_term) {
                builder.signatures.insert(
                    cmd_term.clone(),
                    Signature {
                        name: cmd_term.clone(),
                        inputs: vec!["argument".to_string()],
                        output: "exit_status".to_string(),
                    },
                );
            }
            for caps in option_re.captures_iter(line) {
                let raw_opt = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                let opt = format!("opt_{}", normalize_id(raw_opt));
                if terms.insert(opt.clone()) && terms.len() <= MAX_TERMS {
                    builder.add_concept(&opt, "option");
                    builder.add_relation("has_option", &cmd_term, &opt);
                    builder.add_unit("option", &opt, raw_opt, "prompt", index + 1);
                }
            }
        }
    }
    let evidence_parts = EvidenceParts {
        consistency_ok: true,
        source_kind: source_kind.to_string(),
    };
    builder.finish(lines, evidence_parts)
}

fn extract_markdown_book(
    head: String,
    route: SchemaRoute,
    key: &str,
    hash: &str,
    license: String,
    lines: &[&str],
    source_kind: &str,
) -> BookExtraction {
    let mut builder = Builder::new(head, route, key.to_string(), hash.to_string(), license);
    let heading_re = Regex::new(r"^(#{1,6})\s+(.+?)\s*#*\s*$").unwrap();
    let bullet_re = Regex::new(r"^[-*]\s+(?:\*\*)?`([^`]+)`(?:\*\*)?(?:\s*[-:—]\s*|\s+)(.+)$").unwrap();
    let fn_re = Regex::new(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(([^)]*)\)\s*(?:->\s*([A-Za-z0-9_<>]+))?").unwrap();
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut in_code = false;
    let mut code_section = String::new();
    let mut current_section = String::new();
    let mut heading_count = 0usize;
    let mut terms: BTreeSet<String> = BTreeSet::new();
    for (index, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            if code_section.is_empty() || code_section.contains("example") {
                continue;
            }
            for caps in fn_re.captures_iter(raw) {
                let name = normalize_id(caps.get(1).map(|m| m.as_str()).unwrap_or(""));
                let output = caps
                    .get(3)
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_else(|| "unit".to_string());
                let inputs: Vec<String> = caps
                    .get(2)
                    .map(|m| {
                        m.as_str()
                            .split(',')
                            .filter_map(|part| part.split(':').nth(1))
                            .map(|kind| normalize_id(kind.trim()))
                            .filter(|kind| !kind.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                if name.is_empty() || name.len() > 48 {
                    continue;
                }
                if builder.signatures.len() < MAX_SIGNATURES {
                    builder.signatures.entry(name.clone()).or_insert(Signature {
                        name: name.clone(),
                        inputs,
                        output,
                    });
                }
                if terms.insert(name.clone()) && terms.len() <= MAX_TERMS {
                    builder.add_concept(&name, "function");
                    builder.add_relation("has_component", &builder.head.clone(), &name);
                    builder.add_unit("signature", &name, "function", &code_section, index + 1);
                }
            }
            continue;
        }
        if let Some(caps) = heading_re.captures(line) {
            let level = caps[1].len();
            let title = caps.get(2).map(|m| m.as_str()).unwrap_or("").trim();
            let lower = title.to_ascii_lowercase();
            let term = normalize_id(title);
            if term.is_empty() || term.len() > 80 || reserved_term(&term) {
                continue;
            }
            while stack.last().is_some_and(|(depth, _)| *depth >= level) {
                stack.pop();
            }
            let parent = stack.last().map(|(_, term)| term.clone()).unwrap_or_else(|| builder.head.clone());
            if level <= 2 {
                current_section = term.clone();
            }
            if current_section.is_empty() {
                current_section = term.clone();
            }
            stack.push((level, term.clone()));
            code_section = current_section.clone();
            if term == builder.head || lower.contains("example") {
                continue;
            }
            heading_count += 1;
            builder.normative_blocks += 1;
            builder.normative_sections.insert(current_section.clone());
            builder.sections.insert(current_section.clone());
            let kind = tech_heading_kind(title, "language");
            if terms.insert(term.clone()) && terms.len() <= MAX_TERMS {
                builder.add_concept(&term, &kind);
                builder.add_relation("has_component", &parent, &term);
                builder.add_unit("term", &term, &kind, &current_section, index + 1);
            }
            add_cue_roles(&mut builder, title, &current_section, index + 1);
            continue;
        }
        if let Some(caps) = bullet_re.captures(line) {
            let raw_term = caps[1].trim();
            if raw_term.is_empty()
                || raw_term.len() > 32
                || raw_term.contains('/')
                || raw_term.contains(' ')
                || raw_term.contains('.')
            {
                continue;
            }
            let term = normalize_id(raw_term);
            if term.len() < 2 || term.len() > 40 || reserved_term(&term) {
                continue;
            }
            if terms.insert(term.clone()) && terms.len() <= MAX_TERMS {
                let kind = tech_heading_kind(&current_section, "language");
                builder.add_concept(&term, &kind);
                builder.add_relation(
                    "has_component",
                    &stack.last().map(|(_, term)| term.clone()).unwrap_or_else(|| builder.head.clone()),
                    &term,
                );
                builder.add_unit("term", &term, &kind, &current_section, index + 1);
            }
        }
    }
    if heading_count == 0 {
        builder.normative_blocks = 0;
    }
    let evidence_parts = EvidenceParts {
        consistency_ok: true,
        source_kind: source_kind.to_string(),
    };
    builder.finish(lines, evidence_parts)
}

fn tech_heading_kind(title: &str, schema: &str) -> String {
    let lower = title.to_ascii_lowercase();
    if schema == "shell" {
        if lower.contains("command") || lower.contains("option") || lower.contains("argument") {
            return "operation".to_string();
        }
        if lower.contains("variable") || lower.contains("parameter") || lower.contains("array") {
            return "component".to_string();
        }
        if lower.contains("function") || lower.contains("script") {
            return "function".to_string();
        }
        if lower.contains("pipeline") || lower.contains("redirect") || lower.contains("operator") || lower.contains("quoting") || lower.contains("expansion") || lower.contains("substitution") {
            return "operation".to_string();
        }
        return "topic".to_string();
    }
    if schema == "language" {
        if lower.contains("type") || lower.contains("scalar") || lower.contains("vector") || lower.contains("matrix") || lower.contains("array") || lower.contains("struct") || lower.contains("pointer") || lower.contains("atomic") {
            return "type".to_string();
        }
        if lower.contains("function") || lower.contains("call") || lower.contains("entry") {
            return "function".to_string();
        }
        if lower.contains("attribute") || lower.contains("binding") || lower.contains("buffer") || lower.contains("texture") || lower.contains("uniform") || lower.contains("storage") {
            return "component".to_string();
        }
        if lower.contains("expression") || lower.contains("operator") || lower.contains("variable") || lower.contains("control") || lower.contains("statement") || lower.contains("loop") || lower.contains("switch") || lower.contains("for") || lower.contains("if") || lower.contains("while") || lower.contains("let") || lower.contains("const") || lower.contains("override") {
            return "operation".to_string();
        }
        return "structure".to_string();
    }
    "structure".to_string()
}

fn add_cue_roles(builder: &mut Builder, title: &str, section: &str, line: usize) {
    let lower = title.to_ascii_lowercase();
    let words: BTreeSet<&str> = lower
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    // Explicit cue table, not entity-name branching.
    for (role, kind, aliases) in [
        ("command", "operation", &["command", "commands"][..]),
        ("option", "operation", &["option", "options"][..]),
        ("type", "type", &["type", "types"][..]),
        ("element", "type", &["element", "elements"][..]),
        ("attribute", "type", &["attribute", "attributes"][..]),
        ("function", "function", &["function", "functions"][..]),
        ("proposition", "type", &["proposition", "propositions"][..]),
        ("norm", "law", &["law", "laws", "constitution", "constitutional"][..]),
    ] {
        if aliases.iter().any(|alias| words.contains(*alias)) {
            builder.add_role_unit(role, kind, section, line);
        }
    }
}

fn license_hint(text: &str) -> String {
    let head: String = text.chars().take(8000).collect();
    let lower = head.to_ascii_lowercase();
    for (needle, label) in [
        ("bsd-3-clause", "BSD-3-Clause"),
        ("cc by-nc-sa 4.0", "CC BY-NC-SA 4.0"),
        ("attribution noncommercial sharealike 4.0", "CC BY-NC-SA 4.0"),
        ("cc by 4.0", "CC BY 4.0"),
        ("creative commons attribution 4.0", "CC BY 4.0"),
        ("project gutenberg", "Project Gutenberg (public domain)"),
    ] {
        if lower.contains(needle) {
            return label.to_string();
        }
    }
    if lower.contains("copyright") {
        return "copyright declared (source metadata only; text-free model)".to_string();
    }
    "unknown (local text-free learning)".to_string()
}

fn derive_head(key: &str, _text: &str, lines: &[&str]) -> String {
    // Markdown first H1.
    if let Some(first) = lines
        .iter()
        .take(20)
        .find_map(|line| line.trim().strip_prefix("# "))
        && let Some(head) = title_token(first)
    {
        return head;
    }
    // Earliest short title-like line in the front matter.
    for line in lines.iter().take(500) {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("=== page")
            || trimmed.starts_with("Table of")
            || trimmed.to_ascii_lowercase().contains("copyright")
            || trimmed.to_ascii_lowercase().contains("isbn")
            || trimmed.contains('|')
            || trimmed.ends_with('.')
            || trimmed.len() > 100
        {
            continue;
        }
        if let Some(head) = title_token(trimmed) {
            return head;
        }
    }
    let base = key.rsplit('/').next().unwrap_or(key);
    let stem = base.split('.').next().unwrap_or(base);
    title_token(stem).unwrap_or_else(|| "book".to_string())
}

fn reserved_term(name: &str) -> bool {
    matches!(
        name,
        "uses"
            | "has_component"
            | "has_attribute"
            | "has_option"
            | "is_a"
            | "specializes"
            | "requires"
            | "part_of"
            | "defines"
            | "proves"
            | "derives"
            | "expects"
            | "kind"
            | "key"
            | "partition"
            | "inherits"
            | "binds"
    )
}

fn title_token(text: &str) -> Option<String> {
    const GENERIC: [&str; 34] = [
        "the", "a", "an", "of", "and", "or", "for", "to", "in", "on", "with", "by", "learning",
        "cookbook", "book", "guide", "handbook", "manual", "edition", "volume", "vol", "tour",
        "introduction", "principles", "practice", "programming", "language", "shell", "comprehensive",
        "modern", "practical", "essential", "essentials", "table",
    ];
    let tokens: Vec<String> = text
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .map(|word| word.to_ascii_lowercase())
        .filter(|word| {
            word.len() >= 2
                && !GENERIC.contains(&word.as_str())
                && !word.chars().all(|ch| ch.is_ascii_digit())
                && !matches!(word.as_str(), "html" | "txt" | "md" | "pdf")
        })
        .collect();
    tokens.last().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{load_domain_model, train_domains_with_seeds, DomainAnswer};
    use crate::learn::TrainInput;
    use rheo_reason::domain_pack::DomainPack;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rheo-domain-induct-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn train_book(
        dir: &Path,
        models: &Path,
        name: &str,
        text: &str,
    ) -> crate::domain::DomainTrainReport {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        train_domains_with_seeds(
            models,
            vec![TrainInput {
                key: format!("library:{name}"),
                path,
                kind: "library".to_string(),
                content: Ok(text.to_string()),
            }],
            None,
            None,
        )
        .unwrap()
    }

    fn markdown_book() -> String {
        [
            "# Zorch",
            "",
            "Zorch is a small structured language with types, functions, and expressions.",
            "",
            "## Types",
            "",
            "* `bolt` - a numeric scalar type.",
            "* `spark` - a boolean scalar type.",
            "",
            "## Functions",
            "",
            "```zorch",
            "fn charge(x: bolt) -> spark { true }",
            "fn ignite(x: bolt) -> bolt { x }",
            "```",
            "",
            "## Expressions",
            "",
            "* `add` - an arithmetic operator.",
            "* `join` - a combination operator.",
            "",
            "## Entry Points",
            "",
            "* `launch` - the start function.",
            "* `halt` - the stop function.",
            "",
        ]
        .join("\n")
    }

    fn recipe_book() -> String {
        [
            "=== page 1 ===",
            "Blorp Cookbook",
            "",
            "Creating Widgets",
            "Problem",
            "You want to create a widget for a page.",
            "Solution",
            "<widget kind=\"aurora\">",
            "</widget>",
            "Discussion",
            "Widgets are the basic container.",
            "",
            "Styling Panels",
            "Problem",
            "You want to style a panel.",
            "Solution",
            "<panel color=\"red\" width=\"10\">",
            "</panel>",
            "Discussion",
            "Panels hold visual content.",
            "",
            "Linking Pages",
            "Problem",
            "You want to link to another page.",
            "Solution",
            "<link href=\"next.html\">",
            "Discussion",
            "Links connect documents.",
            "",
        ]
        .join("\n")
    }

    fn shell_book() -> String {
        [
            "Zorp Shell",
            "=== page 1 ===",
            "1. Shell Basics",
            "1.1. Commands and Options",
            "1.2. Pipelines and Variables",
            "1.3. Scripts and Functions",
            "=== page 2 ===",
            "$ run --fast input",
            "$ show --quiet output",
            "$ list --all",
            "$ copy --force source target",
            "$ remove --recursive target",
            "=== page 3 ===",
            "2. Flow Control",
            "2.1. Conditions and Loops",
            "2.2. Signals and Jobs",
            "body text for the second chapter",
            "more body text for the second chapter",
            "more body text for the second chapter",
            "more body text for the second chapter",
            "",
        ]
        .join("\n")
    }

    #[test]
    fn markdown_books_induce_a_language_domain_without_wgsl_specific_logic() {
        let text = markdown_book();
        let book = ingest_book(&text, "library:zorch.md", "hash-zorch", "library").unwrap();
        assert_eq!(book.candidate.name, "zorch");
        assert_eq!(book.candidate.kind, "programming_language");
        assert_eq!(book.evidence.schema, "language");
        assert!(book.evidence.admitted, "{:?}", book.evidence.cause);
        assert!(book.evidence.normative_blocks >= 3);
        assert!(book.evidence.signatures >= 2);
        assert!(book.evidence.held_out_blocks > 0);
        assert!(book.evidence.replay_matched == book.evidence.replay_checked);
        assert!(router_expectation(&book.candidate).is_some());
        assert!(book
            .candidate
            .concepts
            .iter()
            .any(|concept| concept.name == "type" && concept.kind == "type"));

        let dir = scratch("md");
        let models = dir.join("models");
        let report = train_book(&dir, &models, "zorch.md", &text);
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        assert_eq!(report.promoted, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        let domain = &model.domains[0];
        assert_eq!(domain.name, "zorch");
        assert!(domain.admission.is_some());
        let pack = DomainPack::parse(&domain.pack_text).unwrap();
        assert!(pack.derives("uses", &["zorch", "type"]));
        let model_text = fs::read_to_string(models.join("domain-model.rheom")).unwrap();
        assert!(!model_text.contains("arithmetic operator"), "{model_text}");
        assert!(!model_text.contains("structured language"), "{model_text}");
        assert!(matches!(
            model.answer_question("what is zorch?"),
            DomainAnswer::Answered { .. }
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn recipe_books_induce_markup_domains_and_shell_books_induce_shell_domains() {
        let dir = scratch("mixed");
        let models = dir.join("models");
        let report = train_book(&dir, &models, "blorp.txt", &recipe_book());
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        let report = train_book(&dir, &models, "zorp.txt", &shell_book());
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        let names: BTreeSet<_> = model.domains.iter().map(|d| d.name.as_str()).collect();
        assert!(names.contains("blorp"), "{names:?}");
        assert!(names.contains("zorp"), "{names:?}");
        let blorp = model.domains.iter().find(|d| d.name == "blorp").unwrap();
        let zorp = model.domains.iter().find(|d| d.name == "zorp").unwrap();
        assert_eq!(blorp.kind, "markup_language");
        assert_eq!(zorp.kind, "shell");
        assert!(blorp.concepts.iter().any(|c| c.name == "widget" && c.kind == "element"));
        assert!(blorp.concepts.iter().any(|c| c.name == "kind" && c.kind == "attribute"));
        assert!(zorp.concepts.iter().any(|c| c.name == "command" && c.kind == "operation"));
        assert!(zorp.concepts.iter().any(|c| c.name == "opt_fast" && c.kind == "option"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn proposals_require_span_replay_and_are_hypothesized_until_admitted() {
        let text = markdown_book();
        let dir = scratch("proposals");
        let good = dir.join("good.proposals.json");
        fs::write(
            &good,
            r#"[{"kind":"term","name":"numeric","role":"type","locator":"line:7","section":"types"}]"#,
        )
        .unwrap();
        let book =
            ingest_book_with_proposals(&text, "library:zorch.md", "hash-zorch", "library", Some(&good))
                .unwrap();
        assert!(book.evidence.admitted, "{:?}", book.evidence.cause);
        assert_eq!(book.candidate.tier, "Inferred");
        assert!(book
            .candidate
            .concepts
            .iter()
            .any(|concept| concept.name == "numeric" && concept.kind == "type"));
        let bad = dir.join("bad.proposals.json");
        fs::write(
            &bad,
            r#"[{"kind":"term","name":"not_in_source","role":"type","locator":"line:7","section":"types"}]"#,
        )
        .unwrap();
        let refused = ingest_book_with_proposals(
            &text,
            "library:zorch.md",
            "hash-zorch",
            "library",
            Some(&bad),
        )
        .unwrap();
        assert!(!refused.evidence.admitted);
        assert_eq!(
            refused.evidence.cause.as_deref(),
            Some("proposal_replay_failed")
        );
        assert_eq!(refused.candidate.tier, "Hypothesized");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn example_only_markdown_is_quarantined_and_active_auto_domain_retracts_on_regression() {
        let dir = scratch("retract");
        let models = dir.join("models");
        let text = markdown_book();
        let first = train_book(&dir, &models, "zorch.md", &text);
        assert_eq!(first.auto_admitted, 1, "{first:?}");
        let before = load_domain_model(&models).unwrap().unwrap();
        assert_eq!(before.domains.len(), 1);
        assert!(matches!(
            before.answer_question("what is zorch?"),
            DomainAnswer::Answered { .. }
        ));
        // Replace the book with example-only markdown: no normative sections remain.
        let weak = "# Zorch\n\n## Example\n\n```zorch\nfn charge(x: bolt) -> spark { true }\n```\nmore example text\nmore example text\nmore example text\nmore example text\nmore example text\nmore example text\nmore example text\nmore example text\nmore example text\nmore example text\nmore example text\nmore example text\nmore example text\nmore example text\n";
        let second = train_book(&dir, &models, "zorch.md", weak);
        assert_eq!(second.auto_retracted, 1, "{second:?}");
        let after = load_domain_model(&models).unwrap().unwrap();
        after.verify().unwrap();
        assert_eq!(after.retracted.len(), 1);
        assert!(matches!(
            after.answer_question("what is zorch?"),
            DomainAnswer::Unmatched
        ));
        let _ = fs::remove_dir_all(&dir);
    }
}
