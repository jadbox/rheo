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
    AdmissionEvidence, Concept, DOMAIN_TIER_INFERRED, DomainCandidate, DomainFact, DomainLaw,
    DomainProvenance, DomainRelation, SchemaProjection, Signature, StructuredUnit, normalize_id,
};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub const MIN_NORMATIVE_BLOCKS: usize = 3;
pub const MIN_SECTIONS: usize = 2;
pub const MIN_HELD_OUT_BPS: u32 = 9_000;
pub const MIN_PRECISION_BPS: u32 = 9_000;
const MAX_CONCEPTS: usize = 512;
const MAX_RELATIONS: usize = 512;
const MAX_SIGNATURES: usize = 128;
const MAX_RECIPES: usize = 80;
const MAX_TERMS: usize = 160;
const MIN_MARKUP_RECIPES: usize = 2;
const MIN_MARKUP_REFERENCES: usize = 6;
const MIN_LANGUAGE_HEADINGS: usize = 2;
const MIN_LANGUAGE_DECLARATIONS: usize = 5;
const MIN_SHELL_PROMPTS: usize = 5;
const MIN_THEORY_CLAIMS: usize = 3;
const MIN_THEORY_HEADINGS: usize = 2;
const MIN_THEORY_DENSITY_BPS: u32 = 10;
const HEADING_CUE_SCORE: u32 = 10;
const MAX_HEADING_CUES: u32 = 8;
const MAX_VOCABULARY_CUES: u32 = 24;
const STRUCTURAL_EVIDENCE_FLOOR: u32 =
    MAX_HEADING_CUES * HEADING_CUE_SCORE + MAX_VOCABULARY_CUES + 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingContribution {
    pub target_schema: String,
    pub relation: String,
    pub term: String,
    pub kind: String,
    pub scope: String,
    pub locator: String,
}

#[derive(Clone)]
pub struct BookExtraction {
    pub candidate: DomainCandidate,
    pub evidence: AdmissionEvidence,
    pub contributions: Vec<PendingContribution>,
}

#[derive(Clone, Debug, Default)]
struct SchemaRoute {
    name: &'static str,
    kind: &'static str,
    role: &'static str,
    role_kind: &'static str,
}

fn route_schema(schema: &str) -> Option<SchemaRoute> {
    let spec = crate::schema::spec(schema)?;
    Some(SchemaRoute {
        name: spec.schema,
        kind: spec.kind,
        role: spec.role,
        role_kind: spec.role_kind,
    })
}

/// Result of the pure auto-admission decision. Training only applies these
/// actions (retract, quarantine, insert expectation, promote, supersede).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoAdmissionPlan {
    pub cause: Option<String>,
    pub retractions: Vec<(String, String)>,
    pub expectation: Option<crate::domain::TypedExpectation>,
    pub supersede: Option<String>,
    pub covered_by: Option<String>,
    pub covered_by_witness: Option<String>,
}

/// Pure decision over candidate + evidence + active model view. No filesystem
/// or report mutation happens here; the same policy is unit-testable in memory.
fn raw_name_tokens(name: &str) -> Vec<String> {
    normalize_id(name)
        .split('_')
        .filter(|token| token.len() >= 3)
        .map(str::to_string)
        .collect()
}

fn name_tokens(name: &str) -> Vec<String> {
    const GENERIC: &[&str] = &[
        "law",
        "laws",
        "legal",
        "logic",
        "formal",
        "mathematics",
        "math",
        "algebra",
        "theory",
        "system",
        "systems",
        "book",
        "volume",
        "guide",
        "learning",
        "introduction",
        "essentials",
        "principles",
        "practice",
        "studies",
        "common",
        "general",
        "basic",
        "basics",
        "advanced",
        "analysis",
    ];
    raw_name_tokens(name)
        .into_iter()
        .filter(|token| !GENERIC.contains(&token.as_str()))
        .collect()
}

fn token_family_match(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let common = left
        .chars()
        .zip(right.chars())
        .take_while(|(a, b)| a == b)
        .count();
    common >= 6
}

/// Pre-v34 lexical witness check retained for verifying historical
/// contributions already persisted with `witness: "name_similar"`. New
/// training uses [`domain_names_similar`] and never emits generic-token
/// matches such as `algebra -> covered_by clifford_algebra`.
pub(crate) fn domain_names_similar_legacy(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let left_all = raw_name_tokens(left);
    let right_all = raw_name_tokens(right);
    left_all.iter().any(|left| {
        right_all
            .iter()
            .any(|right| token_family_match(left, right))
    })
}

pub(crate) fn domain_names_similar(left: &str, right: &str) -> bool {
    if left == right {
        return true;
    }
    let left_specific = name_tokens(left);
    let right_specific = name_tokens(right);
    if left_specific.is_empty() && right_specific.is_empty() {
        let left_all = raw_name_tokens(left);
        let right_all = raw_name_tokens(right);
        return left_all.iter().any(|left| {
            right_all
                .iter()
                .any(|right| token_family_match(left, right))
        });
    }
    if left_specific.is_empty() || right_specific.is_empty() {
        return false;
    }
    left_specific.iter().any(|left| {
        right_specific
            .iter()
            .any(|right| token_family_match(left, right))
    })
}

pub fn plan_auto_admission(
    candidate: &DomainCandidate,
    evidence: &AdmissionEvidence,
    source_key: &str,
    model: &crate::domain::DomainModel,
) -> AutoAdmissionPlan {
    let active = |domain: &&crate::domain::DomainRecord| !model.is_retracted(&domain.id);
    let same_source = |domain: &&crate::domain::DomainRecord| {
        domain
            .admission
            .as_ref()
            .and_then(|id| model.evidence.get(id))
            .is_some_and(|old| old.source == source_key)
    };
    let old_same_name: Vec<&crate::domain::DomainRecord> = model
        .domains
        .iter()
        .filter(active)
        .filter(|domain| domain.name == candidate.name)
        .collect();
    let old_source = old_same_name
        .iter()
        .find(|domain| same_source(domain))
        .map(|domain| domain.id.clone());
    if !evidence.admitted {
        let cause = evidence
            .cause
            .clone()
            .unwrap_or_else(|| "auto_not_admitted".to_string());
        let mut retractions = Vec::new();
        if let Some(old_id) = old_source {
            retractions.push((old_id, format!("auto_retract:{cause}")));
        }
        return AutoAdmissionPlan {
            cause: Some(cause),
            retractions,
            expectation: None,
            supersede: None,
            covered_by: None,
            covered_by_witness: None,
        };
    }
    let named_target = old_same_name
        .iter()
        .copied()
        .find(|domain| !same_source(domain))
        .map(|domain| (domain.id.clone(), "name_exact".to_string()))
        .or_else(|| {
            model.domains.iter().filter(active).find_map(|domain| {
                (!same_source(&domain) && domain_names_similar(&domain.name, &candidate.name))
                    .then(|| (domain.id.clone(), "name_similar".to_string()))
            })
        });
    let duplicate_target = named_target.or_else(|| {
        model.domains.iter().filter(active).find_map(|domain| {
            if same_source(&domain) {
                return None;
            }
            let overlap = crate::domain::evidence_overlap(candidate, evidence, domain, model);
            overlap
                .is_duplicate()
                .then(|| (domain.id.clone(), overlap.witness()))
        })
    });
    if let Some((target_id, witness)) = duplicate_target {
        return AutoAdmissionPlan {
            cause: Some("duplicate_domain".to_string()),
            retractions: Vec::new(),
            expectation: None,
            supersede: None,
            covered_by: Some(target_id),
            covered_by_witness: Some(witness),
        };
    }
    let expectation = router_expectation(candidate, evidence);
    AutoAdmissionPlan {
        cause: if expectation.is_some() {
            None
        } else {
            Some("router_expectation_mismatch".to_string())
        },
        retractions: Vec::new(),
        expectation,
        supersede: old_source,
        covered_by: None,
        covered_by_witness: None,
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
    if let Some(primary) = evidence.schema_projections.first() {
        let mut seen = BTreeSet::new();
        for projection in &evidence.schema_projections {
            if crate::schema::spec(&projection.schema).is_none()
                || !seen.insert(projection.schema.as_str())
                || projection.score == 0
                || projection.score > primary.score
            {
                return Err(format!(
                    "invalid schema projection `{}` (score {})",
                    projection.schema, projection.score
                ));
            }
        }
        if primary.schema != evidence.schema {
            return Err(format!(
                "primary schema projection `{}` disagrees with schema `{}`",
                primary.schema, evidence.schema
            ));
        }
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
    let held_out_bps =
        (evidence.held_out_matched as u64 * 10_000 / evidence.held_out_blocks as u64) as u32;
    if held_out_bps < MIN_HELD_OUT_BPS {
        return Err(format!(
            "held-out prediction {held_out_bps} bps < {MIN_HELD_OUT_BPS}"
        ));
    }
    if evidence.held_out_precision_bps > 0 && evidence.held_out_precision_bps < MIN_HELD_OUT_BPS {
        return Err(format!(
            "held-out precision {} bps < {MIN_HELD_OUT_BPS}",
            evidence.held_out_precision_bps
        ));
    }
    if evidence.held_out_recall_bps > 0 && evidence.held_out_recall_bps < MIN_HELD_OUT_BPS {
        return Err(format!(
            "held-out recall {} bps < {MIN_HELD_OUT_BPS}",
            evidence.held_out_recall_bps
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

pub fn router_expectation(
    candidate: &DomainCandidate,
    admission: &AdmissionEvidence,
) -> Option<crate::domain::TypedExpectation> {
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

fn select_holdout_sections(sections: &BTreeSet<String>) -> BTreeSet<String> {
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

fn syntax_lead_token(text: &str) -> Option<String> {
    let trimmed = strip_declaration_prefixes(text.trim_start_matches('#').trim_start());
    let token = trimmed
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .next()
        .unwrap_or("");
    (token.len() >= 2
        && token
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_lowercase()))
    .then(|| token.to_ascii_lowercase())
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
    source_kind: String,
    normative_sections: BTreeSet<String>,
    normative_blocks: usize,
    recipes: usize,
    conflict: bool,
    explicit_rules: usize,
    claims: usize,
    references: usize,
    notes: Vec<String>,
    contributions: Vec<PendingContribution>,
    holdout_sections: BTreeSet<String>,
    facts: Vec<DomainFact>,
    extra_laws: Vec<DomainLaw>,
}

impl Builder {
    fn new(
        head: String,
        route: SchemaRoute,
        source: String,
        source_hash: String,
        license: String,
        source_kind: &str,
    ) -> Self {
        Self {
            display: head.replace('_', " "),
            head,
            route,
            source,
            source_hash,
            license,
            source_kind: source_kind.to_string(),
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
                self.notes
                    .push(format!("{name}: {} vs {kind}", existing.kind));
            }
            return;
        }
        self.concepts.insert(name.clone(), Concept { name, kind });
    }

    fn add_fact(&mut self, pred: &str, args: Vec<String>) {
        let pred = normalize_id(pred);
        let args: Vec<String> = args
            .into_iter()
            .map(|arg| normalize_id(&arg))
            .filter(|arg| !arg.is_empty())
            .collect();
        if pred.is_empty() || args.is_empty() || self.facts.len() >= 256 {
            return;
        }
        let fact = DomainFact { pred, args };
        if !self.facts.contains(&fact) {
            self.facts.push(fact);
        }
    }

    fn add_relation(&mut self, kind: &str, from: &str, to: &str) {
        let kind = normalize_id(kind);
        let from = normalize_id(from);
        let to = normalize_id(to);
        if kind.is_empty()
            || from.is_empty()
            || to.is_empty()
            || self.relations.len() >= MAX_RELATIONS
        {
            return;
        }
        self.relations.insert(
            (kind.clone(), from.clone(), to.clone()),
            DomainRelation { kind, from, to },
        );
    }

    fn add_unit(&mut self, kind: &str, name: &str, role: &str, section: &str, line: usize) {
        self.add_unit_span(kind, name, role, section, line, line);
    }

    fn add_unit_span(
        &mut self,
        kind: &str,
        name: &str,
        role: &str,
        section: &str,
        start_line: usize,
        end_line: usize,
    ) {
        let name = normalize_id(name);
        if name.is_empty() || name.len() > 96 || self.units.len() >= 512 {
            return;
        }
        let end_line = end_line.max(start_line);
        let locator = if end_line > start_line {
            format!("line:{start_line}-{end_line}")
        } else {
            format!("line:{start_line}")
        };
        self.units.push(StructuredUnit {
            kind: kind.to_string(),
            name,
            role: role.to_string(),
            section: normalize_id(section),
            locator,
            source_hash: self.source_hash.clone(),
        });
    }

    fn add_required_concept(&mut self, name: &str, kind: &str) {
        let name = normalize_id(name);
        let kind = normalize_id(kind);
        if name.is_empty() || kind.is_empty() {
            return;
        }
        if let Some(existing) = self.concepts.get(&name) {
            if existing.kind != kind {
                self.conflict = true;
                self.notes
                    .push(format!("{name}: {} vs {kind}", existing.kind));
            }
            return;
        }
        self.concepts.insert(name.clone(), Concept { name, kind });
    }

    fn add_contract_contribution(&mut self, name: &str, line: usize) {
        if self.contributions.len() >= 32
            || self.contributions.iter().any(|contribution| {
                contribution.relation == "implements_contract" && contribution.term == name
            })
        {
            return;
        }
        self.contributions.push(PendingContribution {
            target_schema: "language".to_string(),
            relation: "implements_contract".to_string(),
            term: name.to_string(),
            kind: "function".to_string(),
            scope: "signature".to_string(),
            locator: format!("line:{line}"),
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
        let head = normalize_id(&self.head);
        let role = normalize_id(self.route.role);
        let role_kind = self.route.role_kind;
        self.add_required_concept("uses", "relation");
        self.add_required_concept("has_component", "relation");
        self.add_required_concept(&role, role_kind);
        if !head.is_empty() && !role.is_empty() {
            self.relations.insert(
                ("has_component".to_string(), head.clone(), role.clone()),
                DomainRelation {
                    kind: "has_component".to_string(),
                    from: head,
                    to: role,
                },
            );
        }
    }

    fn finish(mut self, lines: &[&str]) -> BookExtraction {
        let head = self.head.clone();
        let kind = self.route.kind;
        self.add_required_concept(&head, kind);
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
        // Held-out sections are chosen before extraction by each reader. The
        // predictor learns only from non-held-out units; held-out units never
        // contribute to the training map.
        let section_set: BTreeSet<String> = self
            .normative_sections
            .iter()
            .map(|section| normalize_id(section))
            .collect();
        let mut held_out_sections: BTreeSet<String> = self
            .holdout_sections
            .intersection(&section_set)
            .cloned()
            .collect();
        if held_out_sections.is_empty() {
            held_out_sections = select_holdout_sections(&section_set);
        }
        let observed_kind = |unit: &StructuredUnit| -> String {
            self.concepts
                .get(&unit.name)
                .map(|concept| concept.kind.clone())
                .unwrap_or_else(|| unit.role.clone())
        };
        let mut training_concepts: BTreeMap<String, String> = BTreeMap::new();
        let mut bucket_kinds: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
        let mut syntax_kinds: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
        for unit in &self.units {
            if held_out_sections.contains(&unit.section) {
                continue;
            }
            let kind = observed_kind(unit);
            if kind.is_empty() {
                continue;
            }
            training_concepts
                .entry(unit.name.clone())
                .or_insert_with(|| kind.clone());
            *bucket_kinds
                .entry(unit.kind.clone())
                .or_default()
                .entry(kind.clone())
                .or_default() += 1;
            let text = parse_locator(&unit.locator)
                .and_then(|(start, end)| {
                    (start > 0 && end <= lines.len() && end >= start)
                        .then(|| lines[start - 1..end].join(" "))
                })
                .unwrap_or_default();
            if let Some(lead) = syntax_lead_token(&text) {
                *syntax_kinds
                    .entry(lead)
                    .or_default()
                    .entry(kind.clone())
                    .or_default() += 1;
            }
        }
        let training_kinds: BTreeSet<String> = training_concepts.values().cloned().collect();
        let predict_kind = |unit: &StructuredUnit| -> Option<String> {
            if let Some(kind) = training_concepts.get(&unit.name) {
                return Some(kind.clone());
            }
            if unit.kind != "term" {
                if let Some(by_kind) = bucket_kinds.get(&unit.kind) {
                    let mut best: Option<(String, u32)> = None;
                    for (kind, count) in by_kind {
                        if best.as_ref().is_none_or(|(best_kind, best_count)| {
                            count > best_count || (count == best_count && kind < best_kind)
                        }) {
                            best = Some((kind.clone(), *count));
                        }
                    }
                    let kind = best?.0;
                    return training_kinds.contains(&kind).then_some(kind);
                }
                if matches!(self.route.name, "logic" | "mathematics" | "law" | "system")
                    && matches!(
                        unit.kind.as_str(),
                        "definition"
                            | "axiom"
                            | "theorem"
                            | "lemma"
                            | "proposition"
                            | "corollary"
                            | "rule"
                            | "section"
                            | "article"
                            | "chapter"
                            | "part"
                    )
                {
                    let kind = theory_concept_kind(self.route.name, &unit.kind);
                    return training_kinds.contains(kind).then(|| kind.to_string());
                }
                return None;
            }
            let text = parse_locator(&unit.locator)
                .and_then(|(start, end)| {
                    (start > 0 && end <= lines.len() && end >= start)
                        .then(|| lines[start - 1..end].join(" "))
                })
                .unwrap_or_default();
            if let Some(lead) = syntax_lead_token(&text)
                && let Some(by_kind) = syntax_kinds.get(&lead)
            {
                let mut best: Option<(String, u32)> = None;
                for (kind, count) in by_kind {
                    if best.as_ref().is_none_or(|(best_kind, best_count)| {
                        count > best_count || (count == best_count && kind < best_kind)
                    }) {
                        best = Some((kind.clone(), *count));
                    }
                }
                if let Some((kind, _)) = best
                    && training_kinds.contains(&kind)
                {
                    return Some(kind);
                }
            }
            let context = format!("{} {}", unit.section, unit.name);
            let kind = crate::schema::heading_kind(&context, self.route.name);
            training_kinds.contains(&kind).then_some(kind)
        };
        let mut held_out_blocks = 0usize;
        let mut held_out_matched = 0usize;
        let mut held_out_predicted = 0usize;
        for unit in &self.units {
            if !held_out_sections.contains(&unit.section) {
                continue;
            }
            held_out_blocks += 1;
            let truth = observed_kind(unit);
            let prediction = predict_kind(unit);
            if prediction.is_some() {
                held_out_predicted += 1;
            }
            if replay_unit(unit, lines) && prediction.as_deref() == Some(truth.as_str()) {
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
        let held_out_precision_bps = if held_out_predicted == 0 {
            0
        } else {
            (held_out_matched as u64 * 10_000 / held_out_predicted as u64) as u32
        };
        let held_out_recall_bps = held_out_bps;
        let precision_bps = replay_bps
            .min(held_out_precision_bps)
            .min(held_out_recall_bps);
        let mut cause = None;
        if self.head.is_empty() {
            cause = Some("untyped_domain_head".to_string());
        } else if self.normative_blocks < MIN_NORMATIVE_BLOCKS {
            cause = Some("insufficient_normative_blocks".to_string());
        } else if self.normative_sections.len() < MIN_SECTIONS {
            cause = Some("insufficient_sections".to_string());
        } else if self.relations.is_empty()
            || (self.explicit_rules == 0
                && self.signatures.len() + self.recipes < 2
                && self.claims < MIN_THEORY_CLAIMS
                && self.references < MIN_MARKUP_REFERENCES)
        {
            cause = Some("no_typed_theory".to_string());
        } else if self.units.is_empty() || replay_matched != self.units.len() {
            cause = Some("replay_failed".to_string());
        } else if held_out_blocks == 0 {
            cause = Some("held_out_unchecked".to_string());
        } else if precision_bps < MIN_PRECISION_BPS {
            cause = Some("below_precision_target".to_string());
        } else if self.conflict {
            cause = Some(format!(
                "concept_kind_conflict{}",
                if self.notes.is_empty() {
                    String::new()
                } else {
                    format!(":{}", self.notes.join("|"))
                }
            ));
        }
        let admitted = cause.is_none();
        let claim_rule = usize::from(self.claims > 0);
        if claim_rule > 0 {
            self.add_required_concept("asserted_claim", "relation");
        }
        let units_total = self.units.len();
        let extra_rule_count = self
            .extra_laws
            .iter()
            .filter(|law| law.kind == "rule")
            .count();
        let mut evidence = AdmissionEvidence {
            schema: self.route.name.to_string(),
            schema_projections: Vec::new(),
            source: self.source.clone(),
            source_hash: self.source_hash.clone(),
            normative_blocks: self.normative_blocks,
            sections: self.normative_sections.len(),
            relations: self.relations.len(),
            rules: 1 + self.explicit_rules + claim_rule + extra_rule_count,
            signatures: self.signatures.len(),
            recipes: self.recipes,
            claims: self.claims,
            references: self.references,
            units_total,
            replay_checked: units_total,
            replay_matched,
            held_out_blocks,
            held_out_matched,
            held_out_precision_bps,
            held_out_recall_bps,
            precision_bps,
            consistency_ok: !self.conflict,
            admitted,
            cause: cause.clone(),
            units: self.units.clone(),
        };
        evidence.seal();
        let mut laws = vec![DomainLaw {
            name: "uses_component".to_string(),
            formula: "uses(?x, ?y) :- has_component(?x, ?y).".to_string(),
            kind: "rule".to_string(),
        }];
        if claim_rule > 0 {
            laws.push(DomainLaw {
                name: "asserted_claim".to_string(),
                formula: "asserted_claim(?x, ?y) :- asserts(?x, ?y).".to_string(),
                kind: "rule".to_string(),
            });
        }
        laws.extend(self.extra_laws);
        let evidence_id = evidence.compute_id();
        let mut candidate = DomainCandidate {
            id: String::new(),
            name: self.head.clone(),
            display: self.display.clone(),
            kind: self.route.kind.to_string(),
            concepts: self.concepts.into_values().collect(),
            signatures: self.signatures.into_values().collect(),
            laws,
            relations: self.relations.into_values().collect(),
            facts: self.facts,
            pack_name: None,
            pack_text: None,
            pack_hash: None,
            tier: DOMAIN_TIER_INFERRED.to_string(),
            scope: crate::domain::DomainScope::Shared,
            status: "quarantined".to_string(),
            cause: cause.clone(),
            expectation_id: None,
            licensed_quotes: Vec::new(),
            admission: Some(evidence_id),
            provenance: vec![DomainProvenance {
                source: self.source.clone(),
                source_hash: self.source_hash.clone(),
                kind: self.source_kind.clone(),
                locator: format!("lines:1-{}", lines.len()),
                license: self.license.clone(),
            }],
        };
        crate::domain::seal_candidate(&mut candidate);
        BookExtraction {
            candidate,
            evidence,
            contributions: self.contributions,
        }
    }
}

pub(crate) fn replay_unit(unit: &StructuredUnit, lines: &[&str]) -> bool {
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
            !raw.is_empty()
                && (lower.contains(&raw) || normalize_id(&block).contains(&normalize_id(&raw)))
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

pub(crate) fn parse_locator(locator: &str) -> Option<(usize, usize)> {
    let rest = locator.strip_prefix("line:")?;
    if let Some((start, end)) = rest.split_once('-') {
        let start = start.parse::<usize>().ok()?;
        let end = end.parse::<usize>().ok()?;
        return (start > 0 && end >= start).then_some((start, end));
    }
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

struct StructuralCounts {
    declarations: u32,
    prompts: u32,
    references: u32,
    lines: u32,
}

struct Detection {
    schema: String,
    projections: Vec<SchemaProjection>,
}

fn strip_declaration_prefixes(mut line: &str) -> &str {
    loop {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("pub(")
            && let Some(close) = rest.find(')')
        {
            line = &rest[close + 1..];
            continue;
        }
        let stripped = ["pub ", "async ", "unsafe ", "export "]
            .iter()
            .find_map(|prefix| trimmed.strip_prefix(prefix));
        if let Some(rest) = stripped {
            line = rest;
        } else {
            return trimmed;
        }
    }
}

fn is_page_language_declaration(raw: &str) -> bool {
    let line = strip_declaration_prefixes(raw);
    if let Some(rest) = line
        .strip_prefix("fn ")
        .or_else(|| line.strip_prefix("func "))
    {
        let rest = if line.starts_with("func ") && rest.trim_start().starts_with('(') {
            let rest = rest.trim_start();
            rest.find(')')
                .map(|close| rest[close + 1..].trim_start())
                .unwrap_or(rest)
        } else {
            rest.trim_start()
        };
        let (ident, after) = crate::doc_outline::code_ident_after(rest);
        return !ident.is_empty()
            && ident
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            && after.contains('(');
    }
    if let Some(rest) = line.strip_prefix("function ") {
        let (ident, after) = crate::doc_outline::code_ident_after(rest);
        if ident.is_empty()
            || !ident
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            || !after.contains('(')
        {
            return false;
        }
        let after_params = after
            .split_once(')')
            .map(|(_, tail)| tail.trim_start())
            .unwrap_or("");
        return after_params.starts_with('{') || after_params.starts_with("=>");
    }
    for prefix in ["const ", "let ", "var "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            let (ident, after) = crate::doc_outline::code_ident_after(rest);
            return !ident.is_empty()
                && ident
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
                && (after.starts_with('=') || after.starts_with(':'));
        }
    }
    if let Some(rest) = line
        .strip_prefix("struct ")
        .or_else(|| line.strip_prefix("enum "))
    {
        let (ident, after) = crate::doc_outline::code_ident_after(rest);
        return !ident.is_empty()
            && ident
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            && (after.is_empty()
                || after.starts_with(['{', '(', ';', '<'])
                || after.starts_with("where "));
    }
    if let Some(rest) = line.strip_prefix("package ") {
        let (ident, after) = crate::doc_outline::code_ident_after(rest);
        return !ident.is_empty()
            && ident
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            && (after.is_empty() || after.starts_with(';') || after.starts_with("//"));
    }
    if let Some(rest) = line.strip_prefix("type ") {
        let (ident, after) = crate::doc_outline::code_ident_after(rest);
        return !ident.is_empty()
            && ident
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            && (after.starts_with(['=', '{'])
                || ["struct", "interface", "class", "enum", "alias"]
                    .iter()
                    .any(|keyword| {
                        after
                            .strip_prefix(keyword)
                            .is_some_and(|tail| tail.is_empty() || tail.starts_with(' '))
                    }));
    }
    if let Some(rest) = line.strip_prefix("interface ") {
        let (ident, after) = crate::doc_outline::code_ident_after(rest);
        return !ident.is_empty()
            && ident
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            && (after.starts_with('{')
                || after.starts_with("extends ")
                || after.starts_with("implements "));
    }
    false
}

fn reference_element_at(line: &str, following: Option<&str>) -> Option<String> {
    let tag = line.trim();
    if tag.len() < 2
        || tag.len() > 24
        || !tag.chars().next().is_some_and(|ch| ch.is_ascii_lowercase())
        || !tag
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-')
    {
        return None;
    }
    let following = following?.trim_start();
    let syntax = format!("<{tag}");
    let after = following.strip_prefix(&syntax)?;
    if after.starts_with('>')
        || after.starts_with(' ')
        || after.starts_with('/')
        || after.starts_with(" .")
    {
        Some(tag.to_string())
    } else {
        None
    }
}

fn structural_counts(outline: &crate::doc_outline::Outline, lines: &[&str]) -> StructuralCounts {
    let mut counts = StructuralCounts {
        declarations: 0,
        prompts: 0,
        references: 0,
        lines: lines.len().min(u32::MAX as usize) as u32,
    };
    for (index, raw) in lines.iter().enumerate() {
        let line_no = index + 1;
        if outline.line_in_code_region(line_no)
            && !outline.line_in_recipe(line_no)
            && is_page_language_declaration(raw)
        {
            counts.declarations = counts.declarations.saturating_add(1);
        }
        if raw.trim_start().starts_with("$ ") {
            counts.prompts = counts.prompts.saturating_add(1);
        }
        if reference_element_at(raw, lines.get(index + 1).copied()).is_some() {
            counts.references = counts.references.saturating_add(1);
        }
    }
    counts
}

fn theory_outline_counts(outline: &crate::doc_outline::Outline) -> (u32, u32) {
    let claims = outline
        .theory_blocks
        .iter()
        .filter(|block| block.claim)
        .count() as u32;
    let headings = outline.numbered_headings.len() as u32
        + outline
            .theory_blocks
            .iter()
            .filter(|block| {
                !block.claim && matches!(block.kind.as_str(), "article" | "chapter" | "part")
            })
            .count() as u32;
    (claims, headings)
}

fn theory_block_cue_count(outline: &crate::doc_outline::Outline, schema: &str) -> u32 {
    outline
        .theory_blocks
        .iter()
        .filter(|block| match schema {
            "logic" => matches!(
                block.kind.as_str(),
                "proposition" | "corollary" | "theorem" | "lemma"
            ),
            "mathematics" => matches!(
                block.kind.as_str(),
                "theorem" | "lemma" | "definition" | "rule"
            ),
            "law" => matches!(block.kind.as_str(), "article" | "section"),
            _ => false,
        })
        .count() as u32
}

fn theory_density_bps(outline: &crate::doc_outline::Outline, lines: u32) -> u32 {
    let (claims, headings) = theory_outline_counts(outline);
    claims
        .saturating_add(headings)
        .saturating_mul(10_000)
        .checked_div(lines)
        .unwrap_or(0)
}

fn schema_supported(
    schema: &str,
    recipes: u32,
    markdown_book: bool,
    counts: &StructuralCounts,
    outline: &crate::doc_outline::Outline,
) -> bool {
    match schema {
        "markup" => {
            recipes >= MIN_MARKUP_RECIPES as u32
                || counts.references >= MIN_MARKUP_REFERENCES as u32
        }
        "language" => markdown_book || counts.declarations >= MIN_LANGUAGE_DECLARATIONS as u32,
        "shell" => counts.prompts >= MIN_SHELL_PROMPTS as u32,
        "logic" | "mathematics" | "law" | "system" => {
            let (claims, headings) = theory_outline_counts(outline);
            claims >= MIN_THEORY_CLAIMS as u32
                && headings >= MIN_THEORY_HEADINGS as u32
                && theory_density_bps(outline, counts.lines) >= MIN_THEORY_DENSITY_BPS
        }
        _ => false,
    }
}

fn detect_schema(
    outline: &crate::doc_outline::Outline,
    lines: &[&str],
    shape_sections: &[crate::learn::SectionRecord],
) -> Option<Detection> {
    let recipes = outline.recipes.len().min(u32::MAX as usize) as u32;
    let counts = structural_counts(outline, lines);
    let markdown_book =
        outline.markdown_headings.len() >= MIN_LANGUAGE_HEADINGS && outline.has_fences();
    if ![
        "markup",
        "language",
        "shell",
        "logic",
        "mathematics",
        "law",
        "system",
    ]
    .iter()
    .any(|schema| schema_supported(schema, recipes, markdown_book, &counts, outline))
    {
        return None;
    }
    let vocabulary = crate::schema::detect_vocabulary(lines);
    let shape_forms: u32 = shape_sections
        .iter()
        .flat_map(|section| section.forms.values())
        .fold(0usize, |sum, count| sum.saturating_add(*count))
        .min(u32::MAX as usize) as u32;
    let mut titles: Vec<String> = outline
        .markdown_headings
        .iter()
        .map(|heading| heading.title.to_ascii_lowercase())
        .collect();
    titles.extend(
        page_headings(lines)
            .into_iter()
            .map(|(_, title)| title.to_ascii_lowercase()),
    );
    titles.extend(
        outline
            .numbered_headings
            .iter()
            .map(|heading| heading.title.to_ascii_lowercase()),
    );
    titles.extend(
        outline
            .theory_blocks
            .iter()
            .filter(|block| !block.title.is_empty())
            .map(|block| block.title.to_ascii_lowercase()),
    );
    let mut projections = Vec::new();
    for spec in &crate::schema::SCHEMAS {
        let schema = spec.schema;
        let cues = vocabulary.get(schema).cloned().unwrap_or_default();
        let mut components: BTreeMap<String, u32> = BTreeMap::new();
        let density_bps = match schema {
            "markup" => {
                if recipes > 0 {
                    components.insert("recipes".to_string(), recipes);
                }
                if counts.references > 0 {
                    components.insert("reference_entries".to_string(), counts.references);
                }
                recipes
                    .saturating_add(counts.references)
                    .saturating_mul(10_000)
                    .checked_div(counts.lines)
                    .unwrap_or(0)
            }
            "language" => {
                if counts.declarations > 0 {
                    components.insert("declarations".to_string(), counts.declarations);
                }
                if markdown_book {
                    components.insert("markdown_book".to_string(), 1);
                }
                counts
                    .declarations
                    .saturating_mul(10_000)
                    .checked_div(counts.lines)
                    .unwrap_or(0)
            }
            "shell" => {
                if counts.prompts > 0 {
                    components.insert("prompts".to_string(), counts.prompts);
                }
                counts
                    .prompts
                    .saturating_mul(10_000)
                    .checked_div(counts.lines)
                    .unwrap_or(0)
            }
            "logic" | "mathematics" | "law" | "system" => {
                let (claims, headings) = theory_outline_counts(outline);
                if claims > 0 {
                    components.insert("claims".to_string(), claims);
                }
                if headings > 0 {
                    components.insert("structural_headings".to_string(), headings);
                }
                theory_density_bps(outline, counts.lines)
            }
            _ => 0,
        };
        if density_bps > 0 {
            components.insert("structural_density_bps".to_string(), density_bps);
        }
        let supported = schema_supported(schema, recipes, markdown_book, &counts, outline);
        let structural_score = if supported {
            STRUCTURAL_EVIDENCE_FLOOR.saturating_add(density_bps)
        } else {
            0
        };
        let headings = crate::schema::heading_cue_hits(&titles, schema);
        let block_cues = theory_block_cue_count(outline, schema);
        if headings > 0 {
            components.insert("normative_headings".to_string(), headings);
        }
        if block_cues > 0 {
            components.insert("theory_block_cues".to_string(), block_cues);
        }
        if shape_forms > 0 {
            components.insert("shape_forms".to_string(), shape_forms);
        }
        if !cues.is_empty() {
            components.insert("vocabulary_cues".to_string(), cues.len() as u32);
        }
        let heading_score = headings
            .min(MAX_HEADING_CUES)
            .saturating_add(block_cues.min(MAX_HEADING_CUES))
            .saturating_mul(HEADING_CUE_SCORE);
        let vocabulary_score = (cues.len() as u32).min(MAX_VOCABULARY_CUES);
        let score = structural_score
            .saturating_add(heading_score)
            .saturating_add(vocabulary_score);
        if score > 0 {
            projections.push(SchemaProjection {
                schema: schema.to_string(),
                score,
                components,
                cues,
            });
        }
    }
    projections.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.schema.cmp(&right.schema))
    });
    let primary = projections.first()?;
    if !schema_supported(&primary.schema, recipes, markdown_book, &counts, outline) {
        return None;
    }
    Some(Detection {
        schema: primary.schema.clone(),
        projections,
    })
}

fn apply_detection(mut extraction: BookExtraction, detection: &Detection) -> BookExtraction {
    extraction.evidence.schema = detection.schema.clone();
    extraction.evidence.schema_projections = detection.projections.clone();
    extraction.evidence.seal();
    extraction.candidate.admission = Some(extraction.evidence.compute_id());
    crate::domain::seal_candidate(&mut extraction.candidate);
    extraction
}

/// Detect and extract a structured book. `None` means no structured schema
/// matched; existing prose extraction remains in charge.
pub fn ingest_book(text: &str, key: &str, hash: &str, source_kind: &str) -> Option<BookExtraction> {
    ingest_book_with_proposals(text, key, hash, source_kind, None)
}

fn page_headings(lines: &[&str]) -> Vec<(usize, String)> {
    let numbered = Regex::new(r"^(\d+(?:\.\d+)+)\.?\s+(.+)$").unwrap();
    let title_like = Regex::new(r"^[A-Z][A-Za-z0-9 ,&'!?-]{2,60}$").unwrap();
    let mut by_number: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for (index, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        if let Some(caps) = numbered.captures(line) {
            if line.contains("CHAPTER") || line.contains("SECTION") || line.len() > 80 {
                continue;
            }
            let number = caps[1].to_string();
            let mut title = caps[2].trim().to_string();
            if let Some((head, tail)) = title.rsplit_once(' ')
                && !tail.is_empty()
                && tail.chars().all(|ch| ch.is_ascii_digit())
            {
                title = head.trim().to_string();
            }
            if title.len() >= 3 {
                by_number.insert(number, (index + 1, title));
            }
        }
    }
    let mut out: Vec<(usize, String)> = by_number.into_values().collect();
    for index in 0..lines.len() {
        if index == 0 || !lines[index - 1].trim().starts_with("=== page") {
            continue;
        }
        let title = lines[index].trim();
        if !title_like.is_match(title)
            || title.starts_with("This page")
            || title.starts_with("Filename:")
            || title.starts_with("Chapter")
            || title.starts_with("Figure")
            || title.starts_with("Table")
            || title.starts_with("The Rust")
        {
            continue;
        }
        let mut next = index + 1;
        while next < lines.len() && lines[next].trim().is_empty() {
            next += 1;
        }
        if next >= lines.len() {
            continue;
        }
        let following = lines[next].trim();
        if following.len() < 25 || !following.contains(' ') {
            continue;
        }
        out.push((index + 1, title.to_string()));
    }
    out.sort_by_key(|(line, _)| *line);
    let mut seen = BTreeSet::new();
    out.retain(|(_, title)| seen.insert(normalize_id(title)));
    out
}

fn extract_page_language_book(
    head: String,
    route: SchemaRoute,
    key: &str,
    hash: &str,
    license: String,
    source_kind: &str,
    outline: &crate::doc_outline::Outline,
) -> BookExtraction {
    let lines: Vec<&str> = outline.lines.iter().map(String::as_str).collect();
    let mut builder = Builder::new(
        head,
        route,
        key.to_string(),
        hash.to_string(),
        license,
        source_kind,
    );
    let headings = page_headings(&lines);
    let heading_sections: BTreeSet<String> = headings
        .iter()
        .filter_map(|(_, title)| {
            let term = normalize_id(title);
            (!term.is_empty() && term.len() <= 80 && !reserved_term(&term)).then_some(term)
        })
        .collect();
    builder.holdout_sections = select_holdout_sections(&heading_sections);
    let mut terms: BTreeSet<String> = BTreeSet::new();
    let mut heading_lines: Vec<(usize, String)> = Vec::new();
    for (line, title) in &headings {
        let term = normalize_id(title);
        if term.is_empty() || term.len() > 80 || term == builder.head || reserved_term(&term) {
            continue;
        }
        let kind = tech_heading_kind(title, "language");
        if terms.insert(term.clone()) && terms.len() <= MAX_TERMS {
            builder.add_concept(&term, &kind);
            builder.add_relation("has_component", &builder.head.clone(), &term);
            builder.add_unit("term", &term, &kind, &term, *line);
        }
        add_cue_roles(&mut builder, title, &term, *line);
        builder.normative_blocks += 1;
        builder.normative_sections.insert(term.clone());
        heading_lines.push((*line, term));
    }
    let head_for_section = builder.head.clone();
    let section_for = |line: usize| -> String {
        heading_lines
            .iter()
            .rev()
            .find(|(heading_line, _)| *heading_line <= line)
            .map(|(_, term)| term.clone())
            .unwrap_or_else(|| head_for_section.clone())
    };
    let shell_prompt = Regex::new(r"^\$\s+([A-Za-z_][A-Za-z0-9_.-]*)").unwrap();
    let option_re = Regex::new(r"(?:^|\s)(--?[A-Za-z][A-Za-z0-9-]*)").unwrap();
    let mut contribution_terms: BTreeSet<String> = BTreeSet::new();
    let mut option_terms: BTreeSet<String> = BTreeSet::new();
    for (index, raw) in lines.iter().enumerate() {
        let trimmed = raw.trim();
        if shell_prompt.captures(trimmed).is_some() {
            if let Some(caps) = shell_prompt.captures(trimmed) {
                let cmd = normalize_id(caps.get(1).map(|m| m.as_str()).unwrap_or(""));
                if cmd.len() >= 2
                    && cmd.len() <= 40
                    && !reserved_term(&cmd)
                    && contribution_terms.insert(cmd.clone())
                    && builder.contributions.len() < 32
                {
                    builder.contributions.push(PendingContribution {
                        target_schema: "shell".to_string(),
                        relation: "invokes_command".to_string(),
                        term: cmd,
                        kind: "operation".to_string(),
                        scope: "instance".to_string(),
                        locator: format!("line:{}", index + 1),
                    });
                }
            }
            for caps in option_re.captures_iter(trimmed) {
                let opt = normalize_id(caps.get(1).map(|m| m.as_str()).unwrap_or(""));
                if opt.len() >= 2
                    && opt.len() <= 32
                    && !reserved_term(&opt)
                    && option_terms.insert(opt.clone())
                    && builder.contributions.len() < 32
                {
                    builder.contributions.push(PendingContribution {
                        target_schema: "shell".to_string(),
                        relation: "uses_term".to_string(),
                        term: opt,
                        kind: "option".to_string(),
                        scope: "instance".to_string(),
                        locator: format!("line:{}", index + 1),
                    });
                }
            }
        }
    }
    let fn_re =
        Regex::new(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(([^)]*)\)\s*(?:->\s*([A-Za-z0-9_:<>]+))?")
            .unwrap();
    let func_re =
        Regex::new(r"^\s*func\s+(?:\([^)]*\)\s*)?([A-Za-z_][A-Za-z0-9_]*)\s*\(([^)]*)\)").unwrap();
    let function_re = Regex::new(
        r"^\s*(?:(?:export|default|async)\s+)*function\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(([^)]*)\)",
    )
    .unwrap();
    // Local `let`/`var` bindings are implementation names, not domain terms;
    // keeping them caused false kind conflicts with functions/types of the
    // same book (for example a local `let result` vs a `type Result`).
    let variable_re = Regex::new(
        r"^\s*(?:(?:export|default)\s+)*(?:const|static)\s+([A-Za-z_][A-Za-z0-9_]*)\s*(?::[^=]+)?=",
    )
    .unwrap();
    let type_re =
        Regex::new(r"^\s*(?:pub\s+)?(?:struct|enum|type|interface)\s+([A-Za-z_][A-Za-z0-9_]*)")
            .unwrap();
    let package_re = Regex::new(r"^\s*package\s+([A-Za-z_][A-Za-z0-9_]*)").unwrap();
    let mut decls: BTreeSet<String> = BTreeSet::new();
    for (index, raw) in lines.iter().enumerate() {
        let line_no = index + 1;
        if !outline.line_in_code_region(line_no) || outline.line_in_recipe(line_no) {
            continue;
        }
        let section = section_for(line_no);
        if let Some(caps) = func_re.captures(raw) {
            let name = normalize_id(caps.get(1).map(|m| m.as_str()).unwrap_or(""));
            if name.len() >= 2
                && name.len() <= 48
                && decls.insert(name.clone())
                && builder.signatures.len() < 80
            {
                builder.add_concept(&name, "function");
                let head = builder.head.clone();
                builder.add_relation("has_component", &head, &name);
                builder.add_unit("signature", &name, "function", &section, line_no);
                builder.add_contract_contribution(&name, line_no);
                builder.signatures.entry(name.clone()).or_insert(Signature {
                    name,
                    inputs: vec!["argument".to_string()],
                    output: "value".to_string(),
                });
            }
            continue;
        }
        if let Some(caps) = fn_re.captures(raw) {
            let name = normalize_id(caps.get(1).map(|m| m.as_str()).unwrap_or(""));
            if name.len() >= 2
                && name.len() <= 48
                && decls.insert(name.clone())
                && builder.signatures.len() < 80
            {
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
                builder.add_concept(&name, "function");
                let head = builder.head.clone();
                builder.add_relation("has_component", &head, &name);
                builder.add_unit("signature", &name, "function", &section, line_no);
                builder.add_contract_contribution(&name, line_no);
                builder.signatures.entry(name.clone()).or_insert(Signature {
                    name,
                    inputs,
                    output,
                });
            }
            continue;
        }
        if let Some(caps) = function_re.captures(raw) {
            let name = normalize_id(caps.get(1).map(|m| m.as_str()).unwrap_or(""));
            if name.len() >= 2
                && name.len() <= 48
                && decls.insert(name.clone())
                && builder.signatures.len() < 80
            {
                builder.add_concept(&name, "function");
                let head = builder.head.clone();
                builder.add_relation("has_component", &head, &name);
                builder.add_unit("signature", &name, "function", &section, line_no);
                builder.add_contract_contribution(&name, line_no);
                builder.signatures.entry(name.clone()).or_insert(Signature {
                    name,
                    inputs: vec!["argument".to_string()],
                    output: "value".to_string(),
                });
            }
            continue;
        }
        if let Some(caps) = variable_re.captures(raw) {
            let name = normalize_id(caps.get(1).map(|m| m.as_str()).unwrap_or(""));
            if name.len() >= 2
                && name.len() <= 48
                && terms.insert(name.clone())
                && terms.len() <= MAX_TERMS
                && !builder
                    .concepts
                    .get(&name)
                    .is_some_and(|existing| existing.kind != "component")
            {
                builder.add_concept(&name, "component");
                let head = builder.head.clone();
                builder.add_relation("has_component", &head, &name);
                builder.add_unit("component", &name, "component", &section, line_no);
            }
            continue;
        }
        if let Some(caps) = type_re.captures(raw) {
            let name = normalize_id(caps.get(1).map(|m| m.as_str()).unwrap_or(""));
            if name.len() >= 2
                && name.len() <= 48
                && decls.insert(name.clone())
                && terms.len() < MAX_TERMS
            {
                terms.insert(name.clone());
                builder.add_concept(&name, "type");
                let head = builder.head.clone();
                builder.add_relation("has_component", &head, &name);
                builder.add_unit("term", &name, "type", &section, line_no);
            }
            continue;
        }
        if let Some(caps) = package_re.captures(raw) {
            let name = normalize_id(caps.get(1).map(|m| m.as_str()).unwrap_or(""));
            if name.len() >= 2
                && name.len() <= 48
                && decls.insert(name.clone())
                && terms.len() < MAX_TERMS
            {
                terms.insert(name.clone());
                builder.add_concept(&name, "component");
                let head = builder.head.clone();
                builder.add_relation("has_component", &head, &name);
                builder.add_unit("term", &name, "component", &section, line_no);
            }
        }
    }
    extend_with_rust_listing_effects(&mut builder, &lines);
    builder.finish(&lines)
}

/// Pair code-listing API cues with nearby prose spans and attach typed effect
/// facts/relations to the same page-form language book.
fn extend_with_rust_listing_effects(builder: &mut Builder, lines: &[&str]) {
    let mut added = false;
    for (_listing, witnesses) in crate::program::rust_effect_witnesses(lines) {
        for witness in witnesses {
            builder.add_concept(witness.api, "operation");
            builder.add_concept(witness.effect, witness.effect_kind);
            let role_concept = format!("effect_role_{}", witness.role);
            builder.add_concept(&role_concept, "effect_role");
            let head = builder.head.clone();
            builder.add_relation("has_component", &head, witness.api);
            builder.add_relation("has_effect", witness.api, witness.effect);
            builder.add_relation("provides_role", witness.api, &role_concept);
            builder.add_fact(
                "effect_role",
                vec![witness.effect.to_string(), role_concept.clone()],
            );
            builder.add_unit(
                "operation",
                &normalize_id(witness.surface),
                "operation",
                "code_listing",
                witness.code_line,
            );
            if let (Some(line), Some(name)) = (witness.prose_line, witness.prose_name.as_deref()) {
                builder.add_unit("effect", name, witness.effect_kind, "code_listing", line);
            }
            added = true;
        }
    }
    if !added {
        return;
    }
    builder.add_required_concept("has_effect", "relation");
    builder.add_required_concept("effect_role", "relation");
    for law in [
        DomainLaw {
            name: "uses_effect".to_string(),
            formula: "uses_effect(?x, ?y) :- has_effect(?x, ?y).".to_string(),
            kind: "rule".to_string(),
        },
        DomainLaw {
            name: "provides_role".to_string(),
            formula:
                "provides_role(?x, ?role) :- has_effect(?x, ?effect), effect_role(?effect, ?role)."
                    .to_string(),
            kind: "rule".to_string(),
        },
    ] {
        if !builder
            .extra_laws
            .iter()
            .any(|existing| existing.name == law.name)
        {
            builder.extra_laws.push(law);
        }
    }
}

pub(crate) fn identifier_from_text(text: &str) -> String {
    const STOP: &[&str] = &[
        "a", "an", "the", "this", "that", "these", "those", "it", "is", "are", "was", "were", "be",
        "been", "being", "of", "to", "in", "on", "for", "from", "by", "with", "as", "at", "or",
        "and", "if", "when", "then", "than", "so", "we", "let", "all", "every", "each", "some",
        "any", "no", "not", "but", "which", "who", "whose", "where", "there", "here", "into",
        "over", "under", "between", "through", "during", "before", "after", "above", "below",
    ];
    const TRAILING_STOP: &[&str] = &[
        "he", "she", "his", "her", "their", "my", "our", "your", "i", "me", "us", "them", "can",
        "may", "might", "must", "will", "shall", "would", "could", "should", "mean", "means", "cf",
        "also", "only", "still", "even", "such", "own",
    ];
    let mut picked: Vec<String> = Vec::new();
    for token in text
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
    {
        let lower = token.to_ascii_lowercase();
        if picked.is_empty()
            && (STOP.contains(&lower.as_str())
                || lower.len() < 2
                || lower.chars().all(|ch| ch.is_ascii_digit()))
        {
            continue;
        }
        picked.push(lower);
        if picked.len() >= 4 {
            break;
        }
    }
    while picked
        .last()
        .is_some_and(|word| STOP.contains(&word.as_str()) || TRAILING_STOP.contains(&word.as_str()))
    {
        picked.pop();
    }
    let mut name = picked.join("_");
    if name.len() > 48 {
        name.truncate(48);
        name = name.trim_end_matches('_').to_string();
    }
    if name.len() < 2 || reserved_term(&name) {
        String::new()
    } else {
        name
    }
}

pub(crate) fn theory_concept_kind(schema: &str, block_kind: &str) -> &'static str {
    let allowed = crate::schema::schema_kinds(schema);
    let preferred: &[&str] = match block_kind {
        "definition" => &["type", "structure", "law", "component"],
        "axiom" | "rule" => &["law", "proposition", "structure", "component"],
        "theorem" | "lemma" | "proposition" | "corollary" | "conditional" | "equation" => {
            &["proposition", "law", "structure", "component", "type"]
        }
        "section" => &["law", "structure", "proposition", "type"],
        "article" | "chapter" | "part" => &["law", "structure", "type", "component"],
        _ => &["structure", "type", "law", "component"],
    };
    preferred
        .iter()
        .find(|kind| allowed.contains(kind))
        .copied()
        .unwrap_or("structure")
}

pub(crate) fn theory_block_identifier(
    block: &crate::doc_outline::TheoryBlock,
    lines: &[&str],
) -> String {
    if !block.title.trim().is_empty() {
        return identifier_from_text(&block.title);
    }
    if matches!(block.kind.as_str(), "article" | "chapter" | "part") && !block.label.is_empty() {
        let name = normalize_id(&format!("{}_{}", block.kind, block.label));
        return if reserved_term(&name) {
            String::new()
        } else {
            name
        };
    }
    let start = block.line.min(lines.len().saturating_add(1));
    let end = block.end_line.min(lines.len().saturating_add(1));
    let content_start = if end > start { end } else { start };
    if content_start == 0 || content_start > lines.len() {
        return String::new();
    }
    identifier_from_text(lines[content_start - 1])
}

struct TheorySource<'a> {
    outline: &'a crate::doc_outline::Outline,
    shape_sections: &'a [crate::learn::SectionRecord],
}

fn extract_outline_theory_book(
    head: String,
    route: SchemaRoute,
    key: &str,
    hash: &str,
    license: String,
    source_kind: &str,
    source: TheorySource<'_>,
) -> BookExtraction {
    let outline = source.outline;
    let shape_sections = source.shape_sections;
    let lines: Vec<&str> = outline.lines.iter().map(String::as_str).collect();
    let schema = route.name;
    let mut builder = Builder::new(
        head,
        route,
        key.to_string(),
        hash.to_string(),
        license,
        source_kind,
    );
    let mut heading_positions: BTreeMap<usize, (String, String)> = BTreeMap::new();
    let mut sections: BTreeSet<String> = BTreeSet::new();
    for heading in &outline.numbered_headings {
        let term = normalize_id(&heading.title);
        if term.is_empty() || term.len() > 80 || term == builder.head || reserved_term(&term) {
            continue;
        }
        let kind = tech_heading_kind(&heading.title, schema);
        let head_name = builder.head.clone();
        builder.add_concept(&term, &kind);
        builder.add_relation("has_component", &head_name, &term);
        builder.add_unit(&kind, &term, &kind, &term, heading.line);
        add_cue_roles(&mut builder, &heading.title, &term, heading.line);
        builder.normative_blocks += 1;
        builder.normative_sections.insert(term.clone());
        heading_positions.insert(heading.line, (term.clone(), kind));
        sections.insert(term);
    }
    for block in &outline.theory_blocks {
        if block.claim || !matches!(block.kind.as_str(), "article" | "chapter" | "part") {
            continue;
        }
        let term = theory_block_identifier(block, &lines);
        if term.is_empty() || term.len() > 80 || term == builder.head || reserved_term(&term) {
            continue;
        }
        let kind = theory_concept_kind(schema, &block.kind);
        if builder
            .concepts
            .get(&term)
            .is_some_and(|existing| existing.kind != kind)
        {
            continue;
        }
        let head_name = builder.head.clone();
        builder.add_concept(&term, kind);
        builder.add_relation("has_component", &head_name, &term);
        builder.add_unit(&block.kind, &term, kind, &term, block.line);
        builder.normative_blocks += 1;
        builder.normative_sections.insert(term.clone());
        heading_positions.insert(block.line, (term.clone(), kind.to_string()));
        sections.insert(term);
    }
    builder.holdout_sections = select_holdout_sections(&sections);
    let head_name = builder.head.clone();
    let section_for = |line: usize| -> String {
        heading_positions
            .range(..=line)
            .next_back()
            .map(|(_, (section, _))| section.clone())
            .unwrap_or_else(|| head_name.clone())
    };
    for block in &outline.theory_blocks {
        if !block.claim && block.kind != "proof" {
            continue;
        }
        let name = theory_block_identifier(block, &lines);
        if name.is_empty() || name.len() > 96 || reserved_term(&name) {
            continue;
        }
        let section = section_for(block.line);
        if block.kind == "proof" {
            builder.add_unit_span(
                "proof",
                &name,
                "support",
                &section,
                block.line,
                block.end_line,
            );
            continue;
        }
        let kind = theory_concept_kind(schema, &block.kind);
        if builder
            .concepts
            .get(&name)
            .is_some_and(|existing| existing.kind != kind)
        {
            continue;
        }
        builder.add_concept(&name, kind);
        let title = block.title.trim();
        let short_heading =
            !title.is_empty() && !title.ends_with('.') && title.split_whitespace().count() <= 6;
        if short_heading {
            builder.add_relation("has_component", &head_name, &name);
        }
        builder.add_relation("asserts", &head_name, &name);
        builder.add_unit_span(
            &block.kind,
            &name,
            kind,
            &section,
            block.line,
            block.end_line.max(block.line),
        );
        builder.claims += 1;
        builder.normative_blocks += 1;
        builder.normative_sections.insert(section);
    }
    let block_lines: BTreeSet<usize> = outline
        .theory_blocks
        .iter()
        .flat_map(|block| block.line..=block.end_line.max(block.line))
        .collect();
    let mut form_claims: BTreeSet<String> = BTreeSet::new();
    for shape_section in shape_sections {
        let start = shape_section.start_line.max(1);
        let end = shape_section.end_line.min(lines.len());
        if start > end {
            continue;
        }
        for line_no in start..=end {
            if block_lines.contains(&line_no) {
                continue;
            }
            let raw = lines[line_no - 1];
            let Some(form) = crate::learn::line_form_kind(raw) else {
                continue;
            };
            if !matches!(form, "conditional" | "rule" | "law") {
                continue;
            }
            let name = identifier_from_text(raw);
            if name.is_empty()
                || name.len() > 96
                || reserved_term(&name)
                || !form_claims.insert(name.clone())
            {
                continue;
            }
            let kind = theory_concept_kind(schema, form);
            if builder
                .concepts
                .get(&name)
                .is_some_and(|existing| existing.kind != kind)
            {
                continue;
            }
            let section = section_for(line_no);
            builder.add_concept(&name, kind);
            builder.add_relation("asserts", &head_name, &name);
            builder.add_unit_span(form, &name, kind, &section, line_no, line_no);
            builder.claims += 1;
            builder.normative_blocks += 1;
            builder.normative_sections.insert(section);
        }
    }
    builder.finish(&lines)
}

pub fn ingest_book_with_proposals(
    text: &str,
    key: &str,
    hash: &str,
    source_kind: &str,
    proposals: Option<&Path>,
) -> Option<BookExtraction> {
    ingest_book_with_proposals_and_shape(text, key, hash, source_kind, proposals, &[])
}

pub fn ingest_book_with_proposals_and_shape(
    text: &str,
    key: &str,
    hash: &str,
    source_kind: &str,
    proposals: Option<&Path>,
    shape_sections: &[crate::learn::SectionRecord],
) -> Option<BookExtraction> {
    let raw = crate::learn::normalize_text(text);
    let raw_lines: Vec<&str> = raw.lines().collect();
    let outline = crate::doc_outline::outline(text);
    let lines: Vec<&str> = outline.lines.iter().map(String::as_str).collect();
    if lines.len() < 20 {
        return None;
    }
    let license = license_hint(&outline.lines.join("\n"));
    let head = derive_head(key, &raw, &raw_lines);
    let detection = detect_schema(&outline, &lines, shape_sections)?;
    let route = route_schema(&detection.schema)?;
    let builder = match detection.schema.as_str() {
        "markup" if outline.recipes.len() >= MIN_MARKUP_RECIPES => {
            extract_recipe_book(head, route, key, hash, license, source_kind, &outline)
        }
        "markup" => {
            extract_markup_reference_book(head, route, key, hash, license, source_kind, &outline)
        }
        "language" if outline.markdown_headings.len() >= 2 && outline.has_fences() => {
            extract_markdown_book(head, route, key, hash, license, &lines, source_kind)
        }
        "language" => {
            extract_page_language_book(head, route, key, hash, license, source_kind, &outline)
        }
        "shell" => extract_shell_book(head, route, key, hash, license, &lines, source_kind),
        "logic" | "mathematics" | "law" | "system" => extract_outline_theory_book(
            head,
            route,
            key,
            hash,
            license,
            source_kind,
            TheorySource {
                outline: &outline,
                shape_sections,
            },
        ),
        _ => return None,
    };
    let extraction = apply_proposals(builder, &lines, hash, proposals);
    Some(apply_detection(extraction, &detection))
}

fn apply_proposals(
    extraction: BookExtraction,
    lines: &[&str],
    hash: &str,
    proposals: Option<&Path>,
) -> BookExtraction {
    let Some(path) = proposals else {
        return extraction;
    };
    match read_proposals(path, lines, hash) {
        Ok(units) => apply_structured_units(extraction, lines, hash, &units),
        Err(reason) => {
            let mut extraction = extraction;
            mark_proposal_failure(&mut extraction, &reason);
            extraction
        }
    }
}

fn supported_proposal_kind(kind: &str) -> bool {
    matches!(
        kind,
        "term"
            | "signature"
            | "recipe"
            | "element"
            | "attribute"
            | "claim"
            | "proposition"
            | "theorem"
            | "lemma"
            | "corollary"
            | "axiom"
            | "rule"
            | "conditional"
            | "equation"
            | "law"
            | "definition"
    )
}

fn is_claim_unit_kind(kind: &str) -> bool {
    matches!(
        kind,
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
    )
}

pub(crate) fn apply_structured_units(
    mut extraction: BookExtraction,
    lines: &[&str],
    hash: &str,
    units: &[StructuredUnit],
) -> BookExtraction {
    let Some(first) = units.first() else {
        return extraction;
    };
    let _ = first;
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
        .map(|relation| {
            (
                relation.kind.clone(),
                relation.from.clone(),
                relation.to.clone(),
            )
        })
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
    let mut added_claims = false;
    for unit in units {
        if !supported_proposal_kind(&unit.kind)
            || unit.name.contains('.')
            || unit.name.contains('/')
            || unit
                .name
                .chars()
                .filter(|ch| !ch.is_alphanumeric() && *ch != '_')
                .count()
                > 0
            || unit.role.trim().is_empty()
            || !replay_unit(unit, lines)
        {
            text_free_ok = false;
            break;
        }
        let mut unit = unit.clone();
        if unit.source_hash.trim().is_empty() {
            unit.source_hash = hash.to_string();
        }
        let duplicate = evidence.units.iter().any(|existing| {
            existing.kind == unit.kind
                && existing.name == unit.name
                && existing.locator == unit.locator
        });
        if duplicate {
            continue;
        }
        concepts.entry(unit.name.clone()).or_insert(Concept {
            name: unit.name.clone(),
            kind: unit.role.clone(),
        });
        relations.insert(("has_component".to_string(), head.clone(), unit.name.clone()));
        if is_claim_unit_kind(&unit.kind) {
            relations.insert(("asserts".to_string(), head.clone(), unit.name.clone()));
            added_claims = true;
            evidence.claims += 1;
        }
        if unit.kind == "signature" {
            signatures.entry(unit.name.clone()).or_insert(Signature {
                name: unit.name.clone(),
                inputs: vec!["argument".to_string()],
                output: unit.role.clone(),
            });
        }
        evidence.normative_blocks += 1;
        evidence.units.push(unit);
    }
    if text_free_ok {
        if added_claims {
            concepts
                .entry("asserted_claim".to_string())
                .or_insert(Concept {
                    name: "asserted_claim".to_string(),
                    kind: "relation".to_string(),
                });
            if !extraction
                .candidate
                .laws
                .iter()
                .any(|law| law.name == "asserted_claim")
            {
                extraction.candidate.laws.push(DomainLaw {
                    name: "asserted_claim".to_string(),
                    formula: "asserted_claim(?x, ?y) :- asserts(?x, ?y).".to_string(),
                    kind: "rule".to_string(),
                });
            }
        }
        extraction.candidate.concepts = concepts.into_values().collect();
        extraction.candidate.relations = relations
            .into_iter()
            .map(|(kind, from, to)| DomainRelation { kind, from, to })
            .collect();
        extraction.candidate.signatures = signatures.into_values().collect();
        evidence.seal();
        evidence.units_total = evidence.units.len();
        evidence.replay_checked = evidence.units.len();
        evidence.replay_matched = evidence.units.len();
        extraction.candidate.admission = Some(evidence.compute_id());
        extraction.candidate.status = "quarantined".to_string();
        extraction.evidence = evidence;
        crate::domain::seal_candidate(&mut extraction.candidate);
    } else {
        mark_proposal_failure(&mut extraction, "proposal replay failed or kind refused");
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
    extraction.candidate.admission = Some(extraction.evidence.compute_id());
    extraction.candidate.cause = Some(cause);
    extraction.candidate.tier = plugin_api::Tier::Hypothesized.title().to_string();
    crate::domain::seal_candidate(&mut extraction.candidate);
}

fn reference_attribute_at(line: &str, following: Option<&str>) -> Option<String> {
    let trimmed = line.trim();
    let (name, value) = trimmed.split_once('=')?;
    let name = name.trim();
    let value = value.trim_start();
    if name.len() < 2
        || name.len() > 24
        || !name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_lowercase())
        || !name
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == ':')
        || !value.starts_with('"')
    {
        return None;
    }
    let following = following?.trim();
    if following
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_uppercase())
    {
        Some(name.to_string())
    } else {
        None
    }
}

fn extract_markup_reference_book(
    head: String,
    route: SchemaRoute,
    key: &str,
    hash: &str,
    license: String,
    source_kind: &str,
    outline: &crate::doc_outline::Outline,
) -> BookExtraction {
    let lines: Vec<&str> = outline.lines.iter().map(String::as_str).collect();
    let mut builder = Builder::new(
        head,
        route,
        key.to_string(),
        hash.to_string(),
        license,
        source_kind,
    );
    builder.add_role("element", "type");
    builder.add_role("attribute", "type");
    let elements: Vec<(usize, String)> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, raw)| {
            reference_element_at(raw, lines.get(index + 1).copied()).map(|tag| (index + 1, tag))
        })
        .collect();
    let attributes: Vec<(usize, String)> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, raw)| {
            reference_attribute_at(raw, lines.get(index + 1).copied()).map(|attr| (index + 1, attr))
        })
        .collect();
    let first_element_line = elements
        .first()
        .map(|(line, _)| *line)
        .unwrap_or(usize::MAX);
    let mut sections: BTreeSet<String> = elements
        .iter()
        .map(|(_, tag)| normalize_id(tag))
        .filter(|term| !term.is_empty() && term.len() <= 80 && !reserved_term(term))
        .collect();
    if attributes
        .iter()
        .any(|(line, _)| *line < first_element_line)
    {
        sections.insert("global_attributes".to_string());
    }
    builder.holdout_sections = select_holdout_sections(&sections);
    let mut heading_positions: BTreeMap<usize, String> = BTreeMap::new();
    let mut elements_seen: BTreeSet<String> = BTreeSet::new();
    for (line, tag) in &elements {
        let term = normalize_id(tag);
        if term.is_empty()
            || term.len() > 80
            || term == builder.head
            || reserved_term(&term)
            || !elements_seen.insert(term.clone())
        {
            continue;
        }
        let head_name = builder.head.clone();
        builder.add_concept(&term, "element");
        builder.add_relation("has_component", &head_name, &term);
        builder.add_unit("element", &term, "element", &term, *line);
        builder.normative_blocks += 1;
        builder.normative_sections.insert(term.clone());
        builder.references += 1;
        heading_positions.insert(*line, term);
    }
    let mut attributes_seen: BTreeSet<String> = BTreeSet::new();
    let head_for_section = builder.head.clone();
    for (line, attr) in &attributes {
        let section = heading_positions
            .range(..=*line)
            .next_back()
            .map(|(_, term)| term.clone())
            .unwrap_or_else(|| "global_attributes".to_string());
        let base = normalize_id(attr);
        if base.is_empty() || base.len() > 32 || reserved_term(&base) {
            continue;
        }
        let attr_name = if builder
            .concepts
            .get(&base)
            .is_some_and(|existing| existing.kind != "attribute")
        {
            format!("{base}_attribute")
        } else {
            base.clone()
        };
        if !attributes_seen.insert(attr_name.clone()) {
            continue;
        }
        if section == "global_attributes" && builder.normative_sections.insert(section.clone()) {
            builder.add_concept(&section, "structure");
            builder.add_relation("has_component", &head_for_section, &section);
        }
        builder.add_concept(&attr_name, "attribute");
        builder.add_relation("has_component", &head_for_section, &attr_name);
        if section != "global_attributes" {
            builder.add_relation("has_attribute", &section, &attr_name);
        }
        builder.add_unit("attribute", &attr_name, attr, &section, *line);
        builder.normative_blocks += 1;
        builder.normative_sections.insert(section);
        builder.references += 1;
    }
    builder.finish(&lines)
}

fn extract_recipe_book(
    head: String,
    route: SchemaRoute,
    key: &str,
    hash: &str,
    license: String,
    source_kind: &str,
    outline: &crate::doc_outline::Outline,
) -> BookExtraction {
    let lines: Vec<&str> = outline.lines.iter().map(String::as_str).collect();
    let recipes = &outline.recipes;
    let mut builder = Builder::new(
        head,
        route,
        key.to_string(),
        hash.to_string(),
        license,
        source_kind,
    );
    let recipe_sections: BTreeSet<String> = recipes
        .iter()
        .filter_map(|recipe| {
            let term = normalize_id(&recipe.title);
            (!term.is_empty() && term.len() <= 80 && !reserved_term(&term)).then_some(term)
        })
        .collect();
    builder.holdout_sections = select_holdout_sections(&recipe_sections);
    builder.add_role("element", "type");
    builder.add_role("attribute", "type");
    let tag_re = Regex::new(r"<([A-Za-z][A-Za-z0-9-]*)(\s[^<>]*)?>").unwrap();
    let attr_re = Regex::new(r"\b([A-Za-z_:][A-Za-z0-9_:.-]*)\s*=").unwrap();
    let mut recipes_seen: BTreeSet<String> = BTreeSet::new();
    let mut contribution_tags: BTreeSet<String> = BTreeSet::new();
    let mut tags: BTreeMap<String, usize> = BTreeMap::new();
    let mut attrs: BTreeMap<String, usize> = BTreeMap::new();
    let mut pairs: BTreeSet<(String, String, usize)> = BTreeSet::new();
    for recipe in recipes {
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
        }
        if recipe.solution_start == 0 || recipe.end_line <= recipe.solution_start {
            continue;
        }
        for (line_no, raw) in &recipe.solution_lines {
            for caps in tag_re.captures_iter(raw) {
                let tag = caps[1].to_ascii_lowercase();
                if tag.len() < 2
                    || tag.len() > 24
                    || !tag
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
                {
                    continue;
                }
                let line = *line_no;
                let new_tag = !tags.contains_key(&tag);
                tags.entry(tag.clone()).or_insert(line);
                if tags.len() <= 64 {
                    builder.add_concept(&tag, "element");
                    builder.add_relation("has_component", &builder.head.clone(), &tag);
                    builder.add_unit("element", &tag, "element", &term, line);
                }
                if new_tag
                    && contribution_tags.insert(tag.clone())
                    && builder.contributions.len() < 32
                {
                    builder.contributions.push(PendingContribution {
                        target_schema: "markup".to_string(),
                        relation: "example_instance".to_string(),
                        term: tag.clone(),
                        kind: "element".to_string(),
                        scope: "recipe".to_string(),
                        locator: format!("line:{line}"),
                    });
                }
                if let Some(attr_caps) = &caps.get(2) {
                    for ac in attr_re.captures_iter(attr_caps.as_str()) {
                        let attr = ac[1].to_ascii_lowercase();
                        if attr.is_empty()
                            || attr.len() > 32
                            || attr.contains('.')
                            || attr.starts_with("data-") && attr.len() > 32
                        {
                            continue;
                        }
                        if !attr
                            .chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':'))
                        {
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
    builder.finish(&lines)
}

fn shell_heading_parts(heading_re: &Regex, raw: &str) -> Option<(String, String, String)> {
    let line = raw.trim();
    let caps = heading_re.captures(line)?;
    if line.len() > 75 || line.ends_with('.') {
        return None;
    }
    let number = caps.get(1).map(|m| m.as_str()).unwrap_or("");
    let title = caps.get(2).map(|m| m.as_str()).unwrap_or("").trim();
    if title.is_empty() || title.contains('.') && title.split_whitespace().count() > 3 {
        return None;
    }
    let first = title.chars().next().unwrap_or(' ');
    let lower = title.to_ascii_lowercase();
    if !first.is_uppercase() && !(title.split_whitespace().count() <= 3 || lower.contains('/')) {
        return None;
    }
    let term = normalize_id(title);
    if term.is_empty() || term.len() > 80 || reserved_term(&term) {
        return None;
    }
    let chapter = number.split('.').next().unwrap_or("").to_string();
    Some((chapter, title.to_string(), term))
}

fn shell_heading_excluded(title: &str) -> bool {
    let lower = title.to_ascii_lowercase();
    [
        "example",
        "examples",
        "exercise",
        "exercises",
        "questions",
        "preface",
        "acknowledgments",
        "bugs",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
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
    let mut builder = Builder::new(
        head,
        route,
        key.to_string(),
        hash.to_string(),
        license,
        source_kind,
    );
    builder.add_role("command", "operation");
    let heading_re = Regex::new(r"^(\d+(?:\.\d+)+|[A-Z]\.\d+)\.?\s+(.+)$").unwrap();
    let prompt_re = Regex::new(r"^\$\s+([A-Za-z_][A-Za-z0-9_.-]*)").unwrap();
    let option_re = Regex::new(r"(?:^|\s)(-{1,2}[A-Za-z0-9][A-Za-z0-9-]*)").unwrap();
    let shell_sections: BTreeSet<String> = lines
        .iter()
        .filter_map(|raw| shell_heading_parts(&heading_re, raw))
        .filter(|(_, title, _)| !shell_heading_excluded(title))
        .map(|(chapter, _, _)| chapter)
        .collect();
    builder.holdout_sections = select_holdout_sections(&shell_sections);
    let mut terms: BTreeSet<String> = BTreeSet::new();
    for (index, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        if let Some((chapter, title, term)) = shell_heading_parts(&heading_re, raw) {
            if !shell_heading_excluded(&title) {
                builder.normative_blocks += 1;
                builder.normative_sections.insert(chapter.clone());
            }
            let kind = tech_heading_kind(&title, "shell");
            if terms.insert(term.clone()) && terms.len() <= MAX_TERMS {
                builder.add_concept(&term, &kind);
                builder.add_relation("has_component", &builder.head.clone(), &term);
                builder.add_unit("term", &term, &kind, &chapter, index + 1);
            }
            add_cue_roles(&mut builder, &title, &chapter, index + 1);
            continue;
        }
        if let Some(caps) = prompt_re.captures(line) {
            let cmd = caps
                .get(1)
                .map(|m| m.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if cmd.is_empty() || cmd.starts_with('-') || cmd.len() > 32 {
                continue;
            }
            let cmd_term = normalize_id(&cmd);
            let collides = builder
                .concepts
                .get(&cmd_term)
                .is_some_and(|concept| concept.kind != "command");
            if !collides && terms.insert(cmd_term.clone()) && terms.len() <= MAX_TERMS {
                builder.add_concept(&cmd_term, "command");
                builder.add_relation("has_component", &builder.head.clone(), &cmd_term);
                builder.add_unit("signature", &cmd_term, "command", "prompt", index + 1);
            }
            if builder.signatures.len() < MAX_SIGNATURES
                && !builder.signatures.contains_key(&cmd_term)
            {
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
    builder.finish(lines)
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
    let mut builder = Builder::new(
        head,
        route,
        key.to_string(),
        hash.to_string(),
        license,
        source_kind,
    );
    let heading_re = Regex::new(r"^(#{1,6})\s+(.+?)\s*#*\s*$").unwrap();
    let bullet_re =
        Regex::new(r"^[-*]\s+(?:\*\*)?`([^`]+)`(?:\*\*)?(?:\s*[-:—]\s*|\s+)(.+)$").unwrap();
    let fn_re =
        Regex::new(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(([^)]*)\)\s*(?:->\s*([A-Za-z0-9_<>]+))?")
            .unwrap();
    let mut scanned_section = String::new();
    let mut markdown_sections: BTreeSet<String> = BTreeSet::new();
    {
        let mut in_code = false;
        for raw in lines {
            let line = raw.trim();
            if line.starts_with("```") {
                in_code = !in_code;
                continue;
            }
            if in_code {
                continue;
            }
            if let Some(caps) = heading_re.captures(line) {
                let level = caps[1].len();
                let title = caps.get(2).map(|m| m.as_str()).unwrap_or("").trim();
                let term = normalize_id(title);
                if term.is_empty() || term.len() > 80 || reserved_term(&term) {
                    continue;
                }
                if level <= 2 {
                    scanned_section = term.clone();
                }
                if scanned_section.is_empty() {
                    scanned_section = term.clone();
                }
                let lower = title.to_ascii_lowercase();
                if term != builder.head && !lower.contains("example") {
                    markdown_sections.insert(scanned_section.clone());
                }
            }
        }
    }
    builder.holdout_sections = select_holdout_sections(&markdown_sections);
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
                    let head = builder.head.clone();
                    builder.add_relation("has_component", &head, &name);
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
            let parent = stack
                .last()
                .map(|(_, term)| term.clone())
                .unwrap_or_else(|| builder.head.clone());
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
                    &stack
                        .last()
                        .map(|(_, term)| term.clone())
                        .unwrap_or_else(|| builder.head.clone()),
                    &term,
                );
                builder.add_unit("term", &term, &kind, &current_section, index + 1);
            }
        }
    }
    if heading_count == 0 {
        builder.normative_blocks = 0;
    }
    builder.finish(lines)
}

fn tech_heading_kind(title: &str, schema: &str) -> String {
    crate::schema::heading_kind(title, schema)
}

fn add_cue_roles(builder: &mut Builder, title: &str, section: &str, line: usize) {
    let schema = builder.route.name;
    let lower = title.to_ascii_lowercase();
    let words: BTreeSet<&str> = lower
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    for cue in crate::schema::role_cues(schema) {
        if cue.aliases.iter().any(|alias| words.contains(*alias)) {
            builder.add_role_unit(cue.role, cue.kind, section, line);
        }
    }
}

fn license_hint(text: &str) -> String {
    let head: String = text.chars().take(8000).collect();
    let lower = head.to_ascii_lowercase();
    for (needle, label) in [
        ("bsd-3-clause", "BSD-3-Clause"),
        ("cc by-nc-sa 4.0", "CC BY-NC-SA 4.0"),
        (
            "attribution noncommercial sharealike 4.0",
            "CC BY-NC-SA 4.0",
        ),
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

fn strip_parenthetical(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0usize;
    for ch in text.chars() {
        match ch {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

fn derive_head(key: &str, _text: &str, lines: &[&str]) -> String {
    // Markdown first H1.
    if let Some(first) = lines
        .iter()
        .take(20)
        .find_map(|line| line.trim().strip_prefix("# "))
        && let Some(head) = title_token(&strip_parenthetical(first))
    {
        return head;
    }
    // Earliest short title-like line in the front matter.
    for line in lines.iter().take(500) {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if trimmed.is_empty()
            || trimmed.starts_with("=== page")
            || trimmed.starts_with("Table of")
            || lower.contains("copyright")
            || lower.contains("isbn")
            || lower.contains("edition")
            || lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("www.")
            || lower.contains("://")
            || trimmed.contains('|')
            || trimmed.ends_with('.')
            || trimmed.len() > 100
        {
            continue;
        }
        if let Some(head) = title_token(&strip_parenthetical(trimmed)) {
            return head;
        }
    }
    let base = key.rsplit('/').next().unwrap_or(key);
    let stem = base.split('.').next().unwrap_or(base);
    let stem = stem.split('[').next().unwrap_or(stem);
    title_token(stem).unwrap_or_else(|| "book".to_string())
}

pub(crate) fn reserved_term(name: &str) -> bool {
    crate::schema::is_reserved_term(name)
}

fn title_token(text: &str) -> Option<String> {
    const GENERIC: [&str; 36] = [
        "the",
        "a",
        "an",
        "of",
        "and",
        "or",
        "for",
        "to",
        "in",
        "on",
        "with",
        "by",
        "learning",
        "cookbook",
        "book",
        "guide",
        "handbook",
        "manual",
        "edition",
        "volume",
        "vol",
        "tour",
        "introduction",
        "principles",
        "practice",
        "programming",
        "language",
        "shell",
        "comprehensive",
        "modern",
        "practical",
        "essential",
        "essentials",
        "table",
        "reference",
        "pocket",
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
    use crate::domain::{DomainAnswer, load_domain_model, train_domains_with_seeds};
    use crate::learn::TrainInput;
    use rheo_reason::domain_pack::DomainPack;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn scratch(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rheo-domain-induct-{tag}-{}", std::process::id()));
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
            "## Scalar Types",
            "",
            "* `flag` - a boolean scalar type.",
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
            "1.4. Shell Topics",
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
        assert_eq!(
            book.evidence.held_out_matched,
            book.evidence.held_out_blocks
        );
        assert_eq!(book.evidence.held_out_precision_bps, 10_000);
        assert_eq!(book.evidence.held_out_recall_bps, 10_000);
        assert!(book.evidence.replay_matched == book.evidence.replay_checked);
        assert!(router_expectation(&book.candidate, &book.evidence).is_some());
        assert!(
            book.candidate
                .concepts
                .iter()
                .any(|concept| concept.name == "type" && concept.kind == "type")
        );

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
        assert!(
            blorp
                .concepts
                .iter()
                .any(|c| c.name == "widget" && c.kind == "element")
        );
        assert!(
            blorp
                .concepts
                .iter()
                .any(|c| c.name == "kind" && c.kind == "attribute")
        );
        assert!(
            zorp.concepts
                .iter()
                .any(|c| c.name == "command" && c.kind == "operation")
        );
        assert!(
            zorp.concepts
                .iter()
                .any(|c| c.name == "opt_fast" && c.kind == "option")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    fn page_language_book() -> String {
        [
            "Zap",
            "=== page 1 ===",
            "Overview",
            "Zap is a small structured language with functions and types.",
            "",
            "=== page 2 ===",
            "Types",
            "The type system names structures and scalar values.",
            "struct Widget",
            "",
            "=== page 3 ===",
            "Functions",
            "Functions declare inputs and outputs in this reference.",
            "$ cargo run --release",
            "fn alpha(x: i32) -> i32",
            "fn beta(x: i32) -> i32",
            "",
            "=== page 4 ===",
            "Modules",
            "Modules group declarations into packages for reuse.",
            "fn gamma() -> i32",
            "fn delta() -> i32",
            "",
            "=== page 5 ===",
            "Type Layout",
            "Type layout describes the memory shape of values.",
            "struct Envelope",
            "",
        ]
        .join("\n")
    }

    fn rust_cli_book() -> String {
        [
            "Rust",
            "=== page 1 ===",
            "Overview",
            "Rust is a systems programming language with functions and types.",
            "",
            "=== page 2 ===",
            "Arguments",
            "The program reads command line arguments and prints to standard output.",
            "Filename: src/main.rs",
            "use std::env;",
            "fn main() {",
            "let args: Vec<String> = env::args().collect();",
            "println!(\"{:?}\", args);",
            "}",
            "Listing 2-1: Collecting command line arguments.",
            "",
            "=== page 3 ===",
            "Files",
            "Read the file contents and write errors to standard error.",
            "Filename: src/main.rs",
            "use std::fs;",
            "fn load(path: &str) -> String {",
            "let text = fs::read_to_string(path).unwrap();",
            "eprintln!(\"{text}\");",
            "text",
            "}",
            "Listing 2-2: Reading a file.",
            "",
            "=== page 4 ===",
            "Concurrency",
            "Listen for TCP connections with a thread pool.",
            "Filename: src/main.rs",
            "use std::net::TcpListener;",
            "fn serve() {",
            "let listener = TcpListener::bind(\"127.0.0.1:7878\").unwrap();",
            "thread::spawn(|| {});",
            "}",
            "Listing 2-3: Listening for TCP connections.",
            "",
            "=== page 5 ===",
            "Types",
            "Type layout describes the memory shape of values.",
            "struct Widget",
            "",
            "=== page 6 ===",
            "Functions",
            "Functions declare inputs and outputs in this reference.",
            "fn alpha(x: i32) -> i32",
            "fn beta(x: i32) -> i32",
            "",
            "=== page 7 ===",
            "Modules",
            "Modules group declarations into packages for reuse.",
            "fn gamma() -> i32",
            "fn delta() -> i32",
        ]
        .join("\n")
    }

    #[test]
    fn rust_book_listings_learn_typed_effect_laws_with_spans() {
        let text = rust_cli_book();
        let book = ingest_book(&text, "library:rust.txt", "hash-rust", "library").unwrap();
        assert_eq!(book.candidate.name, "rust");
        assert_eq!(book.candidate.kind, "programming_language");
        assert_eq!(book.evidence.schema, "language");
        assert!(book.evidence.admitted, "{:?}", book.evidence.cause);
        for concept in [
            "env_args",
            "println",
            "read_to_string",
            "eprintln",
            "tcp_listener",
            "thread_spawn",
        ] {
            assert!(
                book.candidate
                    .concepts
                    .iter()
                    .any(|item| item.name == concept && item.kind == "operation"),
                "missing operation {concept}: {:?}",
                book.candidate.concepts
            );
        }
        assert!(
            book.candidate.concepts.iter().any(|item| {
                item.name == "command_line_arguments" && item.kind == "input_effect"
            })
        );
        assert!(book.candidate.relations.iter().any(|relation| {
            relation.kind == "has_effect"
                && relation.from == "env_args"
                && relation.to == "command_line_arguments"
        }));
        assert!(book.candidate.facts.iter().any(|fact| {
            fact.pred == "effect_role"
                && fact.args == ["command_line_arguments", "effect_role_input"]
        }));
        assert!(
            book.candidate
                .laws
                .iter()
                .any(|law| law.name == "provides_role")
        );
        assert!(
            book.candidate
                .laws
                .iter()
                .any(|law| law.name == "uses_effect")
        );
        assert!(
            book.evidence
                .units
                .iter()
                .any(|unit| unit.kind == "operation"
                    && unit.name == "env_args"
                    && unit.locator.starts_with("line:")),
            "{:?}",
            book.evidence.units
        );
        assert!(
            book.evidence
                .units
                .iter()
                .any(|unit| unit.kind == "effect" && unit.locator.starts_with("line:")),
            "{:?}",
            book.evidence.units
        );
        let dir = scratch("rust-effects");
        let models = dir.join("models");
        let report = train_book(&dir, &models, "rust.txt", &text);
        assert!(report.promoted >= 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        let rust = model
            .domains
            .iter()
            .find(|domain| domain.name == "rust")
            .expect("rust domain");
        assert!(rust.laws.iter().any(|law| law.name == "provides_role"));
        assert!(rust.pack_text.as_str().contains("has_effect"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn page_form_technical_books_route_to_language_not_shell() {
        let text = page_language_book();
        let book = ingest_book(&text, "library:zap.txt", "hash-zap", "library").unwrap();
        assert_eq!(book.candidate.name, "zap");
        assert_eq!(
            book.candidate.kind, "programming_language",
            "{:?}",
            book.evidence.cause
        );
        assert_eq!(book.evidence.schema, "language");
        assert!(book.evidence.admitted, "{:?}", book.evidence.cause);
        assert!(book.evidence.signatures >= 4, "{:?}", book.evidence);
        let primary = &book.evidence.schema_projections[0];
        assert_eq!(primary.schema, "language");
        assert!(primary.score >= STRUCTURAL_EVIDENCE_FLOOR);
        assert!(primary.components.contains_key("declarations"));
        assert!(primary.components.contains_key("vocabulary_cues"));
        let shell = book
            .evidence
            .schema_projections
            .iter()
            .find(|projection| projection.schema == "shell")
            .expect("shell projection");
        assert_eq!(shell.components.get("prompts"), Some(&1));
        assert!(
            shell.components.contains_key("structural_density_bps"),
            "{shell:?}"
        );
        assert!(
            book.candidate
                .concepts
                .iter()
                .any(|c| c.name == "type" && c.kind == "type")
        );
        let dir = scratch("page-lang");
        let models = dir.join("models");
        let report = train_book(&dir, &models, "zap.txt", &text);
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        assert!(
            model
                .domains
                .iter()
                .any(|d| d.name == "zap" && d.kind == "programming_language")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    fn go_page_language_book() -> String {
        [
            "Gorp",
            "=== page 1 ===",
            "Packages",
            "Package layout and module initialization are described here.",
            "package main",
            "",
            "=== page 2 ===",
            "Methods",
            "Methods declare functions with receivers and behavior for types.",
            "type Server struct",
            "func (s *Server) Start() error",
            "func (s *Server) Stop()",
            "",
            "=== page 3 ===",
            "Commands",
            "The toolchain commands build and test the package.",
            "$ go build",
            "$ go test ./...",
            "",
            "=== page 4 ===",
            "Types",
            "Struct types carry state for components.",
            "type Server struct",
            "",
        ]
        .join("\n")
    }

    #[test]
    fn page_declaration_forms_stay_language_while_shell_prompts_stay_shell() {
        assert!(is_page_language_declaration("pub async fn alpha() {}"));
        assert!(is_page_language_declaration("pub(crate) struct Widget;"));
        assert!(is_page_language_declaration(
            "func (s *Server) Start() error"
        ));
        assert!(is_page_language_declaration("export type Name = string"));
        assert!(!is_page_language_declaration("$ cargo run"));
        assert!(!is_page_language_declaration("# a shell comment"));
        assert!(!is_page_language_declaration("type of infantilism"));
        assert!(!is_page_language_declaration(
            "type attribute indicates a standardized item"
        ));
        assert!(!is_page_language_declaration("package of tools"));
        assert!(is_page_language_declaration("type Server struct"));
        assert!(is_page_language_declaration("type Name = string"));

        let text = go_page_language_book();
        let book = ingest_book(&text, "library:gorp.txt", "hash-gorp", "library").unwrap();
        assert_eq!(book.evidence.schema, "language", "{:?}", book.evidence);
        assert!(book.evidence.admitted, "{:?}", book.evidence.cause);
        assert_eq!(book.evidence.schema_projections[0].schema, "language");
        let shell = book
            .evidence
            .schema_projections
            .iter()
            .find(|projection| projection.schema == "shell")
            .expect("shell secondary projection");
        assert_eq!(shell.components.get("prompts"), Some(&2), "{shell:?}");
        assert!(book.evidence.schema_projections.iter().any(|projection| {
            projection.schema == "mathematics"
                && projection.components.contains_key("vocabulary_cues")
        }));
    }

    #[test]
    fn markdown_shell_book_with_fences_routes_to_shell_not_language() {
        let text = [
            "# Zish Shell",
            "",
            "## Commands",
            "",
            "```sh",
            "$ run --fast input",
            "$ show --quiet output",
            "$ list --all",
            "$ copy --force source target",
            "$ remove --recursive target",
            "$ status --short",
            "```",
            "",
            "## Pipelines",
            "",
            "```sh",
            "$ pipe | filter > output",
            "```",
            "",
            "Shell commands compose through pipelines and options.",
            "",
        ]
        .join("\n");
        let book = ingest_book(&text, "library:zish.md", "hash-zish", "library").unwrap();
        assert_eq!(book.evidence.schema, "shell", "{:?}", book.evidence);
        assert_eq!(book.evidence.schema_projections[0].schema, "shell");
        let shell = &book.evidence.schema_projections[0];
        assert_eq!(shell.components.get("prompts"), Some(&7), "{shell:?}");
        assert!(shell.components.contains_key("structural_density_bps"));
        let language = book
            .evidence
            .schema_projections
            .iter()
            .find(|projection| projection.schema == "language");
        if let Some(language) = language {
            assert!(language.score < shell.score, "{language:?} {shell:?}");
        }
    }

    #[test]
    fn bash_comments_and_functions_do_not_route_to_language() {
        let text = [
            "# Bash Hints",
            "",
            "1.1. Commands and Options",
            "# shell comments mention scripts and options",
            "# history and aliases are shell topics",
            "greet() { echo hello; }",
            "check() { test -f \"$1\"; }",
            "$ run --fast input",
            "$ show --quiet output",
            "$ list --all",
            "$ copy --force source target",
            "$ remove --recursive target",
            "2.1. Pipelines and Jobs",
            "Shell pipelines and jobs are explained here.",
            "Options and arguments alter command behavior in scripts.",
            "Quoting and expansion rules apply to each command line.",
            "Subshells and jobs group commands in scripts.",
            "Exit status and history support daily shell work.",
            "Aliases shorten frequent command invocations.",
            "Redirection connects command output to files.",
            "",
        ]
        .join("\n");
        let book = ingest_book(&text, "library:bashlike.txt", "hash-bashlike", "library").unwrap();
        assert_eq!(book.evidence.schema, "shell", "{:?}", book.evidence);
        assert_eq!(book.candidate.kind, "shell");
    }

    #[test]
    fn mixed_tech_book_vocabulary_cannot_outvote_structural_recipes() {
        let mut text = recipe_book();
        text.push_str("\nFunctions and types appear in package documentation for other tools.\n");
        let book = ingest_book(&text, "library:mixed.txt", "hash-mixed", "library").unwrap();
        assert_eq!(book.evidence.schema, "markup", "{:?}", book.evidence);
        let primary = &book.evidence.schema_projections[0];
        assert_eq!(primary.schema, "markup");
        assert_eq!(primary.components.get("recipes"), Some(&3), "{primary:?}");
        assert!(
            book.evidence
                .schema_projections
                .iter()
                .any(|projection| projection.schema == "language"),
            "{:?}",
            book.evidence.schema_projections
        );
    }

    #[test]
    fn dictionary_entries_starting_with_type_or_enum_are_not_declarations() {
        let text = [
            "Medical Dictionary",
            "enum [G. glischros. gluey, + gennao, to produce.]",
            "type of infantilism, operative cachexia.",
            "type of progressive pernicious anemia in which cells change.",
            "type [G. typos, a mark, a model.] The usual form.",
            "type in structure or form.",
            "type attribute indicates a standardized item.",
            "type of the submitted data to be text/plain.",
            "package of tissues surrounding an organ.",
            "interface between the parietal and visceral layers.",
            "A dictionary entry describes words and their senses in prose.",
            "Each entry is a paragraph without numbered sections or prompts.",
            "Nothing here declares a function, a struct, or a package.",
            "No fenced code, recipe block, or command prompt appears.",
            "The remaining lines continue ordinary prose definitions.",
            "Another entry follows with quoted Latin roots and abbreviations.",
            "The text stays narrative from the first line to the last line.",
            "No structured extraction surface should accept this source.",
            "Words like function, variable, graph, and system may occur once.",
            "They are vocabulary, not structural evidence for a schema.",
            "The dictionary has many pages of such entries.",
            "This fixture keeps the shape compact for the regression test.",
            "",
        ]
        .join("\n");
        let lines: Vec<&str> = text.lines().collect();
        let outline = crate::doc_outline::outline(&text);
        assert_eq!(structural_counts(&outline, &lines).declarations, 0);
        assert!(ingest_book(&text, "library:dictionary.txt", "hash-dict", "library").is_none());
    }

    #[test]
    fn non_theory_prose_with_scattered_vocabulary_is_not_a_structured_candidate() {
        let text = [
            "The argument in the old law case concerned a command and a function.",
            "The court discussed a proposition, a variable, a graph, and an obligation.",
            "A theorem and a lemma appeared in a sentence about a pipeline and a shell.",
            "The statute, the contract, and the crime were described in prose only.",
            "A process and a system were mentioned beside a component and a protocol.",
            "No numbered headings, declarations, recipes, prompts, or fenced code appear.",
        ]
        .join("\n");
        assert!(ingest_book(&text, "library:novel.txt", "hash-novel", "library").is_none());
    }

    #[test]
    fn language_book_can_contribute_a_scoped_shell_command_without_polluting_shell() {
        let dir = scratch("contrib");
        let models = dir.join("models");
        let shell_path = dir.join("shell.txt");
        let lang_path = dir.join("lang.txt");
        fs::write(&shell_path, shell_book()).unwrap();
        fs::write(&lang_path, page_language_book()).unwrap();
        let inputs = vec![
            TrainInput {
                key: "library:shell.txt".to_string(),
                path: shell_path,
                kind: "library".to_string(),
                content: Ok(shell_book()),
            },
            TrainInput {
                key: "library:lang.txt".to_string(),
                path: lang_path,
                kind: "library".to_string(),
                content: Ok(page_language_book()),
            },
        ];
        let report = train_domains_with_seeds(&models, inputs, None, None).unwrap();
        assert_eq!(report.auto_admitted, 2, "{report:?}");
        assert_eq!(report.contributions_added, 2, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        assert_eq!(model.contributions.len(), 2);
        let contribution = model
            .contributions
            .iter()
            .find(|contribution| contribution.relation == "invokes_command")
            .expect("invokes_command contribution");
        assert_eq!(contribution.term, "cargo");
        assert_eq!(contribution.scope, "instance");
        let option = model
            .contributions
            .iter()
            .find(|contribution| contribution.relation == "uses_term")
            .expect("uses_term contribution");
        assert_eq!(option.term, "release");
        assert_eq!(option.kind, "option");
        assert_eq!(option.scope, "instance");
        let target = model
            .domains
            .iter()
            .find(|domain| domain.id == contribution.target_domain)
            .expect("target shell domain");
        assert_eq!(target.kind, "shell");
        assert!(
            !target.pack_text.contains("cargo") && !target.pack_text.contains("release"),
            "secondary contribution leaked into target pack: {}",
            target.pack_text
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn held_out_section_with_unseen_kind_is_missed_and_blocks_admission() {
        let text = [
            "# Zorch",
            "",
            "## Alpha",
            "",
            "```zorch",
            "fn alpha() -> number { 1 }",
            "```",
            "",
            "* `one` - a numeric value.",
            "* `two` - another numeric value.",
            "* `three` - a third numeric value.",
            "* `four` - a fourth numeric value.",
            "* `five` - a fifth numeric value.",
            "",
            "## Beta",
            "",
            "```zorch",
            "fn beta() -> number { 2 }",
            "```",
            "",
            "* `six` - a numeric value.",
            "* `seven` - another numeric value.",
            "* `eight` - a third numeric value.",
            "* `nine` - a fourth numeric value.",
            "",
            "## Gamma",
            "",
            "```zorch",
            "fn gamma() -> number { 3 }",
            "```",
            "",
            "* `ten` - a numeric value.",
            "* `eleven` - another numeric value.",
            "",
            "## Types",
            "",
            "* `bolt` - a numeric scalar type.",
            "* `spark` - a boolean scalar type.",
            "",
        ]
        .join("\n");
        let book = ingest_book(&text, "library:zorch.md", "hash-zorch", "library").unwrap();
        assert_eq!(book.evidence.schema, "language");
        assert!(!book.evidence.admitted);
        assert_eq!(
            book.evidence.cause.as_deref(),
            Some("below_precision_target")
        );
        assert!(book.evidence.held_out_blocks > 0);
        assert_eq!(book.evidence.held_out_matched, 0);
        assert_eq!(book.evidence.held_out_precision_bps, 0);
        assert_eq!(book.evidence.held_out_recall_bps, 0);
    }

    #[test]
    fn shape_hints_exchange_is_recorded_and_verified() {
        let dir = scratch("exchange");
        let models = dir.join("models");
        let text = [
            "Zcalc",
            "",
            "1.1 Functions",
            "",
            "A function maps each input to an output value in this primer.",
            "Definition",
            "A function maps each input to exactly one output.",
            "",
            "Theorem 1.1: Function Codomain",
            "Every function has a codomain containing its output values.",
            "",
            "Rule: structured(?x) :- kind(?x, type).",
            "product(v, v) = q(v)",
            "",
            "1.2 Limits",
            "",
            "A limit describes the value a function approaches near a point.",
            "Definition",
            "A limit describes the value a function approaches near a point.",
            "",
            "Theorem 1.2: Limit Sum",
            "The limit of a sum is the sum of the limits.",
            "",
            "Rule: Limit Quotient",
            "The limit of a quotient is the quotient of limits.",
            "",
        ]
        .join("\n");
        let path = dir.join("zcalc.txt");
        fs::write(&path, &text).unwrap();
        let hash = crate::session::content_digest(text.as_bytes());
        crate::model::train_inputs(
            &models,
            vec![TrainInput {
                key: "library:zcalc.txt".to_string(),
                path: path.clone(),
                kind: "library".to_string(),
                content: Ok(text.clone()),
            }],
        )
        .unwrap();
        let shape = crate::model::load(&models).unwrap().unwrap();
        assert!(
            shape
                .sections
                .iter()
                .any(|section| section.source == "library:zcalc.txt"
                    && section.source_hash == hash
                    && section.has_domain_form())
        );
        let report = train_book(&dir, &models, "zcalc.txt", &text);
        assert!(report.guided_sections > 0, "{report:?}");
        assert!(
            report.exploration.exchanges.iter().any(|exchange| {
                exchange.teacher == "shape-model"
                    && exchange.student == "domain-model"
                    && exchange.teacher_model_id == shape.model_id
                    && exchange.kind == "shape_hints_to_domain"
            }),
            "{:?}",
            report.exploration
        );
        for exchange in &report.exploration.exchanges {
            exchange.verify().unwrap();
        }
        let manifest = crate::domain::load_domain_manifest(&models)
            .unwrap()
            .unwrap();
        manifest.verify().unwrap();
        assert!(!manifest.exchanges.is_empty());
        let ledger = crate::ledger::load(&models).unwrap().unwrap();
        ledger.verify().unwrap();
        assert!(
            ledger.events.iter().any(|record| matches!(
                record.event,
                crate::ledger::LearningEvent::Exchange { .. }
            ))
        );
        assert_eq!(manifest.exchanges, ledger.exchanges(Some("domain-model")));
        let domain_model = crate::domain::load_domain_model(&models).unwrap().unwrap();
        ledger
            .verify_domain_projection(&domain_model, &manifest)
            .unwrap();
        assert!(
            report
                .exploration
                .ablations
                .iter()
                .any(|ablation| ablation.kind == "domain_claim_extraction"
                    || ablation.kind == "schema_routing")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn outline_theory_book_extracts_claims_without_mislabeling_recipes() {
        let text = [
            "Zcalc",
            "",
            "1.1 Functions",
            "",
            "A function maps each input to an output value in this primer.",
            "Definition",
            "A function maps each input to exactly one output.",
            "",
            "Theorem 1.1: Function Codomain",
            "Every function has a codomain containing its output values.",
            "",
            "Rule: Vertical Line Test",
            "A vertical line intersects a function graph at most once.",
            "",
            "1.2 Limits",
            "",
            "A limit describes the value a function approaches near a point.",
            "Definition",
            "A limit describes the value a function approaches near a point.",
            "",
            "Theorem 1.2: Limit Sum",
            "The limit of a sum is the sum of the limits.",
            "",
            "Rule: Limit Quotient",
            "The limit of a quotient is the quotient of limits.",
            "",
        ]
        .join("\n");
        let book = ingest_book(&text, "library:zcalc.txt", "hash-zcalc", "library").unwrap();
        assert_eq!(book.evidence.schema, "mathematics", "{:?}", book.evidence);
        assert_eq!(book.candidate.kind, "mathematics");
        assert!(book.evidence.admitted, "{:?}", book.evidence.cause);
        assert!(book.evidence.claims >= 5, "{:?}", book.evidence);
        assert_eq!(book.evidence.recipes, 0);
        assert_eq!(book.evidence.signatures, 0);
        assert!(
            book.evidence
                .units
                .iter()
                .any(|unit| unit.locator.contains('-') && unit.kind == "definition")
        );
        assert_eq!(
            book.evidence.held_out_precision_bps, 10_000,
            "{:?}",
            book.evidence
        );
        assert_eq!(
            book.evidence.held_out_recall_bps, 10_000,
            "{:?}",
            book.evidence
        );
        let dir = scratch("theory");
        let models = dir.join("models");
        let report = train_book(&dir, &models, "zcalc.txt", &text);
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        assert_eq!(report.auto_candidates, 1, "{report:?}");
        assert_eq!(report.refused, 0, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        let findings = model.findings();
        assert!(
            findings
                .iter()
                .all(|finding| finding.id.starts_with("finding_"))
        );
        assert!(findings.iter().all(|finding| !finding.spans.is_empty()));
        let function = model
            .lookup_findings("what is a function?")
            .into_iter()
            .next()
            .expect("function finding");
        assert_eq!(function.form, "term");
        assert_eq!(function.key, "function");
        assert!(!function.spans.is_empty());
        assert!(
            findings
                .iter()
                .any(|finding| finding.form == "claim" && finding.key.starts_with("claim("))
        );
        assert!(model.lookup_findings("what is absent?").is_empty());
        let mut shape_model = crate::model::ShapeModel::empty();
        for (scheme, sources) in [
            ("claim", vec!["doc:a", "doc:b"]),
            ("operation", vec!["doc:a"]),
        ] {
            let provenance = sources
                .into_iter()
                .map(|source| crate::model::ShapeProvenance {
                    source: source.to_string(),
                    source_hash: "hash".to_string(),
                    kind: "doc".to_string(),
                    locator: "line:1".to_string(),
                })
                .collect();
            let mut shape = crate::model::ShapeRecord::new(
                scheme,
                BTreeMap::new(),
                serde_json::json!({"form": scheme}),
                provenance,
            );
            shape.id = shape.compute_id();
            shape_model.upsert(shape);
        }
        shape_model.normalize();
        shape_model.model_id = shape_model.compute_id();
        let efficacy = model.form_efficacy(&shape_model);
        assert_eq!(efficacy[0].scheme, "claim", "{efficacy:?}");
        assert_eq!(efficacy[0].verdict, "useful", "{efficacy:?}");
        assert!(crate::finding::form_passes_pareto(&efficacy[0]));
        let operation = efficacy
            .iter()
            .find(|form| form.scheme == "operation")
            .expect("operation form");
        assert_eq!(operation.verdict, "witness_only", "{efficacy:?}");
        assert!(!crate::finding::form_passes_pareto(operation));
        let domain = model
            .domains
            .iter()
            .find(|domain| domain.name == "zcalc" && domain.kind == "mathematics")
            .expect("theory domain");
        assert!(domain.laws.iter().any(|law| law.name == "asserted_claim"));
        let pack = DomainPack::parse(&domain.pack_text).unwrap();
        assert!(pack.derives("uses", &["zcalc", "functions"]));
        assert!(pack.derives("asserted_claim", &["zcalc", "function_maps_each_input"]));
        let model_text = fs::read_to_string(models.join("domain-model.rheom")).unwrap();
        assert!(
            !model_text.contains("vertical line intersects"),
            "{model_text}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn claim_fingerprints_merge_two_books_and_keep_exact_spans() {
        let dir = scratch("fingerprints");
        let models = dir.join("models");
        let text = [
            "Zcalc",
            "",
            "1.1 Functions",
            "",
            "A function maps each input to an output value in this primer.",
            "Definition",
            "A function maps each input to exactly one output.",
            "",
            "Theorem 1.1: Function Codomain",
            "Every function has a codomain containing its output values.",
            "",
            "Rule: Vertical Line Test",
            "A vertical line intersects a function graph at most once.",
            "",
            "1.2 Limits",
            "",
            "A limit describes the value a function approaches near a point.",
            "Definition",
            "A limit describes the value a function approaches near a point.",
            "",
            "Theorem 1.2: Limit Sum",
            "The limit of a sum is the sum of the limits.",
            "",
            "Rule: Limit Quotient",
            "The limit of a quotient is the quotient of limits.",
            "",
        ]
        .join("\n");
        let report = train_book(&dir, &models, "zcalc-a.txt", &text);
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        let before = load_domain_model(&models).unwrap().unwrap();
        before.verify().unwrap();
        let claim = before
            .fingerprints
            .iter()
            .find(|fingerprint| {
                fingerprint.kind == "claim" && fingerprint.template.contains("function_codomain")
            })
            .expect("function codomain claim fingerprint");
        assert_eq!(claim.support, 1);
        assert_eq!(claim.spans.len(), 1);
        assert!(claim.spans[0].locator.starts_with("line:"));
        let unique: String = (0..12)
            .map(|index| {
                format!(
                    "Theorem 2.{index}: Unique Claim {index}\nUnique proposition number {index} holds for this fixture.\n\n"
                )
            })
            .collect();
        let second = format!(
            "{}\n1.3 Extra Results\n\n{unique}",
            text.replace("Zcalc", "Zrel")
        );
        let report = train_book(&dir, &models, "zcalc-b.txt", &second);
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        let after = load_domain_model(&models).unwrap().unwrap();
        after.verify().unwrap();
        let merged = after
            .fingerprints
            .iter()
            .find(|fingerprint| fingerprint.id == claim.id)
            .expect("merged claim fingerprint");
        assert_eq!(merged.support, 2);
        assert_eq!(merged.sources.len(), 2);
        assert_eq!(merged.spans.len(), 2);
        assert!(
            merged
                .sources
                .iter()
                .any(|source| source == "library:zcalc-a.txt")
        );
        assert!(
            merged
                .sources
                .iter()
                .any(|source| source == "library:zcalc-b.txt")
        );
        assert!(
            after
                .fingerprints
                .iter()
                .any(|fingerprint| fingerprint.kind == "rule" && fingerprint.support >= 2)
        );
        let stats = after.ledger_stats();
        assert!(stats.terms > 0);
        assert!(stats.fingerprints >= 2);
        assert!(stats.fingerprint_spans >= 2);
        assert!(stats.multi_source_fingerprints >= 2, "{stats:?}");
        assert!(stats.fingerprint_kinds.get("claim").copied().unwrap_or(0) >= 1);
        assert!(stats.fingerprint_support.get("2").copied().unwrap_or(0) >= 2);
        assert_eq!(stats.conflict_receipts, after.conflict_receipts.len());
        let mut tampered = after.clone();
        tampered.fingerprints[0].support += 1;
        tampered.model_id = tampered.compute_id();
        assert!(tampered.verify().unwrap_err().contains("stale or tampered"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn numbered_headings_alone_do_not_make_a_theory_candidate() {
        let text = [
            "Essays",
            "",
            "1.1 First Topic",
            "This is a prose paragraph about an argument and a function.",
            "It has no explicit definition, axiom, theorem, or rule block.",
            "",
            "1.2 Second Topic",
            "Another prose paragraph discusses a conclusion and a graph.",
            "Still there is no structured theory block in the source.",
            "",
            "1.3 Third Topic",
            "A third prose paragraph mentions a proposition and a variable.",
            "The headings alone are not a theory.",
            "",
            "1.4 Fourth Topic",
            "A fourth prose paragraph mentions a court and a contract.",
            "The headings alone are not a theory.",
            "",
        ]
        .join("\n");
        assert!(ingest_book(&text, "library:essays.txt", "hash-essays", "library").is_none());
    }

    #[test]
    fn similar_active_domain_names_are_duplicate_family() {
        assert!(domain_names_similar("constitution", "constitutional_law"));
        assert!(domain_names_similar("calculus", "calculus"));
        assert!(!domain_names_similar("business_law", "constitutional_law"));
        assert!(!domain_names_similar("ethics", "formal_logic"));
        assert!(!domain_names_similar("algebra", "clifford_algebra"));
        assert!(!domain_names_similar("linear_algebra", "clifford_algebra"));
        assert!(domain_names_similar_legacy("algebra", "clifford_algebra"));
        assert!(domain_names_similar_legacy("logic", "formal_logic"));
        assert!(domain_names_similar("logic", "formal_logic"));
        assert_eq!(
            derive_head(
                "library:ods.txt",
                "",
                &["Open Data Structures (in pseudocode)"]
            ),
            "structures"
        );
    }

    fn js_page_language_book() -> String {
        [
            "Bun",
            "=== page 1 ===",
            "Overview",
            "Bun is a fast JavaScript and TypeScript runtime with functions and modules.",
            "",
            "=== page 2 ===",
            "Handlers",
            "Handlers declare functions and constants for servers.",
            "export function alpha(x: number) { return x; }",
            "export default function beta(x: number) { return x; }",
            "const server = Bun.serve({",
            "port: 3000,",
            "fetch(req) { return new Response(\"ok\"); },",
            "});",
            "const output = await fetch(\"http://localhost\");",
            "",
            "=== page 3 ===",
            "Modules",
            "Modules package functions and values for reuse in applications.",
            "function gamma() { return 1; }",
            "const value: number = 1;",
            "const client = new Client();",
            "",
            "=== page 4 ===",
            "Runtime",
            "The runtime executes modules and handles network requests.",
            "function delta(port: number) { return port; }",
            "const config: Config = load();",
            "The runtime keeps variables and functions in module scope.",
            "",
        ]
        .join("\n")
    }

    #[test]
    fn code_region_language_detection_accepts_bun_and_rejects_examples_and_math_prose() {
        assert!(is_page_language_declaration("export function alpha(x) {"));
        assert!(is_page_language_declaration(
            "const server = Bun.serve({});"
        ));
        assert!(!is_page_language_declaration(
            "function f (x) = x + 1 in math prose"
        ));
        assert!(!is_page_language_declaration(
            "const is a keyword in JavaScript prose"
        ));

        let text = js_page_language_book();
        let book = ingest_book(&text, "library:bun.txt", "hash-bun", "library").unwrap();
        assert_eq!(book.evidence.schema, "language", "{:?}", book.evidence);
        assert!(book.evidence.admitted, "{:?}", book.evidence.cause);
        assert!(book.evidence.signatures >= 3, "{:?}", book.evidence);
        assert!(
            book.candidate
                .concepts
                .iter()
                .any(|concept| concept.name == "server" && concept.kind == "component")
        );

        let cookbook = recipe_book().replace(
            "Problem\nYou want to create a widget for a page.\nSolution\n<widget kind=\"aurora\">",
            "Problem\nYou want to animate a widget with JavaScript.\nSolution\nfunction play() { var audio = 1; }\n<widget kind=\"aurora\">",
        );
        let markup = ingest_book(
            &cookbook,
            "library:cookbook.txt",
            "hash-cookbook",
            "library",
        )
        .unwrap();
        assert_eq!(markup.evidence.schema, "markup", "{:?}", markup.evidence);

        let math = [
            "Calculus Prose",
            "",
            "1.1 Functions",
            "Consider the function f (x) = x + 1 for all real numbers x.",
            "function f (x) = 3x is increasing on the interval.",
            "The function of time is another phrase in prose.",
            "",
            "1.2 Limits",
            "Consider the limit of a function as x approaches a value.",
            "function g (x) = 2x is decreasing on the interval.",
            "The function of cost is another phrase in prose.",
            "",
        ]
        .join("\n");
        assert!(ingest_book(&math, "library:mathprose.txt", "hash-mathprose", "library").is_none());
    }

    #[test]
    fn fresh_training_replays_the_same_model_and_ledgers() {
        let text = markdown_book();
        let first_dir = scratch("replay-a");
        let first_models = first_dir.join("models");
        train_book(&first_dir, &first_models, "zorch.md", &text);
        let first = load_domain_model(&first_models).unwrap().unwrap();
        let second_dir = scratch("replay-b");
        let second_models = second_dir.join("models");
        train_book(&second_dir, &second_models, "zorch.md", &text);
        let second = load_domain_model(&second_models).unwrap().unwrap();
        first.verify().unwrap();
        second.verify().unwrap();
        assert_eq!(first.model_id, second.model_id);
        assert_eq!(first.terms, second.terms);
        assert_eq!(first.fingerprints, second.fingerprints);
        assert_eq!(first.conflict_receipts, second.conflict_receipts);
        assert_eq!(first.contributions, second.contributions);
        let first_ledger = crate::ledger::load(&first_models).unwrap().unwrap();
        let second_ledger = crate::ledger::load(&second_models).unwrap().unwrap();
        first_ledger.verify().unwrap();
        second_ledger.verify().unwrap();
        assert!(!first_ledger.events.is_empty());
        assert_eq!(first_ledger.ledger_id, second_ledger.ledger_id);
        assert_eq!(first_ledger.events, second_ledger.events);
        assert!(first_ledger.event_kinds().contains_key("observe"));
        let first_manifest = crate::domain::load_domain_manifest(&first_models)
            .unwrap()
            .unwrap();
        first_ledger
            .verify_domain_projection(&first, &first_manifest)
            .unwrap();
        assert_eq!(
            first_ledger
                .fold_domain_model()
                .unwrap()
                .expect("folded domain model")
                .model_id,
            first.model_id
        );
        let mut bad_manifest = first_manifest.clone();
        if let Some(row) = bad_manifest.sources.values_mut().next() {
            row.ledger_event = Some("event_missing".to_string());
        }
        assert!(
            first_ledger
                .verify_domain_projection(&first, &bad_manifest)
                .is_err()
        );
        let mut tampered = first_ledger.clone();
        if let crate::ledger::LearningEvent::Observe { observe } = &mut tampered.events[0].event {
            observe.source = "tampered".to_string();
        }
        tampered.ledger_id = tampered.compute_id();
        assert!(tampered.verify().is_err());
        let _ = fs::remove_dir_all(&first_dir);
        let _ = fs::remove_dir_all(&second_dir);
    }

    #[test]
    fn evidence_overlap_links_duplicate_books_with_dissimilar_names() {
        let dir = scratch("evidence-covered-by");
        let models = dir.join("models");
        let first_text = markdown_book().replace("Zorch", "Wgsl");
        let second_text = markdown_book().replace("Zorch", "Plonk");
        let first_path = dir.join("wgsl.md");
        let second_path = dir.join("plonk.md");
        fs::write(&first_path, &first_text).unwrap();
        fs::write(&second_path, &second_text).unwrap();
        let first_input = TrainInput {
            key: "library:wgsl.md".to_string(),
            path: first_path,
            kind: "library".to_string(),
            content: Ok(first_text),
        };
        let report = train_domains_with_seeds(&models, vec![first_input], None, None).unwrap();
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        let target = load_domain_model(&models)
            .unwrap()
            .unwrap()
            .domains
            .into_iter()
            .find(|domain| domain.name == "wgsl")
            .expect("wgsl domain");
        let second_input = TrainInput {
            key: "library:plonk.md".to_string(),
            path: second_path,
            kind: "library".to_string(),
            content: Ok(second_text),
        };
        let report = train_domains_with_seeds(&models, vec![second_input], None, None).unwrap();
        assert_eq!(report.auto_admitted, 0, "{report:?}");
        assert_eq!(report.covered_by_added, 1, "{report:?}");
        let after = load_domain_model(&models).unwrap().unwrap();
        after.verify().unwrap();
        let contribution = after
            .contributions
            .iter()
            .find(|contribution| contribution.relation == "covered_by")
            .expect("covered_by contribution");
        assert_eq!(contribution.target_domain, target.id);
        assert!(
            contribution
                .witness
                .as_deref()
                .is_some_and(|witness| witness.starts_with("evidence_overlap:schema=true")),
            "{:?}",
            contribution.witness
        );
        let mut tampered = after.clone();
        let bad = tampered
            .contributions
            .iter_mut()
            .find(|contribution| contribution.relation == "covered_by")
            .unwrap();
        bad.witness = Some("evidence_overlap:schema=true;terms=1/99;claims=0/0".to_string());
        bad.id = bad.compute_id();
        tampered.model_id = tampered.compute_id();
        assert!(tampered.verify().is_err());
        let mut retracted = after.clone();
        retracted.retract(&target.id, "fixture retraction").unwrap();
        retracted.normalize();
        retracted.model_id = retracted.compute_id();
        for plan in &mut retracted.plans {
            plan.model_id = retracted.model_id.clone();
        }
        retracted.verify().unwrap();
        assert!(retracted.active_contributions().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_auto_candidate_links_covered_by_without_overwriting_gold() {
        let dir = scratch("covered-by");
        let models = dir.join("models");
        let first_text = markdown_book()
            .replace("# Zorch", "# Wgsl")
            .replace("Zorch", "Wgsl");
        let second_text = format!("{first_text}\nExtra note line for a different source hash.\n");
        let first_path = dir.join("wgsl.md");
        let second_path = dir.join("wgsl2.md");
        fs::write(&first_path, &first_text).unwrap();
        fs::write(&second_path, &second_text).unwrap();
        let first_input = TrainInput {
            key: "library:wgsl.md".to_string(),
            path: first_path,
            kind: "library".to_string(),
            content: Ok(first_text),
        };
        let report = train_domains_with_seeds(&models, vec![first_input], None, None).unwrap();
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        let before = load_domain_model(&models).unwrap().unwrap();
        let target = before
            .domains
            .iter()
            .find(|domain| domain.name == "wgsl")
            .expect("wgsl domain")
            .clone();
        let second_input = TrainInput {
            key: "library:wgsl2.md".to_string(),
            path: second_path,
            kind: "library".to_string(),
            content: Ok(second_text),
        };
        let report = train_domains_with_seeds(&models, vec![second_input], None, None).unwrap();
        assert_eq!(report.auto_admitted, 0, "{report:?}");
        assert_eq!(report.auto_quarantined, 0, "{report:?}");
        assert_eq!(report.covered_by_added, 1, "{report:?}");
        let after = load_domain_model(&models).unwrap().unwrap();
        after.verify().unwrap();
        let unchanged = after
            .domains
            .iter()
            .find(|domain| domain.id == target.id)
            .expect("target preserved");
        assert_eq!(unchanged.pack_text, target.pack_text);
        let candidate = after
            .candidates
            .iter()
            .find(|candidate| candidate.name == "wgsl" && candidate.status == "covered_by")
            .expect("covered_by candidate");
        let covered = after
            .contributions
            .iter()
            .find(|contribution| contribution.relation == "covered_by")
            .expect("covered_by contribution");
        assert_eq!(covered.target_domain, target.id);
        assert_eq!(covered.evidence.as_deref(), candidate.admission.as_deref());
        assert_eq!(
            covered.source_hash,
            after.evidence[covered.evidence.as_ref().unwrap()].source_hash
        );
        assert_eq!(covered.witness.as_deref(), Some("name_exact"));
        assert_eq!(after.active_contributions().len(), 1);
        let mut retracted = after.clone();
        retracted.retract(&target.id, "fixture retraction").unwrap();
        retracted.normalize();
        retracted.model_id = retracted.compute_id();
        for plan in &mut retracted.plans {
            plan.model_id = retracted.model_id.clone();
        }
        assert!(retracted.active_contributions().is_empty());
        assert!(retracted.verify().is_ok(), "{:?}", retracted.verify());
        let mut bad = after.clone();
        let mut bad_contribution = bad.contributions[0].clone();
        bad_contribution.locator = "line:1".to_string();
        bad.contributions[0] = bad_contribution.seal();
        bad.model_id = bad.compute_id();
        assert!(bad.verify().is_err());
        let mut dangling = after.clone();
        let mut dangling_contribution = dangling.contributions[0].clone();
        dangling_contribution.target_domain = "missing_domain".to_string();
        dangling.contributions[0] = dangling_contribution.seal();
        dangling.model_id = dangling.compute_id();
        assert!(dangling.verify().is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    fn markup_reference_book() -> String {
        [
            "=== page 1 ===",
            "http://example.invalid/user/AUDI-A4/",
            "FIFTH EDITION",
            "HTML5",
            "Pocket Reference",
            "",
            "article",
            "<article> . . . </article>",
            "Not in HTML 4.01. Represents self-contained content.",
            "cite=\"URL\"",
            "Specifies a citation URL for the element.",
            "",
            "div",
            "<div> . . . </div>",
            "Represents a generic flow container.",
            "class=\"text string\"",
            "Assigns one or more classification names.",
            "",
            "footer",
            "<footer> . . . </footer>",
            "Represents a footer for its nearest sectioning content.",
            "",
            "header",
            "<header> . . . </header>",
            "Represents introductory content or navigation aids.",
            "",
            "main",
            "<main> . . . </main>",
            "Represents the dominant content of the document.",
            "",
            "nav",
            "<nav> . . . </nav>",
            "Represents links to other pages or parts of the page.",
            "",
            "section",
            "<section> . . . </section>",
            "Represents a thematic grouping of content.",
            "",
            "span",
            "<span> . . . </span>",
            "Represents phrasing content without a semantic meaning.",
            "lang=\"language code\"",
            "Specifies the language of the element content.",
            "",
        ]
        .join("\n")
    }

    #[test]
    fn markup_reference_books_extract_elements_and_attributes_without_recipes() {
        let text = markup_reference_book();
        let book =
            ingest_book(&text, "library:html5_ref.txt", "hash-html5-ref", "library").unwrap();
        assert_eq!(book.candidate.name, "html5");
        assert_eq!(
            book.candidate.kind, "markup_language",
            "{:?}",
            book.evidence
        );
        assert_eq!(book.evidence.schema, "markup");
        assert!(book.evidence.admitted, "{:?}", book.evidence.cause);
        assert!(
            book.evidence.references >= MIN_MARKUP_REFERENCES,
            "{:?}",
            book.evidence
        );
        assert_eq!(book.evidence.recipes, 0);
        assert!(
            book.candidate
                .concepts
                .iter()
                .any(|concept| concept.name == "article" && concept.kind == "element")
        );
        assert!(
            book.candidate
                .concepts
                .iter()
                .any(|concept| concept.name == "class" && concept.kind == "attribute")
        );
        assert_eq!(book.evidence.replay_matched, book.evidence.replay_checked);
        assert_eq!(book.evidence.held_out_precision_bps, 10_000);
        assert_eq!(book.evidence.held_out_recall_bps, 10_000);
        let dir = scratch("markup-ref");
        let models = dir.join("models");
        let report = train_book(&dir, &models, "html5_ref.txt", &text);
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        assert!(
            model
                .domains
                .iter()
                .any(|domain| domain.name == "html5" && domain.kind == "markup_language")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn duplicate_recipe_and_language_sources_contribute_scoped_examples_and_signatures() {
        let dir = scratch("contrib-ext");
        let models = dir.join("models");
        let first_recipe = recipe_book();
        let second_recipe = format!("{first_recipe}\nExtra summary line for hash.\n");
        let recipe_a = dir.join("blorp.md");
        let recipe_b = dir.join("blorp2.md");
        fs::write(&recipe_a, &first_recipe).unwrap();
        fs::write(&recipe_b, &second_recipe).unwrap();
        let recipe_inputs = vec![
            TrainInput {
                key: "library:blorp.md".to_string(),
                path: recipe_a,
                kind: "library".to_string(),
                content: Ok(first_recipe),
            },
            TrainInput {
                key: "library:blorp2.md".to_string(),
                path: recipe_b,
                kind: "library".to_string(),
                content: Ok(second_recipe),
            },
        ];
        let report = train_domains_with_seeds(&models, recipe_inputs, None, None).unwrap();
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        assert_eq!(report.covered_by_added, 1, "{report:?}");
        assert!(report.contributions_added >= 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        assert!(
            model
                .contributions
                .iter()
                .any(|contribution| contribution.relation == "example_instance"
                    && contribution.scope == "recipe"
                    && contribution.term == "widget")
        );
        let target = model
            .domains
            .iter()
            .find(|domain| domain.name == "blorp")
            .expect("markup target");
        assert!(
            !target.pack_text.contains("example_instance")
                || target.pack_text.contains("has_attribute")
        );
        assert!(
            model
                .contributions
                .iter()
                .filter(|c| c.relation == "example_instance")
                .all(|c| c.target_domain == target.id)
        );

        let dir2 = scratch("contrib-contract");
        let models2 = dir2.join("models");
        let first_lang = page_language_book();
        let second_lang = format!("{first_lang}\nExtra module line for hash.\n");
        let lang_a = dir2.join("zap.md");
        let lang_b = dir2.join("zap2.md");
        fs::write(&lang_a, &first_lang).unwrap();
        fs::write(&lang_b, &second_lang).unwrap();
        let lang_inputs = vec![
            TrainInput {
                key: "library:zap.md".to_string(),
                path: lang_a,
                kind: "library".to_string(),
                content: Ok(first_lang),
            },
            TrainInput {
                key: "library:zap2.md".to_string(),
                path: lang_b,
                kind: "library".to_string(),
                content: Ok(second_lang),
            },
        ];
        let report = train_domains_with_seeds(&models2, lang_inputs, None, None).unwrap();
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        assert_eq!(report.covered_by_added, 1, "{report:?}");
        let model = load_domain_model(&models2).unwrap().unwrap();
        model.verify().unwrap();
        assert!(
            model
                .contributions
                .iter()
                .any(
                    |contribution| contribution.relation == "implements_contract"
                        && contribution.scope == "signature"
                        && contribution.kind == "function"
                )
        );
        let target = model
            .domains
            .iter()
            .find(|domain| domain.name == "zap")
            .expect("language target");
        assert!(
            model
                .contributions
                .iter()
                .filter(|c| c.relation == "implements_contract")
                .all(|c| c.target_domain == target.id)
        );
        let mut retracted = model.clone();
        retracted.retract(&target.id, "fixture retraction").unwrap();
        assert!(retracted.active_contributions().is_empty());
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir2);
    }

    #[test]
    fn shape_section_forms_guide_theory_claim_extraction() {
        let text = [
            "Zcalc",
            "",
            "1.1 Functions",
            "",
            "A function maps each input to an output in this reference.",
            "Definition",
            "A function maps each input to one output.",
            "",
            "Theorem 1.1: Composition",
            "Composition combines functions.",
            "",
            "Rule: Vertical Line Test",
            "If a function is continuous, then its graph is connected.",
            "",
            "1.2 Limits",
            "",
            "A limit describes the value a function approaches.",
            "Definition",
            "A limit describes the value a function approaches.",
            "",
            "Theorem 1.2: Limit Sum",
            "Limits preserve sums.",
            "",
            "Rule: Limit Quotient",
            "If a limit exists, then its quotient is defined.",
            "",
        ]
        .join("\n");
        let lines: Vec<&str> = text.lines().collect();
        let section = crate::learn::SectionRecord {
            source: "library:zhint.txt".to_string(),
            source_hash: "hash-zhint".to_string(),
            kind: "library".to_string(),
            start_line: 1,
            end_line: lines.len(),
            forms: BTreeMap::from([("conditional".to_string(), 2)]),
        };
        let plain = ingest_book(&text, "library:zhint.txt", "hash-zhint", "library").unwrap();
        let guided = ingest_book_with_proposals_and_shape(
            &text,
            "library:zhint.txt",
            "hash-zhint",
            "library",
            None,
            &[section],
        )
        .unwrap();
        assert_eq!(
            guided.evidence.schema, "mathematics",
            "{:?}",
            guided.evidence
        );
        assert!(guided.evidence.admitted, "{:?}", guided.evidence.cause);
        assert!(
            guided.evidence.claims > plain.evidence.claims,
            "{:?}",
            guided.evidence
        );
        assert!(
            guided
                .evidence
                .units
                .iter()
                .any(|unit| unit.kind == "conditional")
        );
        assert_eq!(
            guided.evidence.schema_projections[0]
                .components
                .get("shape_forms"),
            Some(&2),
            "{:?}",
            guided.evidence.schema_projections
        );
        assert_eq!(
            guided.evidence.replay_matched,
            guided.evidence.replay_checked
        );
        assert_eq!(guided.evidence.held_out_recall_bps, 10_000);
    }

    #[test]
    fn canonical_term_ledger_unifies_observed_aliases_with_sources() {
        let dir = scratch("term-ledger");
        let models = dir.join("models");
        let text = markdown_book();
        let report = train_book(&dir, &models, "zorch.md", &text);
        assert_eq!(report.auto_admitted, 1, "{report:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        model.verify().unwrap();
        assert!(!model.terms.is_empty());
        let function = model
            .terms
            .iter()
            .find(|term| term.name == "function")
            .expect("canonical function term");
        assert!(
            function.aliases.iter().any(|alias| alias == "functions"),
            "{:?}",
            function
        );
        assert_eq!(function.kind, "function");
        assert_eq!(function.support, function.sources.len());
        assert!(!function.sources.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_manifest_reanalysis_keeps_existing_auto_domain_and_promotions() {
        let dir = scratch("replay-cache");
        let models = dir.join("models");
        let text = markdown_book();
        let first = train_book(&dir, &models, "zorch.md", &text);
        assert_eq!(first.auto_admitted, 1, "{first:?}");
        let model = load_domain_model(&models).unwrap().unwrap();
        let mut manifest = crate::domain::load_domain_manifest(&models)
            .unwrap()
            .unwrap();
        manifest.extractor = "stale-extractor".to_string();
        crate::domain::save_domain_model(&models, &model, &manifest).unwrap();
        let second = train_book(&dir, &models, "zorch.md", &text);
        assert_eq!(second.domains_total, 1, "{second:?}");
        let after = load_domain_model(&models).unwrap().unwrap();
        after.verify().unwrap();
        assert!(after.domains.iter().any(|domain| domain.name == "zorch"));
        assert!(
            !after
                .retracted
                .iter()
                .any(|r| r.domain_id == after.domains[0].id)
        );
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
        let book = ingest_book_with_proposals(
            &text,
            "library:zorch.md",
            "hash-zorch",
            "library",
            Some(&good),
        )
        .unwrap();
        assert!(book.evidence.admitted, "{:?}", book.evidence.cause);
        assert_eq!(book.candidate.tier, "Inferred");
        assert!(
            book.candidate
                .concepts
                .iter()
                .any(|concept| concept.name == "numeric" && concept.kind == "type")
        );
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
