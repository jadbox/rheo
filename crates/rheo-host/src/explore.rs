//! Model-guided active exploration: curiosity ordering, deterministic
//! hypothesis proposals, held-out/counterexample gates, and usefulness
//! ablations. Text-free ids and exact line spans only; no LLM in the answer
//! path.

use crate::domain::{AdmissionEvidence, DomainModel, StructuredUnit};
use crate::domain_induct::{MIN_HELD_OUT_BPS, theory_block_identifier, theory_concept_kind};
use crate::learn::{self, SectionRecord, TrainInput, canonical_json, short_digest};
use crate::model::{ShapeModel, ShapeSupport};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_HYPOTHESES_PER_SOURCE: usize = 12;
pub const CURIOSITY_REFUSAL_WEIGHT: u32 = 4;
pub const CURIOSITY_UNCOVERED_FORM_WEIGHT: u32 = 2;
pub const CURIOSITY_LOW_SUPPORT_FORM_WEIGHT: u32 = 1;
pub const CURIOSITY_NO_DOMAIN_WEIGHT: u32 = 4;
pub const CURIOSITY_CONFLICT_WEIGHT: u32 = 3;
pub const CURIOSITY_UNSEEN_WEIGHT: u32 = 1;
const CURIOSITY_COMPONENT_CAP: u32 = 16;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectionCuriosity {
    pub section: String,
    pub start_line: usize,
    pub end_line: usize,
    pub score: u32,
    pub forms: BTreeMap<String, usize>,
    #[serde(default)]
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuriosityScore {
    pub source: String,
    pub score: u32,
    pub components: BTreeMap<String, u32>,
    #[serde(default)]
    pub reasons: Vec<String>,
    #[serde(default)]
    pub sections: Vec<SectionCuriosity>,
    pub forms_total: usize,
    pub has_domain: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hypothesis {
    pub id: String,
    pub source: String,
    pub source_hash: String,
    pub kind: String,
    pub name: String,
    pub role: String,
    pub section: String,
    pub locator: String,
}

impl Hypothesis {
    fn new(
        source: &str,
        source_hash: &str,
        kind: &str,
        name: &str,
        role: &str,
        section: &str,
        locator: &str,
    ) -> Self {
        let id = format!(
            "hypothesis_{}",
            short_digest(&canonical_json(&json!({
                "source": source,
                "source_hash": source_hash,
                "kind": kind,
                "name": name,
                "role": role,
                "locator": locator,
            })))
        );
        Self {
            id,
            source: source.to_string(),
            source_hash: source_hash.to_string(),
            kind: kind.to_string(),
            name: name.to_string(),
            role: role.to_string(),
            section: section.to_string(),
            locator: locator.to_string(),
        }
    }

    pub fn unit(&self) -> StructuredUnit {
        StructuredUnit {
            kind: self.kind.clone(),
            name: self.name.clone(),
            role: self.role.clone(),
            section: self.section.clone(),
            locator: self.locator.clone(),
            source_hash: self.source_hash.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HypothesisDecision {
    pub id: String,
    pub source: String,
    pub source_hash: String,
    pub kind: String,
    pub name: String,
    pub role: String,
    pub section: String,
    pub locator: String,
    pub status: String,
    #[serde(default)]
    pub cause: Option<String>,
    #[serde(default)]
    pub held_out_checked: usize,
    #[serde(default)]
    pub held_out_matched: usize,
    #[serde(default)]
    pub held_out_precision_bps: u32,
    #[serde(default)]
    pub held_out_recall_bps: u32,
    #[serde(default)]
    pub support_before: usize,
    #[serde(default)]
    pub witness: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ablation {
    pub kind: String,
    pub target: String,
    pub metric: String,
    pub on: u32,
    pub off: u32,
    pub delta: i64,
    #[serde(default)]
    pub held_out_checked: usize,
    #[serde(default)]
    pub held_out_matched: usize,
    pub verdict: String,
    #[serde(default)]
    pub witness: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemeHeldOut {
    pub scheme: String,
    pub sources: usize,
    pub held_out_blocks: usize,
    pub held_out_matched: usize,
    pub precision_bps: u32,
    pub recall_bps: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ExchangeRecord {
    pub id: String,
    pub teacher: String,
    pub student: String,
    pub teacher_model_id: String,
    pub kind: String,
    pub artifact: String,
    pub count: usize,
    pub witness: String,
    #[serde(default)]
    pub sources: Vec<String>,
    pub domain_neutral: bool,
    pub evidence_gated: bool,
}

impl ExchangeRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        teacher: &str,
        student: &str,
        teacher_model_id: &str,
        kind: &str,
        artifact: &str,
        count: usize,
        witness: &str,
        sources: Vec<String>,
        domain_neutral: bool,
        evidence_gated: bool,
    ) -> Self {
        let mut sources = sources;
        sources.sort();
        sources.dedup();
        let id = format!(
            "exchange_{}",
            short_digest(&canonical_json(&json!({
                "teacher": teacher,
                "student": student,
                "teacher_model_id": teacher_model_id,
                "kind": kind,
                "artifact": artifact,
                "count": count,
                "witness": witness,
                "sources": sources,
                "domain_neutral": domain_neutral,
                "evidence_gated": evidence_gated,
            })))
        );
        Self {
            id,
            teacher: teacher.to_string(),
            student: student.to_string(),
            teacher_model_id: teacher_model_id.to_string(),
            kind: kind.to_string(),
            artifact: artifact.to_string(),
            count,
            witness: witness.to_string(),
            sources,
            domain_neutral,
            evidence_gated,
        }
    }

    pub fn verify(&self) -> Result<(), String> {
        if self.id.trim().is_empty()
            || self.teacher.trim().is_empty()
            || self.student.trim().is_empty()
            || self.teacher_model_id.trim().is_empty()
            || self.kind.trim().is_empty()
            || self.artifact.trim().is_empty()
            || self.witness.trim().is_empty()
        {
            return Err("exchange record has an empty required field".to_string());
        }
        if !self.domain_neutral || !self.evidence_gated {
            return Err("exchange record is not domain-neutral/evidence-gated".to_string());
        }
        let expected = Self::new(
            &self.teacher,
            &self.student,
            &self.teacher_model_id,
            &self.kind,
            &self.artifact,
            self.count,
            &self.witness,
            self.sources.clone(),
            self.domain_neutral,
            self.evidence_gated,
        );
        if expected.id != self.id {
            return Err("exchange record hash mismatch".to_string());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplorationReport {
    #[serde(default)]
    pub curiosity: Vec<CuriosityScore>,
    #[serde(default)]
    pub hypotheses: Vec<HypothesisDecision>,
    #[serde(default)]
    pub ablations: Vec<Ablation>,
    #[serde(default)]
    pub exchanges: Vec<ExchangeRecord>,
    #[serde(default)]
    pub by_scheme: BTreeMap<String, SchemeHeldOut>,
    pub accepted: usize,
    pub rejected: usize,
    pub held_out_checked: usize,
    pub held_out_matched: usize,
}

fn section_records(
    input: &TrainInput,
    text: &str,
    hash: &str,
    shape_model: Option<&ShapeModel>,
) -> Vec<SectionRecord> {
    if let Some(model) = shape_model {
        let matching: Vec<SectionRecord> = model
            .sections
            .iter()
            .filter(|section| section.source == input.key && section.source_hash == hash)
            .cloned()
            .collect();
        if !matching.is_empty() {
            return matching;
        }
    }
    learn::section_index(&input.key, hash, &input.kind, text)
}

fn supported_schemes(shape_model: Option<&ShapeModel>) -> BTreeMap<String, bool> {
    let mut out = BTreeMap::new();
    if let Some(model) = shape_model {
        for (scheme, row) in model.support_by_scheme() {
            out.insert(
                scheme,
                row.get("supported_shapes").copied().unwrap_or(0) > 0,
            );
        }
    }
    out
}

fn form_components(
    sections: &[SectionRecord],
    supported: &BTreeMap<String, bool>,
) -> (BTreeMap<String, u32>, BTreeMap<String, u32>, u32) {
    let mut uncovered = BTreeMap::new();
    let mut low_support = BTreeMap::new();
    let mut total = 0u32;
    for section in sections {
        for (form, count) in &section.forms {
            let count = *count as u32;
            total = total.saturating_add(count);
            match supported.get(form) {
                None => {
                    *uncovered.entry(form.clone()).or_default() += count;
                }
                Some(false) => {
                    *low_support.entry(form.clone()).or_default() += count;
                }
                Some(true) => {}
            }
        }
    }
    (uncovered, low_support, total)
}

pub fn curiosity_score(
    input: &TrainInput,
    shape_model: Option<&ShapeModel>,
    domain_model: Option<&DomainModel>,
    manifest: Option<&crate::domain::DomainManifest>,
) -> CuriosityScore {
    let mut score = CuriosityScore {
        source: input.key.clone(),
        ..CuriosityScore::default()
    };
    let text = match &input.content {
        Ok(text) => text,
        Err(reason) => {
            let mut components = BTreeMap::new();
            components.insert("refused_source".to_string(), CURIOSITY_REFUSAL_WEIGHT);
            score.components = components;
            score.score = CURIOSITY_REFUSAL_WEIGHT;
            score.reasons.push(format!("source_refused:{reason}"));
            return score;
        }
    };
    let hash = crate::session::content_digest(text.as_bytes());
    let sections = section_records(input, text, &hash, shape_model);
    let supported = supported_schemes(shape_model);
    let (uncovered, low_support, forms_total) = form_components(&sections, &supported);
    let mut components: BTreeMap<String, u32> = BTreeMap::new();
    let add = |map: &mut BTreeMap<String, u32>, key: &str, value: u32| {
        if value > 0 {
            *map.entry(key.to_string()).or_default() += value.min(CURIOSITY_COMPONENT_CAP);
        }
    };
    let uncovered_total: u32 = uncovered.values().sum();
    add(
        &mut components,
        "uncovered_forms",
        uncovered_total.min(CURIOSITY_COMPONENT_CAP) * CURIOSITY_UNCOVERED_FORM_WEIGHT,
    );
    if uncovered_total > 0 {
        score
            .reasons
            .push(format!("uncovered_forms:{uncovered_total}"));
    }
    let low_support_total: u32 = low_support.values().sum();
    add(
        &mut components,
        "low_support_forms",
        low_support_total.min(CURIOSITY_COMPONENT_CAP) * CURIOSITY_LOW_SUPPORT_FORM_WEIGHT,
    );
    if low_support_total > 0 {
        score
            .reasons
            .push(format!("low_support_forms:{low_support_total}"));
    }
    let has_domain = domain_model.is_some_and(|model| {
        model.domains.iter().any(|domain| {
            !model.is_retracted(&domain.id)
                && domain
                    .provenance
                    .iter()
                    .any(|provenance| provenance.source == input.key)
        })
    });
    score.has_domain = has_domain;
    let domain_forms: u32 = sections
        .iter()
        .flat_map(|section| section.forms.iter())
        .filter(|(form, _)| matches!(form.as_str(), "rule" | "law" | "equation" | "conditional"))
        .map(|(_, count)| *count as u32)
        .sum();
    if domain_forms > 0 && !has_domain {
        add(
            &mut components,
            "high_form_density_without_domain",
            CURIOSITY_NO_DOMAIN_WEIGHT,
        );
        score
            .reasons
            .push(format!("high_form_density_without_domain:{domain_forms}"));
    }
    let row = manifest.and_then(|manifest| manifest.sources.get(&input.key));
    if let Some(row) = row {
        let unresolved = row.refused
            + row.quarantined
            + row.refused_causes.values().sum::<usize>()
            + row.quarantine_causes.values().sum::<usize>();
        if unresolved > 0 || !matches!(row.status.as_str(), "admitted" | "covered_by") {
            let value = CURIOSITY_REFUSAL_WEIGHT + (unresolved.min(4) as u32);
            add(&mut components, "unresolved_refusal", value);
            score
                .reasons
                .push(format!("unresolved_refusal:{}:{}", row.status, unresolved));
        }
    }
    if let Some(model) = domain_model {
        let conflicts = model
            .conflict_receipts
            .iter()
            .filter(|receipt| receipt.spans.iter().any(|span| span.source == input.key))
            .count() as u32;
        add(
            &mut components,
            "conflicting_claims",
            conflicts * CURIOSITY_CONFLICT_WEIGHT,
        );
        if conflicts > 0 {
            score
                .reasons
                .push(format!("conflicting_claims:{conflicts}"));
        }
    }
    let seen_in_shapes = shape_model.is_some_and(|model| {
        model
            .shapes
            .iter()
            .any(|shape| shape.provenance.iter().any(|item| item.source == input.key))
    });
    if !seen_in_shapes && row.is_none() {
        add(&mut components, "unseen_source", CURIOSITY_UNSEEN_WEIGHT);
        score.reasons.push("unseen_source".to_string());
    }
    if let Some(model) = shape_model {
        let low_shapes = model
            .shapes
            .iter()
            .filter(|shape| {
                model.shape_support(shape) == ShapeSupport::SingleSource
                    && shape.provenance.iter().any(|item| item.source == input.key)
            })
            .count() as u32;
        add(
            &mut components,
            "low_support_shapes",
            low_shapes * CURIOSITY_LOW_SUPPORT_FORM_WEIGHT,
        );
        if low_shapes > 0 {
            score
                .reasons
                .push(format!("low_support_shapes:{low_shapes}"));
        }
    }
    score.components = components;
    score.score = score.components.values().sum();
    score.forms_total = forms_total as usize;
    score.sections = sections
        .iter()
        .map(|section| {
            let (section_uncovered, section_low, _) =
                form_components(std::slice::from_ref(section), &supported);
            let uncovered: u32 = section_uncovered.values().sum();
            let low: u32 = section_low.values().sum();
            let mut reasons = Vec::new();
            if uncovered > 0 {
                reasons.push(format!("uncovered_forms:{uncovered}"));
            }
            if low > 0 {
                reasons.push(format!("low_support_forms:{low}"));
            }
            let value = uncovered.min(CURIOSITY_COMPONENT_CAP) * CURIOSITY_UNCOVERED_FORM_WEIGHT
                + low.min(CURIOSITY_COMPONENT_CAP) * CURIOSITY_LOW_SUPPORT_FORM_WEIGHT;
            SectionCuriosity {
                section: format!("lines:{}-{}", section.start_line, section.end_line),
                start_line: section.start_line,
                end_line: section.end_line,
                score: value,
                forms: section.forms.clone(),
                reasons,
            }
        })
        .collect();
    score.sections.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.start_line.cmp(&right.start_line))
    });
    score
}

pub fn curiosity_order(
    inputs: Vec<TrainInput>,
    shape_model: Option<&ShapeModel>,
    domain_model: Option<&DomainModel>,
    manifest: Option<&crate::domain::DomainManifest>,
) -> (Vec<CuriosityScore>, Vec<TrainInput>) {
    let mut scored: Vec<(CuriosityScore, TrainInput)> = inputs
        .into_iter()
        .map(|input| {
            let score = curiosity_score(&input, shape_model, domain_model, manifest);
            (score, input)
        })
        .collect();
    scored.sort_by(|left, right| {
        right
            .0
            .score
            .cmp(&left.0.score)
            .then_with(|| left.0.source.cmp(&right.0.source))
    });
    let scores = scored.iter().map(|(score, _)| score.clone()).collect();
    let ordered = scored.into_iter().map(|(_, input)| input).collect();
    (scores, ordered)
}

fn line_hypothesis_identifier(line: &str) -> String {
    let tokens: Vec<String> = line
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .map(|token| token.to_ascii_lowercase())
        .collect();
    if tokens.is_empty() {
        return String::new();
    }
    let take = tokens.len().min(5);
    let mut name = crate::domain::normalize_id(&tokens[..take].join(" "));
    if name.len() > 48 {
        name.truncate(48);
        name = name.trim_end_matches('_').to_string();
    }
    if name.len() < 2 || crate::domain_induct::reserved_term(&name) {
        String::new()
    } else {
        name
    }
}

fn section_for(line: usize, headings: &[(usize, String)], fallback: &str) -> String {
    headings
        .iter()
        .rev()
        .find(|(heading_line, _)| *heading_line <= line)
        .map(|(_, section)| section.clone())
        .unwrap_or_else(|| fallback.to_string())
}

pub fn propose_hypotheses(source_key: &str, text: &str, schema: &str) -> Vec<Hypothesis> {
    let outline = crate::doc_outline::outline(text);
    let lines: Vec<&str> = outline.lines.iter().map(String::as_str).collect();
    let hash = crate::session::content_digest(text.as_bytes());
    let fallback = outline
        .markdown_headings
        .first()
        .map(|heading| crate::domain::normalize_id(&heading.title))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "root".to_string());
    let mut headings: Vec<(usize, String)> = outline
        .markdown_headings
        .iter()
        .map(|heading| (heading.line, crate::domain::normalize_id(&heading.title)))
        .filter(|(_, name)| !name.is_empty())
        .collect();
    headings.extend(
        outline
            .numbered_headings
            .iter()
            .map(|heading| (heading.line, crate::domain::normalize_id(&heading.title)))
            .filter(|(_, name)| !name.is_empty()),
    );
    headings.sort();
    headings.dedup();
    let mut hypotheses = Vec::new();
    let mut seen: BTreeSet<(String, String, String, String)> = BTreeSet::new();
    let block_lines: BTreeSet<usize> = outline
        .theory_blocks
        .iter()
        .flat_map(|block| block.line..=block.end_line.max(block.line))
        .collect();
    for block in &outline.theory_blocks {
        if !block.claim {
            continue;
        }
        let name = theory_block_identifier(block, &lines);
        if name.is_empty() || name.len() > 64 || crate::domain_induct::reserved_term(&name) {
            continue;
        }
        let kind = block.kind.clone();
        if !matches!(
            kind.as_str(),
            "claim"
                | "proposition"
                | "theorem"
                | "lemma"
                | "corollary"
                | "axiom"
                | "rule"
                | "conditional"
                | "equation"
                | "law"
        ) {
            continue;
        }
        let role = theory_concept_kind(schema, &block.kind).to_string();
        let section = section_for(block.line, &headings, &fallback);
        let locator = if block.end_line > block.line {
            format!("line:{}-{}", block.line, block.end_line)
        } else {
            format!("line:{}", block.line)
        };
        let key = (kind.clone(), name.clone(), section.clone(), locator.clone());
        if !seen.insert(key) {
            continue;
        }
        hypotheses.push(Hypothesis::new(
            source_key, &hash, &kind, &name, &role, &section, &locator,
        ));
    }
    for (index, raw) in lines.iter().enumerate() {
        let line = index + 1;
        if block_lines.contains(&line) {
            continue;
        }
        let Some(form) = learn::line_form_kind(raw) else {
            continue;
        };
        let kind = form.to_string();
        let name = line_hypothesis_identifier(raw);
        if name.is_empty() {
            continue;
        }
        let role = theory_concept_kind(schema, form).to_string();
        let section = section_for(line, &headings, &fallback);
        let locator = format!("line:{line}");
        let key = (kind.clone(), name.clone(), section.clone(), locator.clone());
        if !seen.insert(key) {
            continue;
        }
        hypotheses.push(Hypothesis::new(
            source_key, &hash, &kind, &name, &role, &section, &locator,
        ));
    }
    hypotheses.sort_by(|left, right| {
        locator_line(&left.locator)
            .cmp(&locator_line(&right.locator))
            .then_with(|| left.kind.cmp(&right.kind))
            .then_with(|| left.name.cmp(&right.name))
    });
    hypotheses.truncate(MAX_HYPOTHESES_PER_SOURCE);
    hypotheses
}

fn locator_line(locator: &str) -> usize {
    locator
        .strip_prefix("line:")
        .and_then(|rest| rest.split('-').next())
        .and_then(|line| line.parse::<usize>().ok())
        .unwrap_or(usize::MAX)
}

fn holdout_sections(evidence: &AdmissionEvidence) -> BTreeSet<String> {
    let sections: BTreeSet<String> = evidence
        .units
        .iter()
        .map(|unit| unit.section.clone())
        .filter(|section| !section.is_empty())
        .collect();
    if sections.len() <= 2 {
        return sections.iter().last().cloned().into_iter().collect();
    }
    let held: BTreeSet<String> = sections
        .iter()
        .enumerate()
        .filter(|(index, _)| index % 4 == 3)
        .map(|(_, section)| section.clone())
        .collect();
    if held.is_empty() {
        sections.iter().last().cloned().into_iter().collect()
    } else {
        held
    }
}

fn compatibility_counterexample(
    hypothesis: &Hypothesis,
    domain_model: Option<&DomainModel>,
) -> Option<String> {
    let model = domain_model?;
    let term = model.terms.iter().find(|term| {
        term.name == hypothesis.name || term.aliases.iter().any(|alias| alias == &hypothesis.name)
    })?;
    if term.kind == "conflict" {
        return Some(format!(
            "counterexample:term_kind_conflict:{}",
            hypothesis.name
        ));
    }
    if term.kind != hypothesis.role {
        return Some(format!(
            "counterexample:term_kind:{}:{}!={}",
            hypothesis.name, hypothesis.role, term.kind
        ));
    }
    None
}

fn held_out_pattern(
    hypothesis: &Hypothesis,
    base_evidence: &AdmissionEvidence,
    domain_model: Option<&DomainModel>,
) -> (usize, usize, u32, u32, Option<String>) {
    let mut external: Vec<(String, String)> = Vec::new();
    if let Some(model) = domain_model {
        for evidence in model.evidence.values().filter(|evidence| evidence.admitted) {
            if evidence.source == hypothesis.source {
                continue;
            }
            for unit in &evidence.units {
                external.push((unit.kind.clone(), unit.role.clone()));
            }
        }
    }
    let external_has_kind = external.iter().any(|(kind, _)| kind == &hypothesis.kind);
    let corpus: Vec<(String, String)> = if external_has_kind {
        external
    } else {
        let held = holdout_sections(base_evidence);
        base_evidence
            .units
            .iter()
            .filter(|unit| held.contains(&unit.section))
            .map(|unit| (unit.kind.clone(), unit.role.clone()))
            .collect()
    };
    let predicted: Vec<&(String, String)> = corpus
        .iter()
        .filter(|(kind, _)| kind == &hypothesis.kind)
        .collect();
    let matched = predicted
        .iter()
        .filter(|(_, role)| role == &hypothesis.role)
        .count();
    let conforming = corpus
        .iter()
        .filter(|(kind, role)| kind == &hypothesis.kind && role == &hypothesis.role)
        .count();
    let role_units = corpus
        .iter()
        .filter(|(_, role)| role == &hypothesis.role)
        .count();
    let checked = predicted.len();
    let precision_bps = if checked == 0 {
        0
    } else {
        (matched as u64 * 10_000 / checked as u64) as u32
    };
    let recall_bps = if role_units == 0 {
        0
    } else {
        (conforming as u64 * 10_000 / role_units as u64) as u32
    };
    let cause = if checked == 0 {
        Some("held_out_unseen".to_string())
    } else if precision_bps < MIN_HELD_OUT_BPS {
        Some(format!("held_out_precision:{precision_bps}bps"))
    } else if recall_bps < MIN_HELD_OUT_BPS {
        Some(format!("held_out_recall:{recall_bps}bps"))
    } else {
        None
    };
    (checked, matched, precision_bps, recall_bps, cause)
}

pub fn evaluate_hypotheses(
    hypotheses: &[Hypothesis],
    base_evidence: Option<&AdmissionEvidence>,
    domain_model: Option<&DomainModel>,
) -> Vec<HypothesisDecision> {
    let mut decisions = Vec::new();
    for hypothesis in hypotheses {
        let mut checked = 0usize;
        let mut matched = 0usize;
        let mut precision_bps = 0u32;
        let mut recall_bps = 0u32;
        let mut cause = compatibility_counterexample(hypothesis, domain_model);
        let mut witness = String::new();
        if cause.is_none() {
            let Some(evidence) = base_evidence else {
                cause = Some("no_structured_surface".to_string());
                witness = "extractor returned no structured surface".to_string();
                decisions.push(HypothesisDecision {
                    id: hypothesis.id.clone(),
                    source: hypothesis.source.clone(),
                    source_hash: hypothesis.source_hash.clone(),
                    kind: hypothesis.kind.clone(),
                    name: hypothesis.name.clone(),
                    role: hypothesis.role.clone(),
                    section: hypothesis.section.clone(),
                    locator: hypothesis.locator.clone(),
                    status: "rejected".to_string(),
                    cause,
                    held_out_checked: 0,
                    held_out_matched: 0,
                    held_out_precision_bps: 0,
                    held_out_recall_bps: 0,
                    support_before: 0,
                    witness,
                });
                continue;
            };
            (checked, matched, precision_bps, recall_bps, cause) =
                held_out_pattern(hypothesis, evidence, domain_model);
            if cause.is_none() {
                let already = evidence.units.iter().any(|unit| {
                    unit.kind == hypothesis.kind
                        && unit.name == hypothesis.name
                        && unit.locator == hypothesis.locator
                });
                witness = if already {
                    "corroborated:extracted".to_string()
                } else {
                    "proposed:admitted_by_held_out_gate".to_string()
                };
            }
        }
        let status = if cause.is_some() {
            "rejected"
        } else {
            "accepted"
        };
        decisions.push(HypothesisDecision {
            id: hypothesis.id.clone(),
            source: hypothesis.source.clone(),
            source_hash: hypothesis.source_hash.clone(),
            kind: hypothesis.kind.clone(),
            name: hypothesis.name.clone(),
            role: hypothesis.role.clone(),
            section: hypothesis.section.clone(),
            locator: hypothesis.locator.clone(),
            status: status.to_string(),
            cause,
            held_out_checked: checked,
            held_out_matched: matched,
            held_out_precision_bps: precision_bps,
            held_out_recall_bps: recall_bps,
            support_before: 0,
            witness,
        });
    }
    decisions
}

fn shape_hint_ablations(
    key: &str,
    hash: &str,
    on: &AdmissionEvidence,
    off: &AdmissionEvidence,
) -> Vec<Ablation> {
    let mut out = Vec::new();
    let claims_on = on.claims as u32;
    let claims_off = off.claims as u32;
    out.push(Ablation {
        kind: "domain_claim_extraction".to_string(),
        target: format!("{}:{}", key, on.schema),
        metric: "claims".to_string(),
        on: claims_on,
        off: claims_off,
        delta: claims_on as i64 - claims_off as i64,
        held_out_checked: on.held_out_blocks,
        held_out_matched: on.held_out_matched,
        verdict: if claims_on > claims_off {
            "useful".to_string()
        } else if claims_on == claims_off {
            "neutral_witnessed".to_string()
        } else {
            "regressed".to_string()
        },
        witness: format!(
            "hash={hash};claims={claims_on}/{claims_off};off_claims={claims_off};held_out={}/{}",
            on.held_out_matched, on.held_out_blocks
        ),
    });
    let on_score = on
        .schema_projections
        .first()
        .map(|projection| projection.score)
        .unwrap_or(0);
    let shape_component = on
        .schema_projections
        .first()
        .and_then(|projection| projection.components.get("shape_forms").copied())
        .unwrap_or(0);
    let off_score = off
        .schema_projections
        .first()
        .map(|projection| projection.score)
        .unwrap_or(0);
    out.push(Ablation {
        kind: "schema_routing".to_string(),
        target: format!("{}:{}", key, on.schema),
        metric: "shape_forms_component".to_string(),
        on: shape_component,
        off: 0,
        delta: shape_component as i64,
        held_out_checked: on.held_out_blocks,
        held_out_matched: on.held_out_matched,
        verdict: if on.schema != off.schema {
            "changed_schema".to_string()
        } else if shape_component > 0 {
            "useful".to_string()
        } else {
            "neutral_witnessed".to_string()
        },
        witness: format!(
            "hash={hash};schemas={}/{};scores={}/{}",
            on.schema, off.schema, on_score, off_score
        ),
    });
    out
}

pub fn ablate_shape_hints(
    text: &str,
    key: &str,
    hash: &str,
    kind: &str,
    shape_sections: &[SectionRecord],
) -> Vec<Ablation> {
    if shape_sections.is_empty() {
        return Vec::new();
    }
    let on = crate::domain_induct::ingest_book_with_proposals_and_shape(
        text,
        key,
        hash,
        kind,
        None,
        shape_sections,
    );
    let off = crate::domain_induct::ingest_book_with_proposals_and_shape(
        text,
        key,
        hash,
        kind,
        None,
        &[],
    );
    let (Some(on), Some(off)) = (on, off) else {
        return Vec::new();
    };
    shape_hint_ablations(key, hash, &on.evidence, &off.evidence)
}

pub fn ablate_shape_hints_from_baseline(
    text: &str,
    key: &str,
    hash: &str,
    kind: &str,
    shape_sections: &[SectionRecord],
    baseline: &AdmissionEvidence,
) -> Vec<Ablation> {
    if shape_sections.is_empty() {
        return Vec::new();
    }
    let Some(off) = crate::domain_induct::ingest_book_with_proposals_and_shape(
        text,
        key,
        hash,
        kind,
        None,
        &[],
    ) else {
        return Vec::new();
    };
    shape_hint_ablations(key, hash, baseline, &off.evidence)
}

pub fn ablate_proof_derivations(domain_model: &DomainModel) -> Vec<Ablation> {
    use rheo_reason::domain_pack::DomainPack;
    let mut out = Vec::new();
    for domain in &domain_model.domains {
        if domain_model.is_retracted(&domain.id) {
            continue;
        }
        let Ok(on_pack) = DomainPack::parse(&domain.pack_text) else {
            continue;
        };
        let off_text = domain
            .pack_text
            .lines()
            .filter(|line| !line.contains("uses(?x, ?y) :- has_component(?x, ?y)"))
            .collect::<Vec<_>>()
            .join("\n");
        let Ok(off_pack) = DomainPack::parse(&off_text) else {
            continue;
        };
        let mut on = 0u32;
        let mut off = 0u32;
        for relation in domain
            .relations
            .iter()
            .filter(|relation| relation.kind == "has_component")
        {
            if on_pack.derives("uses", &[relation.from.as_str(), relation.to.as_str()]) {
                on += 1;
            }
            if off_pack.derives("uses", &[relation.from.as_str(), relation.to.as_str()]) {
                off += 1;
            }
        }
        out.push(Ablation {
            kind: "proof_derivation".to_string(),
            target: domain.name.clone(),
            metric: "derived_uses".to_string(),
            on,
            off,
            delta: on as i64 - off as i64,
            held_out_checked: 0,
            held_out_matched: 0,
            verdict: if on > off {
                "useful".to_string()
            } else {
                "neutral_witnessed".to_string()
            },
            witness: format!("uses_component_law:on={on};off={off}"),
        });
    }
    out
}

pub fn ablate_form_retrieval(shape_model: &ShapeModel) -> Vec<Ablation> {
    let support = shape_model.support_by_scheme();
    let mut out = Vec::new();
    for (scheme, row) in support {
        let supported = row.get("supported_shapes").copied().unwrap_or(0);
        let cues = crate::form::shape_cues(shape_model, &scheme);
        if supported == 0 && cues.is_empty() {
            continue;
        }
        let cue_count = cues.len() as u32;
        out.push(Ablation {
            kind: "form_retrieval".to_string(),
            target: scheme.clone(),
            metric: "supported_surface_cues".to_string(),
            on: cue_count,
            off: 0,
            delta: cue_count as i64,
            held_out_checked: 0,
            held_out_matched: 0,
            verdict: if supported > 0 && cue_count > 0 {
                "useful".to_string()
            } else {
                "witness_only".to_string()
            },
            witness: format!("supported_shapes={supported};cues={cue_count}"),
        });
    }
    out
}

pub fn scheme_held_out(domain_model: &DomainModel) -> BTreeMap<String, SchemeHeldOut> {
    let mut grouped: BTreeMap<String, (usize, usize, usize, u64, u64)> = BTreeMap::new();
    for evidence in domain_model
        .evidence
        .values()
        .filter(|evidence| evidence.admitted)
    {
        let entry = grouped
            .entry(evidence.schema.clone())
            .or_insert((0, 0, 0, 0, 0));
        entry.0 += 1;
        entry.1 += evidence.held_out_blocks;
        entry.2 += evidence.held_out_matched;
        entry.3 += (evidence.held_out_precision_bps as u64) * evidence.held_out_matched as u64;
        entry.4 += evidence.held_out_matched as u64;
    }
    grouped
        .into_iter()
        .map(
            |(scheme, (sources, blocks, matched, weighted_precision, weight))| {
                let precision_bps = weighted_precision.checked_div(weight).unwrap_or(0) as u32;
                let recall_bps = if blocks == 0 {
                    0
                } else {
                    (matched as u64 * 10_000 / blocks as u64) as u32
                };
                (
                    scheme.clone(),
                    SchemeHeldOut {
                        scheme,
                        sources,
                        held_out_blocks: blocks,
                        held_out_matched: matched,
                        precision_bps,
                        recall_bps,
                    },
                )
            },
        )
        .collect()
}

/// Route deterministic hypotheses for one extracted source through the
/// existing gate. Novel accepted units are applied in memory; acceptance
/// requires the extractor to stay admitted with no held-out regression.
pub fn route_extraction_hypotheses(
    extraction: crate::domain_induct::BookExtraction,
    text: &str,
    input_key: &str,
    hash: &str,
    active_model: Option<&DomainModel>,
) -> (
    crate::domain_induct::BookExtraction,
    Vec<HypothesisDecision>,
    Vec<Ablation>,
) {
    let schema = extraction.evidence.schema.clone();
    let hypotheses = propose_hypotheses(input_key, text, &schema);
    if hypotheses.is_empty() {
        return (extraction, Vec::new(), Vec::new());
    }
    let base_evidence = extraction.evidence.clone();
    let mut decisions = evaluate_hypotheses(&hypotheses, Some(&base_evidence), active_model);
    let mut ablations = Vec::new();
    if !base_evidence.admitted {
        let cause = base_evidence
            .cause
            .clone()
            .unwrap_or_else(|| "auto_not_admitted".to_string());
        for decision in &mut decisions {
            if decision.status == "accepted" {
                decision.status = "rejected".to_string();
                decision.cause = Some(format!("admission:{cause}"));
                decision.witness = "extractor admission gate refused".to_string();
            }
        }
        return (extraction, decisions, ablations);
    }
    let novel: Vec<Hypothesis> = hypotheses
        .iter()
        .filter(|hypothesis| {
            decisions
                .iter()
                .any(|decision| decision.id == hypothesis.id && decision.status == "accepted")
                && !base_evidence.units.iter().any(|unit| {
                    unit.kind == hypothesis.kind
                        && unit.name == hypothesis.name
                        && unit.locator == hypothesis.locator
                })
        })
        .cloned()
        .collect();
    if novel.is_empty() {
        return (extraction, decisions, ablations);
    }
    let units: Vec<StructuredUnit> = novel.iter().map(Hypothesis::unit).collect();
    let outline = crate::doc_outline::outline(text);
    let lines: Vec<&str> = outline.lines.iter().map(String::as_str).collect();
    let before_units = base_evidence.units.len();
    let before_claims = base_evidence.claims;
    let candidate =
        crate::domain_induct::apply_structured_units(extraction.clone(), &lines, hash, &units);
    let after = &candidate.evidence;
    let preserved = after.admitted
        && after.units.len() > before_units
        && after.held_out_precision_bps >= base_evidence.held_out_precision_bps
        && after.held_out_recall_bps >= base_evidence.held_out_recall_bps
        && after.held_out_blocks >= base_evidence.held_out_blocks;
    if preserved {
        for decision in &mut decisions {
            if novel.iter().any(|hypothesis| hypothesis.id == decision.id) {
                decision.witness = format!(
                    "added:units=+{};held_out={}/{};claims={}/{}",
                    after.units.len() - before_units,
                    after.held_out_matched,
                    after.held_out_blocks,
                    after.claims,
                    before_claims
                );
            }
        }
        ablations.push(Ablation {
            kind: "hypothesis_utility".to_string(),
            target: input_key.to_string(),
            metric: "units".to_string(),
            on: after.units.len() as u32,
            off: before_units as u32,
            delta: after.units.len() as i64 - before_units as i64,
            held_out_checked: after.held_out_blocks,
            held_out_matched: after.held_out_matched,
            verdict: "useful".to_string(),
            witness: format!(
                "claims={}/{};proposals_added={}",
                after.claims,
                before_claims,
                after.units.len() - before_units
            ),
        });
        (candidate, decisions, ablations)
    } else {
        let cause = after
            .cause
            .clone()
            .unwrap_or_else(|| "held_out_regression".to_string());
        for decision in &mut decisions {
            if novel.iter().any(|hypothesis| hypothesis.id == decision.id) {
                decision.status = "rejected".to_string();
                decision.cause = Some(format!("extraction_gate:{cause}"));
                decision.witness = "novel proposal rejected by extraction gate".to_string();
            }
        }
        ablations.push(Ablation {
            kind: "hypothesis_utility".to_string(),
            target: input_key.to_string(),
            metric: "units".to_string(),
            on: after.units.len() as u32,
            off: before_units as u32,
            delta: after.units.len() as i64 - before_units as i64,
            held_out_checked: after.held_out_blocks,
            held_out_matched: after.held_out_matched,
            verdict: "rejected".to_string(),
            witness: format!("cause={cause}"),
        });
        (extraction, decisions, ablations)
    }
}

/// Low-support and contested findings are curiosity regions: they invite
/// readers/forms/claims, but never answer without spans.
pub fn finding_curiosity(model: &DomainModel) -> Vec<CuriosityScore> {
    let mut out = Vec::new();
    for finding in model.findings() {
        let (score, reason) = if finding.status == "conflict" {
            (8, "finding_conflict".to_string())
        } else if finding.support <= 1 {
            (3, "low_support_finding".to_string())
        } else {
            continue;
        };
        let mut components = BTreeMap::new();
        components.insert(reason.clone(), score);
        out.push(CuriosityScore {
            source: format!("finding:{}", finding.id),
            score,
            components,
            reasons: vec![format!("{reason}:{}", finding.key)],
            sections: Vec::new(),
            forms_total: 0,
            has_domain: true,
        });
    }
    out.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.source.cmp(&right.source))
    });
    out
}

/// Unmatched/refused questions are curiosity regions for the next learning
/// round; only normalized keys and tokens are recorded, never prose.
pub fn unresolved_curiosity(ledger: &crate::ledger::LearningLedger) -> Vec<CuriosityScore> {
    let mut counts: BTreeMap<String, (Vec<String>, String, usize)> = BTreeMap::new();
    for (query_key, tokens, reason, _model_id) in ledger.unresolved_questions() {
        let entry = counts
            .entry(query_key)
            .or_insert_with(|| (tokens, reason, 0));
        entry.2 += 1;
    }
    counts
        .into_iter()
        .map(|(query_key, (tokens, reason, count))| {
            let score = (5 + count.min(4) as u32).min(9);
            let mut components = BTreeMap::new();
            components.insert("unresolved_question".to_string(), score);
            CuriosityScore {
                source: format!("question:{query_key}"),
                score,
                components,
                reasons: vec![format!(
                    "unresolved_question:{reason};tokens={}",
                    tokens.join("+")
                )],
                sections: Vec::new(),
                forms_total: 0,
                has_domain: false,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{AdmissionEvidence, DOMAIN_TIER_INFERRED, StructuredUnit};
    use crate::learn::TrainInput;
    use std::path::PathBuf;

    fn input(key: &str, text: &str) -> TrainInput {
        TrainInput {
            key: key.to_string(),
            path: PathBuf::from(format!("/tmp/{key}")),
            kind: "library".to_string(),
            content: Ok(text.to_string()),
        }
    }

    fn evidence(source: &str, units: Vec<StructuredUnit>) -> AdmissionEvidence {
        AdmissionEvidence {
            schema: "logic".to_string(),
            schema_projections: Vec::new(),
            source: source.to_string(),
            source_hash: format!("hash-{source}"),
            normative_blocks: units.len(),
            sections: 1,
            relations: 1,
            rules: 1,
            signatures: 0,
            recipes: 0,
            claims: 0,
            references: 0,
            units_total: units.len(),
            replay_checked: units.len(),
            replay_matched: units.len(),
            held_out_blocks: units.len(),
            held_out_matched: units.len(),
            held_out_precision_bps: 10_000,
            held_out_recall_bps: 10_000,
            precision_bps: 10_000,
            consistency_ok: true,
            admitted: true,
            cause: None,
            units,
        }
    }

    #[test]
    fn curiosity_scores_order_uncovered_refused_sources_first() {
        let covered_text =
            "# T\n1.1 One\nTheorem 1.1: Alpha\nBody.\n1.2 Two\nTheorem 1.2: Beta\nBody.\n";
        let uncovered_text =
            "# U\n1.1 One\nRule: alpha(?x) :- beta(?x).\n1.2 Two\nRule: gamma(?x) :- delta(?x).\n";
        let mut shape = ShapeModel::empty();
        let shape_record = crate::model::ShapeRecord::new(
            "theorem",
            BTreeMap::new(),
            json!({"form": "theorem"}),
            vec![crate::model::ShapeProvenance {
                source: "doc:covered".to_string(),
                source_hash: "hash".to_string(),
                kind: "doc".to_string(),
                locator: "line:1".to_string(),
            }],
        );
        shape.upsert(shape_record);
        shape.normalize();
        shape.model_id = shape.compute_id();
        let mut manifest = crate::domain::DomainManifest::default();
        manifest.sources.insert(
            "doc:covered".to_string(),
            crate::domain::DomainTrainedSource {
                path: "covered".to_string(),
                hash: "hash".to_string(),
                kind: "library".to_string(),
                extractor: "x".to_string(),
                candidates: 0,
                promoted: 1,
                quarantined: 0,
                refused: 0,
                refused_causes: BTreeMap::new(),
                auto_admitted: 0,
                auto_quarantined: 0,
                auto_retracted: 0,
                covered_by: 0,
                quarantine_causes: BTreeMap::new(),
                status: "admitted".to_string(),
                held_out_checked: 0,
                held_out_matched: 0,
                ledger_event: None,
            },
        );
        let covered = input("doc:covered", covered_text);
        let uncovered = input("doc:uncovered", uncovered_text);
        let (scores, ordered) = curiosity_order(
            vec![covered.clone(), uncovered.clone()],
            Some(&shape),
            None,
            Some(&manifest),
        );
        assert_eq!(ordered[0].key, "doc:uncovered");
        assert!(scores[0].score > scores[1].score, "{scores:?}");
        assert!(scores[0].components.contains_key("uncovered_forms"));
        assert!(!scores[0].sections.is_empty());
    }

    #[test]
    fn held_out_gate_accepts_unique_pattern_and_rejects_counterexample() {
        let text = "Zcalc\n\n1.1 Results\nTheorem 1.1: Alpha Holds\nAlpha holds for all inputs.\nTheorem 1.2: Beta Holds\nBeta holds for all inputs.\n";
        let hyps = propose_hypotheses("doc:zcalc", text, "mathematics");
        assert!(!hyps.is_empty());
        let role = theory_concept_kind("mathematics", "theorem").to_string();
        let base = evidence(
            "doc:zcalc",
            vec![
                StructuredUnit {
                    kind: "theorem".to_string(),
                    name: "alpha_holds".to_string(),
                    role: role.clone(),
                    section: "results".to_string(),
                    locator: "line:4".to_string(),
                    source_hash: "hash-doc:zcalc".to_string(),
                },
                StructuredUnit {
                    kind: "theorem".to_string(),
                    name: "beta_holds".to_string(),
                    role,
                    section: "results".to_string(),
                    locator: "line:6".to_string(),
                    source_hash: "hash-doc:zcalc".to_string(),
                },
            ],
        );
        let decisions = evaluate_hypotheses(&hyps, Some(&base), None);
        assert!(
            decisions.iter().any(|d| d.status == "accepted"),
            "{decisions:?}"
        );
        let mut conflict_model = DomainModel::empty();
        conflict_model.terms.push(crate::domain::CanonicalTerm {
            id: "term_alpha".to_string(),
            name: "alpha_holds".to_string(),
            kind: "type".to_string(),
            aliases: Vec::new(),
            domains: Vec::new(),
            sources: Vec::new(),
            support: 1,
            kinds: BTreeMap::new(),
        });
        let decisions = evaluate_hypotheses(&hyps, Some(&base), Some(&conflict_model));
        assert!(decisions.iter().any(|d| {
            d.status == "rejected"
                && d.cause
                    .as_deref()
                    .is_some_and(|cause| cause.starts_with("counterexample:term_kind"))
        }));
    }

    #[test]
    fn rejected_pattern_does_not_change_extraction() {
        let text = "Zcalc\n\n1.1 Results\nTheorem 1.1: Alpha Holds\nAlpha holds for all inputs.\nTheorem 1.2: Beta Holds\nBeta holds for all inputs.\n";
        let hyps = propose_hypotheses("doc:zcalc", text, "mathematics");
        let mut model = DomainModel::empty();
        model.terms.push(crate::domain::CanonicalTerm {
            id: "term_alpha".to_string(),
            name: "alpha_holds".to_string(),
            kind: "type".to_string(),
            aliases: Vec::new(),
            domains: Vec::new(),
            sources: Vec::new(),
            support: 1,
            kinds: BTreeMap::new(),
        });
        let decisions = evaluate_hypotheses(&hyps, None, Some(&model));
        assert!(
            decisions
                .iter()
                .all(|decision| decision.status == "rejected")
        );
        assert!(decisions.iter().all(|decision| decision.cause.is_some()));
    }

    #[test]
    fn exchange_record_verifies_and_rejects_domain_semantics() {
        let record = ExchangeRecord::new(
            "shape-model",
            "domain-model",
            "model_abc",
            "shape_hints_to_domain",
            "schema_projections.shape_forms",
            2,
            "doc:one:2 sections",
            vec!["doc:one".to_string()],
            true,
            true,
        );
        record.verify().unwrap();
        let mut bad = record;
        bad.domain_neutral = false;
        assert!(bad.verify().is_err());
    }

    #[test]
    fn scheme_held_out_aggregates_admitted_evidence() {
        let mut model = DomainModel::empty();
        let first = evidence(
            "a",
            vec![StructuredUnit {
                kind: "theorem".to_string(),
                name: "alpha".to_string(),
                role: DOMAIN_TIER_INFERRED.to_string(),
                section: "one".to_string(),
                locator: "line:1".to_string(),
                source_hash: "hash-a".to_string(),
            }],
        );
        let id = first.compute_id();
        model.evidence.insert(id, first);
        let stats = scheme_held_out(&model);
        let logic = stats.get("logic").unwrap();
        assert_eq!(logic.sources, 1);
        assert_eq!(logic.held_out_matched, 1);
        assert_eq!(logic.recall_bps, 10_000);
    }

    #[test]
    fn route_hypothesis_adds_novel_unit_with_useful_ablation() {
        let text = "Rule: alpha(?x) :- beta(?x).\n";
        let hash = crate::session::content_digest(text.as_bytes());
        let book = crate::domain_induct::BookExtraction {
            candidate: crate::domain::DomainCandidate {
                id: "candidate_test".to_string(),
                name: "zcalc".to_string(),
                display: "Zcalc".to_string(),
                kind: "mathematics".to_string(),
                concepts: Vec::new(),
                signatures: Vec::new(),
                laws: vec![crate::domain::DomainLaw {
                    name: "uses_component".to_string(),
                    formula: "uses(?x, ?y) :- has_component(?x, ?y).".to_string(),
                    kind: "rule".to_string(),
                }],
                relations: Vec::new(),
                facts: Vec::new(),
                pack_name: None,
                pack_text: None,
                pack_hash: None,
                tier: crate::domain::DOMAIN_TIER_INFERRED.to_string(),
                scope: crate::domain::DomainScope::Shared,
                status: "quarantined".to_string(),
                cause: None,
                expectation_id: None,
                licensed_quotes: Vec::new(),
                admission: None,
                provenance: vec![crate::domain::DomainProvenance {
                    source: "doc:zcalc".to_string(),
                    source_hash: hash.clone(),
                    kind: "library".to_string(),
                    locator: "lines:1-1".to_string(),
                    license: String::new(),
                }],
            },
            evidence: AdmissionEvidence {
                schema: "mathematics".to_string(),
                schema_projections: Vec::new(),
                source: "doc:zcalc".to_string(),
                source_hash: hash.clone(),
                normative_blocks: 1,
                sections: 1,
                relations: 1,
                rules: 1,
                signatures: 0,
                recipes: 0,
                claims: 0,
                references: 0,
                units_total: 0,
                replay_checked: 0,
                replay_matched: 0,
                held_out_blocks: 1,
                held_out_matched: 1,
                held_out_precision_bps: 10_000,
                held_out_recall_bps: 10_000,
                precision_bps: 10_000,
                consistency_ok: true,
                admitted: true,
                cause: None,
                units: Vec::new(),
            },
            contributions: Vec::new(),
        };
        let role = theory_concept_kind("mathematics", "rule").to_string();
        let mut model = DomainModel::empty();
        let external = evidence(
            "doc:other",
            vec![StructuredUnit {
                kind: "rule".to_string(),
                name: "other_rule".to_string(),
                role: role.clone(),
                section: "one".to_string(),
                locator: "line:1".to_string(),
                source_hash: "hash-doc:other".to_string(),
            }],
        );
        let id = external.compute_id();
        model.evidence.insert(id, external);
        let original = book.clone();
        let (book, decisions, ablations) =
            route_extraction_hypotheses(book, text, "doc:zcalc", &hash, Some(&model));
        assert!(
            decisions
                .iter()
                .any(|decision| decision.status == "accepted"
                    && decision.witness.starts_with("added:")),
            "{decisions:?}"
        );
        assert!(!book.evidence.units.is_empty());
        assert_eq!(book.evidence.claims, 1);
        assert!(
            ablations
                .iter()
                .any(|ablation| ablation.kind == "hypothesis_utility"
                    && ablation.verdict == "useful"
                    && ablation.delta > 0)
        );
        let hypothesis = propose_hypotheses("doc:zcalc", text, "mathematics")
            .into_iter()
            .next()
            .expect("rule hypothesis");
        let mut conflicting = model.clone();
        conflicting.terms.push(crate::domain::CanonicalTerm {
            id: "term_conflict".to_string(),
            name: hypothesis.name.clone(),
            kind: "type".to_string(),
            aliases: Vec::new(),
            domains: Vec::new(),
            sources: Vec::new(),
            support: 1,
            kinds: BTreeMap::new(),
        });
        let (rejected, decisions, _) = route_extraction_hypotheses(
            original.clone(),
            text,
            "doc:zcalc",
            &hash,
            Some(&conflicting),
        );
        assert!(
            decisions
                .iter()
                .all(|decision| decision.status == "rejected")
        );
        assert!(decisions.iter().all(|decision| {
            decision
                .cause
                .as_deref()
                .is_some_and(|cause| cause.starts_with("counterexample:term_kind"))
        }));
        assert_eq!(rejected.evidence.units, original.evidence.units);
        assert_eq!(rejected.evidence.claims, original.evidence.claims);
    }
}
